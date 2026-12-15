"""VST3 work done by the engine: offline rendering, frozen effect chains, parameters and the live host."""
import hashlib
import json
import os
import subprocess
import sys
import threading
from pathlib import Path

import numpy as np
import pedalboard as pb
from pedalboard.io import AudioFile

from . import plugins
from .paths import SR

lock = threading.RLock()  # plugin instances are not thread-safe


def state_path(folder: Path, sid: str | None) -> Path | None:
    return folder / "states" / sid if sid else None


def _mt(p: Path | None) -> float:
    try:
        return p.stat().st_mtime if p else 0.0
    except OSError:
        return 0.0


def write_wav(path: Path, y: np.ndarray, bit_depth=32):
    with AudioFile(str(path), "w", SR, y.shape[0], bit_depth=bit_depth) as w:
        w.write(np.nan_to_num(y.astype(np.float32)))


def read_audio(path: str) -> np.ndarray:
    with AudioFile(path).resampled_to(SR) as f:
        y = f.read(f.frames)
    if y.shape[0] == 1:
        y = np.vstack([y, y])
    return y[:2].astype(np.float32)


def render_instrument(folder: Path, key: str, path: str, plugin_name: str, sid: str | None,
                      events: list, length_sec: float) -> dict:
    """events: [{t: seconds, p: pitch, v: 0-127, d: seconds}]"""
    sp = state_path(folder, sid)
    h = hashlib.sha1(json.dumps([path, plugin_name, _mt(sp), events, round(length_sec, 3)]).encode()).hexdigest()[:16]
    out = folder / "renders" / f"vst_{key}_{h}.wav"
    if not out.exists():
        msgs = []
        for e in events:
            msgs.append(([0x90, int(e["p"]), max(1, min(127, int(e.get("v", 100))))], float(e["t"])))
            msgs.append(([0x80, int(e["p"]), 0], float(e["t"]) + max(0.01, float(e["d"]))))
        msgs.sort(key=lambda m: m[1])
        with lock:
            inst = plugins.get_instance("i_" + key, path, plugin_name)
            plugins.apply_state(inst, sp)
            y = inst(msgs, duration=length_sec, sample_rate=SR, num_channels=2, reset=True)
        if y.shape[0] == 1:
            y = np.vstack([y, y])
        write_wav(out, y)
        for old in out.parent.glob(f"vst_{key}_*.wav"):
            if old != out:
                old.unlink(missing_ok=True)
    return {"file": f"renders/{out.name}", "hash": h}


def builtin_to_pedalboard(fx: dict, bpm: float) -> list:
    t, p = fx.get("type"), fx.get("params", {})
    g = lambda k, d: float(p.get(k, d))
    if t == "eq":
        ch = []
        if g("hp", 20) > 21:
            ch.append(pb.HighpassFilter(cutoff_frequency_hz=g("hp", 20)))
        ch += [pb.LowShelfFilter(cutoff_frequency_hz=g("low_freq", 100), gain_db=g("low_gain", 0)),
               pb.PeakFilter(cutoff_frequency_hz=g("mid_freq", 1000), gain_db=g("mid_gain", 0), q=max(0.1, g("mid_q", 1))),
               pb.HighShelfFilter(cutoff_frequency_hz=g("high_freq", 8000), gain_db=g("high_gain", 0))]
        if g("lp", 20000) < 19999:
            ch.append(pb.LowpassFilter(cutoff_frequency_hz=g("lp", 20000)))
        return ch
    if t == "comp":
        return [pb.Compressor(threshold_db=g("threshold", -18), ratio=max(1, g("ratio", 4)), attack_ms=g("attack", 0.005) * 1000,
                              release_ms=g("release", 0.12) * 1000), pb.Gain(gain_db=g("makeup", 0))]
    if t == "reverb":
        m = g("mix", 0.25)
        return [pb.Reverb(room_size=min(1.0, g("decay", 2) / 6), damping=0.5, wet_level=m, dry_level=1 - m * 0.5)]
    if t == "delay":
        return [pb.Delay(delay_seconds=g("time", 0.5) * 60 / bpm, feedback=g("feedback", 0.35), mix=g("mix", 0.25))]
    if t == "chorus":
        return [pb.Chorus(rate_hz=g("rate", 0.8), depth=min(1, g("depth", 0.003) * 150), mix=g("mix", 0.4))]
    if t == "dist":
        return [pb.Distortion(drive_db=g("drive", 12)), pb.LowpassFilter(cutoff_frequency_hz=g("tone", 8000))]
    if t == "filter":
        f = g("freq", 2000)
        return [pb.HighpassFilter(cutoff_frequency_hz=f)] if p.get("type") == "highpass" else [pb.LowpassFilter(cutoff_frequency_hz=f)]
    if t == "limiter":
        return [pb.Gain(gain_db=g("gain", 0)), pb.Limiter(threshold_db=g("threshold", -1), release_ms=g("release", 0.05) * 1000)]
    if t == "pitch":
        return [pb.PitchShift(semitones=g("semis", 0) + g("fine", 0) / 100)]
    if t == "gate":
        return [pb.NoiseGate(threshold_db=g("threshold", -45), ratio=10, attack_ms=g("attack", 0.002) * 1000, release_ms=g("release", 0.12) * 1000)]
    if t == "phaser":
        return [pb.Phaser(rate_hz=g("rate", 0.4), depth=g("depth", 0.7), centre_frequency_hz=g("center", 900), feedback=g("feedback", 0.4), mix=g("mix", 1) * 0.5)]
    if t == "lofi":
        return [pb.Bitcrush(bit_depth=g("bits", 8)), pb.Resample(target_sample_rate=g("rate", 11025))]
    return []  # ducker, widener, autotune and the rest are live-only


def process_chain(folder: Path, key: str, wav_path: str, chain: list, bpm: float) -> dict:
    y = read_audio(wav_path)
    with lock:
        for fx in chain:
            if not fx.get("enabled", True):
                continue
            if fx.get("type") == "vst":
                inst = plugins.get_instance("f_" + fx["id"], fx["path"], fx.get("plugin_name", ""))
                plugins.apply_state(inst, state_path(folder, fx.get("state")))
                y = inst(y, SR, reset=True)
            else:
                for pl in builtin_to_pedalboard(fx, bpm):
                    y = pl(y, SR, reset=True)
    import uuid
    out = folder / "renders" / f"frz_{key}_{uuid.uuid4().hex[:8]}.wav"
    write_wav(out, y)
    for old in out.parent.glob(f"frz_{key}_*.wav"):
        if old != out:
            old.unlink(missing_ok=True)
    return {"file": f"renders/{out.name}"}


def params(folder: Path, key: str, path: str, plugin_name: str, sid: str | None) -> list[dict]:
    with lock:
        inst = plugins.get_instance(key, path, plugin_name)
        plugins.apply_state(inst, state_path(folder, sid))
        out = []
        for name, prm in list(inst.parameters.items())[:256]:
            try:
                raw = float(prm.raw_value)
            except Exception:
                continue
            out.append({"name": name, "label": getattr(prm, "name", name), "raw": raw,
                        "text": str(getattr(prm, "string_value", "")) or f"{raw:.2f}",
                        "steps": getattr(prm, "num_steps", 0) or 0})
        return out


def set_param(folder: Path, key: str, path: str, plugin_name: str, sid: str | None, name: str, raw: float) -> dict:
    sid = sid or f"{key}.bin"
    with lock:
        inst = plugins.get_instance(key, path, plugin_name)
        plugins.apply_state(inst, state_path(folder, sid if (folder / "states" / sid).exists() else None))
        inst.parameters[name].raw_value = float(raw)
        (folder / "states").mkdir(exist_ok=True)
        (folder / "states" / sid).write_bytes(inst.raw_state)
        txt = str(getattr(inst.parameters[name], "string_value", ""))
    live.send(key, {"cmd": "param", "name": name, "raw": raw})
    return {"state": sid, "text": txt}


# ---------------------------------------------------------------- live host (keyboard + plugin window)
class LiveHosts:
    def __init__(self):
        self.procs: dict[str, subprocess.Popen] = {}
        self.lock = threading.Lock()
        self.on_state = None  # callback(key, sid)
        self.last_error = ""

    def ensure(self, key: str, path: str, plugin_name: str, state_file: Path, wait: float = 60) -> subprocess.Popen:
        """Start (or reuse) the live process for a plugin and wait until it has really loaded.
        Raises RuntimeError with the reason when the plugin can't be opened, so the window can say why."""
        with self.lock:
            p = self.procs.get(key)
            if p and p.poll() is None and getattr(p, "_path", "") == path:
                return p
            if p and p.poll() is None:
                self._kill(p)
            if not Path(path).exists():
                raise RuntimeError(f"The plugin file is missing: {path}. Reinstall it, then press Rescan in Settings > Plugins.")
            p = subprocess.Popen([plugins._python(), "-m", "musico.vst_host", path, plugin_name or "-", str(state_file)],
                                 stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace",
                                 bufsize=1, cwd=str(Path(__file__).resolve().parent.parent), creationflags=plugins._NO_WINDOW)
            p._path = path
            p._ready = threading.Event()
            p._error = ""
            p._err_tail = []
            self.procs[key] = p
            threading.Thread(target=self._reader, args=(key, p, state_file), daemon=True).start()
            threading.Thread(target=self._stderr, args=(p,), daemon=True).start()
        if not p._ready.wait(wait):
            raise RuntimeError("The plugin is taking a long time to open. Try again in a moment.")
        if p._error or p.poll() is not None:
            with self.lock:
                if self.procs.get(key) is p:
                    self.procs.pop(key, None)
            why = p._error or " ".join(p._err_tail[-2:])[-300:] or "it closed while starting"
            raise RuntimeError(f"{Path(path).stem} could not be opened: {why}")
        return p

    def _stderr(self, p):
        for line in p.stderr:
            if line.strip():
                p._err_tail.append(line.strip())
                del p._err_tail[:-6]

    def _reader(self, key, p, state_file):
        for line in p.stdout:
            try:
                msg = json.loads(line)
            except Exception:
                continue
            ev = msg.get("event")
            if ev == "ready":
                p._ready.set()
            elif ev == "error":
                if not p._ready.is_set():
                    p._error = msg.get("message", "")
                    p._ready.set()
                self.last_error = msg.get("message", "")
            elif ev == "state_saved" and self.on_state:
                self.on_state(key, state_file.name)
        p._ready.set()  # the process ended

    def send(self, key: str, msg: dict) -> bool:
        p = self.procs.get(key)
        if not p or p.poll() is not None:
            return False
        try:
            p.stdin.write(json.dumps(msg) + "\n")
            p.stdin.flush()
            return True
        except Exception:
            return False

    def _kill(self, p):
        try:
            p.stdin.write('{"cmd":"quit"}\n')
            p.stdin.flush()
            p.wait(2)
        except Exception:
            p.kill()

    def stop(self, key: str | None = None):
        with self.lock:
            for k in list(self.procs):
                if key is None or k == key:
                    self._kill(self.procs.pop(k))


live = LiveHosts()

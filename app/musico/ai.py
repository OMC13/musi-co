"""AI side of Musi-Co: mix assistant, mastering, the ACE-Step engine and the Hugging Face model hub."""
import atexit
import fnmatch
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

import httpx
import numpy as np
import pyloudnorm as pyln

from .jobs import Cancelled
from .paths import DATA, DOWNLOADS, ENGINES, LOGS, MODELS, SR, find_uv, load_settings

meter = pyln.Meter(SR)


def lufs(y: np.ndarray) -> float:
    try:
        v = meter.integrated_loudness(y.T.astype(np.float64))
        return float(v) if np.isfinite(v) else -70.0
    except Exception:
        return -70.0


def peak_db(y: np.ndarray) -> float:
    p = float(np.abs(y).max()) if y.size else 0.0
    return 20 * np.log10(p) if p > 0 else -120.0


# ================================================================ mix assistant
VOCAL_WORDS = ("vocal", "vox", "voice", "sing", "rap", "mic", "rec", "صوت", "غناء")


def _frames_db(y: np.ndarray, win=2048) -> np.ndarray:
    mono = y.mean(axis=0)
    n = len(mono) // win
    if n == 0:
        return np.array([-120.0])
    r = np.sqrt((mono[: n * win].reshape(n, win) ** 2).mean(axis=1) + 1e-12)
    return 20 * np.log10(r)


def _band_spectrum(y: np.ndarray, mask: np.ndarray, nfft=4096):
    mono = y.mean(axis=0)
    hop = 2048
    idx = [i for i in range(0, len(mono) - nfft, hop) if mask[min(len(mask) - 1, i // 2048)]]
    if len(idx) > 400:
        idx = idx[:: len(idx) // 400 + 1]
    if not idx:
        return np.fft.rfftfreq(nfft, 1 / SR), np.zeros(nfft // 2 + 1)
    w = np.hanning(nfft)
    spec = np.zeros(nfft // 2 + 1)
    for i in idx:
        spec += np.abs(np.fft.rfft(mono[i:i + nfft] * w)) ** 2
    return np.fft.rfftfreq(nfft, 1 / SR), spec / len(idx)


def _band(freqs, spec, lo, hi) -> float:
    m = (freqs >= lo) & (freqs < hi)
    return 10 * np.log10(spec[m].sum() + 1e-12)


def analyze_stems(stems: dict, meta: dict) -> dict:
    """stems: {insert_index: array[2,n]} (post-fader). meta: {insert: {"name","role","fx":[types]}}"""
    ins = [i for i, y in stems.items() if i != 0 and np.abs(y).max() > 1e-4]
    if not ins:
        return {"summary": "Nothing is playing yet. Add some sound first.", "suggestions": [], "stats": {}}
    m = {i: meta.get(str(i)) or meta.get(i) or {} for i in ins}

    def vocal(i):
        r = m[i].get("role")
        if r in ("vocal", "beat", "music"):
            return r == "vocal"
        return any(w in m[i].get("name", "").lower() for w in VOCAL_WORDS)

    def has(i, t):
        return t in m[i].get("fx", [])

    vocals = [i for i in ins if vocal(i)]
    music = [i for i in ins if i not in vocals]
    total = stems.get(0) if 0 in stems else sum(stems[i] for i in ins)
    stats = {"inserts": {str(i): {"name": m[i].get("name", f"Insert {i}"), "lufs": round(lufs(stems[i]), 1),
                                  "peak_db": round(peak_db(stems[i]), 1), "vocal": i in vocals} for i in ins},
             "mix_lufs": round(lufs(total), 1), "mix_peak_db": round(peak_db(total), 1)}
    sug = []

    def add(sid, title, why, actions):
        sug.append({"id": sid, "title": title, "why": why, "actions": actions})

    nm = lambda i: m[i].get("name", f"Insert {i}")
    if vocals and music:
        v = vocals[0]
        V = sum(stems[i] for i in vocals)
        M = sum(stems[i] for i in music)
        vdb = _frames_db(V)
        active = vdb > (vdb.max() - 35)
        lv, lm = lufs(V), lufs(M)
        fv, sv = _band_spectrum(V, active)
        if not has(v, "eq") and _band(fv, sv, 20, 90) > _band(fv, sv, 90, 300) - 12:
            add("lowcut_vocal", f"Low cut on {nm(v)} at 90 Hz", "Mic rumble and room noise under the voice.",
                [{"op": "add_fx", "insert": v, "fx": {"type": "eq", "params": {"hp": 90}}}])
        act = vdb[active]
        if len(act) > 10 and not has(v, "comp"):
            spread = float(np.percentile(act, 95) - np.percentile(act, 15))
            if spread > 10:
                add("comp_vocal", f"Compress {nm(v)} 4:1", f"Loud and quiet words differ by {spread:.0f} dB; the voice will sit steadier.",
                    [{"op": "add_fx", "insert": v, "fx": {"type": "comp", "params": {"threshold": round(float(np.percentile(act, 60)), 1), "ratio": 4, "attack": 0.005, "release": 0.12, "makeup": 2}}}])
        if lv < lm - 1:
            boost = round(min(9.0, lm - lv + 1.5), 1)
            add("vocal_level", f"Raise {nm(v)} by {boost} dB", f"The voice is {lm - lv:.1f} LU quieter than the music.",
                [{"op": "insert_gain", "insert": v, "db": boost}])
        fm, sm = _band_spectrum(M, active)
        best, score = None, -1e9
        for lo, hi, c in ((200, 500, 320), (800, 1600, 1100), (1600, 3500, 2500), (3500, 6000, 4500)):
            s_ = min(_band(fv, sv, lo, hi), _band(fm, sm, lo, hi))
            if s_ > score:
                best, score = c, s_
        loud = max(music, key=lambda i: lufs(stems[i]))
        if not has(loud, "eq"):
            add(f"carve_{loud}", f"EQ {nm(loud)} -3 dB at {best} Hz", "That band is where the voice and the music compete most.",
                [{"op": "add_fx", "insert": loud, "fx": {"type": "eq", "params": {"mid_freq": best, "mid_gain": -3, "mid_q": 1.2}}}])
        if abs(lv - lm) < 4 and not has(loud, "ducker"):
            add(f"duck_{loud}", f"Duck {nm(loud)} under the voice", "Words get buried when both play at full level.",
                [{"op": "add_fx", "insert": loud, "fx": {"type": "ducker", "params": {"source": v, "amount": 3, "attack": 0.01, "release": 0.3}}}])
        if not has(v, "reverb"):
            add("verb_vocal", f"Light reverb on {nm(v)}", "A dry voice sounds pasted on top of the beat.",
                [{"op": "add_fx", "insert": v, "fx": {"type": "reverb", "params": {"decay": 1.6, "mix": 0.14}}}])
    else:
        ranked = sorted(ins, key=lambda i: -lufs(stems[i]))
        if len(ranked) > 1 and lufs(stems[ranked[0]]) - lufs(stems[ranked[1]]) > 6:
            i = ranked[0]
            add(f"tame_{i}", f"Lower {nm(i)} by 3 dB", "It is much louder than everything else.", [{"op": "insert_gain", "insert": i, "db": -3}])
        for i in ins:
            n = nm(i).lower()
            if not any(k in n for k in ("kick", "808", "bass", "sub")) and not has(i, "eq"):
                fv, sv = _band_spectrum(stems[i], np.ones(10**6, bool))
                if _band(fv, sv, 20, 120) > _band(fv, sv, 120, 2000) - 15:
                    add(f"lowcut_{i}", f"Low cut on {nm(i)} at 120 Hz", "Keeps the low end clear for kick and bass.",
                        [{"op": "add_fx", "insert": i, "fx": {"type": "eq", "params": {"hp": 120}}}])
                    break
    if stats["mix_peak_db"] > -1:
        add("headroom", "Lower the master by 3 dB", f"The mix peaks at {stats['mix_peak_db']} dBFS and may clip.",
            [{"op": "insert_gain", "insert": 0, "db": -3}])
    summary = f"{len(sug)} suggestions" + (f" · {nm(vocals[0])} vs the music" if vocals and music else "")
    return {"summary": summary, "suggestions": sug, "stats": stats}


def apply_actions(d: dict, actions: list[dict]) -> None:
    """Applied by the engine for MCP; the window applies the same actions itself."""
    from .project import uid
    for a in actions:
        ins = d["mixer"][int(a["insert"])]
        if a["op"] == "add_fx":
            ins["fx"].append({"id": uid(), "type": a["fx"]["type"], "params": dict(a["fx"].get("params", {})), "enabled": True})
        elif a["op"] == "insert_gain":
            ins["vol_db"] = round(float(ins.get("vol_db", 0)) + float(a["db"]), 1)


# ================================================================ mastering & export
def finish_export(job, folder, name: str, wav: str, master: bool, target_lufs: float = -14.0, reference: str | None = None) -> dict:
    import pedalboard as pb
    from .vst import read_audio, write_wav
    y = read_audio(wav)
    nz = np.where(np.abs(y).max(axis=0) > 1e-4)[0]
    if len(nz):
        y = y[:, : min(y.shape[1], nz[-1] + SR // 2)]
    before = lufs(y)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    out_dir = folder / "exports"
    base = name.replace(" ", "_")
    if not master:
        f = out_dir / f"{base}_mix_{stamp}.wav"
        write_wav(f, y, 24)
        out = y
    else:
        job.update(0.4, "Mastering")
        if reference:
            import matchering as mg
            pre = out_dir / f"_pre_{stamp}.wav"
            write_wav(pre, y, 24)
            f = out_dir / f"{base}_master_{stamp}.wav"
            mg.process(target=str(pre), reference=reference, results=[mg.pcm24(str(f))])
            pre.unlink(missing_ok=True)
            out = read_audio(str(f))
        else:
            z = pb.Pedalboard([pb.HighpassFilter(cutoff_frequency_hz=25),
                               pb.Compressor(threshold_db=-18, ratio=1.6, attack_ms=30, release_ms=250)])(y, SR)
            out = z
            for _ in range(3):
                z = z * 10 ** ((target_lufs - lufs(out)) / 20)
                out = pb.Limiter(threshold_db=-1.0, release_ms=80)(z, SR)
                if abs(lufs(out) - target_lufs) < 0.3:
                    break
            out = np.clip(out, -0.891, 0.891)
            f = out_dir / f"{base}_master_{stamp}.wav"
            write_wav(f, out, 24)
    return {"file": str(f), "rel": f"exports/{f.name}", "before_lufs": round(before, 1),
            "after_lufs": round(lufs(out), 1), "peak_db": round(peak_db(out), 1)}


# ================================================================ ACE-Step engine
# Musi-Co runs ACE-Step's own API server as a child process and talks to it over HTTP.
# What can go wrong on a normal laptop, and what this section does about it:
#  - the models (about 10 GB) are downloaded once, as their own step with a real progress bar,
#    never hidden inside "Generating..." (ACE-Step would otherwise fetch them silently on the first request);
#  - the server is started with the models loaded right away, so Generate only runs when the engine is ready;
#  - the 5 Hz language model is off by default (Musi-Co never asks it to "think"), which saves memory;
#  - the server is started from the engine's own Python (no "uv run", which re-syncs and can wait on uv's lock),
#    and stopped with its whole process tree, so Stop really frees the GPU and system memory;
#  - generation shows the engine's own stage and progress, notices when the engine dies or stops moving,
#    and says why instead of leaving the bar stuck;
#  - a check of the computer (NVIDIA GPU seen by PyTorch, VRAM, free memory, disk) is one click away.
ACE_DIR = ENGINES / "ACE-Step-1.5"
ACE_ZIP = "https://codeload.github.com/ACE-Step/ACE-Step-1.5/zip/refs/heads/main"
ACE_CKPT = ACE_DIR / "checkpoints"
ACE_MAIN_REPO = "ACE-Step/Ace-Step1.5"
ACE_COMPONENTS = ("acestep-v15-turbo", "vae", "Qwen3-Embedding-0.6B", "acestep-5Hz-lm-1.7B")
_WEIGHT_FILES = ("model.safetensors", "model.safetensors.index.json", "pytorch_model.bin", "pytorch_model.bin.index.json",
                 "diffusion_pytorch_model.safetensors", "diffusion_pytorch_model.safetensors.index.json",
                 "diffusion_pytorch_model.bin", "diffusion_pytorch_model.bin.index.json")
ACE_MODELS_GB = 10.0          # rough size of ACE-Step/Ace-Step1.5 when the hub cannot be asked
ACE_LOG = LOGS / "ace-step.log"
STALL_SECONDS = 420           # no progress, no new log line, for this long = the engine is stuck
_ace_proc: subprocess.Popen | None = None
_ace_log_fh = None
_ace_busy: str | None = None  # "install", "models" or "repair" while one of them runs
_ace_lock = threading.Lock()
_last_diag: dict | None = None
_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0
ACE_TMP = ACE_DIR / ".cache" / "acestep" / "tmp"
_gen_lock = threading.Lock()  # one generation at a time: a second one waits instead of fighting for memory
_gen_waiting = 0
_ace_plan: dict = {}          # how the engine was started (memory plan), shown in the Co-pilot


def ace_port() -> int:
    return int(load_settings().get("ace_port", 8001))


def ace_url(path: str) -> str:
    return f"http://127.0.0.1:{ace_port()}{path}"


def _venv_python() -> Path | None:
    for p in (ACE_DIR / ".venv" / "Scripts" / "python.exe", ACE_DIR / ".venv" / "bin" / "python"):
        if p.exists():
            return p
    return None


def ace_models_ready() -> bool:
    """Same test ACE-Step makes before it decides to download the main model again."""
    return all(any((ACE_CKPT / c / f).exists() for f in _WEIGHT_FILES) for c in ACE_COMPONENTS)


def _log_tail(chars: int = 1500) -> str:
    try:
        return ACE_LOG.read_text("utf-8", errors="ignore")[-chars:] if ACE_LOG.exists() else ""
    except Exception:
        return ""


def _log_size() -> int:
    try:
        return ACE_LOG.stat().st_size
    except Exception:
        return 0


def _last_lines(n: int = 6) -> str:
    lines = [l for l in _log_tail(4000).splitlines() if l.strip()]
    return "\n".join(lines[-n:])


def _health() -> dict | None:
    try:
        r = httpx.get(ace_url("/health"), timeout=1.5)
        if r.status_code != 200:
            return None
        j = r.json()
        return j.get("data") if isinstance(j, dict) and isinstance(j.get("data"), dict) else (j if isinstance(j, dict) else {})
    except Exception:
        return None


def ace_status() -> dict:
    installed = (ACE_DIR / "pyproject.toml").exists() and (ACE_DIR / ".venv").exists()
    h = _health()
    running = h is not None
    alive = _ace_proc is not None and _ace_proc.poll() is None
    crashed = _ace_proc is not None and not alive and not running
    return {"installed": installed, "running": running, "starting": alive and not running,
            "crashed": crashed, "exit_code": _ace_proc.returncode if crashed else None,
            "models_ready": ace_models_ready(), "busy": _ace_busy,
            "models_loaded": bool(h.get("models_initialized", True)) if h else False,
            "log": _log_tail(), "folder": str(ACE_DIR), "uv": bool(find_uv()), "diag": _last_diag,
            "plan": _ace_plan if (alive or running) else {}, "generating": _gen_lock.locked(), "waiting": _gen_waiting}


class _Busy:
    def __init__(self, what: str):
        self.what = what

    def __enter__(self):
        global _ace_busy
        with _ace_lock:
            if _ace_busy:
                raise RuntimeError("The AI engine is already busy with: " + _ace_busy + ". Wait for it to finish.")
            _ace_busy = self.what

    def __exit__(self, *a):
        global _ace_busy
        _ace_busy = None


def _uv_env() -> dict:
    env = dict(os.environ)
    env.setdefault("UV_LOCK_TIMEOUT", "1800")  # torch is ~3 GB; a slow disk or antivirus can hold uv's lock for a while
    env["PYTHONUTF8"] = "1"
    return env


def _run_logged(job, cmd: list[str], lo: float, hi: float, fail: str):
    with open(ACE_LOG, "a", encoding="utf-8") as log:
        log.write(f"\n=== Musi-Co: {' '.join(cmd[1:])} ({time.ctime()}) ===\n")
        p = subprocess.Popen(cmd, cwd=ACE_DIR, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=_uv_env(),
                             text=True, encoding="utf-8", errors="ignore", creationflags=_NO_WINDOW)
        n = 0
        for line in p.stdout:
            log.write(line)
            log.flush()
            n += 1
            job.update(min(hi, lo + (hi - lo) * n / 400), line.strip()[:120])
        if p.wait() != 0:
            last = _last_lines(4)
            if "lock" in last.lower():
                fail += " Another uv was still running. Close other installs (or restart the computer) and try again."
            raise RuntimeError(fail + ("\n" + last if last else ""))


def ace_install(job, repair: bool = False) -> dict:
    uv = find_uv()
    if not uv:
        raise RuntimeError("uv was not found. Reinstall Musi-Co.")
    ace_stop()
    with _Busy("repair" if repair else "install"):
        if not (ACE_DIR / "pyproject.toml").exists():
            z = DOWNLOADS / "ace-step.zip"
            job.update(0.01, "Downloading ACE-Step code")
            with httpx.stream("GET", ACE_ZIP, follow_redirects=True, timeout=None) as r:
                r.raise_for_status()
                with open(z, "wb") as f:
                    for ch in r.iter_bytes(1 << 16):
                        f.write(ch)
            tmp = ENGINES / "_ace_tmp"
            shutil.rmtree(tmp, ignore_errors=True)
            with zipfile.ZipFile(z) as zz:
                zz.extractall(tmp)
            inner = next(tmp.iterdir())
            keep = ACE_DIR / "checkpoints"
            if keep.exists():  # never throw away downloaded models when the code is replaced
                shutil.move(str(keep), str(ENGINES / "_ace_ckpt_keep"))
            shutil.rmtree(ACE_DIR, ignore_errors=True)
            shutil.move(str(inner), str(ACE_DIR))
            if (ENGINES / "_ace_ckpt_keep").exists():
                shutil.move(str(ENGINES / "_ace_ckpt_keep"), str(keep))
            shutil.rmtree(tmp, ignore_errors=True)
            z.unlink(missing_ok=True)
        if repair:
            job.update(0.05, "Reinstalling PyTorch for NVIDIA GPUs (about 3 GB)")
            _run_logged(job, [uv, "sync", "--reinstall-package", "torch", "--reinstall-package", "torchaudio",
                              "--reinstall-package", "torchvision"], 0.05, 0.9, "Reinstalling PyTorch failed.")
        else:
            job.update(0.1, "Installing PyTorch and ACE-Step (several GB, this takes a while)")
            _run_logged(job, [uv, "sync"], 0.1, 0.45, "Installing ACE-Step failed. See the log in Settings › AI engine.")
            _download_models(job, 0.45, 0.97)
    job.update(0.98, "Checking your GPU")
    try:
        ace_diagnose()
    except Exception:
        pass
    return ace_status()


def ace_prepare_models(job) -> dict:
    with _Busy("models"):
        _download_models(job, 0.0, 1.0)
    return ace_status()


def _adopt_hub_copy():
    """Older Musi-Co put the Model hub copy of ACE-Step in models/; ACE-Step looks in its own checkpoints/."""
    old = MODELS / ACE_MAIN_REPO.replace("/", "__")
    if not old.exists():
        return
    ACE_CKPT.mkdir(parents=True, exist_ok=True)
    for c in ACE_COMPONENTS:
        src, dst = old / c, ACE_CKPT / c
        if src.is_dir() and any((src / f).exists() for f in _WEIGHT_FILES) and not any((dst / f).exists() for f in _WEIGHT_FILES):
            shutil.rmtree(dst, ignore_errors=True)
            shutil.move(str(src), str(dst))
    if ace_models_ready():
        shutil.rmtree(old, ignore_errors=True)


def _fmt_eta(s: float) -> str:
    return f"about {int(s // 60) + 1} min left" if s >= 60 else "less than a minute left"


# ================================================================ downloads
# A download runs as its own process (musico/hf_fetch.py), so Stop ends it at once and a try that stops moving
# is closed and started again. Hugging Face keeps what already arrived, so each try goes on where the last stopped.
HF_FETCH_LOG = LOGS / "downloads.log"
FETCH_STALL = 120      # seconds without a new byte on disk before a try is closed and started again
FETCH_TRIES = 6
FETCH_WAIT = 10        # seconds before the 2nd try; it grows with each try, up to a minute
_fetching: dict[str, subprocess.Popen] = {}   # repo -> its download process


def _python_cli() -> str:
    return sys.executable.replace("pythonw.exe", "python.exe")


def _fetch_env() -> dict:
    env = dict(os.environ)
    root = str(Path(__file__).resolve().parent.parent)
    env["PYTHONPATH"] = root + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    env.update({"PYTHONUNBUFFERED": "1", "HF_HUB_DISABLE_PROGRESS_BARS": "1", "HF_HUB_DISABLE_TELEMETRY": "1",
                "HF_HUB_DOWNLOAD_TIMEOUT": "60", "HF_HUB_ETAG_TIMEOUT": "30",
                # no hidden multi-GB chunk cache next to the model: the model folder is the only copy
                "HF_XET_CHUNK_CACHE_SIZE_BYTES": "0"})
    return env


def _end(p: subprocess.Popen):
    _kill_tree(p.pid)
    try:
        p.wait(10)
    except Exception:
        try:
            p.kill()
        except Exception:
            pass


@atexit.register
def _stop_downloads():
    for p in list(_fetching.values()):
        _end(p)


def _tail_file(path: Path, chars: int = 800) -> str:
    try:
        return path.read_text("utf-8", errors="ignore")[-chars:]
    except Exception:
        return ""


def _fetch_error(err: str) -> tuple[str, bool]:
    """Plain words for a failed try, and whether another try can help."""
    e = (err or "").lower()
    if "no space left" in e or "errno 28" in e or "enospc" in e or "disk full" in e:
        return "the disk is full.", False
    if "repositorynotfound" in e or ("404" in e and "not found" in e):
        return "this model was not found on Hugging Face (the name may be wrong, or the model is private).", False
    if "gatedrepo" in e or " 401" in e or " 403" in e or "unauthorized" in e:
        return "this model asks you to sign in and accept its terms on the Hugging Face website first.", False
    if "429" in e or "too many requests" in e:
        return "Hugging Face asked Musi-Co to slow down.", True
    if "timeout" in e or "timed out" in e:
        return "the connection timed out.", True
    if any(w in e for w in ("connect", "getaddrinfo", "name or service", "network", "offline", "localentrynotfound",
                            "remotedisconnected", "incompleteread", "ssl")):
        return "the internet connection dropped or is off.", True
    if "winerror 32" in e or "being used by another process" in e or "permission" in e:
        return "a file was in use by another program (often an antivirus scan).", True
    last = [l for l in (err or "").splitlines() if l.strip()]
    return ((last[-1] if last else "it stopped without saying why")[:200].rstrip(".") + "."), True


def _fetch(job, repo: str, dest: Path, allow, lo: float, hi: float, total: int, label: str):
    """Download repo into dest: a real bar, Stop, and new tries on its own when it stalls or the connection drops."""
    if repo in _fetching:
        raise RuntimeError(f"{label[:1].upper() + label[1:]} is already downloading.")
    job.allow_cancel()
    dest.mkdir(parents=True, exist_ok=True)
    HF_FETCH_LOG.parent.mkdir(parents=True, exist_ok=True)
    DOWNLOADS.mkdir(parents=True, exist_ok=True)
    res = DOWNLOADS / f"fetch_{repo.replace('/', '__')}.json"
    stop_msg = f"Download of {label} stopped. What arrived is kept: press Download to go on where it stopped."
    hist: list[tuple[float, int]] = []
    for tries in range(1, FETCH_TRIES + 1):
        res.unlink(missing_ok=True)
        arg = json.dumps({"repo": repo, "dest": str(dest), "allow": allow, "result": str(res)})
        with open(HF_FETCH_LOG, "a", encoding="utf-8") as log:
            log.write(f"\n== {time.ctime()} {repo}, try {tries}\n")
            log.flush()
            p = subprocess.Popen([_python_cli(), "-m", "musico.hf_fetch", arg], env=_fetch_env(), stdout=log,
                                 stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, creationflags=_NO_WINDOW)
        _fetching[repo] = p
        last, moved_at, stalled = -1, time.time(), False
        try:
            while p.poll() is None:
                if job.cancelled:
                    _end(p)
                    raise Cancelled(stop_msg)
                size, now = _dir_size(dest), time.time()
                if size != last:
                    last, moved_at = size, now
                elif now - moved_at > FETCH_STALL:
                    stalled = True
                    _end(p)
                    break
                hist.append((now, size))
                hist = [x for x in hist if now - x[0] <= 15]
                speed = (hist[-1][1] - hist[0][1]) / max(1e-6, hist[-1][0] - hist[0][0]) if len(hist) > 1 else 0
                msg = f"Downloading {label}: {size / 1e9:.1f}" + (f" / {total / 1e9:.1f} GB" if total else " GB")
                if speed > 1e5:
                    msg += f" · {speed / 1e6:.1f} MB/s"
                    if total:
                        msg += " · " + _fmt_eta(max(0, total - size) / speed)
                elif now - moved_at > 20:
                    msg += f" · waiting for the server ({int(now - moved_at)} s)"
                if tries > 1:
                    msg += f" · try {tries} of {FETCH_TRIES}"
                job.update(lo + (hi - lo) * min(1.0, size / total) * 0.99 if total else None, msg)
                time.sleep(1)
        finally:
            _fetching.pop(repo, None)
        try:
            out = json.loads(res.read_text())
        except Exception:
            out = {}
        res.unlink(missing_ok=True)
        if out.get("done"):
            return
        if stalled:
            why, again = f"nothing new arrived for {FETCH_STALL // 60} minutes.", True
        else:
            why, again = _fetch_error(out.get("error") or _tail_file(HF_FETCH_LOG))
        if not again or tries == FETCH_TRIES:
            raise RuntimeError(f"Downloading {label} failed: {why} What arrived is kept, so pressing Download again "
                               "goes on where it stopped.")
        wait = min(60, FETCH_WAIT * tries)
        for left in range(wait, 0, -1):
            if job.cancelled:
                raise Cancelled(stop_msg)
            job.update(None, f"Download paused: {why} Trying again in {left} s (try {tries + 1} of {FETCH_TRIES}).")
            time.sleep(1)


def _download_models(job, lo: float, hi: float, force: bool = False):
    _adopt_hub_copy()
    if ace_models_ready() and not force:
        (ACE_CKPT / ".musico_done").write_text(time.ctime())
        return
    ACE_CKPT.mkdir(parents=True, exist_ok=True)
    job.update(lo, "Asking Hugging Face for the model size")
    try:
        total = model_info(ACE_MAIN_REPO)["size_bytes"]
    except Exception:
        total = 0
    have = _dir_size(ACE_CKPT)
    need = (total or ACE_MODELS_GB * 1e9) - have
    free = shutil.disk_usage(ACE_DIR).free
    if need > 0 and free < need + 1e9:
        raise RuntimeError(f"Not enough disk space for the AI models: they need about {need / 1e9:.1f} GB more, "
                           f"and the drive of {ACE_DIR} has {free / 1e9:.1f} GB free.")
    _fetch(job, ACE_MAIN_REPO, ACE_CKPT, None, lo, hi, total, "the AI models (once)")
    if not ace_models_ready():
        raise RuntimeError("The AI models downloaded, but some parts are missing. Press Download again to finish them, "
                           "or Check in the Model hub to find the broken files.")
    (ACE_CKPT / ".musico_done").write_text(time.ctime())
    job.update(hi, "AI models downloaded")


def ace_start() -> dict:
    global _ace_proc, _ace_log_fh
    if _ace_busy:
        raise RuntimeError("Wait for the AI engine " + {"models": "model download", "repair": "repair"}.get(_ace_busy, "install") + " to finish.")
    if _health() is not None:
        return ace_status()
    if _ace_proc is not None and _ace_proc.poll() is None:
        return ace_status()
    if not (ACE_DIR / "pyproject.toml").exists() or not (ACE_DIR / ".venv").exists():
        raise RuntimeError("Install the AI engine first.")
    if not ace_models_ready():
        raise RuntimeError("Download the AI models first (the button above).")
    _kill_port_owner(ace_port())
    s = load_settings()
    plan = memory_plan(s)
    env = dict(os.environ)
    env.update({
        "PYTHONUNBUFFERED": "1", "PYTHONIOENCODING": "utf-8", "PYTHONUTF8": "1",  # live log lines, any language
        "ACESTEP_PROJECT_ROOT": str(ACE_DIR),
        "ACESTEP_NO_INIT": "false",           # load the models now, so Generate never waits on a silent download
        "ACESTEP_INIT_LLM": "true" if s.get("ace_use_lm") else "false",
        "ACESTEP_SAVE_MEMORY": "1",
        "TOKENIZERS_PARALLELISM": "false",
        "ACESTEP_TMPDIR": str(ACE_TMP),       # a known place, so Stop and Free memory can clean it
    })
    env.update(plan["env"])
    env.pop("ACESTEP_CHECKPOINTS_DIR", None)
    py = _venv_python()
    uv = find_uv()
    if py:
        cmd = [str(py), "-m", "acestep.api_server", "--port", str(ace_port())]
    elif uv:
        cmd = [uv, "run", "--no-sync", "acestep-api", "--port", str(ace_port())]
    else:
        raise RuntimeError("The AI engine's Python was not found. Press Repair engine.")
    if _ace_log_fh:
        try:
            _ace_log_fh.close()
        except Exception:
            pass
    _ace_log_fh = open(ACE_LOG, "a", encoding="utf-8")
    _ace_log_fh.write(f"\n=== Musi-Co started the engine ({time.ctime()}) · {plan['label']} · "
                      + " ".join(f"{k}={v}" for k, v in plan["env"].items()) + " ===\n")
    _ace_log_fh.flush()
    _ace_proc = subprocess.Popen(cmd, cwd=ACE_DIR, env=env, stdout=_ace_log_fh, stderr=subprocess.STDOUT,
                                 creationflags=_NO_WINDOW)
    _ace_plan.clear()
    _ace_plan.update(plan)
    return ace_status()


def _vram_total() -> int:
    t = (_last_diag or {}).get("torch") or {}
    if t.get("vram_total"):
        return int(t["vram_total"])
    nv = (_last_diag or {}).get("nvidia")
    if nv is None:
        nv = _nvidia_smi()
    return int(nv[0]["vram_total"]) if nv else 0


def memory_plan(s: dict | None = None, ram_free: int | None = None, vram_total: int | None = None) -> dict:
    """How to run ACE-Step on this computer right now.
    Small GPU: models visit the GPU one at a time (ACE-Step's own advice for 4-8 GB cards).
    Little free memory: the audio is decoded in smaller pieces, so the last step needs less memory at once."""
    s = s if s is not None else load_settings()
    mode = s.get("ai_memory_mode", "auto")
    if ram_free is None:
        ram_free = _ram()[1]
    if vram_total is None:
        vram_total = _vram_total()
    env: dict[str, str] = {}
    notes: list[str] = []
    if mode == "normal":
        return {"mode": mode, "label": "Normal", "env": env, "notes": ["ACE-Step's own defaults."]}
    small_gpu = mode == "low" or (0 < vram_total <= 8.5 * 2**30)
    tight = mode == "low" or (0 < ram_free < 6 * 2**30)
    if small_gpu:
        env["ACESTEP_OFFLOAD_TO_CPU"] = "true"
        env["ACESTEP_OFFLOAD_DIT_TO_CPU"] = "true"
        notes.append((f"Your GPU has {vram_total / 2**30:.0f} GB, so " if vram_total else "")
                     + "the models go to the GPU one at a time, so they never overflow it.")
    if tight or small_gpu:
        chunk = 64 if tight else 128
        env["ACESTEP_VAE_DECODE_CHUNK_SIZE"] = str(chunk)
        notes.append(f"The audio is decoded in small pieces ({chunk})" + (", because memory is short." if tight else "."))
    label = "Low memory" if (small_gpu or tight) else "Normal"
    if mode == "auto":
        label += " (automatic)"
    return {"mode": mode, "label": label, "env": env, "notes": notes or ["ACE-Step's own defaults."]}


def _kill_tree(pid: int):
    if sys.platform == "win32":
        subprocess.run(["taskkill", "/PID", str(pid), "/T", "/F"], capture_output=True, creationflags=_NO_WINDOW)
    else:
        try:
            os.kill(pid, 15)
        except Exception:
            pass


def _kill_port_owner(port: int):
    """An engine left over from an earlier run (or a crash) keeps the port, the GPU and gigabytes of memory."""
    if sys.platform != "win32":
        return
    try:
        out = subprocess.run(["netstat", "-ano", "-p", "TCP"], capture_output=True, text=True, creationflags=_NO_WINDOW).stdout
    except Exception:
        return
    pids = set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) >= 5 and parts[1].endswith(f":{port}") and parts[3].upper() == "LISTENING":
            pids.add(parts[4])
    for pid in pids:
        try:
            info = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True,
                                  text=True, creationflags=_NO_WINDOW).stdout.lower()
        except Exception:
            continue
        if "python" in info or "acestep" in info or "uv.exe" in info:
            _kill_tree(int(pid))


def ace_stop() -> dict:
    global _ace_proc
    if _ace_proc and _ace_proc.poll() is None:
        _kill_tree(_ace_proc.pid)
        try:
            _ace_proc.wait(10)
        except Exception:
            _ace_proc.kill()
    elif _health() is not None:
        _kill_port_owner(ace_port())
    _ace_proc = None
    _ace_plan.clear()
    clean_ace_tmp()
    return ace_status()


def clean_ace_tmp() -> int:
    """Delete what ACE-Step left in its temp folder (finished or half-made audio). Only while it is stopped."""
    if _health() is not None or (_ace_proc is not None and _ace_proc.poll() is None):
        return 0
    freed = 0
    if ACE_TMP.exists():
        for f in list(ACE_TMP.rglob("*")):
            if f.is_file():
                try:
                    n = f.stat().st_size
                    f.unlink()
                    freed += n
                except OSError:
                    pass
    return freed


# ---------------------------------------------------------------- check of the computer
_DIAG_SCRIPT = r"""
import json, sys
o = {"python": sys.version.split()[0]}
try:
    import torch
    o["torch"] = torch.__version__
    o["cuda_build"] = torch.version.cuda
    o["cuda"] = bool(torch.cuda.is_available())
    if o["cuda"]:
        p = torch.cuda.get_device_properties(0)
        o["gpu"] = p.name
        o["vram_total"] = p.total_memory
        f, t = torch.cuda.mem_get_info(0)
        o["vram_free"] = f
        o["bf16"] = bool(torch.cuda.is_bf16_supported())
except Exception as e:
    o["error"] = repr(e)[:300]
print("MUSICO_DIAG" + json.dumps(o))
"""


def _ram() -> tuple[int, int]:
    """(total, available) bytes of system memory, without extra packages."""
    try:
        if sys.platform == "win32":
            import ctypes

            class MS(ctypes.Structure):
                _fields_ = [("dwLength", ctypes.c_ulong), ("dwMemoryLoad", ctypes.c_ulong),
                            ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                            ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                            ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                            ("ullAvailExtendedVirtual", ctypes.c_ulonglong)]
            m = MS()
            m.dwLength = ctypes.sizeof(MS)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
            return int(m.ullTotalPhys), int(m.ullAvailPhys)
        info = {}
        for line in Path("/proc/meminfo").read_text().splitlines():
            k, v = line.split(":", 1)
            info[k] = int(v.split()[0]) * 1024
        return info.get("MemTotal", 0), info.get("MemAvailable", 0)
    except Exception:
        return 0, 0


def _nvidia_smi() -> list[dict]:
    exe = shutil.which("nvidia-smi")
    if not exe and sys.platform == "win32":
        cand = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "nvidia-smi.exe"
        exe = str(cand) if cand.exists() else None
    if not exe:
        return []
    try:
        out = subprocess.run([exe, "--query-gpu=name,memory.total,memory.used,driver_version,utilization.gpu",
                              "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=15,
                             creationflags=_NO_WINDOW).stdout
    except Exception:
        return []
    gpus = []
    for line in out.strip().splitlines():
        p = [x.strip() for x in line.split(",")]
        if len(p) >= 5:
            try:
                gpus.append({"name": p[0], "vram_total": int(float(p[1])) * 2**20, "vram_used": int(float(p[2])) * 2**20,
                             "driver": p[3], "util": int(float(p[4]))})
            except ValueError:
                pass
    return gpus


def diag_warnings(d: dict) -> list[str]:
    """Plain-language findings from a diagnose() result (kept separate so it can be tested)."""
    w = []
    t = d.get("torch") or {}
    nv = d.get("nvidia") or []
    if t.get("error"):
        w.append("The engine's PyTorch would not load (" + t["error"][:120] + "). Press Repair engine.")
    elif t and not t.get("cuda"):
        if nv:
            w.append(f"PyTorch in the AI engine can't use your {nv[0]['name']}, so it would run on the processor "
                     "(very slow). Press Repair engine. If it stays, update the NVIDIA driver from nvidia.com.")
        else:
            w.append("No NVIDIA GPU was found. ACE-Step would run on the processor, which is very slow.")
    vt = t.get("vram_total") or (nv[0]["vram_total"] if nv else 0)
    if vt and vt < 7.5 * 2**30:
        w.append(f"Your GPU has {vt / 2**30:.0f} GB. The engine keeps the model in system memory and moves it to the GPU "
                 "step by step: it works, but it needs about 7 GB of free system memory.")
    tot, av = d.get("ram_total", 0), d.get("ram_free", 0)
    if tot and av < 6 * 2**30:
        w.append(f"Only {av / 2**30:.1f} GB of {tot / 2**30:.0f} GB memory is free. Close the browser and other big apps "
                 "before generating, or Windows will swap to disk and generation can take forever.")
    if not d.get("models_ready") and d.get("disk_free", 1e12) < 12e9:
        w.append(f"The AI models need about 10 GB, and the drive has {d['disk_free'] / 1e9:.0f} GB free.")
    return w


def ace_diagnose() -> dict:
    global _last_diag
    d: dict = {"time": time.time()}
    d["ram_total"], d["ram_free"] = _ram()
    try:
        d["disk_free"] = shutil.disk_usage(ACE_DIR if ACE_DIR.exists() else ENGINES).free
    except Exception:
        d["disk_free"] = 0
    d["nvidia"] = _nvidia_smi()
    d["models_ready"] = ace_models_ready()
    d["running"] = _health() is not None
    py = _venv_python()
    if py:
        try:
            out = subprocess.run([str(py), "-c", _DIAG_SCRIPT], cwd=ACE_DIR, capture_output=True, text=True,
                                 timeout=120, creationflags=_NO_WINDOW).stdout
            line = next((l for l in out.splitlines() if l.startswith("MUSICO_DIAG")), "")
            d["torch"] = json.loads(line[len("MUSICO_DIAG"):]) if line else {"error": "no answer from the engine's Python"}
        except subprocess.TimeoutExpired:
            d["torch"] = {"error": "the engine's Python took more than 2 minutes to load PyTorch"}
        except Exception as e:
            d["torch"] = {"error": str(e)}
    d["warnings"] = diag_warnings(d)
    _last_diag = d
    return d


# ---------------------------------------------------------------- generation
def _clean(text: str) -> str:
    import re
    text = re.sub(r"\x1b\[[0-9;]*m", "", text or "").strip()
    text = re.sub(r"^\d{4}-\d\d-\d\d[ T][\d:.,]+\s*\|?\s*\w*\s*\|?\s*[\w.:]*\s*-?\s*", "", text)
    return text.splitlines()[-1].strip()[:90] if text else ""


def _parse_item(item) -> tuple[int, float, str, str]:
    """(status, progress 0..1, stage text, error) from one /query_result entry."""
    if not isinstance(item, dict):
        return 0, 0.0, "", ""
    st = item.get("status")
    try:
        st = int(st)
    except (TypeError, ValueError):
        st = 0
    res = item.get("result")
    try:
        res = json.loads(res) if isinstance(res, str) else res
    except Exception:
        res = None
    first = res[0] if isinstance(res, list) and res and isinstance(res[0], dict) else (res if isinstance(res, dict) else {})
    try:
        prog = float(first.get("progress") or 0)
    except (TypeError, ValueError):
        prog = 0.0
    stage = _clean(str(item.get("progress_text") or "")) or str(first.get("stage") or "")
    return st, max(0.0, min(1.0, prog)), stage, str(first.get("error") or "")


def _stop_running_generation(job, restart: bool = True):
    """ACE-Step has no cancel: close the engine (that ends every task in it and frees its memory),
    clean its temp folder, then start it again so the next Generate works."""
    job.update(None, "Stopping: closing the AI engine")
    ace_stop()
    if restart:
        try:
            ace_start()
        except Exception:
            pass


def ace_generate(job, store, prompt: str, lyrics: str = "", duration: float = 60, bpm: float | None = None,
                 key: str = "", instrumental: bool = True, language: str = "en", start_beat: float = 0) -> dict:
    global _gen_waiting
    job.allow_cancel()
    _gen_waiting += 1
    try:
        while not _gen_lock.acquire(timeout=1):
            if job.cancelled:
                raise Cancelled("Stopped before it started")
            job.update(0.01, "Waiting for the generation before it to finish")
    finally:
        _gen_waiting -= 1
    try:
        return _generate(job, store, prompt, lyrics, duration, bpm, key, instrumental, language, start_beat)
    finally:
        _gen_lock.release()


def _wait_for_memory(job, need: int = int(1.5 * 2**30), limit: float = 90):
    """When almost no memory is free, wait a little for it (other apps closing) instead of pushing Windows into swap."""
    t0 = time.time()
    while time.time() - t0 < limit:
        tot, av = _ram()
        if not tot or av >= need:
            return
        if job.cancelled:
            raise Cancelled("Stopped before it started")
        job.update(0.02, f"Waiting for free memory: {av / 2**30:.1f} GB free. Close a big app, or press Free memory")
        time.sleep(2)


def _generate(job, store, prompt, lyrics, duration, bpm, key, instrumental, language, start_beat) -> dict:
    if _health() is None:
        if _ace_proc is not None and _ace_proc.poll() is None:
            raise RuntimeError("The AI engine is still loading the models. Generate again when the Co-pilot says it is ready.")
        raise RuntimeError("The AI engine is not running. Start it in the Co-pilot.")
    duration = max(10.0, min(600.0, float(duration)))
    payload = {"prompt": prompt, "lyrics": "[Instrumental]" if instrumental or not lyrics.strip() else lyrics,
               "audio_duration": duration, "audio_format": "wav", "batch_size": 1,
               "thinking": False, "inference_steps": 8, "vocal_language": language}
    if bpm:
        payload["bpm"] = int(bpm)
    if key:
        payload["key_scale"] = key
    _wait_for_memory(job)
    if job.cancelled:
        raise Cancelled("Stopped before it started")
    job.update(0.03, "Sending to ACE-Step")
    r = httpx.post(ace_url("/release_task"), json=payload, timeout=60).json()
    if r.get("code") not in (200, None) or not r.get("data"):
        raise RuntimeError(r.get("error") or "ACE-Step refused the request")
    tid = r["data"]["task_id"]
    t0 = last_move = time.time()
    sig = None
    fails = 0
    low_mem = False
    last_mem = 0.0
    item = None
    while True:
        if job.cancelled:
            _stop_running_generation(job)
            raise Cancelled("Generation stopped. The AI engine was restarted to free its memory.")
        el = time.time() - t0
        if _ace_proc is not None and _ace_proc.poll() is not None:
            raise RuntimeError(f"The AI engine closed during generation (exit code {_ace_proc.returncode}). "
                               "This is usually memory running out. Last lines of its log:\n" + _last_lines())
        try:
            q = httpx.post(ace_url("/query_result"), json={"task_id_list": [tid]}, timeout=30).json()
            fails = 0
        except Exception:
            fails += 1
            if fails >= 10:
                raise RuntimeError("The AI engine stopped answering. Press Stop engine, then Start engine, and try again.\n" + _last_lines())
            time.sleep(2)
            continue
        data = q.get("data") or []
        item = data[0] if isinstance(data, list) and data else data
        st, prog, stage, err = _parse_item(item)
        if st == 1:
            break
        if st == 2:
            raise RuntimeError("Generation failed: " + (err or stage or "ACE-Step gave no reason") + "\n" + _last_lines(4))
        now = time.time()
        s = (round(prog, 3), stage, _log_size())
        if s != sig:
            sig, last_move = s, now
        elif now - last_move > STALL_SECONDS:
            raise RuntimeError(f"Nothing moved for {STALL_SECONDS // 60} minutes, so Musi-Co stopped waiting. "
                               "Press Check my computer in the Co-pilot to see what is short. Last lines of the engine log:\n" + _last_lines())
        if el > 3600:
            raise RuntimeError("Generation took more than an hour, so Musi-Co stopped waiting.\n" + _last_lines())
        if now - last_mem > 10:
            last_mem = now
            tot, av = _ram()
            low_mem = bool(tot) and av < 0.6 * 2**30
        frac = 0.05 + 0.85 * prog if prog > 0 else min(0.3, 0.05 + el / (duration * 4 + 240))
        msg = (stage or "Generating") + f" · {int(el)} s"
        if low_mem:
            msg += " · memory almost full, close other apps"
        job.update(frac, msg)
        time.sleep(1.5)
    st, prog, stage, err = _parse_item(item)
    res = item.get("result")
    res = json.loads(res) if isinstance(res, str) else res
    first = res[0] if isinstance(res, list) and res else res
    url = (first or {}).get("file") if isinstance(first, dict) else None
    if not url:
        raise RuntimeError("ACE-Step finished but gave no audio file. " + (err or "") + "\n" + _last_lines(4))
    job.update(0.93, "Downloading the audio")
    fname = f"gen_{int(time.time())}.wav"
    dest = store.folder / "media" / fname
    try:
        with httpx.stream("GET", ace_url(url) if url.startswith("/") else url, timeout=None) as rr:
            rr.raise_for_status()
            with open(dest, "wb") as f:
                for ch in rr.iter_bytes(1 << 16):
                    if job.cancelled:
                        raise Cancelled("Generation stopped. Nothing was added.")
                    f.write(ch)
    except BaseException:
        dest.unlink(missing_ok=True)   # never leave half a file in the project
        raise
    from .project import add_audio
    from .vst import read_audio
    secs = read_audio(str(dest)).shape[1] / SR
    ch = store.edit(lambda d: add_audio(d, "media:" + fname, "AI " + (prompt[:20] or "music"), start_beat, secs))
    return {"channel": ch["id"], "file": fname}


# ---------------------------------------------------------------- free memory (Musi-Co's own only)
def _proc_rss(pid: int) -> int:
    """Memory a process uses, in bytes (0 when unknown)."""
    try:
        if sys.platform == "win32":
            out = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True,
                                 text=True, timeout=10, creationflags=_NO_WINDOW).stdout
            return _csv_kb(out.strip().splitlines()[0].split('","')[-1]) if out.strip().startswith('"') else 0
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1]) * 1024
    except Exception:
        pass
    return 0


def _csv_kb(field: str) -> int:
    digits = "".join(c for c in field if c.isdigit())
    return int(digits) * 1024 if digits else 0


def _engine_pid() -> int | None:
    return _ace_proc.pid if _ace_proc is not None and _ace_proc.poll() is None else None


def heavy_processes(n: int = 6) -> list[dict]:
    """The programs using the most memory, grouped by name. Read only: Musi-Co never closes other programs."""
    totals: dict[str, int] = {}
    try:
        if sys.platform == "win32":
            out = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True, text=True, timeout=15,
                                 creationflags=_NO_WINDOW).stdout
            for line in out.splitlines():
                parts = line.strip().strip('"').split('","')
                if len(parts) >= 5:
                    totals[parts[0]] = totals.get(parts[0], 0) + _csv_kb(parts[4])
        else:
            out = subprocess.run(["ps", "-eo", "rss=,comm="], capture_output=True, text=True, timeout=15).stdout
            for line in out.splitlines():
                p = line.split(None, 1)
                if len(p) == 2 and p[0].isdigit():
                    totals[p[1].strip()] = totals.get(p[1].strip(), 0) + int(p[0]) * 1024
    except Exception:
        return []
    top = sorted(totals.items(), key=lambda kv: -kv[1])[:n]
    return [{"name": k, "bytes": v} for k, v in top]


def _trim_own_memory():
    """Give memory this process no longer uses back to Windows (like a boost, but only for Musi-Co)."""
    import gc
    gc.collect()
    if sys.platform == "win32":
        try:
            import ctypes
            k = ctypes.windll.kernel32
            k.SetProcessWorkingSetSize(k.GetCurrentProcess(), ctypes.c_size_t(-1), ctypes.c_size_t(-1))
        except Exception:
            pass


def memory_report() -> dict:
    tot, av = _ram()
    eng = _engine_pid()
    return {"ram_total": tot, "ram_free": av, "musico": _proc_rss(os.getpid()),
            "engine": _proc_rss(eng) if eng else 0, "engine_running": eng is not None or _health() is not None,
            "generating": _gen_lock.locked(), "heavy": heavy_processes()}


def free_memory(close_engine: bool = False) -> dict:
    """Free what Musi-Co itself holds: finished jobs, its own unused memory, the AI engine's temp files,
    and (if asked, and nothing is generating) the AI engine with its models. Other programs are never touched."""
    from . import jobs
    before = _ram()[1]
    done = []
    if close_engine:
        if _gen_lock.locked():
            done.append("The AI engine was kept, because a generation is running. Stop it first.")
        elif _engine_pid() is not None or _health() is not None:
            ace_stop()
            done.append("Closed the AI engine and its models.")
    n = jobs.forget_finished()
    if n:
        done.append(f"Cleared {n} finished tasks.")
    freed = clean_ace_tmp()
    if freed:
        done.append(f"Deleted {freed / 2**20:.0f} MB of the engine's temporary audio.")
    _trim_own_memory()
    time.sleep(1.0)
    after = _ram()[1]
    rep = memory_report()
    rep.update({"before": before, "after": after, "done": done})
    return rep


# ================================================================ model hub
CURATED = [
    {"repo": "ACE-Step/Ace-Step1.5", "name": "ACE-Step 1.5 Turbo", "role": "Music generation", "cat": "Generate",
     "vram": "~4.7 GB", "license": "MIT", "note": "The model the Co-pilot uses (about 10 GB). Stored in the AI engine's folder."},
    {"repo": "ACE-Step/acestep-v15-xl-turbo", "name": "ACE-Step 1.5 XL Turbo", "role": "Music generation", "cat": "Generate",
     "vram": "12 GB+", "license": "MIT", "note": "Higher quality, needs a 12 GB+ GPU."},
    {"repo": "facebook/musicgen-small", "name": "MusicGen Small", "role": "Instrumental generation", "cat": "Generate",
     "vram": "~2 GB", "license": "CC-BY-NC 4.0", "note": "Non-commercial license."},
    {"repo": "lj1995/VoiceConversionWebUI", "name": "RMVPE pitch model", "role": "Pitch detection (autotune)", "cat": "Vocals",
     "vram": "CPU", "license": "MIT", "allow": ["rmvpe.pt"], "note": "Only the rmvpe.pt file is downloaded."},
]


_REPO_RE = re.compile(r"^[A-Za-z0-9][\w.-]*/[\w.-]+$")


def _safe_repo(repo: str) -> str:
    repo = (repo or "").strip()
    if not _REPO_RE.match(repo) or ".." in repo:
        raise ValueError(f"Not a Hugging Face model name: {repo!r} (it looks like owner/model).")
    return repo


def model_dir(repo: str) -> Path:
    if repo == ACE_MAIN_REPO:
        return ACE_CKPT
    return MODELS / _safe_repo(repo).replace("/", "__")


def _dir_size(p: Path) -> int:
    total = 0
    if p.exists():
        for f in p.rglob("*"):
            try:
                if f.is_file():
                    total += f.stat().st_size
            except OSError:  # a part that was just renamed or removed by the download
                pass
    return total


def _partial_bytes(d: Path) -> int:
    """Bytes of files that started downloading but did not finish (Hugging Face keeps them to go on later)."""
    dl = d / ".cache" / "huggingface" / "download"
    return sum(f.stat().st_size for f in dl.rglob("*.incomplete") if f.is_file()) if dl.exists() else 0


def _curated_allow(repo: str):
    return next((m.get("allow") for m in CURATED if m["repo"] == repo), None)


def _downloading(repo: str) -> bool:
    return repo in _fetching or (repo == ACE_MAIN_REPO and _ace_busy in ("models", "install"))


def _last_check(d: Path) -> dict | None:
    try:
        return json.loads((d / ".musico_check.json").read_text())
    except Exception:
        return None


def _entry(m: dict, d: Path) -> dict:
    ok = ace_models_ready() if m["repo"] == ACE_MAIN_REPO else (d / ".musico_done").exists()
    size = _dir_size(d)
    status = "downloading" if _downloading(m["repo"]) else "installed" if ok else "partial" if size else "missing"
    return {**m, "installed": ok, "status": status, "size_bytes": size, "partial_bytes": _partial_bytes(d),
            "folder": str(d), "check": _last_check(d) if ok else None}


def models_list() -> list[dict]:
    out = []
    seen = set()
    for m in CURATED:
        out.append(_entry(m, model_dir(m["repo"])))
        seen.add(m["repo"])
    if MODELS.exists():
        for d in sorted(MODELS.iterdir()):
            repo = d.name.replace("__", "/")
            if d.is_dir() and repo not in seen and _REPO_RE.match(repo):
                out.append(_entry({"repo": repo, "name": repo.split("/")[-1], "role": "Downloaded", "cat": "Other",
                                   "vram": "", "license": ""}, d))
    return out


def _shared_cache() -> Path:
    """Hugging Face's chunk cache. Older Musi-Co downloads filled it; other apps may use it too."""
    home = os.environ.get("HF_HOME") or str(Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "huggingface")
    return Path(home) / "xet"


def models_overview() -> dict:
    models = models_list()
    root = DATA if DATA.exists() else Path.home()
    venv = ACE_DIR / ".venv"
    return {"models": models, "total_bytes": sum(m["size_bytes"] for m in models),
            "disk_free": shutil.disk_usage(root).free,
            "engine_bytes": _dir_size(venv) if venv.exists() else 0,
            "folders": {"models": str(MODELS), "engine_models": str(ACE_CKPT), "engine": str(ACE_DIR)},
            "shared_cache": {"path": str(_shared_cache()), "bytes": _dir_size(_shared_cache())},
            "downloading": [m["repo"] for m in models if m["status"] == "downloading"]}


def model_folder(repo: str | None = None, where: str | None = None) -> Path:
    """The folder to open in the file explorer."""
    if repo:
        d = model_dir(repo)
    else:
        d = {"engine": ACE_DIR, "engine_models": ACE_CKPT}.get(where or "", MODELS)
    d.mkdir(parents=True, exist_ok=True)
    return d


def model_info(repo: str, allow=None) -> dict:
    from huggingface_hub import HfApi
    info = HfApi().model_info(repo, files_metadata=True)
    files = [s for s in (info.siblings or []) if not allow or any(fnmatch.fnmatch(s.rfilename, a) for a in allow)]
    lic = (info.card_data or {}).get("license") if info.card_data else None
    return {"repo": repo, "size_bytes": sum((s.size or 0) for s in files), "files": len(files),
            "license": lic, "downloads": info.downloads, "pipeline": info.pipeline_tag}


def _hub_files(repo: str, allow=None) -> list[dict]:
    """Every file of the model on Hugging Face, with its size and (for big files) its SHA-256."""
    from huggingface_hub import HfApi
    info = HfApi().model_info(repo, files_metadata=True)
    out = []
    for s in info.siblings or []:
        if allow and not any(fnmatch.fnmatch(s.rfilename, a) for a in allow):
            continue
        lfs = getattr(s, "lfs", None)
        sha = (lfs.get("sha256") if isinstance(lfs, dict) else getattr(lfs, "sha256", None)) if lfs else None
        out.append({"name": s.rfilename, "size": int(s.size or 0), "sha256": sha})
    return out


def model_download(job, repo: str, allow=None) -> dict:
    if repo == ACE_MAIN_REPO:
        ace_prepare_models(job)
        return {"repo": repo, "folder": str(ACE_CKPT)}
    repo = _safe_repo(repo)
    allow = allow or _curated_allow(repo)
    d = model_dir(repo)
    job.update(0.0, "Asking Hugging Face for the model size")
    try:
        total = model_info(repo, allow)["size_bytes"]
    except Exception:
        total = 0
    free = shutil.disk_usage(MODELS if MODELS.exists() else DATA if DATA.exists() else Path.home()).free
    if total and free < total - _dir_size(d) + 5e8:
        raise RuntimeError(f"Not enough disk space: {repo} needs about {(total - _dir_size(d)) / 1e9:.1f} GB more, "
                           f"and the drive has {free / 1e9:.1f} GB free.")
    (d / ".musico_done").unlink(missing_ok=True)
    _fetch(job, repo, d, allow, 0.0, 1.0, total, repo.split("/")[-1])
    (d / ".musico_done").write_text(time.ctime())
    (d / ".musico_check.json").unlink(missing_ok=True)
    return {"repo": repo, "folder": str(d)}


def _safetensors_ok(p: Path) -> bool:
    """A .safetensors file is whole when its header reads and its data reaches the end it promises."""
    try:
        with open(p, "rb") as f:
            n = int.from_bytes(f.read(8), "little")
            if n <= 0 or n > 200 * 2**20:
                return False
            head = json.loads(f.read(n))
        end = max((v["data_offsets"][1] for k, v in head.items() if k != "__metadata__"), default=0)
        return p.stat().st_size >= 8 + n + end
    except Exception:
        return False


def _sha256(job, p: Path, done: int, total: int, label: str) -> str:
    h = hashlib.sha256()
    t = 0.0
    with open(p, "rb") as f:
        while True:
            if job.cancelled:
                raise Cancelled("Check stopped. Nothing was changed.")
            ch = f.read(8 << 20)
            if not ch:
                break
            h.update(ch)
            done += len(ch)
            if time.time() - t > 0.5:
                t = time.time()
                job.update(min(0.99, done / max(1, total)), f"Checking {label}: {p.name} · {done / 1e9:.1f} / {total / 1e9:.1f} GB")
    return h.hexdigest()


def model_verify(job, repo: str, allow=None) -> dict:
    """Compare every file with Hugging Face (size and SHA-256). Without internet, check that weights are whole."""
    if repo != ACE_MAIN_REPO:
        repo = _safe_repo(repo)
    if _downloading(repo):
        raise RuntimeError("It is downloading now. Check it when the download is finished.")
    job.allow_cancel()
    allow = allow or _curated_allow(repo)
    d = model_dir(repo)
    label = repo.split("/")[-1]
    if not d.exists() or not any(d.iterdir()):
        raise RuntimeError(f"{label} is not downloaded.")
    job.update(0.0, "Asking Hugging Face for the list of files")
    try:
        files = _hub_files(repo, allow)
    except Exception:
        files = None
    missing, bad, checked = [], [], 0
    if files is None:
        mode = "offline"
        weights = [f for f in d.rglob("*.safetensors") if ".cache" not in f.parts]
        for i, f in enumerate(weights):
            job.update(i / max(1, len(weights)), f"Checking {label} without internet: {f.name}")
            if _safetensors_ok(f):
                checked += 1
            else:
                bad.append(str(f.relative_to(d)).replace("\\", "/"))
        if repo == ACE_MAIN_REPO and not ace_models_ready():
            missing.append("one of: " + ", ".join(ACE_COMPONENTS))
    else:
        mode = "full"
        total = sum(f["size"] for f in files if f["sha256"]) or 1
        done = 0
        for f in files:
            p = d / f["name"]
            if not p.is_file():
                missing.append(f["name"])
                continue
            if f["size"] and p.stat().st_size != f["size"]:
                bad.append(f["name"])
                if f["sha256"]:
                    done += f["size"]
                continue
            if f["sha256"]:
                if _sha256(job, p, done, total, label) != f["sha256"]:
                    bad.append(f["name"])
                    done += f["size"]
                    continue
                done += f["size"]
            checked += 1
    r = {"when": time.strftime("%Y-%m-%d %H:%M"), "mode": mode, "ok": not missing and not bad,
         "checked": checked, "missing": missing, "bad": bad}
    (d / ".musico_check.json").write_text(json.dumps(r))
    job.update(1.0, "Check finished")
    return r


def model_repair(job, repo: str, allow=None) -> dict:
    """Check, remove the files that are broken, download what is missing, then check again."""
    r = model_verify(job, repo, allow)
    if r["ok"]:
        return r
    if r["mode"] == "offline":
        raise RuntimeError("Musi-Co needs the internet to repair a model. Connect, then press Repair again.")
    d = model_dir(repo)
    if repo == ACE_MAIN_REPO:
        if _gen_lock.locked():
            raise RuntimeError("A generation is running. Stop it first, then repair.")
        ace_stop()
    for name in r["bad"]:
        (d / name).unlink(missing_ok=True)
        (d / ".cache" / "huggingface" / "download" / (name + ".metadata")).unlink(missing_ok=True)
    if repo == ACE_MAIN_REPO:
        with _Busy("models"):
            _download_models(job, 0.0, 0.95, force=True)
    else:
        model_download(job, repo, allow)
    return model_verify(job, repo, allow)


def model_delete(repo: str) -> dict:
    if repo != ACE_MAIN_REPO:
        repo = _safe_repo(repo)
    if _downloading(repo):
        raise RuntimeError("It is downloading now. Press Stop on the download first.")
    if repo == ACE_MAIN_REPO:
        if _gen_lock.locked():
            raise RuntimeError("A generation is running. Stop it first, then delete the models.")
        ace_stop()
    d = model_dir(repo)
    freed = _dir_size(d)
    shutil.rmtree(d, ignore_errors=True)
    if d.exists():
        left = _dir_size(d)
        raise RuntimeError(f"Some files could not be deleted ({left / 1e6:.0f} MB), most often because another program "
                           "has them open. Close it, then press Delete again.")
    return {"freed": freed}


def clear_shared_cache() -> dict:
    if _fetching or _ace_busy:
        raise RuntimeError("A download is running. Wait for it to finish first.")
    c = _shared_cache()
    freed = _dir_size(c)
    shutil.rmtree(c, ignore_errors=True)
    return {"freed": freed - _dir_size(c)}


def model_search(q: str) -> list[dict]:
    from huggingface_hub import HfApi
    res = HfApi().list_models(search=q, limit=25, sort="downloads")
    return [{"repo": m.id, "downloads": m.downloads, "pipeline": m.pipeline_tag, "likes": m.likes} for m in res]

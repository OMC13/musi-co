"""ASIO output bridge: the app's mix is streamed from the window to an ASIO driver through PortAudio.

sounddevice loads its ASIO-enabled PortAudio build because app.py sets SD_ENABLE_ASIO=1 before importing it.
"""
import collections
import json
import threading
import time

import numpy as np

try:
    import sounddevice as sd
except Exception as e:  # PortAudio missing
    sd = None
    _err = str(e)


def devices() -> dict:
    """Every audio device, grouped by driver type (MME, DirectSound, WASAPI, ASIO…)."""
    if sd is None:
        return {"available": False, "error": _err, "inputs": [], "outputs": [], "hostapis": [], "asio": False}
    apis = [a["name"] for a in sd.query_hostapis()]
    ins, outs = [], []
    try:
        d_in, d_out = sd.default.device
    except Exception:
        d_in = d_out = None
    for i, d in enumerate(sd.query_devices()):
        api = apis[d["hostapi"]]
        item = {"id": i, "name": d["name"], "hostapi": api, "rate": d.get("default_samplerate")}
        if d["max_input_channels"] > 0:
            ins.append({**item, "channels": d["max_input_channels"], "default": i == d_in})
        if d["max_output_channels"] > 0:
            outs.append({**item, "channels": d["max_output_channels"], "default": i == d_out, "latency": d.get("default_low_output_latency")})
    asio = [{"id": i, "name": d["name"], "inputs": d["max_input_channels"], "outputs": d["max_output_channels"], "rate": d.get("default_samplerate")}
            for i, d in enumerate(sd.query_devices()) if "ASIO" in apis[d["hostapi"]]]
    return {"available": True, "inputs": ins, "outputs": outs, "hostapis": apis, "asio": bool(asio), "asio_devices": asio}


def resolve(device) -> int:
    """An ASIO device by its name (stable) or its number (changes when devices come and go)."""
    if sd is None:
        raise RuntimeError("Audio drivers are not available: " + _err)
    apis = [a["name"] for a in sd.query_hostapis()]
    found = [(i, d) for i, d in enumerate(sd.query_devices()) if "ASIO" in apis[d["hostapi"]]]
    if not found:
        raise RuntimeError("Windows reports no ASIO driver. Install your audio interface's driver (for Behringer UMC: "
                           "\"UMC Driver\" from behringer.com), then restart Musi-Co.")
    if isinstance(device, str) and device:
        for i, d in found:
            if d["name"] == device:
                return i
    if isinstance(device, int) and any(i == device for i, _ in found):
        return device
    # nothing chosen (or the chosen one is gone): prefer the interface's own driver over generic ones
    generic = ("asio4all", "fl studio", "realtek", "voicemeeter")
    own = [i for i, d in found if not any(g in d["name"].lower() for g in generic)]
    return (own or [found[0][0]])[0]


class Bridge:
    def __init__(self):
        self.stream = None
        self.lock = threading.Lock()
        self.buf = np.zeros((0, 2), np.float32)
        self.primed = False
        self.target = 2048
        self.max_frames = 16384
        self.info = {}
        self.underruns = 0
        self.level = 0.0  # the buffer's smoothed fill, in frames
        self.frac = 0.0  # where between two buffered frames the next read starts
        self.inq = collections.deque()  # microphone blocks from the driver, waiting to go to the window
        self.in_sel = None  # which inputs to send: [0], [1] or [0, 1]
        self.error = ""

    def start(self, device, rate: int, block: int = 256, inputs: str = "1"):
        """Opens the ASIO driver for output and, when asked, its inputs too (ASIO drivers serve one stream at a time,
        so the microphone has to come through the same stream as the speakers)."""
        if sd is None:
            raise RuntimeError("Audio drivers are not available: " + _err)
        self.stop()
        dev = resolve(device)
        d = sd.query_devices(dev)
        self.buf = np.zeros((0, 2), np.float32)
        self.primed = False
        self.target = max(block * 2, 768)
        # the page's clock and the ASIO card's clock never tick at exactly the same speed. Without a limit the buffer
        # slowly fills (the delay grows) or empties (clicks). Keep it short and steady.
        self.max_frames = self.target * 4
        self.level = float(self.target)
        self.frac = 0.0
        self.underruns = 0
        self.inq.clear()
        n_in = int(d["max_input_channels"])
        sel = {"1": [0], "2": [1], "1+2": [0, 1]}.get(str(inputs), None) if n_in else None
        if sel and max(sel) >= n_in:
            sel = [0]
        self.in_sel = sel

        def cb_out(out, frames, t, status):
            self._fill(out, frames)

        def cb_duplex(indata, out, frames, t, status):
            x = indata[:, sel]
            if len(sel) == 1:
                x = np.repeat(x, 2, axis=1)
            self.inq.append(np.ascontiguousarray(x, np.float32).tobytes())
            while len(self.inq) > 64:  # nobody is reading: keep only the newest audio
                self.inq.popleft()
            self._fill(out, frames)

        tries, errors = [block, 0], []  # 0 = the driver's own buffer size
        for b in tries:
            try:
                if sel:
                    self.stream = sd.Stream(device=(dev, dev), samplerate=rate, channels=(n_in, 2), dtype="float32",
                                            blocksize=b, latency="low", callback=cb_duplex)
                else:
                    self.stream = sd.OutputStream(device=dev, samplerate=rate, channels=2, dtype="float32", blocksize=b,
                                                  latency="low", callback=cb_out)
                self.stream.start()
                break
            except Exception as e:
                self.stream = None
                errors.append(f"{e}")
        if self.stream is None:
            msg = errors[-1] if errors else "unknown error"
            hint = ""
            low = " ".join(errors).lower()
            if "sample rate" in low or "samplerate" in low:
                hint = f" The driver refused {rate} Hz: set the same rate in its control panel (it usually uses {int(d.get('default_samplerate') or 48000)} Hz) or change Settings › Audio › Sample rate."
            elif "unanticipated" in low or "busy" in low or "unavailable" in low:
                hint = " Another program is using this ASIO driver (FL Studio, a DAW, a browser tab). Close it and try again."
            self.error = f"Could not open {d['name']}: {msg}.{hint}"
            print("asio:", self.error, "| tries:", errors, flush=True)
            raise RuntimeError(self.error)
        self.error = ""
        # latency_ms: the driver alone; total_ms adds the audio kept waiting here, which is what you hear
        lat = self.stream.latency
        out_lat = lat[1] if isinstance(lat, (tuple, list)) else lat
        in_lat = lat[0] if isinstance(lat, (tuple, list)) else 0.0
        self.info = {"device": d["name"], "rate": rate, "block": self.stream.blocksize or block, "latency_ms": round(out_lat * 1000, 1),
                     "in_ms": round(in_lat * 1000, 1), "inputs": len(sel) if sel else 0, "input_channels": n_in,
                     "total_ms": round((out_lat + self.target / rate) * 1000, 1)}
        print("asio: started", self.info, flush=True)
        return self.info

    def take_input(self) -> bytes:
        if not self.inq:
            return b""
        parts = []
        while self.inq:
            parts.append(self.inq.popleft())
        return b"".join(parts)

    def _fill(self, out, frames: int):
        """The driver asks for the next frames. Read them a hair faster or slower than they come, so the waiting audio
        stays near its target instead of drifting with the two clocks (at most 0.2%, which nobody can hear)."""
        with self.lock:
            n_buf = len(self.buf)
            if not self.primed and n_buf >= self.target:
                self.primed = True
                self.level = float(n_buf)
                self.frac = 0.0
            if not self.primed:
                out[:] = 0
                return
            self.level += (n_buf - self.level) * min(1.0, frames / 24000.0)  # about half a second of smoothing
            ratio = 1.0 + max(-0.002, min(0.002, (self.level - self.target) / self.target * 0.004))
            pos = self.frac + np.arange(frames) * ratio
            i0 = pos.astype(np.int64)
            if n_buf < int(i0[-1]) + 2:  # not enough: play what there is and wait to fill up again
                n = min(frames, n_buf)
                out[:n] = self.buf[:n]
                out[n:] = 0
                self.buf = self.buf[n:]
                self.frac = 0.0
                if n < frames:
                    self.primed = False
                    self.underruns += 1
                return
            w = (pos - i0)[:, None].astype(np.float32)
            out[:] = self.buf[i0] * (1 - w) + self.buf[i0 + 1] * w
            end = self.frac + frames * ratio
            used = int(end)
            self.frac = end - used
            self.buf = self.buf[used:]

    def push(self, data: bytes):
        a = np.frombuffer(data, np.float32)
        if a.size % 2:
            return
        a = a.reshape(-1, 2)
        with self.lock:
            self.buf = np.concatenate([self.buf, a]) if len(self.buf) else a.copy()
            if len(self.buf) > self.max_frames:  # the window ran ahead: drop the oldest audio
                self.buf = self.buf[-self.target:]

    def stop(self):
        s, self.stream = self.stream, None
        if s is not None:
            try:
                s.stop()
                s.close()
            except Exception:
                pass

    def status(self) -> dict:
        return {"running": self.stream is not None, **self.info, "buffered": len(self.buf), "underruns": self.underruns, "error": self.error}


bridge = Bridge()


class Monitor:
    """A short input level test for the settings window."""

    def __init__(self):
        self.stream = None
        self.level = 0.0

    def start(self, device, seconds=6.0):
        if sd is None:
            raise RuntimeError("Audio drivers are not available: " + _err)
        self.stop()

        def cb(indata, frames, t, status):
            self.level = max(float(np.abs(indata).max()), self.level * 0.85)

        self.stream = sd.InputStream(device=device, channels=1, dtype="float32", callback=cb)
        self.stream.start()
        threading.Timer(seconds, self.stop).start()

    def stop(self):
        s, self.stream = self.stream, None
        self.level = 0.0
        if s is not None:
            try:
                s.stop()
                s.close()
            except Exception:
                pass


monitor = Monitor()


def parse_hello(text: str) -> dict:
    m = json.loads(text)
    dev = m.get("device")
    if isinstance(dev, str) and dev.isdigit():
        dev = int(dev)
    return {"device": dev, "rate": int(m.get("rate", 44100)), "block": int(m.get("block", 256)), "inputs": str(m.get("inputs", "1"))}

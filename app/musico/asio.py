"""ASIO output bridge: the app's mix is streamed from the window to an ASIO driver through PortAudio.

sounddevice loads its ASIO-enabled PortAudio build because app.py sets SD_ENABLE_ASIO=1 before importing it.
"""
import json
import threading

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
    return {"available": True, "inputs": ins, "outputs": outs, "hostapis": apis, "asio": any("ASIO" in a for a in apis)}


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

    def start(self, device: int, rate: int, block: int = 256):
        if sd is None:
            raise RuntimeError("Audio drivers are not available: " + _err)
        self.stop()
        self.buf = np.zeros((0, 2), np.float32)
        self.primed = False
        self.target = max(block * 3, 1536)
        # the page's clock and the ASIO card's clock never tick at exactly the same speed. Without a limit the buffer
        # slowly fills (the delay grows to a third of a second) or empties (clicks). Keep it short and steady.
        self.max_frames = self.target * 4
        self.level = float(self.target)
        self.frac = 0.0
        self.underruns = 0

        def cb(out, frames, t, status):
            self._fill(out, frames)

        self.stream = sd.OutputStream(device=device, samplerate=rate, channels=2, dtype="float32", blocksize=block, latency="low", callback=cb)
        self.stream.start()
        d = sd.query_devices(device)
        # latency_ms: the driver alone; total_ms adds the audio kept waiting here, which is what you hear
        self.info = {"device": d["name"], "rate": rate, "block": block, "latency_ms": round(self.stream.latency * 1000, 1),
                     "total_ms": round((self.stream.latency + self.target / rate) * 1000, 1)}
        return self.info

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
        return {"running": self.stream is not None, **self.info, "buffered": len(self.buf), "underruns": self.underruns}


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
    return {"device": int(m["device"]), "rate": int(m.get("rate", 44100)), "block": int(m.get("block", 256))}

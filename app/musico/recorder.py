"""Microphone recording through PortAudio (sounddevice)."""
import threading
import time

import numpy as np

from .paths import SR

try:
    import sounddevice as sd
except Exception as e:  # PortAudio missing (e.g. a headless Linux box)
    sd = None
    _err = str(e)


class Recorder:
    def __init__(self):
        self.stream = None
        self.chunks: list[np.ndarray] = []
        self.lock = threading.Lock()
        self.level = 0.0
        self.started = 0.0
        self.meta: dict = {}

    @staticmethod
    def devices() -> dict:
        if sd is None:
            return {"available": False, "error": _err, "inputs": []}
        out = []
        default_in = sd.default.device[0] if sd.default.device else None
        for i, d in enumerate(sd.query_devices()):
            if d["max_input_channels"] > 0:
                out.append({"id": i, "name": d["name"], "channels": d["max_input_channels"],
                            "default": i == default_in, "hostapi": sd.query_hostapis(d["hostapi"])["name"]})
        return {"available": True, "inputs": out}

    @property
    def recording(self) -> bool:
        return self.stream is not None

    def start(self, device=None, meta=None):
        if sd is None:
            raise RuntimeError("Recording is not available: " + _err)
        if self.stream:
            self.stop()
        self.chunks = []
        self.meta = meta or {}

        def cb(indata, frames, t, status):
            with self.lock:
                self.chunks.append(indata.copy())
                self.level = float(np.abs(indata).max())

        dev = None if device in (None, "", -1) else int(device)
        info = sd.query_devices(dev, "input") if dev is not None else sd.query_devices(kind="input")
        ch = 1 if info["max_input_channels"] < 2 else 2
        self.stream = sd.InputStream(samplerate=SR, channels=ch, dtype="float32", device=dev, callback=cb, blocksize=0, latency="low")
        self.stream.start()
        self.started = time.time()

    def stop(self) -> np.ndarray:
        if not self.stream:
            return np.zeros((2, 0), dtype=np.float32)
        self.stream.stop()
        self.stream.close()
        self.stream = None
        with self.lock:
            data = np.concatenate(self.chunks) if self.chunks else np.zeros((0, 1), dtype=np.float32)
        y = data.T
        if y.shape[0] == 1:
            y = np.vstack([y, y])
        return y.astype(np.float32)


recorder = Recorder()

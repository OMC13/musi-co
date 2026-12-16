"""The helper process that hosts one VST3 plugin for Musi-Co.

python -m musico.vst_host --env      (the config is JSON in the MUSICO_VST_CFG environment variable)
config: {"path", "name", "state" (state file), "parent" (Musi-Co window handle), "title", "icon"}

One process per plugin slot does all the work for that plugin, with the one loaded copy:
- plays it live for the page: the page's audio thread asks for sound over a local WebSocket and sends notes,
  timed to the sample, so the keyboard, the piano roll and the playlist all drive the same plugin;
- shows the plugin's own window inside the Musi-Co window (or floating above it);
- saves its settings while the window is open, so what you change there is what plays;
- renders notes offline for export, processes audio for frozen effect chains, lists and sets parameters.

stdin, one JSON per line: {"id": n, "cmd": "params"|"set"|"render"|"process"|"save"|"editor"|"close_editor"|"on"|"off"|"quit", ...}
stdout, one JSON per line: {"event": "ready", "port", "token", "instrument"} {"event": "reply", "id", ...}
                           {"event": "state", "sid", "clients"} {"event": "editor", ...} {"event": "error", "message"}
WebSocket (ws://127.0.0.1:<port>/?t=<token>), text JSON from the page:
  {"t":"hello","sr":48000} {"t":"need","n":frames} {"t":"on","p","v","at"} {"t":"off","p","at"} {"t":"panic"}
  {"t":"place","x","y","cx","cy","cw","ch","vis"} {"t":"editor","do":"open"|"float"|"embed"|"close"}
  replies: binary float32 frames (left/right interleaved), or {"t":"z","n":frames} for silence;
           {"t":"state","sid"} when the plugin's settings changed; {"t":"editor",...} when its window changes.
"""
import hashlib
import heapq
import json
import os
import queue
import secrets
import sys
import threading
from pathlib import Path

import numpy as np
import pedalboard as pb

from . import winembed

BLOCK = 256          # frames per plugin call (5.8 ms at 44.1 kHz)
IDLE_AFTER = 2.0     # seconds of silence with no notes before the plugin stops being run
out_lock = threading.Lock()


def say(**kw):
    with out_lock:
        sys.stdout.write(json.dumps(kw) + "\n")
        sys.stdout.flush()


class Engine:
    """Runs the plugin block by block; notes land on the exact frame they were scheduled for."""

    def __init__(self, plugin):
        self.p = plugin
        self.lock = threading.RLock()        # plugin calls are not thread-safe
        self.ev_lock = threading.Lock()
        self.sr = 44100
        self.pos = 0                          # frames rendered since the stream started
        self.events: list = []                # heap of (frame, seq, midi bytes)
        self.seq = 0
        self.held: set = set()
        self.loud_at = 0                      # last frame that made sound
        self.instrument = bool(getattr(plugin, "is_instrument", False))

    def reset(self, sr: int):
        with self.ev_lock:
            self.sr = int(sr) or 44100
            self.pos = 0
            self.events.clear()
            self.loud_at = 0
            for p in list(self.held):  # whatever was held from an earlier stream is let go
                self._push(0, [0x80, p, 0])

    def _push(self, frame, msg):
        self.seq += 1
        heapq.heappush(self.events, (int(frame), self.seq, bytes(msg)))

    def note(self, on: bool, p: int, v: int = 100, at=None):
        p = max(0, min(127, int(p)))
        msg = [0x90, p, max(1, min(127, int(v)))] if on else [0x80, p, 0]
        with self.ev_lock:
            self._push(self.pos if at is None else max(self.pos, int(at)), msg)

    def panic(self):
        with self.ev_lock:
            self.events.clear()
            for p in list(self.held):
                self._push(self.pos, [0x80, p, 0])
            self._push(self.pos, [0xB0, 64, 0])    # sustain pedal up
            self._push(self.pos, [0xB0, 123, 0])   # all notes off

    def render(self, n: int):
        """The next n frames of the plugin, or None when it is idle (nothing playing, nothing ringing)."""
        n = max(BLOCK, (int(n) // BLOCK) * BLOCK)
        with self.ev_lock:
            end = self.pos + n
            pending = bool(self.events) and self.events[0][0] < end
            if not pending and not self.held and self.pos - self.loud_at > IDLE_AFTER * self.sr:
                self.pos = end
                return None
        out = np.zeros((2, n), dtype=np.float32)
        for b in range(0, n, BLOCK):
            with self.ev_lock:
                start = self.pos
                msgs = []
                while self.events and self.events[0][0] < start + BLOCK:
                    f, _, m = heapq.heappop(self.events)
                    msgs.append((m, max(0, f - start) / self.sr))
                    kind = m[0] & 0xF0
                    if kind == 0x90 and m[2] > 0:
                        self.held.add(m[1])
                    elif kind == 0x80 or kind == 0x90:
                        self.held.discard(m[1])
                    elif kind == 0xB0 and m[1] == 123:
                        self.held.clear()
                self.pos = start + BLOCK
            try:
                with self.lock:
                    if self.instrument:
                        y = self.p(msgs, duration=BLOCK / self.sr, sample_rate=self.sr, num_channels=2, buffer_size=BLOCK, reset=False)
                    else:
                        y = np.zeros((2, BLOCK), dtype=np.float32)
            except Exception:
                y = np.zeros((2, BLOCK), dtype=np.float32)
            if y.ndim == 1:
                y = y[None, :]
            if y.shape[0] == 1:
                y = np.vstack([y, y])
            k = min(BLOCK, y.shape[1])
            out[:, b:b + k] = y[:2, :k]
            if k and float(np.abs(y[:2, :k]).max()) > 1e-5:
                self.loud_at = start + BLOCK
        return np.nan_to_num(out, copy=False)


class Host:
    def __init__(self, cfg: dict):
        self.cfg = cfg
        self.state = Path(cfg["state"])
        self.parent = int(cfg.get("parent") or 0)
        self.main_q: "queue.Queue" = queue.Queue()
        self.jobs: "queue.Queue" = queue.Queue()
        self.clients: set = set()
        self.cl_lock = threading.Lock()
        self.embed = None
        self.editor_open = False
        self.close_ev = None
        self.want_float = False
        self.attached = False
        self.last_hash = ""
        self.direct = None          # sounddevice stream when no page is listening (fallback)
        self.token = secrets.token_urlsafe(18)
        self.plugin = None
        self.engine = None

    # ---------------------------------------------------------------- start
    def load(self):
        winembed.match_dpi(self.parent)  # before the plugin makes any window
        from . import vst3fix
        self.plugin = vst3fix.load(pb, self.cfg["path"], self.cfg.get("name") or "-")
        if self.state.exists():
            try:
                self.plugin.raw_state = self.state.read_bytes()
            except Exception:
                pass
        self.engine = Engine(self.plugin)
        self.last_hash = self._hash()

    def _hash(self) -> str:
        try:
            with self.engine.lock:
                return hashlib.sha1(self.plugin.raw_state).hexdigest()
        except Exception:
            return ""

    def serve(self) -> int:
        from websockets.sync.server import serve
        srv = serve(self.client, "127.0.0.1", 0, compression=None, max_size=1 << 20, ping_interval=None)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        return srv.socket.getsockname()[1]

    # ---------------------------------------------------------------- the page
    def broadcast(self, msg: dict):
        s = json.dumps(msg)
        with self.cl_lock:
            cl = list(self.clients)
        for ws in cl:
            try:
                ws.send(s)
            except Exception:
                pass

    def client(self, ws):
        path = getattr(getattr(ws, "request", None), "path", "") or ""
        if f"t={self.token}" not in path:
            ws.close(1008, "not allowed")
            return
        with self.cl_lock:
            self.clients.add(ws)
        try:
            for raw in ws:
                if isinstance(raw, bytes):
                    continue
                try:
                    m = json.loads(raw)
                except Exception:
                    continue
                t = m.get("t")
                if t == "need":
                    n = max(BLOCK, (int(m.get("n", 1024)) // BLOCK) * BLOCK)
                    y = self.engine.render(n)
                    ws.send(json.dumps({"t": "z", "n": n}) if y is None else y.T.astype(np.float32).tobytes())
                elif t == "on" or t == "off":
                    self.engine.note(t == "on", m.get("p", 60), m.get("v", 100), m.get("at"))
                elif t == "panic":
                    self.engine.panic()
                elif t == "hello":
                    self.stop_direct()
                    self.engine.reset(int(m.get("sr", 44100)))
                    ws.send(json.dumps({"t": "hello", "instrument": self.engine.instrument, "editor": self.editor_info()}))
                elif t == "place":
                    if self.embed:
                        self.embed.place(int(m["x"]), int(m["y"]), int(m["cx"]), int(m["cy"]), int(m["cw"]), int(m["ch"]), bool(m.get("vis")))
                elif t == "editor":
                    self.editor_cmd(m.get("do", "open"))
        except Exception:
            pass
        finally:
            with self.cl_lock:
                self.clients.discard(ws)

    # ---------------------------------------------------------------- the plugin's window
    def editor_info(self) -> dict:
        if not self.editor_open:
            return {"state": "closed"}
        if not self.embed:
            # on Windows the window is found within a moment; if it isn't, it is a window of its own
            return {"state": "floating" if self.attached else "opening"}
        w, h = self.embed.size()
        return {"state": "embedded" if self.embed.embedded else "floating", "w": w, "h": h}

    def editor_cmd(self, do: str):
        if do in ("open", "embed", "float"):
            if do != "open":
                self.want_float = do == "float"
            if not self.editor_open:
                self.editor_open = True  # set here so a double click doesn't queue a second window
                self.main_q.put("editor")
            elif self.embed and do != "open":
                if do == "float" or not self.embed.embed():
                    self.embed.float()
                self.editor_changed()
            else:
                self.editor_changed()
        elif do == "close" and self.close_ev:
            self.close_ev.set()

    def editor_changed(self):
        info = self.editor_info()
        self.broadcast({"t": "editor", **info})
        say(event="editor", **info)

    def run_editor(self):
        """Show the plugin's window (blocks this, the main thread, until it closes)."""
        self.close_ev = close_ev = threading.Event()
        self.editor_open = True
        self.attached = False
        title = self.cfg.get("title") or Path(self.cfg["path"]).stem

        def attach():
            hwnd = winembed.find_own_window(15, close_ev)
            if hwnd and not close_ev.is_set():
                em = winembed.Embed(hwnd, self.parent, f"{title} · Musi-Co", self.cfg.get("icon", ""))
                if self.want_float or not em.embed():
                    em.float()
                self.embed = em
            self.attached = True
            self.editor_changed()

        def watch():
            # save what the user changes in the window while it is open, so the next notes play it
            while not close_ev.wait(1.5):
                self.save_if_changed()
        threading.Thread(target=attach, daemon=True).start()
        threading.Thread(target=watch, daemon=True).start()
        try:
            self.plugin.show_editor(close_ev)
        except Exception as e:
            say(event="warning", message=f"The plugin window could not be shown: {e}")
        close_ev.set()
        self.embed = None
        self.editor_open = False
        self.save_if_changed()
        self.editor_changed()

    # ---------------------------------------------------------------- settings
    def save(self) -> str:
        with self.engine.lock:
            data = self.plugin.raw_state
        self.state.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.state.with_suffix(".tmp")
        tmp.write_bytes(data)
        tmp.replace(self.state)
        self.last_hash = hashlib.sha1(data).hexdigest()
        return self.state.name

    def save_if_changed(self):
        h = self._hash()
        if h and h != self.last_hash:
            sid = self.save()
            with self.cl_lock:
                n = len(self.clients)
            self.broadcast({"t": "state", "sid": sid})
            say(event="state", sid=sid, clients=n)

    # ---------------------------------------------------------------- jobs from the engine (stdin)
    def job(self, m: dict) -> dict:
        c = m.get("cmd")
        if c == "params":
            out = []
            with self.engine.lock:
                for name, prm in list(self.plugin.parameters.items())[:256]:
                    try:
                        raw = float(prm.raw_value)
                    except Exception:
                        continue
                    out.append({"name": name, "label": getattr(prm, "name", name), "raw": raw,
                                "text": str(getattr(prm, "string_value", "")) or f"{raw:.2f}",
                                "steps": getattr(prm, "num_steps", 0) or 0})
            return {"params": out}
        if c == "set":
            with self.engine.lock:
                prm = self.plugin.parameters[m["name"]]
                prm.raw_value = float(m["raw"])
                txt = str(getattr(prm, "string_value", ""))
            sid = self.save()
            return {"state": sid, "text": txt}
        if c == "render":
            sr = int(m.get("sr", 44100))
            msgs = []
            for e in m.get("events", []):
                msgs.append(([0x90, int(e["p"]), max(1, min(127, int(e.get("v", 100))))], float(e["t"])))
                msgs.append(([0x80, int(e["p"]), 0], float(e["t"]) + max(0.01, float(e["d"]))))
            msgs.sort(key=lambda x: x[1])
            with self.engine.lock:
                y = self.plugin(msgs, duration=float(m["length"]), sample_rate=sr, num_channels=2, buffer_size=512, reset=True)
            self._write(m["out"], y, sr)
            return {"file": m["out"]}
        if c == "process":
            from pedalboard.io import AudioFile
            with AudioFile(m["in"]) as f:
                sr = int(f.samplerate)
                y = f.read(f.frames)
            if y.shape[0] == 1:
                y = np.vstack([y, y])
            with self.engine.lock:
                y = self.plugin(y[:2].astype(np.float32), sr, reset=True)
            self._write(m["out"], y, sr)
            return {"file": m["out"]}
        if c == "save":
            return {"state": self.save()}
        raise ValueError(f"unknown command {c}")

    @staticmethod
    def _write(path, y, sr):
        from pedalboard.io import AudioFile
        if y.ndim == 1:
            y = y[None, :]
        if y.shape[0] == 1:
            y = np.vstack([y, y])
        Path(path).parent.mkdir(parents=True, exist_ok=True)
        with AudioFile(str(path), "w", sr, 2, bit_depth=32) as w:
            w.write(np.nan_to_num(y[:2].astype(np.float32)))

    def worker(self):
        while True:
            m = self.jobs.get()
            if m is None:
                return
            try:
                r = self.job(m)
                say(event="reply", id=m.get("id"), ok=True, **r)
            except Exception as e:
                say(event="reply", id=m.get("id"), ok=False, error=str(e) or type(e).__name__)

    # ---------------------------------------------------------------- no page listening: play to the sound card
    def start_direct(self):
        if self.direct or not self.engine.instrument:
            return
        with self.cl_lock:
            if self.clients:
                return
        try:
            import sounddevice as sd
            self.engine.reset(44100)

            def cb(outdata, frames, t, status):
                y = self.engine.render(frames)
                if y is None:
                    outdata[:] = 0
                else:
                    outdata[:] = y[:, :frames].T
            st = sd.OutputStream(samplerate=44100, channels=2, dtype="float32", blocksize=BLOCK, latency="low", callback=cb)
            st.start()
            self.direct = st
        except Exception as e:
            say(event="warning", message=f"audio output: {e}")

    def stop_direct(self):
        st, self.direct = self.direct, None
        if st:
            try:
                st.stop()
                st.close()
            except Exception:
                pass

    def reader(self):
        for line in sys.stdin:
            try:
                m = json.loads(line)
            except Exception:
                continue
            c = m.get("cmd")
            if c in ("on", "off"):
                with self.cl_lock:
                    listening = bool(self.clients)
                if not listening:
                    self.start_direct()
                self.engine.note(c == "on", m.get("p", 60), m.get("v", 100))
            elif c == "editor":
                self.editor_cmd(m.get("do", "open"))
            elif c == "close_editor":
                self.editor_cmd("close")
            elif c == "quit":
                break
            else:
                self.jobs.put(m)
        self.main_q.put("quit")

    def main(self):
        try:
            self.load()
            port = self.serve()
        except Exception as e:
            say(event="error", message=f"The plugin could not be opened: {e}")
            return
        threading.Thread(target=self.worker, daemon=True).start()
        threading.Thread(target=self.reader, daemon=True).start()
        say(event="ready", port=port, token=self.token, instrument=self.engine.instrument)
        while True:
            c = self.main_q.get()
            if c == "editor":
                self.run_editor()
            elif c == "quit":
                break
        if self.close_ev:
            self.close_ev.set()
        self.stop_direct()
        self.jobs.put(None)


def main():
    if sys.argv[1] == "--env":
        cfg = json.loads(os.environ["MUSICO_VST_CFG"])
    else:  # older form: <path> <name or -> <state file>
        cfg = {"path": sys.argv[1], "name": sys.argv[2], "state": sys.argv[3]}
    Host(cfg).main()


if __name__ == "__main__":
    main()

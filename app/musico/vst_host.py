"""Live VST host process: plays a plugin in real time from keyboard notes and shows its window.

python -m musico.vst_host <path> <plugin_name or -> <state_file>
stdin, one JSON per line: {"cmd":"on","p":60,"v":100} {"cmd":"off","p":60} {"cmd":"editor"}
                          {"cmd":"param","name":..,"raw":..} {"cmd":"save"} {"cmd":"quit"}
stdout: {"event":"ready"} {"event":"state_saved"}
"""
import json
import queue
import sys
import threading
from pathlib import Path

import numpy as np
import pedalboard as pb

SR = 44100
BLOCK = 256


def say(**kw):
    print(json.dumps(kw), flush=True)


def main():
    path, name, state = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    try:
        kw = {"plugin_name": name} if name != "-" else {}
        try:
            plugin = pb.load_plugin(path, initialization_timeout=30, **kw)
        except TypeError:
            plugin = pb.load_plugin(path, **kw)
    except Exception as e:
        say(event="error", message=f"The plugin could not be opened: {e}")
        return
    if state.exists():
        try:
            plugin.raw_state = state.read_bytes()
        except Exception:
            pass
    midi: "queue.Queue" = queue.Queue()
    main_q: "queue.Queue" = queue.Queue()
    lock = threading.Lock()

    def save():
        with lock:
            data = plugin.raw_state
        state.parent.mkdir(parents=True, exist_ok=True)
        tmp = state.with_suffix(".tmp")
        tmp.write_bytes(data)
        tmp.replace(state)
        say(event="state_saved")

    stream = None
    if plugin.is_instrument:
        try:
            import sounddevice as sd

            def cb(outdata, frames, t, status):
                msgs = []
                while True:
                    try:
                        msgs.append((midi.get_nowait(), 0.0))
                    except queue.Empty:
                        break
                try:
                    with lock:
                        y = plugin(msgs, duration=frames / SR, sample_rate=SR, num_channels=2, buffer_size=frames, reset=False)
                    n = min(frames, y.shape[1])
                    outdata[:n] = y[:2, :n].T
                    outdata[n:] = 0
                except Exception:
                    outdata[:] = 0

            stream = sd.OutputStream(samplerate=SR, channels=2, dtype="float32", blocksize=BLOCK, latency="low", callback=cb)
            stream.start()
        except Exception as e:
            say(event="warning", message=f"audio output: {e}")
    say(event="ready")

    def reader():
        for line in sys.stdin:
            try:
                m = json.loads(line)
            except Exception:
                continue
            c = m.get("cmd")
            if c == "on":
                midi.put([0x90, int(m["p"]), max(1, min(127, int(m.get("v", 100))))])
            elif c == "off":
                midi.put([0x80, int(m["p"]), 0])
            elif c == "param":
                try:
                    with lock:
                        plugin.parameters[m["name"]].raw_value = float(m["raw"])
                except Exception:
                    pass
            else:
                main_q.put(c)
        main_q.put("quit")

    threading.Thread(target=reader, daemon=True).start()
    while True:
        c = main_q.get()
        if c == "editor":
            try:
                plugin.show_editor()  # blocks until the window closes (needs the main thread)
            except Exception as e:
                say(event="warning", message=f"The plugin window could not be shown: {e}")
            save()
        elif c == "save":
            save()
        elif c == "quit":
            break
    if stream:
        stream.stop()


if __name__ == "__main__":
    main()

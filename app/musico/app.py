"""Entry point: starts the engine server and opens the Musi-Co window."""
import os

os.environ.setdefault("SD_ENABLE_ASIO", "1")  # sounddevice: load the ASIO-enabled PortAudio on Windows

import faulthandler
import socket
import traceback
import sys
import threading
import time
import webbrowser

from . import __version__
from .paths import APP_DIR, DATA, DEFAULT_PORT, LOGS, PORT_FILE


def free_port(start: int) -> int:
    for port in range(start, start + 50):
        with socket.socket() as s:
            try:
                s.bind(("127.0.0.1", port))
                return port
            except OSError:
                continue
    raise RuntimeError("No free port")


ICON = APP_DIR / "assets" / "musico.ico"
ICON_PNG = APP_DIR / "assets" / "musico.png"


def set_app_id():
    """Give Musi-Co its own taskbar identity instead of python's."""
    if sys.platform == "win32":
        try:
            import ctypes
            ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("MusiCo.Studio")
        except Exception:
            pass


def set_window_icon(win):
    """Replace the python icon in the title bar and taskbar with the Musi-Co icon."""
    if sys.platform != "win32":
        return
    try:
        import ctypes
        hwnd = None
        try:
            hwnd = int(win.native.Handle.ToInt64())
        except Exception:
            hwnd = ctypes.windll.user32.FindWindowW(None, "Musi-Co")
        if not hwnd:
            return 0
        u = ctypes.windll.user32
        u.LoadImageW.restype = ctypes.c_void_p
        u.SendMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_void_p, ctypes.c_void_p]
        big = u.LoadImageW(None, str(ICON), 1, 256, 256, 0x10)
        small = u.LoadImageW(None, str(ICON), 1, 16, 16, 0x10)
        u.SendMessageW(ctypes.c_void_p(hwnd), 0x80, ctypes.c_void_p(1), ctypes.c_void_p(big))
        u.SendMessageW(ctypes.c_void_p(hwnd), 0x80, ctypes.c_void_p(0), ctypes.c_void_p(small))
        return hwnd
    except Exception as e:
        print("icon:", e)
    return 0


def song_file_arg() -> str | None:
    """The .musico file Musi-Co was opened with (double-click in Explorer, or `musico.app song.musico`)."""
    for a in sys.argv[1:]:
        if a.lower().endswith(".musico") and os.path.isfile(a):
            return os.path.abspath(a)
    return None


def hand_to_running(path: str) -> bool:
    """If Musi-Co is already open, ask it to open the file and say so; this second start then just ends."""
    try:
        import json
        import urllib.request
        port = int(PORT_FILE.read_text().strip())
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/ping", timeout=1.5) as r:
            if json.loads(r.read()).get("app") != "Musi-Co":
                return False
        req = urllib.request.Request(f"http://127.0.0.1:{port}/api/app/open-request", data=json.dumps({"path": path}).encode(),
                                     headers={"Content-Type": "application/json"}, method="POST")
        with urllib.request.urlopen(req, timeout=5):
            return True
    except Exception:
        return False


def main():
    song = song_file_arg()
    if song and hand_to_running(song):
        return
    if sys.stdout is None or "pythonw" in sys.executable.lower():
        log = open(LOGS / "musico.log", "a", buffering=1, encoding="utf-8")
        sys.stdout = sys.stderr = log
        faulthandler.enable(log)
    print("---", time.ctime(), "Musi-Co", __version__, "Python", sys.version.split()[0], flush=True)
    import uvicorn
    from .server import app
    if song:
        from . import server as srv0
        srv0.S.start_file = song
        print("opening song file", song, flush=True)

    port = free_port(DEFAULT_PORT)
    PORT_FILE.write_text(str(port))
    cfg = uvicorn.Config(app, host="127.0.0.1", port=port, log_level="warning")
    server = uvicorn.Server(cfg)
    th = threading.Thread(target=server.run, daemon=True)
    th.start()
    while not server.started:
        time.sleep(0.05)
    url = f"http://127.0.0.1:{port}/"
    print("Musi-Co running at", url, flush=True)
    opened = False
    shown = []
    try:
        import webview  # pywebview: a real desktop window (Edge WebView2 on Windows)
        print("pywebview", getattr(webview, "__version__", "?"), flush=True)
        set_app_id()
        from . import winframe
        from .paths import load_settings
        custom_bar = sys.platform == "win32" and load_settings().get("custom_titlebar", True) is not False
        if custom_bar:
            winframe.enable_webview_drag()
        win = webview.create_window("Musi-Co", url, width=1500, height=920, min_size=(1100, 680), background_color="#15171C",
                                    shadow=not custom_bar)  # the native frame already gives the custom bar its shadow

        def on_shown():
            print("window shown", flush=True)
            shown.append(1)
            hwnd = set_window_icon(win)
            if hwnd:
                srv.S.hwnd = hwnd  # plugin windows open inside this window
                if custom_bar:
                    winframe.install(win, hwnd)
        win.events.shown += on_shown

        from . import server as srv
        srv.S.window = win

        def on_closing():
            """Ask about unsaved changes in the window; if the page never answers, let the window close."""
            st = srv.S
            if getattr(st, "allow_close", False) or st.store is None or not st.store.dirty:
                return True
            asked = getattr(st, "close_prompt_at", None)
            if asked and time.time() - asked > 4:
                return True
            st.close_prompt_at = time.time()
            threading.Thread(target=lambda: win.evaluate_js("window.musicoAskClose && window.musicoAskClose()"), daemon=True).start()
            return False
        win.events.closing += on_closing
        opened = True
        webview.start(private_mode=False, storage_path=str(DATA / "webview"))
        print("window closed", flush=True)
    except Exception:
        traceback.print_exc()
        sys.stdout.flush()
    if opened and not shown:
        print("the window never appeared", flush=True)
        opened = False
    if not opened:
        # no desktop window available: use the default browser instead
        print("opening in the browser", flush=True)
        webbrowser.open(url)
        try:
            while th.is_alive():
                time.sleep(1)
        except KeyboardInterrupt:
            pass
    server.should_exit = True
    try:
        from . import ai
        ai.ace_stop()
    except Exception:
        pass


if __name__ == "__main__":
    main()

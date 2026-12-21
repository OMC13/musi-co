"""HTTP API for the Musi-Co window and the MCP server."""
import asyncio
import json
import os
import re
import shutil
import sys
import threading
import time
import uuid
from pathlib import Path

from fastapi import Body, FastAPI, File, Form, HTTPException, Request, UploadFile, WebSocket, WebSocketDisconnect
from fastapi.responses import FileResponse, JSONResponse
from fastapi.staticfiles import StaticFiles

import mimetypes as _mt

# Windows takes these from the registry, where .js is sometimes text/plain; the Voice Live AI worker (a JS module and
# WebAssembly) only loads with the right types.
for _ext, _type in ((".js", "text/javascript"), (".mjs", "text/javascript"), (".wasm", "application/wasm"), (".onnx", "application/octet-stream")):
    _mt.add_type(_type, _ext)

import importlib
import importlib.util
import subprocess

from . import __version__, jobs, library as LIB, project as P, songfile
from .paths import DOWNLOADS, INSTALL_DIR, LOOPER, PLUGINS, SR, WEB_DIR, find_uv, load_settings, update_settings

AUDIO_MODULES = ("numpy", "pedalboard", "soundfile", "sounddevice", "pyloudnorm", "matchering", "huggingface_hub", "mcp", "websockets")


class _Lazy:
    """Imports a feature module on first use, so Musi-Co opens even before its audio components are installed."""
    def __init__(self, name):
        self.name, self.mod = name, None

    def __getattr__(self, attr):
        if self.mod is None:
            try:
                self.mod = importlib.import_module("musico." + self.name)
            except ImportError as e:
                raise RuntimeError(f"This needs Musi-Co's audio components (missing {e.name}). Install them from Settings > Components.")
        return getattr(self.mod, attr)


ai, packs, plugins, vst, _rec, _asio = _Lazy("ai"), _Lazy("packs"), _Lazy("plugins"), _Lazy("vst"), _Lazy("recorder"), _Lazy("asio")


def live():
    lv = vst.live
    lv.on_state = _state_saved
    lv.parent = main_hwnd()
    return lv


def main_hwnd() -> int:
    """The Musi-Co window's handle on Windows (plugin windows open inside it); 0 elsewhere."""
    if not S.hwnd and sys.platform == "win32":
        try:
            import ctypes
            S.hwnd = int(ctypes.windll.user32.FindWindowW(None, "Musi-Co") or 0)
        except Exception:
            pass
    return S.hwnd or 0


def recording() -> bool:
    try:
        return _rec.recorder.recording
    except RuntimeError:
        return False

app = FastAPI(title="Musi-Co", version=__version__)


class S:
    store: P.Store = None
    agents: dict[str, float] = {}
    catalog: dict = {}
    renders: dict[str, dict] = {}   # render requests for the window (from MCP)
    plugin_scan = False              # the start-up plugin check is still running
    start_file: str | None = None    # a .musico file Musi-Co was opened with
    opened_file = False              # Musi-Co started with a song file, so it opens that song and not the library
    hwnd: int = 0                    # the Musi-Co window (Windows)


def store() -> P.Store:
    if S.store is None:
        if S.start_file:
            try:
                S.store = P.Store.open(songfile.open_path(Path(S.start_file)))
                S.opened_file = True
            except Exception as e:
                print("open song file:", e, flush=True)
            S.start_file = None
        if S.store is None:
            S.store = P.Store.open_last_or_new()
    return S.store


def folder() -> Path:
    return store().folder


@app.middleware("http")
async def track_agents(request: Request, call_next):
    a = request.headers.get("x-musico-agent")
    if a:
        S.agents[a] = time.time()
    return await call_next(request)


@app.exception_handler(KeyError)
async def _ke(request, e):
    return JSONResponse({"error": f"Not found: {e}"}, status_code=404)


@app.exception_handler(ValueError)
async def _ve(request, e):
    return JSONResponse({"error": str(e)}, status_code=400)


@app.exception_handler(RuntimeError)
async def _re(request, e):
    return JSONResponse({"error": str(e)}, status_code=409)


def ok(**kw):
    return {"ok": True, **kw}


# ---------------------------------------------------------------- song
@app.get("/api/ping")
def ping():
    return {"app": "Musi-Co", "version": __version__}


@app.get("/api/state")
def state(since: int = -1):
    st = store()
    now = time.time()
    out = {"version": st.version, "agents": [a for a, t in S.agents.items() if now - t < 120],
           "jobs": jobs.active(), "recording": recording(), "dirty": st.dirty, "recovery": st.recovery, "saved_at": st.saved_at,
           "renders": [r for r in S.renders.values() if r["status"] == "pending"]}
    if since != st.version:
        out["project"] = st.snapshot()
    return out


@app.put("/api/project")
def put_project(body: dict = Body(...)):
    try:
        v = store().put(body["data"], int(body["base_version"]))
    except P.Conflict:
        return JSONResponse({"error": "conflict", "version": store().version}, status_code=409)
    return {"version": v}


def _save_all():
    """Save the song, and write its .musico file too if it has one. Returns the file, or None."""
    st = store()
    st.save()
    try:
        return songfile.save_linked(st)
    except OSError as e:
        raise HTTPException(500, f"Saved in Musi-Co, but the file could not be written: {e}")


@app.post("/api/project/save")
def project_save():
    f = _save_all()
    return ok(saved_at=store().saved_at, file=str(f) if f else None)


def _file_dialog(save: bool, name: str = ""):
    import webview
    FD = getattr(webview, "FileDialog", None)
    kind = (FD.SAVE if save else FD.OPEN) if FD else (webview.SAVE_DIALOG if save else webview.OPEN_DIALOG)
    kw = {"file_types": ("Musi-Co song (*.musico)", "All files (*.*)")}
    if save:
        kw["save_filename"] = name
    res = webview.windows[0].create_file_dialog(kind, **kw)
    if not res:
        return None
    return res if isinstance(res, str) else res[0]


@app.get("/api/project/file")
def project_file():
    f = songfile.linked(store().data["id"])
    return {"path": str(f) if f else None, "name": f.name if f else None}


@app.post("/api/project/save-as")
def project_save_as(body: dict = Body(default={})):
    """Save the song as a .musico file (asks where, unless a path is given). From then on, Save writes that file too."""
    path = body.get("path")
    if not path:
        try:
            path = _file_dialog(True, f"{store().data.get('name') or 'Song'}{songfile.EXT}")
        except Exception as e:
            raise HTTPException(400, f"No file window here ({e}). Give a path instead.")
        if not path:
            return ok(cancelled=True)
    st = store()
    st.save()
    out = songfile.write(st.folder, st.data, Path(path))
    songfile.link(st.data["id"], out)
    return ok(path=str(out), name=out.name, saved_at=st.saved_at)


@app.post("/api/project/pick-file")
def project_pick_file():
    """Ask which .musico file to open, without opening it yet."""
    try:
        path = _file_dialog(False)
    except Exception as e:
        raise HTTPException(400, f"No file window here ({e}).")
    return {"path": path or None}


@app.post("/api/project/open-file")
def project_open_file(body: dict = Body(default={})):
    """Open a .musico file (asks which, unless a path is given)."""
    path = body.get("path")
    if not path:
        try:
            path = _file_dialog(False)
        except Exception as e:
            raise HTTPException(400, f"No file window here ({e}). Give a path instead.")
        if not path:
            return ok(cancelled=True)
    try:
        pid = songfile.open_path(Path(path))
    except songfile.SongFileError as e:
        raise HTTPException(400, str(e))
    _stop_live()
    S.store = P.Store.open(pid)
    return {"version": S.store.version, "name": S.store.data.get("name"), "path": str(path)}


@app.post("/api/app/open-request")
def app_open_request(body: dict = Body(...)):
    """A second Musi-Co was started with a song file: show this window and let the page open it (it asks about unsaved changes)."""
    path = str(body.get("path") or "")
    win = getattr(S, "window", None)
    if win is None:
        return project_open_file({"path": path})
    try:
        win.restore()
        win.show()
    except Exception:
        pass
    threading.Thread(target=lambda: win.evaluate_js(f"window.musicoOpenFile && window.musicoOpenFile({json.dumps(path)})"), daemon=True).start()
    return ok()


@app.post("/api/project/recover")
def project_recover():
    store().recover()
    return {"version": store().version}


@app.post("/api/project/discard")
def project_discard():
    store().discard()
    return ok()


@app.post("/api/app/close")
def app_close(body: dict = Body(default={})):
    """Called by the window after asking about unsaved changes: save or discard, then close."""
    act = body.get("action")
    if act in ("asking", "cancel"):  # the page answered: wait for the person
        S.close_prompt_at = None
        return ok()
    if act == "save":
        try:
            _save_all()
        except HTTPException as e:
            print("save on close:", e.detail, flush=True)
    elif act == "discard":
        store().discard()
    S.allow_close = True
    win = getattr(S, "window", None)
    if win is not None:
        threading.Timer(0.15, win.destroy).start()
    return ok()


def _autosave_loop():
    while True:
        time.sleep(15)
        try:
            mins = float(load_settings().get("autosave_minutes", 0) or 0)
            st = S.store
            if mins > 0 and st is not None and st.dirty and time.time() - st.saved_at >= mins * 60:
                st.save()
                songfile.save_linked(st)
        except Exception as e:
            print("autosave:", e, flush=True)


@app.get("/api/autosave")
def autosave_get():
    return {"minutes": float(load_settings().get("autosave_minutes", 0) or 0)}


@app.post("/api/autosave")
def autosave_set(body: dict = Body(...)):
    update_settings(autosave_minutes=float(body.get("minutes", 0) or 0))
    return ok()


@app.post("/api/undo")
def undo():
    return {"changed": store().step_back(False), "version": store().version}


@app.post("/api/redo")
def redo():
    return {"changed": store().step_back(True), "version": store().version}


@app.get("/api/projects")
def projects():
    return P.Store.list_all()


def _stop_live():
    try:
        vst.live.stop()
    except RuntimeError:
        pass


@app.post("/api/project/new")
def project_new(body: dict = Body(default={})):
    _stop_live()
    S.store = P.Store.create(body.get("name") or "Untitled", float(body.get("bpm") or 130))
    return {"version": S.store.version}


@app.post("/api/project/open")
def project_open(body: dict = Body(...)):
    _stop_live()
    S.store = P.Store.open(body["id"])
    return {"version": S.store.version}


# ---------------------------------------------------------------- project library
@app.get("/api/library")
def library_list():
    st = store()
    return {"projects": LIB.list_projects(), "current": st.data["id"], "show_at_start": LIB.show_at_start(),
            "opened_file": S.opened_file, "icons": list(LIB.ICONS), "colors": P.COLORS}


@app.post("/api/library/prefs")
def library_prefs(body: dict = Body(...)):
    if "show_at_start" in body:
        LIB.set_show_at_start(bool(body["show_at_start"]))
    return ok(show_at_start=LIB.show_at_start())


@app.post("/api/library/{pid}")
def library_edit(pid: str, body: dict = Body(...)):
    """Change a song's name, color or icon. The open song is renamed like any edit (undo works, Save keeps it)."""
    LIB.folder(pid)
    out = {}
    if "name" in body:
        name = LIB.clean_name(body["name"])
        st = store()
        if pid == st.data["id"]:
            st.edit(lambda d: d.update(name=name))
            out["version"] = st.version
        else:
            LIB.rename_on_disk(pid, name)
        out["name"] = name
    if "color" in body or "icon" in body:
        LIB.set_look(pid, body.get("color"), body.get("icon"))
    return ok(**out)


@app.post("/api/library/{pid}/cover")
def library_cover_set(pid: str, file: UploadFile = File(...)):
    data = file.file.read(LIB.MAX_COVER + 1)
    LIB.set_cover(pid, file.filename or "", data)
    return ok()


@app.delete("/api/library/{pid}/cover")
def library_cover_remove(pid: str):
    LIB.remove_cover(pid)
    return ok()


@app.get("/api/library/{pid}/cover")
def library_cover(pid: str):
    p = LIB.cover_file(LIB.folder(pid))
    if p is None:
        raise HTTPException(404)
    return FileResponse(p, headers={"Cache-Control": "max-age=604800"})


@app.post("/api/open-folder")
def open_folder(body: dict = Body(default={})):
    target = Path(body.get("path") or folder())
    if sys.platform == "win32":
        os.startfile(str(target))  # type: ignore[attr-defined]
    return ok(path=str(target))


@app.post("/api/open-url")
def open_url(body: dict = Body(...)):
    import webbrowser
    webbrowser.open(body["url"])
    return ok()


# ---------------------------------------------------------------- media & sounds
AUDIO_EXT = {".wav", ".mp3", ".flac", ".ogg", ".aif", ".aiff", ".m4a"}


def save_upload(f: UploadFile, prefix: str, dest_dir: Path | None = None) -> Path:
    ext = Path(f.filename or "x.wav").suffix.lower()
    if ext not in AUDIO_EXT:
        raise ValueError(f"Unsupported audio type {ext}")
    stem = "".join(c for c in Path(f.filename).stem if c.isalnum() or c in "-_ ")[:40] or "audio"
    d = dest_dir or folder() / "media"
    out = d / f"{prefix}{stem}_{P.uid()}{ext}"
    with open(out, "wb") as w:
        shutil.copyfileobj(f.file, w)
    return out


@app.post("/api/media/upload")
def media_upload(file: UploadFile = File(...)):
    p = save_upload(file, "imp_")
    secs = vst.read_audio(str(p)).shape[1] / SR
    return {"src": "media:" + p.name, "name": Path(file.filename).stem, "seconds": secs}


@app.post("/api/import")
def import_audio(file: UploadFile = File(...), start_beat: float = Form(0), insert: int | None = Form(None)):
    p = save_upload(file, "imp_")
    secs = vst.read_audio(str(p)).shape[1] / SR
    ch = store().edit(lambda d: P.add_audio(d, "media:" + p.name, Path(file.filename).stem[:24], start_beat, secs, insert))
    return {"channel": ch["id"], "version": store().version}


@app.get("/files/{rel:path}")
def files(rel: str):
    base = folder().resolve()
    path = (base / rel).resolve()
    if base not in path.parents or not path.exists():
        raise HTTPException(404)
    return FileResponse(path)


@app.get("/packs/{rel:path}")
def pack_file(rel: str):
    base = packs.PACKS.resolve()
    path = (base / rel).resolve()
    if base not in path.parents or not path.exists():
        raise HTTPException(404)
    return FileResponse(path, headers={"Cache-Control": "max-age=86400"})


@app.get("/api/realinst")
def realinst_list():
    from . import realinst
    return realinst.manifest()


@app.get("/real/{iid}/{k}")
def realinst_sample(iid: str, k: int):
    from . import realinst
    if iid not in realinst.INST or not 0 <= k < len(realinst.INST[iid]["zones"]):
        raise HTTPException(404)
    try:
        p = realinst.sample(iid, k)
    except Exception as e:
        raise HTTPException(502, f"Could not download the sample: {e}")
    return FileResponse(p, headers={"Cache-Control": "max-age=604800"})


@app.post("/api/realinst/{iid}/download")
def realinst_download(iid: str):
    from . import realinst
    if iid not in realinst.INST:
        raise HTTPException(404)
    return realinst.download_all(iid)


@app.post("/api/realinst/{iid}/delete")
def realinst_delete(iid: str):
    from . import realinst
    realinst.delete(iid)
    return {"ok": True}


@app.get("/sounds/{rel:path}")
def sounds_file(rel: str):
    from . import realinst
    base = realinst.SOUNDS.resolve()
    path = (base / rel).resolve()
    if base not in path.parents or not path.exists():
        raise HTTPException(404)
    return FileResponse(path, headers={"Cache-Control": "max-age=604800"})


@app.get("/api/freesound/search")
def freesound_search(q: str, lic: str = "cc0", page: int = 1):
    from . import realinst
    key = load_settings().get("freesound_key")
    if not key:
        raise HTTPException(400, "Add your free Freesound API key first")
    try:
        return realinst.fs_search(q, key, lic, page)
    except ValueError as e:
        raise HTTPException(401, str(e))
    except Exception as e:
        raise HTTPException(502, f"Freesound: {e}")


@app.post("/api/freesound/get")
def freesound_get(body: dict = Body(...)):
    from . import realinst
    try:
        fn = realinst.fs_get(int(body["id"]), body.get("name", ""), body["url"], body.get("user", ""), body.get("license", ""))
    except Exception as e:
        raise HTTPException(502, str(e))
    return {"src": "sound:freesound/" + fn, "name": fn}


@app.get("/api/freesound/list")
def freesound_list():
    from . import realinst
    return realinst.fs_list()


@app.post("/api/freesound/key")
def freesound_key(body: dict = Body(...)):
    update_settings(freesound_key=(body.get("key") or "").strip() or None)
    return {"ok": True}


@app.get("/api/userfile")
def user_file(path: str):
    p = Path(path).resolve()
    roots = [Path(f).resolve() for f in load_settings().get("sample_folders", [])]
    if not any(r == p or r in p.parents for r in roots) or not p.exists():
        raise HTTPException(403)
    return FileResponse(p)


@app.get("/api/packs")
def packs_list():
    try:
        return packs.list_packs(load_settings().get("sample_folders", []))
    except RuntimeError:
        return []


@app.post("/api/sample-folders")
def sample_folders(body: dict = Body(...)):
    update_settings(sample_folders=[f for f in body.get("folders", []) if f])
    return packs_list()


@app.get("/api/rendered")
def rendered():
    ex = folder() / "exports"
    rec = sorted([f.name for f in (folder() / "media").glob("rec_*")])
    return {"exports": sorted([f.name for f in ex.glob("*.wav")], reverse=True), "recorded": rec}


# ---------------------------------------------------------------- recording
@app.get("/api/audio/devices")
def devices():
    d = _asio.devices()
    st = load_settings()
    d["selected"] = st.get("input_device")
    d["asio_output"] = st.get("asio_name") or st.get("asio_output")
    d["asio_block"] = st.get("asio_block", 256)
    d["asio_input"] = st.get("asio_input", "1")
    d["bridge"] = _asio.bridge.status()
    return d


@app.post("/api/audio/asio")
def set_asio(body: dict = Body(...)):
    dev = body.get("device")
    update_settings(asio_output=dev if isinstance(dev, int) else None, asio_name=dev if isinstance(dev, str) else None,
                    asio_block=int(body.get("block", 256)), asio_input=str(body.get("inputs", "1")))
    return ok()


@app.post("/api/audio/monitor")
def audio_monitor(body: dict = Body(default={})):
    dev = body.get("device", load_settings().get("input_device"))
    _asio.monitor.start(dev, float(body.get("seconds", 6)))
    return ok()


@app.get("/api/audio/monitor")
def audio_monitor_level():
    return {"level": _asio.monitor.level, "running": _asio.monitor.stream is not None}


@app.websocket("/ws/asio")
async def ws_asio(ws: WebSocket):
    """The window streams its master output here; the bridge plays it on the ASIO driver."""
    await ws.accept()
    try:
        hello = _asio.parse_hello(await ws.receive_text())
        try:
            info = await asyncio.to_thread(_asio.bridge.start, hello["device"], hello["rate"], hello["block"], hello["inputs"])
            await ws.send_text(json.dumps({"ok": True, **info}))
        except Exception as e:
            print("asio bridge:", e, flush=True)
            await ws.send_text(json.dumps({"ok": False, "error": str(e)}))
            return

        async def send_input():  # the microphone, from the driver to the window, every few milliseconds
            while True:
                data = _asio.bridge.take_input()
                if data:
                    await ws.send_bytes(data)
                await asyncio.sleep(0.003)
        sender = asyncio.create_task(send_input()) if info.get("inputs") else None
        try:
            while True:
                msg = await ws.receive()
                if msg.get("type") == "websocket.disconnect":
                    break
                if msg.get("bytes"):
                    _asio.bridge.push(msg["bytes"])
        finally:
            if sender:
                sender.cancel()
    except WebSocketDisconnect:
        pass
    except Exception as e:
        print("asio bridge:", e, flush=True)
    finally:
        try:
            _asio.bridge.stop()
        except Exception:
            pass


# ---------------------------------------------------------------- updates (GitHub releases)
@app.get("/api/update/check")
def update_check():
    from . import update
    return update.check()


@app.post("/api/update/install")
def update_install():
    from . import update

    def quit_app():
        """Close Musi-Co so the update can replace its files (unsaved work stays recoverable)."""
        try:
            _stop_live()
        finally:
            os._exit(0)
    return {"job": jobs.start("update", lambda job: update.install(job, quit_app))}


@app.get("/api/update/result")
def update_result():
    """What the last update did, once (the page shows it after Musi-Co opens again)."""
    from . import update
    return update.last_result() or {}


# ---------------------------------------------------------------- the window's own title bar (Windows)
@app.get("/api/window")
def window_state():
    from . import winframe
    return {**winframe.state(), "setting": load_settings().get("custom_titlebar", True) is not False}


@app.post("/api/window/action")
def window_action(body: dict = Body(...)):
    from . import winframe
    return winframe.action(str(body.get("action", "")))


@app.post("/api/window/color")
def window_color(body: dict = Body(...)):
    from . import winframe
    c = str(body.get("color", ""))
    if re.fullmatch(r"#[0-9a-fA-F]{6}", c):
        winframe.set_color(c)
    return ok()


@app.post("/api/window/titlebar")
def window_titlebar(body: dict = Body(...)):
    """Musi-Co's own title bar on or off (takes effect the next time Musi-Co opens)."""
    update_settings(custom_titlebar=bool(body.get("on", True)))
    return ok()


@app.post("/api/audio/input")
def set_input(body: dict = Body(...)):
    update_settings(input_device=body.get("device"))
    return ok()


@app.post("/api/record/start")
def record_start(body: dict = Body(default={})):
    _rec.recorder.start(load_settings().get("input_device"), {"beat": float(body.get("start_beat", 0)), "insert": body.get("insert")})
    return ok()


@app.get("/api/record/level")
def record_level():
    return {"recording": recording(), "level": _rec.recorder.level}


@app.post("/api/record/stop")
def record_stop():
    meta = _rec.recorder.meta
    y = _rec.recorder.stop()
    if y.shape[1] < SR * 0.2:
        return ok(channel=None)
    name = f"rec_{time.strftime('%H%M%S')}_{P.uid()}.wav"
    vst.write_wav(folder() / "media" / name, y, 24)
    ch = store().edit(lambda d: P.add_audio(d, "media:" + name, "Vocal take", meta.get("beat", 0), y.shape[1] / SR, meta.get("insert")))
    return ok(channel=ch["id"], version=store().version)


# ---------------------------------------------------------------- plugins
@app.get("/api/plugins")
def plugins_list():
    return {"plugins": plugins.list_plugins(), "failed": plugins.list_failed(), "scanning": S.plugin_scan or plugins.SCAN["running"],
            "folders": [str(f) for f in plugins.system_folders()],
            "user_folders": load_settings().get("plugin_folders", []), "musico_folder": str(PLUGINS)}


@app.post("/api/plugins/scan")
def plugins_scan():
    return {"job": jobs.start("scan", plugins.scan)}


@app.post("/api/plugins/folders")
def plugins_folders(body: dict = Body(...)):
    update_settings(plugin_folders=[f for f in body.get("folders", []) if f])
    return {"job": jobs.start("scan", plugins.scan)}


@app.get("/api/plugins/library")
def plugins_library():
    have = {Path(p["path"]).name.lower().replace(" ", "") for p in plugins.list_plugins()}
    out = []
    for item in plugins.LIBRARY:
        key = item["name"].lower().replace(" ", "")[:5]
        out.append({k: v for k, v in item.items() if k != "patterns"} | {"installed": any(key in h for h in have)})
    return out


@app.post("/api/plugins/library/{key}/install")
def plugins_install(key: str):
    return {"job": jobs.start("plugin-install", plugins.install_from_library, key)}


@app.post("/api/plugins/install-file")
def plugins_install_file(file: UploadFile = File(...)):
    dest = DOWNLOADS / Path(file.filename).name
    with open(dest, "wb") as out:
        shutil.copyfileobj(file.file, out)
    return {"job": jobs.start("plugin-install", plugins.install_from_file, dest)}


@app.post("/api/dialog/folder")
def dialog_folder():
    try:
        import webview
        kind = webview.FileDialog.FOLDER if hasattr(webview, "FileDialog") else webview.FOLDER_DIALOG
        res = webview.windows[0].create_file_dialog(kind)
        return {"path": res[0] if res else None}
    except Exception:
        return {"path": None}


# ---------------------------------------------------------------- VST
@app.post("/api/vst/render")
def vst_render(body: dict = Body(...)):
    return vst.render_instrument(folder(), body["key"], body["path"], body.get("plugin_name", ""), body.get("state"),
                                 body.get("events", []), float(body["length"]))


@app.post("/api/vst/chain")
def vst_chain(key: str = Form(...), chain: str = Form(...), bpm: float = Form(120), file: UploadFile = File(...)):
    tmp = folder() / "renders" / f"_in_{key}.wav"
    with open(tmp, "wb") as w:
        shutil.copyfileobj(file.file, w)
    return vst.process_chain(folder(), key, str(tmp), json.loads(chain), bpm)


@app.post("/api/vst/params")
def vst_params(body: dict = Body(...)):
    return vst.params(folder(), body["key"], body["path"], body.get("plugin_name", ""), body.get("state"))


@app.post("/api/vst/param")
def vst_param(body: dict = Body(...)):
    return vst.set_param(folder(), body["key"], body["path"], body.get("plugin_name", ""), body.get("state"), body["name"], float(body["raw"]))


def _state_saved(key, sid):
    # the plugin window closed or saved: point the channel/effect at the new state and bump the version
    def fn(d):
        for c in d["channels"]:
            if c["id"] == key:
                c["state"] = sid
                c["state_rev"] = time.time()
        for ins in d["mixer"]:
            for f in ins["fx"]:
                if f["id"] == key:
                    f["state"] = sid
                    f["state_rev"] = time.time()
    if S.store:
        S.store.edit(fn)


def _open_slot(body: dict):
    key = body["key"]
    sid = body.get("state") or f"{key}.bin"
    return key, live().ensure(key, body["path"], body.get("plugin_name", ""), folder() / "states" / sid)


@app.post("/api/vst/editor")
def vst_editor(body: dict = Body(...)):
    """Show the plugin's own window: inside the Musi-Co window (do=open/embed), floating above it (do=float), or close it."""
    key, _ = _open_slot(body)
    live().send(key, {"cmd": "editor", "do": body.get("do", "open")})
    return ok(**live().info(key))


@app.post("/api/vst/live/open")
def vst_live_open(body: dict = Body(...)):
    """Load the plugin in its own process (once) and tell the page how to reach it for sound and notes."""
    key, _ = _open_slot(body)
    return ok(**live().info(key))


@app.post("/api/vst/note")
def vst_note(body: dict = Body(...)):
    """A key press when the page can't stream the plugin: the plugin process plays it on the sound card."""
    live().send(body["key"], {"cmd": "on" if body.get("type") == "on" else "off", "p": int(body.get("p", 60)), "v": int(body.get("v", 100))})
    return ok()


@app.post("/api/vst/live/stop")
def vst_live_stop(body: dict = Body(default={})):
    key = body.get("key")
    if key or not body.get("keep"):
        live().stop(key)
    else:
        for k in live().keys():
            if k not in set(body.get("keep") or []):
                live().stop(k)
    return ok()


@app.websocket("/ws/live")
async def ws_live(ws: WebSocket):
    await ws.accept()
    try:
        while True:
            m = json.loads(await ws.receive_text())
            live().send(m["key"], {"cmd": m["type"], "p": m.get("p", 60), "v": m.get("v", 100)})
    except WebSocketDisconnect:
        pass


# ---------------------------------------------------------------- export, mix, renders for MCP
@app.post("/api/export/upload")
def export_upload(file: UploadFile = File(...), master: bool = Form(False), target_lufs: float = Form(-14),
                  reference: UploadFile | None = File(None), request_id: str = Form("")):
    tmp = folder() / "renders" / f"_mix_{P.uid()}.wav"
    with open(tmp, "wb") as w:
        shutil.copyfileobj(file.file, w)
    ref = None
    if reference is not None and reference.filename:
        ref = str(save_upload(reference, "ref_"))

    def run(job):
        res = ai.finish_export(job, folder(), store().data["name"], str(tmp), master, target_lufs, ref)
        tmp.unlink(missing_ok=True)
        if request_id in S.renders:
            S.renders[request_id].update(status="done", result=res)
        return res
    return {"job": jobs.start("export", run)}


def _load_stems(files: list[UploadFile]) -> dict:
    stems = {}
    for f in files:
        tmp = folder() / "renders" / f"_stem_{f.filename}"
        with open(tmp, "wb") as w:
            shutil.copyfileobj(f.file, w)
        stems[int(Path(f.filename).stem.split("_")[-1])] = vst.read_audio(str(tmp))
        tmp.unlink(missing_ok=True)
    return stems


@app.post("/api/ai/mix/analyze")
def mix_analyze(meta: str = Form(...), stems: list[UploadFile] = File(...), request_id: str = Form("")):
    res = ai.analyze_stems(_load_stems(stems), json.loads(meta))
    if request_id in S.renders:
        S.renders[request_id].update(status="done", result=res)
    return res


@app.post("/api/render-request")
def render_request(body: dict = Body(...)):
    rid = uuid.uuid4().hex[:10]
    S.renders[rid] = {"id": rid, "kind": body["kind"], "opts": body.get("opts", {}), "status": "pending", "result": None, "t": time.time()}
    return {"id": rid}


@app.get("/api/render-request/{rid}")
def render_request_get(rid: str):
    r = S.renders.get(rid)
    if not r:
        raise HTTPException(404)
    if r["status"] == "pending" and time.time() - r["t"] > 600:
        r.update(status="error", result="The Musi-Co window did not answer. Is it open?")
    return r


@app.post("/api/render-request/{rid}/taken")
def render_taken(rid: str, body: dict = Body(default={})):
    r = S.renders[rid]
    if body.get("error"):
        r.update(status="error", result=body["error"])
    else:
        r["status"] = "working"
    return ok()


@app.get("/api/jobs/{jid}")
def job(jid: str):
    j = jobs.get(jid)
    if not j:
        raise HTTPException(404)
    return j


@app.post("/api/jobs/{jid}/cancel")
def job_cancel(jid: str):
    if not jobs.cancel(jid):
        raise RuntimeError("This task can't be stopped (it may have just finished).")
    return ok()


# ---------------------------------------------------------------- engine ops (MCP)
@app.put("/api/catalog")
def put_catalog(body: dict = Body(...)):
    S.catalog = body
    return ok()


@app.get("/api/catalog")
def get_catalog():
    return S.catalog


@app.post("/api/ops/{op}")
def ops(op: str, body: dict = Body(default={})):
    from . import ops as O
    fn = getattr(O, "op_" + op, None)
    if not fn:
        raise KeyError(op)
    res = store().edit(lambda d: fn(d, **body))
    return {"result": res, "version": store().version}


# ---------------------------------------------------------------- AI
@app.get("/api/ai/engine")
def ai_engine():
    return ai.ace_status()


@app.post("/api/ai/engine/install")
def ai_engine_install():
    return {"job": jobs.start("ai-install", ai.ace_install)}


@app.post("/api/ai/engine/repair")
def ai_engine_repair():
    return {"job": jobs.start("ai-repair", ai.ace_install, True)}


@app.post("/api/ai/engine/models")
def ai_engine_models():
    return {"job": jobs.start("ai-models", ai.ace_prepare_models)}


@app.get("/api/ai/engine/diagnose")
def ai_engine_diagnose(fresh: int = 0):
    if not fresh and ai._last_diag and time.time() - ai._last_diag.get("time", 0) < 600:
        return ai._last_diag
    return ai.ace_diagnose()


@app.post("/api/ai/engine/start")
def ai_engine_start():
    return ai.ace_start()


@app.post("/api/ai/engine/stop")
def ai_engine_stop():
    return ai.ace_stop()


@app.get("/api/ai/memory")
def ai_memory():
    return ai.memory_report()


@app.post("/api/ai/memory/free")
def ai_memory_free(body: dict = Body(default={})):
    return ai.free_memory(bool(body.get("close_engine")))


@app.get("/api/ai/plan")
def ai_plan():
    return ai.memory_plan()


@app.put("/api/ai/memory-mode")
def ai_memory_mode(body: dict = Body(...)):
    mode = body.get("mode", "auto")
    if mode not in ("auto", "low", "normal"):
        raise RuntimeError("Unknown memory mode")
    update_settings(ai_memory_mode=mode)
    return {"mode": mode, "plan": ai.memory_plan(), "restart_needed": ai.ace_status()["running"]}


@app.get("/api/ai/cloud")
def ai_cloud():
    from . import cloud
    return cloud.providers()


@app.put("/api/ai/cloud/{provider}/key")
def ai_cloud_key(provider: str, body: dict = Body(...)):
    from . import cloud
    return cloud.set_key(provider, body.get("key"))


@app.post("/api/ai/cloud/generate")
def ai_cloud_generate(body: dict = Body(...)):
    from . import cloud
    st = store()
    jid = jobs.start("cloud-" + str(body.get("kind", "music")), cloud.generate, st, body.get("provider", ""),
                     body.get("kind", "music"), body.get("prompt", ""), body.get("lyrics", ""),
                     float(body.get("duration", 60)), body.get("bpm") or st.data["bpm"], body.get("key", ""),
                     bool(body.get("instrumental", True)), body.get("language", "en"), float(body.get("start_beat", 0)),
                     body.get("voice", ""), body.get("model", ""), body.get("text", ""), body.get("style", ""))
    return {"job": jid}


@app.post("/api/ai/generate")
def ai_generate(body: dict = Body(...)):
    st = store()
    jid = jobs.start("generate", ai.ace_generate, st, body.get("prompt", ""), body.get("lyrics", ""),
                     float(body.get("duration", 60)), body.get("bpm") or st.data["bpm"], body.get("key", ""),
                     bool(body.get("instrumental", True)), body.get("language", "en"), float(body.get("start_beat", 0)))
    return {"job": jid}


@app.get("/api/models")
def models():
    return ai.models_list()


@app.get("/api/models/overview")
def models_overview():
    return ai.models_overview()


def _reveal(path: Path):
    """Open a folder in the computer's file explorer."""
    if sys.platform == "win32":
        os.startfile(str(path))  # type: ignore[attr-defined]
    else:
        subprocess.Popen(["open" if sys.platform == "darwin" else "xdg-open", str(path)],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


@app.post("/api/models/open")
def models_open(body: dict = Body(default={})):
    d = ai.model_folder(body.get("repo"), body.get("where"))
    try:
        _reveal(d)
    except Exception as e:
        raise RuntimeError(f"Could not open the folder: {e}. It is {d}")
    return ok(path=str(d))


@app.get("/api/models/search")
def models_search(q: str):
    return ai.model_search(q)


@app.post("/api/models/download")
def models_download(body: dict = Body(...)):
    repo = body["repo"]
    if repo != ai.ACE_MAIN_REPO:
        ai._safe_repo(repo)
    if ai._downloading(repo):
        raise RuntimeError("It is already downloading. Its progress is in the box at the bottom right.")
    return {"job": jobs.start("model-download", ai.model_download, repo, body.get("allow"))}


@app.post("/api/models/verify")
def models_verify(body: dict = Body(...)):
    return {"job": jobs.start("model-check", ai.model_verify, body["repo"], body.get("allow"))}


@app.post("/api/models/repair")
def models_repair(body: dict = Body(...)):
    return {"job": jobs.start("model-repair", ai.model_repair, body["repo"], body.get("allow"))}


@app.post("/api/models/delete")
def models_delete(body: dict = Body(...)):
    return ok(**ai.model_delete(body["repo"]))


@app.post("/api/models/clear-cache")
def models_clear_cache():
    return ok(**ai.clear_shared_cache())


@app.get("/api/mcp/config")
def mcp_config():
    venv_py = INSTALL_DIR / ".venv" / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    py = str(venv_py if venv_py.exists() else Path(sys.executable))
    return {"mcpServers": {"musico": {"command": py, "args": ["-m", "musico.mcp_server"]}}}


@app.get("/api/settings")
def settings():
    return load_settings()


@app.on_event("startup")
def _startup():
    def make_packs():
        try:
            packs.ensure_packs()
        except Exception as e:
            print("packs:", e, flush=True)
    threading.Thread(target=make_packs, daemon=True).start()
    threading.Thread(target=_autosave_loop, daemon=True).start()

    def scan_plugins():
        # finds plugins installed since the last start (e.g. with their own installer or copied into a folder)
        try:
            plugins.scan(retry_failed=False)
        except Exception as e:
            print("plugin scan:", e, flush=True)
        finally:
            S.plugin_scan = False
    S.plugin_scan = True
    threading.Thread(target=scan_plugins, daemon=True).start()
    store()


@app.on_event("shutdown")
def _shutdown():
    _stop_live()


# ---------------------------------------------------------------- components (installed from inside the app)
class C:
    restart = False


@app.get("/api/components")
def components():
    importlib.invalidate_caches()
    missing = [m for m in AUDIO_MODULES if importlib.util.find_spec(m) is None]
    return {"full": not missing, "missing": missing, "restart": C.restart, "uv": bool(find_uv()), "version": __version__}


def _install_components(job):
    uv = find_uv()
    if not uv:
        raise RuntimeError("uv.exe was not found next to Musi-Co. Reinstall Musi-Co.")
    log = INSTALL_DIR / "components.log"
    flags = 0x08000000 if sys.platform == "win32" else 0
    env = dict(os.environ, NO_COLOR="1", UV_PROJECT_ENVIRONMENT=sys.prefix)
    with open(log, "w", encoding="utf-8") as lf:
        p = subprocess.Popen([uv, "sync", "--frozen", "--extra", "full", "--color", "never", "--no-progress"], cwd=str(INSTALL_DIR),
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="ignore", env=env, creationflags=flags)
        n = 0
        last = ""
        for line in p.stdout:
            lf.write(line)
            n += 1
            last = line.strip()[:140] or last
            job.update(min(0.95, 0.03 + n / 120), last)
        if p.wait() != 0:
            raise RuntimeError("Installing the components failed: " + last)
    C.restart = True
    return {"ok": True}


@app.post("/api/components/install")
def components_install():
    return {"job": jobs.start("components", _install_components)}


@app.post("/api/app/restart")
def app_restart():
    exe = INSTALL_DIR / "Musi-Co.exe"
    cmd = [str(exe)] if exe.exists() else [sys.executable.replace("pythonw.exe", "python.exe"), "-m", "musico.app"]
    flags = 0x00000008 if sys.platform == "win32" else 0  # DETACHED_PROCESS
    subprocess.Popen(cmd, cwd=str(INSTALL_DIR), creationflags=flags, close_fds=True)
    _stop_live()
    threading.Timer(0.8, lambda: os._exit(0)).start()
    return ok()


# ------------------------------------------------------------------ looper memories (99 slots, kept outside any song)
def _mem_dir(n: int) -> Path:
    if not 1 <= n <= 99:
        raise HTTPException(404)
    return LOOPER / f"mem{n:02d}"


def _mem_meta(d: Path) -> dict | None:
    try:
        return json.loads((d / "memory.json").read_text("utf-8"))
    except (OSError, ValueError):
        return None


@app.get("/api/looper/memories")
def looper_memories():
    out = []
    for n in range(1, 100):
        m = _mem_meta(_mem_dir(n))
        if m:
            out.append({"n": n, "name": str(m.get("name", ""))[:16], "bpm": m.get("bpm"),
                        "tracks": [i for i, t in enumerate(m.get("tracks") or []) if t]})
    return {"memories": out}


@app.get("/api/looper/memory/{n}")
def looper_memory(n: int):
    m = _mem_meta(_mem_dir(n))
    if not m:
        raise HTTPException(404, "This memory is empty.")
    return m


@app.put("/api/looper/memory/{n}")
async def looper_memory_save(n: int, request: Request):
    d = _mem_dir(n)
    form = await request.form()
    try:
        meta = json.loads(form.get("meta") or "{}")
    except ValueError:
        raise HTTPException(400, "Bad memory data.")
    if not isinstance(meta, dict):
        raise HTTPException(400, "Bad memory data.")
    tmp = LOOPER / f".mem{n:02d}_{uuid.uuid4().hex[:8]}"
    tmp.mkdir(parents=True)
    try:
        for i in range(1, 6):
            f = form.get(f"track{i}")
            if f is None or isinstance(f, str):
                continue
            data = await f.read()
            if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
                raise HTTPException(400, f"Track {i} is not a WAV file.")
            (tmp / f"track{i}.wav").write_bytes(data)
        meta["name"] = str(meta.get("name") or f"MEMORY {n:02d}")[:16]
        (tmp / "memory.json").write_text(json.dumps(meta), "utf-8")
        old = None
        if d.exists():
            old = d.with_name(d.name + f".old_{uuid.uuid4().hex[:6]}")
            d.rename(old)
        tmp.rename(d)
        if old:
            shutil.rmtree(old, ignore_errors=True)
    finally:
        if tmp.exists():
            shutil.rmtree(tmp, ignore_errors=True)
    return ok()


@app.put("/api/looper/memory/{n}/name")
def looper_memory_rename(n: int, body: dict = Body(...)):
    d = _mem_dir(n)
    m = _mem_meta(d)
    if not m:
        raise HTTPException(404, "This memory is empty.")
    m["name"] = str(body.get("name") or "")[:16] or f"MEMORY {n:02d}"
    (d / "memory.json").write_text(json.dumps(m), "utf-8")
    return ok()


@app.delete("/api/looper/memory/{n}")
def looper_memory_delete(n: int):
    shutil.rmtree(_mem_dir(n), ignore_errors=True)
    return ok()


@app.get("/api/looper/memory/{n}/track/{i}")
def looper_memory_track(n: int, i: int):
    if not 1 <= i <= 5:
        raise HTTPException(404)
    p = _mem_dir(n) / f"track{i}.wav"
    if not p.exists():
        raise HTTPException(404)
    return FileResponse(p, media_type="audio/wav", headers={"Cache-Control": "no-store"})


app.mount("/", StaticFiles(directory=str(WEB_DIR), html=True), name="web")

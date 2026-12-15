"""Musi-Co song files (.musico): one file that holds a whole song, to keep, copy or send.

Inside it is a zip archive:
    musico.json     what the file is (app, file version, song name, when it was saved)
    project.json    the song
    media/          its recordings and imported sounds
    states/         the settings of its VST plugins
Sounds taken from your own sample folders or from downloaded packs are copied in too (and the song points to the
copies), so the file opens the same on another computer. Built-in sounds stay out: every Musi-Co has them.
"""
import json
import os
import time
import zipfile
from pathlib import Path

from . import __version__
from . import project as P
from .paths import PROJECTS, load_settings, update_settings

EXT = ".musico"
FILE_VERSION = 1
_AUDIO_STORED = {".wav", ".mp3", ".flac", ".ogg", ".m4a", ".aif", ".aiff"}  # already compressed or not worth it


class SongFileError(Exception):
    pass


def _walk(obj, fn):
    """Call fn on every string in the song and put back what it returns."""
    if isinstance(obj, dict):
        return {k: _walk(v, fn) for k, v in obj.items()}
    if isinstance(obj, list):
        return [_walk(v, fn) for v in obj]
    if isinstance(obj, str):
        return fn(obj)
    return obj


def _outside_file(src: str) -> Path | None:
    """The file behind a sound that lives outside the song folder, if it should travel with the song."""
    try:
        if src.startswith("user:"):
            p = Path(src[5:])
        elif src.startswith("pack:"):
            from .packs import PACKS
            p = PACKS / src[5:]
        else:
            return None
        return p if p.is_file() else None
    except (OSError, ValueError):
        return None


def write(folder: Path, data: dict, dest: Path) -> Path:
    """Write the song in `folder` (with `data` as its content) to the file `dest`."""
    dest = Path(dest)
    if dest.suffix.lower() != EXT:
        dest = dest.with_name(dest.name + EXT)
    dest.parent.mkdir(parents=True, exist_ok=True)
    extra: dict[str, Path] = {}

    def bring(s: str) -> str:
        p = _outside_file(s)
        if p is None:
            return s
        name = f"ext_{P.uid()}_{p.name}"[:120]
        for k, v in extra.items():
            if v == p:
                name = k
                break
        extra[name] = p
        return "media:" + name

    song = _walk(data, bring)
    tmp = dest.with_name(dest.name + ".tmp")
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("musico.json", json.dumps({"app": "Musi-Co", "file_version": FILE_VERSION, "app_version": __version__,
                                              "name": data.get("name", ""), "saved": time.strftime("%Y-%m-%dT%H:%M:%S")}, indent=1))
        z.writestr("project.json", json.dumps(song, separators=(",", ":")))
        for sub in ("media", "states"):
            base = folder / sub
            if not base.is_dir():
                continue
            for f in sorted(base.rglob("*")):
                if f.is_file():
                    kind = zipfile.ZIP_STORED if f.suffix.lower() in _AUDIO_STORED else zipfile.ZIP_DEFLATED
                    z.write(f, f"{sub}/{f.relative_to(base).as_posix()}", compress_type=kind)
        for name, p in extra.items():
            z.write(p, f"media/{name}", compress_type=zipfile.ZIP_STORED if p.suffix.lower() in _AUDIO_STORED else zipfile.ZIP_DEFLATED)
    os.replace(tmp, dest)
    return dest


def _safe_members(z: zipfile.ZipFile):
    """Only the parts a song file may hold, and never a path that leads outside the song folder."""
    for info in z.infolist():
        name = info.filename.replace("\\", "/")
        if info.is_dir() or name.startswith("/") or ".." in name.split("/") or ":" in name:
            continue
        if name in ("project.json", "musico.json") or name.startswith(("media/", "states/")):
            yield info, name


def read_info(src: Path) -> dict:
    try:
        with zipfile.ZipFile(src) as z:
            info = json.loads(z.read("musico.json")) if "musico.json" in z.namelist() else {}
            song = json.loads(z.read("project.json"))
    except (zipfile.BadZipFile, KeyError, json.JSONDecodeError, OSError) as e:
        raise SongFileError(f"This isn't a Musi-Co song file, or it is damaged ({e}).")
    if int(info.get("file_version", 1)) > FILE_VERSION:
        raise SongFileError("This song was saved by a newer Musi-Co. Update Musi-Co to open it.")
    if song.get("format") != P.FORMAT:
        raise SongFileError("This song was made with an older Musi-Co and can't be opened.")
    return {"info": info, "song": song}


def import_file(src: Path, into: str | None = None) -> str:
    """Unpack a song file into Musi-Co's songs. Returns the song's id. With `into`, it replaces that song's content."""
    src = Path(src)
    got = read_info(src)
    song = got["song"]
    pid = into or f"{P.slug(song.get('name') or src.stem)}_{P.uid()}"
    folder = PROJECTS / pid
    folder.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(src) as z:
        for info, name in _safe_members(z):
            if name in ("project.json", "musico.json"):
                continue
            out = (folder / name).resolve()
            if folder.resolve() not in out.parents:
                continue
            out.parent.mkdir(parents=True, exist_ok=True)
            with z.open(info) as r, open(out, "wb") as w:
                while chunk := r.read(1 << 20):
                    w.write(chunk)
    song["id"] = pid
    song["version"] = int(song.get("version", 0))
    (folder / "project.json").write_text(json.dumps(song, separators=(",", ":")), "utf-8")
    (folder / P.WORK).unlink(missing_ok=True)
    link(pid, src)
    return pid


# ---------------------------------------------------------------- which song belongs to which file
def links() -> dict:
    return dict(load_settings().get("song_files") or {})


def link(pid: str, path: Path):
    path = Path(path)
    m = links()
    m[pid] = {"path": str(path), "mtime": path.stat().st_mtime if path.exists() else 0}
    update_settings(song_files=m)


def linked(pid: str) -> Path | None:
    e = links().get(pid)
    return Path(e["path"]) if e else None


def open_path(path: Path) -> str:
    """The song for a file: the one already made from it if the file hasn't changed since, else a fresh copy from it."""
    path = Path(path).resolve()
    for pid, e in links().items():
        try:
            same = Path(e["path"]).resolve() == path
        except OSError:
            same = False
        if same and (PROJECTS / pid / "project.json").exists():
            if path.stat().st_mtime <= float(e.get("mtime", 0)) + 1:
                return pid
            return import_file(path, into=pid)
    return import_file(path)


def save_linked(store) -> Path | None:
    """After a save: write the song to its file too, if it has one."""
    dest = linked(store.data["id"])
    if dest is None:
        return None
    out = write(store.folder, store.data, dest)
    link(store.data["id"], out)
    return out

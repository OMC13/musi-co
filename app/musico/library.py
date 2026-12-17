"""The project library: every song in one place, with its name, a cover picture, or an icon and a color.

A song's look is kept beside it in library.json (and cover.<ext>), outside project.json, so changing a cover
never touches the song, its undo history or its unsaved changes.
"""
import json
import re
import time
from pathlib import Path

from . import project as P
from .paths import PROJECTS, load_settings, update_settings

META = "library.json"
COVER_EXT = {".png", ".jpg", ".jpeg", ".webp", ".gif"}
MAX_COVER = 12 * 1024 * 1024
ICONS = ("note", "notes", "mic", "drum", "keys", "wave", "headphones", "guitar", "vinyl", "bolt", "fire", "star", "heart", "moon", "sun", "rocket")
_HEX = re.compile(r"^#[0-9A-Fa-f]{6}$")


def folder(pid: str) -> Path:
    """The folder of a song in the library, refusing anything that isn't one."""
    pid = str(pid or "")
    if not pid or pid != Path(pid).name or pid.startswith(".") or "\\" in pid or ":" in pid:
        raise KeyError(f"song {pid}")
    f = PROJECTS / pid
    if not (f / "project.json").is_file():
        raise KeyError(f"song {pid}")
    return f


def meta(f: Path) -> dict:
    try:
        d = json.loads((f / META).read_text("utf-8"))
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def _write_meta(f: Path, d: dict):
    tmp = f / (META + ".tmp")
    tmp.write_text(json.dumps(d, indent=1), "utf-8")
    tmp.replace(f / META)


def cover_file(f: Path) -> Path | None:
    for p in sorted(f.glob("cover.*")):
        if p.suffix.lower() in COVER_EXT and p.is_file():
            return p
    return None


def _default_color(pid: str) -> str:
    return P.COLORS[sum(map(ord, pid)) % len(P.COLORS)]


def entry(f: Path, d: dict) -> dict:
    m = meta(f)
    cov = cover_file(f)
    pj = f / "project.json"
    work = f / P.WORK
    modified = max(pj.stat().st_mtime, work.stat().st_mtime if work.exists() else 0)
    return {"id": d["id"], "name": d.get("name") or "Untitled", "bpm": d.get("bpm", 130), "channels": len(d.get("channels", [])),
            "patterns": len(d.get("patterns", [])), "created": d.get("created") or pj.stat().st_ctime, "modified": modified,
            "color": m.get("color") if _HEX.match(str(m.get("color", ""))) else _default_color(d["id"]),
            "icon": m.get("icon") if m.get("icon") in ICONS else "note",
            "cover": f"/api/library/{d['id']}/cover?v={int(cov.stat().st_mtime)}" if cov else None,
            "unsaved": work.exists()}


def list_projects() -> list[dict]:
    out = []
    for pj in PROJECTS.glob("*/project.json"):
        try:
            d = json.loads(pj.read_text("utf-8"))
            if d.get("format") != P.FORMAT or d.get("id") != pj.parent.name:
                continue
            out.append(entry(pj.parent, d))
        except Exception:
            pass
    return sorted(out, key=lambda x: -x["modified"])


def set_look(pid: str, color: str | None = None, icon: str | None = None) -> dict:
    f = folder(pid)
    m = meta(f)
    if color is not None:
        if not _HEX.match(color):
            raise ValueError("A color looks like #FF5A3C.")
        m["color"] = color.upper()
    if icon is not None:
        if icon not in ICONS:
            raise ValueError(f"Unknown icon {icon}.")
        m["icon"] = icon
    m["changed"] = time.time()
    _write_meta(f, m)
    return m


def rename_on_disk(pid: str, name: str):
    """Rename a song that isn't open: its saved copy and its unsaved working copy both get the new name."""
    name = clean_name(name)
    f = folder(pid)
    for fn in ("project.json", P.WORK):
        p = f / fn
        if not p.exists():
            continue
        d = json.loads(p.read_text("utf-8"))
        d["name"] = name
        tmp = p.with_name(p.name + ".tmp")
        tmp.write_text(json.dumps(d, separators=(",", ":")), "utf-8")
        tmp.replace(p)
    return name


def clean_name(name: str) -> str:
    name = " ".join(str(name or "").split())[:80]
    if not name:
        raise ValueError("A song needs a name.")
    return name


def set_cover(pid: str, filename: str, data: bytes) -> Path:
    f = folder(pid)
    ext = Path(filename or "").suffix.lower()
    if ext not in COVER_EXT:
        raise ValueError("A cover can be a PNG, JPG, WebP or GIF picture.")
    if len(data) > MAX_COVER:
        raise ValueError("That picture is too big for a cover (12 MB at most).")
    if not _looks_like_image(data):
        raise ValueError("That file isn't a picture Musi-Co can show.")
    remove_cover(pid)
    out = f / ("cover" + (".jpg" if ext == ".jpeg" else ext))
    tmp = out.with_name(out.name + ".tmp")
    tmp.write_bytes(data)
    tmp.replace(out)
    return out


def _looks_like_image(b: bytes) -> bool:
    return (b.startswith(b"\x89PNG\r\n\x1a\n") or b.startswith(b"\xff\xd8\xff") or b.startswith((b"GIF87a", b"GIF89a"))
            or (b[:4] == b"RIFF" and b[8:12] == b"WEBP"))


def remove_cover(pid: str):
    f = folder(pid)
    for p in f.glob("cover.*"):
        if p.suffix.lower() in COVER_EXT:
            p.unlink(missing_ok=True)


def show_at_start() -> bool:
    return bool(load_settings().get("library_at_start", True))


def set_show_at_start(on: bool):
    update_settings(library_at_start=bool(on))

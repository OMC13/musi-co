"""Updates from GitHub releases, applied by Musi-Co itself.

Every release from now on carries `musico-update.json`: the list of Musi-Co's files with their size and SHA-256.
Musi-Co compares it with the files it has, downloads only the ones that changed (each one checked against the
list), then closes; a small helper (updater_apply.py) swaps the files in, updates the Python libraries only if
pyproject.toml or uv.lock changed, and opens Musi-Co again. If anything goes wrong the old files are put back.

A release without that list falls back to running its installer in update mode (silent, then Musi-Co reopens).
"""
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse
import zipfile
from pathlib import Path

import httpx

from . import __version__
from .paths import DATA, DOWNLOADS, INSTALL_DIR, LOGS

REPO = "OMC13/musi-co"
API = f"https://api.github.com/repos/{REPO}/releases/latest"
ASSET = re.compile(r"Musi-Co-Setup-.*\.exe$", re.I)
MANIFEST = "musico-update.json"
UPDATE_DIR = DATA / "update"
RESULT = UPDATE_DIR / "result.json"
LAUNCHER_ID = INSTALL_DIR / ".launcher-id"
HEADERS = {"User-Agent": "Musi-Co"}
# Files outside musico/ that the installer puts next to the app. They are updated, never deleted.
TOP_FILES = ("pyproject.toml", "uv.lock", "README.md", "LICENSE", "setup.cmd", "Musi-Co (debug).cmd")
DEPS = ("pyproject.toml", "uv.lock")


def _ver(s: str) -> tuple:
    nums = re.findall(r"\d+", s or "")
    return tuple(int(n) for n in nums[:3]) + (0,) * (3 - len(nums[:3]))


def _sha(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def local_files(root: Path = INSTALL_DIR) -> dict:
    """The files an update may touch, as {"musico/app.py": Path}."""
    out = {}
    for name in TOP_FILES:
        p = root / name
        if p.is_file():
            out[name] = p
    for p in (root / "musico").rglob("*"):
        if p.is_file() and "__pycache__" not in p.parts and p.suffix not in (".pyc", ".pyo"):
            out[p.relative_to(root).as_posix()] = p
    return out


def plan(manifest: dict, root: Path = INSTALL_DIR, launcher_id: str | None = None) -> dict:
    """What to download and what to remove so `root` matches the manifest."""
    files = manifest.get("files", {})
    have = local_files(root)
    changed, size = [], 0
    for key, meta in files.items():
        p = have.get(key)
        if p is None or p.stat().st_size != meta["size"] or _sha(p) != meta["sha256"]:
            changed.append(key)
            size += meta["size"]
    remove = sorted(k for k in have if k.startswith("musico/") and k not in files)
    want = (manifest.get("launcher") or {}).get("id")
    if launcher_id is None:
        try:
            launcher_id = (root / ".launcher-id").read_text().strip()
        except OSError:
            launcher_id = ""
    new_launcher = bool(want and want != launcher_id and (root / "Musi-Co.exe").exists())
    return {"changed": sorted(changed), "remove": remove, "bytes": size, "launcher": new_launcher,
            "deps": any(k in DEPS for k in changed)}


def _get(url: str, timeout: float = 30):
    return httpx.get(url, timeout=timeout, follow_redirects=True, headers=HEADERS)


_cache: dict = {}


def check() -> dict:
    out = {"current": __version__, "latest": None, "newer": False, "notes": "", "url": f"https://github.com/{REPO}/releases",
           "asset": None, "size": 0, "delta": None}
    try:
        r = httpx.get(API, timeout=10, follow_redirects=True, headers={**HEADERS, "Accept": "application/vnd.github+json"})
    except Exception as e:
        out["error"] = f"Could not reach GitHub: {e}"
        return out
    if r.status_code == 404:
        out["error"] = "No release has been published yet."
        return out
    if r.status_code != 200:
        out["error"] = f"GitHub answered {r.status_code}."
        return out
    rel = r.json()
    tag = rel.get("tag_name") or rel.get("name") or ""
    out.update(latest=tag.lstrip("vV"), notes=(rel.get("body") or "")[:6000], url=rel.get("html_url") or out["url"],
               published=rel.get("published_at"))
    assets = {a.get("name", ""): a for a in rel.get("assets", [])}
    for name, a in assets.items():
        if ASSET.search(name):
            out["asset"] = a["browser_download_url"]
            out["size"] = a.get("size", 0)
            break
    out["newer"] = _ver(out["latest"]) > _ver(__version__)
    _cache.clear()
    if out["newer"] and MANIFEST in assets:
        try:
            m = _get(assets[MANIFEST]["browser_download_url"]).json()
            p = plan(m)
            out["delta"] = {"files": len(p["changed"]), "bytes": p["bytes"], "deps": p["deps"], "launcher": p["launcher"]}
            _cache.update(manifest=m, plan=p, assets={k: v["browser_download_url"] for k, v in assets.items()}, tag=tag)
        except Exception as e:
            print("update: could not read the update list:", e, flush=True)
    return out


# ---------------------------------------------------------------- downloading
def _raw_url(tag: str, key: str) -> str:
    return f"https://raw.githubusercontent.com/{REPO}/{urllib.parse.quote(tag)}/app/{urllib.parse.quote(key)}"


def _write_checked(dest: Path, data: bytes, meta: dict) -> None:
    if len(data) != meta["size"] or hashlib.sha256(data).hexdigest() != meta["sha256"]:
        raise ValueError("the file did not match the release")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)


def download(job, m: dict, p: dict, assets: dict, tag: str, stage: Path, raw_url=_raw_url) -> Path:
    files = m["files"]
    shutil.rmtree(stage, ignore_errors=True)
    (stage / "files").mkdir(parents=True)
    todo = list(p["changed"])
    total = max(1, p["bytes"])
    got = 0
    zip_url = assets.get(m.get("zip") or "")
    # many files: one zip is quicker than many small requests
    use_zip = bool(zip_url) and (len(todo) > 60 or p["bytes"] > 0.6 * (m.get("zip_size") or 1 << 40))
    if not use_zip:
        for i, key in enumerate(list(todo)):
            try:
                r = _get(raw_url(tag, key))
                r.raise_for_status()
                _write_checked(stage / "files" / key, r.content, files[key])
            except Exception as e:
                print("update: per-file download failed for", key, "-", e, flush=True)
                break
            todo.remove(key)
            got += files[key]["size"]
            job.update(min(0.9, got / total * 0.9), f"{i + 1} of {len(p['changed'])} files · {got / 1e6:.2f} MB")
    if todo:
        if not zip_url:
            raise RuntimeError("Could not download the update. Check your internet and try again.")
        job.update(0.05, "Downloading the update package")
        buf = io.BytesIO()
        with httpx.stream("GET", zip_url, timeout=60, follow_redirects=True, headers=HEADERS) as r:
            r.raise_for_status()
            n = int(r.headers.get("content-length") or 0)
            for chunk in r.iter_bytes(1 << 16):
                buf.write(chunk)
                if n:
                    job.update(min(0.9, buf.tell() / n * 0.9), f"{buf.tell() / 1e6:.1f} of {n / 1e6:.1f} MB")
        with zipfile.ZipFile(buf) as z:
            for key in todo:
                _write_checked(stage / "files" / key, z.read(key), files[key])
    if p["launcher"]:
        url = assets.get((m.get("launcher") or {}).get("asset") or "")
        if url:
            job.update(0.93, "Downloading the new launcher")
            r = _get(url, timeout=60)
            r.raise_for_status()
            if hashlib.sha256(r.content).hexdigest() == m["launcher"].get("sha256"):
                (stage / "Musi-Co.exe").write_bytes(r.content)
    return stage


# ---------------------------------------------------------------- applying
def _base_python() -> str:
    """The Python that runs the helper: the one the .venv was made from, so the .venv itself stays free to update."""
    base = Path(getattr(sys, "_base_executable", "") or sys.executable)
    if sys.platform == "win32":
        w = base.with_name("pythonw.exe")
        if w.exists():
            return str(w)
    return str(base)


def _relaunch_cmd() -> list:
    exe = INSTALL_DIR / "Musi-Co.exe"
    if exe.exists():
        return [str(exe)]
    py = Path(sys.executable)
    if sys.platform == "win32" and py.name.lower() == "python.exe" and py.with_name("pythonw.exe").exists():
        py = py.with_name("pythonw.exe")
    return [str(py), "-m", "musico.app"]


def _full_components() -> bool:
    import importlib.util
    return importlib.util.find_spec("numpy") is not None and importlib.util.find_spec("pedalboard") is not None


def start_helper(stage: Path, m: dict, p: dict, install_dir: Path = INSTALL_DIR, relaunch: list | None = None) -> list:
    from .paths import find_uv
    UPDATE_DIR.mkdir(parents=True, exist_ok=True)
    helper = UPDATE_DIR / "apply.py"
    shutil.copyfile(Path(__file__).with_name("updater_apply.py"), helper)
    job = {
        "pid": os.getpid(),
        "install_dir": str(install_dir),
        "stage": str(stage),
        "files": p["changed"],
        "remove": p["remove"],
        "deps": p["deps"],
        "uv": find_uv(),
        "extra_full": _full_components(),
        "venv": sys.prefix,
        "launcher": str(stage / "Musi-Co.exe") if (stage / "Musi-Co.exe").exists() else None,
        "launcher_id": (m.get("launcher") or {}).get("id"),
        "from": __version__,
        "to": m["version"],
        "relaunch": relaunch if relaunch is not None else _relaunch_cmd(),
        "result": str(RESULT),
        "log": str(LOGS / "update.log"),
    }
    (stage / "job.json").write_text(json.dumps(job, indent=1), "utf-8")
    cmd = [_base_python(), "-I", str(helper), str(stage / "job.json")]
    if sys.platform == "win32":
        flags = 0x00000008 | 0x00000200 | 0x08000000  # detached, own process group, no console window
        subprocess.Popen(cmd, cwd=str(UPDATE_DIR), creationflags=flags, close_fds=True)
    else:
        subprocess.Popen(cmd, cwd=str(UPDATE_DIR), close_fds=True, start_new_session=True)
    return cmd


def _run_installer(job, info: dict) -> dict:
    DOWNLOADS.mkdir(parents=True, exist_ok=True)
    dest = DOWNLOADS / info["asset"].rsplit("/", 1)[-1]
    with httpx.stream("GET", info["asset"], timeout=60, follow_redirects=True, headers=HEADERS) as r:
        r.raise_for_status()
        total = int(r.headers.get("content-length") or info["size"] or 0)
        got = 0
        with open(dest, "wb") as f:
            for chunk in r.iter_bytes(1 << 16):
                f.write(chunk)
                got += len(chunk)
                if total:
                    job.update(min(0.97, got / total), f"{got / 1e6:.1f} of {total / 1e6:.1f} MB")
    if sys.platform == "win32":
        # /UPDATE: the installer works silently in Musi-Co's folder, then opens Musi-Co again
        subprocess.Popen([str(dest), "/UPDATE"], cwd=str(INSTALL_DIR), creationflags=0x00000008, close_fds=True)
    return {"action": "restarting", "version": info["latest"], "installer": True}


def install(job, quit_app=None) -> dict:
    info = check()
    if info.get("error"):
        raise RuntimeError(info["error"])
    if not info["newer"]:
        return {"action": "up_to_date", "current": info["current"]}
    if info.get("delta") is not None and _cache.get("manifest"):
        m, p = _cache["manifest"], _cache["plan"]
        stage = download(job, m, p, _cache["assets"], _cache["tag"], UPDATE_DIR / m["version"])
        job.update(0.98, "Restarting Musi-Co")
        start_helper(stage, m, p)
        res = {"action": "restarting", "version": m["version"], "files": len(p["changed"]), "bytes": p["bytes"]}
    elif info["asset"]:
        res = _run_installer(job, info)
    else:
        return {"action": "open_page", "url": info["url"], "message": "This release has no Windows installer attached. The release page is open."}
    if quit_app:
        threading.Timer(1.5, quit_app).start()
    return res


def last_result() -> dict | None:
    """What the last update did (shown once after Musi-Co opens again)."""
    try:
        r = json.loads(RESULT.read_text("utf-8"))
    except Exception:
        return None
    try:
        RESULT.unlink()
    except OSError:
        pass
    if time.time() - r.get("at", 0) > 7 * 86400:
        return None
    return r

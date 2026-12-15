"""Updates from GitHub releases: check the latest release and run its installer."""
import os
import re
import subprocess
import sys
import threading

import httpx

from . import __version__
from .paths import DOWNLOADS, INSTALL_DIR

REPO = "OMC13/musi-co"
API = f"https://api.github.com/repos/{REPO}/releases/latest"
ASSET = re.compile(r"Musi-Co-Setup-.*\.exe$", re.I)


def _ver(s: str) -> tuple:
    nums = re.findall(r"\d+", s or "")
    return tuple(int(n) for n in nums[:3]) + (0,) * (3 - len(nums[:3]))


def check() -> dict:
    out = {"current": __version__, "latest": None, "newer": False, "notes": "", "url": f"https://github.com/{REPO}/releases", "asset": None, "size": 0}
    try:
        r = httpx.get(API, timeout=10, follow_redirects=True, headers={"Accept": "application/vnd.github+json", "User-Agent": "Musi-Co"})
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
    out.update(latest=tag.lstrip("vV"), notes=(rel.get("body") or "")[:6000], url=rel.get("html_url") or out["url"], published=rel.get("published_at"))
    for a in rel.get("assets", []):
        if ASSET.search(a.get("name", "")):
            out["asset"] = a["browser_download_url"]
            out["size"] = a.get("size", 0)
            break
    out["newer"] = _ver(out["latest"]) > _ver(__version__)
    return out


def install(job) -> dict:
    info = check()
    if info.get("error"):
        raise RuntimeError(info["error"])
    if not info["newer"]:
        return {"action": "up_to_date", "current": info["current"]}
    if not info["asset"]:
        return {"action": "open_page", "url": info["url"], "message": "This release has no Windows installer attached. The release page is open."}
    DOWNLOADS.mkdir(parents=True, exist_ok=True)
    dest = DOWNLOADS / info["asset"].rsplit("/", 1)[-1]
    with httpx.stream("GET", info["asset"], timeout=60, follow_redirects=True, headers={"User-Agent": "Musi-Co"}) as r:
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
        flags = 0x00000008  # DETACHED_PROCESS
        subprocess.Popen([str(dest)], cwd=str(INSTALL_DIR), creationflags=flags, close_fds=True)
        threading.Timer(1.5, lambda: os._exit(0)).start()
    return {"action": "installer_started", "file": str(dest), "version": info["latest"]}

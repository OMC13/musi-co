"""Real-instrument libraries: free (CC0) multisampled recordings fetched on first use, plus Freesound search.

Sample sets: VSCO 2 Community Edition and VCSL (Versilian Studios), FreePats FSBS electric guitars.
Files are downloaded from GitHub once and kept in DATA/sounds, so they play offline afterwards."""
import json
import re
import threading
from pathlib import Path
from urllib.parse import quote

import httpx

from .paths import DATA

SOUNDS = DATA / "sounds"
REAL = SOUNDS / "real"
FREESOUND = SOUNDS / "freesound"
for p in (REAL, FREESOUND):
    p.mkdir(parents=True, exist_ok=True)

_MANIFEST = json.loads((Path(__file__).resolve().parent / "realinst.json").read_text("utf-8"))
INST = {i["id"]: i for i in _MANIFEST["instruments"]}
_locks: dict[str, threading.Lock] = {}
_jobs: dict[str, dict] = {}


def manifest() -> dict:
    out = []
    for i in _MANIFEST["instruments"]:
        have = sum(1 for k in range(len(i["zones"])) if _path(i, k).exists())
        out.append({**{k: v for k, v in i.items() if k != "base"}, "credit": _MANIFEST["sources"][i["src"]],
                    "cached": have, "total": len(i["zones"]), "job": _jobs.get(i["id"])})
    return {"instruments": out, "sources": _MANIFEST["sources"]}


def _path(inst: dict, k: int) -> Path:
    ext = inst["zones"][k]["f"].rsplit(".", 1)[-1].lower()
    return REAL / inst["id"] / f"{k:03d}.{ext}"


def sample(iid: str, k: int) -> Path:
    """Path of zone k of instrument iid, downloading it first if needed."""
    inst = INST[iid]
    p = _path(inst, k)
    if p.exists():
        return p
    lock = _locks.setdefault(f"{iid}/{k}", threading.Lock())
    with lock:
        if not p.exists():
            url = inst["base"] + quote(inst["zones"][k]["f"])
            p.parent.mkdir(parents=True, exist_ok=True)
            tmp = p.with_suffix(".part")
            with httpx.stream("GET", url, follow_redirects=True, timeout=60) as r:
                r.raise_for_status()
                with open(tmp, "wb") as f:
                    for chunk in r.iter_bytes():
                        f.write(chunk)
            tmp.replace(p)
    return p


def download_all(iid: str) -> dict:
    inst = INST[iid]
    if _jobs.get(iid, {}).get("running"):
        return _jobs[iid]
    job = _jobs[iid] = {"running": True, "done": 0, "total": len(inst["zones"]), "error": None}

    def run():
        for k in range(len(inst["zones"])):
            try:
                sample(iid, k)
            except Exception as e:  # keep going; a missing zone falls back to its neighbour
                job["error"] = str(e)
            job["done"] = k + 1
        job["running"] = False
    threading.Thread(target=run, daemon=True).start()
    return job


def delete(iid: str) -> None:
    d = REAL / iid
    if d.exists():
        for f in d.iterdir():
            f.unlink()
        d.rmdir()


# ---------------------------------------------------------------- Freesound
FS_API = "https://freesound.org/apiv2/search/text/"
LICENSES = {"cc0": 'license:"Creative Commons 0"', "by": 'license:("Creative Commons 0" OR "Attribution")', "any": ""}


def fs_search(q: str, key: str, lic: str = "cc0", page: int = 1) -> dict:
    params = {"query": q, "token": key, "page": page, "page_size": 30,
              "fields": "id,name,username,license,duration,previews,tags,url"}
    if LICENSES.get(lic):
        params["filter"] = LICENSES[lic]
    r = httpx.get(FS_API, params=params, timeout=20)
    if r.status_code == 401:
        raise ValueError("Freesound rejected the API key")
    r.raise_for_status()
    return r.json()


def fs_get(sid: int, name: str, url: str, user: str, lic: str) -> str:
    """Downloads a Freesound high-quality preview and returns its file name in the sounds folder."""
    if not url.startswith("https://cdn.freesound.org/") and not url.startswith("https://freesound.org/"):
        raise ValueError("not a Freesound preview")
    safe = re.sub(r"[^\w\- .]+", "", name).strip()[:60] or "sound"
    fn = f"{sid}_{safe}.mp3"
    p = FREESOUND / fn
    if not p.exists():
        r = httpx.get(url, timeout=60, follow_redirects=True)
        r.raise_for_status()
        p.write_bytes(r.content)
        credits = FREESOUND / "CREDITS.txt"
        with open(credits, "a", encoding="utf-8") as f:
            f.write(f"{fn}\t{name} by {user} · {lic} · https://freesound.org/s/{sid}/\n")
    return fn


def fs_list() -> list[dict]:
    return [{"name": f.name, "size": f.stat().st_size} for f in sorted(FREESOUND.glob("*.mp3"))]

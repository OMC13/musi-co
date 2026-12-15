"""VST3 hosting: scan folders, keep loaded instances, open plugin windows, install free plugins."""
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import zipfile
from pathlib import Path

import httpx
import pedalboard as pb

from .paths import DATA, DOWNLOADS, PLUGINS, load_settings

CACHE_FILE = DATA / "plugin_cache.json"
_instances: dict[str, object] = {}
_inst_lock = threading.Lock()

# Free / open-source plugins Musi-Co can install in one click.
# Asset names change between releases, so each entry lists patterns tried in order.
LIBRARY = [
    {"key": "surge-xt", "name": "Surge XT", "kind": "Instrument", "license": "GPL-3.0",
     "about": "Huge hybrid synth: wavetable, FM, virtual analog, 2000+ presets.",
     "repo": "surge-synthesizer/releases-xt", "page": "https://surge-synthesizer.github.io/",
     "patterns": [r"win64.*pluginsonly.*\.zip$", r"win64.*\.zip$", r"win64.*\.exe$", r"win.*\.exe$"]},
    {"key": "dexed", "name": "Dexed", "kind": "Instrument", "license": "GPL-3.0",
     "about": "DX7-style FM synth: electric pianos, bells, basses.",
     "repo": "asb2m10/dexed", "page": "https://asb2m10.github.io/dexed/",
     "patterns": [r"win.*\.zip$", r"win.*\.exe$"]},
    {"key": "obxf", "name": "OB-Xf", "kind": "Instrument", "license": "GPL-3.0",
     "about": "Warm polyphonic analog-style synth.",
     "repo": "surge-synthesizer/OB-Xf", "page": "https://github.com/surge-synthesizer/OB-Xf",
     "patterns": [r"win.*\.zip$", r"win.*\.exe$"]},
    {"key": "odin2", "name": "Odin 2", "kind": "Instrument", "license": "GPL-3.0",
     "about": "24-voice semi-modular synth with great basses and leads.",
     "repo": "TheWaveWarden/odin2", "page": "https://thewavewarden.com/odin2",
     "patterns": [r"win.*\.zip$", r"win.*\.exe$"]},
    {"key": "airwindows", "name": "Airwindows Consolidated", "kind": "Effects", "license": "MIT",
     "about": "Hundreds of Airwindows mixing effects in one plugin.",
     "repo": "baconpaul/airwin2rack", "page": "https://github.com/baconpaul/airwin2rack",
     "patterns": [r"airwindows.*win.*\.zip$", r"win.*\.zip$", r"win.*\.exe$"]},
    {"key": "chowtape", "name": "CHOW Tape Model", "kind": "Effect", "license": "GPL-3.0",
     "about": "Analog tape saturation and warmth.",
     "repo": "jatinchowdhury18/AnalogTapeModel", "page": "https://chowdsp.com/products.html#tape",
     "patterns": [r"win.*\.zip$", r"win.*\.exe$"]},
    {"key": "vital", "name": "Vital", "kind": "Instrument", "license": "Free (account)",
     "about": "Popular free wavetable synth. Download from the official site.",
     "repo": None, "page": "https://vital.audio/", "patterns": []},
]


def system_folders() -> list[Path]:
    out = [PLUGINS]
    if sys.platform == "win32":
        cf = os.environ.get("CommonProgramFiles", r"C:\Program Files\Common Files")
        out.append(Path(cf) / "VST3")
        la = os.environ.get("LOCALAPPDATA")
        if la:
            out.append(Path(la) / "Programs" / "Common" / "VST3")
    elif sys.platform == "darwin":
        out += [Path("/Library/Audio/Plug-Ins/VST3"), Path.home() / "Library/Audio/Plug-Ins/VST3"]
    else:
        out += [Path.home() / ".vst3", Path("/usr/lib/vst3"), Path("/usr/local/lib/vst3")]
    for f in load_settings().get("plugin_folders", []):
        out.append(Path(f))
    return out


def find_bundles() -> list[Path]:
    found = []
    for root in system_folders():
        if not root.exists():
            continue
        for p in root.rglob("*.vst3"):
            # skip files nested inside another .vst3 bundle
            if any(part.endswith(".vst3") for part in p.parts[len(root.parts):-1]):
                continue
            found.append(p)
    return sorted(set(found))


def _python() -> str:
    return sys.executable.replace("pythonw.exe", "python.exe")


def probe(path: Path, timeout: float = 45) -> list[dict]:
    """Load a plugin in a separate process so a crashing plugin can't take Musi-Co down."""
    try:
        r = subprocess.run([_python(), "-m", "musico.plugin_probe", str(path)], capture_output=True,
                           text=True, timeout=timeout, creationflags=_NO_WINDOW)
        line = [l for l in r.stdout.splitlines() if l.startswith("[")]
        return json.loads(line[-1]) if line else []
    except Exception:
        return []


_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0


def load_cache() -> dict:
    try:
        return json.loads(CACHE_FILE.read_text("utf-8"))
    except Exception:
        return {}


def scan(job=None) -> list[dict]:
    cache = load_cache()
    bundles = find_bundles()
    new_cache = {}
    for i, b in enumerate(bundles):
        key = str(b)
        mtime = b.stat().st_mtime
        if key in cache and cache[key].get("mtime") == mtime and cache[key].get("plugins"):
            new_cache[key] = cache[key]
        else:
            if job:
                job.update(i / max(1, len(bundles)), f"Checking {b.name}")
            new_cache[key] = {"mtime": mtime, "plugins": probe(b)}
    CACHE_FILE.write_text(json.dumps(new_cache, indent=1), "utf-8")
    return list_plugins()


def list_plugins() -> list[dict]:
    out = []
    for path, entry in load_cache().items():
        for p in entry.get("plugins", []):
            out.append({**p, "path": path, "bundled": path.startswith(str(PLUGINS))})
    return sorted(out, key=lambda x: (not x.get("is_instrument"), x["name"].lower()))


def get_instance(key: str, path: str, plugin_name: str = ""):
    """One live plugin instance per effect slot (key = fx id)."""
    with _inst_lock:
        inst = _instances.get(key)
        if inst is None or getattr(inst, "_musico_path", None) != path:
            kw = {"plugin_name": plugin_name} if plugin_name else {}
            inst = pb.load_plugin(path, **kw)
            inst._musico_path = path
            _instances[key] = inst
        return inst


def apply_state(inst, state_file: Path | None):
    if state_file and state_file.exists():
        try:
            inst.raw_state = state_file.read_bytes()
        except Exception as e:
            print("could not restore plugin state:", e)


# ---------------------------------------------------------------- library installs
def _github_latest(repo: str) -> dict:
    r = httpx.get(f"https://api.github.com/repos/{repo}/releases/latest", timeout=30,
                  headers={"Accept": "application/vnd.github+json", "User-Agent": "Musi-Co"}, follow_redirects=True)
    r.raise_for_status()
    return r.json()


def _download(url: str, dest: Path, job=None, label=""):
    with httpx.stream("GET", url, follow_redirects=True, timeout=None, headers={"User-Agent": "Musi-Co"}) as r:
        r.raise_for_status()
        total = int(r.headers.get("content-length") or 0)
        got = 0
        with open(dest, "wb") as f:
            for chunk in r.iter_bytes(1 << 16):
                f.write(chunk)
                got += len(chunk)
                if job and total:
                    job.update(got / total * 0.9, f"Downloading {label} {got // 1048576} / {total // 1048576} MB")


def extract_vst3_from_zip(zpath: Path) -> list[str]:
    tmp = DOWNLOADS / (zpath.stem + "_x")
    shutil.rmtree(tmp, ignore_errors=True)
    with zipfile.ZipFile(zpath) as z:
        z.extractall(tmp)
    installed = []
    for p in tmp.rglob("*.vst3"):
        if any(part.endswith(".vst3") for part in p.parts[len(tmp.parts):-1]):
            continue
        dest = PLUGINS / p.name
        if dest.exists():
            shutil.rmtree(dest, ignore_errors=True) if dest.is_dir() else dest.unlink()
        shutil.move(str(p), str(dest))
        installed.append(p.name)
    shutil.rmtree(tmp, ignore_errors=True)
    return installed


def install_from_library(job, key: str) -> dict:
    item = next(i for i in LIBRARY if i["key"] == key)
    if not item["repo"]:
        return {"action": "open_page", "url": item["page"]}
    job.update(0.02, "Finding the latest release")
    rel = _github_latest(item["repo"])
    assets = rel.get("assets", [])
    chosen = None
    for pat in item["patterns"]:
        for a in assets:
            if re.search(pat, a["name"], re.I):
                chosen = a
                break
        if chosen:
            break
    if not chosen:
        return {"action": "open_page", "url": rel.get("html_url") or item["page"],
                "message": "No Windows download found automatically. The release page is open."}
    dest = DOWNLOADS / chosen["name"]
    _download(chosen["browser_download_url"], dest, job, item["name"])
    if dest.suffix.lower() == ".zip":
        job.update(0.92, "Unpacking")
        names = extract_vst3_from_zip(dest)
        dest.unlink(missing_ok=True)
        if not names:
            return {"action": "open_page", "url": rel.get("html_url"), "message": "The download had no VST3 inside."}
        job.update(0.95, "Scanning")
        scan()
        return {"action": "installed", "plugins": names, "version": rel.get("tag_name")}
    # an installer (.exe/.msi): run the vendor's installer for the user
    if sys.platform == "win32":
        os.startfile(str(dest))  # type: ignore[attr-defined]
    return {"action": "installer_started", "file": str(dest),
            "message": "The plugin's own installer is open. When it finishes, press Rescan."}


def install_from_file(job, src: Path) -> dict:
    if src.suffix.lower() == ".zip":
        names = extract_vst3_from_zip(src)
    elif src.suffix.lower() == ".vst3":
        dest = PLUGINS / src.name
        shutil.copytree(src, dest, dirs_exist_ok=True) if src.is_dir() else shutil.copy2(src, dest)
        names = [src.name]
    else:
        raise ValueError("Use a .vst3 plugin or a .zip that contains one.")
    scan()
    return {"plugins": names}

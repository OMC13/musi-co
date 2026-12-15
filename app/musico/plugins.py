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
    {"key": "vaporizer2", "name": "Vaporizer2", "kind": "Instrument", "license": "GPL-3.0",
     "about": "Hybrid wavetable synth with 4 oscillators, filters and a huge modulation matrix.",
     "repo": "VASTDynamics/Vaporizer2", "page": "https://github.com/VASTDynamics/Vaporizer2",
     "patterns": [r"win.*\.zip$", r"win.*\.exe$", r"\.zip$"]},
    {"key": "sfizz", "name": "sfizz", "kind": "Instrument", "license": "BSD-2",
     "about": "SFZ sample player: load thousands of free sampled instruments (pianos, orchestras, drums).",
     "repo": "sfztools/sfizz", "page": "https://sfz.tools/sfizz/",
     "patterns": [r"win64.*\.exe$", r"win.*\.exe$", r"win.*\.zip$"]},
    {"key": "cardinal", "name": "Cardinal", "kind": "Instrument", "license": "GPL-3.0",
     "about": "A whole modular synth studio (VCV Rack modules) inside one plugin.",
     "repo": "DISTRHO/Cardinal", "page": "https://cardinal.kx.studio/",
     "patterns": [r"win64.*\.zip$", r"win64.*\.exe$", r"win.*\.exe$"]},
    {"key": "ninjas2", "name": "Ninjas 2", "kind": "Instrument", "license": "GPL-3.0",
     "about": "Sample slicer: chop loops and play the slices from your keyboard.",
     "repo": "clearly-broken-software/ninjas2", "page": "https://github.com/clearly-broken-software/ninjas2",
     "patterns": [r"win.*64.*\.zip$", r"win.*\.zip$"]},
    {"key": "dragonfly", "name": "Dragonfly Reverb", "kind": "Effects", "license": "GPL-3.0",
     "about": "Beautiful hall, room, plate and early-reflection reverbs.",
     "repo": "michaelwillis/dragonfly-reverb", "page": "https://michaelwillis.github.io/dragonfly-reverb/",
     "patterns": [r"win.*64.*\.zip$", r"windows.*\.zip$", r"win.*\.zip$"]},
    {"key": "chowmatrix", "name": "ChowMatrix", "kind": "Effect", "license": "BSD-3",
     "about": "Creative tree-shaped delay for lush echoes and textures.",
     "repo": "Chowdhury-DSP/ChowMatrix", "page": "https://chowdsp.com/products.html#matrix",
     "patterns": [r"win.*64.*\.exe$", r"win.*\.exe$", r"win.*\.zip$"]},
    {"key": "byod", "name": "BYOD", "kind": "Effects", "license": "GPL-3.0",
     "about": "Build-your-own guitar pedalboard: drives, amps, cabs, modulation.",
     "repo": "Chowdhury-DSP/BYOD", "page": "https://chowdsp.com/products.html#byod",
     "patterns": [r"win.*64.*\.exe$", r"win.*\.exe$", r"win.*\.zip$"]},
    {"key": "wolfshaper", "name": "Wolf Shaper", "kind": "Effect", "license": "GPL-3.0",
     "about": "Draw your own distortion curve.",
     "repo": "wolf-plugins/wolf-shaper", "page": "https://wolf-plugins.github.io/wolf-shaper/",
     "patterns": [r"win.*64.*\.zip$", r"win.*\.zip$"]},
    {"key": "lsp", "name": "LSP Plugins", "kind": "Effects", "license": "LGPL-3.0",
     "about": "Pro mixing toolkit: parametric EQs, compressors, gates, limiters, analyzers.",
     "repo": "lsp-plugins/lsp-plugins", "page": "https://lsp-plug.in/",
     "patterns": [r"vst3.*windows.*x86_64.*\.zip$", r"windows.*\.zip$", r"win.*\.zip$"]},
    {"key": "vital", "name": "Vital", "kind": "Instrument", "license": "Free (account)",
     "about": "Popular free wavetable synth. Download from the official site.",
     "repo": None, "page": "https://vital.audio/", "patterns": []},
    {"key": "labs", "name": "Spitfire LABS", "kind": "Instrument", "license": "Free",
     "about": "Free sampled instruments: pianos, strings, choirs, guitars and textures.",
     "repo": None, "page": "https://labs.spitfireaudio.com/", "patterns": []},
    {"key": "decent", "name": "Decent Sampler", "kind": "Instrument", "license": "Free",
     "about": "Sample player with hundreds of free libraries.",
     "repo": None, "page": "https://www.decentsamples.com/product/decent-sampler-plugin/", "patterns": []},
    {"key": "tal-noisemaker", "name": "TAL-NoiseMaker", "kind": "Instrument", "license": "Free",
     "about": "Classic free analog-style synth.",
     "repo": None, "page": "https://tal-software.com/products/tal-noisemaker", "patterns": []},
    {"key": "tyrelln6", "name": "u-he Tyrell N6", "kind": "Instrument", "license": "Free",
     "about": "Warm analog polysynth from u-he.",
     "repo": None, "page": "https://u-he.com/products/tyrelln6/", "patterns": []},
    {"key": "ott", "name": "Xfer OTT", "kind": "Effect", "license": "Free",
     "about": "The famous multiband upward/downward compressor.",
     "repo": None, "page": "https://xferrecords.com/freeware", "patterns": []},
    {"key": "supermassive", "name": "Valhalla Supermassive", "kind": "Effect", "license": "Free",
     "about": "Huge reverbs and delays for space and ambience.",
     "repo": None, "page": "https://valhalladsp.com/shop/reverb/valhalla-supermassive/", "patterns": []},
    {"key": "tdrnova", "name": "TDR Nova", "kind": "Effect", "license": "Free",
     "about": "Dynamic EQ: tame harsh vocals and boomy bass.",
     "repo": None, "page": "https://www.tokyodawn.net/tdr-nova/", "patterns": []},
    {"key": "kilohearts", "name": "Kilohearts Essentials", "kind": "Effects", "license": "Free",
     "about": "30+ free effects: chorus, delay, distortion, EQ, phaser and more.",
     "repo": None, "page": "https://kilohearts.com/products/kilohearts_essentials", "patterns": []},
    {"key": "youlean", "name": "Youlean Loudness Meter", "kind": "Effect", "license": "Free",
     "about": "Measure LUFS for YouTube, Spotify and TikTok.",
     "repo": None, "page": "https://youlean.co/youlean-loudness-meter/", "patterns": []},
    {"key": "melda", "name": "MeldaProduction Free Bundle", "kind": "Effects", "license": "Free",
     "about": "37 free mixing and mastering effects.",
     "repo": None, "page": "https://www.meldaproduction.com/MFreeFxBundle", "patterns": []},
    {"key": "ample-guitar", "name": "Ample Guitar M Lite II", "kind": "Instrument", "license": "Free",
     "about": "Sampled acoustic guitar.",
     "repo": None, "page": "https://www.amplesound.net/en/pro-pd.asp?id=7", "patterns": []},
]


def system_folders() -> list[Path]:
    out = [PLUGINS]
    if sys.platform == "win32":
        for var, default in (("CommonProgramFiles", r"C:\Program Files\Common Files"), ("CommonProgramW6432", "")):
            cf = os.environ.get(var, default)
            if cf:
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
    seen, uniq = set(), []
    for f in out:
        k = os.path.normcase(str(f))
        if k not in seen:
            seen.add(k)
            uniq.append(f)
    return uniq


def find_bundles() -> list[Path]:
    """Every .vst3 under the plugin folders, also inside vendor subfolders (Surge XT installs to VST3\\Surge Synth Team)."""
    found = []
    for root in system_folders():
        if not root.exists():
            continue
        if root.suffix.lower() == ".vst3":  # someone added the plugin itself as a folder
            found.append(root)
            continue
        for dirpath, dirnames, filenames in os.walk(root, followlinks=True):
            here = Path(dirpath)
            for d in list(dirnames):
                if d.lower().endswith(".vst3"):
                    found.append(here / d)  # a bundle folder: take it whole, don't look inside
                    dirnames.remove(d)
            for f in filenames:
                if f.lower().endswith(".vst3"):
                    found.append(here / f)  # a single-file VST3 (older Windows style)
    return sorted(set(found))


def _python() -> str:
    return sys.executable.replace("pythonw.exe", "python.exe")


def probe(path: Path, timeout: float = 120) -> tuple[list[dict], str]:
    """Load a plugin in a separate process so a crashing plugin can't take Musi-Co down.
    Returns (plugins, error); error says why nothing could be loaded."""
    try:
        r = subprocess.run([_python(), "-m", "musico.plugin_probe", str(path)], capture_output=True, cwd=str(Path(__file__).resolve().parent.parent),
                           text=True, encoding="utf-8", errors="replace", timeout=timeout, creationflags=_NO_WINDOW)
    except subprocess.TimeoutExpired:
        return [], f"The plugin took more than {int(timeout)} seconds to open."
    except Exception as e:
        return [], f"Could not start the plugin checker: {e}"
    found, err = [], ""
    for line in r.stdout.splitlines():
        line = line.strip()
        if line.startswith("{\"musico_probe\""):
            try:
                data = json.loads(line)["musico_probe"]
                found, err = data.get("plugins", []), data.get("error", "")
            except Exception:
                pass
    if not found and not err:
        tail = [l for l in (r.stderr or "").splitlines() if l.strip()][-3:]
        err = " ".join(tail)[-300:] or (f"The plugin checker stopped (code {r.returncode})." if r.returncode else "No plugin was found inside.")
    return found, err


_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0
SCAN = {"running": False, "done_at": 0.0}


def load_cache() -> dict:
    try:
        return json.loads(CACHE_FILE.read_text("utf-8"))
    except Exception:
        return {}


def scan(job=None, retry_failed: bool = True) -> list[dict]:
    """Check new and changed plugins. Plugins that failed before are tried again unless retry_failed is False
    (the scan at start-up skips them, so one broken plugin can't slow every start)."""
    import time
    with _scan_lock:
        return _scan(job, retry_failed, time)


_scan_lock = threading.Lock()


def _scan(job, retry_failed, time):
    SCAN["running"] = True
    try:
        cache = load_cache()
        bundles = find_bundles()
        new_cache = {}
        for i, b in enumerate(bundles):
            key = str(b)
            try:
                mtime = b.stat().st_mtime
            except OSError:
                continue
            old = cache.get(key)
            if old and old.get("mtime") == mtime and (old.get("plugins") or (old.get("error") and not retry_failed)):
                new_cache[key] = old
                continue
            if job:
                job.update(i / max(1, len(bundles)), f"Checking {b.name}")
            found, err = probe(b)
            new_cache[key] = {"mtime": mtime, "plugins": found, **({} if found else {"error": err})}
        CACHE_FILE.write_text(json.dumps(new_cache, indent=1), "utf-8")
    finally:
        SCAN["running"] = False
        SCAN["done_at"] = time.time()
    return list_plugins()


def list_failed() -> list[dict]:
    return [{"path": path, "name": Path(path).stem, "error": e.get("error") or "Could not be opened."}
            for path, e in load_cache().items() if not e.get("plugins")]


def list_plugins() -> list[dict]:
    out = []
    for path, entry in load_cache().items():
        for p in entry.get("plugins", []):
            out.append({**p, "path": path, "bundled": path.startswith(str(PLUGINS))})
    return sorted(out, key=lambda x: (not x.get("is_instrument"), x["name"].lower()))


def load(path: str, plugin_name: str = ""):
    kw = {"plugin_name": plugin_name} if plugin_name and plugin_name != "-" else {}
    if not Path(path).exists():
        raise RuntimeError(f"The plugin file is missing: {path}. Reinstall it, then press Rescan in Settings > Plugins.")
    try:
        return pb.load_plugin(path, initialization_timeout=30, **kw)
    except TypeError:
        return pb.load_plugin(path, **kw)


def get_instance(key: str, path: str, plugin_name: str = ""):
    """One live plugin instance per effect slot (key = fx id)."""
    with _inst_lock:
        inst = _instances.get(key)
        if inst is None or getattr(inst, "_musico_path", None) != path:
            inst = load(path, plugin_name)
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

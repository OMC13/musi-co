"""Where Musi-Co keeps its data, and the small settings file."""
import json
import os
import sys
import threading
from pathlib import Path

APP_NAME = "Musi-Co"
DEFAULT_PORT = 47800
SR = 44100

if sys.platform == "win32":
    DATA = Path(os.environ.get("LOCALAPPDATA", Path.home() / "AppData" / "Local")) / APP_NAME
else:
    DATA = Path(os.environ.get("MUSICO_HOME", Path.home() / ".musico"))

PROJECTS = DATA / "projects"
PLUGINS = DATA / "plugins"          # VST3 bundles installed by Musi-Co
DOWNLOADS = DATA / "downloads"
MODELS = DATA / "models"            # Hugging Face snapshots
ENGINES = DATA / "engines"          # ACE-Step and other AI engines
KIT = DATA / "kit"                  # built-in drum kit
LOGS = DATA / "logs"
LOOPER = DATA / "looper"            # the looper's saved memories: memNN/memory.json + trackN.wav
SETTINGS_FILE = DATA / "settings.json"
PORT_FILE = DATA / "port.txt"

for p in (PROJECTS, PLUGINS, DOWNLOADS, MODELS, ENGINES, KIT, LOGS, LOOPER):
    p.mkdir(parents=True, exist_ok=True)

APP_DIR = Path(__file__).resolve().parent
WEB_DIR = APP_DIR / "web"
INSTALL_DIR = APP_DIR.parent  # folder holding pyproject.toml (and .venv after install)

_lock = threading.Lock()
_DEFAULTS = {
    "plugin_folders": [],
    "input_device": None,
    "last_project": None,
    "ace_port": 8001,
}


def load_settings() -> dict:
    with _lock:
        try:
            data = json.loads(SETTINGS_FILE.read_text("utf-8"))
        except Exception:
            data = {}
    out = dict(_DEFAULTS)
    out.update(data)
    return out


def save_settings(data: dict) -> None:
    with _lock:
        SETTINGS_FILE.write_text(json.dumps(data, indent=2), "utf-8")


def update_settings(**kw) -> dict:
    s = load_settings()
    s.update(kw)
    save_settings(s)
    return s


def find_uv() -> str | None:
    """uv ships next to the app in the installer; fall back to PATH."""
    import shutil
    for cand in (INSTALL_DIR / "bin" / "uv.exe", INSTALL_DIR / "bin" / "uv"):
        if cand.exists():
            return str(cand)
    return shutil.which("uv")

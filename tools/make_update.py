"""Builds the in-app update files for a release (run by the release workflow after build.sh).

  dist/musico-update.json  the list of every file Musi-Co installs, with size and SHA-256
  dist/musico-app.zip      the same files in one zip (used when many files changed, or as a fallback)

Installed copies compare the list with their own files and download only what changed. The launcher
(Musi-Co.exe) is listed by an id taken from installer/launcher.nsi without its version lines, so it is only
downloaded again when the launcher itself really changed.
Usage: python3 tools/make_update.py [--check]
"""
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "app"
DIST = ROOT / "dist"
TOP_FILES = ("pyproject.toml", "uv.lock", "README.md", "LICENSE", "setup.cmd", "Musi-Co (debug).cmd")


def version() -> str:
    return re.search(r'^version\s*=\s*"([^"]+)"', (APP / "pyproject.toml").read_text(), re.M).group(1)


def launcher_id() -> str:
    src = (ROOT / "installer" / "launcher.nsi").read_text("utf-8")
    keep = [ln for ln in src.splitlines() if not re.match(r"\s*(VIProductVersion|VIAddVersionKey|BrandingText|!define\s+VERSION)\b", ln)]
    return hashlib.sha256("\n".join(keep).encode()).hexdigest()[:16]


def app_files() -> dict:
    out = {}
    for name in TOP_FILES:
        out[name] = APP / name
    for p in sorted((APP / "musico").rglob("*")):
        if p.is_file() and "__pycache__" not in p.parts and p.suffix not in (".pyc", ".pyo"):
            out[p.relative_to(APP).as_posix()] = p
    return out


def main() -> None:
    v = version()
    files = app_files()
    manifest = {
        "format": 1,
        "version": v,
        "tag": f"v{v}",
        "files": {k: {"size": p.stat().st_size, "sha256": hashlib.sha256(p.read_bytes()).hexdigest()} for k, p in files.items()},
        "zip": "musico-app.zip",
        "launcher": {"id": launcher_id(), "asset": "Musi-Co.exe"},
    }
    if "--check" in sys.argv:
        print(json.dumps({"version": v, "files": len(files), "launcher": manifest["launcher"]["id"]}))
        return
    DIST.mkdir(exist_ok=True)
    zpath = DIST / "musico-app.zip"
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
        for k, p in files.items():
            z.write(p, k)
    manifest["zip_size"] = zpath.stat().st_size
    exe = ROOT / "build" / "Musi-Co.exe"
    if exe.exists():
        manifest["launcher"]["sha256"] = hashlib.sha256(exe.read_bytes()).hexdigest()
        manifest["launcher"]["size"] = exe.stat().st_size
    (DIST / "musico-update.json").write_text(json.dumps(manifest, indent=1), "utf-8")
    (ROOT / "build").mkdir(exist_ok=True)
    (ROOT / "build" / "launcher-id.txt").write_text(manifest["launcher"]["id"])
    print(f"musico-update.json: {len(files)} files, version {v}; musico-app.zip {zpath.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()

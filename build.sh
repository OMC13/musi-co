#!/usr/bin/env bash
# Builds dist/Musi-Co-Setup-<version>.exe (needs makensis and python3; works on Linux, macOS or Windows/Git Bash).
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build dist
if [ ! -f build/uv.exe ]; then
  echo "Fetching uv.exe for Windows from PyPI…"
  tmp=$(mktemp -d)
  python3 -m pip download --no-deps --only-binary=:all: --platform win_amd64 --python-version 3.12 uv -d "$tmp" -q
  python3 - "$tmp" <<'PY'
import sys, zipfile, glob
whl = glob.glob(sys.argv[1] + "/uv-*.whl")[0]
with zipfile.ZipFile(whl) as z:
    name = next(n for n in z.namelist() if n.endswith("/uv.exe"))
    open("build/uv.exe", "wb").write(z.read(name))
PY
fi
find app -name __pycache__ -prune -exec rm -rf {} +
(cd installer && makensis -V2 launcher.nsi && makensis -V2 musico.nsi)
ls -la dist

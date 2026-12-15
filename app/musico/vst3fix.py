"""Opening VST3 plugins on Windows more reliably, and saying why one won't open.

pedalboard (JUCE) gives one vague error, "unsupported plugin format or scan failure", for many different
problems. Before it tries, Musi-Co:
- checks the bundle has a 64-bit Windows binary (Contents\\x86_64-win\\<name>.vst3),
- loads that binary itself with the plugin's own folder on the search path, so a plugin that ships extra
  DLLs next to it starts; JUCE then gets the module that is already loaded,
- turns a Windows loader error into plain words (missing runtime, wrong architecture, blocked file),
- if opening the bundle fails, tries the binary inside it directly.
"""
import os
import platform
import struct
import sys
from pathlib import Path

_held = []  # keep preloaded modules loaded for the life of the process


def arch_folder() -> str:
    m = platform.machine().lower()
    if m in ("arm64", "aarch64"):
        return "arm64-win"
    return "x86_64-win" if struct.calcsize("P") == 8 else "x86-win"


def binary_of(path) -> tuple[Path | None, str]:
    """The plugin binary inside a bundle, and a problem found on the way ("" when fine)."""
    p = Path(path)
    if not p.exists():
        return None, f"The plugin is missing: {p}"
    if p.is_file():
        return p, ""
    contents = p / "Contents"
    if not contents.is_dir():
        return None, "The plugin folder is incomplete (it has no Contents folder). Reinstall the plugin."
    want = arch_folder()
    if sys.platform == "win32" or any(d.name.endswith("-win") for d in contents.iterdir() if d.is_dir()):
        here = contents / want
        if want == "arm64-win" and not here.is_dir():
            here = contents / "arm64ec-win"
        if here.is_dir():
            exact = here / p.name
            if exact.is_file():
                return exact, ""
            any_bin = sorted(f for f in here.iterdir() if f.is_file() and f.suffix.lower() == ".vst3")
            if any_bin:
                return any_bin[0], ""
            return None, f"The plugin folder has no program inside Contents\\{here.name}. Reinstall the plugin."
        wins = sorted(d.name for d in contents.iterdir() if d.is_dir() and d.name.endswith("-win"))
        if wins:
            return None, (f"This plugin is built for {', '.join(wins)}, not for this computer ({want}). "
                          "Download its 64-bit Windows version.")
        return None, "This plugin has no Windows version inside (it may be for Mac or Linux)."
    return None, ""  # Mac/Linux bundle: let JUCE resolve it


WIN_ERRORS = {
    2: "the plugin's program file is missing",
    3: "the plugin's program file is missing",
    5: "Windows blocked it (access denied). Your antivirus may have quarantined it, or the folder needs permission",
    126: "a file it needs is missing, usually the Microsoft Visual C++ Redistributable (x64). Install it from Microsoft, then press Try again",
    127: "it needs a newer version of a Windows file or runtime. Update Windows and the Microsoft Visual C++ Redistributable",
    193: "it is not a 64-bit Windows plugin",
    216: "it is built for another kind of computer",
    1114: "the plugin's own start-up failed",
    1455: "Windows ran out of memory while loading it",
}


def preload(binary: Path) -> str:
    """Load the plugin DLL with its own folder searched first. Returns "" or a plain reason."""
    if sys.platform != "win32" or binary is None:
        return ""
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
    k32.LoadLibraryExW.restype = wintypes.HMODULE
    dirs = []
    for d in (binary.parent, binary.parent.parent / "Resources"):
        if d.is_dir():
            try:
                dirs.append(os.add_dll_directory(str(d)))
            except Exception:
                pass
    LOAD_WITH_ALTERED_SEARCH_PATH = 0x8
    h = k32.LoadLibraryExW(str(binary), None, LOAD_WITH_ALTERED_SEARCH_PATH)
    if h:
        _held.append((h, dirs))
        return ""
    code = ctypes.get_last_error()
    why = WIN_ERRORS.get(code, f"Windows error {code}")
    return f"Windows could not load it: {why}."


def candidates(path) -> tuple[list[str], str]:
    """Paths to hand to pedalboard, in order, and a problem found before trying."""
    binary, problem = binary_of(path)
    if problem:
        return [], problem
    problem = preload(binary) if binary is not None else ""
    out = [str(path)]
    if binary is not None and str(binary) != str(path):
        out.append(str(binary))
    return out, problem


def _load_one(pb, path, name):
    kw = {"plugin_name": name} if name and name != "-" else {}
    try:  # big synths like Surge XT need more than pedalboard's default 10 s to start
        return pb.load_plugin(path, initialization_timeout=30, **kw)
    except TypeError:
        return pb.load_plugin(path, **kw)


def load(pb, path, name=""):
    """Open a plugin, trying the bundle and then the binary inside it. Raises RuntimeError with a plain reason."""
    paths, problem = candidates(path)
    if not paths:
        raise RuntimeError(problem)
    errors = []
    for p in paths:
        try:
            return _load_one(pb, p, name)
        except Exception as e:
            errors.append(str(e))
    raise RuntimeError(explain(problem, errors))


def names(pb, path) -> tuple[list[str], str]:
    """Plugin names inside a file (several for shells), and the path that worked."""
    paths, problem = candidates(path)
    errors = []
    for p in paths:
        try:
            return list(pb.VST3Plugin.get_plugin_names_for_file(p)), p
        except Exception as e:
            errors.append(str(e))
    if not paths:
        raise RuntimeError(problem)
    raise RuntimeError(explain(problem, errors))


def explain(problem: str, errors: list[str]) -> str:
    if problem:
        return problem
    raw = "; ".join(dict.fromkeys(e for e in errors if e))
    if "unsupported plugin format or scan failure" in raw:
        return ("The plugin started loading but did not answer (" + raw[:220] + "). Make sure it is the 64-bit VST3 "
                "version, reinstall it with its own installer if it has one, then press Try again.")
    return raw[:400] or "The plugin could not be opened."

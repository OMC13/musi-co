"""Applies a downloaded Musi-Co update while Musi-Co is closed, then opens it again.

Musi-Co copies this file out of its own folder and runs it with plain Python (no Musi-Co imports, standard library
only), so the files it replaces are free. Steps:
1. wait for Musi-Co to close;
2. if pyproject.toml or uv.lock changed, put those two in place and let uv update the Python libraries;
3. swap in the changed files and remove the ones the new version no longer has;
4. on any error, put every old file back;
5. write what happened (Musi-Co shows it once) and open Musi-Co again.
"""
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

DEPS = ("pyproject.toml", "uv.lock")


def log(msg: str) -> None:
    line = time.strftime("%Y-%m-%d %H:%M:%S ") + msg
    try:
        with open(JOB["log"], "a", encoding="utf-8") as f:
            f.write(line + "\n")
    except Exception:
        pass
    print(line, flush=True)


def wait_for_exit(pid: int, timeout: float = 45) -> bool:
    if sys.platform == "win32":
        import ctypes
        k32 = ctypes.windll.kernel32
        h = k32.OpenProcess(0x00100000, False, pid)  # SYNCHRONIZE
        if not h:
            return True
        try:
            return k32.WaitForSingleObject(h, int(timeout * 1000)) == 0
        finally:
            k32.CloseHandle(h)
    end = time.time() + timeout
    while time.time() < end:
        try:
            os.kill(pid, 0)
        except OSError:
            return True
        time.sleep(0.2)
    return False


def replace(src: Path, dst: Path, tries: int = 20) -> None:
    """Copy next to the target, then swap it in (retrying while Windows still holds the old file)."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    tmp = dst.with_name(dst.name + ".musico-new")
    shutil.copyfile(src, tmp)
    for i in range(tries):
        try:
            os.replace(tmp, dst)
            return
        except PermissionError:
            if i == tries - 1:
                raise
            time.sleep(0.25)


class Swap:
    """Remembers every file it changes so it can put them all back."""

    def __init__(self, root: Path, backup: Path):
        self.root, self.backup, self.done = root, backup, []

    def _keep(self, key: str) -> None:
        dst = self.root / key
        if dst.exists():
            b = self.backup / key
            b.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(dst, b)
            self.done.append((key, True))
        else:
            self.done.append((key, False))

    def put(self, key: str, src: Path) -> None:
        self._keep(key)
        replace(src, self.root / key)

    def remove(self, key: str) -> None:
        dst = self.root / key
        if dst.exists():
            self._keep(key)
            dst.unlink()

    def undo(self) -> None:
        for key, existed in reversed(self.done):
            dst = self.root / key
            try:
                if existed:
                    replace(self.backup / key, dst)
                elif dst.exists():
                    dst.unlink()
            except Exception as e:
                log(f"could not restore {key}: {e}")
        self.done = []


def sync_libraries() -> None:
    uv = JOB.get("uv")
    if not uv or not os.path.exists(uv):
        raise RuntimeError("uv was not found next to Musi-Co")
    cmd = [uv, "sync", "--frozen", "--python", "3.12", "--color", "never", "--no-progress"]
    if JOB.get("extra_full"):
        cmd[2:2] = ["--extra", "full"]
    env = dict(os.environ, NO_COLOR="1", UV_PROJECT_ENVIRONMENT=JOB["venv"])
    env.pop("VIRTUAL_ENV", None)
    log("updating the Python libraries: " + " ".join(cmd))
    flags = 0x08000000 if sys.platform == "win32" else 0  # no console window
    r = subprocess.run(cmd, cwd=JOB["install_dir"], env=env, capture_output=True, text=True, encoding="utf-8",
                       errors="ignore", creationflags=flags)
    log(r.stdout[-4000:] + r.stderr[-4000:])
    if r.returncode != 0:
        last = (r.stderr or r.stdout).strip().splitlines()[-1:] or ["?"]
        raise RuntimeError("updating the Python libraries failed: " + last[0][:200])


def relaunch() -> None:
    cmd = JOB.get("relaunch") or []
    if not cmd:
        return
    log("opening Musi-Co: " + " ".join(cmd))
    try:
        if sys.platform == "win32":
            subprocess.Popen(cmd, cwd=JOB["install_dir"], creationflags=0x00000008, close_fds=True)
        else:
            subprocess.Popen(cmd, cwd=JOB["install_dir"], close_fds=True, start_new_session=True)
    except Exception as e:
        log(f"could not open Musi-Co: {e}")


def main() -> int:
    root, stage = Path(JOB["install_dir"]), Path(JOB["stage"])
    files = stage / "files"
    log(f"update {JOB['from']} -> {JOB['to']}: {len(JOB['files'])} changed, {len(JOB['remove'])} removed")
    if not wait_for_exit(int(JOB["pid"])):
        log("Musi-Co is still open after 45 s; updating anyway")
    time.sleep(0.5)
    swap = Swap(root, stage / "backup")
    ok, err = True, ""
    try:
        missing = [k for k in JOB["files"] if not (files / k).is_file()]
        if missing:
            raise RuntimeError("the download is incomplete: " + ", ".join(missing[:3]))
        if JOB.get("deps"):
            for k in DEPS:
                if k in JOB["files"]:
                    swap.put(k, files / k)
            sync_libraries()
        for k in JOB["files"]:
            if k not in DEPS or not JOB.get("deps"):
                swap.put(k, files / k)
        for k in JOB["remove"]:
            swap.remove(k)
        if JOB.get("launcher"):
            try:
                swap.put("Musi-Co.exe", Path(JOB["launcher"]))
            except Exception as e:  # the old launcher still works; not worth undoing the update
                log(f"kept the old launcher: {e}")
        if JOB.get("launcher_id"):
            (root / ".launcher-id").write_text(JOB["launcher_id"])
    except Exception as e:
        ok, err = False, str(e)
        log(f"update failed, putting the old files back: {e}")
        swap.undo()
        if JOB.get("deps"):
            try:  # bring the libraries back in line with the old files
                sync_libraries()
            except Exception as e2:
                log(f"could not restore the libraries: {e2}")
    try:
        Path(JOB["result"]).parent.mkdir(parents=True, exist_ok=True)
        Path(JOB["result"]).write_text(json.dumps({"ok": ok, "from": JOB["from"], "to": JOB["to"], "error": err,
                                                   "files": len(JOB["files"]), "at": time.time()}), "utf-8")
    except Exception as e:
        log(f"could not write the result: {e}")
    if ok:
        shutil.rmtree(stage, ignore_errors=True)
        log("update done")
    relaunch()
    return 0 if ok else 1


if __name__ == "__main__":
    JOB = json.loads(Path(sys.argv[1]).read_text("utf-8"))
    sys.exit(main())

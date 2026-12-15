"""Tiny background-job registry so long work (downloads, AI, export) never blocks the UI."""
import threading
import time
import traceback
import uuid

_jobs: dict[str, dict] = {}
_lock = threading.Lock()


class Job:
    def __init__(self, jid: str):
        self.id = jid

    def update(self, progress: float | None = None, message: str | None = None):
        with _lock:
            j = _jobs[self.id]
            if progress is not None:
                j["progress"] = max(0.0, min(1.0, float(progress)))
            if message is not None:
                j["message"] = message


def start(kind: str, fn, *args, **kwargs) -> str:
    jid = uuid.uuid4().hex[:12]
    with _lock:
        _jobs[jid] = {"id": jid, "kind": kind, "status": "running", "progress": 0.0,
                      "message": "", "result": None, "error": None, "started": time.time()}

    def run():
        try:
            res = fn(Job(jid), *args, **kwargs)
            with _lock:
                _jobs[jid].update(status="done", progress=1.0, result=res)
        except Exception as e:  # report to the UI instead of crashing
            traceback.print_exc()
            with _lock:
                _jobs[jid].update(status="error", error=str(e) or e.__class__.__name__)

    threading.Thread(target=run, daemon=True).start()
    return jid


def get(jid: str) -> dict | None:
    with _lock:
        j = _jobs.get(jid)
        return dict(j) if j else None


def active() -> list[dict]:
    with _lock:
        return [dict(j) for j in _jobs.values() if j["status"] == "running"]


def wait(jid: str, timeout: float = 3600) -> dict:
    t0 = time.time()
    while time.time() - t0 < timeout:
        j = get(jid)
        if j and j["status"] != "running":
            return j
        time.sleep(0.3)
    raise TimeoutError(jid)

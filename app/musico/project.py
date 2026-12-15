"""Song model (FL-style): channels, patterns, playlist and mixer inserts, with versions and undo.

The window owns editing and sends the whole document back (PUT with base_version).
The engine side (MCP, recording, AI generation) edits through Store.edit().
"""
import copy
import json
import re
import threading
import time
import uuid
from pathlib import Path

from .paths import PROJECTS, load_settings, update_settings

FORMAT = 2
COLORS = ["#FF5A3C", "#2FD3B5", "#E8B04B", "#8C9BFF", "#C98BFF", "#5BC0F8", "#F27BB0", "#9BD36A", "#F2994A", "#56CCF2"]
N_INSERTS = 16
N_TRACKS = 24


class Conflict(Exception):
    pass


def uid() -> str:
    return uuid.uuid4().hex[:8]


def slug(name: str) -> str:
    s = re.sub(r"[^A-Za-z0-9 _-]+", "", name).strip().replace(" ", "_")
    return s or "untitled"


# ---------------------------------------------------------------- building blocks
def new_channel(d: dict, kind: str, name: str, **kw) -> dict:
    n = len(d["channels"])
    ch = {"id": uid(), "name": name, "color": COLORS[n % len(COLORS)], "type": kind, "vol": 0.78, "pan": 0.0,
          "mute": False, "root": 60, "insert": kw.pop("insert", None), "params": {}}
    if kind == "sampler":
        ch["sample"] = kw.pop("sample", "")
    elif kind == "synth":
        ch["synth"] = kw.pop("synth", "osc3")
        ch["preset"] = kw.pop("preset", "")
    elif kind == "vst":
        ch.update(path=kw.pop("path"), plugin_name=kw.pop("plugin_name", ""), state=None)
    elif kind == "audio":
        ch["file"] = kw.pop("file")
    ch.update(kw)
    if ch["insert"] is None:
        ch["insert"] = free_insert(d)
        ins = d["mixer"][ch["insert"]]
        if ins["name"].startswith("Insert "):
            ins["name"] = name[:16]
    d["channels"].append(ch)
    return ch


def free_insert(d: dict) -> int:
    used = {c.get("insert") for c in d["channels"]}
    for i in range(1, len(d["mixer"])):
        if i not in used:
            return i
    d["mixer"].append(new_insert(len(d["mixer"])))
    return len(d["mixer"]) - 1


def new_insert(i: int) -> dict:
    return {"id": uid(), "name": "Master" if i == 0 else f"Insert {i}", "vol_db": 0.0, "pan": 0.0,
            "mute": False, "solo": False, "fx": [], "route": 0}


def new_pattern(d: dict, name: str | None = None) -> dict:
    n = len(d["patterns"]) + 1
    p = {"id": uid(), "name": name or f"Pattern {n}", "color": COLORS[(n - 1) % len(COLORS)], "data": {}}
    d["patterns"].append(p)
    return p


def pattern_beats(d: dict, p: dict) -> float:
    end = max(4.0, float(p.get("bars") or 0) * d.get("sig", 4))
    for cd in p.get("data", {}).values():
        steps = cd.get("steps") or []
        if any(steps):
            end = max(end, (max(i for i, s in enumerate(steps) if s) + 1) / 4)
        for n in cd.get("notes") or []:
            end = max(end, n["s"] + n["d"])
    sig = d.get("sig", 4)
    return max(sig, -(-end // sig) * sig)


def default_project(name: str, bpm: float) -> dict:
    d = {"format": FORMAT, "id": "", "name": name, "bpm": bpm, "sig": 4, "version": 0, "mode": "pat",
         "created": time.time(), "channels": [], "patterns": [], "mixer": [new_insert(i) for i in range(N_INSERTS + 1)],
         "playlist": {"tracks": [{"id": uid(), "name": f"Track {i + 1}", "mute": False} for i in range(N_TRACKS)], "clips": []},
         "master_pitch": 0}
    chs = {}
    for nm, smp in (("Kick", "Kick"), ("Clap", "Clap"), ("Hat", "Hat"), ("Snare", "Snare"), ("Open Hat", "Hat Open")):
        chs[nm] = new_channel(d, "sampler", nm, sample=f"pack:Musi Trap/{smp}.wav")["id"]

    def st(*on):
        return [i in on for i in range(16)]

    # four basic drum patterns, ready to play
    beats = [
        ("Beat 1 · Basic", {"Kick": st(0, 8), "Snare": st(4, 12), "Hat": st(0, 2, 4, 6, 8, 10, 12, 14)}),
        ("Beat 2 · Trap", {"Kick": st(0, 7, 10), "Clap": st(4, 12), "Hat": st(*range(16)), "Open Hat": st(14)}),
        ("Beat 3 · Boom Bap", {"Kick": st(0, 7, 9), "Snare": st(4, 12), "Hat": st(0, 2, 4, 6, 8, 10, 12, 14), "Open Hat": st(15)}),
        ("Beat 4 · House", {"Kick": st(0, 4, 8, 12), "Clap": st(4, 12), "Hat": st(2, 6, 10, 14), "Open Hat": st(2, 6, 10, 14)}),
    ]
    for name, rows in beats:
        p = new_pattern(d, name)
        for ch, steps in rows.items():
            p["data"][chs[ch]] = {"steps": steps, "notes": []}
    d["current_pattern"] = d["patterns"][0]["id"]
    return d


# ---------------------------------------------------------------- store
WORK = "project.work.json"  # the working copy: written on every change, kept until you save or discard


class Store:
    def __init__(self, folder: Path, data: dict):
        self.folder = folder
        self.data = data
        self.saved_version = data.get("version", 0)
        self.saved_at = time.time()
        self.recovery = False
        self.lock = threading.RLock()
        self.undo: list[str] = []
        self.redo: list[str] = []
        for sub in ("media", "renders", "states", "exports"):
            (folder / sub).mkdir(parents=True, exist_ok=True)

    @staticmethod
    def create(name="Untitled", bpm=130.0) -> "Store":
        pid = f"{slug(name)}_{uid()}"
        folder = PROJECTS / pid
        folder.mkdir(parents=True)
        d = default_project(name, bpm)
        d["id"] = pid
        s = Store(folder, d)
        s.save()
        update_settings(last_project=pid)
        return s

    @staticmethod
    def open(pid: str) -> "Store":
        folder = PROJECTS / pid
        d = json.loads((folder / "project.json").read_text("utf-8"))
        if d.get("format") != FORMAT:
            raise ValueError("This song was made with Musi-Co 0.1 and can't be opened in 0.2.")
        update_settings(last_project=pid)
        s = Store(folder, d)
        w = folder / WORK
        s.recovery = w.exists() and w.stat().st_mtime > (folder / "project.json").stat().st_mtime + 1
        return s

    @staticmethod
    def list_all() -> list[dict]:
        out = []
        for f in PROJECTS.glob("*/project.json"):
            try:
                d = json.loads(f.read_text("utf-8"))
                if d.get("format") != FORMAT:
                    continue
                out.append({"id": d["id"], "name": d["name"], "bpm": d["bpm"], "channels": len(d["channels"]),
                            "modified": f.stat().st_mtime})
            except Exception:
                pass
        return sorted(out, key=lambda x: -x["modified"])

    @staticmethod
    def open_last_or_new() -> "Store":
        last = load_settings().get("last_project")
        if last and (PROJECTS / last / "project.json").exists():
            try:
                return Store.open(last)
            except Exception:
                pass
        return Store.create()

    def _write(self):
        """Every change goes to the working copy only; project.json changes when you save."""
        tmp = self.folder / (WORK + ".tmp")
        tmp.write_text(json.dumps(self.data, separators=(",", ":")), "utf-8")
        tmp.replace(self.folder / WORK)

    @property
    def dirty(self) -> bool:
        return self.data.get("version", 0) != self.saved_version

    def save(self):
        with self.lock:
            tmp = self.folder / "project.json.tmp"
            tmp.write_text(json.dumps(self.data, separators=(",", ":")), "utf-8")
            tmp.replace(self.folder / "project.json")
            (self.folder / WORK).unlink(missing_ok=True)
            self.saved_version = self.data.get("version", 0)
            self.saved_at = time.time()
            self.recovery = False

    def discard(self):
        """Forget unsaved changes (closing without saving)."""
        with self.lock:
            (self.folder / WORK).unlink(missing_ok=True)
            self.recovery = False

    def recover(self):
        with self.lock:
            w = self.folder / WORK
            if w.exists():
                self._remember()
                d = json.loads(w.read_text("utf-8"))
                d["version"] = self.version + 1
                self.data = d
            self.recovery = False

    def _remember(self):
        self.undo.append(json.dumps(self.data))
        if len(self.undo) > 100:
            self.undo.pop(0)
        self.redo.clear()

    def snapshot(self) -> dict:
        with self.lock:
            return copy.deepcopy(self.data)

    @property
    def version(self) -> int:
        return self.data.get("version", 0)

    def put(self, data: dict, base_version: int) -> int:
        with self.lock:
            if base_version != self.version:
                raise Conflict()
            self._remember()
            data["version"] = self.version + 1
            data["id"] = self.data["id"]
            data["format"] = FORMAT
            self.data = data
            self._write()
            return self.version

    def edit(self, fn):
        with self.lock:
            self._remember()
            res = fn(self.data)
            self.data["version"] = self.version + 1
            self._write()
            return res

    def step_back(self, forward=False) -> bool:
        with self.lock:
            src, dst = (self.redo, self.undo) if forward else (self.undo, self.redo)
            if not src:
                return False
            dst.append(json.dumps(self.data))
            v = self.version
            self.data = json.loads(src.pop())
            self.data["version"] = v + 1
            self._write()
            return True


# ---------------------------------------------------------------- operations (MCP, recording, AI)
def find(seq, key, value):
    for x in seq:
        if x.get(key) == value:
            return x
    raise KeyError(f"{value}")


def channel(d, ref) -> dict:
    """Find a channel by id or (case-insensitive) name."""
    for c in d["channels"]:
        if c["id"] == ref or c["name"].lower() == str(ref).lower():
            return c
    raise KeyError(f"channel {ref}")


def pattern(d, ref=None) -> dict:
    if ref in (None, ""):
        return find(d["patterns"], "id", d["current_pattern"])
    for p in d["patterns"]:
        if p["id"] == ref or p["name"].lower() == str(ref).lower():
            return p
    raise KeyError(f"pattern {ref}")


def track_free_at(d, start: float, length: float) -> int:
    for i, _ in enumerate(d["playlist"]["tracks"]):
        busy = any(c["track"] == i and c["start"] < start + length and start < c["start"] + c["len"] for c in d["playlist"]["clips"])
        if not busy:
            return i
    d["playlist"]["tracks"].append({"id": uid(), "name": f"Track {len(d['playlist']['tracks']) + 1}", "mute": False})
    return len(d["playlist"]["tracks"]) - 1


def add_audio(d, file: str, name: str, start_beat: float, dur_sec: float, insert: int | None = None) -> dict:
    ch = new_channel(d, "audio", name, file=file, **({"insert": insert} if insert is not None else {}))
    beats = dur_sec * float(d["bpm"]) / 60.0
    tr = track_free_at(d, start_beat, beats)
    d["playlist"]["clips"].append({"id": uid(), "track": tr, "kind": "audio", "ref": ch["id"], "start": start_beat,
                                  "len": beats, "off": 0.0, "dur_sec": dur_sec})
    return ch


def place_pattern(d, pref, start_beat: float, track: int | None = None, length: float | None = None) -> dict:
    p = pattern(d, pref)
    L = length or pattern_beats(d, p)
    tr = track if track is not None else track_free_at(d, start_beat, L)
    while tr >= len(d["playlist"]["tracks"]):
        d["playlist"]["tracks"].append({"id": uid(), "name": f"Track {len(d['playlist']['tracks']) + 1}", "mute": False})
    c = {"id": uid(), "track": tr, "kind": "pattern", "ref": p["id"], "start": start_beat, "len": L, "off": 0.0}
    d["playlist"]["clips"].append(c)
    return c


def cell(p: dict, cid: str) -> dict:
    return p["data"].setdefault(cid, {"steps": [], "notes": []})

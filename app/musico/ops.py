"""Song edits used by the MCP server. Each op_<name>(d, **args) changes the song dict and returns a result."""
from .project import (COLORS, cell, channel, new_channel, new_insert, new_pattern, pattern, pattern_beats,
                      place_pattern, uid)


def op_set_song(d, name=None, bpm=None, mode=None, current_pattern=None):
    if name:
        d["name"] = name
    if bpm:
        d["bpm"] = max(20.0, min(999.0, float(bpm)))
    if mode in ("pat", "song"):
        d["mode"] = mode
    if current_pattern:
        d["current_pattern"] = pattern(d, current_pattern)["id"]
    return {"name": d["name"], "bpm": d["bpm"], "mode": d["mode"]}


def op_add_channel(d, kind="synth", name=None, synth=None, preset=None, sample=None, path=None, plugin_name="", insert=None):
    kw = {}
    if kind == "sampler":
        kw["sample"] = sample or "pack:Musi Trap/Kick.wav"
    elif kind == "synth":
        kw.update(synth=synth or "osc3", preset=preset or "")
    elif kind == "vst":
        kw.update(path=path, plugin_name=plugin_name or "")
    if insert is not None:
        kw["insert"] = int(insert)
    ch = new_channel(d, kind, name or (preset or synth or (sample or "").split("/")[-1].replace(".wav", "") or kind.title()), **kw)
    return {"id": ch["id"], "name": ch["name"], "insert": ch["insert"]}


def op_set_channel(d, channel_ref, **fields):
    c = channel(d, channel_ref)
    for k in ("name", "vol", "pan", "mute", "root", "insert", "synth", "preset", "sample", "color"):
        if k in fields and fields[k] is not None:
            c[k] = fields[k]
    if fields.get("params"):
        c.setdefault("params", {}).update(fields["params"])
    if "preset" in fields and fields["preset"]:
        c["params"] = dict(fields.get("params") or {})
    return {k: c.get(k) for k in ("id", "name", "type", "vol", "pan", "mute", "insert", "synth", "preset")}


def op_delete_channel(d, channel_ref):
    c = channel(d, channel_ref)
    d["channels"].remove(c)
    for p in d["patterns"]:
        p["data"].pop(c["id"], None)
    d["playlist"]["clips"] = [x for x in d["playlist"]["clips"] if not (x["kind"] == "audio" and x["ref"] == c["id"])]
    return "deleted"


def op_add_pattern(d, name=None, select=True):
    p = new_pattern(d, name)
    if select:
        d["current_pattern"] = p["id"]
    return {"id": p["id"], "name": p["name"]}


def op_set_steps(d, channel_ref, steps: str, pattern_ref=None):
    c = channel(d, channel_ref)
    p = pattern(d, pattern_ref)
    cell(p, c["id"])["steps"] = [ch.lower() == "x" for ch in steps]
    return {"pattern": p["name"], "channel": c["name"], "steps": steps}


def op_set_notes(d, channel_ref, notes: list, pattern_ref=None, replace=True):
    c = channel(d, channel_ref)
    p = pattern(d, pattern_ref)
    conv = [{"id": uid(), "p": int(n["pitch"]), "s": float(n.get("start_beat", 0)), "d": float(n.get("length_beats", 1)),
             "v": int(n.get("velocity", 100))} for n in notes]
    ce = cell(p, c["id"])
    ce["notes"] = conv if replace else ce.get("notes", []) + conv
    return {"pattern": p["name"], "channel": c["name"], "notes": len(ce["notes"]), "pattern_beats": pattern_beats(d, p)}


def op_place_pattern(d, pattern_ref=None, start_bar=1, track=None, length_bars=None, repeat=1):
    sig = d.get("sig", 4)
    p = pattern(d, pattern_ref)
    L = (length_bars * sig) if length_bars else pattern_beats(d, p)
    out = []
    for r in range(max(1, int(repeat))):
        c = place_pattern(d, p["id"], (start_bar - 1) * sig + r * L, None if track is None else int(track) - 1, L)
        out.append(c["id"])
    d["mode"] = "song"
    return {"clips": out, "pattern": p["name"]}


def op_clear_playlist(d):
    d["playlist"]["clips"] = []
    return "cleared"


def op_add_fx(d, insert, type, params=None, vst_path=None, plugin_name="", name=None):
    ins = d["mixer"][int(insert)]
    if type == "vst":
        fx = {"id": uid(), "type": "vst", "path": vst_path, "plugin_name": plugin_name, "name": name or "VST", "state": None, "enabled": True}
    else:
        fx = {"id": uid(), "type": type, "params": dict(params or {}), "enabled": True}
    ins["fx"].append(fx)
    return {"insert": int(insert), "fx_id": fx["id"]}


def op_set_fx(d, insert, fx_id, params=None, enabled=None):
    ins = d["mixer"][int(insert)]
    f = next(x for x in ins["fx"] if x["id"] == fx_id)
    if params:
        f.setdefault("params", {}).update(params)
    if enabled is not None:
        f["enabled"] = bool(enabled)
    return f


def op_remove_fx(d, insert, fx_id):
    ins = d["mixer"][int(insert)]
    ins["fx"] = [x for x in ins["fx"] if x["id"] != fx_id]
    return "removed"


def op_set_insert(d, insert, name=None, vol_db=None, pan=None, mute=None, solo=None):
    i = int(insert)
    while i >= len(d["mixer"]):
        d["mixer"].append(new_insert(len(d["mixer"])))
    ins = d["mixer"][i]
    for k, v in dict(name=name, vol_db=vol_db, pan=pan, mute=mute, solo=solo).items():
        if v is not None:
            ins[k] = v
    return {k: ins[k] for k in ("name", "vol_db", "pan", "mute", "solo")}


def op_apply_mix_actions(d, actions):
    from .ai import apply_actions
    apply_actions(d, actions)
    return f"applied {len(actions)}"

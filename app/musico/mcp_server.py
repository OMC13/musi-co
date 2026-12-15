"""Musi-Co MCP server: lets Claude, ChatGPT, Gemini or any MCP client work in the open Musi-Co song.

Run with:  python -m musico.mcp_server   (stdio transport)
Musi-Co must be open; this server talks to it over its local HTTP API.

Song model (like FL Studio): channels (instruments) play patterns (steps + piano-roll notes);
the playlist arranges pattern clips and audio clips on tracks; channels feed mixer tracks (inserts) with effects.
"""
import os
import time
from pathlib import Path

import logging

import httpx

logging.getLogger("httpx").setLevel(logging.WARNING)

try:  # MCP Python SDK 2.x
    from mcp.server.mcpserver import MCPServer as _Server
    from mcp.server.mcpserver.exceptions import ToolError
except ImportError:  # 1.x
    from mcp.server.fastmcp import FastMCP as _Server
    from mcp.server.fastmcp.exceptions import ToolError

from .paths import DEFAULT_PORT, PORT_FILE

mcp = _Server("musico", instructions=(
    "Musi-Co is a music studio open on this computer, organized like FL Studio. Call get_song first to see ids. "
    "Beats are quarter notes, 4 beats = 1 bar, steps are 1/16 notes (16 per bar). Pitches are MIDI numbers (60 = C5 in Musi-Co, middle C). "
    "Channels play patterns; place patterns on the playlist to build the song; route channels to mixer tracks and add effects there. "
    "Use list_sounds to see built-in instruments, presets, effects and drum samples."))
AGENT = os.environ.get("MUSICO_AGENT_NAME", "mcp")
_last_analysis: dict = {}


def base() -> str:
    try:
        port = int(PORT_FILE.read_text().strip())
    except Exception:
        port = DEFAULT_PORT
    return f"http://127.0.0.1:{port}"


def call(method: str, path: str, **kw):
    try:
        r = httpx.request(method, base() + path, headers={"x-musico-agent": AGENT}, timeout=120, **kw)
    except httpx.ConnectError:
        raise ToolError("Musi-Co is not open. Start the Musi-Co app first.")
    data = r.json() if r.content else {}
    if r.status_code >= 400:
        raise ToolError(data.get("error") or data.get("detail") or f"HTTP {r.status_code}")
    return data


def op(_op: str, **args):
    return call("POST", f"/api/ops/{_op}", json={k: v for k, v in args.items() if v is not None})["result"]


def wait_job(jid: str, timeout=3600) -> dict:
    t0 = time.time()
    while time.time() - t0 < timeout:
        j = call("GET", f"/api/jobs/{jid}")
        if j["status"] == "done":
            return j["result"]
        if j["status"] == "error":
            raise ToolError(j["error"])
        if j["status"] == "cancelled":
            raise ToolError("Stopped in Musi-Co.")
        time.sleep(1)
    raise ToolError("Still running in Musi-Co.")


def render_request(kind: str, opts: dict, timeout=900):
    rid = call("POST", "/api/render-request", json={"kind": kind, "opts": opts})["id"]
    t0 = time.time()
    while time.time() - t0 < timeout:
        r = call("GET", f"/api/render-request/{rid}")
        if r["status"] == "done":
            return r["result"]
        if r["status"] == "error":
            raise ToolError(str(r["result"]))
        time.sleep(1)
    raise ToolError("The Musi-Co window did not finish rendering in time.")


def song() -> dict:
    return call("GET", "/api/state")["project"]


def _beats(d, p):
    end = max(4.0, float(p.get("bars") or 0) * d.get("sig", 4))
    for cd in p["data"].values():
        st = cd.get("steps") or []
        if any(st):
            end = max(end, (max(i for i, s in enumerate(st) if s) + 1) / 4)
        for n in cd.get("notes") or []:
            end = max(end, n["s"] + n["d"])
    sg = d.get("sig", 4)
    return max(sg, -(-end // sg) * sg)


# ---------------------------------------------------------------- reading
@mcp.tool()
def get_song() -> dict:
    """The open song: tempo, mode, channels, patterns (with what each channel plays), playlist clips and mixer tracks."""
    d = song()
    chans = {c["id"]: c["name"] for c in d["channels"]}
    pats = []
    for p in d["patterns"]:
        use = {}
        for cid, cd in p["data"].items():
            steps = "".join("x" if s else "." for s in (cd.get("steps") or []))
            if "x" in steps or cd.get("notes"):
                use[chans.get(cid, cid)] = {**({"steps": steps} if "x" in steps else {}), **({"notes": len(cd["notes"])} if cd.get("notes") else {})}
        pats.append({"id": p["id"], "name": p["name"], "beats": _beats(d, p), "channels": use})
    return {
        "name": d["name"], "bpm": d["bpm"], "mode": d["mode"], "current_pattern": next((p["name"] for p in d["patterns"] if p["id"] == d["current_pattern"]), None),
        "channels": [{"id": c["id"], "name": c["name"], "type": c["type"], **({"synth": c.get("synth"), "preset": c.get("preset")} if c["type"] == "synth" else {}),
                      **({"sample": c.get("sample")} if c["type"] == "sampler" else {}), "mixer_track": c.get("insert"), "vol": c.get("vol"), "pan": c.get("pan"), "mute": c.get("mute")} for c in d["channels"]],
        "patterns": pats,
        "playlist": [{"id": c["id"], "track": c["track"] + 1, "kind": c["kind"], "what": (next((p["name"] for p in d["patterns"] if p["id"] == c["ref"]), "?") if c["kind"] == "pattern" else chans.get(c["ref"], "?")),
                      "start_bar": c["start"] / d.get("sig", 4) + 1, "length_bars": c["len"] / d.get("sig", 4)} for c in d["playlist"]["clips"]],
        "mixer": [{"track": i, "name": m["name"], "vol_db": m["vol_db"], "pan": m["pan"], "mute": m["mute"],
                   "effects": [{"id": f["id"], "type": f["type"], **({"params": f.get("params")} if f["type"] != "vst" else {"name": f.get("name")})} for f in m["fx"]]}
                  for i, m in enumerate(d["mixer"]) if i == 0 or m["fx"] or any(c.get("insert") == i for c in d["channels"])],
    }


@mcp.tool()
def list_sounds() -> dict:
    """Built-in instruments (with presets and parameters), effects (with parameters), drum/sample packs, and installed VST3 plugins."""
    cat = call("GET", "/api/catalog")
    pl = call("GET", "/api/plugins")["plugins"]
    return {"instruments": cat.get("instruments", {}), "effects": cat.get("effects", {}),
            "samples": {p["name"]: p["files"] for p in cat.get("packs", [])},
            "vst3": [{"name": p["name"], "instrument": p["is_instrument"], "vendor": p.get("vendor")} for p in pl]}


# ---------------------------------------------------------------- song & channels
@mcp.tool()
def set_song(name: str | None = None, bpm: float | None = None, mode: str | None = None) -> dict:
    """Rename the song, set the tempo, or switch mode: 'pat' plays the current pattern, 'song' plays the playlist."""
    return op("set_song", name=name, bpm=bpm, mode=mode)


@mcp.tool()
def add_channel(kind: str = "synth", synth: str | None = None, preset: str | None = None, sample: str | None = None,
                name: str | None = None, vst_plugin: str | None = None) -> dict:
    """Add an instrument channel. kind='synth' with synth in osc3, bass808, keys, supersaw, pluck, organ (and a preset name);
    kind='sampler' with sample like 'pack:Musi Trap/Kick.wav'; kind='vst' with vst_plugin = an installed VST3 instrument name."""
    if kind == "vst":
        p = _find_plugin(vst_plugin or "")
        return op("add_channel", kind="vst", path=p["path"], plugin_name=p.get("plugin_name", ""), name=name or p["name"])
    return op("add_channel", kind=kind, synth=synth, preset=preset, sample=sample, name=name)


@mcp.tool()
def set_channel(channel: str, name: str | None = None, vol: float | None = None, pan: float | None = None, mute: bool | None = None,
                mixer_track: int | None = None, preset: str | None = None, params: dict | None = None, sample: str | None = None, root: int | None = None) -> dict:
    """Change a channel (by id or name): vol 0-1.25 (0.78 default), pan -1..1, mixer_track, preset, synth params, sample, root note."""
    return op("set_channel", channel_ref=channel, name=name, vol=vol, pan=pan, mute=mute, insert=mixer_track, preset=preset, params=params, sample=sample, root=root)


@mcp.tool()
def delete_channel(channel: str) -> str:
    """Remove a channel (and its notes and audio clips)."""
    return op("delete_channel", channel_ref=channel)


# ---------------------------------------------------------------- patterns
@mcp.tool()
def add_pattern(name: str | None = None) -> dict:
    """Create a new empty pattern and make it current."""
    return op("add_pattern", name=name)


@mcp.tool()
def set_steps(channel: str, steps: str, pattern: str | None = None) -> dict:
    """Program the step sequencer: one character per 1/16 step, 'x' = hit, '.' = rest (16 per bar; longer strings make longer patterns).
    Example kick: 'x...x...x...x...'. Pattern defaults to the current pattern."""
    return op("set_steps", channel_ref=channel, steps=steps, pattern_ref=pattern)


@mcp.tool()
def write_notes(channel: str, notes: list[dict], pattern: str | None = None, replace: bool = True) -> dict:
    """Write piano-roll notes for a channel in a pattern.
    notes: [{"pitch": 60, "start_beat": 0, "length_beats": 1, "velocity": 100}, ...] (start relative to the pattern)."""
    return op("set_notes", channel_ref=channel, notes=notes, pattern_ref=pattern, replace=replace)


@mcp.tool()
def place_pattern(pattern: str | None = None, start_bar: int = 1, track: int | None = None, length_bars: float | None = None, repeat: int = 1) -> dict:
    """Put a pattern on the playlist (and switch to song mode). repeat places it several times back to back. track is 1-based."""
    return op("place_pattern", pattern_ref=pattern, start_bar=start_bar, track=track, length_bars=length_bars, repeat=repeat)


@mcp.tool()
def clear_playlist() -> str:
    """Remove every clip from the playlist."""
    return op("clear_playlist")


@mcp.tool()
def import_audio(file_path: str, start_bar: float = 1) -> dict:
    """Import an audio file from this computer onto the playlist as an audio clip (its own channel and mixer track)."""
    p = Path(file_path)
    d = song()
    with open(p, "rb") as f:
        return call("POST", "/api/import", files={"file": (p.name, f)}, data={"start_beat": str((start_bar - 1) * d.get("sig", 4))})


# ---------------------------------------------------------------- mixer & effects
@mcp.tool()
def set_mixer_track(track: int, name: str | None = None, vol_db: float | None = None, pan: float | None = None,
                    mute: bool | None = None, solo: bool | None = None) -> dict:
    """Change a mixer track (0 = master)."""
    return op("set_insert", insert=track, name=name, vol_db=vol_db, pan=pan, mute=mute, solo=solo)


@mcp.tool()
def add_effect(track: int, type: str | None = None, params: dict | None = None, vst_plugin: str | None = None) -> dict:
    """Add an effect to a mixer track. Built-in type: eq, comp, reverb, delay, chorus, dist, filter, limiter, ducker, widener,
    autotune, pitch, deesser, gate, multiband, phaser, flanger, tremolo, lofi
    (see list_sounds for parameters; ducker uses params.source = the mixer track that triggers it). Or vst_plugin = a VST3 effect name."""
    if vst_plugin:
        p = _find_plugin(vst_plugin)
        return op("add_fx", insert=track, type="vst", vst_path=p["path"], plugin_name=p.get("plugin_name", ""), name=p["name"])
    return op("add_fx", insert=track, type=type, params=params or {})


@mcp.tool()
def set_effect(track: int, effect_id: str, params: dict | None = None, enabled: bool | None = None) -> dict:
    """Change an effect's parameters or bypass it."""
    return op("set_fx", insert=track, fx_id=effect_id, params=params, enabled=enabled)


@mcp.tool()
def remove_effect(track: int, effect_id: str) -> str:
    """Remove an effect from a mixer track."""
    return op("remove_fx", insert=track, fx_id=effect_id)


def _find_plugin(name: str) -> dict:
    pl = call("GET", "/api/plugins")["plugins"]
    for p in pl:
        if p["name"].lower() == name.lower():
            return p
    for p in pl:
        if name.lower() in p["name"].lower():
            return p
    raise ToolError(f"No installed plugin called {name}. Use list_sounds.")


# ---------------------------------------------------------------- rendering & AI
@mcp.tool()
def analyze_mix() -> dict:
    """Render every mixer track and get loudness stats and mix suggestions (vocal vs beat aware). Needs the Musi-Co window open."""
    global _last_analysis
    _last_analysis = render_request("analyze", {})
    return _last_analysis


@mcp.tool()
def apply_mix_suggestions(suggestion_ids: list[str] | None = None) -> str:
    """Apply suggestions from the last analyze_mix (all if no ids)."""
    if not _last_analysis:
        raise ToolError("Run analyze_mix first.")
    chosen = [s for s in _last_analysis.get("suggestions", []) if not suggestion_ids or s["id"] in suggestion_ids]
    op("apply_mix_actions", actions=[a for s in chosen for a in s["actions"]])
    return "Applied: " + "; ".join(s["title"] for s in chosen)


@mcp.tool()
def export_song(master: bool = True, target_lufs: float = -14.0) -> dict:
    """Render the song (SONG mode) or the current pattern (PAT mode) to WAV; master=True also masters it to target_lufs."""
    return render_request("export", {"master": master, "target_lufs": target_lufs})


@mcp.tool()
def generate_music(prompt: str, duration_seconds: float = 60, instrumental: bool = True, lyrics: str = "",
                   language: str = "en", key: str = "", start_bar: float = 1) -> dict:
    """Generate music with the local ACE-Step model onto a new playlist audio clip. The AI engine must be running (Co-pilot)."""
    d = song()
    jid = call("POST", "/api/ai/generate", json={"prompt": prompt, "duration": duration_seconds, "instrumental": instrumental, "lyrics": lyrics,
                                                 "language": language, "key": key, "start_beat": (start_bar - 1) * d.get("sig", 4)})["job"]
    return wait_job(jid)


def main():
    mcp.run()


if __name__ == "__main__":
    main()

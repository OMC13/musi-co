//! What an AI agent can do in a song, through the MCP server: the tools it is told about, and the changes they make.
use crate::defs::{Unit, defs, effect, instrument};
use crate::model::*;
use serde_json::{Map, Value, json};

type R<T> = Result<T, String>;

/// Every tool, as MCP describes them.
pub fn tools() -> Value {
    let s = |d: &str| json!({"type": "string", "description": d});
    let n = |d: &str| json!({"type": "number", "description": d});
    let i = |d: &str| json!({"type": "integer", "description": d});
    let b = |d: &str| json!({"type": "boolean", "description": d});
    let o = |d: &str| json!({"type": "object", "description": d});
    let ch = s("Channel id or name");
    let pat = s("Pattern id or name. Left out: the current pattern");
    let tr = i("Mixer track, 0 = master");
    let t = |name: &str, about: &str, props: Value, need: &[&str]| {
        let read = ["get_song", "get_notes", "list_sounds", "analyze_mix"].contains(&name);
        json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": props, "required": need, "additionalProperties": false}, "annotations": {"readOnlyHint": read, "destructiveHint": name.starts_with("delete") || name.starts_with("clear") || name.starts_with("remove"), "openWorldHint": false}})
    };
    json!([
        t("get_song", "The open song: tempo, channels, patterns (with what each channel plays), playlist clips and mixer tracks with effects.", json!({}), &[]),
        t("get_notes", "The piano-roll notes of a channel in a pattern.", json!({"channel": ch, "pattern": pat}), &["channel"]),
        t("list_sounds", "Built-in instruments, effects, sample packs and installed VST3 plugins. With `of`, the presets and parameters of one instrument or effect.", json!({"of": s("An instrument or effect, such as osc3 or reverb")}), &[]),
        t("set_song", "Rename the song, set the tempo, choose the current pattern, or switch mode: 'pat' plays the current pattern, 'song' plays the playlist.", json!({"name": s("New name"), "bpm": n("20 to 300"), "mode": {"type": "string", "enum": ["pat", "song"]}, "current_pattern": s("Pattern id or name")}), &[]),
        t("add_channel", "Add an instrument. Give one of: synth (such as osc3, bass808, keys, real) with a preset; sample such as 'pack:Musi Trap/Kick.wav'; or vst_plugin, the name of an installed VST3 instrument.", json!({"synth": s("Built-in instrument"), "preset": s("One of its presets"), "sample": s("A sound from list_sounds"), "vst_plugin": s("Installed VST3 instrument"), "name": s("Name of the channel")}), &[]),
        t("set_channel", "Change a channel. Choosing a preset puts its parameters back to the preset's.", json!({"channel": ch, "name": s("New name"), "vol": n("0 to 1.25, 0.78 is normal"), "pan": n("-1 to 1"), "mute": b("Silence it"), "mixer_track": i("Mixer track, 0 = master"), "preset": s("Preset"), "params": o("Parameters by name, see list_sounds"), "sample": s("Another sound, for a sampler"), "root": i("Key at which a sampler plays its sound as recorded")}), &["channel"]),
        t("delete_channel", "Remove a channel with its notes and audio clips.", json!({"channel": ch}), &["channel"]),
        t("add_pattern", "Make an empty pattern and make it current.", json!({"name": s("Name")}), &[]),
        t("set_steps", "Program the step sequencer of a channel: one character for each 1/16 step, 'x' = hit, '.' = rest, 16 for a bar of 4/4. Longer strings make longer patterns.", json!({"channel": ch, "steps": s("Such as x...x...x...x..."), "pattern": pat}), &["channel", "steps"]),
        t("write_notes", "Write piano-roll notes for a channel in a pattern. Beats count from the start of the pattern.", json!({"channel": ch, "pattern": pat, "replace": b("true (normal): takes the place of the notes there; false: adds to them"), "notes": {"type": "array", "items": {"type": "object", "properties": {"pitch": i("MIDI, 60 = middle C, which Musi-Co calls C5"), "start_beat": n("From 0"), "length_beats": n("1 = a quarter note"), "velocity": n("1 to 127, 100 is normal")}, "required": ["pitch", "start_beat"]}}}), &["channel", "notes"]),
        t("place_pattern", "Put a pattern on the playlist, and switch to song mode.", json!({"pattern": pat, "start_bar": n("From 1"), "track": i("Playlist track, from 1. Left out: a free one"), "length_bars": n("Left out: the pattern's own length"), "repeat": i("How many times, one after another")}), &[]),
        t("delete_clip", "Remove one clip from the playlist.", json!({"clip": s("Clip id, from get_song")}), &["clip"]),
        t("clear_playlist", "Remove every clip from the playlist.", json!({}), &[]),
        t("import_audio", "Put an audio file of this computer on the playlist, as a channel of its own.", json!({"file_path": s("Full path"), "start_bar": n("From 1")}), &["file_path"]),
        t("set_mixer_track", "Change a mixer track.", json!({"track": tr, "name": s("New name"), "vol_db": n("-60 to 6"), "pan": n("-1 to 1"), "mute": b("Silence it"), "solo": b("Hear only this one")}), &["track"]),
        t("add_effect", "Add an effect to a mixer track: a built-in type with parameters (see list_sounds), or vst_plugin, the name of an installed VST3 effect. The ducker's `source` is the mixer track that pushes it down.", json!({"track": tr, "type": s("Such as eq, comp, reverb, delay, limiter"), "params": o("Parameters by name"), "vst_plugin": s("Installed VST3 effect")}), &["track"]),
        t("set_effect", "Change the parameters of an effect, or turn it on or off.", json!({"track": tr, "effect_id": s("From get_song"), "params": o("Parameters by name"), "enabled": b("On or off"), "mix": n("0 = without it, 1 = all of it")}), &["track", "effect_id"]),
        t("remove_effect", "Remove an effect from a mixer track.", json!({"track": tr, "effect_id": s("From get_song")}), &["track", "effect_id"]),
        t("play", "Play from the start (or from a bar), or stop.", json!({"on": b("true plays, false stops"), "start_bar": n("From 1")}), &["on"]),
        t("undo", "Undo the last change to the song.", json!({}), &[]),
        t("analyze_mix", "Listen to every mixer track: loudness, peaks, and suggestions for a better mix (voice against music). Names with 'vocal' or 'voice' count as the singer.", json!({}), &[]),
        t("apply_mix_suggestions", "Do what analyze_mix suggested.", json!({"suggestion_ids": {"type": "array", "items": {"type": "string"}, "description": "Left out: all of them"}}), &[]),
        t("export_song", "Render the song (or the current pattern, when the playlist is empty) to a WAV file in the song's folder, and return its path. With master, it is also brought to target_lufs.", json!({"master": b("Master it too"), "target_lufs": n("-24 to -6, normally -14")}), &[]),
    ])
}

fn txt<'a>(a: &'a Value, k: &str) -> Option<&'a str> { a[k].as_str().map(str::trim).filter(|s| !s.is_empty()) }
fn num(a: &Value, k: &str, lo: f64, hi: f64) -> R<Option<f64>> {
    match &a[k] { Value::Null => Ok(None), v => { let x = v.as_f64().ok_or_else(|| format!("{k} has to be a number"))?; if (lo..=hi).contains(&x) { Ok(Some(x)) } else { Err(format!("{k} has to be from {lo} to {hi}")) } } }
}
fn chan(d: &Song, a: &Value, k: &str) -> R<usize> {
    let r = txt(a, k).ok_or_else(|| format!("{k} is missing"))?;
    d.channels.iter().position(|c| c.id == r).or_else(|| d.channels.iter().position(|c| c.name.eq_ignore_ascii_case(r))).ok_or_else(|| format!("There is no channel called {r}. Channels: {}", d.channels.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ")))
}
fn patt(d: &Song, a: &Value, k: &str) -> R<usize> {
    let Some(r) = txt(a, k) else { return Ok(d.patterns.iter().position(|p| p.id == d.current_pattern).unwrap_or(0)) };
    d.patterns.iter().position(|p| p.id == r).or_else(|| d.patterns.iter().position(|p| p.name.eq_ignore_ascii_case(r))).ok_or_else(|| format!("There is no pattern called {r}. Patterns: {}", d.patterns.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")))
}
/// A mixer track; the mixer grows up to it when it may.
fn track(d: &mut Song, a: &Value, k: &str) -> R<usize> {
    let i = num(a, k, 0.0, 127.0)?.ok_or_else(|| format!("{k} is missing"))? as usize;
    while d.mixer.len() <= i { let n = d.mixer.len(); d.mixer.push(Insert::new(n)); }
    Ok(i)
}
/// Only parameters that exist, within their range.
fn params(u: &Unit, a: &Value) -> R<Map<String, Value>> {
    let m = match a { Value::Null => return Ok(Map::new()), Value::Object(m) => m, _ => return Err("params has to be an object".into()) };
    m.iter().map(|(k, v)| {
        let d = u.defs.iter().find(|d| d.k == *k).ok_or_else(|| format!("{} has no parameter {k}. It has: {}", u.label, u.defs.iter().map(|d| d.k.as_str()).collect::<Vec<_>>().join(", ")))?;
        let v = match (v, d.def.is_string()) {
            (Value::Bool(b), false) => json!(u8::from(*b)),
            (Value::Number(n), false) => { let x = n.as_f64().unwrap_or(d.min); if d.kind.as_deref() == Some("toggle") || d.max <= d.min { json!(x) } else { json!(x.clamp(d.min, d.max)) } }
            (Value::String(s), true) if d.opts.is_empty() || d.opts.iter().any(|o| o == v) => json!(s),
            _ if !d.opts.is_empty() => return Err(format!("{k} is one of: {}", d.opts.iter().map(|o| o.as_str().map_or(o.to_string(), String::from)).collect::<Vec<_>>().join(", "))),
            _ => return Err(format!("{k} has the wrong type")),
        };
        Ok((k.clone(), v))
    }).collect()
}
fn preset(u: &Unit, p: &str) -> R<String> { u.presets.keys().find(|k| k.eq_ignore_ascii_case(p)).cloned().ok_or_else(|| format!("{} has no preset {p}. It has: {}", u.label, u.presets.keys().cloned().collect::<Vec<_>>().join(", "))) }
fn cell(d: &mut Song, p: usize, c: usize) -> &mut Cell { let id = d.channels[c].id.clone(); d.patterns[p].data.entry(id).or_default() }

pub fn show(d: &Song) -> Value {
    let name = |id: &str| d.channel(id).map_or("?".to_string(), |c| c.name.clone());
    json!({
        "name": d.name, "bpm": d.bpm, "beats_per_bar": d.sig, "mode": d.mode, "current_pattern": d.cur().name,
        "channels": d.channels.iter().map(|c| { let mut v = json!({"id": c.id, "name": c.name, "type": c.kind, "mixer_track": c.insert, "vol": c.vol, "pan": c.pan, "mute": c.mute}); for (k, x) in [("synth", &c.synth), ("preset", &c.preset), ("sample", &c.sample)] { if let Some(x) = x { v[k] = json!(x); } } if !c.params.is_empty() { v["params"] = json!(c.params); } v }).collect::<Vec<_>>(),
        "patterns": d.patterns.iter().map(|p| json!({"id": p.id, "name": p.name, "bars": d.pattern_beats(p) / d.sig, "channels": p.data.iter().filter_map(|(id, c)| {
            let mut v = Map::new();
            if c.steps.iter().any(|s| s.is_on()) { v.insert("steps".into(), c.steps.iter().map(|s| if s.is_on() { 'x' } else { '.' }).collect::<String>().into()); }
            if !c.notes.is_empty() { v.insert("notes".into(), c.notes.len().into()); }
            (!v.is_empty()).then(|| (name(id), Value::Object(v)))
        }).collect::<Map<_, _>>()})).collect::<Vec<_>>(),
        "playlist": d.playlist.clips.iter().map(|c| json!({"id": c.id, "track": c.track + 1, "kind": c.kind, "what": if c.kind == "pattern" { d.pattern(&c.target).map_or("?".into(), |p| p.name.clone()) } else { name(&c.target) }, "start_bar": c.start / d.sig + 1.0, "length_bars": c.len / d.sig})).collect::<Vec<_>>(),
        "mixer": d.mixer.iter().enumerate().filter(|(i, m)| *i == 0 || !m.fx.is_empty() || d.channels.iter().any(|c| c.insert == Some(*i))).map(|(i, m)| json!({"track": i, "name": m.name, "vol_db": m.vol_db, "pan": m.pan, "mute": m.mute, "solo": m.solo,
            "effects": m.fx.iter().map(|f| json!({"id": f.id, "type": f.kind, "name": f.label(), "enabled": f.enabled, "mix": f.mix, "params": f.params})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}
/// `packs`: name and files. `plugins`: name, maker, is it an instrument.
pub fn sounds(a: &Value, packs: &[(String, Vec<String>)], plugins: &[(String, String, bool)]) -> R<Value> {
    if let Some(k) = txt(a, "of") {
        let u = instrument(k).or_else(|| effect(k)).ok_or_else(|| format!("There is no instrument or effect called {k}"))?;
        return Ok(json!({"name": u.label, "about": u.about, "presets": u.presets.keys().collect::<Vec<_>>(), "params": u.defs.iter().map(|d| { let mut v = json!({"name": d.k, "label": d.label, "default": d.def}); if d.opts.is_empty() && d.kind.as_deref() != Some("toggle") { v["min"] = json!(d.min); v["max"] = json!(d.max); v["unit"] = json!(d.unit); } else if !d.opts.is_empty() { v["one_of"] = json!(d.opts); } else { v["one_of"] = json!([0, 1]); } v }).collect::<Vec<_>>()}));
    }
    let l = |v: &[(String, Unit)], presets: bool| v.iter().map(|(k, u)| (k.clone(), if presets { json!({"about": u.about, "presets": u.presets.keys().collect::<Vec<_>>()}) } else { json!(if u.about.is_empty() { &u.label } else { &u.about }) })).collect::<Map<_, _>>();
    Ok(json!({"instruments": l(&defs().instruments, true), "effects": l(&defs().effects, false), "samples": packs.iter().map(|(n, f)| (n.clone(), json!(f))).collect::<Map<_, _>>(),
        "vst3": plugins.iter().map(|(n, v, i)| json!({"name": n, "maker": v, "instrument": i})).collect::<Vec<_>>()}))
}

/// Changes the song. `plugin` finds an installed plugin by name: its path and its exact name.
pub fn apply(d: &mut Song, tool: &str, a: &Value, plugin: &dyn Fn(&str, bool) -> R<(String, String)>) -> R<Value> {
    let done = || Ok(json!("done"));
    match tool {
        "get_notes" => {
            let (c, p) = (chan(d, a, "channel")?, patt(d, a, "pattern")?);
            let notes = d.patterns[p].data.get(&d.channels[c].id).map(|c| c.notes.iter().map(|n| json!({"pitch": n.p, "start_beat": n.s, "length_beats": n.d, "velocity": n.v})).collect::<Vec<_>>()).unwrap_or_default();
            Ok(json!({"pattern": d.patterns[p].name, "notes": notes}))
        }
        "set_song" => {
            if let Some(n) = txt(a, "name") { d.name = n.into(); }
            if let Some(b) = num(a, "bpm", 20.0, 300.0)? { d.bpm = b; }
            match txt(a, "mode") { Some(m @ ("pat" | "song")) => d.mode = m.into(), None => {} _ => return Err("mode is 'pat' or 'song'".into()) }
            if txt(a, "current_pattern").is_some() { d.current_pattern = d.patterns[patt(d, a, "current_pattern")?].id.clone(); }
            Ok(json!({"name": d.name, "bpm": d.bpm, "mode": d.mode, "current_pattern": d.cur().name}))
        }
        "add_channel" => {
            if d.channels.len() >= 120 { return Err("The song has as many channels as it can hold.".into()); }
            let own = txt(a, "name");
            let id = if let Some(v) = txt(a, "vst_plugin") { let (path, n) = plugin(v, true)?; d.add_channel(own.unwrap_or(&n), NewChannel::Plugin(&path, &n)) }
            else if let Some(s) = txt(a, "sample") {
                if !["pack:", "sound:", "media:"].iter().any(|p| s.starts_with(p)) { return Err("sample is a name from list_sounds, such as pack:Musi Trap/Kick.wav".into()); }
                let n = s.rsplit(['/', ':']).next().unwrap_or(s); d.add_channel(own.unwrap_or(n.rsplit_once('.').map_or(n, |x| x.0)), NewChannel::Sampler(s))
            } else {
                let k = txt(a, "synth").ok_or("Give a synth, a sample or a vst_plugin")?;
                let u = instrument(k).filter(|_| k != "sampler").ok_or_else(|| format!("There is no instrument called {k}. There are: {}", defs().instruments.iter().map(|x| x.0.as_str()).filter(|x| *x != "sampler").collect::<Vec<_>>().join(", ")))?;
                let p = match txt(a, "preset") { Some(p) => preset(u, p)?, None => u.presets.keys().next().cloned().unwrap_or_default() };
                d.add_channel(own.unwrap_or(&p), NewChannel::Synth(k, &p))
            };
            let c = d.channel(&id).ok_or("?")?;
            Ok(json!({"id": c.id, "name": c.name, "mixer_track": c.insert}))
        }
        "set_channel" => {
            let i = chan(d, a, "channel")?;
            let ins = if a["mixer_track"].is_null() { None } else { Some(track(d, a, "mixer_track")?) };
            let (vol, pan, root) = (num(a, "vol", 0.0, 1.25)?, num(a, "pan", -1.0, 1.0)?, num(a, "root", 0.0, 127.0)?);
            let c = &mut d.channels[i];
            let u = instrument(if c.kind == "sampler" { "sampler" } else { c.synth.as_deref().unwrap_or("") });
            if let Some(p) = txt(a, "preset") { c.preset = Some(preset(u.ok_or("This channel has no presets")?, p)?); c.params.clear(); }
            if !a["params"].is_null() { c.params.extend(params(u.ok_or("This channel has no parameters here")?, &a["params"])?); }
            if let Some(s) = txt(a, "sample") { if c.kind != "sampler" { return Err("Only a sampler plays a sample.".into()); } c.sample = Some(s.into()); }
            if let Some(n) = txt(a, "name") { c.name = n.into(); }
            if let Some(v) = vol { c.vol = v as f32; }
            if let Some(v) = pan { c.pan = v as f32; }
            if let Some(v) = root { c.root = v as i32; }
            if let Some(v) = a["mute"].as_bool() { c.mute = v; }
            if ins.is_some() { c.insert = ins; }
            done()
        }
        "delete_channel" => { let id = d.channels[chan(d, a, "channel")?].id.clone(); d.delete_channel(&id); done() }
        "add_pattern" => { if d.patterns.len() >= 999 { return Err("The song has too many patterns.".into()); } let id = d.add_pattern(txt(a, "name")); d.current_pattern = id.clone(); Ok(json!({"id": id, "name": d.cur().name})) }
        "set_steps" => {
            let (c, p) = (chan(d, a, "channel")?, patt(d, a, "pattern")?);
            let s: String = txt(a, "steps").ok_or("steps is missing")?.chars().filter(|c| !c.is_whitespace() && *c != '|').collect();
            if s.len() > 1024 || !s.chars().all(|c| "xX.-".contains(c)) { return Err("steps is up to 1024 characters: 'x' for a hit, '.' for a rest".into()); }
            cell(d, p, c).steps = steps_from(&s.replace('-', "."));
            Ok(json!({"pattern": d.patterns[p].name, "bars": d.pattern_beats(&d.patterns[p]) / d.sig}))
        }
        "write_notes" => {
            let (c, p) = (chan(d, a, "channel")?, patt(d, a, "pattern")?);
            let l = a["notes"].as_array().ok_or("notes has to be a list")?;
            if l.len() > 20_000 { return Err("Too many notes at once.".into()); }
            let notes: Vec<Note> = l.iter().enumerate().map(|(i, n)| {
                let g = |k: &str, lo, hi, or: Option<f64>| num(n, k, lo, hi).map_err(|e| format!("Note {}: {e}", i + 1))?.or(or).ok_or_else(|| format!("Note {}: {k} is missing", i + 1));
                Ok(Note { p: g("pitch", 0.0, 127.0, None)? as i32, s: g("start_beat", 0.0, 4000.0, None)?, d: g("length_beats", 0.01, 4000.0, Some(1.0))?, v: g("velocity", 1.0, 127.0, Some(100.0))? as f32, extra: Map::new() })
            }).collect::<R<_>>()?;
            let ce = cell(d, p, c);
            if a["replace"].as_bool().unwrap_or(true) { ce.notes = notes; } else { ce.notes.extend(notes); }
            let n = ce.notes.len();
            Ok(json!({"pattern": d.patterns[p].name, "notes": n, "bars": d.pattern_beats(&d.patterns[p]) / d.sig}))
        }
        "place_pattern" => {
            let p = patt(d, a, "pattern")?;
            let (id, own) = (d.patterns[p].id.clone(), d.pattern_beats(&d.patterns[p]));
            let len = num(a, "length_bars", 0.0625, 2000.0)?.map_or(own, |b| b * d.sig);
            let start = (num(a, "start_bar", 1.0, 5000.0)?.unwrap_or(1.0) - 1.0) * d.sig;
            let n = num(a, "repeat", 1.0, 512.0)?.unwrap_or(1.0) as usize;
            let tr = match num(a, "track", 1.0, 200.0)? { Some(t) => t as usize - 1, None => d.track_free_at(start, len * n as f64) };
            let clips: Vec<String> = (0..n).filter_map(|i| { let c = d.place_pattern(&id, start + len * i as f64, tr)?; if let Some(x) = d.playlist.clips.last_mut() { x.len = len; } Some(c) }).collect();
            d.mode = "song".into();
            Ok(json!({"clips": clips, "track": tr + 1, "ends_at_bar": (start + len * n as f64) / d.sig + 1.0}))
        }
        "delete_clip" => { let id = txt(a, "clip").ok_or("clip is missing")?; let n = d.playlist.clips.len(); d.playlist.clips.retain(|c| c.id != id); if d.playlist.clips.len() == n { Err(format!("There is no clip {id}")) } else { done() } }
        "clear_playlist" => { d.playlist.clips.clear(); done() }
        "set_mixer_track" => {
            let i = track(d, a, "track")?;
            let (v, p) = (num(a, "vol_db", -60.0, 6.0)?, num(a, "pan", -1.0, 1.0)?);
            let m = &mut d.mixer[i];
            if let Some(n) = txt(a, "name") { m.name = n.into(); }
            if let Some(v) = v { m.vol_db = v as f32; }
            if let Some(p) = p { m.pan = p as f32; }
            if let Some(x) = a["mute"].as_bool() { m.mute = x; }
            if let Some(x) = a["solo"].as_bool() { m.solo = x; }
            Ok(json!({"track": i, "name": m.name, "vol_db": m.vol_db, "pan": m.pan, "mute": m.mute, "solo": m.solo}))
        }
        "add_effect" => {
            let i = track(d, a, "track")?;
            if d.mixer[i].fx.len() >= 10 { return Err("This mixer track already has 10 effects.".into()); }
            let f = if let Some(v) = txt(a, "vst_plugin") { let (path, n) = plugin(v, false)?; Fx::plugin(&path, &n) } else {
                let k = txt(a, "type").ok_or("Give a type or a vst_plugin")?;
                let u = effect(k).ok_or_else(|| format!("There is no effect called {k}. There are: {}", defs().effects.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ")))?;
                Fx { params: params(u, &a["params"])?, ..Fx::new(k) }
            };
            let id = f.id.clone();
            d.mixer[i].fx.push(f);
            Ok(json!({"track": i, "effect_id": id}))
        }
        "set_effect" | "remove_effect" => {
            let i = track(d, a, "track")?;
            let id = txt(a, "effect_id").ok_or("effect_id is missing")?;
            let k = d.mixer[i].fx.iter().position(|f| f.id == id).ok_or_else(|| format!("Mixer track {i} has no effect {id}"))?;
            if tool == "remove_effect" { d.mixer[i].fx.remove(k); return done(); }
            let mix = num(a, "mix", 0.0, 1.0)?;
            let f = &mut d.mixer[i].fx[k];
            if !a["params"].is_null() { f.params.extend(params(effect(&f.kind).ok_or("The knobs of a plugin are in its own window")?, &a["params"])?); }
            if let Some(m) = mix { f.mix = m as f32; }
            if let Some(e) = a["enabled"].as_bool() { f.enabled = e; }
            Ok(json!({"params": f.params, "enabled": f.enabled, "mix": f.mix}))
        }
        _ => Err(format!("There is no tool called {tool}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn none(n: &str, _: bool) -> R<(String, String)> { Err(format!("no {n}")) }
    #[test]
    fn a_song_is_made() {
        let mut d = Song::starter("t", 120.0);
        let mut go = |t: &str, a: Value| apply(&mut d, t, &a, &none);
        let c = go("add_channel", json!({"synth": "bass808", "name": "Bass"})).unwrap();
        go("add_pattern", json!({"name": "Verse"})).unwrap();
        assert_eq!(go("set_steps", json!({"channel": "kick", "steps": "x... x... x... x... x---"})).unwrap()["bars"], 2.0);
        go("write_notes", json!({"channel": c["id"], "notes": [{"pitch": 36, "start_beat": 0}, {"pitch": 38, "start_beat": 2, "length_beats": 2, "velocity": 80}]})).unwrap();
        assert_eq!(go("get_notes", json!({"channel": "Bass"})).unwrap()["notes"][1]["velocity"], 80.0);
        let p = go("place_pattern", json!({"start_bar": 3, "repeat": 4})).unwrap();
        assert_eq!((p["clips"].as_array().unwrap().len(), p["ends_at_bar"].as_f64()), (4, Some(11.0)));
        let f = go("add_effect", json!({"track": 40, "type": "reverb"})).unwrap();
        go("set_effect", json!({"track": 40, "effect_id": f["effect_id"], "enabled": false})).unwrap();
        // what makes no sense is refused with words an agent can use
        for (t, a, say) in [("set_steps", json!({"channel": "Nobody", "steps": "x"}), "Channels: Kick"), ("set_song", json!({"bpm": 5000}), "from 20 to 300"), ("write_notes", json!({"channel": "Bass", "notes": [{"pitch": 300, "start_beat": 0}]}), "Note 1"),
            ("add_effect", json!({"track": 1, "type": "reverb", "params": {"nope": 1}}), "no parameter nope"), ("add_channel", json!({"synth": "nope"}), "osc3"), ("add_effect", json!({"track": 9999, "type": "eq"}), "track"), ("add_channel", json!({"sample": "user:C:/x.wav"}), "list_sounds"), ("nope", json!({}), "no tool")] {
            let e = go(t, a).unwrap_err();
            assert!(e.contains(say), "{t}: {e}");
        }
        let v = show(&d);
        assert_eq!((v["mode"].as_str(), v["current_pattern"].as_str(), v["playlist"][0]["start_bar"].as_f64()), (Some("song"), Some("Verse"), Some(3.0)));
        assert_eq!(v["mixer"].as_array().unwrap().iter().find(|m| m["track"] == 40).unwrap()["effects"][0]["enabled"], false);
    }
    #[test]
    fn every_tool_is_described_and_every_sound_listed() {
        let t = tools();
        assert!(t.as_array().unwrap().iter().all(|t| t["inputSchema"]["required"].as_array().unwrap().iter().all(|r| !t["inputSchema"]["properties"][r.as_str().unwrap()].is_null())));
        let v = sounds(&json!({}), &[("P".into(), vec!["pack:P/a.wav".into()])], &[]).unwrap();
        assert!(v["instruments"]["real"]["presets"].as_array().unwrap().len() == 32 && v["samples"]["P"][0] == "pack:P/a.wav");
        assert!(sounds(&json!({"of": "eq"}), &[], &[]).unwrap()["params"].as_array().unwrap().len() > 3);
    }
}

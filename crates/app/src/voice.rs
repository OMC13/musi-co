//! Voice Live: the voice plays the instruments. Mouth sounds play drums, singing plays a melody, both at once.
use crate::app::{App, Ask, Drag, sound_name};
use crate::audio::Pick;
use crate::look::*;
use crate::recorder::level;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::live::*;
use musico_core::model::{Channel, NewChannel, Note, Song, Step};
use musico_core::plan::key;
use musico_core::swift::Check;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// Takes in one training, and the most that are kept.
const TRAIN: usize = 10;
const KEEP: usize = 40;
const TRAIL: usize = 400;

struct About { kind: Kind, icon: &'static str, name: &'static str, hint: &'static str, color: &'static str, find: &'static [&'static str], /** the pack sound it plays when the song has none */ own: &'static str }
/// The channel of a sound is found by the first of these words that is in a channel's name.
const KINDS: [About; 10] = [
    About { kind: Kind::Kick, icon: "mouth:kick", name: "Kick", hint: "“b”, “bm”, “dum”", color: "#FF5A3C", find: &["kick", "doum", "808"], own: "Musi Trap/Kick" },
    About { kind: Kind::Snare, icon: "mouth:snare", name: "Snare", hint: "“pf”, “k”, “psh”", color: "#2FD3B5", find: &["snare", "clap", "tek", "rim"], own: "Musi Trap/Snare" },
    About { kind: Kind::Hat, icon: "mouth:hat", name: "Hat", hint: "“ts”, “t”", color: "#E8B04B", find: &["hat", "sak", "shaker"], own: "Musi Trap/Hat" },
    About { kind: Kind::Ohat, icon: "mouth:ohat", name: "Open hat", hint: "“tssss”", color: "#C98BFF", find: &["open", "crash", "ride"], own: "Musi Trap/Hat Open" },
    About { kind: Kind::Bass, icon: "mouth:bass", name: "Bass", hint: "“dmmm”, lip bass, throat bass", color: "#5B8CFF", find: &["bass", "808", "sub"], own: "Musi Trap/808 Short" },
    About { kind: Kind::Clap, icon: "mouth:clap", name: "Clap", hint: "“kch”, “pts”", color: "#F27BB0", find: &["clap", "snare"], own: "Musi Trap/Clap" },
    About { kind: Kind::Rim, icon: "mouth:rim", name: "Rim", hint: "“tk”, a tongue click", color: "#9BD04A", find: &["rim", "stick", "click", "wood"], own: "Musi Trap/Rim" },
    About { kind: Kind::Tom, icon: "mouth:tom", name: "Tom", hint: "“dun”, “bom”", color: "#FF8A3D", find: &["tom", "conga", "bongo", "darbuka"], own: "Musi House/Tom" },
    About { kind: Kind::Crash, icon: "mouth:crash", name: "Crash", hint: "“kssshh”", color: "#4FC3F7", find: &["crash", "cymbal", "ride", "splash"], own: "Musi Rock/Crash" },
    About { kind: Kind::Custom, icon: "mouth:custom", name: "My sound", hint: "any sound you like", color: "#A0A4AE", find: &[], own: "Musi Trap/Perc" },
];
fn about(k: Kind) -> &'static About { KINDS.iter().find(|a| a.kind == k).unwrap_or(&KINDS[9]) }

/// One mouth sound. It belongs to the person's voice, not to a song.
#[derive(Clone, Serialize, Deserialize)]
struct Sound { id: String, kind: Kind, name: String, #[serde(default)] takes: Vec<Take> }
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Saved { sounds: Vec<Sound>, drums: bool, pitch: bool, both: bool, sens: f32, gate: f32, steady: f32, octave: i32, ms: u32, /** the root of the scale; none: found by listening */ root: Option<usize>, scale: String, chord: usize, /** notes left out by hand */ off: [bool; 12],
    /** the small pitch model listens along */ ai: bool, /** the grid recorded notes go to, in beats; 0: as played */ grid: f64,
    /** the measured way from the loudspeaker back in through the microphone (ms), and the devices it was measured with */ round: Option<(String, f64)> }
impl Default for Saved {
    fn default() -> Saved {
        let s = |k: Kind, id: &str| Sound { id: id.into(), kind: k, name: about(k).name.into(), takes: vec![] };
        Saved { sounds: vec![s(Kind::Kick, "kick"), s(Kind::Snare, "snare"), s(Kind::Hat, "hat"), s(Kind::Ohat, "ohat")], drums: true, pitch: true, both: true, sens: 0.4, gate: 0.5, steady: 0.5, octave: 0, ms: 12, root: None, scale: "chromatic".into(), chord: 0, off: [false; 12], ai: true, grid: 0.25, round: None }
    }
}
const CHORDS: [(&str, Chord); 5] = [("One note", Chord::One), ("Triads", Chord::Triad), ("Sevenths", Chord::Seventh), ("Power chords", Chord::Power), ("With the octave", Chord::Octave)];
const GRIDS: [(&str, f64); 3] = [("Snap to 1/16", 0.25), ("Snap to 1/8", 0.5), ("Keep my feel", 0.0)];
const SPEEDS: [(&str, u32); 3] = [("Fast · 6 ms", 6), ("Balanced · 12 ms", 12), ("Precise · 20 ms", 20)];

/// What the listener was last told, apart from the model.
#[derive(Clone, PartialEq)]
struct Told { pads: [Option<(u64, i32)>; MAX], melody: Option<u64>, allowed: Allowed, tones: Allowed, nums: [f32; 3], octave: i32, flags: [bool; 5], chord: Chord, model: u64 }

pub struct Voice {
    path: PathBuf, s: Saved, pub on: bool, model: Option<Model>, rev: u64, told: Option<Told>,
    training: Option<usize>, count: usize, flash: [Option<Instant>; MAX], last: String,
    /// The note heard in the last four seconds, 100 times a second.
    trail: VecDeque<Option<f32>>, note: Option<i32>, raw: Option<f32>, hist: [f32; 12],
    /// How loud, and how loud it has to be: the mouth, the voice.
    bars: [[f32; 2]; 2],
    /// A melody note being written: channel, start, notes, loudness.
    held: Option<(String, f64, Vec<i32>, f32)>,
    /// Channels that are not in the song: they play for the sounds, and the melody, that it has nothing for.
    pub own: Vec<Channel>,
    /// Since when sound comes only from the other socket of the interface.
    other: Option<Instant>,
    /// When the delay test began.
    measuring: Option<Instant>,
}
impl Voice {
    pub fn load(path: PathBuf) -> Voice {
        let s: Saved = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Voice { path, s: Saved { sounds: s.sounds.into_iter().take(MAX).collect(), ..s }, on: false, model: None, rev: 0, told: None, training: None, count: 0, flash: [None; MAX], last: String::new(), trail: VecDeque::new(), note: None, raw: None, hist: [0.0; 12], bars: [[0.0; 2]; 2], held: None, own: vec![], other: None, measuring: None }
    }
    /// The sound card was opened again: its listener is gone.
    pub fn lost(&mut self) { self.told = None; self.measuring = None; }
    fn save(&self) -> Result<(), String> { serde_json::to_vec(&self.s).map_err(|e| e.to_string()).and_then(|b| musico_core::store::write_safely(&self.path, &b).map_err(|e| format!("Voice Live could not be saved: {e}"))) }
    /// Everything but the takes, to see whether something was changed.
    fn options(&mut self) -> String { let s = std::mem::take(&mut self.s.sounds); let o = serde_json::to_string(&self.s).unwrap_or_default(); self.s.sounds = s; o }
    fn relearn(&mut self) { self.model = None; self.rev += 1; }
    fn heard_key(&self) -> Option<(usize, bool)> { (self.hist.iter().sum::<f32>() > 1.5).then(|| key_of(&self.hist)) }
    /// The notes the melody may use, and the scale its chords are built from.
    fn scales(&self) -> (Allowed, Allowed) {
        let every = self.s.scale == "chromatic";
        let mut a = match self.s.root.or(self.heard_key().map(|k| k.0)) { Some(r) if !every => allowed(r, &self.s.scale), _ => [true; 12] };
        for (a, off) in a.iter_mut().zip(self.s.off) { *a &= !off; }
        if !a.contains(&true) { a = [true; 12]; }
        let tones = if !every || self.s.off.contains(&true) { a } else { self.heard_key().map_or(a, |(r, minor)| allowed(r, if minor { "minor" } else { "major" })) };
        (a, tones)
    }
    /// Takes a note out of the scale, or puts it in: from then on the scale is the person's own.
    fn toggle(&mut self, i: usize) {
        let mut a = self.scales().0;
        a[i] ^= true;
        if a.contains(&true) { self.only(a); }
    }
    fn only(&mut self, a: Allowed) { self.s.scale = "chromatic".into(); self.s.off = a.map(|x| !x); }
}

/// What this song says about the voice: the channel of each sound, and the melody's.
fn choice(s: &Song) -> Option<&Map<String, Value>> { s.extra.get("voicelive").and_then(Value::as_object) }
/// A channel for a sound the song has nothing for. It is not in the song until something is recorded with it.
fn own_pad(x: &Sound) -> Channel { let a = about(x.kind); Channel { id: format!("voice:{}", x.id), name: x.name.clone(), kind: "sampler".into(), sample: Some(format!("pack:{}.wav", a.own)), color: a.color.into(), vol: 0.78, root: 60, insert: Some(0), ..Default::default() } }
fn own_melody() -> Channel { Channel { id: "voice:melody".into(), name: "Organ".into(), kind: "synth".into(), synth: Some("organ".into()), preset: Some(String::new()), color: "#FF5A3C".into(), vol: 0.78, root: 60, insert: Some(0), ..Default::default() } }
/// The channel a mouth sound plays: the one chosen, or else one with its name, or else one of its own.
fn pad_channel<'a>(s: &'a Song, x: &Sound) -> Option<Cow<'a, Channel>> {
    let chosen = choice(s).and_then(|v| v.get("pads")).and_then(|p| p.get(&x.id));
    if let Some(v) = chosen { if v.is_null() { return None; } if let Some(c) = v.as_str().and_then(|id| s.channel(id)) { return Some(Cow::Borrowed(c)); } }
    let find = |w: &str| s.channels.iter().find(|c| c.kind == "sampler" && { let n = c.name.to_lowercase(); n.contains(w) && !(x.kind == Kind::Hat && n.contains("open")) });
    let name = x.name.trim().to_lowercase();
    let there = if x.kind == Kind::Custom { Some(name.as_str()).filter(|n| !n.is_empty()).and_then(find) } else { about(x.kind).find.iter().find_map(|w| find(w)) };
    Some(there.map_or_else(|| Cow::Owned(own_pad(x)), Cow::Borrowed))
}
/// The one chosen, or else the selected instrument, or else any: never a drum by itself. A song without one gets an organ.
fn melody_channel<'a>(s: &'a Song, selected: &str) -> Cow<'a, Channel> {
    let tune = |c: &&Channel| c.kind != "audio" && c.kind != "sampler";
    choice(s).and_then(|v| v.get("ch")).and_then(Value::as_str).and_then(|id| s.channel(id)).filter(|c| c.kind != "audio").or_else(|| s.channel(selected).filter(tune)).or_else(|| s.channels.iter().find(tune)).map_or_else(|| Cow::Owned(own_melody()), Cow::Borrowed)
}
/// The channel in the song. One of the voice's own becomes a real one now.
fn settle(d: &mut Song, c: &Channel) -> String {
    if d.channel(&c.id).is_some() { return c.id.clone(); }
    match (&c.sample, &c.synth) { (Some(s), _) => d.add_channel(&c.name, NewChannel::Sampler(s)), (_, Some(s)) => d.add_channel(&c.name, NewChannel::Synth(s, "")), _ => c.id.clone() }
}

impl App {
    pub fn open_voice(&mut self) { self.wins.open(&self.ctx.clone(), Win::Voice); self.voice_on(true); }
    fn voice_on(&mut self, on: bool) {
        if on == self.voice.on { return; }
        self.voice.on = on; self.voice.told = None; self.voice.training = None;
        if on { if self.mic.is_none() { self.want.mic_on = true; self.reopen(); } } else { self.voice_note_end(None); self.send(Cmd::Live(None)); self.voice.note = None; self.voice.raw = None; self.voice.trail.clear(); if !std::mem::take(&mut self.voice.own).is_empty() { self.force_sync(); } }
    }
    /// Which channel a sound, or the melody, plays. None: found by itself. Null: nothing.
    fn assign(&mut self, pad: Option<&str>, ch: Option<Value>) {
        self.edit(|d| {
            let v = d.extra.entry("voicelive").or_insert_with(|| Value::Object(Map::new()));
            if !v.is_object() { *v = Value::Object(Map::new()); }
            match pad { Some(p) => { if !v["pads"].is_object() { v["pads"] = Value::Object(Map::new()); } match ch { Some(c) => v["pads"][p] = c, None => { v["pads"].as_object_mut().map(|m| m.remove(p)); } } } None => v["ch"] = ch.unwrap_or(Value::Null) }
        });
    }

    /// Each frame: what the listener heard, and what it has to know.
    pub fn voice_frame(&mut self) {
        if self.voice.on && !self.wins.is_open(&Win::Voice) { self.voice_on(false); }
        while let Some(n) = self.remote.as_mut().and_then(|r| r.live.pop().ok()) { if self.voice.on { self.voice_news(n); } }
        if !self.voice.on || self.remote.is_none() { return; }
        let s = self.song();
        let v = &mut self.voice;
        if v.model.is_none() {
            let (k, t): (Vec<Kind>, Vec<Vec<Take>>) = v.s.sounds.iter().map(|s| (s.kind, s.takes.clone())).unzip();
            v.model = Some(Model::new(&k, &t, v.s.ms, true));
        }
        let mut pads = [None; MAX];
        let had = v.own.len();
        // these only grow while listening: one that a real channel replaces may still sound
        let mut plays = |c: Cow<Channel>| { let k = (key(&c.id), c.root); if let Cow::Owned(c) = c && !v.own.iter().any(|o| o.id == c.id) { v.own.push(c); } k };
        for (p, x) in pads.iter_mut().zip(&v.s.sounds) { *p = pad_channel(&s, x).map(&mut plays); }
        let melody = Some(plays(melody_channel(&s, &self.ch)).0);
        if v.own.len() > had { self.force_sync(); }
        let v = &mut self.voice;
        let (allowed, tones) = v.scales();
        let told = Told { pads, melody, allowed, tones, nums: [v.s.sens, v.s.gate, v.s.steady], octave: v.s.octave, flags: [v.s.drums, v.s.pitch, v.s.both, v.training.is_some() || v.measuring.is_some(), v.s.ai], chord: CHORDS[v.s.chord.min(4)].1, model: v.rev };
        if v.told.as_ref() == Some(&told) { return; }
        let set = Setup { model: v.model.clone().unwrap_or_default(), drums: v.s.drums, pitch: v.s.pitch, both: v.s.both, training: told.flags[3], ai: v.s.ai, sens: v.s.sens, gate: v.s.gate, steady: v.s.steady, octave: v.s.octave, allowed, chord: told.chord, tones, pads, melody: told.melody };
        let c = if v.told.is_none() { { let mut l = Listener::new(self.sr, set); l.check = Check::start(l.slow_rate()); Cmd::Live(Some(Box::new(l))) } } else { Cmd::LiveSet(Box::new(set)) };
        if self.remote.as_mut().is_some_and(|r| r.send(c)) { self.voice.told = Some(told); }
    }
    /// Where in the pattern the voice was when it made a sound that was understood at `beat`: it followed what left the
    /// loudspeaker one trip through the sound card earlier, and understanding took `ms`.
    fn voice_beat(&self, beat: f64, ms: f64) -> f64 {
        let s = self.doc.song();
        let late = self.late().min(0.6) + ms / 1000.0;
        (beat - late * s.bpm / 60.0).rem_euclid(s.pattern_beats(s.cur()))
    }
    /// What the round trip was measured with: with anything else, it says nothing.
    fn trip_key(&self) -> String { format!("{}|{}|{}|{}", self.device, self.mic.as_deref().unwrap_or(""), self.sr, self.buffer) }
    fn measured(&self) -> Option<f64> { self.voice.s.round.as_ref().filter(|r| r.0 == self.trip_key()).map(|r| r.1 / 1000.0) }
    /// Seconds through the sound card, out and in again: measured, or else what its buffers say.
    pub fn round_trip(&self) -> f64 { self.measured().unwrap_or(f64::from(self.buffer) * 2.0 / f64::from(self.sr)) }
    /// How long after the song's own time something played to it comes in: the round trip, and what plugins hold back.
    pub fn late(&self) -> f64 { self.round_trip() + self.remote.as_ref().map_or(0.0, |r| f64::from(r.shared.late.load(Ordering::Relaxed))) / f64::from(self.sr) }
    fn measure(&mut self) {
        self.voice_on(true);
        if self.mic.is_none() { return self.fail("The microphone is still starting. Try again when it listens."); }
        self.stop();
        self.voice.training = None;
        self.voice.measuring = Some(Instant::now());
        self.voice_frame();
        self.send(Cmd::Measure(true));
    }
    fn delay_help(&mut self) {
        let (ms, card, own) = (self.voice_delay(), self.round_trip() * 1000.0, self.measured().is_some());
        let mut say = vec![
            format!("Right now: the sound card {card:.0} ms, understanding the sound {} ms. Under about 30 ms feels instant.", self.voice.s.ms),
            "• Use headphones with a cable. Bluetooth alone adds 150 ms or more.".into(),
            "• Plug the microphone and the headphones into the same interface, with its newest driver, and choose ASIO in Settings.".into(),
            "• Choose the smallest buffer that does not crackle.".into(),
            "• Turn off “Hear my mic” if you hear yourself twice.".into(),
            "• If what you record lands late, measure the delay: eight clicks play, and you clap on each. Recordings and the looper then line up by it.".into(),
        ];
        say.push(if own { format!("Recordings line up by {card:.0} ms, measured with these devices.") } else { format!("Recordings line up by about {card:.0} ms: what the sound card says, not measured yet.") });
        let mut keys: Vec<(&'static str, Box<dyn FnOnce(&mut App)>)> = vec![("Close", Box::new(|_| {})), ("Measure my delay", Box::new(|a| a.measure()))];
        if own { keys.push(("Forget the measurement", Box::new(|a| { a.voice.s.round = None; if let Err(e) = a.voice.save() { a.fail(e); } }))); }
        self.ask = Some(Ask::Tell(format!("Delay ≈ {ms:.0} ms"), say, keys));
    }
    /// From the voice to the sound in the ears, in ms.
    fn voice_delay(&self) -> f64 { self.round_trip() * 1000.0 + f64::from(self.voice.s.ms) }
    /// The delay test is over.
    fn tried(&mut self, heard: &[Option<f32>]) {
        self.voice.measuring = None;
        let (title, say) = match trip(heard) {
            Err(e) => ("The delay was not measured".to_string(), vec![e]),
            Ok(ms) => {
                let card = f64::from(self.buffer) * 2.0 / f64::from(self.sr) * 1000.0;
                self.voice.s.round = Some((self.trip_key(), ms));
                if let Err(e) = self.voice.save() { self.fail(e); }
                (format!("Round trip: {ms:.0} ms"), vec![format!("What you record from now on is moved back by {ms:.0} ms, with these devices. The sound card says about {card:.0} ms."),
                    if ms - card > 40.0 { format!("That is {:.0} ms more: the card, its driver or Bluetooth hides some delay. An interface with its own driver, ASIO in Settings or a smaller buffer will feel much tighter.", ms - card) } else { "That is close, so nothing hides extra delay.".into() }])
            }
        };
        let mut keys: Vec<(&'static str, Box<dyn FnOnce(&mut App)>)> = vec![("OK", Box::new(|_| {}))];
        if title.starts_with("The") { keys.push(("Try again", Box::new(|a| a.measure()))); }
        self.ask = Some(Ask::Tell(title, say, keys));
    }
    fn voice_news(&mut self, n: News) {
        let writing = self.recording_notes() && self.playing();
        match n {
            News::Round(h) => if self.voice.measuring.is_some() { self.tried(&h) },
            News::Take(t) => {
                let Some(i) = self.voice.training else { return };
                let v = &mut self.voice;
                let s = &mut v.s.sounds[i];
                s.takes.push(t);
                if s.takes.len() > KEEP { s.takes.remove(0); }
                v.flash[i] = Some(Instant::now());
                v.count += 1;
                if v.count >= TRAIN { let m = format!("“{}” is learned.", s.name); v.training = None; v.relearn(); let r = v.save(); self.say(m); if let Err(e) = r { self.fail(e); } }
            }
            News::Hit { hit, vel, beat } => {
                let v = &mut self.voice;
                let name = |i: Option<u8>| i.and_then(|i| v.s.sounds.get(i as usize)).map(|s| s.name.clone());
                v.last = match hit.how { How::Tonal => "A sung note, left to the melody".into(), How::Ignored => format!("Not one of your sounds{}", name(hit.class).map(|n| format!(" (nearest: {n})")).unwrap_or_default()), _ => hit.to.iter().filter_map(|i| name(*i)).collect::<Vec<_>>().join(" + ") + &format!(" · velocity {vel:.0}{}", if hit.how == How::Trained { format!(" · {:.0}% sure, from your training", hit.sure.clamp(0.0, 1.0) * 100.0) } else { String::new() }) };
                for i in hit.to.into_iter().flatten() {
                    self.voice.flash[i as usize] = Some(Instant::now());
                    if !writing { continue; }
                    let s = self.song();
                    let Some(c) = self.voice.s.sounds.get(i as usize).and_then(|x| pad_channel(&s, x)) else { continue };
                    let len = (s.pattern_beats(s.cur()) * 4.0).round().max(1.0) as usize;
                    let (beat, grid) = (self.voice_beat(beat, f64::from(self.voice.s.ms)), self.voice.s.grid);
                    let at = (if grid > 0.0 { (beat / grid).round() * grid } else { beat } * 4.0).round() as usize % len;
                    self.edit(|d| {
                        let id = settle(d, &c);
                        let cell = d.cur_mut().data.entry(id).or_default();
                        if c.kind == "sampler" && cell.notes.is_empty() && grid > 0.0 { if cell.steps.len() <= at { cell.steps.resize(at + 1, Step::OFF); } cell.steps[at] = Step::Vel(f64::from(vel)); }
                        else { cell.notes.push(Note { s: if grid > 0.0 { at as f64 / 4.0 } else { (beat * 1000.0).round() / 1000.0 }, d: 0.25, p: c.root, v: f64::from(vel) as _, ..Default::default() }); }
                    });
                }
            }
            News::On { pitch, vel, beat } => {
                self.voice_note_end(Some(beat));
                self.voice.note = Some(pitch);
                if !writing { return; }
                let s = self.song();
                let c = melody_channel(&s, &self.ch);
                let (n, k) = chord(pitch, &self.voice.scales().1, CHORDS[self.voice.s.chord.min(4)].1);
                self.voice.held = Some((c.id.clone(), self.voice_beat(beat, 40.0), n[..k].to_vec(), vel));
            }
            News::Off { beat, .. } => { self.voice_note_end(Some(beat)); self.voice.note = None; }
            News::Level { hit, sung } => for (b, n) in self.voice.bars.iter_mut().zip([hit, sung]) { *b = [n[0].max(b[0] * 0.8), n[1]]; },
            News::Heard { m, note, .. } => {
                let v = &mut self.voice;
                v.trail.push_back(m);
                if v.trail.len() > TRAIL { v.trail.pop_front(); }
                (v.note, v.raw) = (note, m);
                if let (Some(m), Some(_)) = (m, note) {
                    v.hist[(m.round() as i32).rem_euclid(12) as usize] += 0.01;
                    // about the last minute counts
                    if v.hist.iter().sum::<f32>() > 40.0 { for h in &mut v.hist { *h *= 0.5; } }
                }
            }
        }
    }
    /// Writes the melody note that was held into the pattern, on the grid chosen for recording.
    pub fn voice_note_end(&mut self, beat: Option<f64>) {
        let Some((ch, s, ps, v)) = self.voice.held.take() else { return };
        let e = self.voice_beat(beat.unwrap_or_else(|| self.pos()), 10.0);
        let song = self.song();
        let len = song.pattern_beats(song.cur());
        let e = if e < s { e + len } else { e };
        let g = self.voice.s.grid;
        let on = |x: f64| if g > 0.0 { (x / g).round() * g } else { x };
        let (a, d) = (on(s), (on(e) - on(s)).max(if g > 0.0 { g } else { 0.06 }));
        let a = a.rem_euclid(len);
        let own = self.voice.own.iter().find(|c| c.id == ch).cloned();
        self.edit(|x| { let ch = own.map_or(ch, |c| settle(x, &c)); let c = x.cur_mut().data.entry(ch).or_default(); for p in ps { c.notes.push(Note { s: a, d: d.min(len - a), p, v: f64::from(v) as _, ..Default::default() }); } });
    }

    pub fn voice_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let before = self.voice.options();
        let b = body.shrink2(vec2(14.0, 12.0));
        // the row at the top
        let top = Rect::from_min_size(b.min, vec2(b.width(), 32.0));
        let on = self.voice.on;
        let label = if on && self.mic.is_none() { if self.opening { "Starting…" } else { "No mic" } } else if on { "Listening" } else { "Listen" };
        let r = Rect::from_min_size(top.min, vec2(118.0, 32.0));
        if pill(ui, r, "on", "lib:mic", label, on && self.mic.is_some(), t.accent).on_hover_text("Turn listening on or off").clicked() { if on && self.mic.is_none() && !self.opening { self.voice_on(false); } let x = !self.voice.on; self.voice_on(x); }
        let (loud, other) = match self.want.pick { Pick::First => (self.in_levels[0], self.in_levels[1]), Pick::Second => (self.in_levels[1], self.in_levels[0]), Pick::Both => (self.in_levels[0].max(self.in_levels[1]), 0.0) };
        // the cable is in the other socket: say so, instead of listening to silence
        if loud > 0.02 || !on || self.want.pick == Pick::Both { self.voice.other = None; } else if other > 0.08 && self.voice.other.is_none() { self.voice.other = Some(Instant::now()); }
        level(ui.painter(), Rect::from_min_size(pos2(r.right() + 12.0, r.center().y - 6.0), vec2(130.0, 12.0)), if on { loud } else { 0.0 }, true);
        let ms = self.voice_delay();
        let c = if ms > 60.0 { t.amber } else { t.pulse };
        let d = Rect::from_min_size(pos2(r.right() + 154.0, top.top() + 4.0), vec2(104.0, 24.0));
        ui.painter().rect(d, 12, alpha(c, 0.08), Stroke::new(1.0, alpha(c, 0.5)), StrokeKind::Inside);
        put_in(ui.painter(), d, Align::Center, &format!("Delay ≈ {ms:.0} ms"), ui_font(11.5), c);
        if ui.interact(d, ui.scope_id().with("delay"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("From your voice to the sound in your ears. Click to see how to make it shorter, and to measure it.").clicked() { self.delay_help(); }
        let rec = self.recording_notes();
        let rr = Rect::from_min_max(pos2(top.right() - 172.0, top.top()), top.max);
        if pill(ui, rr, "rec", if rec { "stop" } else { "rec" }, if rec { "Stop recording" } else { "Record into pattern" }, rec, hex("#FF3B30")).on_hover_text("Plays the pattern, and writes what your voice plays into it").clicked() { if rec { self.stop_recording(); } else { self.voice_on(true); self.record_notes("Perform: your voice goes into the pattern. Space stops."); } }
        let hear = self.set.flag("monitor");
        let hr = Rect::from_min_size(pos2(rr.left() - 128.0, top.top()), vec2(120.0, 32.0));
        if pill(ui, hr, "hear", "lib:headphones", "Hear my mic", hear, t.pulse).on_hover_text("Your own voice in the headphones too. With loudspeakers it whistles.").clicked() { self.set.set("monitor", !hear); self.monitor(); }
        let say = Rect::from_min_max(pos2(d.right() + 12.0, top.top()), pos2(hr.left() - 10.0, top.bottom()));
        if let Some(e) = self.trouble.clone().filter(|_| on && self.mic.is_none() && !self.opening) { put_in(ui.painter(), say, Align::Min, &e, ui_font(12.0), t.amber); }
        else if let Some(at) = self.voice.measuring {
            let n = ((at.elapsed().as_secs_f32() - 1.0) / APART + 1.0).floor().clamp(0.0, CLICKS as f32);
            if at.elapsed().as_secs_f32() > 9.0 { self.voice.measuring = None; self.send(Cmd::Measure(false)); }
            put_in(ui.painter(), say, Align::Min, &format!("Clap, or say “ta”, right on each click: {n} of {CLICKS}"), bold(12.5), t.accent);
        }
        else if self.voice.other.is_some_and(|t| t.elapsed().as_secs_f32() > 1.0) {
            let (n, to) = if self.want.pick == Pick::First { (2, Pick::Second) } else { (1, Pick::First) };
            if btn(ui, say.shrink2(vec2(0.0, 3.0)), "other", &format!("Your mic is in input {n}: use it"), true).clicked() { self.voice.other = None; self.want.pick = to; self.reopen(); }
        }
        else if on && !self.voice.s.drums && !self.voice.s.pitch {
            if btn(ui, say.shrink2(vec2(0.0, 3.0)), "both", "Mouth sounds and singing are off: turn on", true).clicked() { (self.voice.s.drums, self.voice.s.pitch) = (true, true); }
        }
        else { put_in(ui.painter(), say, Align::Min, &self.voice.last, bold(12.5), t.text); }

        let rest = Rect::from_min_max(pos2(b.left(), top.bottom() + 12.0), b.max);
        let left = Rect::from_min_max(rest.min, pos2(rest.left() + (rest.width() * 0.52).max(330.0), rest.bottom()));
        self.voice_sounds(ui, left);
        self.voice_melody(ui, Rect::from_min_max(pos2(left.right() + 12.0, rest.top()), rest.max));
        if before != self.voice.options() && let Err(e) = self.voice.save() { self.fail(e); }
    }

    /// The mouth sounds: a tile each.
    fn voice_sounds(&mut self, ui: &mut Ui, r: Rect) {
        let t = th();
        sunken(ui.painter(), r, 12);
        let r = r.shrink(13.0);
        let mut on = self.voice.s.drums;
        if led(ui, pos2(r.left() + 7.0, r.top() + 9.0), 5.5, "drums", on, t.pulse, "Your mouth sounds play drums").clicked() || ui.interact(Rect::from_min_size(pos2(r.left() + 18.0, r.top()), vec2(100.0, 20.0)), ui.scope_id().with("drums name"), Sense::click()).on_hover_text("Your mouth sounds play drums").clicked() { on = !on; self.voice.s.drums = on; }
        put(ui.painter(), pos2(r.left() + 22.0, r.top() + 9.0), Align2::LEFT_CENTER, "Mouth sounds", head(14.0), if on { t.text } else { t.dim });
        // how well they are told apart
        if let Some(x) = self.voice.model.as_ref().and_then(|m| m.test) {
            let pair = x.worst.and_then(|(a, b)| Some((self.voice.s.sounds.get(a)?.name.clone(), self.voice.s.sounds.get(b)?.name.clone())));
            let q = Rect::from_min_size(pos2(r.left() + 130.0, r.top()), vec2(r.width() - 130.0, 20.0));
            put_in(ui.painter(), q, Align::Max, &format!("Told apart: {:.0}%", x.acc * 100.0), ui_font(12.0), if x.acc < 0.9 { t.amber } else { t.muted });
            ui.interact(q, ui.scope_id().with("acc"), Sense::hover()).on_hover_text(match pair { Some((a, b)) if x.acc < 0.98 => format!("“{a}” and “{b}” are sometimes mixed up. Make them more different, or train them again."), _ => "Tested on your own takes, each one left out in turn.".into() });
        }
        let bar = if self.voice.on && on { self.voice.bars[0] } else { [0.0; 2] };
        if let Some(v) = sense(ui, Rect::from_min_size(pos2(r.left(), r.top() + 26.0), vec2(r.width(), 44.0)), "sens", self.voice.s.sens, 0.4, bar, t.pulse, "Higher catches softer mouth sounds; lower ignores breath and the room. It does not touch the singing.") { self.voice.s.sens = v; }

        let s = self.song();
        let mut act: Option<(usize, u8)> = None;
        let n = self.voice.s.sounds.len();
        let area = Rect::from_min_max(pos2(r.left(), r.top() + 80.0), pos2(r.right(), r.bottom() - 34.0));
        let rows = (n + 1).min(MAX).div_ceil(2).max(2) as f32;
        let (w, h) = ((area.width() - 8.0) / 2.0, ((area.height() + 8.0) / rows - 8.0).clamp(66.0, 116.0));
        let tile = |i: usize| Rect::from_min_size(area.min + vec2((w + 8.0) * (i % 2) as f32, (h + 8.0) * (i / 2) as f32), vec2(w, h));
        for i in 0..n {
            let x = &self.voice.s.sounds[i];
            let (name, id, takes, a) = (x.name.clone(), x.id.clone(), x.takes.len(), about(x.kind));
            let ch = pad_channel(&s, x).map(|c| (c.id.clone(), if matches!(c, Cow::Owned(_)) { "Built-in sound".into() } else { c.name.clone() }, c.root));
            let (q, color) = (tile(i), hex(a.color));
            let lit = self.voice.flash[i].map_or(0.0, |f| (1.0 - f.elapsed().as_secs_f32() / 0.28).max(0.0));
            let training = self.voice.training == Some(i);
            let resp = ui.interact(q, ui.scope_id().with(("pad", i)), Sense::click());
            let resp = resp.on_hover_text(format!("{}\nClick to hear it. Right-click for more.", a.hint));
            let k = if on { 1.0 } else { 0.45 };
            let p = ui.painter();
            if lit > 0.0 { glow(p, q, 11, alpha(color, 0.6 + lit)); }
            shade(p, q, 11, mix(t.raise1, color, 0.16 * k), mix(t.sink1, color, 0.05));
            if lit > 0.0 || resp.hovered() { p.rect_filled(q, 11, alpha(color, lit * 0.45 + if resp.hovered() { 0.06 } else { 0.0 })); }
            p.rect_stroke(q, 11, Stroke::new(if training { 2.0 } else { 1.0 }, alpha(color, if training || lit > 0.0 { 1.0 } else { 0.5 * k })), StrokeKind::Inside);
            // the picture, which jumps when the sound is heard
            let side = (h - 44.0).clamp(30.0, 50.0);
            let ic = Rect::from_min_size(q.min + vec2(9.0, 8.0), Vec2::splat(side));
            shade(p, ic, 9, alpha(color, 0.34 * k), alpha(color, 0.12 * k));
            p.rect_stroke(ic, 9, Stroke::new(1.0, alpha(color, 0.45 * k)), StrokeKind::Inside);
            icon(p, ic.center(), if lit > 0.5 { side * 0.76 } else { side * 0.64 }, a.icon, if lit > 0.4 { Color32::WHITE } else { alpha(mix(color, Color32::WHITE, 0.25), k) });
            let tx = Rect::from_min_max(pos2(ic.right() + 9.0, ic.top()), pos2(q.right() - 8.0, ic.bottom()));
            put_in(p, Rect::from_min_size(tx.min, vec2(tx.width(), side * 0.5 + 1.0)), Align::Min, &name, head(14.0), if on { mix(color, t.text, 0.3) } else { t.dim });
            let sub = if training { "make the sound…".into() } else if takes == 0 { a.hint.to_string() } else { format!("{takes} takes · {}", a.hint) };
            put_in(p, Rect::from_min_max(pos2(tx.left(), tx.center().y), tx.max), Align::Min, &sub, ui_font(11.0), t.muted);
            let heard = resp.is_pointer_button_down_on() || resp.clicked();
            if heard && ui.input(|i| i.pointer.primary_pressed()) && let Some((c, _, root)) = &ch && let Some(k) = self.place(c) {
                self.voice.flash[i] = Some(Instant::now());
                self.send(Cmd::On { ch: k, pitch: *root, vel: 105.0 }); self.send(Cmd::Off { ch: k, pitch: *root });
            }
            resp.context_menu(|ui| {
                if ui.button("Rename…").clicked() { act = Some((i, 0)); ui.close(); }
                if ui.add_enabled(takes > 0, Button::new("Forget my takes")).clicked() { act = Some((i, 1)); ui.close(); }
                if ui.button("Remove").clicked() { act = Some((i, 2)); ui.close(); }
            });
            // training: ten dots that fill up
            let y = q.bottom() - 32.0;
            let tr = Rect::from_min_size(pos2(q.left() + 9.0, y), vec2(74.0, 24.0));
            if training {
                let x = ui.interact(Rect::from_min_max(tr.min, pos2(q.right() - 9.0, tr.bottom())), ui.scope_id().with(("tr", i)), Sense::click()).on_hover_text("Click to stop");
                raised(ui.painter(), x.rect, 6, x.hovered());
                let step = (x.rect.width() - 20.0) / (TRAIN - 1) as f32;
                for k in 0..TRAIN { ui.painter().circle_filled(pos2(x.rect.left() + 10.0 + step * k as f32, x.rect.center().y), 4.0, if k < self.voice.count { color } else { t.sink1 }); }
                if x.clicked() { act = Some((i, 4)); }
            } else {
                if btn(ui, tr, ("train", i), if takes == 0 { "Train" } else { "Train more" }, false).on_hover_text(format!("Make the sound {TRAIN} times, a moment apart, soft and loud")).clicked() { act = Some((i, 3)); }
                self.sound_pick(ui, Rect::from_min_max(pos2(tr.right() + 6.0, y), pos2(q.right() - 9.0, tr.bottom())), Some(&id), ch.as_ref().map_or("Plays nothing", |c| &c.1));
            }
        }
        if n < MAX {
            let x = ui.interact(tile(n), ui.scope_id().with("add"), Sense::click()).on_hover_text("Add a sound");
            let (q, c) = (x.rect, if x.hovered() { t.text } else { t.dim });
            let p = ui.painter();
            if x.hovered() { p.rect_filled(q, 11, alpha(t.raise1, 0.5)); }
            let k = q.shrink(1.0);
            p.extend(Shape::dashed_line(&[k.left_top(), k.right_top(), k.right_bottom(), k.left_bottom(), k.left_top()], Stroke::new(1.0, alpha(c, 0.6)), 6.0, 5.0));
            icon(p, q.center() - vec2(0.0, 9.0), 20.0, "plus", c);
            put(p, q.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "Add a sound", ui_font(12.0), c);
            Popup::menu(&x).show(|ui| for a in &KINDS { if ui.button(a.name).on_hover_text(a.hint).clicked() {
                let id = musico_core::model::uid();
                let same = self.voice.s.sounds.iter().filter(|s| s.kind == a.kind).count();
                self.voice.s.sounds.push(Sound { id, kind: a.kind, name: if same > 0 { format!("{} {}", a.name, same + 1) } else { a.name.into() }, takes: vec![] });
                act = Some((n, 5)); ui.close();
            } });
        }
        // how it listens
        let f = Rect::from_min_max(pos2(r.left(), r.bottom() - 25.0), r.max);
        put(ui.painter(), pos2(f.left(), f.center().y), Align2::LEFT_CENTER, "Answers", ui_font(12.0), t.muted);
        let q = Rect::from_min_size(pos2(f.left() + 58.0, f.top()), vec2(150.0, 25.0));
        let now = SPEEDS.iter().find(|s| s.1 == self.voice.s.ms).unwrap_or(&SPEEDS[1]).0;
        if let Some(i) = pick(ui, q, "ms", now, || SPEEDS.iter().map(|s| s.0.to_string()).collect()) { self.voice.s.ms = SPEEDS[i].1; self.voice.relearn(); }
        let mut both = self.voice.s.both;
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(q.right() + 14.0, f.top()), f.max)).layout(Layout::left_to_right(Align::Center)));
        if u.checkbox(&mut both, "Two at once").on_hover_text("A kick and a hat made together play both").changed() { self.voice.s.both = both; }

        if let Some((i, what)) = act {
            match what {
                0 => { let n = self.voice.s.sounds[i].name.clone(); let id = self.voice.s.sounds[i].id.clone(); self.ask = Some(Ask::Name("Name of this sound".into(), n, Box::new(move |a, s| { if let Some(x) = a.voice.s.sounds.iter_mut().find(|x| x.id == id) { x.name = s; } if let Err(e) = a.voice.save() { a.fail(e); } }))); }
                1 => self.voice.s.sounds[i].takes.clear(),
                2 => { self.voice.s.sounds.remove(i); self.voice.training = None; self.voice.flash = [None; MAX]; }
                3 => { self.voice_on(true); self.voice.training = Some(i); self.voice.count = 0; }
                4 => self.voice.training = None,
                _ => {}
            }
            if what != 0 && what != 3 { self.voice.relearn(); if let Err(e) = self.voice.save() { self.fail(e); } }
        }
    }
    /// The channel a sound (or the melody) plays. Sounds and instruments can be dropped here.
    fn sound_pick(&mut self, ui: &mut Ui, r: Rect, pad: Option<&str>, now: &str) {
        let s = self.song();
        let list: Vec<&Channel> = s.channels.iter().filter(|c| c.kind != "audio").collect();
        let first: &[&str] = if pad.is_some() { &["Automatic", "Plays nothing"] } else { &["Automatic: the selected instrument"] };
        if let Some(i) = pick(ui, r, ("to", pad), now, || first.iter().map(|f| f.to_string()).chain(list.iter().map(|c| c.name.clone())).collect()) { self.assign(pad, if i == 0 { None } else if i < first.len() { Some(Value::Null) } else { Some(list[i - first.len()].id.clone().into()) }); }
        let x = ui.interact(r, ui.scope_id().with(("drop", pad)), Sense::hover());
        if x.dnd_hover_payload::<Drag>().is_some() { ui.painter().rect_stroke(r, 6, Stroke::new(1.5, th().accent), StrokeKind::Inside); }
        if let Some(d) = x.dnd_release_payload::<Drag>() {
            let id = match &*d {
                Drag::Sound(src) => { let n = sound_name(src); Some(self.edit(|d| d.add_channel(&n, NewChannel::Sampler(src)))) }
                Drag::Inst(k, p) => { self.add_inst(k, p); self.wins.open(&self.ctx.clone(), Win::Voice); Some(self.ch.clone()) }
                _ => None,
            };
            if let Some(id) = id { self.assign(pad, Some(id.into())); }
        }
    }

    /// Singing: the ring of notes, the voice over it, and how it is followed.
    fn voice_melody(&mut self, ui: &mut Ui, r: Rect) {
        let t = th();
        sunken(ui.painter(), r, 12);
        let r = r.shrink(13.0);
        let mut on = self.voice.s.pitch;
        if led(ui, pos2(r.left() + 7.0, r.top() + 10.0), 5.5, "pitch", on, t.accent, "Your singing, humming and whistling play notes").clicked() || ui.interact(Rect::from_min_size(pos2(r.left() + 18.0, r.top()), vec2(64.0, 20.0)), ui.scope_id().with("pitch name"), Sense::click()).on_hover_text("Your singing, humming and whistling play notes").clicked() { on = !on; self.voice.s.pitch = on; }
        put(ui.painter(), pos2(r.left() + 22.0, r.top() + 10.0), Align2::LEFT_CENTER, "Singing", head(14.0), if on { t.text } else { t.dim });
        let s = self.song();
        let own = choice(&s).and_then(|v| v.get("ch")).and_then(Value::as_str).and_then(|id| s.channel(id));
        let now = match (own, melody_channel(&s, &self.ch)) { (Some(c), _) => c.name.clone(), (_, Cow::Borrowed(c)) => format!("{} (automatic)", c.name), (_, Cow::Owned(c)) => format!("{} (built in)", c.name) };
        self.sound_pick(ui, Rect::from_min_max(pos2(r.left() + 92.0, r.top() - 2.0), pos2(r.right(), r.top() + 23.0)), None, &now);

        let bar = if self.voice.on && on { self.voice.bars[1] } else { [0.0; 2] };
        if let Some(v) = sense(ui, Rect::from_min_size(pos2(r.left(), r.top() + 26.0), vec2(r.width(), 44.0)), "gate", self.voice.s.gate, 0.5, bar, t.accent, "Higher hears a softer voice; lower ignores the room. It does not touch the mouth sounds.") { self.voice.s.gate = v; }

        let foot = 166.0;
        let area = Rect::from_min_max(pos2(r.left(), r.top() + 78.0), pos2(r.right(), r.bottom() - foot));
        let (c, rad) = (area.center(), (area.height().min(area.width()) / 2.0 - 4.0).max(40.0));
        let (a, _) = self.voice.scales();
        let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(rad * 2.0)), ui.scope_id().with("ring"), Sense::click()).on_hover_text("Click a note to leave it out, or to bring it back");
        let sung = self.voice.note.map(|n| n.rem_euclid(12) as usize);
        let p = ui.painter();
        for i in 0..12 {
            let mid = (i as f32 / 12.0 - 0.25) * std::f32::consts::TAU;
            let half = std::f32::consts::TAU / 24.0 - 0.025;
            let pt = |ang: f32, k: f32| c + vec2(ang.cos(), ang.sin()) * rad * k;
            let mut v: Vec<Pos2> = vec![];
            for k in 0..=6 { v.push(pt(mid - half + half * 2.0 * k as f32 / 6.0, 1.0)); }
            for k in (0..=6).rev() { v.push(pt(mid - half + half * 2.0 * k as f32 / 6.0, 0.7)); }
            let lit = sung == Some(i);
            let fill = if lit { t.accent } else if a[i] { mix(t.raise1, t.accent, 0.12) } else { t.sink1 };
            // two halves, so that the shape stays convex
            for k in 0..6 { p.add(Shape::convex_polygon(vec![v[k], v[k + 1], v[12 - k], v[13 - k]], fill, Stroke::new(0.7, fill))); }
            put(p, pt(mid, 0.85), Align2::CENTER_CENTER, NOTES[i], bold((rad * 0.105).clamp(10.0, 15.0)), if lit { t.ink } else if a[i] { t.text } else { t.dim });
        }
        // how far from the middle of the note it is
        let cents = self.voice.raw.map(|m| (m - m.round()) * 100.0);
        if let Some(c0) = cents {
            let ink = if c0.abs() < 15.0 { t.pulse } else { t.amber };
            let at = |k: f32| { let g = -std::f32::consts::FRAC_PI_2 + c0 / 50.0 * std::f32::consts::PI * 0.4 * k; c + vec2(g.cos(), g.sin()) * rad * 0.46 };
            p.line((0..=12).map(|k| at(k as f32 / 12.0)).collect(), Stroke::new(4.0, ink));
            p.circle_filled(at(1.0), 3.5, ink);
            put(p, c + vec2(0.0, rad * 0.07), Align2::CENTER_CENTER, &format!("{:+.0}¢", c0.round() + 0.0), mono((rad * 0.085).clamp(10.0, 13.0)), ink);
        }
        // where the voice is exactly
        if let Some(m) = self.voice.raw {
            let ang = (m / 12.0 - 0.25).rem_euclid(1.0) * std::f32::consts::TAU;
            let d = vec2(ang.cos(), ang.sin());
            p.line_segment([c + d * rad * 0.52, c + d * rad * 0.68], Stroke::new(3.0, t.pulse));
        }
        put(p, c - vec2(0.0, rad * 0.17), Align2::CENTER_CENTER, &self.voice.note.map_or("—".into(), |n| format!("{}{}", NOTES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)), bold((rad * 0.3).clamp(18.0, 44.0)), if self.voice.note.is_some() { t.accent } else { t.dim });
        // the last seconds of the voice, as a line
        let g = Rect::from_center_size(c + vec2(0.0, rad * 0.32), vec2(rad * 0.8, rad * 0.3));
        let seen: Vec<f32> = self.voice.trail.iter().filter_map(|x| *x).collect();
        if let (Some(lo), Some(hi)) = (seen.iter().copied().reduce(f32::min), seen.iter().copied().reduce(f32::max)) {
            let (mid, span) = ((lo + hi) / 2.0, (hi - lo).max(5.0));
            let mut run: Vec<Pos2> = vec![];
            for (i, m) in self.voice.trail.iter().rev().enumerate() {
                match m { Some(m) => run.push(pos2(g.right() - g.width() * i as f32 / TRAIL as f32, g.center().y - (m - mid) / span * g.height()).max(g.min)), None => if run.len() > 1 { p.line(std::mem::take(&mut run), Stroke::new(1.6, t.pulse)); } else { run.clear(); } }
            }
            if run.len() > 1 { p.line(run, Stroke::new(1.6, t.pulse)); }
        }
        if resp.clicked() && let Some(q) = resp.interact_pointer_pos() {
            let d = q - c;
            if (0.62..1.05).contains(&(d.length() / rad)) { let i = ((d.angle() / std::f32::consts::TAU + 0.25) * 12.0).round().rem_euclid(12.0) as usize; self.voice.toggle(i); }
        }

        // key, scale, chords
        let y = r.bottom() - foot + 8.0;
        let w = (r.width() - 12.0) / 3.0;
        let cell = |i: usize| Rect::from_min_size(pos2(r.left() + (w + 6.0) * i as f32, y + 15.0), vec2(w, 25.0));
        for (i, n) in ["Key", "Scale", "Plays"].into_iter().enumerate() { put(ui.painter(), pos2(cell(i).left() + 2.0, y + 5.0), Align2::LEFT_CENTER, n, ui_font(11.0), t.muted); }
        let auto = match self.voice.heard_key() { Some((k, m)) => format!("Auto: {}{}", NOTES[k], if m { "m" } else { "" }), None => "Auto".into() };
        if let Some(i) = pick(ui, cell(0), "key", &self.voice.s.root.map_or(auto.clone(), |k| NOTES[k % 12].into()), || std::iter::once(auto.clone()).chain(NOTES.iter().map(|n| n.to_string())).collect()) { self.voice.s.root = i.checked_sub(1); self.voice.hist = [0.0; 12]; }
        let sc = SCALES.iter().find(|x| x.0 == self.voice.s.scale).unwrap_or(&SCALES[0]);
        if let Some(i) = pick(ui, cell(1), "scale", if self.voice.s.off.contains(&true) { "My notes" } else { sc.1 }, || SCALES.iter().map(|x| x.1.to_string()).collect()) { self.voice.s.scale = SCALES[i].0.into(); self.voice.s.off = [false; 12]; }
        if let Some(i) = pick(ui, cell(2), "chord", CHORDS[self.voice.s.chord.min(4)].0, || CHORDS.iter().map(|x| x.0.to_string()).collect()) { self.voice.s.chord = i; }
        // how it is followed and written down
        let y = y + 46.0;
        let mut ai = self.voice.s.ai;
        const AI: &str = "A small pitch model (SwiftF0) listens along and keeps notes in the right octave. It runs on this computer, with no internet.";
        let q = cell(0).with_min_y(y).with_max_y(y + 25.0);
        if led(ui, pos2(q.left() + 7.0, q.center().y), 5.0, "ai", ai, t.pulse, AI).clicked() || ui.interact(q.with_min_x(q.left() + 16.0), ui.scope_id().with("ai name"), Sense::click()).on_hover_text(AI).clicked() { ai = !ai; self.voice.s.ai = ai; }
        put_in(ui.painter(), q.with_min_x(q.left() + 19.0), Align::Min, "AI note check", ui_font(12.0), if ai { t.text } else { t.dim });
        if btn(ui, cell(1).with_min_y(y).with_max_y(y + 25.0), "learn", "Use the notes I sang", false).on_hover_text("Keeps only the notes you sang in the last while").clicked() {
            let sum: f32 = self.voice.hist.iter().sum();
            if sum < 0.5 { self.say("Sing or hum your melody first, then press this."); } else { let a = self.voice.hist.map(|h| h / sum > 0.04); self.voice.only(a); self.voice.hist = [0.0; 12]; }
        }
        let g = cell(2).with_min_y(y).with_max_y(y + 25.0);
        if let Some(i) = pick(ui, g, "grid", GRIDS.iter().find(|x| x.1 == self.voice.s.grid).unwrap_or(&GRIDS[0]).0, || GRIDS.iter().map(|x| x.0.to_string()).collect()) { self.voice.s.grid = GRIDS[i].1; }
        ui.interact(g, ui.scope_id().with("grid tip"), Sense::hover()).on_hover_text("Where the notes you record land");
        let y = y + 38.0;
        let k = |i: usize| Rect::from_min_size(pos2(r.left() + 70.0 * i as f32, y), vec2(66.0, 74.0));
        if let Some(v) = labelled(ui, k(0), "steady", f64::from(self.voice.s.steady), &Range::new(0.0, 1.0, 0.5), "Steadiness", t.accent) { self.voice.s.steady = v as f32; }
        let mut o = Range::new(-3.0, 3.0, 0.0).both();
        o.step = Some(1.0);
        if let Some(v) = labelled(ui, k(1), "oct", f64::from(self.voice.s.octave), &o, "Octave", t.accent) { self.voice.s.octave = v as i32; }
        self.voice_keys(ui, Rect::from_min_max(pos2(k(1).right() + 10.0, y + 4.0), pos2(r.right(), r.bottom())));
    }
    /// Two octaves of keys: what the voice plays now is lit, and they can be played.
    fn voice_keys(&mut self, ui: &mut Ui, r: Rect) {
        let t = th();
        let base = self.voice.note.map_or(48 + 12 * self.voice.s.octave, |n| (n - 5).div_euclid(12) * 12).clamp(12, 96);
        let lit: Vec<i32> = self.voice.note.map_or(vec![], |n| { let (v, k) = chord(n, &self.voice.scales().1, CHORDS[self.voice.s.chord.min(4)].1); v[..k].to_vec() });
        let resp = ui.interact(r, ui.scope_id().with("keys"), Sense::click()).on_hover_text("Click to hear the instrument. Right-click a key to take its note out of your scale, or to put it back. Dark keys are not in it.");
        let (a, _) = self.voice.scales();
        let of = |n: i32| a[n.rem_euclid(12) as usize];
        let w = r.width() / 15.0;
        const WHITE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
        let white = |i: usize| base + (i / 7) as i32 * 12 + WHITE[i % 7];
        let black = |i: usize| (![2, 6].contains(&(i % 7)) && i < 14).then(|| (white(i) + 1, Rect::from_min_size(pos2(r.left() + w * (i + 1) as f32 - w * 0.3, r.top()), vec2(w * 0.6, r.height() * 0.6))));
        let p = ui.painter();
        for i in 0..15 {
            let q = Rect::from_min_size(pos2(r.left() + w * i as f32, r.top()), vec2(w - 1.0, r.height()));
            let on = lit.contains(&white(i));
            p.rect_filled(q, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, if on { t.accent } else if of(white(i)) { hex("#E4E6EA") } else { hex("#7B7F88") });
            if i % 7 == 0 { put(p, pos2(q.center().x, q.bottom() - 7.0), Align2::CENTER_CENTER, &format!("C{}", white(i).div_euclid(12) - 1), bold(8.5), if on { t.ink } else { hex("#4B4F58") }); }
        }
        for (n, q) in (0..15).filter_map(black) { p.rect_filled(q, CornerRadius { nw: 0, ne: 0, sw: 2, se: 2 }, if lit.contains(&n) { t.accent } else { hex("#1B1D22") }); if !of(n) && !lit.contains(&n) { p.circle_filled(pos2(q.center().x, q.bottom() - 7.0), 2.0, hex("#7B7F88")); } }
        let under = |at: Pos2| (0..15).filter_map(black).find(|x| x.1.contains(at)).map_or_else(|| white((((at.x - r.left()) / w) as usize).min(14)), |x| x.0);
        if resp.secondary_clicked() && let Some(at) = resp.interact_pointer_pos() { self.voice.toggle(under(at).rem_euclid(12) as usize); }
        if (resp.is_pointer_button_down_on() || resp.clicked()) && ui.input(|i| i.pointer.primary_pressed()) && let Some(at) = resp.interact_pointer_pos() {
            let n = under(at);
            let s = self.song();
            if let Some(k) = self.place(&melody_channel(&s, &self.ch).id) { self.send(Cmd::On { ch: k, pitch: n, vel: 100.0 }); self.send(Cmd::Off { ch: k, pitch: n }); }
        }
    }
}
/// The round trip in ms, from how late each clap came in. The first one only finds the beat.
fn trip(heard: &[Option<f32>]) -> Result<f64, String> {
    let mut v: Vec<f32> = heard.iter().skip(1).filter_map(|x| *x).collect();
    if v.len() < 4 { return Err(format!("Only {} of the claps were heard. Look at the level of the microphone, and clap a little louder.", v.len())); }
    v.sort_by(f32::total_cmp);
    if v[v.len() - 1] - v[0] > 0.12 { return Err("The claps were too uneven to tell. Try again, as steadily as you can.".into()); }
    Ok((f64::from(v[v.len() / 2]) * 1000.0).round().max(0.0))
}
/// A round button with an icon.
fn pill(ui: &mut Ui, r: Rect, id: &str, ic: &str, label: &str, on: bool, color: Color32) -> Response {
    let t = th();
    let x = ui.interact(r, ui.scope_id().with(("pill", id)), Sense::click());
    let p = ui.painter();
    let rad = (r.height() / 2.0) as u8;
    if on { glow(p, r, rad, color); shade(p, r, rad, mix(color, Color32::WHITE, 0.14), color); } else { raised(p, r, rad, x.hovered()); }
    let ink = if on { t.ink } else { t.text };
    icon(p, pos2(r.left() + 18.0, r.center().y), 14.0, ic, if on || ic != "rec" { ink } else { color });
    put_in(p, Rect::from_min_max(pos2(r.left() + 30.0, r.top()), pos2(r.right() - 8.0, r.bottom())), Align::Min, label, bold(12.0), ink);
    x
}
/// How easily the microphone sets something off: a slider, and under it how loud it is now with the line it has to pass.
fn sense(ui: &mut Ui, r: Rect, id: &str, v: f32, def: f32, [now, need]: [f32; 2], color: Color32, hint: &str) -> Option<f32> {
    let t = th();
    put(ui.painter(), pos2(r.left(), r.top() + 9.0), Align2::LEFT_CENTER, "Mic sensitivity", ui_font(12.0), t.muted);
    let tr = Rect::from_min_max(pos2(r.left() + 104.0, r.top()), pos2(r.right() - 42.0, r.top() + 18.0));
    let x = ui.interact(tr.expand2(vec2(7.0, 3.0)), ui.scope_id().with(("sense", id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal).on_hover_text(hint);
    let mut new = None;
    if x.double_clicked() { new = Some(def); } else if (x.dragged() || x.clicked()) && let Some(p) = x.interact_pointer_pos() { new = Some(((p.x - tr.left()) / tr.width()).clamp(0.0, 1.0)); }
    let v = new.unwrap_or(v);
    let p = ui.painter();
    let (y, at) = (tr.center().y, tr.left() + tr.width() * v);
    p.rect_filled(Rect::from_min_max(pos2(tr.left(), y - 2.5), pos2(tr.right(), y + 2.5)), 2, t.sink1);
    p.rect_filled(Rect::from_min_max(pos2(tr.left(), y - 2.5), pos2(at, y + 2.5)), 2, color);
    p.circle_filled(pos2(at, y + 1.0), 8.0, Color32::from_black_alpha(90));
    p.circle_filled(pos2(at, y), 7.5, mix(color, Color32::WHITE, if x.hovered() || x.dragged() { 0.35 } else { 0.12 }));
    p.circle_filled(pos2(at, y), 2.5, t.sink1);
    put(p, pos2(r.right(), y), Align2::RIGHT_CENTER, &format!("{:.0}%", v * 100.0), mono(11.0), t.text);
    let m = Rect::from_min_max(pos2(r.left(), r.top() + 28.0), pos2(r.right(), r.top() + 36.0));
    let k = |v: f32| ((20.0 * v.max(1e-5).log10() + 66.0) / 66.0).clamp(0.0, 1.0);
    p.rect_filled(m, 4, t.meter);
    if now > 1e-4 { p.rect_filled(Rect::from_min_size(m.min, vec2(m.width() * k(now), m.height())), 4, if now >= need { color } else { alpha(t.muted, 0.5) }); }
    if need > 0.0 { let x = m.left() + m.width() * k(need); p.vline(x, m.top() - 3.0..=m.bottom() + 3.0, Stroke::new(2.0, t.text)); }
    ui.interact(m.expand(4.0), ui.scope_id().with(("bar", id)), Sense::hover()).on_hover_text("What the microphone hears now. It works when it passes the white line.");
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use musico_core::{engine::Engine, plan::Planner, sample::Bank};

    #[test]
    fn the_round_trip_is_the_middle_clap() {
        let some = |v: &[f32]| v.iter().map(|x| (*x >= 0.0).then_some(*x)).collect::<Vec<_>>();
        assert_eq!(trip(&some(&[0.4, 0.05, 0.052, 0.06, -1.0, 0.048, 0.051])), Ok(51.0));
        assert!(trip(&some(&[0.05, 0.05, 0.05, 0.05, -1.0])).is_err());
        assert!(trip(&some(&[0.05, 0.05, 0.3, 0.05, 0.05])).is_err());
    }
    /// A song with nothing in its rack: every mouth sound and the singing still play something, until told not to.
    #[test]
    fn an_empty_song_can_be_heard() {
        let (bank, mut s) = (Bank::new(), Song::new("Empty", 120.0));
        assert!(s.channels.is_empty() && s.patterns.len() == 1 && s.patterns[0].data.is_empty() && s.playlist.clips.is_empty());
        let mut own = vec![own_melody()];
        for a in &KINDS {
            let x = Sound { id: a.name.into(), kind: a.kind, name: a.name.into(), takes: vec![] };
            let Some(Cow::Owned(c)) = pad_channel(&s, &x) else { panic!("{} plays nothing", a.name) };
            own.push(c);
        }
        assert_eq!(melody_channel(&s, "").id, own[0].id);
        let mut all = s.clone();
        all.channels.extend(own.iter().cloned());
        for (i, c) in own.iter().enumerate() {
            let (mut e, mut r) = Engine::new(48000.0, Planner::new(48000.0).plan_wait(&all, &bank));
            assert!(r.send(Cmd::On { ch: i as u32, pitch: 60, vel: 100.0 }));
            let mut out = vec![0f32; 48000];
            e.fill(&mut out, 2);
            assert!(out.iter().any(|v| v.abs() > 0.02), "{} is silent", c.name);
        }
        // what is recorded puts the sound in the rack, once, and it is found there from then on
        let id = settle(&mut s, &own[1]);
        let kick = Sound { id: "Kick".into(), kind: Kind::Kick, name: "Kick".into(), takes: vec![] };
        assert_eq!(pad_channel(&s, &kick).unwrap().id, id);
        settle(&mut s, &own[0]);
        assert!(matches!(melody_channel(&s, &id), Cow::Borrowed(c) if c.name == "Organ"));
        assert_eq!(s.channels.len(), 2);
        s.extra.insert("voicelive".into(), serde_json::json!({"pads": {"Kick": null}}));
        assert!(pad_channel(&s, &kick).is_none());
    }
}

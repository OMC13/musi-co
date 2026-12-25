//! The song document. Same JSON as Musi-Co 0.2 to 0.7 (format 2), so songs open in both. Fields this version does not
//! know are kept as they are and written back.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 2;
pub const N_INSERTS: usize = 16;
pub const N_TRACKS: usize = 24;
pub const COLORS: [&str; 10] = [
    "#FF5A3C", "#2FD3B5", "#E8B04B", "#8C9BFF", "#C98BFF", "#5BC0F8", "#F27BB0", "#9BD36A", "#F2994A", "#56CCF2",
];

pub type Params = Map<String, Value>;

/// A short random id, like the ones Musi-Co has always written.
pub fn uid() -> String {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    format!("{:08x}", u32::from_le_bytes(b))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub format: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "d_bpm")]
    pub bpm: f64,
    #[serde(default = "d_sig")]
    pub sig: f64,
    #[serde(default)]
    pub version: u64,
    #[serde(default = "d_mode")]
    pub mode: String,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub patterns: Vec<Pattern>,
    #[serde(default)]
    pub mixer: Vec<Insert>,
    #[serde(default)]
    pub playlist: Playlist,
    #[serde(default)]
    pub current_pattern: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default = "d_vol")]
    pub vol: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default = "d_root")]
    pub root: i32,
    #[serde(default)]
    pub insert: Option<usize>,
    #[serde(default)]
    pub params: Params,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pattern {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars: Option<f64>,
    #[serde(default)]
    pub data: BTreeMap<String, Cell>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A step is off, on, or on with its own velocity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    On(bool),
    Vel(f64),
    Empty(()),
}
impl Step {
    pub const OFF: Step = Step::On(false);
    pub fn vel(self) -> Option<f32> {
        match self {
            Step::On(true) => Some(100.0),
            Step::Vel(v) if v > 0.0 => Some(v as f32),
            _ => None,
        }
    }
    pub fn is_on(self) -> bool {
        self.vel().is_some()
    }
}

/// Start `s` and length `d` in beats, pitch `p` (MIDI), velocity `v`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub s: f64,
    pub d: f64,
    pub p: i32,
    #[serde(default = "d_vel")]
    pub v: f32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Insert {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub vol_db: f32,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub fx: Vec<Fx>,
    #[serde(default)]
    pub route: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub armed: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fx {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(default = "d_mix")]
    pub mix: f32,
    #[serde(default)]
    pub params: Params,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Playlist {
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub clips: Vec<Clip>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mute: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    #[serde(default)]
    pub track: usize,
    pub kind: String,
    #[serde(rename = "ref")]
    pub target: String,
    pub start: f64,
    pub len: f64,
    /// Beats for a pattern clip, seconds for an audio clip.
    #[serde(default)]
    pub off: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur_sec: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn d_bpm() -> f64 { 130.0 }
fn d_sig() -> f64 { 4.0 }
fn d_mode() -> String { "pat".into() }
fn d_vol() -> f32 { 0.78 }
fn d_root() -> i32 { 60 }
fn d_vel() -> f32 { 100.0 }
fn d_true() -> bool { true }
fn d_mix() -> f32 { 1.0 }

pub fn color_at(i: usize) -> String {
    COLORS[i % COLORS.len()].to_string()
}

impl Insert {
    pub fn new(i: usize) -> Self {
        Insert { id: uid(), name: if i == 0 { "Master".into() } else { format!("Insert {i}") }, route: Some(0), ..Default::default() }
    }
}

impl Fx {
    /// What the person calls it: a plugin's own name, or its label in Musi-Co.
    pub fn label(&self) -> &str {
        if self.kind == "vst" { return self.extra.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("VST3 plugin"); }
        crate::defs::effect(&self.kind).map_or("Unknown effect", |u| &u.label)
    }
    pub fn plugin(path: &str, name: &str) -> Self {
        let mut f = Fx::new("vst");
        f.extra = plugin(path, name);
        f.extra.insert("name".into(), name.into());
        f
    }
    pub fn new(kind: &str) -> Self {
        Fx { id: uid(), kind: kind.into(), enabled: true, mix: 1.0, params: Map::new(), extra: Map::new() }
    }
}

/// How a song names a plugin, in a channel or an effect.
pub fn plugin(path: &str, name: &str) -> Map<String, Value> { [("path", path.into()), ("plugin_name", name.into()), ("state", Value::Null)].map(|(k, v): (&str, Value)| (k.to_string(), v)).into_iter().collect() }

/// What a new channel is made of.
pub enum NewChannel<'a> {
    Sampler(&'a str),
    Synth(&'a str, &'a str),
    Audio(&'a str),
    /// A plugin: its file and its name in there.
    Plugin(&'a str, &'a str),
}

impl Song {
    /// A new song: nothing in the rack, and one empty pattern.
    pub fn new(name: &str, bpm: f64) -> Song {
        let mut d = Song {
            format: FORMAT,
            id: String::new(),
            name: name.into(),
            bpm,
            sig: 4.0,
            version: 0,
            mode: "pat".into(),
            channels: vec![],
            patterns: vec![],
            mixer: (0..=N_INSERTS).map(Insert::new).collect(),
            playlist: Playlist {
                tracks: (1..=N_TRACKS).map(|i| Track { id: uid(), name: format!("Track {i}"), ..Default::default() }).collect(),
                ..Default::default()
            },
            current_pattern: String::new(),
            extra: Map::new(),
        };
        d.current_pattern = d.add_pattern(None);
        d
    }
    /// A song with a drum kit and four beats, for the tests.
    pub fn starter(name: &str, bpm: f64) -> Song {
        let mut d = Song::new(name, bpm);
        d.patterns.clear();
        let mut ids = BTreeMap::new();
        for (n, s) in [("Kick", "Kick"), ("Clap", "Clap"), ("Hat", "Hat"), ("Snare", "Snare"), ("Open Hat", "Hat Open")] {
            ids.insert(n, d.add_channel(n, NewChannel::Sampler(&format!("pack:Musi Trap/{s}.wav"))));
        }
        let beats: [(&str, &[(&str, &str)]); 4] = [
            ("Beat 1 · Basic", &[("Kick", "x.......x......."), ("Snare", "....x.......x..."), ("Hat", "x.x.x.x.x.x.x.x.")]),
            ("Beat 2 · Trap", &[("Kick", "x......x..x....."), ("Clap", "....x.......x..."), ("Hat", "xxxxxxxxxxxxxxxx"), ("Open Hat", "..............x.")]),
            ("Beat 3 · Boom Bap", &[("Kick", "x......x.x......"), ("Snare", "....x.......x..."), ("Hat", "x.x.x.x.x.x.x.x."), ("Open Hat", "...............x")]),
            ("Beat 4 · House", &[("Kick", "x...x...x...x..."), ("Clap", "....x.......x..."), ("Hat", "..x...x...x...x."), ("Open Hat", "..x...x...x...x.")]),
        ];
        for (name, rows) in beats {
            let id = d.add_pattern(Some(name));
            let p = d.pattern_mut(&id).unwrap();
            for (ch, row) in rows {
                p.data.insert(ids[ch].clone(), Cell { steps: steps_from(row), ..Default::default() });
            }
        }
        d.current_pattern = d.patterns[0].id.clone();
        d
    }

    /// Repairs what a damaged or hand-edited file could miss, so the rest of the app can rely on it.
    pub fn normalize(&mut self) {
        if !(self.bpm.is_finite() && self.bpm >= 10.0) { self.bpm = 130.0; }
        self.bpm = self.bpm.min(999.0);
        if !(self.sig.is_finite() && self.sig >= 1.0) { self.sig = 4.0; }
        if self.mixer.is_empty() { self.mixer.push(Insert::new(0)); }
        if self.patterns.is_empty() { self.add_pattern(None); }
        if self.pattern(&self.current_pattern).is_none() { self.current_pattern = self.patterns[0].id.clone(); }
        let n = self.mixer.len();
        for (i, m) in self.mixer.iter_mut().enumerate() {
            if m.route.is_some_and(|r| r >= n || r == i) { m.route = Some(0); }
        }
        for c in &mut self.channels {
            if c.insert.is_some_and(|i| i >= n) { c.insert = Some(0); }
        }
        for p in &mut self.patterns {
            for c in p.data.values_mut() {
                c.notes.retain(|n| n.s.is_finite() && n.d.is_finite() && n.s >= 0.0 && n.d > 0.0);
            }
        }
        self.playlist.clips.retain(|c| c.start.is_finite() && c.len.is_finite() && c.off.is_finite() && c.len > 0.0 && c.start >= 0.0);
        let need = self.playlist.clips.iter().map(|c| c.track.min(511) + 1).max().unwrap_or(0).max(1);
        while self.playlist.tracks.len() < need { self.add_track(); }
    }

    pub fn add_track(&mut self) -> usize {
        let i = self.playlist.tracks.len();
        self.playlist.tracks.push(Track { id: uid(), name: format!("Track {}", i + 1), ..Default::default() });
        i
    }

    pub fn channel(&self, id: &str) -> Option<&Channel> { self.channels.iter().find(|c| c.id == id) }
    pub fn channel_mut(&mut self, id: &str) -> Option<&mut Channel> { self.channels.iter_mut().find(|c| c.id == id) }
    pub fn pattern(&self, id: &str) -> Option<&Pattern> { self.patterns.iter().find(|p| p.id == id) }
    pub fn pattern_mut(&mut self, id: &str) -> Option<&mut Pattern> { self.patterns.iter_mut().find(|p| p.id == id) }
    pub fn cur(&self) -> &Pattern { self.pattern(&self.current_pattern).unwrap_or(&self.patterns[0]) }
    pub fn cur_mut(&mut self) -> &mut Pattern {
        let i = self.patterns.iter().position(|p| p.id == self.current_pattern).unwrap_or(0);
        &mut self.patterns[i]
    }
    pub fn song_mode(&self) -> bool { self.mode == "song" }

    pub fn free_insert(&mut self) -> usize {
        for i in 1..self.mixer.len() {
            if !self.channels.iter().any(|c| c.insert == Some(i)) { return i; }
        }
        self.mixer.push(Insert::new(self.mixer.len()));
        self.mixer.len() - 1
    }

    pub fn add_channel(&mut self, name: &str, what: NewChannel) -> String {
        let ins = self.free_insert();
        let mut c = Channel {
            id: uid(), name: name.into(), color: color_at(self.channels.len()), vol: 0.78, root: 60, insert: Some(ins), ..Default::default()
        };
        match what {
            NewChannel::Sampler(s) => { c.kind = "sampler".into(); c.sample = Some(s.into()); }
            NewChannel::Synth(s, p) => { c.kind = "synth".into(); c.synth = Some(s.into()); c.preset = Some(p.into()); }
            NewChannel::Audio(f) => { c.kind = "audio".into(); c.file = Some(f.into()); }
            NewChannel::Plugin(path, n) => { c.kind = "vst".into(); c.extra = plugin(path, n); }
        }
        let m = &mut self.mixer[ins];
        if m.name.starts_with("Insert ") { m.name = name.chars().take(16).collect(); }
        let id = c.id.clone();
        self.channels.push(c);
        id
    }

    pub fn delete_channel(&mut self, id: &str) {
        self.channels.retain(|c| c.id != id);
        for p in &mut self.patterns { p.data.remove(id); }
        self.playlist.clips.retain(|c| !(c.kind == "audio" && c.target == id));
    }

    pub fn add_pattern(&mut self, name: Option<&str>) -> String {
        let n = self.patterns.len();
        let p = Pattern { id: uid(), name: name.map(str::to_string).unwrap_or_else(|| format!("Pattern {}", n + 1)), color: color_at(n), ..Default::default() };
        let id = p.id.clone();
        self.patterns.push(p);
        id
    }

    pub fn delete_pattern(&mut self, id: &str) {
        if self.patterns.len() < 2 { return; }
        self.patterns.retain(|p| p.id != id);
        self.playlist.clips.retain(|c| !(c.kind == "pattern" && c.target == id));
        if self.current_pattern == id { self.current_pattern = self.patterns[0].id.clone(); }
    }

    /// Length of a pattern in beats: whole bars, at least one.
    pub fn pattern_beats(&self, p: &Pattern) -> f64 {
        let mut end = 4f64.max(p.bars.unwrap_or(0.0) * self.sig);
        for c in p.data.values() {
            if let Some(i) = c.steps.iter().rposition(|s| s.is_on()) { end = end.max((i + 1) as f64 / 4.0); }
            for n in &c.notes { end = end.max(n.s + n.d); }
        }
        self.sig.max((end / self.sig - 1e-6).ceil() * self.sig)
    }

    pub fn song_beats(&self) -> f64 {
        let end = self.playlist.clips.iter().map(|c| c.start + c.len).fold(0.0, f64::max);
        self.sig.max((end / self.sig - 1e-6).ceil() * self.sig)
    }

    pub fn track_free_at(&mut self, start: f64, len: f64) -> usize {
        for i in 0..self.playlist.tracks.len() {
            if !self.playlist.clips.iter().any(|c| c.track == i && c.start < start + len - 1e-6 && start < c.start + c.len - 1e-6) { return i; }
        }
        self.add_track()
    }

    /// Puts an audio file in the playlist as a new channel and clip.
    pub fn add_audio(&mut self, file: &str, name: &str, start: f64, dur_sec: f64, insert: Option<usize>, track: Option<usize>) -> String {
        let ch = self.add_channel(name, NewChannel::Audio(file));
        if let Some(i) = insert.filter(|i| *i < self.mixer.len()) { self.channel_mut(&ch).unwrap().insert = Some(i); }
        let len = (dur_sec * self.bpm / 60.0).max(0.01);
        let track = track.unwrap_or_else(|| self.track_free_at(start, len));
        self.playlist.clips.push(Clip { id: uid(), track, kind: "audio".into(), target: ch.clone(), start, len, dur_sec: Some(dur_sec), ..Default::default() });
        ch
    }

    pub fn place_pattern(&mut self, id: &str, start: f64, track: usize) -> Option<String> {
        let len = self.pattern_beats(self.pattern(id)?);
        while track >= self.playlist.tracks.len() { self.add_track(); }
        let c = Clip { id: uid(), track, kind: "pattern".into(), target: id.into(), start, len, ..Default::default() };
        let cid = c.id.clone();
        self.playlist.clips.push(c);
        Some(cid)
    }
}

pub fn steps_from(s: &str) -> Vec<Step> {
    s.chars().filter(|c| !c.is_whitespace()).map(|c| Step::On(c != '.')).collect()
}

pub fn note_name(p: i32) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[p.rem_euclid(12) as usize], p.div_euclid(12))
}

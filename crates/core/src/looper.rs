//! The looper: five tracks that record, play and overdub against one clock, with a rhythm machine and effects on the way
//! in and on the tracks. The first loop sets the tempo, and the others are whole numbers of measures long.
use crate::fx::{Ctx, Proc};
use crate::model::Params;
use crate::plug::When;
use crate::voice::BLOCK;
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

pub const TRACKS: usize = 5;
/// Loops are kept in pieces of this many frames, so that recording never waits for memory.
const PIECE: usize = 1 << 14;
type Piece = [[f32; 2]; PIECE];
/// Five minutes a track.
const LONGEST: f32 = 300.0;

/// The rhythms: 16 steps a measure. Kick, snare, hat, open hat, rim, click.
type Rows = [&'static str; 6];
pub const RHYTHMS: [(&str, Rows); 15] = [
    ("Rock", ["x.......x.x.....", "....x.......x...", "x.x.x.x.x.x.x.x.", "", "", ""]),
    ("Pop", ["x...x...x...x...", "....x.......x...", "x.x.x.x.x.x.x.x.", "..............x.", "", ""]),
    ("Hip-hop", ["x......x..x.....", "....x.......x...", "x.x.x.x.x.x.x.xx", "", "", ""]),
    ("Boom bap", ["x.....x...x..x..", "....x.......x...", "x.x.x.x.x.x.x.x.", "", "", ""]),
    ("Trap", ["x.......x.....x.", "........x.......", "x.xxx.x.x.xxx.xx", "", "", ""]),
    ("House", ["x...x...x...x...", "....x.......x...", "x.x.x.x.x.x.x.x.", "..x...x...x...x.", "", ""]),
    ("Funk", ["x..x..x...x..x..", "....x..x.x..x...", "xxxxxxxxxxxxxxxx", "", "", ""]),
    ("Dembow", ["x...x...x...x...", "...x..x....x..x.", "x.x.x.x.x.x.x.x.", "", "", ""]),
    ("Drum & bass", ["x.........x.....", "....x.......x...", "x.x.x.x.x.x.x.x.", "", "", ""]),
    ("Maqsoum", ["x.......x.......", "..x...x.....x...", "", "", "x...x...x...x...", ""]),
    ("Saidi", ["x.....x.x.......", "..x.........x...", "", "", "....x.......x...", ""]),
    ("Malfuf", ["x.......x.......", "......x.......x.", "x.x.x.x.x.x.x.x.", "", "", ""]),
    ("Ayoub", ["x.....x.x.....x.", "....x.......x...", "", "", "", ""]),
    ("Shuffle", ["x.....x.x.....x.", "....x.......x...", "x..xx..xx..xx..x", "", "", ""]),
    ("Metronome", ["", "", "", "", "", "x...x...x...x..."]),
];
/// Kick from, to, length; snare tone, length, noise; hat length; open hat length.
pub const KITS: [(&str, [f32; 8]); 3] = [("Studio", [150.0, 48.0, 0.32, 190.0, 0.16, 0.7, 0.035, 0.22]), ("808", [120.0, 42.0, 0.7, 230.0, 0.2, 0.55, 0.03, 0.3]), ("Tight", [180.0, 60.0, 0.18, 260.0, 0.09, 0.8, 0.02, 0.12])];

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quant { Off, #[default] Measure, /** the start of the longest loop */ Loop }
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End { #[default] Now, Fade, /** at the end of the loop */ Loop }
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From { #[default] Mic, Mix, Song }

/// What is set for one track.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    /// Whole measures on the clock; otherwise any length, running by itself.
    pub sync: bool,
    pub reverse: bool, pub one_shot: bool, pub speed: f64,
    /// A new layer replaces what was there; otherwise it is added, and `keep` of the old stays.
    pub replace: bool, pub keep: f32,
    pub fade: bool, pub end: End, pub fade_in: f32, pub fade_out: f32,
    /// A fixed length to record, 0: until the button.
    pub measures: u32,
    /// Records the other tracks too, and the input.
    pub others: bool, pub input: bool,
    pub level: f32, pub pan: f32, pub fx: bool,
}
impl Default for Set { fn default() -> Set { Set { sync: true, reverse: false, one_shot: false, speed: 1.0, replace: false, keep: 1.0, fade: false, end: End::Now, fade_in: 1.0, fade_out: 1.0, measures: 0, others: false, input: true, level: 0.0, pan: 0.0, fx: true } } }

/// What is set for all of it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bpm: f64, pub beats: u32, pub quant: Quant,
    /// Plays after recording; otherwise goes on to overdub.
    pub then_play: bool, pub first_sets: bool, pub count_in: bool,
    pub from: From, pub monitor: bool,
    /// Decibels: in, out, rhythm.
    pub input: f32, pub out: f32, pub rhythm: f32,
    pub pattern: usize, pub kit: usize,
    /// Bars line up with the song's when it plays.
    pub follow: bool,
    /// The window is closed: nothing to do unless a loop runs.
    #[serde(skip)]
    pub asleep: bool,
    /// How many frames the voice comes later than what it was sung to.
    #[serde(skip)]
    pub late: usize,
}
impl Default for Config { fn default() -> Config { Config { bpm: 100.0, beats: 4, quant: Quant::Measure, then_play: false, first_sets: true, count_in: false, from: From::Mic, monitor: false, input: 0.0, out: 0.0, rhythm: -6.0, pattern: 0, kit: 0, follow: false, asleep: false, late: 0 } } }

/// The sound of one track.
#[derive(Default)]
pub struct Tape {
    pieces: Vec<Arc<Piece>>, pub len: usize,
    /// How many measures it is, and the measure it began on. None when it runs by itself.
    pub measures: u32, pub anchor: f64,
}
impl Tape {
    fn empty() -> Tape { Tape { pieces: Vec::with_capacity(4096), ..Default::default() } }
    pub fn new(x: &[[f32; 2]], measures: u32, anchor: f64) -> Tape {
        let mut t = Tape::empty();
        for c in x.chunks(PIECE) { let mut p = piece(); if let Some(p) = Arc::get_mut(&mut p) { p[..c.len()].copy_from_slice(c); } t.pieces.push(p); }
        (t.len, t.measures, t.anchor) = (x.len(), measures, anchor);
        t
    }
    pub fn frames(&self) -> Vec<[f32; 2]> { let mut v: Vec<[f32; 2]> = self.pieces.iter().flat_map(|p| p.iter().copied()).collect(); v.truncate(self.len); v }
    fn at(&self, k: usize) -> [f32; 2] { self.pieces.get(k / PIECE).map_or([0.0; 2], |p| p[k % PIECE]) }
    /// Between two frames, going round.
    fn read(&self, x: f64) -> [f32; 2] {
        let (i, f) = (x as usize, x.fract() as f32);
        let (a, b) = (self.at(i), self.at(if i + 1 >= self.len { 0 } else { i + 1 }));
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }
}
fn piece() -> Arc<Piece> { vec![[0f32; 2]; PIECE].into_boxed_slice().try_into().map(|b: Box<Piece>| Arc::from(b)).expect("the right size") }

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum State { #[default] Empty, Rec, Dub, Play, Stop }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wait { Rec, Play, Stop }

pub enum Do {
    Config(Config), Tempo(f64), Track(usize, Set),
    /// The big button: record, then play or overdub, then play.
    Main(usize), Stop(usize), Clear(usize), Undo(usize),
    /// Everything: on, off, or the other way.
    All(Option<bool>), Rhythm(Option<bool>), Wipe,
    /// A tape for a track, which plays at once if the last is true. What was there can come back with undo.
    Load(usize, Box<Tape>, bool),
    /// Asks for a track's tape; the empty one given carries it back.
    Get(usize, Box<Tape>),
    /// An effect in one of the four places on the input (0) or on the tracks (1).
    Fx { side: usize, slot: usize, proc: Option<Box<dyn Proc>> }, Knobs { side: usize, slot: usize, params: Box<Params> }, Press { side: usize, slot: usize, on: bool },
}
/// How things stand, some 30 times a second.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now { pub measure: f64, pub bpm: f64, pub running: bool, pub rhythm: bool, pub tracks: [TrackNow; TRACKS] }
#[derive(Clone, Copy, Debug, Default)]
pub struct TrackNow { pub state: State, pub pos: f32, pub len: usize, pub measures: u32, pub wait: Option<Wait>, pub ending: bool, pub undo: bool, pub redo: bool, pub peak: f32, /** seconds recorded so far */ pub rec: f32 }
pub enum Tell { Now(Box<Now>), Tempo(f64), Tape(usize, Box<Tape>) }
#[allow(dead_code)] // only to be thrown away
enum Old { Proc(Box<dyn Proc>), Params(Box<Params>), Tape(Box<Tape>) }

struct Track {
    st: State, set: Set, tape: Tape, other: Tape, /** 1: undo gives the other tape back, 2: redo does */ undo: u8, was_playing: [bool; 2],
    wait: Option<(Wait, f64)>, end_at: Option<f64>, tempo: bool, free: bool, count: usize, stopping: bool, stop_after: bool, stop_at_end: bool,
    tail: usize, wpos: usize, own: f64, last: usize, g: f32, to: f32, step: f32, off_after: bool, peak: f32, gains: [f32; 4],
}
impl Track { fn new() -> Track { Track { st: State::Empty, set: Set::default(), tape: Tape::empty(), other: Tape::empty(), undo: 0, was_playing: [false; 2], wait: None, end_at: None, tempo: false, free: false, count: 0, stopping: false, stop_after: false, stop_at_end: false, tail: 0, wpos: 0, own: 0.0, last: usize::MAX, g: 0.0, to: 0.0, step: 1.0, off_after: false, peak: 0.0, gains: [0.0; 4] } }
    fn sounds(&self) -> bool { matches!(self.st, State::Play | State::Dub) && self.tape.len > 0 }
    fn alone(&self) -> bool { self.free || self.set.one_shot || self.tape.measures == 0 }
}
struct Slot { proc: Option<Box<dyn Proc>>, on: bool, wet: f32, idle: usize }
#[derive(Clone, Copy)]
struct Beat { kind: usize, t: f32, amp: f32, ph: f32, hp: f32, lp: f32, f: [f32; 3], keep: f32 }

/// Pieces of memory, made and taken away by a thread of its own.
struct Pool { fresh: Consumer<Arc<Piece>>, spare: Vec<Arc<Piece>> }
impl Pool {
    fn get(&mut self) -> Option<Arc<Piece>> { let mut p = self.spare.pop().or_else(|| self.fresh.pop().ok())?; Arc::get_mut(&mut p)?.fill([0.0; 2]); Some(p) }
    /// Takes the tape's pieces back, except those that someone else still has.
    fn empty(&mut self, t: &mut Tape) { for mut p in t.pieces.drain(..) { if Arc::get_mut(&mut p).is_some() && self.spare.len() < self.spare.capacity() { self.spare.push(p); } } (t.len, t.measures, t.anchor) = (0, 0, 0.0); }
    /// The piece to write in: a copy if the undo or the window has it too.
    fn own<'a>(&mut self, p: &'a mut Arc<Piece>) -> Option<&'a mut Piece> {
        if Arc::get_mut(p).is_none() { let mut n = self.get()?; Arc::get_mut(&mut n)?.copy_from_slice(&p[..]); *p = n; }
        Arc::get_mut(p)
    }
}

pub struct Looper {
    pub sr: f32, pub cfg: Config,
    /// Where the song is, in measures, while it plays.
    pub song: Option<f64>, tr: [Track; TRACKS], pool: Pool, measure: f64, running: bool,
    rhythm: bool, step: i64, beats: Vec<Beat>, seed: u32, slots: [[Slot; 4]; 2], free_beat: f64,
    news: Producer<Tell>, trash: Producer<Old>, stop: Arc<AtomicBool>, since: usize, gains: [f32; 4],
}
/// The window's end.
pub struct Hold { pub news: Consumer<Tell>, trash: Consumer<Old> }
impl Hold { pub fn next(&mut self) -> Option<Tell> { while self.trash.pop().is_ok() {} self.news.pop().ok() } }
impl Drop for Looper { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

fn gain(db: f32) -> f32 { if db <= -60.0 { 0.0 } else { 10f32.powf(db / 20.0) } }

impl Looper {
    pub fn new(sr: f32, cfg: Config) -> (Box<Looper>, Hold) {
        let (mut give, fresh) = RingBuffer::new(96);
        while !give.is_full() { let _ = give.push(piece()); }
        let stop = Arc::new(AtomicBool::new(false));
        let end = stop.clone();
        std::thread::spawn(move || while !end.load(Relaxed) { while !give.is_full() { let _ = give.push(piece()); } std::thread::sleep(Duration::from_millis(15)); });
        let (news, nc) = RingBuffer::new(256);
        let (trash, tc) = RingBuffer::new(256);
        let slot = || Slot { proc: None, on: false, wet: 0.0, idle: 0 };
        let l = Looper { sr, cfg, song: None, tr: std::array::from_fn(|_| Track::new()), pool: Pool { fresh, spare: Vec::with_capacity(1 << 15) }, measure: 0.0, running: false, rhythm: false, step: -1, beats: Vec::with_capacity(32), seed: 22222, slots: std::array::from_fn(|_| std::array::from_fn(|_| slot())), free_beat: 0.0, news, trash, stop, since: 0, gains: [0.0; 4] };
        (Box::new(l), Hold { news: nc, trash: tc })
    }
    fn frames(&self) -> f64 { 60.0 * f64::from(self.cfg.beats) * f64::from(self.sr) / self.cfg.bpm }

    pub fn act(&mut self, d: Do) {
        match d {
            Do::Config(c) => self.cfg = Config { bpm: c.bpm.clamp(20.0, 320.0), ..c },
            Do::Tempo(b) => self.cfg.bpm = b.clamp(20.0, 320.0),
            Do::Track(i, s) => self.tr[i].set = s,
            Do::Main(i) => self.main(i),
            Do::Stop(i) => self.stop(i),
            Do::Clear(i) => self.clear(i, true),
            Do::Undo(i) => self.undo(i),
            Do::All(on) => self.all(on),
            Do::Rhythm(on) => { let on = on.unwrap_or(!self.running || !self.rhythm); if on && !self.running { self.start(0.0); } self.rhythm = on; if !on { self.beats.clear(); } }
            Do::Wipe => { for i in 0..TRACKS { self.clear(i, false); } self.running = false; }
            Do::Load(i, mut t, play) => {
                self.clear(i, true);
                let k = &mut self.tr[i];
                std::mem::swap(&mut k.tape, &mut *t);
                (k.free, k.undo, k.own) = (k.tape.measures == 0, 1, 0.0);
                let on = play && self.running;
                (k.st, k.g, k.to) = if on { (State::Play, 1.0, 1.0) } else { (State::Stop, 0.0, 0.0) };
                // the vector that carried it goes back empty
                self.pool.empty(&mut t);
                let _ = self.trash.push(Old::Tape(t));
            }
            Do::Get(i, mut t) => { let k = &self.tr[i].tape; if self.tr[i].st != State::Rec { t.pieces.extend(k.pieces.iter().cloned()); (t.len, t.measures, t.anchor) = (k.len, k.measures, k.anchor); } if let Err(rtrb::PushError::Full(Tell::Tape(_, t))) = self.news.push(Tell::Tape(i, t)) { let _ = self.trash.push(Old::Tape(t)); } }
            Do::Fx { side, slot, proc } => { let s = &mut self.slots[side][slot]; if let Some(o) = std::mem::replace(&mut s.proc, proc) { let _ = self.trash.push(Old::Proc(o)); } s.idle = 0; }
            Do::Knobs { side, slot, params } => { if let Some(p) = &mut self.slots[side][slot].proc { p.set(&params, self.cfg.bpm as f32); } let _ = self.trash.push(Old::Params(params)); }
            Do::Press { side, slot, on } => { let s = &mut self.slots[side][slot]; if on && !s.on && let Some(p) = &mut s.proc { p.start(); } s.on = on; }
        }
    }

    // ---- the clock ----
    /// Starts the clock; true when it is on a bar.
    fn start(&mut self, at: f64) -> bool {
        let with = self.song.filter(|_| self.cfg.follow).map(f64::fract);
        (self.measure, self.running, self.step) = (with.map_or(at, |p| if at < 0.0 { p - 1.0 } else { p }), true, i64::MIN);
        with.is_none_or(|p| p < 1e-3)
    }
    /// The next moment to start or stop on.
    fn next(&self) -> f64 {
        if self.cfg.quant == Quant::Loop && let Some(t) = self.tr.iter().filter(|t| t.sounds() && !t.alone()).max_by_key(|t| t.tape.measures) { return next_of(&t.tape, self.measure); }
        (self.measure - 1e-7).ceil()
    }

    // ---- the buttons ----
    fn main(&mut self, i: usize) {
        let quant = self.cfg.quant;
        let t = &mut self.tr[i];
        // a second press takes back what was waiting
        if t.wait.take().is_some() { return; }
        match t.st {
            State::Empty => self.arm(i),
            State::Rec => self.end_rec(i),
            State::Play if t.set.one_shot => self.play(i),
            State::Play => { self.keep(i); let t = &mut self.tr[i]; t.st = State::Dub; t.last = usize::MAX; }
            State::Dub => t.st = State::Play,
            State::Stop if !self.running => { self.start(0.0); self.play(i); }
            State::Stop if t.free || quant == Quant::Off => self.play(i),
            State::Stop => { let at = self.next(); self.tr[i].wait = Some((Wait::Play, at)); }
        }
    }
    /// Before a new layer: the tape as it is now becomes what undo gives back. Nothing is copied until it is written over.
    fn keep(&mut self, i: usize) {
        let t = &mut self.tr[i];
        self.pool.empty(&mut t.other);
        t.other.pieces.extend(t.tape.pieces.iter().cloned());
        (t.other.len, t.other.measures, t.other.anchor, t.undo, t.was_playing) = (t.tape.len, t.tape.measures, t.tape.anchor, 0, [true; 2]);
    }
    fn arm(&mut self, i: usize) {
        let first = self.tr.iter().all(|t| t.st == State::Empty);
        let sync = self.tr[i].set.sync;
        if !self.running {
            if self.cfg.count_in && sync { self.start(-1.0); self.tr[i].wait = Some((Wait::Rec, 0.0)); return; }
            if !self.start(0.0) { let at = self.next(); self.tr[i].wait = Some((Wait::Rec, at)); return; }
            let tempo = self.cfg.first_sets && first && sync && self.tr[i].set.measures == 0;
            self.begin(i, 0.0, tempo);
        } else if !sync || self.cfg.quant == Quant::Off { self.begin(i, self.measure, false); }
        else { let at = self.next(); self.tr[i].wait = Some((Wait::Rec, at)); }
    }
    fn begin(&mut self, i: usize, at: f64, tempo: bool) {
        let t = &mut self.tr[i];
        self.pool.empty(&mut t.tape); self.pool.empty(&mut t.other);
        (t.st, t.wait, t.count, t.free, t.tempo, t.undo, t.tail) = (State::Rec, None, 0, !t.set.sync, tempo, 0, 0);
        (t.g, t.to, t.stopping, t.stop_after, t.stop_at_end, t.tape.anchor) = (1.0, 1.0, false, false, false, at);
        t.tape.measures = if t.free || tempo { 0 } else { t.set.measures };
        t.end_at = (t.tape.measures > 0).then_some(at + f64::from(t.set.measures));
    }
    fn end_rec(&mut self, i: usize) {
        let (m, now) = (self.frames(), self.measure);
        let t = &mut self.tr[i];
        if t.st != State::Rec || t.stopping { return; }
        if t.free { let n = t.count; return self.finish(i, n); }
        if t.tempo {
            // the length of the first loop decides the tempo: a whole number of measures between 60 and 200
            let len = t.count.max(64) as f64;
            let one = 60.0 * f64::from(self.cfg.beats) * f64::from(self.sr);
            let mut n = (len / m).round().max(1.0);
            while one * n / len > 200.0 && n > 1.0 { n -= 1.0; }
            while one * n / len < 60.0 { n += 1.0; }
            (t.tape.measures, t.tape.anchor, t.tempo) = (n as u32, 0.0, false);
            let c = t.count;
            self.cfg.bpm = one * n / len; self.measure = n;
            let _ = self.news.push(Tell::Tempo(self.cfg.bpm));
            return self.finish(i, c);
        }
        // up to a quarter of a measure late cuts back to the bar; otherwise it goes on to the next
        let n = if t.set.measures > 0 { t.set.measures } else { (t.count as f64 / m + 0.75).floor().max(1.0) as u32 };
        t.tape.measures = n; t.stopping = true;
        let end = t.tape.anchor + f64::from(n);
        t.end_at = Some(end);
        if now >= end - 1e-9 { self.finish(i, (f64::from(n) * m).round() as usize); }
    }
    fn finish(&mut self, i: usize, len: usize) {
        let len = len.clamp(64, (LONGEST * self.sr) as usize);
        let late = self.cfg.late;
        let then = if self.cfg.then_play { State::Play } else { State::Dub };
        let t = &mut self.tr[i];
        while t.tape.pieces.len() * PIECE < len { let Some(p) = self.pool.get() else { break }; t.tape.pieces.push(p); }
        let written = t.count.saturating_sub(late);
        // what was played past the end belongs to the start
        for k in len..written.min(t.tape.pieces.len() * PIECE) { let x = t.tape.at(k); add(&mut self.pool, &mut t.tape, k % len, x, 1.0); }
        while (t.tape.pieces.len() - 1) * PIECE >= len { if let Some(p) = t.tape.pieces.pop() { self.pool.spare.push(p); } }
        let from = len - (t.tape.pieces.len() - 1) * PIECE;
        if let Some(p) = t.tape.pieces.last_mut().and_then(|p| self.pool.own(p)) { p[from.min(PIECE)..].fill([0.0; 2]); }
        t.tape.len = len;
        (t.end_at, t.tail, t.wpos, t.own, t.stopping, t.last) = (None, late.min(len), written % len, 0.0, false, usize::MAX);
        // undo takes the whole recording away
        (t.undo, t.was_playing) = (1, [true, false]);
        t.st = then;
        if t.set.one_shot { (t.st, t.g, t.tail) = (State::Stop, 0.0, 0); }
        if std::mem::take(&mut t.stop_after) { self.halt(i, true); }
    }
    fn play(&mut self, i: usize) {
        let sr = self.sr;
        let t = &mut self.tr[i];
        (t.wait, t.st, t.off_after, t.stop_at_end) = (None, State::Play, false, false);
        if t.alone() { t.own = 0.0; }
        (t.g, t.to, t.step) = (0.0, 1.0, 1.0 / (if t.set.fade { t.set.fade_in * sr } else { 0.006 * sr }).max(1.0));
    }
    fn stop(&mut self, i: usize) {
        let quant = self.cfg.quant;
        let t = &mut self.tr[i];
        if t.wait.is_some_and(|w| w.0 != Wait::Stop) { t.wait = None; if matches!(t.st, State::Empty | State::Stop) { return; } }
        if t.st == State::Rec {
            self.end_rec(i);
            if self.tr[i].st == State::Rec { self.tr[i].stop_after = true; } else { self.halt(i, true); }
            return;
        }
        if t.st == State::Dub { t.st = State::Play; }
        if t.st != State::Play { return; }
        match t.set.end {
            End::Loop if t.alone() => t.stop_at_end = true,
            End::Loop if quant != Quant::Off => t.wait = Some((Wait::Stop, next_of(&t.tape, self.measure))),
            e => self.halt(i, e != End::Fade),
        }
    }
    fn halt(&mut self, i: usize, quick: bool) {
        let sr = self.sr;
        let t = &mut self.tr[i];
        if t.st == State::Dub { t.st = State::Play; }
        (t.wait, t.stop_at_end, t.to, t.off_after) = (None, false, 0.0, true);
        t.step = 1.0 / (if quick { 0.006 * sr } else { t.set.fade_out * sr }).max(1.0);
    }
    fn clear(&mut self, i: usize, back: bool) {
        let t = &mut self.tr[i];
        let on = matches!(t.st, State::Play | State::Dub);
        self.pool.empty(&mut t.other);
        if back && t.tape.len > 0 && t.st != State::Rec { std::mem::swap(&mut t.tape, &mut t.other); (t.undo, t.was_playing) = (2, [false, on]); } else { self.pool.empty(&mut t.tape); t.undo = 0; }
        (t.st, t.wait, t.end_at, t.tail, t.g, t.stopping) = (State::Empty, None, None, 0, 0.0, false);
    }
    fn undo(&mut self, i: usize) {
        let running = self.running;
        let t = &mut self.tr[i];
        if t.st == State::Rec { return self.clear(i, false); }
        if t.undo == 0 { return; }
        std::mem::swap(&mut t.tape, &mut t.other);
        let on = matches!(t.st, State::Play | State::Dub);
        t.was_playing = [t.was_playing[1], if t.st == State::Empty { t.was_playing[0] } else { on }];
        t.undo = 3 - t.undo;
        (t.wait, t.tail, t.last, t.off_after, t.free) = (None, 0, usize::MAX, false, t.tape.measures == 0);
        t.st = if t.tape.len == 0 { State::Empty } else if running && (on || t.was_playing[0]) { State::Play } else { State::Stop };
        (t.g, t.to) = if t.st == State::Play { (1.0, 1.0) } else { (0.0, 0.0) };
    }
    fn all(&mut self, on: Option<bool>) {
        let busy = self.tr.iter().any(|t| matches!(t.st, State::Rec | State::Dub | State::Play));
        if !on.unwrap_or(!busy) {
            for i in 0..TRACKS {
                self.tr[i].wait = None;
                if self.tr[i].st == State::Rec { self.end_rec(i); if self.tr[i].st == State::Rec { let n = (f64::from(self.tr[i].tape.measures) * self.frames()).round() as usize; self.finish(i, n); } }
                let t = &mut self.tr[i];
                if matches!(t.st, State::Dub | State::Play) { self.halt(i, true); }
            }
            self.running = false; self.beats.clear();
            return;
        }
        if self.running { for i in 0..TRACKS { if self.tr[i].st == State::Stop && self.tr[i].wait.is_none() { self.main(i); } } return; }
        self.start(0.0);
        for i in 0..TRACKS { if self.tr[i].st == State::Stop { self.play(i); } }
    }

    // ---- rhythm ----
    fn noise(&mut self) -> f32 { self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); self.seed as f32 / 2147483648.0 - 1.0 }
    fn hit(&mut self, kind: usize, strong: bool) {
        let k = KITS[self.cfg.kit.min(KITS.len() - 1)].1;
        let (f, dec, amp) = match kind { 0 => ([k[0], k[1], 0.0], k[2], 0.95), 1 => ([k[3], 0.0, k[5]], k[4], 0.55), 2 => ([0.0; 3], k[6], 0.28), 3 => ([0.0; 3], k[7], 0.26), 4 => ([1700.0, 0.0, 0.0], 0.03, 0.35), _ => ([if strong { 1500.0 } else { 1000.0 }, 0.0, 0.0], 0.025, 0.4) };
        // a hat closes the open one
        if kind == 2 || kind == 3 { self.beats.retain(|b| b.kind != 3); }
        if self.beats.len() >= 24 { self.beats.remove(0); }
        self.beats.push(Beat { kind, t: 0.0, amp: amp * if strong { 1.0 } else { 0.8 }, ph: 0.0, hp: 0.0, lp: 0.0, f, keep: (-1.0 / (dec * self.sr)).exp() });
    }
    fn rhythm_now(&mut self) -> f32 {
        let per = i64::from(self.cfg.beats) * 4;
        if self.running && (self.rhythm || self.measure < 0.0) {
            let step = (self.measure * per as f64 + 1e-9).floor() as i64;
            if step != self.step {
                self.step = step;
                // the count before recording clicks
                let r = if self.measure < 0.0 { &RHYTHMS[RHYTHMS.len() - 1].1 } else { &RHYTHMS[self.cfg.pattern.min(RHYTHMS.len() - 1)].1 };
                let s = step.rem_euclid(per) as usize;
                for (kind, row) in r.iter().enumerate() { if row.as_bytes().get(s % 16) == Some(&b'x') { self.hit(kind, s == 0); } }
            }
        }
        let (mut out, sr) = (0.0, self.sr);
        for i in 0..self.beats.len() {
            let n = if self.beats[i].kind < 4 { self.noise() } else { 0.0 };
            let b = &mut self.beats[i];
            b.t += 1.0;
            let x = match b.kind {
                0 => { b.ph += (b.f[1] + (b.f[0] - b.f[1]) * (-b.t / (0.04 * sr)).exp()) / sr; (b.ph * std::f32::consts::TAU).sin() + if b.t < 0.003 * sr { 0.5 * n } else { 0.0 } }
                1 => { b.ph += b.f[0] / sr; b.hp = 0.6 * (b.hp + n - b.lp); b.lp = n; (1.0 - b.f[2]) * (b.ph * std::f32::consts::TAU).sin() * (-b.t / (0.05 * sr)).exp() + b.f[2] * b.hp * 1.4 }
                2 | 3 => { let y = n - b.lp; b.lp = n; b.hp = 0.7 * b.hp + 0.3 * y; y - b.hp }
                _ => { b.ph += b.f[0] / sr; (b.ph * std::f32::consts::TAU).sin() }
            };
            out += x * b.amp;
            b.amp *= b.keep;
        }
        self.beats.retain(|b| b.amp > 0.0004);
        out
    }

    // ---- sound ----
    fn chain(&mut self, side: usize, l: &mut [f32; BLOCK], r: &mut [f32; BLOCK]) {
        let per = self.cfg.bpm / 60.0 / f64::from(self.sr);
        let beat = if self.running { self.measure * f64::from(self.cfg.beats) } else { self.free_beat };
        let cx = Ctx { when: When { bpm: self.cfg.bpm, beat, playing: true }, bpm: self.cfg.bpm as f32, side: None };
        if side == 0 { self.free_beat = beat + BLOCK as f64 * per; }
        let step = 1.0 / (0.006 * self.sr);
        for s in &mut self.slots[side] {
            let Some(p) = &mut s.proc else { continue };
            let loud = l.iter().chain(r.iter()).any(|x| x.abs() > 1e-7);
            s.idle = if loud { 0 } else { s.idle.saturating_add(BLOCK) };
            if s.idle > (self.sr * 14.0) as usize { continue; }
            // it always listens, so that it knows what came before its button
            let (mut a, mut b) = (*l, *r);
            p.run(&mut a, &mut b, &cx);
            for i in 0..BLOCK {
                s.wet = if s.on { (s.wet + step).min(1.0) } else { (s.wet - step).max(0.0) };
                if !a[i].is_finite() || !b[i].is_finite() { a[i] = 0.0; b[i] = 0.0; }
                l[i] += (a[i] - l[i]) * s.wet; r[i] += (b[i] - r[i]) * s.wet;
            }
        }
    }
    /// One block: the microphone and the song in, the looper out.
    pub fn run(&mut self, mic: (&[f32; BLOCK], &[f32; BLOCK]), song: (&[f32; BLOCK], &[f32; BLOCK]), out: (&mut [f32; BLOCK], &mut [f32; BLOCK])) {
        let c = self.cfg;
        if c.asleep && !self.running { return; }
        let (mut il, mut ir) = (*mic.0, *mic.1);
        if c.from == From::Song { il = [0.0; BLOCK]; ir = [0.0; BLOCK]; }
        self.chain(0, &mut il, &mut ir);
        let want = [gain(c.input), gain(c.out), gain(c.rhythm), if c.monitor { gain(c.input) } else { 0.0 }];
        let step: [f32; 4] = std::array::from_fn(|k| (want[k] - self.gains[k]) / BLOCK as f32);
        let tracks: [[f32; 4]; TRACKS] = std::array::from_fn(|i| {
            let s = &self.tr[i].set;
            let g = gain(s.level);
            [g * (1.0 - s.pan.max(0.0)), g * (1.0 + s.pan.min(0.0)), if s.fx { 1.0 } else { 0.0 }, 0.0]
        });
        let (mut fl, mut fr) = ([0f32; BLOCK], [0f32; BLOCK]);
        let (mut dl, mut dr) = ([0f32; BLOCK], [0f32; BLOCK]);
        let per = c.bpm / (60.0 * f64::from(c.beats) * f64::from(self.sr));
        for i in 0..BLOCK {
            for k in 0..4 { self.gains[k] += step[k]; }
            let tap = if c.from == From::Mic { [0.0; 2] } else { [song.0[i], song.1[i]] };
            let x = [il[i] * self.gains[0] + tap[0], ir[i] * self.gains[0] + tap[1]];
            let y = self.frame(x, per);
            for (t, y) in y.iter().enumerate() {
                let g = &mut self.tr[t].gains;
                for k in 0..3 { g[k] += (tracks[t][k] - g[k]) * 0.004; }
                let v = [y[0] * g[0], y[1] * g[1]];
                fl[i] += v[0] * g[2]; fr[i] += v[1] * g[2];
                dl[i] += v[0] * (1.0 - g[2]); dr[i] += v[1] * (1.0 - g[2]);
            }
            let b = self.rhythm_now() * self.gains[2];
            dl[i] += b + il[i] * self.gains[3]; dr[i] += b + ir[i] * self.gains[3];
            if self.running {
                self.measure += self.cfg.bpm / c.bpm * per;
                if self.tr.iter().all(|t| matches!(t.st, State::Empty | State::Stop) && t.wait.is_none()) && !self.rhythm && self.measure >= 0.0 { self.running = false; }
            }
        }
        self.chain(1, &mut fl, &mut fr);
        for i in 0..BLOCK { out.0[i] += (fl[i] + dl[i]) * self.gains[1]; out.1[i] += (fr[i] + dr[i]) * self.gains[1]; }
        self.since += BLOCK;
        if self.since as f32 >= self.sr / 30.0 { self.since = 0; self.tell(); }
    }
    /// One frame of every track, before levels.
    fn frame(&mut self, x: [f32; 2], per: f64) -> [[f32; 2]; TRACKS] {
        if self.running { for i in 0..TRACKS {
            if let Some((w, at)) = self.tr[i].wait && self.measure >= at - 1e-9 {
                self.tr[i].wait = None;
                match w { Wait::Rec => self.begin(i, at, false), Wait::Play => self.play(i), Wait::Stop => self.halt(i, true) }
            }
            if self.tr[i].st == State::Rec && self.tr[i].end_at.is_some_and(|e| self.measure >= e - 1e-9) { let n = (f64::from(self.tr[i].tape.measures) * self.frames()).round() as usize; self.finish(i, n); }
        } }
        let mut out = [[0f32; 2]; TRACKS];
        let mut sum = [0f32; 2];
        for (t, o) in self.tr.iter_mut().zip(&mut out) {
            if !t.sounds() { continue; }
            if t.set.one_shot && t.own >= t.tape.len as f64 { (t.st, t.g) = (State::Stop, 0.0); continue; }
            let p = place(t, self.measure);
            let v = t.tape.read(if t.set.reverse { (t.tape.len as f64 - 1.0 - p).max(0.0) } else { p });
            if t.g != t.to {
                t.g = if t.g < t.to { (t.g + t.step).min(t.to) } else { (t.g - t.step).max(t.to) };
                if t.g == t.to && std::mem::take(&mut t.off_after) { t.st = State::Stop; }
            }
            let g = if t.st == State::Dub && t.set.replace { 0.0 } else { t.g };
            *o = [v[0] * g, v[1] * g];
            sum[0] += o[0]; sum[1] += o[1];
            t.peak = t.peak.max(o[0].abs()).max(o[1].abs());
        }
        let (late, one) = (self.cfg.late, f64::from(self.sr) * 60.0 * f64::from(self.cfg.beats) / self.cfg.bpm);
        for i in 0..TRACKS {
            let t = &mut self.tr[i];
            if !(matches!(t.st, State::Rec | State::Dub) || (t.st == State::Play && t.tail > 0)) { continue; }
            let mut v = if t.set.input { x } else { [0.0; 2] };
            if t.set.others { v[0] += sum[0] - out[i][0]; v[1] += sum[1] - out[i][1]; }
            t.peak = t.peak.max(v[0].abs()).max(v[1].abs());
            if t.st == State::Rec {
                t.count += 1;
                if t.count <= late { continue; }
                let k = t.count - 1 - late;
                if k >= (LONGEST * self.sr) as usize { self.end_rec(i); if self.tr[i].st == State::Rec { self.finish(i, k); } continue; }
                if k / PIECE >= t.tape.pieces.len() { let Some(p) = self.pool.get() else { continue }; t.tape.pieces.push(p); }
                if let Some(p) = t.tape.pieces.get_mut(k / PIECE).and_then(|p| Arc::get_mut(p)) { p[k % PIECE] = v; }
                continue;
            }
            let len = t.tape.len;
            if t.tail > 0 { // the end of the take is still on its way in
                add(&mut self.pool, &mut t.tape, t.wpos, v, 1.0);
                t.wpos = (t.wpos + 1) % len; t.tail -= 1;
                continue;
            }
            // at the place that was heard when this was played
            let rate = if t.alone() { t.set.speed } else { t.set.speed * len as f64 / (one * f64::from(t.tape.measures)) };
            let mut w = ((place(t, self.measure) - late as f64 * rate).rem_euclid(len as f64) + 1e-4) as usize % len;
            if t.set.reverse { w = len - 1 - w; }
            if w == t.last { continue; }
            t.last = w;
            if t.undo == 0 { t.undo = 1; }
            add(&mut self.pool, &mut t.tape, w, v, if t.set.replace { 0.0 } else { t.set.keep });
        }
        if self.running { for t in &mut self.tr {
            if !(t.sounds() && t.alone()) { continue; }
            t.own += if t.free || t.tape.measures == 0 { t.set.speed } else { t.set.speed * t.tape.len as f64 * per / f64::from(t.tape.measures) };
            if t.own >= t.tape.len as f64 { if std::mem::take(&mut t.stop_at_end) { (t.st, t.g, t.own) = (State::Stop, 0.0, 0.0); } else if !t.set.one_shot { t.own -= t.tape.len as f64; } }
        } }
        out
    }
    fn tell(&mut self) {
        let m = self.frames();
        let mut n = Now { measure: self.measure, bpm: self.cfg.bpm, running: self.running, rhythm: self.rhythm, tracks: Default::default() };
        for (t, n) in self.tr.iter_mut().zip(&mut n.tracks) {
            let pos = match t.st { State::Rec if t.free || t.tempo => (t.count as f64 / m).fract(), State::Rec => (self.measure - t.tape.anchor).rem_euclid(1.0), _ if t.tape.len > 0 => { let p = place(t, self.measure) / t.tape.len as f64; if t.set.reverse { 1.0 - p } else { p } } _ => 0.0 };
            *n = TrackNow { state: t.st, pos: pos as f32, len: t.tape.len, measures: t.tape.measures, wait: t.wait.map(|w| w.0), ending: t.end_at.is_some() || t.stop_at_end, undo: t.undo == 1, redo: t.undo == 2, peak: std::mem::take(&mut t.peak), rec: if t.st == State::Rec { t.count as f32 / self.sr } else { 0.0 } };
        }
        if self.news.slots() > 8 { let _ = self.news.push(Tell::Now(Box::new(n))); }
    }
}
/// Where a track is, in frames from its start.
fn place(t: &Track, measure: f64) -> f64 {
    if t.alone() { return t.own.min(t.tape.len as f64 - 1.0).max(0.0); }
    ((measure - t.tape.anchor) * t.set.speed / f64::from(t.tape.measures)).rem_euclid(1.0) * t.tape.len as f64
}
fn next_of(t: &Tape, now: f64) -> f64 { let n = f64::from(t.measures.max(1)); t.anchor + ((now - t.anchor - 1e-7) / n).ceil() * n }
/// Adds a frame to what `keep` leaves of the old one.
fn add(pool: &mut Pool, t: &mut Tape, k: usize, x: [f32; 2], keep: f32) {
    if let Some(p) = t.pieces.get_mut(k / PIECE).and_then(|p| pool.own(p)) { let y = &mut p[k % PIECE]; *y = [y[0] * keep + x[0], y[1] * keep + x[1]]; }
}

/// Several tapes as one, as they are heard: at their level and pan, reversed, at half or double speed, lined up on the bar.
/// As long as the longest; shorter ones repeat.
pub fn mix(list: &[(Tape, Set)], bpm: f64, beats: u32, sr: f32) -> Tape {
    let one = f64::from(sr) * 60.0 * f64::from(beats) / bpm;
    let long = list.iter().filter(|x| x.0.measures > 0).max_by(|a, b| (f64::from(a.0.measures) / a.1.speed).total_cmp(&(f64::from(b.0.measures) / b.1.speed)));
    let (n, anchor, len) = match long {
        Some((t, s)) => { let n = (f64::from(t.measures) / s.speed - 1e-6).ceil().max(1.0); (n as u32, t.anchor, (n * one).round() as usize) }
        None => (0, 0.0, list.iter().map(|x| (x.0.len as f64 / x.1.speed).round() as usize).max().unwrap_or(0)),
    };
    let mut out = vec![[0f32; 2]; len];
    for (t, s) in list.iter().filter(|x| x.0.len > 0) {
        let x = t.frames();
        let own = t.measures == 0;
        let per = if own { t.len as f64 / s.speed } else { f64::from(t.measures) / s.speed * one };
        let off = if own { 0.0 } else { ((anchor - t.anchor) * s.speed / f64::from(t.measures)).rem_euclid(1.0) };
        let g = gain(s.level);
        let g = [g * (1.0 - s.pan.max(0.0)), g * (1.0 + s.pan.min(0.0))];
        for (k, o) in out.iter_mut().enumerate() {
            let ph = k as f64 / per;
            if s.one_shot && ph >= 1.0 { break; }
            let mut p = (off + ph).fract() * t.len as f64;
            if s.reverse { p = (t.len as f64 - 1.0 - p).max(0.0); }
            let (i, f) = (p as usize, p.fract() as f32);
            let (a, b) = (x[i.min(t.len - 1)], x[if i + 1 >= t.len { 0 } else { i + 1 }]);
            for c in 0..2 { o[c] += (a[c] + (b[c] - a[c]) * f) * g[c]; }
        }
    }
    let peak = out.iter().flatten().fold(0f32, |a, v| a.max(v.abs()));
    if peak > 0.98 { for v in out.iter_mut().flatten() { *v *= 0.98 / peak; } }
    Tape::new(&out, n, anchor)
}

//! The looper's panel: five tracks, effects on the voice and on the loops, a rhythm, and saved sets of loops.
use crate::app::{App, Ask};
use crate::windows::Win;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::fx::rebuild_key;
use musico_core::loopfx::{banks, effects, find};
use musico_core::looper::{Do, End, From, Hold, KITS, Looper, Now, Quant, RHYTHMS, Set, State, TRACKS, Tape, Tell, Wait, mix};
use musico_core::model::Params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

mod panel;
use panel::{Page, Sheet};

/// One of the 16 effects on each side.
#[derive(Clone, Serialize, Deserialize)]
struct Fx { kind: String, #[serde(default)] own: Params, #[serde(default)] hold: bool }
type Banks = [[Fx; 4]; 4];
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Saved { cfg: musico_core::looper::Config, tracks: [Set; TRACKS], fx: [Banks; 2], bank: [usize; 2], /** milliseconds more than the sound card says */ later: f64, memory: usize, down: [bool; TRACKS], onto: usize, /** the tracks that were mixed down are emptied */ empty: bool, /** the person's own keys, by the button's place in BUTTONS; empty: none */ keys: BTreeMap<usize, String> }
impl Default for Saved {
    fn default() -> Saved {
        let b = |x: &[[String; 4]; 4]| x.clone().map(|b| b.map(|k| Fx { hold: find(&k).is_some_and(|f| f.hold), kind: k, own: Params::new() }));
        Saved { cfg: Default::default(), tracks: Default::default(), fx: [b(&banks().input), b(&banks().tracks)], bank: [0; 2], later: 0.0, memory: 1, down: [true, true, true, true, false], onto: 4, empty: true, keys: BTreeMap::new() }
    }
}
/// A saved set of loops: loops.json beside the WAV files.
#[derive(Serialize, Deserialize)]
struct Memory { name: String, sr: f32, loops: [Option<Loop>; TRACKS], set: Saved }
#[derive(Serialize, Deserialize)]
struct Loop { measures: u32, anchor: f64 }
/// What the loops were asked for.
enum Job { Save(usize, String), Playlist, Down }

pub struct Deck {
    file: PathBuf, memories: PathBuf, s: Saved, saved: String, pub on: bool, hold: Option<Hold>, now: Now,
    told: Option<(musico_core::looper::Config, [Set; TRACKS])>, pressed: [[bool; 4]; 2], held: Option<(usize, usize)>, last: usize, stop_at: Option<(usize, Instant)>,
    taps: Vec<Instant>, job: Option<(Job, usize, Vec<(usize, Tape)>)>, names: Vec<Option<(String, String)>>, peaks: [f32; TRACKS],
    page: Page, sub: usize, /** the line in the menu, and what ENTER does on the memory page */ line: usize, act: usize, /** the track on the screen, and the effect last pressed on each side */ sel: usize, near: [usize; 2], turned: [f32; 4], flash: Option<(String, Instant)>, sheet: Option<Sheet>, /** the button that waits for a key */ learn: Option<usize>,
}
impl Deck {
    pub fn load(own: &Path) -> Deck {
        let file = own.join("looper.json");
        let mut s: Saved = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s.fix();
        Deck { file, memories: own.join("loops"), s, saved: String::new(), on: false, hold: None, now: Now::default(), told: None, pressed: Default::default(), held: None, last: 0, stop_at: None, taps: vec![], job: None, names: vec![], peaks: [0.0; TRACKS], page: Page::Home, sub: 0, line: 0, act: 0, sel: 0, near: [0; 2], turned: [0.0; 4], flash: None, sheet: None, learn: None }
    }
    fn dir(&self, n: usize) -> PathBuf { self.memories.join(format!("{n:02}")) }
    fn look(&mut self) { self.names = (0..=99).map(|n| std::fs::read(self.dir(n).join("loops.json")).ok().and_then(|b| serde_json::from_slice::<Memory>(&b).ok()).map(|m| (m.name, m.loops.iter().enumerate().filter(|l| l.1.is_some()).map(|l| (l.0 + 1).to_string()).collect::<Vec<_>>().join(" ")))).collect(); }
    fn name(&self, n: usize) -> String { match self.names.get(n) { Some(Some((s, _))) => format!("{n:02} · {s}"), _ => format!("{n:02} · empty") } }
    /// The key a button is on now.
    fn key(&self, i: usize) -> Option<Key> { match self.s.keys.get(&i) { Some(k) => Key::from_name(k), None => BUTTONS[i].1 } }
    /// A word across the screen for a moment.
    fn tell(&mut self, s: String) { self.flash = Some((s.to_uppercase(), Instant::now())); }
    fn fx(&mut self, side: usize, slot: usize) -> &mut Fx { let b = self.s.bank[side]; &mut self.s.fx[side][b][slot] }
}
impl Saved {
    /// A file changed by hand, or by a later version, must not break anything.
    fn fix(&mut self) {
        let d = Saved::default();
        for (side, banks) in self.fx.iter_mut().enumerate() { for (b, bank) in banks.iter_mut().enumerate() { for (k, f) in bank.iter_mut().enumerate() { if find(&f.kind).is_none() { *f = d.fx[side][b][k].clone(); } } } }
        self.bank = self.bank.map(|b| b.min(3)); self.memory = self.memory.clamp(1, 99); self.onto = self.onto.min(TRACKS - 1);
        self.cfg.beats = self.cfg.beats.clamp(1, 12); self.cfg.pattern = self.cfg.pattern.min(RHYTHMS.len() - 1); self.cfg.kit = self.cfg.kit.min(KITS.len() - 1);
        if !self.cfg.bpm.is_finite() { self.cfg.bpm = 100.0; }
    }
}
/// The buttons' keys, by their place.
const MAIN: [Key; TRACKS] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
const STOP: [Key; TRACKS] = [Key::Q, Key::W, Key::E, Key::R, Key::T];
const FX: [[Key; 4]; 2] = [[Key::A, Key::S, Key::D, Key::F], [Key::Z, Key::X, Key::C, Key::V]];
/// Every button, with the key it comes with. Keys and pads are kept by the place here: new ones go at the end.
pub const BUTTONS: [(&str, Option<Key>); 45] = {
    const fn k(n: &'static str, k: Key) -> (&'static str, Option<Key>) { (n, Some(k)) }
    const fn n(n: &'static str) -> (&'static str, Option<Key>) { (n, None) }
    [
        k("Track 1 rec/play", MAIN[0]), k("Track 2 rec/play", MAIN[1]), k("Track 3 rec/play", MAIN[2]), k("Track 4 rec/play", MAIN[3]), k("Track 5 rec/play", MAIN[4]),
        k("Track 1 stop", STOP[0]), k("Track 2 stop", STOP[1]), k("Track 3 stop", STOP[2]), k("Track 4 stop", STOP[3]), k("Track 5 stop", STOP[4]),
        k("Input FX A", FX[0][0]), k("Input FX B", FX[0][1]), k("Input FX C", FX[0][2]), k("Input FX D", FX[0][3]),
        k("Track FX A", FX[1][0]), k("Track FX B", FX[1][1]), k("Track FX C", FX[1][2]), k("Track FX D", FX[1][3]),
        k("All start/stop", Key::Space), k("Undo/redo", Key::U), k("Rhythm start/stop", Key::B), k("Tap tempo", Key::G), k("Bounce", Key::N),
        n("Track 1 clear"), n("Track 2 clear"), n("Track 3 clear"), n("Track 4 clear"), n("Track 5 clear"),
        n("Input FX bank 1"), n("Input FX bank 2"), n("Input FX bank 3"), n("Input FX bank 4"), n("Track FX bank 1"), n("Track FX bank 2"), n("Track FX bank 3"), n("Track FX bank 4"),
        n("Track 1 FX on/off"), n("Track 2 FX on/off"), n("Track 3 FX on/off"), n("Track 4 FX on/off"), n("Track 5 FX on/off"),
        n("Next input FX bank"), n("Next track FX bank"), n("Memory +"), n("Memory −"),
    ]
};

impl App {
    pub fn open_looper(&mut self) { self.wins.open(&self.ctx.clone(), Win::Looper); }
    /// The sound card was opened again: the looper moves over with its loops.
    pub fn looper_moves(&mut self, old: Option<&mut musico_core::engine::Remote>) {
        self.deck.told = None;
        let Some(mut l) = old.and_then(|r| r.rescue()) else { self.deck.hold = None; return };
        l.sr = self.sr;
        if self.remote.as_mut().is_some_and(|r| r.send(Cmd::Looper(l))) { for side in 0..2 { for slot in 0..4 { self.loop_fx(side, slot, true); } } } else { self.deck.hold = None; }
    }
    fn loop_do(&mut self, d: Do) { self.send(Cmd::Loop(d)); }
    /// Each frame.
    pub fn looper_frame(&mut self) {
        let open = self.wins.is_open(&Win::Looper);
        if open != self.deck.on {
            self.deck.on = open;
            if open { self.deck.look(); if self.mic.is_none() && self.deck.s.cfg.from != From::Song { self.want.mic_on = true; self.reopen(); } }
            else { self.loop_do(Do::All(Some(false))); }
        }
        if open && self.deck.hold.is_none() && self.remote.is_some() {
            let (l, h) = Looper::new(self.sr, self.deck.s.cfg);
            if self.remote.as_mut().is_some_and(|r| r.send(Cmd::Looper(l))) { self.deck.hold = Some(h); self.deck.told = None; for side in 0..2 { for slot in 0..4 { self.loop_fx(side, slot, true); } } }
        }
        while let Some(t) = self.deck.hold.as_mut().and_then(Hold::next) {
            match t {
                Tell::Now(n) => { self.deck.now = *n; for i in 0..TRACKS { self.deck.peaks[i] = (self.deck.peaks[i] * 0.85).max(n.tracks[i].peak); } }
                Tell::Tempo(b) => { self.deck.s.cfg.bpm = b; self.loop_tempo(); }
                Tell::Tape(i, t) => { let full = self.deck.job.as_mut().is_some_and(|j| { j.2.push((i, *t)); j.2.len() == j.1 }); if full && let Some((j, _, t)) = self.deck.job.take() { self.loops_came(j, t); } }
            }
        }
        if self.deck.hold.is_none() { return; }
        if let Some((i, at)) = self.deck.stop_at && at.elapsed().as_secs_f32() > 1.2 { self.deck.stop_at = None; self.loop_do(Do::Clear(i)); self.say(format!("Track {} is cleared. Undo brings it back.", i + 1)); }
        let song = self.song();
        let d = &mut self.deck;
        if d.s.cfg.follow && (d.s.cfg.bpm != song.bpm || f64::from(d.s.cfg.beats) != song.sig) { d.s.cfg.bpm = song.bpm; d.s.cfg.beats = song.sig.round().clamp(1.0, 12.0) as u32; self.loop_tempo(); }
        let late = f64::from(self.buffer) * 2.0 + self.deck.s.later / 1000.0 * f64::from(self.sr);
        let d = &mut self.deck;
        let cfg = musico_core::looper::Config { late: late.clamp(0.0, f64::from(self.sr)) as usize, asleep: !open, first_sets: d.s.cfg.first_sets && !d.s.cfg.follow, ..d.s.cfg };
        let new = (cfg, d.s.tracks);
        if d.told != Some(new) {
            let old = d.told.replace(new);
            if old.is_none_or(|o| o.0 != cfg) { self.loop_do(Do::Config(cfg)); }
            for i in 0..TRACKS { if old.is_none_or(|o| o.1[i] != new.1[i]) { self.loop_do(Do::Track(i, new.1[i])); } }
        }
        // written once nothing is being turned
        if !self.ctx.input(|i| i.pointer.any_down()) && let Ok(j) = serde_json::to_string(&self.deck.s) && j != self.deck.saved {
            if !self.deck.saved.is_empty() && let Err(e) = musico_core::store::write_safely(&self.deck.file, j.as_bytes()) { self.fail(format!("The looper's settings could not be saved: {e}")); }
            self.deck.saved = j;
        }
    }
    /// Delays and the like follow the tempo.
    fn loop_tempo(&mut self) { for side in 0..2 { for slot in 0..4 { self.loop_fx(side, slot, false); } } }
    /// Puts the chosen effect in its place, or only turns its knobs.
    fn loop_fx(&mut self, side: usize, slot: usize, new: bool) {
        let f = self.deck.fx(side, slot).clone();
        let Some(x) = find(&f.kind) else { return };
        let p = x.params(&f.own);
        if new { let proc = x.make(&p, self.sr, self.deck.s.cfg.bpm as f32); self.loop_do(Do::Fx { side, slot, proc }); let on = self.deck.pressed[side][slot]; self.loop_do(Do::Press { side, slot, on }); } else { self.loop_do(Do::Knobs { side, slot, params: Box::new(p) }); }
    }
    fn loop_bank(&mut self, side: usize, b: usize) { self.deck.s.bank[side] = b; self.deck.pressed[side] = [false; 4]; for slot in 0..4 { self.loop_fx(side, slot, true); } }
    fn loop_press(&mut self, side: usize, slot: usize) {
        let hold = self.deck.fx(side, slot).hold;
        let on = hold || !self.deck.pressed[side][slot];
        if hold { self.deck.held = Some((side, slot)); }
        self.deck.pressed[side][slot] = on; self.deck.near[side] = slot;
        self.loop_do(Do::Press { side, slot, on });
    }
    fn loop_release(&mut self) { if let Some((side, slot)) = self.deck.held.take() { self.deck.pressed[side][slot] = false; self.loop_do(Do::Press { side, slot, on: false }); } }
    fn loop_main(&mut self, i: usize) {
        if self.deck.now.tracks[i].state == State::Empty && self.mic.is_none() && self.deck.s.cfg.from != From::Song { self.fail("The microphone is not on yet."); return; }
        self.deck.last = i; self.loop_do(Do::Main(i));
    }
    fn loop_undo(&mut self) { let i = self.deck.last; self.loop_do(Do::Undo(i)); }
    fn loop_tap(&mut self) {
        let now = Instant::now();
        self.deck.taps.retain(|t| now.duration_since(*t).as_secs_f32() < 2.5);
        self.deck.taps.push(now);
        let n = self.deck.taps.len();
        if n > 1 { let d = now.duration_since(self.deck.taps[0]).as_secs_f64() / (n - 1) as f64; self.deck.s.cfg.follow = false; self.deck.s.cfg.bpm = ((600.0 / d).round() / 10.0).clamp(40.0, 250.0); self.loop_tempo(); }
    }
    /// The keyboard, while the looper is in front. False: not one of its keys.
    pub fn looper_key(&mut self, k: Key, shift: bool) -> bool {
        if let Some(i) = self.deck.learn.take() { if k != Key::Escape { self.loop_learn(i, k); } return true; }
        if self.deck.sheet.is_some() { if k == Key::Escape { self.deck.sheet = None; } return k == Key::Escape; }
        if k == Key::Escape && self.deck.page != Page::Home { self.deck.page = Page::Home; self.deck.sub = 0; return true; }
        if shift && let Some(i) = MAIN.iter().position(|x| *x == k) { self.deck.last = i; self.loop_do(Do::Clear(i)); return true; }
        let Some(i) = (0..BUTTONS.len()).find(|i| self.deck.key(*i) == Some(k)) else { return false };
        self.looper_button(i, true);
        true
    }
    pub fn looper_key_up(&mut self, k: Key) { if let Some((a, b)) = self.deck.held && self.deck.key(10 + a * 4 + b) == Some(k) { self.loop_release(); } }
    /// One of BUTTONS went down or up, from a key, a pad or a pedal.
    pub fn looper_button(&mut self, i: usize, on: bool) {
        if !on { if let Some((a, b)) = self.deck.held && 10 + a * 4 + b == i { self.loop_release(); } return; }
        match i {
            0..5 => self.loop_main(i), 5..10 => { self.deck.last = i - 5; self.loop_do(Do::Stop(i - 5)); }
            10..18 => self.loop_press((i - 10) / 4, (i - 10) % 4),
            18 => self.loop_do(Do::All(None)), 19 => self.loop_undo(), 20 => self.loop_do(Do::Rhythm(None)), 21 => self.loop_tap(), 22 => self.ask_loops(Job::Down),
            23..28 => { self.deck.last = i - 23; self.loop_do(Do::Clear(i - 23)); }
            28..36 => self.loop_bank((i - 28) / 4, (i - 28) % 4),
            36..41 => self.deck.s.tracks[i - 36].fx ^= true,
            41 | 42 => { let s = i - 41; let b = (self.deck.s.bank[s] + 1) % 4; self.loop_bank(s, b); }
            43 => self.loop_memory(1), 44 => self.loop_memory(-1),
            _ => {}
        }
    }
    fn loop_memory(&mut self, d: i32) { let m = &mut self.deck.s.memory; *m = (*m as i32 + d).clamp(1, 99) as usize; }
    /// A key belongs to one button: it moves from the one that had it.
    fn loop_learn(&mut self, i: usize, k: Key) {
        for j in 0..BUTTONS.len() { if j != i && self.deck.key(j) == Some(k) { self.deck.s.keys.insert(j, String::new()); } }
        self.deck.s.keys.insert(i, k.name().into());
        self.deck.tell(format!("{}: {}", BUTTONS[i].0, k.name()));
    }

    // ---- loops that leave the looper ----
    fn ask_loops(&mut self, j: Job) {
        if self.deck.job.is_some() { return; }
        let t = &self.deck.now.tracks;
        if t.iter().any(|t| t.state == State::Rec) { self.fail("Finish recording first."); return; }
        let list: Vec<usize> = (0..TRACKS).filter(|i| t[*i].len > 0 && (!matches!(j, Job::Down) || self.deck.s.down[*i] || *i == self.deck.s.onto)).collect();
        if list.is_empty() || (matches!(j, Job::Down) && list == [self.deck.s.onto]) { self.fail("There are no loops for that yet."); return; }
        self.deck.job = Some((j, list.len(), vec![]));
        for i in list { self.loop_do(Do::Get(i, Box::default())); }
    }
    fn loops_came(&mut self, j: Job, tapes: Vec<(usize, Tape)>) {
        let r = match j {
            Job::Save(n, name) => self.save_loops(n, name, tapes),
            Job::Playlist => self.loops_to_song(tapes),
            Job::Down => {
                let onto = self.deck.s.onto;
                let from: Vec<usize> = tapes.iter().map(|t| t.0).collect();
                let playing = from.iter().any(|i| matches!(self.deck.now.tracks[*i].state, State::Play | State::Dub));
                let list: Vec<(Tape, Set)> = tapes.into_iter().map(|(i, t)| (t, self.deck.s.tracks[i])).collect();
                let t = mix(&list, self.deck.s.cfg.bpm, self.deck.s.cfg.beats, self.sr);
                let s = &mut self.deck.s.tracks[onto];
                *s = Set { level: 0.0, pan: 0.0, reverse: false, speed: 1.0, one_shot: false, ..*s };
                let s = *s;
                self.loop_do(Do::Track(onto, s));
                self.loop_do(Do::Load(onto, Box::new(t), playing));
                // after it, so that the clock never finds nothing playing
                if self.deck.s.empty { for i in from { if i != onto { self.loop_do(Do::Clear(i)); } } }
                self.deck.last = onto;
                self.say(format!("Mixed onto track {}. Undo on each track brings it back.", onto + 1));
                Ok(())
            }
        };
        if let Err(e) = r { self.fail(e); }
    }
    fn save_loops(&mut self, n: usize, name: String, tapes: Vec<(usize, Tape)>) -> Result<(), String> {
        let (dir, new) = (self.deck.dir(n), self.deck.memories.join(format!("{n:02}.new")));
        let e = |e: std::io::Error| e.to_string();
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).map_err(e)?;
        let mut loops: [Option<Loop>; TRACKS] = Default::default();
        for (i, t) in tapes {
            loops[i] = Some(Loop { measures: t.measures, anchor: t.anchor });
            let (l, r): (Vec<f32>, Vec<f32>) = t.frames().into_iter().map(|[a, b]| (a, b)).unzip();
            musico_core::sample::write_wav(&new.join(format!("{}.wav", i + 1)), &l, Some(&r), self.sr as u32)?;
        }
        let m = Memory { name, sr: self.sr, loops, set: self.deck.s.clone() };
        std::fs::write(new.join("loops.json"), serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?).map_err(e)?;
        // the old set goes only when the new one is whole
        if dir.exists() { std::fs::remove_dir_all(&dir).map_err(e)?; }
        std::fs::rename(&new, &dir).map_err(e)?;
        self.deck.look();
        self.say(format!("Saved as {}", self.deck.name(n)));
        Ok(())
    }
    fn load_loops(&mut self, n: usize) -> Result<(), String> {
        let dir = self.deck.dir(n);
        let m: Memory = std::fs::read(dir.join("loops.json")).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())).map_err(|e| format!("This set of loops could not be read: {e}"))?;
        let mut tapes = vec![];
        for (i, l) in m.loops.iter().enumerate() {
            let Some(l) = l else { continue };
            let s = musico_core::sample::decode(&dir.join(format!("{}.wav", i + 1)))?;
            let r = s.r.as_ref().unwrap_or(&s.l);
            let mut x: Vec<[f32; 2]> = s.l.iter().zip(r).map(|(a, b)| [*a, *b]).collect();
            if (s.sr - self.sr).abs() > 1.0 && !x.is_empty() {
                let k = f64::from(s.sr / self.sr);
                x = (0..(x.len() as f64 / k) as usize).map(|i| { let p = i as f64 * k; let (a, f) = (p as usize, p.fract() as f32); let (a, b) = (x[a.min(x.len() - 1)], x[(a + 1).min(x.len() - 1)]); [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f] }).collect();
            }
            tapes.push((i, Tape::new(&x, l.measures, l.anchor)));
        }
        self.loop_do(Do::All(Some(false))); self.loop_do(Do::Rhythm(Some(false))); self.loop_do(Do::Wipe);
        // how this computer is set up stays
        let now = &self.deck.s;
        let mut s = Saved { later: now.later, memory: n, keys: now.keys.clone(), ..m.set };
        s.cfg = musico_core::looper::Config { from: now.cfg.from, monitor: now.cfg.monitor, input: now.cfg.input, out: now.cfg.out, follow: false, ..s.cfg };
        s.fix();
        self.deck.s = s; self.deck.told = None; self.deck.pressed = Default::default();
        for side in 0..2 { for slot in 0..4 { self.loop_fx(side, slot, true); } }
        for (i, t) in tapes { let s = self.deck.s.tracks[i]; self.loop_do(Do::Track(i, s)); self.loop_do(Do::Load(i, Box::new(t), false)); }
        self.say(format!("Opened {}", self.deck.name(n)));
        Ok(())
    }
    /// Another name for a saved set.
    fn name_loops(&mut self, n: usize, name: String) {
        let f = self.deck.dir(n).join("loops.json");
        let r = std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Memory>(&b).map_err(|e| e.to_string())).and_then(|m| serde_json::to_vec_pretty(&Memory { name, ..m }).map_err(|e| e.to_string())).and_then(|b| musico_core::store::write_safely(&f, &b));
        if let Err(e) = r { self.fail(format!("The set could not be renamed: {e}")); }
        self.deck.look();
    }
    fn drop_loops(&mut self, n: usize) { if let Err(e) = std::fs::remove_dir_all(self.deck.dir(n)) { self.fail(format!("The set could not be cleared: {e}")); } self.deck.look(); self.deck.tell(format!("M{n:02} cleared")); }
    fn loops_to_song(&mut self, tapes: Vec<(usize, Tape)>) -> Result<(), String> {
        let (bpm, beats, at) = (self.deck.s.cfg.bpm, self.deck.s.cfg.beats, self.list.mark);
        let media = self.doc.folder.join("media");
        let mut files = vec![];
        for (i, t) in &tapes {
            let f = format!("{}_Loop {}.wav", musico_core::model::uid(), i + 1);
            let (l, r): (Vec<f32>, Vec<f32>) = t.frames().into_iter().map(|[a, b]| (a, b)).unzip();
            musico_core::sample::write_wav(&media.join(&f), &l, Some(&r), self.sr as u32)?;
            files.push((format!("media:{f}"), format!("Loop {}", i + 1), t.len as f64 / f64::from(self.sr)));
        }
        let empty = self.doc.song().playlist.clips.is_empty();
        let differs = (self.doc.song().bpm - bpm).abs() > 0.01;
        self.edit(|d| {
            if empty && differs { d.bpm = bpm; d.sig = f64::from(beats); }
            for (f, n, secs) in &files { d.add_audio(f, n, at, *secs, None, None); }
            d.mode = "song".into();
        });
        self.say(format!("{} in the playlist{}", if files.len() == 1 { "The loop is".into() } else { format!("{} loops are", files.len()) }, if empty && differs { format!(", and the song is at their tempo, {bpm:.2} BPM") } else { String::new() }));
        if !empty && differs { self.fail(format!("The loops are at {bpm:.2} BPM and the song at {:.2}: they will not line up. “Song tempo” in the looper records them in time.", self.doc.song().bpm)); }
        self.wins.open(&self.ctx.clone(), Win::Playlist);
        Ok(())
    }
}

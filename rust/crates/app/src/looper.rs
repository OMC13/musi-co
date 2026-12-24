//! The looper's panel: five tracks, effects on the voice and on the loops, a rhythm, and saved sets of loops.
use crate::app::{App, Ask};
use crate::look::*;
use crate::recorder::level;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::Unit;
use musico_core::engine::Cmd;
use musico_core::fx::rebuild_key;
use musico_core::loopfx::{banks, effects, find};
use musico_core::looper::{Do, End, From, Hold, KITS, Looper, Now, Quant, RHYTHMS, Set, State, TRACKS, Tape, Tell, Wait, mix};
use musico_core::model::Params;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// One of the 16 effects on each side.
#[derive(Clone, Serialize, Deserialize)]
struct Fx { kind: String, #[serde(default)] own: Params, #[serde(default)] hold: bool }
type Banks = [[Fx; 4]; 4];
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Saved { cfg: musico_core::looper::Config, tracks: [Set; TRACKS], fx: [Banks; 2], bank: [usize; 2], /** milliseconds more than the sound card says */ later: f64, memory: usize, down: [bool; TRACKS], onto: usize }
impl Default for Saved {
    fn default() -> Saved {
        let b = |x: &[[String; 4]; 4]| x.clone().map(|b| b.map(|k| Fx { hold: find(&k).is_some_and(|f| f.hold), kind: k, own: Params::new() }));
        Saved { cfg: Default::default(), tracks: Default::default(), fx: [b(&banks().input), b(&banks().tracks)], bank: [0; 2], later: 0.0, memory: 1, down: [true, true, true, true, false], onto: 4 }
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
    told: Option<(musico_core::looper::Config, [Set; TRACKS])>, pressed: [[bool; 4]; 2], held: Option<(usize, usize)>, edit: Option<(usize, usize)>, last: usize, stop_at: Option<(usize, Instant)>,
    taps: Vec<Instant>, job: Option<(Job, usize, Vec<(usize, Tape)>)>, names: Vec<Option<String>>, peaks: [f32; TRACKS],
}
impl Deck {
    pub fn load(own: &Path) -> Deck {
        let file = own.join("looper.json");
        let mut s: Saved = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s.fix();
        Deck { file, memories: own.join("loops"), s, saved: String::new(), on: false, hold: None, now: Now::default(), told: None, pressed: Default::default(), held: None, edit: None, last: 0, stop_at: None, taps: vec![], job: None, names: vec![], peaks: [0.0; TRACKS] }
    }
    fn dir(&self, n: usize) -> PathBuf { self.memories.join(format!("{n:02}")) }
    fn look(&mut self) { self.names = (0..=99).map(|n| std::fs::read(self.dir(n).join("loops.json")).ok().and_then(|b| serde_json::from_slice::<Memory>(&b).ok()).map(|m| m.name)).collect(); }
    fn name(&self, n: usize) -> String { match self.names.get(n) { Some(Some(s)) => format!("{n:02} · {s}"), _ => format!("{n:02} · empty") } }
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
const SIDES: [&str; 2] = ["Voice effects", "Loop effects"];
/// The buttons' keys, by their place.
const MAIN: [Key; TRACKS] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
const STOP: [Key; TRACKS] = [Key::Q, Key::W, Key::E, Key::R, Key::T];
const FX: [[Key; 4]; 2] = [[Key::A, Key::S, Key::D, Key::F], [Key::Z, Key::X, Key::C, Key::V]];
/// Every button with a key, for MIDI pads and pedals.
pub const BUTTONS: [(&str, Key); 23] = [
    ("Track 1", MAIN[0]), ("Track 2", MAIN[1]), ("Track 3", MAIN[2]), ("Track 4", MAIN[3]), ("Track 5", MAIN[4]),
    ("Stop track 1", STOP[0]), ("Stop track 2", STOP[1]), ("Stop track 3", STOP[2]), ("Stop track 4", STOP[3]), ("Stop track 5", STOP[4]),
    ("Voice effect 1", FX[0][0]), ("Voice effect 2", FX[0][1]), ("Voice effect 3", FX[0][2]), ("Voice effect 4", FX[0][3]),
    ("Loop effect 1", FX[1][0]), ("Loop effect 2", FX[1][1]), ("Loop effect 3", FX[1][2]), ("Loop effect 4", FX[1][3]),
    ("Start and stop all", Key::Space), ("Undo", Key::U), ("Rhythm", Key::B), ("Tap the tempo", Key::G), ("Mix the loops down", Key::N),
];
const LEN: [u32; 9] = [0, 1, 2, 3, 4, 6, 8, 12, 16];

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
    fn loop_bank(&mut self, side: usize, b: usize) { self.deck.s.bank[side] = b; self.deck.pressed[side] = [false; 4]; self.deck.edit = None; for slot in 0..4 { self.loop_fx(side, slot, true); } }
    fn loop_press(&mut self, side: usize, slot: usize) {
        let hold = self.deck.fx(side, slot).hold;
        let on = hold || !self.deck.pressed[side][slot];
        if hold { self.deck.held = Some((side, slot)); }
        self.deck.pressed[side][slot] = on;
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
        let at = |v: &[Key]| v.iter().position(|x| *x == k);
        if let Some(i) = at(&MAIN) { if shift { self.deck.last = i; self.loop_do(Do::Clear(i)); } else { self.loop_main(i); } }
        else if let Some(i) = at(&STOP) { self.deck.last = i; self.loop_do(Do::Stop(i)); }
        else if let Some(i) = at(&FX[0]) { self.loop_press(0, i); } else if let Some(i) = at(&FX[1]) { self.loop_press(1, i); }
        else { match k { Key::Space => self.loop_do(Do::All(None)), Key::U => self.loop_undo(), Key::B => self.loop_do(Do::Rhythm(None)), Key::G => self.loop_tap(), Key::N => self.ask_loops(Job::Down), _ => return false } }
        true
    }
    pub fn looper_key_up(&mut self, k: Key) { if let Some((a, b)) = self.deck.held && FX[a][b] == k { self.loop_release(); } }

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
                for i in from { if i != onto { self.loop_do(Do::Clear(i)); } }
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
        let mut s = Saved { later: now.later, memory: n, ..m.set };
        s.cfg = musico_core::looper::Config { from: now.cfg.from, monitor: now.cfg.monitor, input: now.cfg.input, out: now.cfg.out, follow: false, ..s.cfg };
        s.fix();
        self.deck.s = s; self.deck.told = None; self.deck.pressed = Default::default(); self.deck.edit = None;
        for side in 0..2 { for slot in 0..4 { self.loop_fx(side, slot, true); } }
        for (i, t) in tapes { let s = self.deck.s.tracks[i]; self.loop_do(Do::Track(i, s)); self.loop_do(Do::Load(i, Box::new(t), false)); }
        self.say(format!("Opened {}", self.deck.name(n)));
        Ok(())
    }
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

    // ---- the panel ----
    pub fn looper_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let b = body.shrink2(vec2(12.0, 10.0));
        if self.deck.held.is_some() && !ui.input(|i| i.pointer.any_down()) && !ui.input(|i| self.deck.held.is_some_and(|(a, b)| i.key_down(FX[a][b]))) { self.loop_release(); }
        if self.deck.stop_at.is_some() && !ui.input(|i| i.pointer.any_down()) { self.deck.stop_at = None; }

        // the first row: in, tempo, rhythm, out
        let row = Rect::from_min_size(b.min, vec2(b.width(), 58.0));
        sunken(ui.painter(), row, 10);
        let c = row.center().y;
        let mut x = row.left() + 10.0;
        let mut next = |w: f32| { let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height())); x += w + 8.0; r };
        let small = |r: Rect, k: usize| Rect::from_min_size(pos2(r.left(), row.top() + 5.0 + 25.0 * k as f32), vec2(r.width(), 23.0));
        let mut cfg = self.deck.s.cfg;
        let r = next(46.0);
        if let Some(v) = tiny(ui, r, "in", f64::from(cfg.input), &Range::new(-30.0, 12.0, 0.0).unit("dB"), "Voice", t.pulse) { cfg.input = v as f32; }
        let r = next(118.0);
        let names = ["Microphone", "Mic and song", "The song"];
        let from = [From::Mic, From::Mix, From::Song];
        if let Some(i) = pick(ui, small(r, 0), "from", names[from.iter().position(|f| *f == cfg.from).unwrap_or(0)], || names.map(String::from).to_vec()) { cfg.from = from[i]; }
        let m = small(r, 1);
        if btn(ui, Rect::from_min_size(m.min, vec2(72.0, 23.0)), "mon", "Hear me", cfg.monitor).on_hover_text("Hear your voice through its effects. Use headphones.").clicked() { cfg.monitor ^= true; }
        level(ui.painter(), Rect::from_min_max(pos2(m.left() + 78.0, m.top() + 7.0), pos2(m.right(), m.bottom() - 7.0)), if self.mic.is_some() { self.in_levels[0].max(self.in_levels[1]) } else { 0.0 }, true);

        let r = next(96.0).shrink2(vec2(0.0, 8.0));
        crate::top::lcd(ui.painter(), r, "BPM", &format!("{:.2}", cfg.bpm));
        let d = ui.interact(r, ui.scope_id().with("bpm"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical).on_hover_text("Drag to change the tempo");
        let old = cfg.bpm;
        if d.dragged() { let id = d.id.with("a"); let a = ui.data(|x| x.get_temp::<f32>(id)).unwrap_or(0.0) - d.drag_delta().y * 0.35; ui.data_mut(|x| x.insert_temp(id, a.fract())); if a.trunc() != 0.0 { cfg.bpm = (cfg.bpm + f64::from(a.trunc())).round().clamp(40.0, 250.0); cfg.follow = false; } }
        let r = next(92.0);
        let tap = ui.interact(small(r, 0), ui.scope_id().with("tap"), Sense::click()).on_hover_text("Tap the tempo (G)");
        raised(ui.painter(), tap.rect, 6, tap.hovered()); put_in(ui.painter(), tap.rect, Align::Center, "Tap", ui_font(12.0), t.text);
        let tapped = tap.contains_pointer() && ui.input(|i| i.pointer.primary_pressed());
        if btn(ui, small(r, 1), "follow", "Song tempo", cfg.follow).on_hover_text("The song's tempo, and bars that line up with it when it plays").clicked() { cfg.follow ^= true; }

        let r = next(70.0);
        let on = self.deck.now.rhythm && self.deck.now.running;
        let (go, stop) = (btn(ui, small(r, 0), "rhy", "Rhythm", on).on_hover_text("Start and stop the rhythm (B)").clicked(), small(r, 1));
        let bars: Vec<String> = (2..=7).map(|n| format!("{n}/4")).collect();
        if let Some(i) = pick(ui, stop, "beats", &format!("{}/4", cfg.beats), || bars.clone()) { cfg.beats = i as u32 + 2; cfg.follow = false; }
        let r = next(104.0);
        if let Some(i) = pick(ui, small(r, 0), "pat", RHYTHMS[cfg.pattern].0, || RHYTHMS.iter().map(|p| p.0.to_string()).collect()) { cfg.pattern = i; }
        if let Some(i) = pick(ui, small(r, 1), "kit", KITS[cfg.kit].0, || KITS.iter().map(|p| p.0.to_string()).collect()) { cfg.kit = i; }
        let r = next(46.0);
        if let Some(v) = tiny(ui, r, "rl", f64::from(cfg.rhythm), &Range::new(-40.0, 6.0, -6.0).unit("dB"), "Rhythm", t.amber) { cfg.rhythm = v as f32; }
        let r = Rect::from_min_size(pos2(row.right() - 54.0, row.top()), vec2(46.0, row.height()));
        if let Some(v) = tiny(ui, r, "out", f64::from(cfg.out), &Range::new(-40.0, 6.0, 0.0).unit("dB"), "Out", t.accent) { cfg.out = v as f32; }
        // where the clock is
        let r = Rect::from_min_max(pos2(x + 4.0, row.top()), pos2(r.left() - 8.0, row.bottom()));
        if r.width() > 50.0 {
            let n = &self.deck.now;
            let bar = n.measure.floor();
            put_in(ui.painter(), Rect::from_min_size(r.min + vec2(0.0, 8.0), vec2(r.width(), 18.0)), Align::Center, &if n.running { if bar < 0.0 { "Get ready".into() } else { format!("Bar {}", bar + 1.0) } } else { "Stopped".into() }, bold(12.5), if n.running { t.text } else { t.dim });
            let w = (r.width() / cfg.beats as f32).min(20.0);
            let beat = ((n.measure - bar) * f64::from(cfg.beats)) as u32;
            for k in 0..cfg.beats { ui.painter().circle_filled(pos2(r.center().x + (k as f32 - (cfg.beats - 1) as f32 / 2.0) * w, row.bottom() - 17.0), (w * 0.3).min(4.5), if n.running && beat == k { if k == 0 { t.accent } else { t.pulse } } else { t.sink1 }); }
        }
        let _ = c;
        let tempo = old != cfg.bpm;
        self.deck.s.cfg = cfg;
        if tempo { self.loop_tempo(); }
        if tapped { self.loop_tap(); }
        if go { self.loop_do(Do::Rhythm(None)); }

        // the effects
        let y = row.bottom() + 8.0;
        let w = (b.width() - 8.0) / 2.0;
        for side in 0..2 { self.loop_side(ui, Rect::from_min_size(pos2(b.left() + (w + 8.0) * side as f32, y), vec2(w, 92.0)), side); }
        // the bottom row, then the tracks between
        let foot = Rect::from_min_max(pos2(b.left(), b.bottom() - 34.0), b.max);
        let mid = Rect::from_min_max(pos2(b.left(), y + 100.0), pos2(b.right(), foot.top() - 8.0));
        if let Some((side, slot)) = self.deck.edit { self.loop_edit(ui, mid, side, slot); }
        else { let w = (mid.width() + 8.0) / TRACKS as f32; for i in 0..TRACKS { self.loop_track(ui, Rect::from_min_size(pos2(mid.left() + w * i as f32, mid.top()), vec2(w - 8.0, mid.height())), i); } }
        self.loop_foot(ui, foot);
    }
    fn loop_side(&mut self, ui: &mut Ui, r: Rect, side: usize) {
        let t = th();
        sunken(ui.painter(), r, 10);
        let r = r.shrink2(vec2(10.0, 7.0));
        put(ui.painter(), pos2(r.left() + 2.0, r.top() + 10.0), Align2::LEFT_CENTER, SIDES[side], bold(12.5), t.text);
        for b in 0..4 {
            let q = Rect::from_min_size(pos2(r.right() - 26.0 * (4 - b) as f32, r.top()), vec2(23.0, 20.0));
            if btn(ui, q, ("bank", side, b), &format!("{}", b + 1), self.deck.s.bank[side] == b).on_hover_text(format!("Four more effects: bank {}", b + 1)).clicked() && self.deck.s.bank[side] != b { self.loop_bank(side, b); }
        }
        let w = (r.width() + 6.0) / 4.0;
        for slot in 0..4 {
            let q = Rect::from_min_size(pos2(r.left() + w * slot as f32, r.top() + 26.0), vec2(w - 6.0, r.height() - 26.0));
            let f = self.deck.fx(side, slot).clone();
            let on = self.deck.pressed[side][slot];
            let x = ui.interact(q, ui.scope_id().with(("fx", side, slot)), Sense::click_and_drag());
            if on { shade(ui.painter(), q, 8, t.accent2, t.accent); } else { raised(ui.painter(), q, 8, x.hovered()); }
            ui.painter().rect_stroke(q, 8, Stroke::new(1.0, if self.deck.edit == Some((side, slot)) { t.accent } else { t.line }), StrokeKind::Outside);
            let ink = if on { t.ink } else { t.text };
            put_in(ui.painter(), Rect::from_min_size(q.min + vec2(6.0, 6.0), vec2(q.width() - 26.0, 18.0)), Align::Min, find(&f.kind).map_or("", |x| x.label.as_str()), bold(11.5), ink);
            put(ui.painter(), pos2(q.left() + 6.0, q.bottom() - 11.0), Align2::LEFT_CENTER, &format!("{}{}", FX[side][slot].name(), if f.hold { " · hold" } else { "" }), ui_font(10.0), if on { t.ink } else { t.dim });
            let g = Rect::from_center_size(pos2(q.right() - 13.0, q.top() + 14.0), Vec2::splat(20.0));
            let e = ui.interact(g, ui.scope_id().with(("ed", side, slot)), Sense::click()).on_hover_text("Choose the effect and turn its knobs");
            icon(ui.painter(), g.center(), 13.0, "gear", if e.hovered() { t.text } else if on { t.ink } else { t.muted });
            if e.clicked() || x.secondary_clicked() { self.deck.edit = if self.deck.edit == Some((side, slot)) { None } else { Some((side, slot)) }; }
            else if x.contains_pointer() && !e.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) { self.loop_press(side, slot); }
        }
    }
    fn loop_edit(&mut self, ui: &mut Ui, r: Rect, side: usize, slot: usize) {
        let t = th();
        sunken(ui.painter(), r, 10);
        let r = r.shrink(12.0);
        let f = self.deck.fx(side, slot).clone();
        put(ui.painter(), pos2(r.left() + 2.0, r.top() + 13.0), Align2::LEFT_CENTER, &format!("{}, {}", SIDES[side], FX[side][slot].name()), bold(13.0), t.text);
        let q = Rect::from_min_size(pos2(r.left() + 150.0, r.top()), vec2(190.0, 26.0));
        let resp = ui.interact(q, ui.scope_id().with("kind"), Sense::click());
        raised(ui.painter(), q, 6, resp.hovered());
        put_in(ui.painter(), q.shrink2(vec2(9.0, 0.0)), Align::Min, find(&f.kind).map_or("", |x| x.label.as_str()), ui_font(12.5), t.text);
        let mut kind = None;
        Popup::menu(&resp).show(|ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let mut g = "";
            for (k, x) in effects() { if x.group != g { g = &x.group; ui.label(RichText::new(g).size(10.5).color(th().dim)); } if ui.selectable_label(*k == f.kind, &x.label).clicked() { kind = Some(k.clone()); ui.close(); } }
        }));
        if let Some(k) = kind { let hold = find(&k).is_some_and(|x| x.hold); *self.deck.fx(side, slot) = Fx { kind: k, own: Params::new(), hold }; self.loop_fx(side, slot, true); return; }
        for (i, (n, hold)) in [("On and off", false), ("While held", true)].into_iter().enumerate() {
            if btn(ui, Rect::from_min_size(pos2(q.right() + 10.0 + 92.0 * i as f32, r.top()), vec2(88.0, 26.0)), ("hold", i), n, f.hold == hold).clicked() { self.deck.fx(side, slot).hold = hold; }
        }
        if btn(ui, Rect::from_min_size(pos2(r.right() - 70.0, r.top()), vec2(70.0, 26.0)), "done", "Done", true).clicked() { self.deck.edit = None; }
        let Some(x) = find(&f.kind) else { return };
        let u = Unit { label: String::new(), color: String::new(), about: String::new(), family: String::new(), group: String::new(), glyph: String::new(), defs: x.knobs(), presets: Default::default(), defaults: Default::default() };
        let p = x.params(&f.own);
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), r.top() + 36.0), r.max)));
        let mut new = vec![];
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| { let a = ui.available_rect_before_wrap(); new = self.controls(ui, a, &u, &p, t.accent); });
        if !new.is_empty() {
            let base = |p: &Params| rebuild_key("reverb", p);
            self.deck.fx(side, slot).own.extend(new);
            let own = self.deck.fx(side, slot).own.clone();
            // a reverb of another size has to be built again
            let big = p.contains_key("decay") && base(&p) != base(&x.params(&own));
            self.loop_fx(side, slot, big);
        }
    }
    fn loop_track(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        let t = th();
        sunken(ui.painter(), r, 10);
        let n = self.deck.now.tracks[i];
        let mut s = self.deck.s.tracks[i];
        let r = r.shrink(9.0);
        let (red, green) = (hex("#FF3B30"), hex("#35D46A"));
        let (color, say) = match (n.wait, n.state) {
            (Some(Wait::Rec), _) => (red, "Wait for the bar".to_string()), (Some(Wait::Play), _) => (green, "Wait for the bar".into()), (Some(Wait::Stop), _) => (green, "Stops at its end".into()),
            (_, State::Rec) if n.ending => (red, "To the bar".into()), (_, State::Rec) => (red, format!("{:.1} s", n.rec)), (_, State::Dub) => (t.amber, if s.replace { "Replace" } else { "Overdub" }.into()),
            (_, State::Play) => (green, String::new()), (_, State::Stop) => (mix_c(green), String::new()), _ => (t.dim, "Empty".into()),
        };
        let say = if say.is_empty() { if n.measures > 0 { format!("{} bar{}", n.measures, if n.measures == 1 { "" } else { "s" }) } else { format!("{:.1} s", n.len as f32 / self.sr) } } else { say };
        put(ui.painter(), pos2(r.left() + 2.0, r.top() + 10.0), Align2::LEFT_CENTER, &format!("{}", i + 1), bold(15.0), if self.deck.last == i { t.accent } else { t.text });
        put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 16.0, r.top()), pos2(r.right() - 26.0, r.top() + 20.0)), Align::Center, &say, ui_font(11.5), if n.state == State::Empty { t.dim } else { t.muted });
        let g = icon_btn(ui, Rect::from_min_size(pos2(r.right() - 24.0, r.top() - 1.0), vec2(24.0, 22.0)), ("set", i), "gear", false, "How this track records and plays");
        Popup::menu(&g).style(style::StyleModifier::default()).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| track_menu(ui, &mut s));

        // the big button in its ring
        let fader_w = 30.0;
        let area = Rect::from_min_max(pos2(r.left(), r.top() + 26.0), pos2(r.right() - fader_w - 4.0, r.bottom() - 34.0));
        let (c, rad) = (area.center(), (area.width().min(area.height()) / 2.0 - 1.0).max(24.0));
        let start = -std::f32::consts::FRAC_PI_2;
        arc(ui.painter(), c, rad - 4.0, 0.0, std::f32::consts::TAU, Stroke::new(6.0, t.sink1));
        if n.len > 0 || n.state == State::Rec { arc(ui.painter(), c, rad - 4.0, start, start + std::f32::consts::TAU * n.pos.clamp(0.004, 1.0), Stroke::new(6.0, color)); }
        let inner = Rect::from_center_size(c, Vec2::splat((rad - 12.0) * 2.0));
        let x = ui.interact(inner, ui.scope_id().with(("main", i)), Sense::click_and_drag()).on_hover_text(format!("Record, then play or add a layer ({})", i + 1));
        let blink = n.wait.is_some() && ui.input(|i| i.time * 4.0) as i64 % 2 == 0;
        let lit = matches!(n.state, State::Rec | State::Dub | State::Play) && n.wait.is_none() || blink;
        let k = if lit { 0.75 } else { 0.1 } + if x.hovered() { 0.08 } else { 0.0 } + self.deck.peaks[i].min(1.0) * 0.15;
        shade(ui.painter(), inner, (inner.width() / 2.0).min(255.0) as u8, mix_two(t.raise1, color, k), mix_two(t.raise2, color, k * 0.85));
        ui.painter().circle_stroke(c, inner.width() / 2.0, Stroke::new(1.0, t.line));
        icon(ui.painter(), c, (rad * 0.42).clamp(14.0, 34.0), match n.state { State::Empty | State::Dub => "rec", State::Rec | State::Stop => "play", State::Play => "plus" }, if lit { t.ink } else if n.state == State::Empty { red } else { t.text });
        if x.contains_pointer() && (x.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())) { self.loop_main(i); }

        let f = Rect::from_min_max(pos2(r.right() - fader_w, r.top() + 26.0), pos2(r.right(), r.bottom() - 34.0));
        meter(ui.painter(), Rect::from_min_max(pos2(f.left() - 1.0, f.top() + 6.0), pos2(f.left() + 4.0, f.bottom() - 6.0)), self.deck.peaks[i]);
        if let Some(v) = fader(ui, Rect::from_min_max(pos2(f.left() + 6.0, f.top()), f.max), ("lv", i), f64::from(s.level), &Range::new(-60.0, 6.0, 0.0).unit("dB"), "Level") { s.level = v as f32; }

        let w = (r.width() - 8.0) / 3.0;
        let q = |k: usize| Rect::from_min_size(pos2(r.left() + (w + 4.0) * k as f32, r.bottom() - 27.0), vec2(w, 27.0));
        let st = ui.interact(q(0), ui.scope_id().with(("stop", i)), Sense::click_and_drag()).on_hover_text(format!("Stop ({}). Hold it to clear the track.", STOP[i].name()));
        raised(ui.painter(), q(0), 6, st.hovered());
        put_in(ui.painter(), q(0), Align::Center, "Stop", ui_font(12.0), t.text);
        if st.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) { self.deck.last = i; self.loop_do(Do::Stop(i)); self.deck.stop_at = Some((i, Instant::now())); }
        if btn(ui, q(1), ("clr", i), "Clear", false).on_hover_text(format!("Shift+{}. Undo brings it back.", i + 1)).clicked() { self.deck.last = i; self.loop_do(Do::Clear(i)); }
        if btn(ui, q(2), ("tfx", i), "FX", s.fx).on_hover_text("Through the loop effects").clicked() { s.fx ^= true; }
        self.deck.s.tracks[i] = s;
    }
    fn loop_foot(&mut self, ui: &mut Ui, r: Rect) {
        let t = th();
        let mut x = r.left();
        let mut next = |w: f32| { let q = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())); x += w + 7.0; q };
        let busy = self.deck.now.tracks.iter().any(|t| matches!(t.state, State::Rec | State::Dub | State::Play));
        if btn(ui, next(128.0), "all", if busy { "Stop all" } else { "Start all" }, busy).on_hover_text("Every track together (Space)").clicked() { self.loop_do(Do::All(None)); }
        let n = self.deck.now.tracks[self.deck.last];
        let u = next(84.0);
        if btn(ui, u, "undo", if n.redo { "Redo" } else { "Undo" }, false).on_hover_text(format!("The last thing done to track {} (U)", self.deck.last + 1)).clicked() { self.loop_undo(); }

        let d = btn(ui, next(96.0), "down", "Mix down…", false).on_hover_text("Several tracks onto one (N does it again)");
        let mut go = false;
        Popup::menu(&d).style(style::StyleModifier::default()).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(190.0);
            let s = &mut self.deck.s;
            ui.label(RichText::new("Mix these").color(t.muted));
            ui.horizontal(|ui| for (i, on) in s.down.iter_mut().enumerate() { ui.toggle_value(on, format!(" {} ", i + 1)); });
            ui.label(RichText::new("onto track").color(t.muted));
            ui.horizontal(|ui| for i in 0..TRACKS { if ui.selectable_label(s.onto == i, format!(" {} ", i + 1)).clicked() { s.onto = i; } });
            if ui.button("Mix them").clicked() { go = true; ui.close(); }
        });
        if go { self.ask_loops(Job::Down); }
        if btn(ui, next(104.0), "list", "To playlist", false).on_hover_text("Puts the loops in the song, at the marker").clicked() { self.ask_loops(Job::Playlist); }
        let o = btn(ui, next(88.0), "how", "Recording", false).on_hover_text("When loops begin and end");
        Popup::menu(&o).style(style::StyleModifier::default()).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(230.0);
            let s = &mut self.deck.s;
            ui.label(RichText::new("Start and stop").color(t.muted));
            for (q, n) in [(Quant::Measure, "on the bar"), (Quant::Loop, "with the longest loop"), (Quant::Off, "at once")] { ui.radio_value(&mut s.cfg.quant, q, n); }
            ui.separator();
            ui.label(RichText::new("After recording").color(t.muted));
            ui.radio_value(&mut s.cfg.then_play, false, "go on to a new layer"); ui.radio_value(&mut s.cfg.then_play, true, "only play");
            ui.separator();
            ui.checkbox(&mut s.cfg.first_sets, "The first loop sets the tempo");
            ui.checkbox(&mut s.cfg.count_in, "Count one bar before recording");
            ui.horizontal(|ui| { ui.add(DragValue::new(&mut s.later).range(-100.0..=300.0).speed(0.5).suffix(" ms")); ui.label("loops come late").on_hover_text("If your loops play behind the beat you sang to, raise this; if ahead, lower it."); });
        });

        // saved sets
        let m = self.deck.s.memory;
        let right = |w: f32, off: f32| Rect::from_min_size(pos2(r.right() - off - w, r.top()), vec2(w, r.height()));
        let have = self.deck.names.get(m).is_some_and(Option::is_some);
        if btn(ui, right(56.0, 0.0), "msave", "Save", false).on_hover_text("Saves these loops and their effects").clicked() {
            let name = self.deck.names.get(m).cloned().flatten().unwrap_or_else(|| format!("Loops {m}"));
            if self.deck.now.tracks.iter().all(|t| t.len == 0) { self.fail("There are no loops to save yet."); }
            else { self.ask = Some(Ask::Name(if have { format!("Replace set {m:02}? Its loops will be gone.") } else { "Name of this set of loops".into() }, name, Box::new(move |a, s| a.ask_loops(Job::Save(m, s))))); }
        }
        if btn(ui, right(56.0, 62.0), "mopen", "Open", false).on_hover_text("Opens the set shown here").clicked() {
            if !have { self.fail("This set is empty."); }
            else if self.deck.now.tracks.iter().all(|t| t.len == 0) { if let Err(e) = self.load_loops(m) { self.fail(e); } }
            else { self.ask = Some(Ask::Sure("Open these loops?".into(), "They replace the loops that are in the looper now.".into(), Box::new(move |a| if let Err(e) = a.load_loops(m) { a.fail(e); }))); }
        }
        let q = Rect::from_min_max(pos2((r.right() - 124.0 - 190.0).max(x), r.top()), pos2(r.right() - 124.0, r.bottom()));
        if q.width() > 60.0 { let now = self.deck.name(m); let mut hit = None; { let d = &self.deck; if let Some(i) = pick(ui, q, "mem", &now, || (1..=99).map(|n| d.name(n)).collect()) { hit = Some(i + 1); } } if let Some(n) = hit { self.deck.s.memory = n; } }
    }
}
fn mix_two(a: Color32, b: Color32, k: f32) -> Color32 { crate::look::mix(a, b, k.clamp(0.0, 1.0)) }
fn mix_c(c: Color32) -> Color32 { mix_two(c, th().dim, 0.6) }
/// A knob with its name, for one row.
fn tiny(ui: &mut Ui, r: Rect, id: &str, v: f64, rg: &Range, name: &str, c: Color32) -> Option<f64> {
    put_in(ui.painter(), Rect::from_min_size(pos2(r.left() - 4.0, r.bottom() - 17.0), vec2(r.width() + 8.0, 13.0)), Align::Center, name, ui_font(10.5), th().muted);
    knob(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 23.0), Vec2::splat(36.0)), id, v, rg, name, c)
}
fn track_menu(ui: &mut Ui, s: &mut Set) {
    ui.set_width(250.0);
    let h = |ui: &mut Ui, n: &str| { ui.label(RichText::new(n).color(th().muted)); };
    h(ui, "Plays");
    ui.horizontal(|ui| { ui.toggle_value(&mut s.reverse, "Backwards"); ui.toggle_value(&mut s.one_shot, "Once"); });
    ui.horizontal(|ui| for (v, n) in [(0.5, "Half speed"), (1.0, "Normal"), (2.0, "Double")] { ui.selectable_value(&mut s.speed, v, n); });
    ui.horizontal(|ui| { ui.label("Pan"); ui.add(Slider::new(&mut s.pan, -1.0..=1.0).show_value(false)); });
    ui.separator();
    h(ui, "Records");
    ui.horizontal(|ui| { ui.selectable_value(&mut s.replace, false, "New layers add"); ui.selectable_value(&mut s.replace, true, "replace"); });
    if !s.replace { ui.horizontal(|ui| { ui.label("Old layers keep"); let mut k = s.keep * 100.0; if ui.add(Slider::new(&mut k, 0.0..=100.0).suffix("%").fixed_decimals(0)).changed() { s.keep = k / 100.0; } }); }
    ui.horizontal(|ui| { ui.label("Length"); ComboBox::from_id_salt("len").selected_text(bars(s.measures)).show_ui(ui, |ui| for n in LEN { ui.selectable_value(&mut s.measures, n, bars(n)); }); });
    ui.checkbox(&mut s.sync, "In time with the others");
    ui.checkbox(&mut s.input, "Your voice"); ui.checkbox(&mut s.others, "What the other tracks play");
    ui.separator();
    h(ui, "Starts and stops");
    ui.horizontal(|ui| { ui.checkbox(&mut s.fade, "Fade in"); if s.fade { ui.add(DragValue::new(&mut s.fade_in).range(0.1..=20.0).speed(0.05).suffix(" s")); } });
    ui.horizontal(|ui| { for (v, n) in [(End::Now, "Stops at once"), (End::Fade, "fades"), (End::Loop, "at its end")] { ui.selectable_value(&mut s.end, v, n); } });
    if s.end == End::Fade { ui.horizontal(|ui| { ui.label("Fade out"); ui.add(DragValue::new(&mut s.fade_out).range(0.1..=20.0).speed(0.05).suffix(" s")); }); }
}
fn bars(n: u32) -> String { match n { 0 => "until the button".into(), 1 => "1 bar".into(), n => format!("{n} bars") } }

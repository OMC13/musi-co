//! The state of the window, what every part of it can do to the song, and the keyboard.
use crate::audio::{Audio, Lists, News, Pick, Recorder, Want};
use crate::look::{self, th};
use crate::windows::{Wins, Win};
use eframe::egui::*;
use musico_core::defs::{Template, instrument};
use musico_core::engine::{Cmd, Remote};
use musico_core::model::*;
use musico_core::packs;
use musico_core::plan::Planner;
use serde_json::{Map, Value};
use musico_core::sample::Bank;
use musico_core::store::{Dirs, Doc, Settings};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool { Draw, Paint, Delete, Mute }

/// What can be dragged out of the browser.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag { Sound(String), Inst(String, String), Fx(String), Pattern(String) }

pub enum Ask {
    /// A name for something: title, text, what to do with it.
    Name(String, String, Box<dyn FnOnce(&mut App, String)>),
    /// The song has changes: save them before going on?
    Unsaved(Box<dyn FnOnce(&mut App)>),
    Recover,
    /// What the record button should record.
    Record,
    Sure(String, String, Box<dyn FnOnce(&mut App)>),
    /// Something to read: title, paragraphs, buttons. The first button also closes it.
    Tell(String, Vec<String>, Vec<(&'static str, Box<dyn FnOnce(&mut App)>)>),
}
pub struct Export { rx: mpsc::Receiver<Result<(PathBuf, Vec<String>, Option<musico_core::mix::Mastered>), String>>, pub part: Arc<AtomicU32> }

pub struct App {
    pub ctx: Context, pub dirs: Dirs, pub set: Settings, pub doc: Doc, pub bank: Bank, pub audio: Audio, pub want: Want, pub lists: Lists,
    pub vst: crate::vst::Host, pub shown: HashSet<String>, pub remote: Option<Remote>, pub planner: Planner, pub sr: f32, pub device: String, pub buffer: u32, pub mic: Option<String>, pub trouble: Option<String>,
    synced: (u64, u64), sync_at: Instant, kept: Instant, changed: Option<Instant>,
    pub wins: Wins, pub browser: crate::browser::Browser, pub roll: crate::piano::Roll, pub list: crate::playlist::List, pub rack: crate::rack::Rack,
    pub ch: String, pub ins: usize, pub tool: Tool, pub snap: usize, pub typing: bool, pub octave: i32, pub metro: bool, pub copilot: usize, pub pane: &'static str, pub mic_check: Option<Instant>,
    pub held: HashMap<Key, (u32, i32)>, pub hint: String, pub hint_at: Option<Rect>, pub spot: Option<(Pos2, crate::menus::Spot, bool)>, pub arrange: bool, pub toasts: Vec<(String, bool, Instant)>, pub ask: Option<Ask>,
    pub rec: Option<Recorder>, pub recording: bool, rec_mic: bool, pub rec_since: Option<Instant>, pub opening: bool, inputs: Option<Arc<[AtomicU32; 2]>>, pub in_levels: [f32; 2], pub in_peaks: [f32; 2], rec_notes: HashMap<i32, (String, f64, f32)>, pub export: Option<Export>, pub projects: crate::projects::Projects, pub voice: crate::voice::Voice, pub deck: crate::looper::Deck, pub sounds: crate::sounds::Sounds, pub agents: crate::mcp::Agents, pub assist: crate::assist::Assist, pub update: crate::update::Update, pub midi: crate::midi::Midi, pub cloud: crate::cloud::Cloud, pub pads: crate::pads::Pads, pub shelf: crate::shelf::Shelf, pub eyes: crate::viz::Eyes,
    pub peaks: HashMap<String, Arc<Vec<f32>>>, pub levels: Vec<[f32; 2]>, pub ch_levels: Vec<f32>, pub shot: Option<(PathBuf, u32)>, shot_done: Arc<AtomicBool>, cost: Vec<f32>, pub quitting: bool,
}

pub const SNAPS: [(&str, f64); 7] = [("Bar", 4.0), ("Beat", 1.0), ("1/2 beat", 0.5), ("1/4 beat (step)", 0.25), ("1/8 beat", 0.125), ("1/3 beat", 1.0 / 3.0), ("None", 0.0)];
/// The computer's keys as a piano: two rows, as in FL Studio.
const KEYS: [(Key, i32); 29] = [(Key::Z, 0), (Key::S, 1), (Key::X, 2), (Key::D, 3), (Key::C, 4), (Key::V, 5), (Key::G, 6), (Key::B, 7), (Key::H, 8), (Key::N, 9), (Key::J, 10), (Key::M, 11), (Key::Comma, 12), (Key::Period, 14), (Key::Slash, 16),
    (Key::Q, 12), (Key::Num2, 13), (Key::W, 14), (Key::Num3, 15), (Key::E, 16), (Key::R, 17), (Key::Num5, 18), (Key::T, 19), (Key::Num6, 20), (Key::Y, 21), (Key::Num7, 22), (Key::U, 23), (Key::I, 24), (Key::O, 26)];

/// An effect of Musi-Co's own, or a plugin (see `Found::key`).
pub fn new_fx(k: &str) -> Fx { crate::vst::unkey(k).map_or_else(|| Fx::new(k), |(name, path)| Fx::plugin(path, name)) }
/// More folders with plugins, chosen in the settings.
pub fn folders(set: &Settings) -> Vec<PathBuf> { set.v.get("plugin_folders").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect() }

impl App {
    pub fn new(cc: &eframe::CreationContext, dirs: Dirs) -> App {
        let ctx = cc.egui_ctx.clone();
        look::fonts(&ctx);
        ctx.add_plugin(crate::bidi::Bidi);
        let set = Settings::load(&dirs);
        look::set_theme(&ctx, if set.get("theme").is_empty() { "musico" } else { set.get("theme") }, Color32::from_hex(set.get("accent")).ok());
        ctx.options_mut(|o| { o.zoom_with_keyboard = false; });
        if let Some(z) = set.num("zoom") { ctx.set_zoom_factor(z as f32); }
        let last = Path::new(set.get("last")).to_path_buf();
        let mut toasts = vec![];
        let doc = if set.get("last").is_empty() { None } else { Doc::open(&last).map_err(|e| toasts.push((e, true, Instant::now()))).ok() };
        let doc = doc.or_else(|| Doc::create(&dirs, Song::new("Untitled", 130.0)).map_err(|e| toasts.push((e, true, Instant::now()))).ok())
            // not even a folder can be made: work in a temporary one, and say so
            .unwrap_or_else(|| Doc::create(&Dirs { own: std::env::temp_dir().join("Musi-Co"), old: dirs.old.clone() }, Song::new("Untitled", 130.0)).expect("a temporary folder"));
        let want = Want { asio: set.get("driver") == "asio", out: set.get(if set.get("driver") == "asio" { "asio" } else { "out" }).into(), mic_on: set.flag("mic_on"), mic: set.get("mic").into(),
            pick: match set.get("mic_in") { "2" => Pick::Second, "1+2" => Pick::Both, _ => Pick::First }, rate: set.num("rate").unwrap_or(0.0) as u32, buffer: set.num("buffer").unwrap_or(0.0) as u32 };
        let wake = { let c = ctx.clone(); move || c.request_repaint() };
        let audio = Audio::start(wake);
        audio.open(want.clone());
        audio.list();
        let wins = Wins::load(&set);
        let shot = std::env::var_os("MUSICO_SHOT").map(|p| (PathBuf::from(p), std::env::var("MUSICO_SHOT_AFTER").ok().and_then(|v| v.parse().ok()).unwrap_or(60)));
        let vst = { let c = ctx.clone(); let mut f = folders(&set); f.push(dirs.own.join("plugins")); crate::vst::Host::new(dirs.own.join("plugins.json"), f, move || c.request_repaint()) };
        let midi = { let c = ctx.clone(); crate::midi::Midi::start(set.get("looper_pads"), move || c.request_repaint()) };
        let agents = { let c = ctx.clone(); crate::mcp::Agents::start(&dirs, move || c.request_repaint()) };
        let ctx2 = ctx.clone();
        let mut a = App { vst, shown: HashSet::new(), ctx, bank: Bank::new(), audio, want, lists: Lists::default(), remote: None, planner: Planner::new(48000.0), sr: 48000.0, device: "Starting…".into(), buffer: 0, mic: None, trouble: None,
            synced: (0, 0), sync_at: Instant::now(), kept: Instant::now(), changed: None, wins, browser: crate::browser::Browser::new(&ctx2, &dirs, &set), roll: Default::default(), list: Default::default(), rack: Default::default(),
            ch: String::new(), ins: 1, tool: Tool::Draw, snap: set.num("snap").map_or(3, |x| (x as usize).min(SNAPS.len() - 1)), typing: !set.flag("typing_off"), octave: set.num("octave").map_or(4, |x| (x as i32).clamp(0, 8)), metro: set.flag("metronome"), copilot: 0, pane: "General", mic_check: None, held: HashMap::new(), hint: String::new(), hint_at: None, spot: None, arrange: false, toasts, ask: None, rec: None, recording: false, rec_mic: false, rec_since: None, opening: true, inputs: None, in_levels: [0.0; 2], in_peaks: [0.0; 2], rec_notes: HashMap::new(), export: None, projects: Default::default(), voice: crate::voice::Voice::load(dirs.own.join("voicelive.json")), deck: crate::looper::Deck::load(&dirs.own), sounds: crate::sounds::Sounds::new(), agents, assist: Default::default(), update: Default::default(), midi, cloud: Default::default(), pads: Default::default(), shelf: Default::default(), eyes: Default::default(),
            shot_done: Default::default(), cost: vec![], peaks: HashMap::new(), levels: vec![[0.0; 2]; 128], ch_levels: vec![0.0; 128], shot, quitting: false, dirs, set, doc };
        a.bank.set_fetch(Arc::new(|u: &str, p: &Path| crate::net::file(u, p, |_, _| {})));
        a.opened();
        if a.shot.is_none() && a.ask.is_none() && !a.set.flag("library_hidden") { a.library(); }
        a
    }

    pub fn song(&self) -> Arc<Song> { self.doc.song().clone() }
    /// Changes the song. While the mouse button is down, everything until it is let go is one step to undo.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Song) -> R) -> R {
        if self.ctx.input(|i| i.pointer.any_down()) { self.doc.begin(); }
        self.doc.edit(f)
    }
    pub fn send(&mut self, c: Cmd) { if let Some(r) = &mut self.remote { r.send(c); } }
    pub fn say(&mut self, s: impl Into<String>) { self.toasts.push((s.into(), false, Instant::now())); }
    pub fn fail(&mut self, s: impl Into<String>) { self.toasts.push((s.into(), true, Instant::now())); }
    pub fn playing(&self) -> bool { self.remote.as_ref().is_some_and(|r| r.shared.playing.load(Ordering::Relaxed)) }
    pub fn pos(&self) -> f64 { self.remote.as_ref().map_or(0.0, |r| r.shared.pos()) }
    pub fn snap_beats(&self) -> f64 { let s = SNAPS[self.snap].1; if self.snap == 0 { self.doc.song().sig } else { s } }
    /// `b` on the grid at or before it (Alt: exactly where it is).
    pub fn snapped(&self, b: f64) -> f64 { let s = self.snap_beats(); if s <= 0.0 || self.ctx.input(|i| i.modifiers.alt) { b } else { (b / s + 1e-6).floor() * s } }
    pub fn rounded(&self, b: f64) -> f64 { let s = self.snap_beats(); if s <= 0.0 || self.ctx.input(|i| i.modifiers.alt) { b } else { (b / s).round() * s } }

    // ---- songs ----
    /// After another song was opened.
    fn opened(&mut self) {
        self.bank.set_roots(self.dirs.roots(&self.doc.folder));
        self.bank.retry();
        let f = self.doc.folder.to_string_lossy().into_owned();
        self.set.set("last", f);
        let s = self.song();
        self.ch = s.channels.first().map(|c| c.id.clone()).unwrap_or_default();
        self.ins = 1; self.roll.sel.clear(); self.list.sel.clear(); self.rack.sel.clear(); self.spot = None; self.peaks.clear();
        self.wins.close_devices();
        self.synced = (0, 0);
        self.voice_note_end(None);
        self.recording = false;
        self.send(Cmd::Stop); self.send(Cmd::Seek(0.0)); self.send(Cmd::Record(false));
        if self.doc.recovery { self.ask = Some(Ask::Recover); }
        self.ctx.send_viewport_cmd(ViewportCommand::Title(format!("{} · Musi-Co", s.name)));
    }
    /// Does `f` now, or after asking what to do with unsaved changes.
    pub fn leave(&mut self, f: impl FnOnce(&mut App) + 'static) { if self.doc.dirty() { self.ask = Some(Ask::Unsaved(Box::new(f))); } else { f(self); } }
    pub fn take(&mut self, d: Result<Doc, String>) { match d { Ok(d) => { self.doc = d; self.opened(); self.projects.open = false; } Err(e) => self.fail(e) } }
    pub fn open_song(&mut self, l: musico_core::library::Listed) { self.leave(move |a| { let d = if l.old { Doc::import_old(&a.dirs, &l.folder) } else { Doc::open(&l.folder) }; if l.old && d.is_ok() { a.say(format!("“{}” was copied here from the installed Musi-Co. The original was not changed.", l.name)); } a.take(d); }); }
    pub fn save(&mut self) { self.vst.save_now(); self.sync(); match self.doc.save() { Ok(()) => self.say("Saved"), Err(e) => self.fail(e) } }
    pub fn open_file(&mut self) { if let Some(f) = rfd::FileDialog::new().add_filter("Musi-Co song", &["musico"]).pick_file() { self.import(&f); } }
    pub fn import(&mut self, f: &Path) {
        let f = f.to_path_buf();
        if f.extension().is_some_and(|x| x.eq_ignore_ascii_case("musico")) { self.leave(move |a| { let d = Doc::import_file(&a.dirs, &f); a.take(d); }); } else { self.add_sound_file(&f, None); }
    }
    pub fn save_file(&mut self) {
        let n = self.doc.song().name.clone();
        if let Some(f) = rfd::FileDialog::new().add_filter("Musi-Co song", &["musico"]).set_file_name(format!("{n}.musico")).save_file() {
            self.vst.save_now(); self.sync();
            match self.doc.export_file(&f, &self.dirs) { Ok(()) => self.say(format!("Saved to {}", f.display())), Err(e) => self.fail(e) }
        }
    }
    pub fn rename_song(&mut self) { let n = self.doc.song().name.clone(); self.ask = Some(Ask::Name("Rename the song".into(), n, Box::new(|a, s| { a.edit(|d| d.name = s.clone()); a.ctx.send_viewport_cmd(ViewportCommand::Title(format!("{s} · Musi-Co"))); }))); }
    pub fn export_wav(&mut self) {
        if self.export.is_some() { return; }
        let Some(f) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_directory(self.doc.folder.join("exports")).set_file_name(format!("{}.wav", self.song().name)).save_file() else { return };
        self.export_to(f, None, None);
    }
    /// `tell`: an agent that waits for the file.
    pub fn export_to(&mut self, f: PathBuf, tell: Option<crate::mcp::Reply>, finish: Option<crate::assist::Finish>) {
        let mut s = (*self.song()).clone();
        // a song with something in the playlist is exported as a song, whatever is chosen for playing
        if !s.playlist.clips.is_empty() { s.mode = "song".into(); }
        let (tx, rx) = mpsc::channel();
        let part = Arc::new(AtomicU32::new(0));
        self.bank.retry();
        let mut plugs = self.vst.for_export(&s, &self.doc.folder, 48000.0);
        let (bank, ctx, p) = (self.bank.clone(), self.ctx.clone(), part.clone());
        std::thread::spawn(move || {
            let (table, mut without) = plugs.ready();
            let r = musico_core::engine::render(&s, &bank, table, 48000.0, 3.0, |x| { p.store((x * 1000.0) as u32, Ordering::Relaxed); p.load(Ordering::Relaxed) != u32::MAX }).ok_or("stopped".to_string())
                .and_then(|(l, r)| {
                    let mut a = musico_core::mix::Audio { l, r };
                    let m = match &finish {
                        Some(h) => { let like = h.like.as_ref().map(|p| musico_core::sample::decode(p)).transpose()?; Some(musico_core::mix::master(&mut a, 48000.0, h.lufs, like.as_ref())?) }
                        None => None,
                    };
                    musico_core::sample::write_wav(&f, &a.l, Some(&a.r), 48000).map(|()| m)
                }).map(|m| {
                    // recorded instruments whose sounds are neither here nor could be had
                    without.extend(s.channels.iter().filter(|c| c.synth.as_deref() == Some("real")).filter(|c| musico_core::real::of(c).is_some_and(|i| (0..i.zones.len()).any(|k| bank.error(&i.sound(k)).is_some()))).map(|c| c.name.clone()));
                    (f, without, m)
                });
            if let Some(t) = tell { let _ = t.send(r.as_ref().map(|(f, w, m)| serde_json::json!({"file": f, "without": w, "lufs_before": m.as_ref().map(|m| m.before), "lufs": m.as_ref().map(|m| m.after)})).map_err(Clone::clone)); }
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.export = Some(Export { rx, part });
    }

    // ---- playing ----
    pub fn play(&mut self) { let p = self.start_at(); self.send(Cmd::Play(p)); }
    /// Where playing begins: the marker of the playlist, or the start of the pattern.
    fn start_at(&self) -> f64 { if self.doc.song().song_mode() { self.list.mark } else { 0.0 } }
    pub fn stop(&mut self) {
        if self.recording { self.stop_recording(); return; }
        self.send(Cmd::Stop);
        let p = self.start_at();
        self.send(Cmd::Seek(p));
    }
    pub fn toggle_play(&mut self) { if self.playing() { self.stop(); } else { self.play(); } }
    pub fn set_mode(&mut self, song: bool) {
        self.edit(|d| d.mode = if song { "song" } else { "pat" }.into());
        if !self.playing() { let p = self.start_at(); self.send(Cmd::Seek(p)); }
    }
    pub fn stop_recording(&mut self) {
        self.voice_note_end(None);
        self.recording = false;
        self.send(Cmd::Stop);
        self.send(Cmd::Record(false));
        if self.rec_mic && let Some(r) = &self.rec { r.stop(); }
        self.finish_notes();
        let p = self.start_at();
        self.send(Cmd::Seek(p));
    }
    pub fn record_voice(&mut self) {
        let Some(r) = self.rec.as_ref().filter(|_| self.mic.is_some()) else { return };
        r.start(self.doc.folder.join("media").join(format!("{}_Recording.wav", uid())), self.sr as u32, self.want.pick == Pick::Both);
        if !self.doc.song().song_mode() { self.set_mode(true); self.sync(); }
        // the writer needs its file before the first sound arrives
        std::thread::sleep(Duration::from_millis(60));
        (self.recording, self.rec_mic, self.rec_since) = (true, true, Some(Instant::now()));
        let p = self.start_at();
        self.send(Cmd::Record(true));
        self.send(Cmd::Play(p));
    }
    pub fn recording_notes(&self) -> bool { self.recording && !self.rec_mic }
    pub fn record_notes(&mut self, how: &str) {
        (self.recording, self.rec_mic) = (true, false);
        if self.doc.song().song_mode() { self.set_mode(false); self.sync(); }
        self.play();
        self.say(how);
    }
    fn recorded(&mut self, path: &Path, secs: f64, peak: f32) {
        if path == self.check_file() { return self.checked(path, peak); }
        if secs < 0.05 { return; }
        let file = format!("media:{}", path.file_name().unwrap_or_default().to_string_lossy());
        let start = self.remote.as_ref().map_or(0.0, |r| r.shared.rec_at());
        // what was heard and what came in crossed the interface's buffers: move the take back by that much
        let late = self.late().min(1.0).min(secs * 0.5);
        let ins = self.rec_track();
        let n = 1 + self.doc.song().channels.iter().filter(|c| c.name.starts_with("Recording")).count();
        self.edit(|d| { d.add_audio(&file, &format!("Recording {n}"), start, secs, Some(ins), None); if let Some(c) = d.playlist.clips.last_mut() { c.off = late; c.len = ((secs - late) * d.bpm / 60.0).max(0.01); } d.mode = "song".into(); });
        self.wins.open(&self.ctx, Win::Playlist);
        self.list.show(start);
        if peak < crate::recorder::QUIET { self.fail("The take is silent: nothing came from the microphone. Look at the levels in the recorder, and try the other input."); } else { self.say(format!("Recorded {secs:.1} s")); }
    }
    /// At once, also in the middle of a drag.
    pub fn force_sync(&mut self) { self.synced.0 = 0; self.sync(); }
    /// Sends the song to the engine when it, or a sound it needs, has changed.
    pub fn sync(&mut self) {
        let s = self.song();
        for id in self.vst.follow(&s, &self.doc.folder, self.sr) {
            // the song names the file only once there is one
            let file = Value::from(format!("{id}.bin"));
            let none = |x: &Map<String, Value>| x.get("state").is_none_or(Value::is_null);
            if s.channel(&id).is_some_and(|c| none(&c.extra)) || s.mixer.iter().flat_map(|m| &m.fx).any(|f| f.id == id && none(&f.extra)) {
                self.doc.note(|d| for x in d.channels.iter_mut().filter(|c| c.id == id).map(|c| &mut c.extra).chain(d.mixer.iter_mut().flat_map(|m| &mut m.fx).filter(|f| f.id == id).map(|f| &mut f.extra)) { x.insert("state".into(), file.clone()); });
            }
        }
        let now = (self.doc.rev, self.bank.rev() + self.vst.table.rev());
        let Some(r) = &mut self.remote else { return };
        if now == self.synced || (self.doc.in_gesture() && self.sync_at.elapsed() < Duration::from_millis(25) && self.synced.0 != 0) { return; }
        if self.planner.plugs.is_none() { self.planner.plugs = Some(self.vst.table.clone()); }
        // after the song's own channels: the instrument being tried, and what the voice plays when the song has nothing for it
        let more = || self.shelf.trial.iter().chain(&self.voice.own);
        let plan = if more().next().is_some() { let mut s = (**self.doc.song()).clone(); s.channels.extend(more().cloned()); self.planner.plan(&Arc::new(s), &self.bank) } else { self.planner.plan(self.doc.song(), &self.bank) };
        if r.send(Cmd::Plan(Box::new(plan))) { self.synced = now; } else { self.planner = Planner::new(self.sr); }
        self.sync_at = Instant::now();
    }

    // ---- keys ----
    /// The place of a channel in the engine, also of one that is not in the song.
    pub fn place(&self, id: &str) -> Option<u32> { self.doc.song().channels.iter().chain(&self.shelf.trial).chain(&self.voice.own).position(|c| c.id == id).map(|i| i as u32) }
    /// The place of the instrument being tried, while its window is in front.
    fn trying(&self) -> Option<u32> { (self.shelf.trial.is_some() && self.wins.top(&self.ctx) == Some(Win::Try)).then(|| self.doc.song().channels.len() as u32) }
    pub fn key_on(&mut self, pitch: i32, vel: f32) {
        if let Some(ch) = self.trying() { self.send(Cmd::On { ch, pitch, vel }); return; }
        let first = self.begin_take();
        let id = self.ch.clone();
        if let Some(i) = self.doc.song().channels.iter().position(|c| c.id == id) { self.send(Cmd::On { ch: i as u32, pitch, vel }); }
        self.note_began(pitch, vel, if first { 0.0 } else { self.pos() });
    }
    /// Notes are kept while recording.
    pub fn note_began(&mut self, pitch: i32, vel: f32, at: f64) { if self.recording && !self.rec_mic { self.rec_notes.insert(pitch, (self.ch.clone(), at, vel)); } }
    pub fn note_ended(&mut self, pitch: i32, at: f64) { if let Some((ch, s, v)) = self.rec_notes.remove(&pitch) { self.keep_note(ch, s, at, pitch, v); } }
    pub fn key_off(&mut self, pitch: i32) {
        if let Some(ch) = self.trying() { self.send(Cmd::Off { ch, pitch }); }
        let id = self.ch.clone();
        if let Some(i) = self.doc.song().channels.iter().position(|c| c.id == id) { self.send(Cmd::Off { ch: i as u32, pitch }); }
        self.note_ended(pitch, self.pos());
    }
    fn keep_note(&mut self, ch: String, s: f64, end: f64, p: i32, v: f32) {
        let len = self.doc.song().pattern_beats(self.doc.song().cur());
        let mut d = end - s;
        if d <= 0.0 { d += len; }
        let d = d.clamp(0.06, len - s);
        self.edit(|x| x.cur_mut().data.entry(ch).or_default().notes.push(Note { s, d, p, v: v.into(), ..Default::default() }));
    }
    fn finish_notes(&mut self) { self.write_hits(true); let end = self.pos(); for (p, (ch, s, v)) in std::mem::take(&mut self.rec_notes) { self.keep_note(ch, s, end, p, v); } }

    fn keyboard(&mut self) {
        let ctx = self.ctx.clone();
        let evs = ctx.input(|i| i.events.clone());
        let writing = ctx.egui_wants_keyboard_input();
        for e in &evs {
            let Event::Key { key, physical_key, pressed, repeat, modifiers: m } = e else {
                if !writing { match e { Event::Copy => self.copy(false), Event::Cut => self.copy(true), Event::Paste(_) => self.paste(), _ => {} } }
                continue;
            };
            // the place of the key, so everything works on an Arabic or French layout too
            let k = physical_key.unwrap_or(*key);
            if !pressed { self.looper_key_up(k); self.pad_key_up(k); if let Some((_, p)) = self.held.remove(&k) { self.key_off(p); } continue; }
            // typing in its search box does not take these away from the library
            let project = self.projects.open && m.command && matches!(k, Key::N | Key::O | Key::S);
            if (writing && !project) || self.ask.is_some() || self.projects.dialog() { continue; }
            if m.command {
                match k {
                    Key::S if m.shift => self.save_file(), Key::S => self.save(), Key::N => self.new_project(), Key::O if m.shift => self.open_file(), Key::O => if self.projects.open { self.projects.open = false; } else { self.library(); }, Key::R if m.shift => { self.open_copilot(2); self.master_wav(); } Key::R => self.wins.toggle(&ctx, Win::Export),
                    Key::Z if m.shift => { self.doc.redo(); } Key::Z => { if !self.doc.undo() { self.say("Nothing to undo"); } } Key::Y => { self.doc.redo(); }
                    Key::T => self.set_typing(!self.typing), Key::A => self.select_all(), Key::B => self.duplicate(), Key::Q => self.quantize(),
                    _ => {}
                }
                continue;
            }
            // the library covers the song: its other keys rest
            if self.projects.open && k != Key::Escape { continue; }
            if !m.alt && self.wins.top(&ctx) == Some(Win::Looper) { if *repeat || self.looper_key(k, m.shift) { continue; } }
            if !m.alt && self.wins.top(&ctx) == Some(Win::Pads) && self.pad_key(k, *repeat) { continue; }
            match k {
                Key::Space if !repeat => self.toggle_play(),
                Key::F1 => self.wins.toggle(&ctx, Win::Keys), Key::F2 if m.shift => if self.wins.is_open(&Win::Looper) { self.wins.close(&Win::Looper); } else { self.open_looper(); }, Key::F2 => self.rename_pattern(), Key::F3 if m.shift => if self.wins.is_open(&Win::Voice) { self.wins.close(&Win::Voice); } else { self.open_voice(); }, Key::F3 => self.wins.toggle(&ctx, Win::Pads), Key::F4 if m.shift => self.wins.toggle(&ctx, Win::Patterns), Key::F4 => self.new_pattern(), Key::F5 => self.wins.toggle(&ctx, Win::Playlist), Key::F6 => self.wins.toggle(&ctx, Win::Rack),
                Key::F7 => self.wins.toggle(&ctx, Win::Piano), Key::F8 if m.shift => if self.wins.is_open(&Win::Sounds) { self.wins.close(&Win::Sounds); } else { self.open_sounds(); }, Key::F8 if m.alt => self.browser.open ^= true, Key::F8 => if self.shelf.open { self.shelf.open = false; } else { self.open_shelf(); }, Key::F9 if m.shift => self.open_copilot(1), Key::F9 => self.wins.toggle(&ctx, Win::Mixer), Key::F11 => self.wins.toggle(&ctx, Win::Copilot), Key::F10 => self.wins.toggle(&ctx, Win::Settings),
                Key::Delete | Key::Backspace => self.delete(), Key::Escape if Popup::is_any_open(&ctx) || self.spot.is_some() => {} Key::Escape if self.projects.open => self.projects.open = false,
                Key::Escape => if !self.roll.sel.is_empty() || !self.list.sel.is_empty() || !self.rack.sel.is_empty() { self.roll.sel.clear(); self.list.sel.clear(); self.rack.sel.clear(); } else if self.shelf.open { self.shelf.open = false; } else if let Some(w) = self.wins.top(&ctx) { self.wins.close(&w); },
                Key::ArrowUp | Key::ArrowDown => { let up = if k == Key::ArrowUp { 1 } else { -1 }; if m.alt && self.in_rack() { let id = self.ch.clone(); self.move_channel(&id, -i64::from(up)); } else if m.alt { self.octave = (self.octave + up).clamp(0, 8); } else { self.nudge(0.0, up * if m.shift { 12 } else { 1 }); } }
                Key::ArrowLeft => self.nudge(-1.0, 0), Key::ArrowRight => self.nudge(1.0, 0),
                Key::Plus | Key::Equals => self.step_pattern(1), Key::Minus => self.step_pattern(-1),
                Key::P | Key::D | Key::B | Key::T if !self.typing => { self.roll.erase = k == Key::D; self.tool = match k { Key::P => Tool::Draw, Key::D => Tool::Delete, Key::B => Tool::Paint, _ => Tool::Mute }; }
                Key::L => { let s = !self.doc.song().song_mode(); self.set_mode(s); }
                _ if self.typing && !repeat && !m.alt => if let Some((_, n)) = KEYS.iter().find(|x| x.0 == k) {
                    let p = (12 * self.octave + n).clamp(0, 127);
                    self.held.insert(k, (0, p));
                    self.key_on(p, 100.0);
                },
                _ => {}
            }
        }
        // the window lost the keyboard: no note may hang
        if !ctx.input(|i| i.focused) { self.pads_let_go(); }
        if !ctx.input(|i| i.focused) && !self.held.is_empty() { for (_, (_, p)) in std::mem::take(&mut self.held) { self.key_off(p); } }
    }
    pub fn set_typing(&mut self, on: bool) { self.typing = on; self.set.set("typing_off", !on); }

    // ---- patterns and channels ----
    pub fn new_pattern(&mut self) { self.edit(|d| { let id = d.add_pattern(None); d.current_pattern = id; }); self.roll.sel.clear(); }
    pub fn go_pattern(&mut self, id: &str) { self.list.brush = None; if self.doc.song().current_pattern != id { let id = id.to_string(); self.doc.edit(|d| d.current_pattern = id); self.roll.sel.clear(); } }
    pub fn step_pattern(&mut self, by: i64) { let s = self.song(); let i = s.patterns.iter().position(|p| p.id == s.current_pattern).unwrap_or(0) as i64; let n = s.patterns.len() as i64; self.go_pattern(&s.patterns[(i + by).rem_euclid(n) as usize].id); }
    pub fn rename_pattern(&mut self) { let n = self.doc.song().cur().name.clone(); self.ask = Some(Ask::Name("Rename the pattern".into(), n, Box::new(|a, s| a.edit(|d| d.cur_mut().name = s)))); }
    pub fn clone_pattern(&mut self) { self.edit(|d| { let mut p = d.cur().clone(); p.id = uid(); p.name += " (2)"; d.current_pattern = p.id.clone(); d.patterns.push(p); }); }
    pub fn template(&mut self, t: &'static Template) {
        self.edit(|d| {
            let rows: Vec<(String, Vec<Step>)> = t.rows.iter().filter_map(|(role, row)| {
                let name = packs::role_label(role);
                let ch = d.channels.iter().find(|c| c.kind == "sampler" && c.name == name).map(|c| c.id.clone()).or_else(|| Some(d.add_channel(name, NewChannel::Sampler(&packs::sample_for(role, &t.genre)?))))?;
                Some((ch, steps_from(row.as_str()?)))
            }).collect();
            let id = d.add_pattern(Some(&t.name));
            if let Some(p) = d.pattern_mut(&id) { for (ch, steps) in rows { p.data.insert(ch, Cell { steps, ..Default::default() }); } }
            d.current_pattern = id;
        });
        self.say(format!("Added “{}”. It was made for {} BPM.", t.name, t.bpm));
    }
    pub fn add_inst(&mut self, k: &str, preset: &str) {
        if let Some((name, path)) = crate::vst::unkey(k) {
            let id = self.edit(|d| d.add_channel(name, NewChannel::Plugin(path, name)));
            self.ch = id.clone();
            self.wins.open(&self.ctx, Win::Rack);
            self.wins.open(&self.ctx, Win::Inst(id));
            return;
        }
        let Some(u) = instrument(k) else { return };
        let preset = if preset.is_empty() { u.presets.keys().next().cloned().unwrap_or_default() } else { preset.to_string() };
        let name = if preset.is_empty() { u.label.clone() } else { preset.clone() };
        let id = self.edit(|d| if k == "sampler" { d.add_channel(&u.label, NewChannel::Sampler("pack:Musi Trap/Kick.wav")) } else { d.add_channel(&name, NewChannel::Synth(k, &preset)) });
        self.ch = id.clone();
        self.wins.open(&self.ctx, Win::Rack);
        self.wins.open(&self.ctx, Win::Inst(id));
    }
    pub fn add_sampler(&mut self, src: &str) { let n = sound_name(src); self.ch = self.edit(|d| d.add_channel(&n, NewChannel::Sampler(src))); self.wins.open(&self.ctx, Win::Rack); }
    /// Puts a sound in the playlist (at a beat and track when dropped there).
    pub fn add_clip(&mut self, src: &str, at: Option<(f64, usize)>) {
        match self.bank.wait(src) {
            Ok(s) => { let n = sound_name(src); let (b, t) = at.map_or((self.list.mark, None), |(b, t)| (b, Some(t))); self.edit(|d| { d.add_audio(src, &n, b, s.secs(), None, t); d.mode = "song".into(); }); self.wins.open(&self.ctx, Win::Playlist); }
            Err(e) => self.fail(e),
        }
    }
    pub fn add_sound_file(&mut self, f: &Path, at: Option<(f64, usize)>) {
        if let Err(e) = musico_core::sample::decode(f) { return self.fail(e); }
        match self.doc.import_media(f) { Ok(r) => self.add_clip(&r, at), Err(e) => self.fail(e) }
    }
    pub fn add_fx(&mut self, ins: usize, k: &str) {
        let f = new_fx(k);
        let id = f.id.clone();
        let full = self.edit(|d| { let Some(m) = d.mixer.get_mut(ins) else { return true }; if m.fx.len() >= 10 { return true; } m.fx.push(f); false });
        if full { self.fail("This mixer track already has 10 effects."); } else { self.ins = ins; self.wins.open(&self.ctx, Win::Fx(id)); }
    }
    pub fn preview(&mut self, src: &str) {
        match self.bank.wait(src) { Ok(s) => self.send(Cmd::Preview(Some(s))), Err(e) => self.fail(e) }
    }
    /// The outline of a sound, 200 points a second, once it is loaded.
    pub fn wave(&mut self, src: &str) -> Option<Arc<Vec<f32>>> {
        if let Some(p) = self.peaks.get(src) { return Some(p.clone()); }
        let s = self.bank.get(src)?;
        let p = Arc::new(s.peaks(((s.secs() * 200.0) as usize).clamp(200, 400_000)));
        self.peaks.insert(src.into(), p.clone());
        Some(p)
    }

    // ---- the selection: notes or clips, whichever window was used last ----
    fn in_rack(&self) -> bool { self.wins.top(&self.ctx) == Some(Win::Rack) }
    fn in_roll(&self) -> bool { self.wins.top(&self.ctx) == Some(Win::Piano) }
    fn select_all(&mut self) { if self.in_rack() { return self.select_channels(); } let s = self.song(); if self.in_roll() { self.roll.sel = (0..s.cur().data.get(&self.ch).map_or(0, |c| c.notes.len())).collect(); } else { self.list.sel = s.playlist.clips.iter().map(|c| c.id.clone()).collect(); } }
    fn delete(&mut self) {
        if self.in_rack() { let v: Vec<String> = self.rack.sel.iter().cloned().collect(); return self.delete_channels(&v); }
        if self.in_roll() { self.copy_notes(true, false); } else if !self.list.sel.is_empty() { let sel = std::mem::take(&mut self.list.sel); self.edit(|d| d.playlist.clips.retain(|c| !sel.contains(&c.id))); }
    }
    fn copy(&mut self, cut: bool) {
        if self.in_roll() { self.copy_notes(cut, true); return; }
        let s = self.song();
        self.list.clip = s.playlist.clips.iter().filter(|c| self.list.sel.contains(&c.id)).cloned().collect();
        if cut { self.delete(); }
    }
    pub fn copy_notes(&mut self, cut: bool, keep: bool) {
        let sel = if cut { std::mem::take(&mut self.roll.sel) } else { self.roll.sel.clone() };
        let s = self.song();
        let Some(c) = s.cur().data.get(&self.ch) else { return };
        if keep { self.roll.clip = c.notes.iter().enumerate().filter(|(i, _)| sel.contains(i)).map(|(_, n)| n.clone()).collect(); }
        if cut && !sel.is_empty() { let id = self.ch.clone(); self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { let mut i = 0; c.notes.retain(|_| { i += 1; !sel.contains(&(i - 1)) }); }); }
    }
    fn paste(&mut self) { if self.in_roll() { let c = self.roll.clip.clone(); self.add_notes(c); } else { let c = self.list.clip.clone(); self.add_clips(c); } }
    fn duplicate(&mut self) {
        let s = self.song();
        if self.in_roll() { let c = s.cur().data.get(&self.ch).map(|c| c.notes.iter().enumerate().filter(|(i, _)| self.roll.sel.contains(i)).map(|(_, n)| n.clone()).collect()).unwrap_or_default(); self.add_notes(c); }
        else { let c = s.playlist.clips.iter().filter(|c| self.list.sel.contains(&c.id)).cloned().collect(); self.add_clips(c); }
    }
    /// Adds copies right after what they were copied from, on the next whole beat or bar.
    fn add_notes(&mut self, mut v: Vec<Note>) {
        let (Some(a), Some(b)) = (v.iter().map(|n| n.s).reduce(f64::min), v.iter().map(|n| n.s + n.d).reduce(f64::max)) else { return };
        let by = b.ceil() - a.floor();
        for n in &mut v { n.s += by; }
        let (id, k) = (self.ch.clone(), v.len());
        self.roll.clip = v.clone();
        let n = self.edit(|d| { let c = d.cur_mut().data.entry(id).or_default(); let n = c.notes.len(); c.notes.extend(v); n });
        self.roll.sel = (n..n + k).collect();
    }
    fn add_clips(&mut self, mut v: Vec<Clip>) {
        let sig = self.doc.song().sig;
        let (Some(a), Some(b)) = (v.iter().map(|n| n.start).reduce(f64::min), v.iter().map(|n| n.start + n.len).reduce(f64::max)) else { return };
        let by = ((b - a) / sig - 1e-6).ceil().max(1.0) * sig;
        for n in &mut v { n.start += by; n.id = uid(); }
        self.list.clip = v.clone();
        self.list.sel = v.iter().map(|c| c.id.clone()).collect::<HashSet<_>>();
        self.edit(|d| d.playlist.clips.extend(v));
    }
    fn nudge(&mut self, steps: f64, semis: i32) {
        let by = steps * self.snap_beats().max(0.05);
        if self.in_roll() {
            if self.roll.sel.is_empty() { return; }
            let (sel, id) = (self.roll.sel.clone(), self.ch.clone());
            self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for (_, n) in c.notes.iter_mut().enumerate().filter(|(i, _)| sel.contains(i)) { n.s = (n.s + by).max(0.0); n.p = (n.p + semis).clamp(0, 127); } });
        } else if !self.list.sel.is_empty() {
            let sel = self.list.sel.clone();
            self.edit(|d| { let n = d.playlist.tracks.len(); for c in d.playlist.clips.iter_mut().filter(|c| sel.contains(&c.id)) { c.start = (c.start + by).max(0.0); c.track = (c.track as i64 - i64::from(semis.signum())).clamp(0, n as i64 - 1) as usize; } });
        }
    }
    pub fn quantize(&mut self) {
        let (sel, id, g) = (self.roll.sel.clone(), self.ch.clone(), self.snap_beats().max(0.125));
        self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for (_, n) in c.notes.iter_mut().enumerate().filter(|(i, _)| sel.is_empty() || sel.contains(i)) { n.s = (n.s / g).round() * g; } });
    }

    // ---- each frame ----
    fn news(&mut self) {
        while let Ok(n) = self.audio.news.try_recv() {
            match n {
                News::Lists(l) => self.lists = l,
                News::Opened(o) => {
                    let mut o = *o;
                    if let Some(e) = &o.trouble { self.toasts.push((e.clone(), !o.silent, Instant::now())); }
                    if self.recording { self.recording = false; self.finish_notes(); if let Some(r) = &self.rec { r.stop(); } }
                    let ctx = self.ctx.clone();
                    let rec = o.remote.rec.take().map(|c| Recorder::new(c, move || ctx.request_repaint()));
                    if let Some(old) = std::mem::replace(&mut self.rec, rec) { while let Ok(Ok((p, s, k))) = old.done.recv_timeout(Duration::from_millis(200)) { self.recorded(&p, s, k); } }
                    (self.sr, self.device, self.buffer, self.mic, self.trouble) = (o.sr, o.device, o.buffer, o.mic, o.trouble);
                    self.mic_check = None; (self.opening, self.inputs, self.in_peaks) = (false, Some(o.inputs), [0.0; 2]);
                    let mut was = self.remote.replace(o.remote);
                    if let Some(r) = &mut self.remote { self.midi.wire(r); }
                    self.looper_moves(was.as_mut());
                    self.planner = Planner::new(self.sr);
                    self.synced = (0, 0);
                    self.voice.lost();
                    self.sync();
                    let m = self.metro;
                    self.send(Cmd::Metronome(m));
                    let p = self.start_at();
                    self.send(Cmd::Seek(p));
                    self.monitor();
                }
            }
        }
        if self.mic_check.is_some_and(|t| t.elapsed().as_secs_f32() > 3.0) && self.remote.as_ref().is_some_and(|r| r.shared.recording.load(Ordering::Relaxed)) { self.send(Cmd::Record(false)); if let Some(r) = &self.rec { r.stop(); } }
        while let Some(d) = self.rec.as_ref().and_then(|r| r.done.try_recv().ok()) { match d { Ok((p, s, k)) => self.recorded(&p, s, k), Err(e) => self.fail(e) } }
        if let Some(r) = self.export.as_ref().and_then(|e| e.rx.try_recv().ok()) { self.export = None; match r { Ok((f, w, m)) => { if let Some(m) = m { self.assist.made = Some((f.clone(), m)); } self.assist.last = Some(f.clone()); self.say(format!("Exported to {}", f.display())); if !w.is_empty() { self.fail(format!("Exported without some sounds of {}: not everything could be loaded.", w.join(", "))); } } Err(e) if e == "stopped" => self.say("Export stopped"), Err(e) => self.fail(e) } }
    }
    pub fn monitor(&mut self) { let m = (self.set.flag("monitor") && self.mic.is_some()).then(|| (self.rec_track(), self.set.num("monitor_vol").unwrap_or(1.0) as f32)); self.send(Cmd::Monitor(m)); let g = self.set.num("mic_gain").unwrap_or(0.0); self.send(Cmd::InputGain(10f32.powf(g as f32 / 20.0))); }

    /// The theme and the accent that were chosen.
    pub fn dress(&self) { look::set_theme(&self.ctx, if self.set.get("theme").is_empty() { "musico" } else { self.set.get("theme") }, Color32::from_hex(self.set.get("accent")).ok()); }
    /// Plays a sound that is not part of the song.
    pub fn hear(&mut self, s: Arc<musico_core::sample::Sample>) { self.assist.keep(s.clone()); self.send(Cmd::Preview(Some(s))); }
    fn check_file(&self) -> PathBuf { self.dirs.own.join("mic check.wav") }
    /// Records three seconds, then plays them.
    pub fn check_mic(&mut self) {
        let Some(r) = self.rec.as_ref().filter(|_| self.mic.is_some() && !self.recording && self.mic_check.is_none()) else { return };
        r.start(self.check_file(), self.sr as u32, self.want.pick == Pick::Both);
        self.mic_check = Some(Instant::now());
        self.send(Cmd::Record(true));
    }
    fn checked(&mut self, f: &Path, peak: f32) {
        self.mic_check = None;
        match musico_core::sample::decode(f) { Ok(s) => self.hear(Arc::new(s)), Err(e) => self.fail(e) }
        let _ = std::fs::remove_file(f);
        if peak < crate::recorder::QUIET { self.fail("Nothing came from the microphone. Try the other input, and look at the gain on your interface."); } else { self.say("This is how your microphone sounds"); }
    }

    /// Opens the sound card again with what is chosen now.
    pub fn reopen(&mut self) {
        let w = self.want.clone();
        self.set.set("driver", if w.asio { "asio" } else { "" });
        self.set.set(if w.asio { "asio" } else { "out" }, w.out.as_str());
        self.set.set("mic_on", w.mic_on); self.set.set("mic", w.mic.as_str());
        self.set.set("mic_in", match w.pick { Pick::First => "1", Pick::Second => "2", Pick::Both => "1+2" });
        self.set.set("rate", w.rate); self.set.set("buffer", w.buffer);
        self.opening = true;
        self.audio.open(w);
    }

    fn asks(&mut self) {
        let Some(mut a) = self.ask.take() else { return };
        let mut done = None::<u8>;
        let ctx = self.ctx.clone();
        let m = Modal::new(Id::unique(("ask", if let Ask::Tell(t, ..) = &a { t.as_str() } else { "" }))).show(&ctx, |ui| {
            ui.set_width(360.0);
            let title = |ui: &mut Ui, s: &str| { ui.label(RichText::new(s).font(look::head(16.0))); ui.add_space(6.0); };
            let row = |ui: &mut Ui, names: &[&str], done: &mut Option<u8>| { ui.add_space(10.0); ui.with_layout(Layout::right_to_left(Align::Center), |ui| for (i, n) in names.iter().enumerate() {
                let b = if i == 0 { Button::new(RichText::new(*n).color(th().ink)).fill(th().accent) } else { Button::new(*n) };
                if ui.add(b).clicked() { *done = Some(i as u8); }
            }); };
            match &mut a {
                Ask::Name(t, s, _) => {
                    title(ui, t);
                    let r = ui.add(TextEdit::singleline(s).desired_width(f32::INFINITY).margin(vec2(8.0, 7.0)));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { done = Some(0); }
                    else if ui.memory(|m| m.focused().is_none()) { r.request_focus(); crate::widgets::mark_all(ui.ctx(), r.id, s); }
                    row(ui, &["OK", "Cancel"], &mut done);
                }
                Ask::Unsaved(_) => { title(ui, "Save the changes to this song?"); row(ui, &["Save", "Cancel", "Don't save"], &mut done); }
                Ask::Recover => { title(ui, "Bring back your last changes?"); ui.label("Musi-Co closed before this song was saved. The changes were kept."); row(ui, &["Bring them back", "Drop them"], &mut done); }
                Ask::Record => {
                    title(ui, "What do you want to record?");
                    for (k, ic, a, b) in [(0u8, "mic", "Your voice or an instrument", "Through the microphone, into the playlist"), (2, "keyboard", "The notes you play", "On the computer's keys or the piano, into the pattern")] {
                        let (r, x) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                        look::raised(ui.painter(), r, 8, x.hovered());
                        look::icon(ui.painter(), pos2(r.left() + 30.0, r.center().y), 22.0, ic, th().accent);
                        look::put(ui.painter(), pos2(r.left() + 58.0, r.center().y - 10.0), Align2::LEFT_CENTER, a, look::bold(13.5), th().text);
                        look::put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 58.0, r.center().y + 1.0), r.max - vec2(8.0, 6.0)), Align::Min, b, look::ui_font(11.5), th().muted);
                        if x.clicked() { done = Some(k); }
                    }
                }
                Ask::Sure(t, s, _) => { title(ui, t); ui.label(s.as_str()); row(ui, &["OK", "Cancel"], &mut done); }
                Ask::Tell(t, s, b) => { title(ui, t); for s in s { ui.label(s.as_str()); ui.add_space(5.0); } row(ui, &b.iter().map(|b| b.0).collect::<Vec<_>>(), &mut done); }
            }
        });
        if m.should_close() && !matches!(a, Ask::Recover) && done.is_none() { done = Some(if matches!(a, Ask::Tell(..)) { 0 } else { 1 }); }
        if let Some(k) = done {
            match (a, k) {
                (Ask::Name(_, s, f), 0) if !s.trim().is_empty() => f(self, s.trim().into()),
                (Ask::Unsaved(f), 0) => { if let Err(e) = self.doc.save() { self.fail(e); } else { f(self); } }
                (Ask::Unsaved(f), 2) => { self.doc.discard(); f(self); }
                (Ask::Recover, 0) => if let Err(e) = self.doc.recover() { self.fail(e); },
                (Ask::Recover, _) => self.doc.discard(),
                (Ask::Record, 0) => self.open_recorder(),
                (Ask::Record, 2) => self.record_notes("Play the keys: every note goes into the pattern. Space stops."),
                (Ask::Sure(_, _, f), 0) => f(self),
                (Ask::Tell(_, _, mut b), k) if (k as usize) < b.len() => b.swap_remove(k as usize).1(self),
                _ => {}
            }
            return;
        }
        if self.ask.is_none() { self.ask = Some(a); }
    }
    fn notes_to_user(&mut self, over: Rect) {
        let t = th();
        self.toasts.retain(|x| x.2.elapsed().as_secs_f32() < if x.1 { 9.0 } else { 3.5 });
        let p = self.ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("toasts")));
        let mut y = over.bottom() - 16.0;
        for (s, bad, _) in self.toasts.iter().rev().take(4) {
            let g = p.layout(s.clone(), look::ui_font(13.0), t.text, 460.0);
            let r = Rect::from_min_size(pos2(over.right() - g.size().x - 44.0, y - g.size().y - 20.0), g.size() + vec2(28.0, 20.0));
            p.rect_filled(r, 8, t.panel3); p.rect_stroke(r, 8, Stroke::new(1.0, if *bad { t.accent } else { t.line2 }), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), 2, if *bad { t.accent } else { t.pulse });
            p.galley(r.min + vec2(16.0, 10.0), g, t.text);
            y = r.top() - 8.0;
        }
        if let Some(e) = &self.export {
            let r = Rect::from_center_size(over.center(), vec2(320.0, 86.0));
            p.rect_filled(r, 10, t.panel3); p.rect_stroke(r, 10, Stroke::new(1.0, t.line2), StrokeKind::Inside);
            look::put(&p, r.min + vec2(18.0, 16.0), Align2::LEFT_TOP, "Exporting WAV…", look::head(14.0), t.text);
            let b = Rect::from_min_size(r.min + vec2(18.0, 50.0), vec2(284.0, 10.0));
            p.rect_filled(b, 5, t.sink1);
            p.rect_filled(Rect::from_min_size(b.min, vec2(b.width() * e.part.load(Ordering::Relaxed) as f32 / 1000.0, 10.0)), 5, t.accent);
            self.ctx.request_repaint_after(Duration::from_millis(60));
        }
    }
    /// For checking the look: draws some frames, writes a picture of the window, and closes.
    fn shoot(&mut self) {
        let Some((path, left)) = &mut self.shot else { return };
        self.ctx.request_repaint();
        if *left > 0 {
            *left -= 1;
            if *left == 0 {
                let (path, done) = (path.clone(), self.shot_done.clone());
                self.ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |img| {
                    let mut pm = tiny_skia::Pixmap::new(img.resolution()[0] as u32, img.resolution()[1] as u32).expect("a window has a size");
                    pm.data_mut().copy_from_slice(img.as_raw());
                    if let Err(e) = pm.save_png(&path) { eprintln!("{e}"); }
                    done.store(true, Ordering::Relaxed);
                })));
            }
        } else if self.shot_done.load(Ordering::Relaxed) && !self.quitting {
            self.cost.sort_by(f32::total_cmp);
            eprintln!("a frame takes {:.1} ms of the processor (the slowest {:.1})", self.cost[self.cost.len() / 2], self.cost[self.cost.len() - 1]);
            self.quitting = true; self.ctx.send_viewport_cmd(ViewportCommand::Close); }
    }
}

pub fn ask_sound() -> Option<PathBuf> { rfd::FileDialog::new().add_filter("Sounds", &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aif", "aiff"]).pick_file() }
/// "pack:Musi Trap/Kick.wav" → "Kick"; the short id in front of a song's own files is left out.
pub fn sound_name(src: &str) -> String {
    let f = src.rsplit(['/', '\\', ':']).next().unwrap_or(src);
    let f = f.rsplit_once('.').map_or(f, |x| x.0);
    match f.split_once('_') { Some((id, rest)) if src.starts_with("media:") && id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()) => rest.into(), _ => f.into() }
}

impl eframe::App for App {
    fn logic(&mut self, _: &Context, _: &mut eframe::Frame) { self.assist_frame(); self.agents_frame(); self.sync(); }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.news();
        self.midi_frame();
        self.keyboard();
        let ctx = self.ctx.clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            self.wins.save(&mut self.set);
            if self.doc.dirty() { ctx.send_viewport_cmd(ViewportCommand::CancelClose); self.leave(|a| { a.quitting = true; a.ctx.send_viewport_cmd(ViewportCommand::Close); }); }
        }
        // levels fall smoothly between what the engine reports
        if let Some(r) = &self.remote {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            let fall = 0.0012f32.powf(dt);
            for i in 0..self.levels.len() { let p = r.shared.take_peak(i); for c in 0..2 { self.levels[i][c] = (self.levels[i][c] * fall).max(p[c]); } self.ch_levels[i] = (self.ch_levels[i] * fall).max(r.shared.take_channel(i)); }
        }
        if let Some(l) = &self.inputs {
            let g = 10f32.powf(self.set.num("mic_gain").unwrap_or(0.0) as f32 / 20.0);
            for i in 0..2 { let v = f32::from_bits(l[i].swap(0, Ordering::Relaxed)); self.in_peaks[i] = self.in_peaks[i].max(v); self.in_levels[i] = (self.in_levels[i] * 0.92).max(v * g); }
        }
        self.hint.clear();
        let all = ui.max_rect();
        let rest = self.top(ui, all);
        let under = rest;
        let rest = self.browser_ui(ui, rest);
        if std::mem::take(&mut self.arrange) { self.wins.arrange(rest.size()); }
        self.workspace(ui, rest);
        self.shelf_ui(rest);
        self.projects_ui(under);
        self.spot_ui();
        self.drag_label();
        self.show_hint(ui);
        self.asks();
        self.notes_to_user(rest);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            let song = f.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("musico"));
            // a sound let go over the channel rack becomes a channel, anywhere else a clip
            let rack = ctx.pointer_latest_pos().and_then(|p| self.wins.at(&ctx, p)) == Some(Win::Rack);
            if song || !rack { self.import(f.path()); } else { match musico_core::sample::decode(f.path()).and_then(|_| self.doc.import_media(f.path())) { Ok(n) => self.add_sampler(&n), Err(e) => self.fail(e) } }
        }

        if self.doc.in_gesture() && !ctx.input(|i| i.pointer.any_down()) { self.doc.end(); }
        self.sync();
        self.voice_frame();
        self.looper_frame();
        self.sounds_frame();
        self.update_frame();
        self.cloud_frame();
        self.pads_frame();
        self.shelf_frame();
        self.eyes_frame();
        if self.kept.elapsed() > Duration::from_secs(5) { self.kept = Instant::now(); if let Err(e) = self.doc.keep() { self.fail(e); }
            // saved by itself, if that was asked for; the clock starts with the first change
            if !self.doc.dirty() { self.changed = None; } else {
                let since = self.changed.get_or_insert_with(Instant::now).elapsed().as_secs_f64();
                if self.set.num("autosave").is_some_and(|m| m > 0.0 && since >= m * 60.0) && !self.recording && !self.doc.in_gesture() { self.changed = None; self.save(); }
            } }
        if self.shot.is_some() && let Some(s) = frame.info().cpu_usage { self.cost.push(s * 1000.0); }
        self.shoot();
        // pictures only when something moves: playing, sounding, or a message that will fade
        let moving = self.playing() || self.levels[0].iter().any(|x| *x > 1e-4) || self.want.mic_on;
        ctx.request_repaint_after(if moving { Duration::from_millis(16) } else if self.toasts.is_empty() { Duration::from_millis(500) } else { Duration::from_millis(200) });
    }
    fn on_exit(&mut self) { if self.recording { self.stop_recording(); } self.wins.save(&mut self.set); self.vst.finish(); self.agents.stop(); }
}

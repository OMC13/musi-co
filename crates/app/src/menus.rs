//! What the right mouse button shows: for notes, clips, tracks, channels, patterns and mixer tracks.
use crate::app::{App, Ask, SNAPS, Tool};
use crate::look::*;
use crate::top::{fx_menu, inst_menu};
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::defs;
use musico_core::engine::Cmd;
use musico_core::model::*;

/// The place in a grid that was right-clicked.
#[derive(Clone)]
pub enum Spot { Note, Roll(i32, f64), Clip(String), Line(usize, f64) }

pub const LENGTHS: [(f64, &str); 6] = [(4.0, "1 bar"), (2.0, "1/2"), (1.0, "1/4"), (0.5, "1/8"), (0.25, "1/16"), (0.125, "1/32")];
const CHORDS: [(&str, &[i32]); 9] = [("Major", &[0, 4, 7]), ("Minor", &[0, 3, 7]), ("7th", &[0, 4, 7, 10]), ("Major 7th", &[0, 4, 7, 11]), ("Minor 7th", &[0, 3, 7, 10]), ("Sus4", &[0, 5, 7]), ("Power (5th)", &[0, 7, 12]), ("Diminished", &[0, 3, 6]), ("Hijaz (Arabic)", &[0, 1, 4, 7])];
const COLOUR_NAMES: [(&str, &str); 12] = [("Coral", "#FF5A3C"), ("Teal", "#2FD3B5"), ("Amber", "#E8B04B"), ("Periwinkle", "#8C9BFF"), ("Violet", "#C98BFF"), ("Sky", "#5BC0F8"), ("Pink", "#F27BB0"), ("Lime", "#9BD36A"), ("Orange", "#F2994A"), ("Cyan", "#56CCF2"), ("Red", "#E70013"), ("Yellow", "#F2D94E")];

pub fn header(ui: &mut Ui, s: &str) { ui.label(RichText::new(s).font(bold(11.0)).color(th().dim)); }
fn item(ui: &mut Ui, s: &str, key: &str) -> bool { ui.add(Button::new(s).shortcut_text(key)).clicked() }
fn can(ui: &mut Ui, yes: bool, s: &str, key: &str) -> bool { ui.add_enabled(yes, Button::new(s).shortcut_text(key)).clicked() }
fn tick(ui: &mut Ui, on: bool, s: &str) -> bool { ui.selectable_label(on, s).clicked() }

impl App {
    /// "Colour ▸" with the twelve names, and any other by its code. `set` receives "#RRGGBB".
    pub fn colour_menu(&mut self, ui: &mut Ui, set: impl Fn(&mut Song, String) + Clone + 'static) {
        ui.menu_button("Colour", |ui| {
            for (n, c) in COLOUR_NAMES {
                let b = ui.add(Button::new(format!("      {n}")));
                ui.painter().rect_filled(Rect::from_center_size(pos2(b.rect.left() + 13.0, b.rect.center().y), Vec2::splat(12.0)), 3, hex(c));
                if b.clicked() { self.edit(|d| set(d, c.into())); }
            }
            if ui.button("Custom…").clicked() {
                self.ask = Some(Ask::Name("Colour (#RRGGBB)".into(), "#".into(), Box::new(move |a, s| {
                    if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) { a.edit(|d| set(d, s)); } else { a.fail("A colour looks like #FF5A3C."); }
                })));
            }
        });
    }
    fn rename(&mut self, title: &str, now: &str, set: impl FnOnce(&mut Song, String) + 'static) { self.ask = Some(Ask::Name(title.into(), now.into(), Box::new(move |a, s| a.edit(|d| set(d, s))))); }

    /// The menu of the playlist or the piano roll, where the button was let go.
    pub fn spot_ui(&mut self) {
        let Some((at, spot, shown)) = self.spot.clone() else { return };
        // the click that asked for the menu must not close it again
        if !shown { if let Some(s) = &mut self.spot { s.2 = true; } self.ctx.request_repaint(); return; }
        let id = Id::unique("spot");
        let mut open = true;
        Popup::new(id, self.ctx.clone(), PopupAnchor::Position(at), LayerId::new(Order::Foreground, id)).kind(PopupKind::Menu).layout(Layout::top_down_justified(Align::Min)).style(containers::menu::menu_style).open_bool(&mut open).show(|ui| {
            ui.set_min_width(200.0);
            match &spot { Spot::Note => self.note_menu(ui), Spot::Roll(p, b) => self.roll_menu(ui, *p, *b), Spot::Clip(id) => self.clip_menu(ui, id), Spot::Line(k, b) => self.line_menu(ui, *k, *b) }
        });
        if !open { self.spot = None; }
    }

    // ---- piano roll ----
    fn notes(&self) -> Vec<Note> { self.doc.song().cur().data.get(&self.ch).map(|c| c.notes.clone()).unwrap_or_default() }
    fn on_notes(&mut self, f: impl Fn(&mut Note)) {
        let (sel, id) = (self.roll.sel.clone(), self.ch.clone());
        self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for (_, n) in c.notes.iter_mut().enumerate().filter(|(i, _)| sel.contains(i)) { f(n); } });
    }
    fn put_notes(&mut self, v: Vec<Note>) {
        let (id, k) = (self.ch.clone(), v.len());
        let n = self.edit(|d| { let c = d.cur_mut().data.entry(id).or_default(); let n = c.notes.len(); c.notes.extend(v); n });
        self.roll.sel = (n..n + k).collect();
    }
    fn note_menu(&mut self, ui: &mut Ui) {
        let all = self.notes();
        let Some(first) = self.roll.sel.iter().min().and_then(|i| all.get(*i)).cloned() else { return };
        header(ui, &if self.roll.sel.len() > 1 { format!("{} notes", self.roll.sel.len()) } else { format!("{} · velocity {:.0}", note_name(first.p), first.v) });
        if item(ui, "Velocity…", "") { self.ask = Some(Ask::Name("Velocity (1 to 127)".into(), format!("{:.0}", first.v), Box::new(|a, s| match s.parse::<f32>() { Ok(v) if (1.0..=127.0).contains(&v) => a.on_notes(|n| n.v = v), _ => a.fail("The velocity is a number from 1 to 127.") }))); }
        ui.menu_button("Length", |ui| for (l, n) in LENGTHS { if tick(ui, (first.d - l).abs() < 1e-6, n) { self.on_notes(|x| x.d = l); self.roll.len = l; } });
        ui.menu_button("Transpose", |ui| for (k, n) in [(12, "+1 octave"), (7, "+5th"), (1, "+1 semitone"), (-1, "−1 semitone"), (-7, "−5th"), (-12, "−1 octave")] { if ui.button(n).clicked() { self.on_notes(|x| x.p = (x.p + k).clamp(0, 127)); } });
        if item(ui, "Duplicate after", "Ctrl+B") {
            let mut v: Vec<Note> = all.iter().enumerate().filter(|(i, _)| self.roll.sel.contains(i)).map(|x| x.1.clone()).collect();
            let by = v.iter().map(|n| n.s + n.d).fold(0.0, f64::max) - v.iter().map(|n| n.s).fold(f64::MAX, f64::min);
            for n in &mut v { n.s += by; }
            self.put_notes(v);
        }
        if item(ui, "Quantize", "Ctrl+Q") { self.quantize(); }
        if item(ui, "Make legato", "") { self.on_notes(|n| if let Some(e) = all.iter().map(|x| x.s).filter(|s| *s > n.s + 1e-6).reduce(f64::min) { n.d = e - n.s; }); }
        ui.separator();
        if item(ui, "Select all", "Ctrl+A") { self.roll.sel = (0..all.len()).collect(); }
        if item(ui, "Copy", "Ctrl+C") { self.copy_notes(false, true); }
        if item(ui, "Delete", "Del") { self.copy_notes(true, false); }
    }
    fn roll_menu(&mut self, ui: &mut Ui, pitch: i32, beat: f64) {
        header(ui, &format!("{} · beat {:.2}", note_name(pitch), beat + 1.0));
        ui.menu_button("Add a chord here", |ui| for (n, v) in CHORDS { if ui.button(n).clicked() {
            let d = self.roll.len;
            self.put_notes(v.iter().map(|k| Note { s: beat, d, p: (pitch + k).min(127), v: 100.0, ..Default::default() }).collect());
            for k in v { self.touch((pitch + k).min(127)); }
        } });
        if can(ui, !self.roll.clip.is_empty(), "Paste here", "Ctrl+V") { let mut v = self.roll.clip.clone(); let a = v.iter().map(|n| n.s).fold(f64::MAX, f64::min); for n in &mut v { n.s += beat - a; } self.put_notes(v); }
        if item(ui, "Select all", "Ctrl+A") { self.roll.sel = (0..self.notes().len()).collect(); }
        if item(ui, "Quantize all", "") { self.roll.sel.clear(); self.quantize(); }
        ui.menu_button("New note length", |ui| for (l, n) in LENGTHS { if tick(ui, (self.roll.len - l).abs() < 1e-6, n) { self.roll.len = l; } });
        ui.menu_button("Snap", |ui| for (i, s) in SNAPS.iter().enumerate() { if tick(ui, self.snap == i, s.0) { self.snap = i; } });
        ui.menu_button("Tool", |ui| for (on, n) in [(false, "Draw"), (true, "Delete")] { if tick(ui, self.roll.erase == on, n) { self.roll.erase = on; } });
        ui.separator();
        if item(ui, "Clear every note", "") { let id = self.ch.clone(); self.roll.sel.clear(); self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { c.notes.clear(); }); }
    }
    /// Plays a note of the chosen channel once.
    fn touch(&mut self, pitch: i32) { if let Some(i) = self.doc.song().channels.iter().position(|c| c.id == self.ch) { self.hit(i, pitch); } }

    // ---- playlist ----
    fn clip_menu(&mut self, ui: &mut Ui, id: &str) {
        let s = self.song();
        let Some(c) = s.playlist.clips.iter().find(|c| c.id == id).cloned() else { return };
        let ctx = self.ctx.clone();
        let id = c.id.clone();
        let target = c.target.clone();
        if c.kind == "pattern" {
            let Some(p) = s.pattern(&c.target) else { return };
            header(ui, &p.name);
            if item(ui, "Open in the channel rack", "F6") { self.go_pattern(&c.target); self.wins.open(&ctx, Win::Rack); }
            if item(ui, "Open in the piano roll", "F7") { self.go_pattern(&c.target); self.wins.open(&ctx, Win::Piano); }
            if item(ui, "Rename the pattern…", "") { let t = target.clone(); self.rename("Rename the pattern", &p.name, move |d, n| if let Some(p) = d.pattern_mut(&t) { p.name = n; }); }
            let t = target.clone();
            self.colour_menu(ui, move |d, c| if let Some(p) = d.pattern_mut(&t) { p.color = c; });
            if item(ui, "Make unique", "") { self.edit(|d| { let Some(mut p) = d.pattern(&target).cloned() else { return }; p.id = uid(); p.name += " (u)"; if let Some(x) = d.playlist.clips.iter_mut().find(|x| x.id == id) { x.target.clone_from(&p.id); } d.patterns.push(p); }); }
        } else {
            let Some(ch) = s.channel(&c.target) else { return };
            header(ui, &ch.name);
            if item(ui, "Show its mixer track", "F9") { self.ins = ch.insert.unwrap_or(0); self.wins.open(&ctx, Win::Mixer); }
            if item(ui, "Rename…", "") { let t = target.clone(); self.rename("Rename the sound", &ch.name, move |d, n| if let Some(p) = d.channel_mut(&t) { p.name = n; }); }
            let t = target.clone();
            self.colour_menu(ui, move |d, c| if let Some(p) = d.channel_mut(&t) { p.color = c; });
        }
        ui.separator();
        if item(ui, "Duplicate after", "Ctrl+B") { self.edit(|d| { let mut n = c.clone(); n.id = uid(); n.start += n.len; d.playlist.clips.push(n); }); }
        if item(ui, if c.mute { "Unmute" } else { "Mute" }, "") { self.edit(|d| for x in &mut d.playlist.clips { if x.id == id { x.mute ^= true; } }); }
        if c.kind == "pattern" && item(ui, "Fit to the pattern's length", "") { self.edit(|d| { let l = d.pattern(&target).map(|p| d.pattern_beats(p)); if let (Some(l), Some(x)) = (l, d.playlist.clips.iter_mut().find(|x| x.id == id)) { x.len = l; } }); }
        let at = self.rounded(if s.song_mode() && self.playing() { self.pos() } else { self.list.mark });
        if can(ui, at > c.start + 1e-6 && at < c.start + c.len - 1e-6, "Split at the playhead", "") {
            self.edit(|d| {
                let bpm = d.bpm;
                let Some(x) = d.playlist.clips.iter_mut().find(|x| x.id == id) else { return };
                let mut r = x.clone();
                let by = at - x.start;
                r.id = uid(); r.start = at; r.len = x.len - by;
                r.off += if x.kind == "audio" { by * 60.0 / bpm } else { by };
                x.len = by;
                d.playlist.clips.push(r);
            });
        }
        ui.separator();
        if item(ui, "Delete", "Del") { self.edit(|d| d.playlist.clips.retain(|x| x.id != id)); }
        if c.kind == "pattern" && item(ui, "Delete every clip of this pattern", "") { self.edit(|d| d.playlist.clips.retain(|x| x.kind != "pattern" || x.target != target)); }
    }
    fn line_menu(&mut self, ui: &mut Ui, k: usize, beat: f64) {
        let s = self.song();
        header(ui, &format!("{} · bar {:.0}", s.playlist.tracks.get(k).map_or("", |t| t.name.as_str()), (beat / s.sig).floor() + 1.0));
        if item(ui, &format!("Place “{}” here", s.cur().name), "") { let id = s.current_pattern.clone(); self.edit(|d| { d.place_pattern(&id, beat, k); d.mode = "song".into(); }); }
        ui.menu_button("Place a pattern", |ui| ScrollArea::vertical().max_height(400.0).show(ui, |ui| for p in &s.patterns { if ui.button(&p.name).clicked() { self.edit(|d| { d.place_pattern(&p.id, beat, k); d.mode = "song".into(); }); ui.close(); } }));
        if can(ui, !self.list.clip.is_empty(), "Paste here", "") {
            let mut v = self.list.clip.clone();
            let (a, t) = (v.iter().map(|c| c.start).fold(f64::MAX, f64::min), v.iter().map(|c| c.track).min().unwrap_or(0));
            for c in &mut v { c.id = uid(); c.start += beat - a; c.track = c.track - t + k; }
            self.edit(|d| { let n = v.iter().map(|c| c.track + 1).max().unwrap_or(0); while d.playlist.tracks.len() < n { d.add_track(); } d.playlist.clips.extend(v); });
        }
        if item(ui, "Import a sound here…", "") && let Some(f) = crate::app::ask_sound() { self.add_sound_file(&f, Some((beat, k))); }
        if item(ui, "Play from here", "") { if !s.song_mode() { self.set_mode(true); self.sync(); } self.list.mark = beat; self.send(Cmd::Play(beat)); }
        ui.separator();
        ui.menu_button("Tool", |ui| for (t, n) in [(Tool::Draw, "Draw"), (Tool::Paint, "Paint"), (Tool::Delete, "Delete"), (Tool::Mute, "Mute")] { if tick(ui, self.tool == t, n) { self.tool = t; } });
        ui.menu_button("Track", |ui| self.track_menu(ui, k));
    }
    pub fn track_menu(&mut self, ui: &mut Ui, k: usize) {
        let s = self.song();
        let Some(t) = s.playlist.tracks.get(k) else { return };
        header(ui, &t.name);
        if item(ui, "Rename…", "") { self.rename("Rename the track", &t.name, move |d, n| if let Some(t) = d.playlist.tracks.get_mut(k) { t.name = n; }); }
        if item(ui, if t.mute { "Unmute" } else { "Mute" }, "") { self.edit(|d| d.playlist.tracks[k].mute ^= true); }
        if item(ui, "Solo", "") { self.edit(|d| { let alone = d.playlist.tracks.iter().enumerate().all(|(i, t)| t.mute == (i != k)); for (i, t) in d.playlist.tracks.iter_mut().enumerate() { t.mute = !alone && i != k; } }); }
        if item(ui, "Insert a track above", "") { self.edit(|d| { let n = d.add_track(); let t = d.playlist.tracks.remove(n); d.playlist.tracks.insert(k, t); for c in &mut d.playlist.clips { if c.track >= k { c.track += 1; } } }); }
        if item(ui, "Add a track at the end", "") { self.edit(|d| { d.add_track(); }); }
        ui.separator();
        if item(ui, "Delete the clips on this track", "") { self.edit(|d| d.playlist.clips.retain(|c| c.track != k)); }
    }

    // ---- patterns ----
    pub fn pattern_menu(&mut self, ui: &mut Ui, id: &str) {
        let s = self.song();
        let Some(p) = s.pattern(id) else { return };
        let i = id.to_string();
        header(ui, &p.name);
        if item(ui, "Select", "") { self.go_pattern(id); }
        if item(ui, "Open in the channel rack", "") { self.go_pattern(id); self.wins.open(&self.ctx.clone(), Win::Rack); }
        if item(ui, "Rename…", "") { let i = i.clone(); self.rename("Rename the pattern", &p.name, move |d, n| if let Some(p) = d.pattern_mut(&i) { p.name = n; }); }
        { let i = i.clone(); self.colour_menu(ui, move |d, c| if let Some(p) = d.pattern_mut(&i) { p.color = c; }); }
        if item(ui, "Clone", "") { self.go_pattern(id); self.clone_pattern(); }
        ui.separator();
        if can(ui, s.patterns.len() > 1, "Delete", "") { self.delete_pattern(id); }
    }
    pub fn delete_pattern(&mut self, id: &str) {
        let (id, n) = (id.to_string(), self.doc.song().pattern(id).map(|p| p.name.clone()).unwrap_or_default());
        self.ask = Some(Ask::Sure(format!("Delete “{n}”?"), "Its clips in the playlist go too. Ctrl+Z brings it back.".into(), Box::new(move |a| { a.roll.sel.clear(); a.edit(|d| d.delete_pattern(&id)); })));
    }

    // ---- channels ----
    pub fn delete_channels(&mut self, ids: &[String]) {
        if ids.is_empty() { return; }
        let names: Vec<String> = ids.iter().filter_map(|i| self.doc.song().channel(i).map(|c| c.name.clone())).collect();
        for i in ids { self.wins.close(&Win::Inst(i.clone())); self.rack.sel.remove(i); }
        self.edit(|d| for i in ids { d.delete_channel(i); });
        if ids.contains(&self.ch) { self.ch = self.doc.song().channels.iter().find(|c| c.kind != "audio").map(|c| c.id.clone()).unwrap_or_default(); self.roll.sel.clear(); }
        self.say(format!("Deleted {}. Ctrl+Z brings back.", if names.len() > 2 { format!("{} channels", names.len()) } else { names.join(" and ") }));
    }
    pub fn solo_channel(&mut self, id: &str) { self.edit(|d| { let alone = d.channels.iter().all(|c| c.mute == (c.id != id)); for c in &mut d.channels { c.mute = !alone && c.id != id; } }); }
    /// Up or down past the next channel that the rack shows.
    pub fn move_channel(&mut self, id: &str, by: i64) {
        self.edit(|d| {
            let shown: Vec<usize> = (0..d.channels.len()).filter(|i| d.channels[*i].kind != "audio").collect();
            let Some(k) = shown.iter().position(|i| d.channels[*i].id == id) else { return };
            if let Some(j) = usize::try_from(k as i64 + by).ok().and_then(|j| shown.get(j)) { d.channels.swap(shown[k], *j); }
        });
    }
    pub fn select_channels(&mut self) { self.rack.sel = self.doc.song().channels.iter().filter(|c| c.kind != "audio").map(|c| c.id.clone()).collect(); }
    pub fn insert_menu(&mut self, ui: &mut Ui, id: &str) {
        let s = self.song();
        let Some(c) = s.channel(id) else { return };
        header(ui, "Goes to mixer track");
        if ui.button("Next free track").clicked() { self.edit(|d| { let i = d.free_insert(); d.mixer[i].name = c.name.chars().take(16).collect(); if let Some(c) = d.channel_mut(id) { c.insert = Some(i); } }); }
        ui.separator();
        ScrollArea::vertical().max_height(380.0).show(ui, |ui| for (i, m) in s.mixer.iter().enumerate() {
            if tick(ui, c.insert.unwrap_or(0) == i, &if i == 0 { "Master (no track)".into() } else { format!("{i} · {}", m.name) }) { self.edit(|d| if let Some(c) = d.channel_mut(id) { c.insert = Some(i); }); ui.close(); }
        });
    }
    pub fn step_menu(&mut self, ui: &mut Ui, id: &str) {
        let fill = |a: &mut App, f: &dyn Fn(usize, usize, &[Step]) -> Step| a.edit(|d| { let n = (d.pattern_beats(d.cur()) * 4.0).round() as usize; let c = d.cur_mut().data.entry(id.into()).or_default(); let mut old = c.steps.clone(); old.resize(n, Step::OFF); c.steps = (0..n).map(|i| f(i, n, &old)).collect(); });
        for (k, n) in [(1usize, "Fill every step"), (2, "Fill each 2 steps"), (4, "Fill each 4 steps"), (8, "Fill each 8 steps")] { if ui.button(n).clicked() { fill(self, &|i, _, _| Step::On(i % k == 0)); } }
        if ui.button("Off-beats").clicked() { fill(self, &|i, _, _| Step::On(i % 4 == 2)); }
        if ui.button("Randomize").clicked() { let r: Vec<u8> = uid().bytes().chain((0..64).flat_map(|_| uid().into_bytes())).collect(); fill(self, &|i, _, _| Step::On(r[(i * 2) % r.len()] as usize * 7 % 16 < 5)); }
        ui.separator();
        if ui.button("Shift left").clicked() { fill(self, &|i, n, o| o[(i + 1) % n]); }
        if ui.button("Shift right").clicked() { fill(self, &|i, n, o| o[(i + n - 1) % n]); }
        if ui.button("Reverse").clicked() { fill(self, &|i, n, o| o[n - 1 - i]); }
        if ui.button("Invert").clicked() { fill(self, &|i, _, o| Step::On(!o[i].is_on())); }
        ui.separator();
        if ui.button("Clear").clicked() { fill(self, &|_, _, _| Step::OFF); }
    }
    pub fn channel_menu(&mut self, ui: &mut Ui, id: &str) {
        let s = self.song();
        let Some(c) = s.channel(id) else { return };
        let i = id.to_string();
        let ctx = self.ctx.clone();
        header(ui, &c.name);
        if item(ui, "Open the instrument", "") { self.ch = i.clone(); self.wins.open(&ctx, Win::Inst(i.clone())); }
        if item(ui, "Piano roll", "F7") { self.ch = i.clone(); self.roll.sel.clear(); self.wins.open(&ctx, Win::Piano); }
        if item(ui, "Rename…", "") { let i = i.clone(); self.rename("Rename the channel", &c.name, move |d, n| if let Some(c) = d.channel_mut(&i) { c.name = n; }); }
        { let i = i.clone(); self.colour_menu(ui, move |d, c| if let Some(x) = d.channel_mut(&i) { x.color = c; }); }
        ui.menu_button("Mixer track", |ui| self.insert_menu(ui, id));
        ui.menu_button("Steps", |ui| self.step_menu(ui, id));
        ui.separator();
        if item(ui, "Clone", "") { self.edit(|d| { let Some(k) = d.channels.iter().position(|c| c.id == id) else { return }; let mut n = d.channels[k].clone(); n.id = uid(); n.name += " 2"; for p in &mut d.patterns { if let Some(x) = p.data.get(id).cloned() { p.data.insert(n.id.clone(), x); } } d.channels.insert(k + 1, n); }); }
        if item(ui, "Move up", "Alt+↑") { self.move_channel(id, -1); }
        if item(ui, "Move down", "Alt+↓") { self.move_channel(id, 1); }
        if item(ui, if c.mute { "Unmute" } else { "Mute" }, "") { self.edit(|d| if let Some(c) = d.channel_mut(id) { c.mute ^= true; }); }
        if item(ui, "Solo", "") { self.solo_channel(id); }
        if item(ui, "Clear steps and notes", "") { self.edit(|d| { d.cur_mut().data.remove(id); }); }
        ui.separator();
        if item(ui, "Select all channels", "Ctrl+A") { self.select_channels(); }
        let n = self.rack.sel.len();
        if n > 1 && item(ui, &format!("Delete {n} selected channels"), "Del") { let v: Vec<String> = self.rack.sel.iter().cloned().collect(); self.delete_channels(&v); }
        if item(ui, "Delete the channel", if n > 1 { "" } else { "Del" }) { self.delete_channels(&[i]); }
    }
    /// The empty part of the channel rack.
    pub fn rack_menu(&mut self, ui: &mut Ui) {
        header(ui, "Channel rack");
        ui.menu_button("Add an instrument", |ui| if let Some(k) = inst_menu(ui, &self.plugins(true)) { self.add_inst(&k, ""); });
        if item(ui, "Plugin library…", "F8") { self.open_shelf(); }
        ui.separator();
        if item(ui, "Select all channels", "Ctrl+A") { self.select_channels(); }
        let n = self.rack.sel.len();
        if can(ui, n > 0, "Clear the selection", "Esc") { self.rack.sel.clear(); }
        if can(ui, n > 0, &format!("Delete the selected channels{}", if n > 0 { format!(" ({n})") } else { String::new() }), "Del") { let v: Vec<String> = self.rack.sel.iter().cloned().collect(); self.delete_channels(&v); }
        ui.separator();
        if item(ui, "Clear this pattern", "") { self.edit(|d| d.cur_mut().data.clear()); }
        if item(ui, "Unmute all", "") { self.edit(|d| for c in &mut d.channels { c.mute = false; }); }
    }

    // ---- mixer ----
    pub fn strip_menu(&mut self, ui: &mut Ui, i: usize) {
        let s = self.song();
        let Some(m) = s.mixer.get(i) else { return };
        header(ui, &if i == 0 { "Master".into() } else { format!("{i} · {}", m.name) });
        if item(ui, "Rename…", "") { self.rename("Rename the mixer track", &m.name, move |d, n| if let Some(m) = d.mixer.get_mut(i) { m.name = n; }); }
        self.colour_menu(ui, move |d, c| if let Some(m) = d.mixer.get_mut(i) { m.extra.insert("color".into(), c.into()); });
        if i > 0 { ui.menu_button("Goes to", |ui| for (k, x) in s.mixer.iter().enumerate().filter(|(k, _)| *k != i && !crate::mixer::feeds(&s, *k, i)) { if tick(ui, m.route.unwrap_or(0) == k, &if k == 0 { "Master".into() } else { format!("{k} · {}", x.name) }) { self.edit(|d| d.mixer[i].route = Some(k)); } }); }
        if item(ui, if m.mute { "Unmute" } else { "Mute" }, "") { self.edit(|d| d.mixer[i].mute ^= true); }
        if i > 0 && item(ui, if m.solo { "Unsolo" } else { "Solo" }, "") { self.edit(|d| d.mixer[i].solo ^= true); }
        if i > 0 && item(ui, if m.armed { "Stop recording into it" } else { "Record the microphone into it" }, "") { self.arm(i); }
        ui.separator();
        if item(ui, "Reset volume and pan", "") { self.edit(|d| { d.mixer[i].vol_db = 0.0; d.mixer[i].pan = 0.0; }); }
        let mut kind = None;
        ui.menu_button("Add an effect", |ui| kind = fx_menu(ui, &self.plugins(false)));
        if let Some(k) = kind { self.add_fx(i, &k); }
        ui.menu_button("Ready chains", |ui| for (n, v) in &defs().chains { if ui.button(n).clicked() { self.chain(i, v); } });
        if can(ui, !m.fx.is_empty(), "Remove all effects", "") { for f in &m.fx { self.wins.close(&Win::Fx(f.id.clone())); } self.edit(|d| d.mixer[i].fx.clear()); }
        ui.separator();
        let used = s.channels.iter().any(|c| c.insert == Some(i)) || s.mixer.iter().any(|m| m.route == Some(i));
        // only the last one: the others are known by their number
        if can(ui, i > 0 && !used && i + 1 == s.mixer.len(), "Delete this track", "") { self.edit(|d| { d.mixer.pop(); }); self.ins = self.ins.min(i - 1); }
    }
    /// The mixer track that recordings go to; one at most.
    pub fn arm(&mut self, i: usize) { self.edit(|d| { let on = !d.mixer[i].armed; for m in &mut d.mixer { m.armed = false; } d.mixer[i].armed = on; }); }
    pub fn rec_track(&self) -> usize { self.doc.song().mixer.iter().position(|m| m.armed).unwrap_or(self.ins) }
}

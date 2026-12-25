//! The drum pad, and takes: a recording that begins with the first note, ends by itself after some bars, and is a
//! pattern of its own. The pads are kept in the song, as the earlier versions kept them.
use crate::app::{App, Drag, sound_name};
use crate::look::*;
use crate::widgets::*;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::model::{COLORS, NewChannel, Note, Song, Step, note_name};
use musico_core::packs;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Serialize, Deserialize)]
pub struct Pad {
    #[serde(default)] ch: Option<String>, #[serde(default = "d_note")] note: i32, #[serde(default)] key: String, #[serde(default)] name: String, #[serde(default)] color: String, #[serde(default = "d_vel")] vel: f32,
    #[serde(flatten)] extra: Map<String, Value>,
}
fn d_note() -> i32 { 60 }
fn d_vel() -> f32 { 110.0 }
/// The keys, from the top left. The first row of pads is the top one.
const KEYS: [&str; 16] = ["Digit1", "Digit2", "Digit3", "Digit4", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyA", "KeyS", "KeyD", "KeyF", "KeyZ", "KeyX", "KeyC", "KeyV"];
fn short(code: &str) -> &str { code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")).unwrap_or("") }
fn code(k: Key) -> Option<String> { let n = k.name(); (n.len() == 1).then(|| n.chars().next()).flatten().and_then(|c| if c.is_ascii_digit() { Some(format!("Digit{c}")) } else if c.is_ascii_uppercase() { Some(format!("Key{c}")) } else { None }) }

fn pads(s: &Song) -> Vec<Pad> {
    let mut v: Vec<Pad> = s.extra.get("drumpad").and_then(|d| serde_json::from_value(d["pads"].clone()).ok()).unwrap_or_else(|| {
        let mut drums = s.channels.iter().filter(|c| c.kind == "sampler");
        KEYS.iter().enumerate().map(|(i, k)| { let c = drums.next(); Pad { ch: c.map(|c| c.id.clone()), note: c.map_or(60, |c| c.root), key: k.to_string(), name: c.map_or(String::new(), |c| c.name.clone()), color: c.map_or(COLORS[i % COLORS.len()].into(), |c| c.color.clone()), vel: 110.0, extra: Map::new() } }).collect()
    });
    for i in v.len()..16 { v.push(Pad { ch: None, note: 60, key: String::new(), name: String::new(), color: COLORS[i % COLORS.len()].into(), vel: 110.0, extra: Map::new() }); }
    v.truncate(16);
    v
}
/// A hit goes to the nearest step: as a step of the rack where the channel has no notes, otherwise as a note.
fn write(s: &mut Song, ch: &str, note: i32, vel: f32, step: usize) {
    let plain = s.channel(ch).is_some_and(|c| c.kind == "sampler" && c.root == note);
    let c = s.cur_mut().data.entry(ch.into()).or_default();
    if plain && c.notes.is_empty() {
        while c.steps.len() <= step { c.steps.push(Step::OFF); }
        c.steps[step] = Step::Vel(vel.round().into());
    } else { c.notes.push(Note { s: step as f64 / 4.0, d: 0.25, p: note, v: vel.round().into(), ..Default::default() }); }
}

pub struct Pads { edit: bool, sel: usize, wait: bool, lit: [Option<Instant>; 16], held: HashMap<Key, (String, i32)>, mouse: Option<(String, i32)>, late: Vec<(String, i32, f32, usize, f64)>, take: Option<Option<Instant>>, bars: u32 }
impl Default for Pads { fn default() -> Pads { Pads { edit: false, sel: 0, wait: false, lit: [None; 16], held: HashMap::new(), mouse: None, late: vec![], take: None, bars: 2 } } }

impl App {
    fn set_pad(&mut self, i: usize, f: impl FnOnce(&mut Pad)) { self.set_pads(|v| f(&mut v[i])); }
    fn set_pads(&mut self, f: impl FnOnce(&mut Vec<Pad>)) {
        self.edit(|d| { let mut v = pads(d); f(&mut v); let mut o = d.extra.get("drumpad").and_then(Value::as_object).cloned().unwrap_or_default(); o.insert("pads".into(), json!(v)); d.extra.insert("drumpad".into(), o.into()); });
    }
    fn on_pad(&mut self, i: usize, id: &str) {
        let Some((n, c, r)) = self.doc.song().channel(id).map(|c| (c.name.clone(), c.color.clone(), c.root)) else { return };
        self.set_pad(i, |p| (p.ch, p.name, p.color, p.note) = (Some(id.into()), n, c, r));
    }
    fn hit_pad(&mut self, i: usize, vel: Option<f32>) -> Option<(String, i32)> {
        self.pads.lit[i] = Some(Instant::now());
        if self.pads.edit { self.pads.sel = i; }
        let p = pads(self.doc.song()).swap_remove(i);
        let id = p.ch?;
        let at = self.doc.song().channels.iter().position(|c| c.id == id)?;
        let vel = vel.unwrap_or(p.vel).clamp(1.0, 127.0);
        let first = !self.pads.edit && self.begin_take();
        self.send(Cmd::On { ch: at as u32, pitch: p.note, vel });
        if self.recording_notes() {
            let len = self.doc.song().pattern_beats(self.doc.song().cur());
            let step = if first { 0 } else { (self.pos().rem_euclid(len) * 4.0).round() as usize % (len * 4.0) as usize };
            self.pads.late.push((id.clone(), p.note, vel, step, len));
        }
        Some((id, p.note))
    }
    fn lift_pad(&mut self, (id, pitch): (String, i32)) { if let Some(i) = self.doc.song().channels.iter().position(|c| c.id == id) { self.send(Cmd::Off { ch: i as u32, pitch }); } }
    /// A key while the drum pad is in front. False: it is not a pad's.
    pub fn pad_key(&mut self, k: Key, again: bool) -> bool {
        if self.pads.wait {
            if k == Key::Escape { self.pads.wait = false; return true; }
            let Some(c) = code(k) else { return false };
            let i = self.pads.sel;
            self.pads.wait = false;
            self.set_pads(|v| { for p in v.iter_mut().filter(|p| p.key == c) { p.key.clear(); } v[i].key = c; });
            return true;
        }
        let Some(i) = code(k).and_then(|c| pads(self.doc.song()).iter().position(|p| p.key == c)) else { return false };
        if !again && let Some(h) = self.hit_pad(i, None) { self.pads.held.insert(k, h); }
        true
    }
    pub fn pad_key_up(&mut self, k: Key) { if let Some(h) = self.pads.held.remove(&k) { self.lift_pad(h); } }
    pub fn pads_let_go(&mut self) { for (_, h) in std::mem::take(&mut self.pads.held) { self.lift_pad(h); } }

    // ---- takes ----
    pub fn take_state(&self) -> Option<bool> { self.pads.take.map(|t| t.is_some()) }
    /// Ready for the first note, or not any more.
    pub fn arm_take(&mut self) {
        match self.pads.take { Some(Some(_)) => { self.stop_recording(); self.pads.take = None; } Some(None) => self.pads.take = None, None => { if self.recording || self.playing() { self.stop(); } self.pads.take = Some(None); self.say("The first note starts the recording."); } }
    }
    /// The first note has come: a new pattern, and off it goes. False when nothing waited for it.
    pub fn begin_take(&mut self) -> bool {
        if self.pads.take != Some(None) || self.recording { return false; }
        let bars = self.pads.bars;
        self.edit(|d| { let n = 1 + d.patterns.iter().filter(|p| p.name.starts_with("Take ")).count(); let id = d.add_pattern(Some(&format!("Take {n}"))); if let Some(p) = d.pattern_mut(&id) { p.bars = Some(bars.into()); } d.current_pattern = id; d.mode = "pat".into(); });
        self.force_sync();
        self.pads.take = Some(Some(Instant::now()));
        self.record_notes("Recording");
        true
    }
    /// What was hit is written once the playhead is past it, or it would sound twice.
    pub fn write_hits(&mut self, all: bool) {
        if self.pads.late.is_empty() { return; }
        let pos = self.pos();
        let (now, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pads.late).into_iter().partition(|(_, _, _, step, len)| all || (pos - *step as f64 / 4.0).rem_euclid(*len) < len / 2.0);
        self.pads.late = wait;
        if !now.is_empty() { self.edit(|d| for (ch, note, vel, step, _) in &now { write(d, ch, *note, *vel, *step); }); }
    }
    pub fn pads_frame(&mut self) {
        self.write_hits(false);
        let Some(Some(t)) = self.pads.take else { return };
        if !self.recording { self.pads.take = None; return; }
        let s = self.doc.song();
        if t.elapsed().as_secs_f64() >= f64::from(self.pads.bars) * s.sig * 60.0 / s.bpm {
            let n = s.cur().name.clone();
            self.stop_recording();
            self.pads.take = None;
            self.say(format!("“{n}” is a pattern now. Space plays it."));
        }
    }
    /// The two controls of a take in a window's header.
    pub fn take_ui(&mut self, ui: &mut Ui, x: &mut f32, head: Rect) {
        let st = self.take_state();
        if self.head_btns(ui, x, head, &[(match st { None => "Record a take", Some(false) => "Play the first note", Some(true) => "Recording" }, st.is_some())]).is_some() { self.arm_take(); }
        const B: [u32; 4] = [1, 2, 4, 8];
        let name = |b: u32| if b == 1 { "1 bar".to_string() } else { format!("{b} bars") };
        let r = Rect::from_min_size(pos2(*x, head.top()), vec2(76.0, head.height()));
        if r.right() < head.right() { if let Some(i) = pick(ui, r, "bars", &name(self.pads.bars), || B.map(name).into()) && st != Some(true) { self.pads.bars = B[i]; } *x = r.right() + 6.0; }
    }

    pub fn pads_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect) {
        let t = th();
        let mut x = head.left();
        if self.head_btns(ui, &mut x, head, &[("Set up", self.pads.edit)]).is_some() { self.pads.edit ^= true; self.pads.wait = false; }
        self.take_ui(ui, &mut x, head);
        let s = self.song();
        let v = pads(&s);
        let g = body.shrink(12.0);
        let side = if self.pads.edit { 250f32.min(g.width() * 0.5) } else { 0.0 };
        // square at any size
        let z = ((g.width() - side) / 4.0).min(g.height() / 4.0);
        let from = pos2(g.left() + (g.width() - side - z * 4.0) * 0.5, g.top() + (g.height() - z * 4.0) * 0.5);
        for (i, pad) in v.iter().enumerate() {
            let r = Rect::from_min_size(from + vec2((i % 4) as f32 * z, (i / 4) as f32 * z), Vec2::splat(z)).shrink(4.0);
            let c = pad.ch.as_deref().and_then(|id| s.channels.iter().position(|c| c.id == id));
            let x = ui.interact(r, ui.scope_id().with(("pad", i)), Sense::click_and_drag());
            let color = if c.is_some() { hex(&pad.color) } else { t.line };
            let lv = self.pads.lit[i].map_or(0.0, |t| (1.0 - t.elapsed().as_secs_f32() * 4.0).max(0.0));
            if lv > 0.0 { ui.ctx().request_repaint(); }
            if c.is_some() { shade(ui.painter(), r, 8, mix(t.raise1, color, 0.14 + lv * 0.8), mix(t.raise2, color, 0.08 + lv * 0.6)); } else { sunken(ui.painter(), r, 8); }
            let on = self.pads.edit && self.pads.sel == i;
            let over = x.dnd_hover_payload::<Drag>().is_some();
            ui.painter().rect_stroke(r, 8, Stroke::new(if on || over { 2.0 } else { 1.0 }, if on || over { t.accent } else { mix(t.line, color, 0.45) }), StrokeKind::Inside);
            put(ui.painter(), r.left_top() + vec2(9.0, 12.0), Align2::LEFT_CENTER, short(&pad.key), mono(10.5), t.muted);
            let name = c.map_or("Empty", |c| if pad.name.is_empty() { s.channels[c].name.as_str() } else { pad.name.as_str() });
            put_in(ui.painter(), r.shrink(6.0), Align::Center, name, bold(12.0), if c.is_some() { t.text } else { t.dim });
            if c.is_some_and(|c| s.channels[c].kind != "sampler") { put(ui.painter(), r.right_bottom() - vec2(8.0, 11.0), Align2::RIGHT_CENTER, &note_name(pad.note), mono(10.0), t.muted); }
            if x.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) {
                // harder near the top
                let y = ui.input(|i| i.pointer.interact_pos()).map_or(0.5, |p| (p.y - r.top()) / r.height());
                if let Some(h) = self.hit_pad(i, (!self.pads.edit).then_some(60.0 + 67.0 * (1.0 - y))) { self.pads.mouse = Some(h); }
            }
            if let Some(d) = x.dnd_release_payload::<Drag>() {
                let id = match &*d { Drag::Sound(src) => Some(self.edit(|d| d.add_channel(&sound_name(src), NewChannel::Sampler(src)))), Drag::Inst(k, p) => { self.add_inst(k, p); Some(self.ch.clone()) } _ => None };
                if let Some(id) = id { self.on_pad(i, &id); }
            }
            x.context_menu(|ui| {
                if ui.button("Set up this pad").clicked() { (self.pads.edit, self.pads.sel) = (true, i); }
                if ui.button("Empty it").clicked() { self.set_pad(i, |p| { p.ch = None; p.name.clear(); }); }
            });
        }
        if ui.input(|i| i.pointer.primary_released()) && let Some(h) = self.pads.mouse.take() { self.lift_pad(h); }
        if side > 0.0 { self.pad_setup(ui, Rect::from_min_max(pos2(g.right() - side + 14.0, g.top()), g.max), &s, &v); }
    }
    fn pad_setup(&mut self, ui: &mut Ui, r: Rect, s: &Song, v: &[Pad]) {
        let i = self.pads.sel;
        let p = &v[i];
        let mut c = ui.new_child(UiBuilder::new().max_rect(r));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(format!("Pad {}", i + 1)).font(head(14.0)));
            ui.menu_button("Load a kit on all pads…", |ui| for (name, files) in packs::list() { if ui.button(&name).clicked() {
                let ids: Vec<String> = self.edit(|d| files.iter().take(16).map(|f| d.add_channel(&sound_name(f), NewChannel::Sampler(f))).collect());
                for (k, id) in ids.iter().enumerate() { self.on_pad(k, id); }
                self.say(format!("{name} is on the pads"));
            } });
            if ui.button("Use the channel rack's drums").on_hover_text("The pads as they were at first").clicked() { self.edit(|d| { d.extra.remove("drumpad"); }); }
            let now = p.ch.as_deref().and_then(|c| s.channel(c)).map_or("Empty", |c| c.name.as_str());
            ui.label("Sound");
            let list: Vec<_> = s.channels.iter().filter(|c| c.kind != "audio").collect();
            ComboBox::from_id_salt("pad sound").selected_text(now).width(r.width() - 20.0).show_ui(ui, |ui| for c in list { if ui.selectable_label(p.ch.as_ref() == Some(&c.id), &c.name).clicked() { self.on_pad(i, &c.id); } });
            ui.menu_button("From a pack…", |ui| for (name, files) in packs::list() { ui.menu_button(&name, |ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| for f in &files { if ui.button(sound_name(f)).clicked() { let id = self.edit(|d| d.add_channel(&sound_name(f), NewChannel::Sampler(f))); self.on_pad(i, &id); } })); });
            ui.label("Name");
            let mut n = p.name.clone();
            if ui.add(TextEdit::singleline(&mut n).desired_width(r.width() - 20.0)).changed() { self.set_pad(i, |p| p.name = n); }
            ui.label("Note");
            ComboBox::from_id_salt("pad note").selected_text(note_name(p.note)).show_ui(ui, |ui| for k in (21..=108).rev() { if ui.selectable_label(k == p.note, note_name(k)).clicked() { self.set_pad(i, |p| p.note = k); } });
            ui.label("Key");
            let k = if self.pads.wait { "Press a key… (Esc: no)".to_string() } else if p.key.is_empty() { "None".into() } else { short(&p.key).to_string() };
            if ui.button(k).clicked() { self.pads.wait ^= true; }
            ui.label("How hard the key hits");
            let mut vel = p.vel;
            if ui.add(Slider::new(&mut vel, 1.0..=127.0).step_by(1.0)).changed() { self.set_pad(i, |p| p.vel = vel); }
            ui.label("Colour");
            ui.horizontal_wrapped(|ui| for c in COLORS { let (r, x) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click()); ui.painter().rect_filled(r, 5, hex(c)); if c == p.color { ui.painter().rect_stroke(r, 5, Stroke::new(2.0, th().text), StrokeKind::Outside); } if x.clicked() { self.set_pad(i, |p| p.color = c.into()); } });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pads_follow_the_song_and_hits_are_written() {
        let mut s = Song::starter("t", 120.0);
        let v = pads(&s);
        assert_eq!((v.len(), v[0].key.as_str(), v[0].name.as_str()), (16, "Digit1", s.channels[0].name.as_str()));
        assert_eq!((code(Key::Q).as_deref(), code(Key::Num3).as_deref(), code(Key::Space)), (Some("KeyQ"), Some("Digit3"), None));
        // what an earlier version kept comes back, and the rest of the grid is there
        s.extra.insert("drumpad".into(), json!({"pads": [{"ch": null, "note": 61, "key": "KeyP", "name": "x", "color": "#fff", "vel": 90, "later": 1}]}));
        let v = pads(&s);
        assert_eq!((v.len(), v[0].note, v[0].vel, v[0].extra["later"].as_i64()), (16, 61, 90.0, Some(1)));
        let id = s.add_pattern(None);
        s.current_pattern = id;
        let (ch, root) = (s.channels[0].id.clone(), s.channels[0].root);
        write(&mut s, &ch, root, 90.0, 5);
        assert_eq!((s.cur().data[&ch].steps[5].vel(), s.cur().data[&ch].notes.len()), (Some(90.0), 0));
        write(&mut s, &ch, root + 2, 80.0, 6);
        assert_eq!((s.cur().data[&ch].notes[0].s, s.cur().data[&ch].notes[0].p), (1.5, root + 2));
    }
}

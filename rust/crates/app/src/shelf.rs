//! The plugin library (F8), trying an instrument before adding it, and the windows with patterns and ready beats.
use crate::app::{App, Drag};
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::{Template, defs, instrument};
use musico_core::model::*;
use musico_core::real;

/// The channel that is only being tried goes by this name; it is in the engine but not in the song.
pub const TRIAL: &str = "~try";

#[derive(Clone, PartialEq)]
struct Tile { name: String, about: String, cat: String, glyph: String, color: Color32, skin: Option<(Color32, Color32)>, drag: Drag, fx: bool }
#[derive(Default)]
pub struct Shelf { pub open: bool, fresh: bool, find: String, cat: String, tiles: Vec<Tile>, item: Option<Tile>, pub trial: Option<Channel>, genre: String, keep_tempo: bool }

const FX: [(&str, &str, &str, &str); 19] = [("eq", "EQ & filter", "waves", "#5B8CFF"), ("filter", "EQ & filter", "leaf", "#4FC3F7"), ("comp", "Dynamics", "knob", "#E8B04B"), ("limiter", "Dynamics", "bolt", "#FF8A3D"), ("ducker", "Dynamics", "headphones", "#F2D94E"),
    ("reverb", "Space", "cloud", "#8C9BFF"), ("delay", "Space", "clock", "#C98BFF"), ("chorus", "Modulation", "waves", "#2FD3B5"), ("widener", "Modulation", "globe", "#4CC38A"), ("dist", "Colour", "flame", "#FF5A3C"), ("autotune", "Vocal", "mic", "#FF8A3D"), ("pitch", "Vocal", "note", "#F27BB0"),
    ("deesser", "Vocal", "waves", "#56CCF2"), ("gate", "Dynamics", "knob", "#9BD36A"), ("multiband", "Dynamics", "bolt", "#E8862B"), ("phaser", "Modulation", "waves", "#C98BFF"), ("flanger", "Modulation", "waves", "#5BC0F8"), ("tremolo", "Modulation", "clock", "#2FD3B5"), ("lofi", "Colour", "flame", "#F2994A")];

fn curve(k: &str, t: f32) -> f32 {
    match k {
        "eq" => 0.5 + 0.3 * (t * 6.0).sin() * (-t).exp(), "filter" => if t < 0.6 { 0.75 } else { 0.75 - (t - 0.6) * 1.8 }, "comp" | "multiband" => if t < 0.55 { t } else { 0.55 + (t - 0.55) * 0.25 }, "limiter" => t.min(0.72), "gate" => if t < 0.35 { 0.05 } else { t },
        "dist" | "lofi" => 0.5 + 0.45 * ((t - 0.5) * 6.0).tanh(), "reverb" => (-t * 3.2).exp() * 0.9, "delay" => { let q = (t * 5.0).floor(); if t * 5.0 - q < 0.14 { 0.85 * 0.6f32.powf(q) } else { 0.05 } }
        "chorus" => 0.5 + 0.3 * (t * 14.0).sin() * (t * 3.0).sin(), "widener" => 0.5 + 0.4 * (t * 9.0).sin() * t, "ducker" => 0.2 + 0.6 * ((t * 4.0).fract() * 3.0).min(1.0), _ => 0.5 + 0.3 * (t * 8.0).sin(),
    }.clamp(0.0, 1.0)
}
/// One plugin as a small faceplate: its icon large, its name, and keys or a curve at the foot.
fn plate(p: &Painter, r: Rect, t: &Tile, hot: bool) {
    let (a, b) = t.skin.unwrap_or((mix(t.color, Color32::BLACK, 0.45), mix(t.color, Color32::BLACK, 0.82)));
    shade(p, r, 7, if hot { mix(a, Color32::WHITE, 0.12) } else { a }, b);
    let c = pos2(r.left() + 37.0, r.top() + r.height() * 0.42);
    p.circle_filled(c, 38.0, alpha(t.color, 0.10)); p.circle_filled(c, 32.0, alpha(t.color, 0.14));
    p.circle_filled(c, 26.0, hex("#17191E")); p.circle_stroke(c, 25.5, Stroke::new(1.6, t.color));
    icon(p, c, 28.0, &t.glyph, Color32::WHITE);
    let x = r.left() + 71.0;
    put_in(p, Rect::from_min_max(pos2(x, r.top() + 12.0), pos2(r.right() - 6.0, r.top() + 24.0)), Align::Min, &t.cat.to_uppercase(), bold(7.5), Color32::from_white_alpha(170));
    let g = { let mut j = text::LayoutJob::simple(t.name.trim_start_matches("Musi ").into(), bold(12.0), Color32::WHITE, r.right() - 6.0 - x); j.wrap.max_rows = 3; p.layout_job(j) };
    p.galley(pos2(x, r.top() + 27.0), g, Color32::WHITE);
    let f = Rect::from_min_max(pos2(r.left() + 1.0, r.bottom() - 20.0), r.max - vec2(1.0, 1.0));
    p.rect_filled(f, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, Color32::from_black_alpha(100));
    let w = r.width() - 12.0;
    if t.fx {
        let k = if let Drag::Fx(k) = &t.drag { k.as_str() } else { "" };
        p.line((0..=50).map(|i| { let x = i as f32 / 50.0; pos2(r.left() + 6.0 + x * w, r.bottom() - 5.0 - curve(k, x) * 11.0) }).collect(), Stroke::new(1.5, t.color));
    } else {
        let kw = w / 21.0;
        for i in 0..21 { p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0 + i as f32 * kw, f.top() + 3.0), vec2(kw - 0.8, 13.0)), 0, hex("#ECEAE3")); }
        for i in (0..20).filter(|i| matches!(i % 7, 0 | 1 | 3 | 4 | 5)) { p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0 + i as f32 * kw + kw * 0.68, f.top() + 3.0), vec2(kw * 0.6, 8.0)), 0, hex("#121317")); }
    }
    p.rect_filled(Rect::from_min_size(r.min + vec2(7.0, 0.0), vec2(r.width() - 14.0, 2.5)), 1, t.color);
    p.rect_stroke(r, 7, Stroke::new(1.0, Color32::from_white_alpha(if hot { 90 } else { 38 })), StrokeKind::Inside);
}

impl App {
    fn tiles(&self) -> Vec<Tile> {
        let mut v = vec![];
        for (k, u) in &defs().instruments { if k != "real" { v.push(Tile { name: u.label.clone(), about: u.about.clone(), cat: if u.family.is_empty() { "Synths".into() } else { u.family.clone() }, glyph: u.glyph.clone(), color: hex(&u.color), skin: None, drag: Drag::Inst(k.clone(), u.presets.keys().next().cloned().unwrap_or_default()), fx: false }); } }
        for i in real::list() { v.push(Tile { name: i.label.clone(), about: format!("{} · recorded", i.family), cat: "Real instruments".into(), glyph: i.glyph.clone(), color: hex(i.color()), skin: Some((hex("#5B3B22"), hex("#1C120A"))), drag: Drag::Inst("real".into(), i.label.clone()), fx: false }); }
        let vst = |f: crate::vst::Found, fx: bool| Tile { name: f.name.clone(), about: f.vendor.clone(), cat: "VST3".into(), glyph: "box".into(), color: hex(if fx { "#8C6BE0" } else { "#A77BF0" }), skin: None, drag: if fx { Drag::Fx(f.key()) } else { Drag::Inst(f.key(), String::new()) }, fx };
        v.extend(self.plugins(true).into_iter().map(|f| vst(f, false)));
        for (k, u) in &defs().effects { let (_, c, g, col) = FX.iter().find(|x| x.0 == k).copied().unwrap_or((k, "Effects", "knob", "#8C9BFF")); v.push(Tile { name: u.label.clone(), about: u.about.clone(), cat: c.into(), glyph: g.into(), color: hex(col), skin: None, drag: Drag::Fx(k.clone()), fx: true }); }
        v.extend(self.plugins(false).into_iter().map(|f| vst(f, true)));
        v
    }
    pub fn open_shelf(&mut self) { self.shelf.tiles = self.tiles(); self.shelf.open = true; self.shelf.fresh = true; self.shelf.cat.clear(); }

    /// Covers the workspace while it is open; dragging a tile out of it closes it, so there is somewhere to drop.
    pub fn shelf_ui(&mut self, ws: Rect) {
        if !self.shelf.open { return; }
        let t = th();
        let ctx = self.ctx.clone();
        let mut act: Option<(Tile, u8)> = None;
        let mut sounds = false;
        Area::new(Id::unique("shelf")).order(Order::Foreground).fixed_pos(ws.min).constrain(false).movable(false).default_size(ws.size()).show(&ctx, |ui| {
            ui.set_clip_rect(ws);
            ui.allocate_rect(ws, Sense::click_and_drag());
            shade(ui.painter(), ws, 0, mix(t.ws1, Color32::BLACK, 0.12), t.ws2);
            let top = Rect::from_min_size(ws.min + vec2(18.0, 12.0), vec2(ws.width() - 36.0, 34.0));
            icon(ui.painter(), pos2(top.left() + 10.0, top.center().y), 20.0, "grid", t.accent);
            put(ui.painter(), pos2(top.left() + 30.0, top.center().y), Align2::LEFT_CENTER, "Plugin library", head(17.0), t.text);
            let f = Rect::from_min_size(pos2(top.left() + 190.0, top.top() + 2.0), vec2(320.0, 30.0));
            sunken(ui.painter(), f, 8);
            let e = ui.put(f.shrink2(vec2(10.0, 5.0)), TextEdit::singleline(&mut self.shelf.find).hint_text(RichText::new("Search instruments and effects…").color(t.dim)).frame(Frame::NONE).font(ui_font(13.0)));
            let typing = e.has_focus() || e.lost_focus();
            if std::mem::take(&mut self.shelf.fresh) { e.request_focus(); }
            if typing && ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::F8)) { self.shelf.open = false; }
            sounds = btn(ui, Rect::from_min_size(pos2(f.right() + 12.0, f.top()), vec2(110.0, 30.0)), "sl", "Sound library", false).clicked();
            if icon_btn(ui, Rect::from_min_size(top.right_top() + vec2(-32.0, 2.0), vec2(32.0, 30.0)), "x", "close", false, "Close (Esc)").clicked() { self.shelf.open = false; }

            // the kinds, as buttons on as many lines as they take
            let mut cats: Vec<&str> = vec![];
            for x in &self.shelf.tiles { if !cats.contains(&x.cat.as_str()) { cats.push(&x.cat); } }
            let (mut x, mut y) = (top.left(), top.bottom() + 12.0);
            let mut pick = None;
            for c in std::iter::once("All").chain(cats.iter().copied()) {
                let w = line(ui.painter(), c, ui_font(12.0), t.text, 200.0).size().x + 22.0;
                if x + w > top.right() { x = top.left(); y += 30.0; }
                if btn(ui, Rect::from_min_size(pos2(x, y), vec2(w, 25.0)), ("cat", c), c, if c == "All" { self.shelf.cat.is_empty() } else { self.shelf.cat == c }).clicked() { pick = Some(if c == "All" { String::new() } else { c.to_string() }); }
                x += w + 6.0;
            }
            if let Some(c) = pick { self.shelf.cat = c; }
            let area = Rect::from_min_max(pos2(top.left(), y + 38.0), pos2(top.right(), ws.bottom() - 34.0));
            put(ui.painter(), pos2(top.left(), ws.bottom() - 17.0), Align2::LEFT_CENTER, "Click to try it · right-click to add · drag it onto the channel rack or a mixer track · Esc or F8 closes", ui_font(12.0), t.muted);
            let q = self.shelf.find.trim().to_lowercase();
            let show: Vec<&Tile> = self.shelf.tiles.iter().filter(|x| (self.shelf.cat.is_empty() || self.shelf.cat == x.cat) && (q.is_empty() || x.name.to_lowercase().contains(&q) || x.cat.to_lowercase().contains(&q))).collect();
            let both = show.iter().any(|x| x.fx) && show.iter().any(|x| !x.fx) && area.width() > 760.0;
            let half = if both { (area.width() - 24.0) / 2.0 } else { area.width() };
            for (side, title) in [(false, "Instruments"), (true, "Effects")] {
                let list: Vec<&&Tile> = show.iter().filter(|x| x.fx == side).collect();
                if list.is_empty() { continue; }
                let r = Rect::from_min_size(area.min + vec2(if both && side { half + 24.0 } else { 0.0 }, 0.0), vec2(half, area.height()));
                let mut c = ui.new_child(UiBuilder::new().max_rect(r).id_salt(title));
                ScrollArea::vertical().id_salt(title).auto_shrink(false).show(&mut c, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    ui.label(RichText::new(format!("{title}  {}", list.len())).font(head(14.0)));
                    let mut kinds: Vec<&str> = vec![];
                    for x in &list { if !kinds.contains(&x.cat.as_str()) { kinds.push(&x.cat); } }
                    for k in kinds {
                        ui.label(RichText::new(k).font(bold(11.0)).color(t.muted));
                        let mine: Vec<&&&Tile> = list.iter().filter(|x| x.cat == k).collect();
                        let n = (((half - 14.0) + 8.0) / 164.0).floor().max(1.0) as usize;
                        for row in mine.chunks(n) { ui.horizontal(|ui| for x in row {
                            let (r, resp) = ui.allocate_exact_size(vec2(156.0, 100.0), Sense::click_and_drag());
                            if !ui.is_rect_visible(r) { return; }
                            plate(ui.painter(), r, x, resp.hovered());
                            resp.dnd_set_drag_payload(x.drag.clone());
                            if resp.drag_started() { act = Some(((***x).clone(), 0)); }
                            if resp.clicked() { act = Some(((***x).clone(), 1)); }
                            resp.context_menu(|ui| {
                                crate::menus::header(ui, &x.name);
                                if ui.button("Try it").clicked() { act = Some(((***x).clone(), 1)); }
                                if ui.button(if x.fx { format!("Add to mixer track {}", if self.ins == 0 { "Master".into() } else { self.ins.to_string() }) } else { "Add as a new channel".into() }).clicked() { act = Some(((***x).clone(), 2)); }
                                if x.fx && ui.button("Add to the master").clicked() { act = Some(((***x).clone(), 3)); }
                            });
                            resp.on_hover_text(format!("{} · {}", x.name, x.about));
                        }); }
                        ui.add_space(4.0);
                    }
                });
            }
        });
        if sounds { self.shelf.open = false; self.open_sounds(); }
        if let Some((x, how)) = act {
            self.shelf.open = false;
            match how { 1 => self.try_out(x), 2 => { let i = self.ins; self.add_tile(&x.drag, i); } 3 => self.add_tile(&x.drag, 0), _ => {} }
        }
    }
    fn add_tile(&mut self, d: &Drag, ins: usize) { match d { Drag::Inst(k, p) => self.add_inst(k, p), Drag::Fx(k) => { self.wins.open(&self.ctx.clone(), Win::Mixer); self.add_fx(ins, k); } _ => {} } }

    // ---- trying ----
    /// Opens the window in which an instrument can be played before it is in the song.
    pub fn try_inst(&mut self, k: &str, preset: &str) {
        let list = self.tiles();
        if let Some(mut t) = list.into_iter().find(|t| matches!(&t.drag, Drag::Inst(a, b) if a == k && (k != "real" || b == preset))) { if !preset.is_empty() { t.drag = Drag::Inst(k.into(), preset.into()); } self.try_out(t); }
    }
    fn try_out(&mut self, t: Tile) {
        self.shelf.trial = match &t.drag {
            Drag::Inst(k, p) if instrument(k).is_some() => { let mut c = Channel { id: TRIAL.into(), name: t.name.clone(), vol: 0.78, root: 60, insert: Some(0), ..Default::default() }; if k == "sampler" { c.kind = "sampler".into(); c.sample = Some("pack:Musi Trap/Kick.wav".into()); } else { c.kind = "synth".into(); c.synth = Some(k.clone()); } c.preset = Some(p.clone()); Some(c) }
            _ => None,
        };
        self.shelf.item = Some(t);
        self.wins.open(&self.ctx.clone(), Win::Try);
        self.force_sync();
    }
    pub fn try_name(&self) -> String { self.shelf.item.as_ref().map_or("Try".into(), |t| format!("Try · {}", t.name)) }
    pub fn try_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let Some(it) = self.shelf.item.clone() else { return self.wins.close(&Win::Try) };
        let r = body.shrink(12.0);
        plate(ui.painter(), Rect::from_min_size(r.min, vec2(156.0, 100.0)), &it, false);
        let x = r.left() + 172.0;
        put_in(ui.painter(), Rect::from_min_size(pos2(x, r.top()), vec2(r.right() - x, 22.0)), Align::Min, &it.name, head(16.0), t.text);
        put_in(ui.painter(), Rect::from_min_size(pos2(x, r.top() + 22.0), vec2(r.right() - x, 18.0)), Align::Min, &it.about, ui_font(12.0), t.muted);
        let row = r.top() + 72.0;
        match it.drag.clone() {
            Drag::Inst(k, p) => {
                let names: Vec<String> = instrument(&k).map(|u| u.presets.keys().cloned().collect()).unwrap_or_default();
                let mut go = None;
                if let Some(i) = names.iter().position(|n| *n == p) {
                    let n = names.len();
                    if btn(ui, Rect::from_min_size(pos2(x, r.top() + 44.0), vec2(26.0, 24.0)), "prev", "‹", false).clicked() { go = Some((i + n - 1) % n); }
                    if let Some(i) = pick(ui, Rect::from_min_size(pos2(x + 31.0, r.top() + 44.0), vec2(220.0, 24.0)), "trypreset", &p, || names.clone()) { go = Some(i); }
                    if btn(ui, Rect::from_min_size(pos2(x + 256.0, r.top() + 44.0), vec2(26.0, 24.0)), "next", "›", false).clicked() { go = Some((i + 1) % n); }
                }
                if let Some(i) = go {
                    if let Some(x) = &mut self.shelf.item { x.drag = Drag::Inst(k.clone(), names[i].clone()); if k == "real" { x.name.clone_from(&names[i]); } }
                    if let Some(c) = &mut self.shelf.trial { c.preset = Some(names[i].clone()); }
                    self.force_sync();
                }
                if btn(ui, Rect::from_min_size(pos2(x, row + 2.0), vec2(150.0, 27.0)), "add", "+ Add as a new channel", true).clicked() { self.wins.close(&Win::Try); self.add_inst(&k, &p); return; }
                let same = self.doc.song().channel(&self.ch).is_some_and(|c| c.synth.as_deref() == Some(k.as_str()));
                if same && btn(ui, Rect::from_min_size(pos2(x + 158.0, row + 2.0), vec2(190.0, 27.0)), "load", "Load into the chosen channel", false).clicked() { let id = self.ch.clone(); self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.name.clone_from(&p); c.preset = Some(p); c.params.clear(); }); }
                let keys = Rect::from_min_max(pos2(body.left() + 1.0, r.top() + 116.0), body.max - vec2(1.0, 1.0));
                if self.shelf.trial.is_some() { self.keys_strip(ui, keys, TRIAL); self.hint = "Play the keys below, or the computer's keys".into(); }
                else { put_in(ui.painter(), keys, Align::Center, "A VST3 plugin plays once it is added.", ui_font(13.0), t.muted); }
            }
            Drag::Fx(k) => {
                let n = if self.ins == 0 { "the master".into() } else { format!("mixer track {}", self.ins) };
                if btn(ui, Rect::from_min_size(pos2(x, row), vec2(200.0, 27.0)), "add", &format!("+ Add to {n}"), true).clicked() { self.wins.close(&Win::Try); let i = self.ins; self.wins.open(&self.ctx.clone(), Win::Mixer); self.add_fx(i, &k); }
                if self.ins != 0 && btn(ui, Rect::from_min_size(pos2(x + 208.0, row), vec2(130.0, 27.0)), "addm", "Add to the master", false).clicked() { self.wins.close(&Win::Try); self.wins.open(&self.ctx.clone(), Win::Mixer); self.add_fx(0, &k); }
            }
            _ => {}
        }
    }
    /// Lets go of the tried instrument once its window is closed.
    pub fn shelf_frame(&mut self) { if self.shelf.trial.is_some() && !self.wins.is_open(&Win::Try) { self.shelf.trial = None; self.force_sync(); } }

    // ---- patterns and ready beats ----
    pub fn patterns_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let s = self.song();
        let n = ((body.width() - 16.0) / 176.0).floor().max(1.0) as usize;
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink(8.0)));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let all: Vec<Option<&Pattern>> = s.patterns.iter().map(Some).chain(std::iter::once(None)).collect();
            for row in all.chunks(n) { ui.horizontal(|ui| for p in row {
                let (r, x) = ui.allocate_exact_size(vec2(168.0, 96.0), Sense::click_and_drag());
                let Some(p) = p else { raised(ui.painter(), r, 8, x.hovered()); icon(ui.painter(), r.center(), 22.0, "plus", t.muted); if x.on_hover_text("New pattern (F4)").clicked() { self.new_pattern(); } return };
                let on = p.id == s.current_pattern;
                shade(ui.painter(), r, 8, if on { t.panel3 } else if x.hovered() { t.panel2 } else { t.panel }, t.panel);
                ui.painter().rect_stroke(r, 8, Stroke::new(if on { 1.5 } else { 1.0 }, if on { hex(&p.color) } else { t.line }), StrokeKind::Inside);
                ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(8.0, 0.0), vec2(152.0, 3.0)), 1, hex(&p.color));
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(9.0, 8.0), vec2(150.0, 16.0)), Align::Min, &p.name, bold(12.0), t.text);
                let len = s.pattern_beats(p);
                let box_ = Rect::from_min_size(r.min + vec2(9.0, 28.0), vec2(150.0, 44.0));
                ui.painter().rect_filled(box_, 4, t.sink1);
                let used: Vec<_> = p.data.iter().filter(|(_, c)| c.steps.iter().any(|s| s.is_on()) || !c.notes.is_empty()).collect();
                let h = box_.height() / used.len().max(1) as f32;
                for (i, (id, c)) in used.iter().enumerate() {
                    let (y, col) = (box_.top() + i as f32 * h, s.channel(id).map_or(hex(&p.color), |c| hex(&c.color)));
                    let bar = |a: f64, w: f64| { ui.painter().rect_filled(Rect::from_min_size(pos2(box_.left() + (a / len) as f32 * 150.0, y), vec2(((w / len) as f32 * 150.0 - 1.0).max(1.5), (h - 1.0).max(1.5))), 0, col); };
                    for (k, _) in c.steps.iter().enumerate().filter(|x| x.1.is_on()) { bar(k as f64 / 4.0, 0.25); }
                    for n in &c.notes { bar(n.s, n.d); }
                }
                let bars = (len / s.sig).round();
                put(ui.painter(), pos2(r.left() + 9.0, r.bottom() - 12.0), Align2::LEFT_CENTER, &format!("{bars} bar{} · {} channel{}", if bars == 1.0 { "" } else { "s" }, used.len(), if used.len() == 1 { "" } else { "s" }), ui_font(10.5), t.muted);
                x.dnd_set_drag_payload(Drag::Pattern(p.id.clone()));
                if x.hovered() { self.hint = "Click to choose · double-click opens the channel rack · drag it to the playlist · right-click shows more".into(); }
                if x.clicked() { self.go_pattern(&p.id); }
                if x.double_clicked() { self.wins.open(&self.ctx.clone(), Win::Rack); }
                x.context_menu(|ui| self.pattern_menu(ui, &p.id));
            }); }
        });
    }
    pub fn beats_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut genres: Vec<&str> = vec!["All"];
        for x in &defs().templates { if !genres.contains(&x.genre.as_str()) { genres.push(&x.genre); } }
        if self.shelf.genre.is_empty() { self.shelf.genre = "All".into(); }
        let (mut x, mut y) = (body.left() + 10.0, body.top() + 10.0);
        for g in genres {
            let w = line(ui.painter(), g, ui_font(12.0), t.text, 200.0).size().x + 18.0;
            if x + w > body.right() - 10.0 { x = body.left() + 10.0; y += 28.0; }
            if btn(ui, Rect::from_min_size(pos2(x, y), vec2(w, 23.0)), ("genre", g), g, self.shelf.genre == g).clicked() { self.shelf.genre = g.into(); }
            x += w + 5.0;
        }
        y += 32.0;
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(body.left() + 10.0, y), vec2(300.0, 22.0))));
        let mut also = !self.shelf.keep_tempo;
        if u.checkbox(&mut also, "Also set the song's tempo").changed() { self.shelf.keep_tempo = !also; }
        let list: Vec<&'static Template> = defs().templates.iter().filter(|x| self.shelf.genre == "All" || x.genre == self.shelf.genre).collect();
        let area = Rect::from_min_max(pos2(body.left() + 10.0, y + 28.0), body.max - vec2(4.0, 6.0));
        let n = (area.width() / 214.0).floor().max(1.0) as usize;
        let mut c = ui.new_child(UiBuilder::new().max_rect(area).id_salt("beats"));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for row in list.chunks(n) { ui.horizontal(|ui| for x in row {
                let (r, resp) = ui.allocate_exact_size(vec2(206.0, 112.0), Sense::click());
                raised(ui.painter(), r, 8, resp.hovered());
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(10.0, 6.0), vec2(126.0, 18.0)), Align::Min, &x.name, bold(12.5), t.text);
                put(ui.painter(), pos2(r.right() - 10.0, r.top() + 15.0), Align2::RIGHT_CENTER, &format!("{} BPM", x.bpm), mono(10.0), t.amber);
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(10.0, 24.0), vec2(186.0, 15.0)), Align::Min, &format!("{} · {}", x.genre, x.rows.keys().map(|k| musico_core::packs::role_label(k)).collect::<Vec<_>>().join(", ")), ui_font(10.5), t.muted);
                let b = Rect::from_min_max(r.min + vec2(10.0, 44.0), r.max - vec2(10.0, 8.0));
                let h = b.height() / x.rows.len().max(1) as f32;
                for (i, v) in x.rows.values().enumerate() {
                    let st = steps_from(v.as_str().unwrap_or(""));
                    let w = b.width() / st.len().max(1) as f32;
                    for (k, s) in st.iter().enumerate() { ui.painter().rect_filled(Rect::from_min_size(pos2(b.left() + k as f32 * w + 0.5, b.top() + i as f32 * h + 0.5), vec2(w - 1.5, h - 1.5)), 1, if s.is_on() { hex(&color_at(i)) } else { alpha(t.text, 0.06) }); }
                }
                if resp.on_hover_text("Click to add this beat as a new pattern").clicked() { self.template(x); if !self.shelf.keep_tempo { let b = x.bpm; self.edit(|d| d.bpm = b); } self.wins.open(&self.ctx.clone(), Win::Rack); }
            }); }
        });
    }
}

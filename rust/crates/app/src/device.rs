//! The windows of an instrument and of an effect.
use crate::app::App;
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::{Def, Unit, defs, effect, instrument, resolve, text};
use musico_core::fx::eq_coefs;
use musico_core::model::*;
use serde_json::{Value, json};

impl App {
    /// The plugins on this computer: instruments or effects.
    pub fn plugins(&self, inst: bool) -> Vec<crate::vst::Found> { self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()).list.iter().filter(|f| f.inst == inst).cloned().collect() }

    /// A plugin's place in Musi-Co: how it is doing, its own window, and its knobs when it has no window.
    fn plugin_ui(&mut self, ui: &mut Ui, r: Rect, id: &str, name: &str, color: Color32) {
        let t = th();
        #[derive(PartialEq)]
        enum How { Missing, Starting, Failed(String), On { editor: bool, open: bool } }
        let looking = self.vst.scan.lock().is_ok_and(|s| s.running);
        let (how, note) = self.vst.status(id, |s, _| (if let Some(e) = &s.error { How::Failed(e.clone()) } else if !s.ready { How::Starting } else { How::On { editor: s.editor, open: s.window } }, s.note.clone())).unwrap_or((if self.vst.is_missing(id) && !looking { How::Missing } else { How::Starting }, None));
        let mut c = ui.new_child(UiBuilder::new().max_rect(r));
        c.set_clip_rect(ui.clip_rect().intersect(r));
        c.spacing_mut().item_spacing.y = 8.0;
        let line = |ui: &mut Ui, s: &str, col| { ui.label(RichText::new(s).size(12.5).color(col)); };
        c.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(12.0, 18.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.5, match how { How::On { .. } => hex("#3DD47A"), How::Starting => t.amber, _ => t.accent });
            ui.label(RichText::new(name).font(bold(14.0)).color(color));
            ui.label(RichText::new("VST3").font(mono(9.0)).color(t.dim));
        });
        // its window comes up by itself the first time, as in FL Studio
        if !self.shown.contains(id) && let How::On { editor, .. } = how { self.shown.insert(id.into()); if editor { self.vst.open(id); } else { self.vst.ask_params(id); } }
        match how {
            How::Missing => { line(&mut c, "This plugin is not installed on this computer. Install it, then look again. Until then it stays silent in the song.", t.amber); if c.button("Look again").clicked() { self.scan_plugins(); } }
            How::Starting => { line(&mut c, "Starting…", t.muted); ui.ctx().request_repaint_after(std::time::Duration::from_millis(100)); }
            How::Failed(e) => { line(&mut c, &e, t.amber); if c.button("Start it again").clicked() { self.shown.remove(id); self.vst.again(id); } }
            How::On { editor: true, open } => {
                let inst = self.doc.song().channel(id).is_some();
                self.wins.fit(&if inst { Win::Inst(id.into()) } else { Win::Fx(id.into()) }, if inst { 190.0 } else { 110.0 });
                let b = Button::new(RichText::new(if open { "Close its window" } else { "Open its window" }).color(t.ink)).fill(t.accent).min_size(vec2(170.0, 32.0));
                if c.add(b).clicked() { if open { self.vst.close(id); } else { self.vst.open(id); } }
            }
            How::On { .. } => {
                let list = self.vst.status(id, |s, _| s.params.iter().map(|p| (p.id, p.name.clone(), p.v, p.def, p.text.clone(), p.steps)).collect::<Vec<_>>()).unwrap_or_default();
                line(&mut c, "This plugin has no window of its own. These are its settings:", t.muted);
                ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| for (p, n, v, def, text, steps) in list {
                    ui.horizontal(|ui| {
                        let mut x = v;
                        ui.add_sized(vec2(150.0, 20.0), Label::new(RichText::new(n).size(12.0)).truncate());
                        ui.spacing_mut().slider_width = 180.0;
                        let mut s = Slider::new(&mut x, 0.0..=1.0).show_value(false);
                        if steps > 0 { s = s.step_by(1.0 / steps as f64); }
                        let s = ui.add(s);
                        if s.double_clicked() { x = def; }
                        if x != v { self.vst.set_param(id, p, x); }
                        ui.label(RichText::new(text).size(11.5).color(t.muted));
                    });
                });
            }
        }
        if let Some(n) = note { line(&mut c, &n, t.amber); }
    }

    /// Draws the controls of an instrument or effect, group by group. Returns what was changed.
    pub fn controls(&mut self, ui: &mut Ui, r: Rect, u: &Unit, p: &Params, color: Color32) -> Vec<(String, Value)> {
        let t = th();
        let mut out = vec![];
        let mut groups: Vec<&str> = vec![];
        for d in &u.defs { if !groups.contains(&d.group.as_str()) { groups.push(&d.group); } }
        let wide = |d: &Def| if matches!(d.kind.as_deref(), Some("select" | "engine" | "preset" | "insert")) { 128.0 } else if d.kind.as_deref() == Some("toggle") { 88.0 } else { 64.0 };
        let (mut x, mut y, mut rowh) = (r.left(), r.top(), 0f32);
        for g in groups {
            let ds: Vec<&Def> = u.defs.iter().filter(|d| d.group == g).collect();
            let head = if g.is_empty() { 0.0 } else { 18.0 };
            // as wide as its knobs, on as many lines as it takes
            let need: f32 = ds.iter().map(|d| wide(d)).sum::<f32>() + 12.0;
            if x > r.left() && x + need > r.right() { x = r.left(); y += rowh + 8.0; rowh = 0.0; }
            let w = need.min(r.right() - x);
            let (mut cx, mut cy) = (x + 6.0, y + head + 6.0);
            let mut spots = vec![];
            for d in &ds { let dw = wide(d); if cx + dw > x + w - 5.0 && cx > x + 6.0 { cx = x + 6.0; cy += 78.0; } spots.push(Rect::from_min_size(pos2(cx, cy), vec2(dw, 74.0))); cx += dw; }
            let b = Rect::from_min_max(pos2(x, y), pos2(x + w, cy + 78.0));
            ui.painter().rect_filled(b, 8, alpha(t.panel2, 0.6));
            ui.painter().rect_stroke(b, 8, Stroke::new(1.0, t.line), StrokeKind::Inside);
            if head > 0.0 { put(ui.painter(), b.min + vec2(9.0, 12.0), Align2::LEFT_CENTER, &g.to_uppercase(), bold(9.5), mix(color, t.text, 0.25)); }
            for (d, c) in ds.iter().zip(spots) { if let Some(v) = self.control(ui, c, d, p, color) { out.push((d.k.clone(), v)); } }
            x += w + 8.0;
            rowh = rowh.max(b.height());
        }
        ui.allocate_rect(Rect::from_min_max(r.min, pos2(r.right(), y + rowh)), Sense::hover());
        out
    }
    fn control(&mut self, ui: &mut Ui, c: Rect, d: &Def, p: &Params, color: Color32) -> Option<Value> {
        let t = th();
        let val = p.get(&d.k).unwrap_or(&d.def);
        let num = val.as_f64().or_else(|| val.as_bool().map(|b| f64::from(u8::from(b)))).unwrap_or(0.0);
        let label = |ui: &Ui| put_in(ui.painter(), Rect::from_min_size(pos2(c.left(), c.top() + 46.0), vec2(c.width(), 14.0)), Align::Center, &d.label, ui_font(10.5), t.muted);
        let menu = Rect::from_center_size(pos2(c.center().x, c.top() + 26.0), vec2(c.width() - 10.0, 25.0));
        match d.kind.as_deref() {
            Some("toggle") => {
                let on = num > 0.5;
                let b = Rect::from_center_size(pos2(c.center().x, c.top() + 25.0), vec2(38.0, 20.0));
                let x = ui.interact(b, ui.scope_id().with(("tg", &d.k)), Sense::click()).on_hover_text(&d.label);
                ui.painter().rect_filled(b, 10, if on { color } else { t.sink1 });
                ui.painter().rect_stroke(b, 10, Stroke::new(1.0, t.line), StrokeKind::Outside);
                ui.painter().circle_filled(pos2(if on { b.right() - 10.0 } else { b.left() + 10.0 }, b.center().y), 7.0, if on { Color32::WHITE } else { t.muted });
                label(ui);
                x.clicked().then(|| json!(u8::from(!on)))
            }
            Some("select") => {
                let name = |i: usize| d.labels.get(i).cloned().unwrap_or_else(|| d.opts[i].as_str().map(cap).unwrap_or_else(|| d.opts[i].to_string()));
                let same = |o: &Value| o == val || (o.is_number() && (o.as_f64().unwrap_or(0.0) - num).abs() < 1e-6);
                let now = d.opts.iter().position(same).map(name).unwrap_or_default();
                label(ui);
                pick(ui, menu, &d.k, &now, || (0..d.opts.len()).map(name).collect()).map(|i| d.opts[i].clone())
            }
            Some("engine") => {
                let list: Vec<&(String, Unit)> = defs().instruments.iter().filter(|(k, _)| k != "citra" && k != "sampler").collect();
                label(ui);
                pick(ui, menu, &d.k, instrument(val.as_str().unwrap_or("")).map_or("", |u| &u.label), || list.iter().map(|x| x.1.label.clone()).collect()).map(|i| json!(list[i].0))
            }
            Some("preset") => {
                let eng = instrument(text(p, &d.k.replace("preset", "engine")));
                let names: Vec<String> = eng.map(|u| u.presets.keys().cloned().collect()).unwrap_or_default();
                label(ui);
                pick(ui, menu, &d.k, val.as_str().unwrap_or(""), || names.clone()).map(|i| json!(names[i]))
            }
            Some("insert") => {
                let s = self.song();
                let name = |i: usize| s.mixer.get(i).map_or(String::new(), |m| if i == 0 { "Master".into() } else { format!("{i} · {}", m.name) });
                label(ui);
                pick(ui, menu, &d.k, &name(num as usize), || (1..s.mixer.len()).map(name).collect()).map(|i| json!(i + 1))
            }
            _ => labelled(ui, c, &d.k, num, &Range::of(d), &d.label, color).map(|v| json!(v)),
        }
    }

    pub fn inst_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect, id: &str) {
        let t = th();
        let s = self.song();
        let Some(c) = s.channel(id) else { return self.wins.close(&Win::Inst(id.into())) };
        let kind = match c.kind.as_str() { "sampler" => "sampler", "synth" => c.synth.as_deref().unwrap_or(""), _ => "" };
        let color = hex(&c.color);
        let Some(u) = instrument(kind) else {
            if c.kind == "vst" {
                let mut x = head.left();
                if self.head_btns(ui, &mut x, head, &[("Piano roll", false)]).is_some() { self.ch = id.into(); self.wins.open(&self.ctx.clone(), Win::Piano); }
                const KH: f32 = 76.0;
                self.plugin_ui(ui, Rect::from_min_max(body.min + vec2(12.0, 10.0), pos2(body.right() - 12.0, body.bottom() - KH - 6.0)), id, &c.name, color);
                self.keys_strip(ui, Rect::from_min_max(pos2(body.left() + 1.0, body.bottom() - KH), body.max - vec2(1.0, 1.0)), id);
                return;
            }
            let msg = match c.kind.as_str() { "audio" => "A recording or sound in the playlist. Its volume, pan and mixer track are in the channel rack.", _ => "This version does not know this kind of channel. It stays in the song." };
            put_in(ui.painter(), body, Align::Center, msg, ui_font(13.0), t.muted);
            return;
        };
        let mut x = head.left();
        let own = c.preset.clone().unwrap_or_default();
        let changed = !c.params.is_empty();
        if head.width() > 150.0 && !u.presets.is_empty() {
            let names: Vec<&String> = u.presets.keys().collect();
            let now = if own.is_empty() { "Preset".to_string() } else { format!("{own}{}", if changed { " *" } else { "" }) };
            if let Some(i) = pick(ui, Rect::from_min_size(pos2(x, head.top()), vec2(190f32.min(head.width() - 70.0), head.height())), "preset", &now, || names.iter().map(|s| s.to_string()).collect()) { let n = names[i].clone(); self.edit(|d| if let Some(c) = d.channel_mut(id) { c.preset = Some(n); c.params.clear(); }); }
            x += 196f32.min(head.width() - 64.0);
        }
        if self.head_btns(ui, &mut x, head, &[("Piano roll", false)]).is_some() { self.ch = id.into(); self.wins.open(&self.ctx.clone(), Win::Piano); }

        const KH: f32 = 76.0;
        let area = Rect::from_min_max(body.min + vec2(10.0, 8.0), pos2(body.right() - 4.0, body.bottom() - KH - 6.0));
        let p = resolve(u, c.preset.as_deref(), &c.params);
        let area = if kind == "real" { self.real_line(ui, area, musico_core::defs::text(&p, "lib")) } else { area };
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
        let mut out = vec![];
        ScrollArea::vertical().auto_shrink(false).show(&mut inner, |ui| {
            let w = area.width() - 14.0;
            let (hr, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
            icon(ui.painter(), hr.min + vec2(8.0, 9.0), 14.0, &u.glyph, color);
            put_in(ui.painter(), Rect::from_min_max(hr.min + vec2(22.0, 0.0), hr.max), Align::Min, &format!("{} · {}", u.label, u.about), ui_font(11.5), t.muted);
            if kind == "sampler" { self.sample_view(ui, id, c, &p, w, color); }
            let (at, _) = ui.allocate_exact_size(vec2(w, 0.0), Sense::hover());
            out = self.controls(ui, Rect::from_min_size(at.min, vec2(w, 10.0)), u, &p, color);
            self.wins.fit(&Win::Inst(id.into()), ui.min_rect().height() + KH + if kind == "real" { 52.0 } else { 22.0 });
        });
        if !out.is_empty() { self.edit(|d| if let Some(c) = d.channel_mut(id) { for (k, v) in out { c.params.insert(k, v); } }); }
        self.keys_strip(ui, Rect::from_min_max(pos2(body.left() + 1.0, body.bottom() - KH), body.max - vec2(1.0, 1.0)), id);
    }

    fn sample_view(&mut self, ui: &mut Ui, id: &str, c: &Channel, p: &Params, w: f32, color: Color32) {
        let t = th();
        let src = c.sample.clone().unwrap_or_default();
        let (r, _) = ui.allocate_exact_size(vec2(w, 92.0), Sense::hover());
        let x = ui.interact(r, ui.scope_id().with("wave"), Sense::click()).on_hover_text("Click to hear it. Drop a sound here to use it.");
        sunken(ui.painter(), r, 7);
        if let Some(v) = self.wave(&src) {
            let n = r.width() as usize - 12;
            let mut m = Mesh::default();
            for i in 0..n {
                let (a, b) = (i * v.len() / n, ((i + 1) * v.len() / n).max(i * v.len() / n + 1).min(v.len()));
                let h = v[a..b].iter().fold(0f32, |x, y| x.max(*y)).min(1.0);
                m.add_colored_rect(Rect::from_center_size(pos2(r.left() + 6.5 + i as f32, r.center().y + 6.0), vec2(1.0, (h * (r.height() - 28.0)).max(1.0))), color);
            }
            ui.painter().add(m);
            let st = musico_core::defs::num(p, "start");
            if st > 0.0 { ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(6.0 + st * n as f32, r.height())), 7, Color32::from_black_alpha(120)); }
        } else if let Some(e) = self.bank.error(&src) { put_in(ui.painter(), r, Align::Center, &e, ui_font(12.0), t.accent2); }
        put(ui.painter(), r.min + vec2(9.0, 10.0), Align2::LEFT_CENTER, &crate::app::sound_name(&src), ui_font(11.0), t.muted);
        if btn(ui, Rect::from_min_size(pos2(r.right() - 84.0, r.top() + 6.0), vec2(78.0, 21.0)), "load", "Open…", false).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Sounds", &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aif", "aiff"]).pick_file() {
            match self.doc.import_media(&f) { Ok(n) => self.edit(|d| if let Some(c) = d.channel_mut(id) { c.name = crate::app::sound_name(&n); c.sample = Some(n); }), Err(e) => self.fail(e) }
        }
        if x.clicked() { self.preview(&src); }
        if let Some(d) = x.dnd_release_payload::<crate::app::Drag>() && let crate::app::Drag::Sound(n) = (*d).clone() { self.edit(|d| if let Some(c) = d.channel_mut(id) { c.name = crate::app::sound_name(&n); c.sample = Some(n); }); }
    }

    /// Five octaves to play with the mouse.
    fn keys_strip(&mut self, ui: &mut Ui, r: Rect, id: &str) {
        let t = th();
        let (lo, white) = (24, 35);
        let w = r.width() / white as f32;
        let x = ui.interact(r, ui.scope_id().with("strip"), Sense::click_and_drag());
        let is_black = |k: i32| matches!(k.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
        let mut keys: Vec<(i32, Rect)> = vec![];
        let mut n = 0;
        for k in lo..lo + 60 { if !is_black(k) { keys.push((k, Rect::from_min_size(pos2(r.left() + n as f32 * w, r.top()), vec2(w - 1.0, r.height())))); n += 1; } }
        n = 0;
        for k in lo..lo + 60 { if is_black(k) { keys.push((k, Rect::from_min_size(pos2(r.left() + n as f32 * w - w * 0.3, r.top()), vec2(w * 0.6, r.height() * 0.6)))); } else { n += 1; } }
        let mem = x.id.with("on");
        let was: Option<i32> = ui.data(|d| d.get_temp(mem)).unwrap_or(None);
        let ptr = ui.ctx().pointer_latest_pos().unwrap_or_default();
        let on = if x.is_pointer_button_down_on() { keys.iter().rev().find(|(_, r)| r.contains(ptr)).map(|k| k.0).or(was) } else { None };
        if on != was {
            self.ch = id.into();
            if let Some(k) = was { self.key_off(k); }
            // lower on the key plays louder
            if let Some(k) = on { let v = ((ptr.y - r.top()) / r.height()).clamp(0.0, 1.0); self.key_on(k, 60.0 + v * 60.0); }
            ui.data_mut(|d| d.insert_temp(mem, on));
        }
        let held: Vec<i32> = self.held.values().map(|v| v.1).chain(on).collect();
        ui.painter().rect_filled(r, 0, t.line);
        for (k, b) in &keys {
            let lit = held.contains(k) && self.ch == id;
            let c = if lit { t.accent2 } else if is_black(*k) { t.key_b } else { t.key_w };
            ui.painter().rect_filled(*b, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, c);
            if k % 12 == 0 { put(ui.painter(), pos2(b.center().x, b.bottom() - 9.0), Align2::CENTER_CENTER, &note_name(*k), ui_font(9.0), hex("#6E7380")); }
        }
    }

    pub fn fx_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect, id: &str) {
        let t = th();
        let s = self.song();
        let Some((i, k)) = s.mixer.iter().enumerate().find_map(|(i, m)| m.fx.iter().position(|f| f.id == id).map(|k| (i, k))) else { return self.wins.close(&Win::Fx(id.into())) };
        let f = &s.mixer[i].fx[k];
        let mut x = head.left();
        if self.head_btns(ui, &mut x, head, &[(if f.enabled { "On" } else { "Off" }, f.enabled), ("Reset", false)]).is_some_and(|b| { self.edit(|d| { let f = &mut d.mixer[i].fx[k]; if b == 0 { f.enabled ^= true } else { f.params.clear() } }); true }) { return; }
        if f.kind == "vst" {
            self.plugin_ui(ui, Rect::from_min_max(body.min + vec2(12.0, 10.0), body.max - vec2(12.0, 8.0)), id, f.label(), t.accent);
            return;
        }
        let Some(u) = effect(&f.kind) else { put_in(ui.painter(), body, Align::Center, "This effect can't run in this version yet. It stays in the song.", ui_font(13.0), t.muted); return };
        let p = resolve(u, None, &f.params);
        let area = Rect::from_min_max(body.min + vec2(10.0, 8.0), body.max - vec2(4.0, 4.0));
        let mut out = vec![];
        let mut mixv = None;
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
        ScrollArea::vertical().auto_shrink(false).show(&mut inner, |ui| {
            let w = area.width() - 14.0;
            let (hr, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
            put_in(ui.painter(), hr, Align::Min, &u.about, ui_font(11.5), t.muted);
            if f.kind == "eq" { let (r, _) = ui.allocate_exact_size(vec2(w, 118.0), Sense::hover()); eq_curve(ui.painter(), r, &p, self.sr); }
            let (at, _) = ui.allocate_exact_size(vec2(w, 0.0), Sense::hover());
            out = self.controls(ui, Rect::from_min_size(at.min, vec2(w - 72.0, 10.0)), u, &p, t.accent);
            mixv = labelled(ui, Rect::from_min_size(pos2(at.left() + w - 66.0, at.top() + 6.0), vec2(64.0, 74.0)), "mix", f64::from(f.mix), &Range::new(0.0, 1.0, 1.0), "Mix", t.pulse);
            self.wins.fit(&Win::Fx(id.into()), (ui.min_rect().height() + 18.0).max(150.0));
        });
        if !out.is_empty() { self.edit(|d| for (n, v) in out { d.mixer[i].fx[k].params.insert(n, v); }); }
        if let Some(v) = mixv { self.edit(|d| d.mixer[i].fx[k].mix = v as f32); }
    }
}

fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

fn eq_curve(p: &Painter, r: Rect, prm: &Params, sr: f32) {
    let t = th();
    sunken(p, r, 7);
    let q = p.with_clip_rect(r.shrink(1.0));
    let y = |db: f32| r.center().y - db / 24.0 * r.height() / 2.0;
    let x = |hz: f32| r.left() + (hz / 20.0).ln() / 1000f32.ln() * r.width();
    for db in [-12.0, 0.0, 12.0] { q.hline(r.x_range(), y(db), Stroke::new(1.0, alpha(t.line2, if db == 0.0 { 0.9 } else { 0.4 }))); }
    for (hz, n) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] { q.vline(x(hz), r.y_range(), Stroke::new(1.0, alpha(t.line2, 0.4))); put(&q, pos2(x(hz) + 3.0, r.bottom() - 8.0), Align2::LEFT_CENTER, n, mono(9.0), t.dim); }
    let cs = eq_coefs(prm, sr);
    let pts: Vec<Pos2> = (0..=r.width() as usize / 2).map(|i| { let k = i as f32 * 2.0 / r.width(); let hz = 20.0 * 1000f32.powf(k); let db: f32 = cs.iter().map(|c| 20.0 * c.response(hz, sr).max(1e-5).log10()).sum(); pos2(r.left() + k * r.width(), y(db.clamp(-30.0, 30.0))) }).collect();
    let mut m = Mesh::default();
    for w in pts.windows(2) { let b = m.vertices.len() as u32; for (a, z) in [(w[0], y(0.0)), (w[1], y(0.0))] { m.colored_vertex(a, alpha(t.accent, 0.22)); m.colored_vertex(pos2(a.x, z), alpha(t.accent, 0.22)); } m.add_triangle(b, b + 1, b + 2); m.add_triangle(b + 1, b + 2, b + 3); }
    q.add(m);
    q.line(pts, Stroke::new(2.0, t.accent));
}

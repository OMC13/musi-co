//! Knobs, buttons, faders and lights.
use crate::look::*;
use eframe::egui::*;
use musico_core::defs::Def;

/// The range of a knob or fader.
#[derive(Clone)]
pub struct Range { pub min: f64, pub max: f64, pub def: f64, pub step: Option<f64>, pub log: bool, pub bipolar: bool, pub unit: String }
impl Range {
    pub fn new(min: f64, max: f64, def: f64) -> Range { Range { min, max, def, step: None, log: false, bipolar: false, unit: String::new() } }
    pub fn both(mut self) -> Range { self.bipolar = true; self }
    pub fn unit(mut self, u: &str) -> Range { self.unit = u.into(); self }
    pub fn of(d: &Def) -> Range { Range { min: d.min, max: d.max, def: d.def.as_f64().unwrap_or(d.min), step: d.step, log: d.log, bipolar: d.bipolar, unit: d.unit.clone() } }
    pub fn to01(&self, v: f64) -> f64 { let v = v.clamp(self.min, self.max); if self.log { (v / self.min).ln() / (self.max / self.min).ln() } else { (v - self.min) / (self.max - self.min) } }
    pub fn from01(&self, x: f64) -> f64 {
        let x = x.clamp(0.0, 1.0);
        let v = if self.log { self.min * (self.max / self.min).powf(x) } else { self.min + (self.max - self.min) * x };
        match self.step { Some(s) if s > 0.0 => ((v / s).round() * s).clamp(self.min, self.max), _ => v }
    }
    pub fn show(&self, v: f64) -> String {
        let n = match self.unit.as_str() {
            "Hz" if v >= 1000.0 => return format!("{:.1} kHz", v / 1000.0),
            "s" if v < 1.0 => return format!("{:.0} ms", v * 1000.0),
            "Hz" if v >= 30.0 => format!("{v:.0}"),
            _ if self.step.is_some_and(|s| s >= 1.0) => format!("{v:.0}"),
            _ if self.unit.is_empty() && self.max <= 2.0 && self.min >= -1.0 => return format!("{:.0}%", v * 100.0),
            _ if (self.max - self.min).abs() >= 20.0 => format!("{v:.1}"),
            _ => format!("{v:.2}"),
        };
        if self.unit.is_empty() { n } else { format!("{n} {}", self.unit) }
    }
}

/// Dragging and the wheel for knobs and faders. `travel`: points for the whole range. Returns the new value.
fn turn(ui: &Ui, r: &Response, v: f64, rg: &Range, travel: f32, name: &str) -> Option<f64> {
    let id = r.id.with("x");
    let mut typed = None;
    r.context_menu(|ui| {
        crate::menus::header(ui, name);
        if ui.button("Reset").clicked() { typed = Some(rg.def); }
        if ui.button("Minimum").clicked() { typed = Some(rg.min); }
        if ui.button("Maximum").clicked() { typed = Some(rg.max); }
        ui.horizontal(|ui| {
            ui.label("Value");
            let key = id.with("text");
            // knobs that show percent are typed in percent
            let k = if rg.show(rg.max).ends_with('%') { 100.0 } else { 1.0 };
            let mut s = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| { let s = format!("{:.3}", v * k); s.trim_end_matches('0').trim_end_matches('.').to_string() });
            let e = ui.add(TextEdit::singleline(&mut s).desired_width(80.0));
            if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { if let Ok(x) = s.trim().trim_end_matches('%').parse::<f64>() && x.is_finite() { typed = Some((x / k).clamp(rg.min, rg.max)); } ui.close(); }
            ui.data_mut(|d| d.insert_temp(key, s));
        });
    });
    if !r.context_menu_opened() { ui.data_mut(|d| d.remove::<String>(id.with("text"))); }
    if typed.is_some() { return typed.filter(|x| *x != v); }
    if r.double_clicked() { return (v != rg.def).then_some(rg.def); }
    if r.drag_started() { ui.data_mut(|d| d.insert_temp(id, rg.to01(v))); }
    if r.dragged() {
        let slow = if ui.input(|i| i.modifiers.shift) { 6.0 } else { 1.0 };
        let x = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or_else(|| rg.to01(v)) - f64::from(r.drag_delta().y / (travel * slow));
        ui.data_mut(|d| d.insert_temp(id, x.clamp(0.0, 1.0)));
        let n = rg.from01(x);
        return (n != v).then_some(n);
    }
    if r.hovered() {
        let dy = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
        if dy != 0.0 {
            // small wheel movements add up until they move a stepped knob
            let acc = ui.data(|d| d.get_temp::<f64>(id.with("w"))).unwrap_or(0.0) + f64::from(dy) * 0.0006;
            let n = rg.from01(rg.to01(v) + acc);
            ui.data_mut(|d| d.insert_temp(id.with("w"), if n != v { 0.0 } else { acc }));
            return (n != v).then_some(n);
        }
    }
    None
}

pub fn arc(p: &Painter, c: Pos2, rad: f32, a: f32, b: f32, s: Stroke) {
    let n = (((b - a).abs() * rad / 2.5) as usize).clamp(2, 48);
    p.line((0..=n).map(|i| { let x = a + (b - a) * i as f32 / n as f32; c + vec2(x.cos(), x.sin()) * rad }).collect(), s);
}

pub fn knob(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, v: f64, rg: &Range, name: &str, color: Color32) -> Option<f64> {
    let t = th();
    let resp = ui.interact(r, ui.scope_id().with(("knob", id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let new = turn(ui, &resp, v, rg, 200.0, name);
    let v = new.unwrap_or(v);
    let p = ui.painter();
    let (c, rad) = (r.center(), r.width().min(r.height()) / 2.0);
    const A: f32 = 135.0 * std::f32::consts::PI / 180.0;
    const S: f32 = 270.0 * std::f32::consts::PI / 180.0;
    let x = A + S * rg.to01(v) as f32;
    let w = (rad * 0.2).clamp(2.0, 5.0);
    arc(p, c, rad - w / 2.0, A, A + S, Stroke::new(w, t.sink1));
    let from = if rg.bipolar { A + S * rg.to01(if rg.min < 0.0 { 0.0 } else { rg.def }) as f32 } else { A };
    if (x - from).abs() > 0.01 { arc(p, c, rad - w / 2.0, from.min(x), from.max(x), Stroke::new(w, if resp.dragged() || resp.hovered() { mix(color, Color32::WHITE, 0.25) } else { color })); }
    let cr = rad - w - 1.0;
    p.circle_filled(c + vec2(0.0, 1.0), cr, Color32::from_black_alpha(90));
    shade(p, Rect::from_center_size(c, Vec2::splat(cr * 2.0)), cr.min(127.0) as u8, mix(t.raise1, t.text, 0.12), t.raise2);
    p.circle_stroke(c, cr, Stroke::new(1.0, t.line));
    let d = vec2(x.cos(), x.sin());
    p.line_segment([c + d * cr * 0.35, c + d * (cr - 1.5)], Stroke::new((rad * 0.12).clamp(1.5, 3.0), t.text));
    if resp.dragged() { resp.show_tooltip_text(format!("{name}: {}", rg.show(v))); } else { resp.on_hover_text(format!("{name}: {}", rg.show(v))); }
    new
}

/// A knob with its name and value under it, in a cell of 64 × 76.
pub fn labelled(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, v: f64, rg: &Range, name: &str, color: Color32) -> Option<f64> {
    let k = Rect::from_center_size(pos2(r.center().x, r.top() + 22.0), Vec2::splat(40.0));
    let n = knob(ui, k, id, v, rg, name, color);
    let t = th();
    let p = ui.painter();
    put_in(p, Rect::from_min_size(pos2(r.left(), r.top() + 44.0), vec2(r.width(), 14.0)), Align::Center, name, ui_font(10.5), t.muted);
    put_in(p, Rect::from_min_size(pos2(r.left(), r.top() + 57.0), vec2(r.width(), 14.0)), Align::Center, &rg.show(n.unwrap_or(v)), mono(9.5), t.dim);
    n
}

pub fn fader(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, v: f64, rg: &Range, name: &str) -> Option<f64> {
    let t = th();
    let resp = ui.interact(r, ui.scope_id().with(("fader", id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let h = r.height() - 14.0;
    let new = turn(ui, &resp, v, rg, h, name);
    let v = new.unwrap_or(v);
    let p = ui.painter();
    let x = r.center().x;
    let y = r.bottom() - 7.0 - h * rg.to01(v) as f32;
    let track = Rect::from_center_size(r.center(), vec2(5.0, h));
    p.rect_filled(track, 2, t.sink1);
    p.rect_filled(Rect::from_min_max(pos2(track.left(), y), track.max), 2, alpha(t.accent, 0.45));
    let zero = r.bottom() - 7.0 - h * rg.to01(0.0) as f32;
    p.hline(x - 8.0..=x + 8.0, zero, Stroke::new(1.0, alpha(t.muted, 0.6)));
    let cap = Rect::from_center_size(pos2(x, y), vec2(22.0, 13.0));
    shade(p, cap, 3, hex("#F0F1F3"), hex("#9FA4AD"));
    p.rect_stroke(cap, 3, Stroke::new(1.0, t.line), StrokeKind::Outside);
    p.hline(cap.left() + 3.0..=cap.right() - 3.0, y, Stroke::new(1.5, hex("#3A3E47")));
    if resp.dragged() { resp.show_tooltip_text(format!("{name}: {}", rg.show(v))); } else { resp.on_hover_text(format!("{name}: {}", rg.show(v))); }
    new
}

/// Level as light: green, then amber, then red near the top. `v` is linear.
pub fn meter(p: &Painter, r: Rect, v: f32) {
    let t = th();
    p.rect_filled(r, 2, t.meter);
    let db = 20.0 * v.max(1e-5).log10();
    let x = ((db + 54.0) / 60.0).clamp(0.0, 1.0);
    if x <= 0.0 { return; }
    let r = r.shrink(1.0);
    for (a, b, c) in [(0.0, 0.7, hex("#3DD47A")), (0.7, 0.9, t.amber), (0.9, 1.0, hex("#FF3B30"))] {
        if x > a { p.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - r.height() * x.min(b)), pos2(r.right(), r.bottom() - r.height() * a)), 1, c); }
    }
}

pub fn led(ui: &mut Ui, c: Pos2, rad: f32, id: impl std::hash::Hash + std::fmt::Debug, on: bool, color: Color32, hint: &str) -> Response {
    let r = ui.interact(Rect::from_center_size(c, Vec2::splat(rad * 2.0 + 7.0)), ui.scope_id().with(("led", id)), Sense::click());
    let (t, p) = (th(), ui.painter());
    if on { p.circle_filled(c, rad + 3.5, alpha(color, 0.16)); }
    p.circle_filled(c, rad, if on { color } else { t.sink1 });
    p.circle_stroke(c, rad, Stroke::new(if on { 1.0 } else { 1.4 }, if on { t.line } else { t.muted }));
    if on { p.circle_filled(c - Vec2::splat(rad * 0.3), rad * 0.35, Color32::from_white_alpha(150)); }
    r.on_hover_text(hint)
}

/// A text button; `on` lights it.
pub fn btn(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, label: &str, on: bool) -> Response { face(ui, r, id, on, |p, c| put_in(p, r.shrink2(vec2(5.0, 0.0)), Align::Center, label, ui_font(12.0), c)) }
pub fn icon_btn(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, name: &str, on: bool, hint: &str) -> Response {
    face(ui, r, id, on, |p, c| icon(p, r.center(), (r.height() - 11.0).clamp(10.0, 17.0), name, c)).on_hover_text(hint)
}
fn face(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, on: bool, draw: impl FnOnce(&Painter, Color32)) -> Response {
    let t = th();
    let resp = ui.interact(r, ui.scope_id().with(("btn", id)), Sense::click());
    let p = ui.painter();
    if on { glow(p, r, 6, t.accent); shade(p, r, 6, t.accent2, t.accent); p.rect_stroke(r, 6, Stroke::new(1.0, t.line), StrokeKind::Outside); }
    else { raised(p, if resp.is_pointer_button_down_on() { r.translate(vec2(0.0, 1.0)) } else { r }, 6, resp.hovered()); }
    draw(p, if on { t.ink } else { t.text });
    resp
}

/// A box that opens a list. Returns the row picked.
pub fn pick(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, now: &str, items: impl FnOnce() -> Vec<String>) -> Option<usize> {
    let t = th();
    let resp = ui.interact(r, ui.scope_id().with(("pick", id)), Sense::click());
    let p = ui.painter();
    raised(p, r, 6, resp.hovered());
    put_in(p, Rect::from_min_max(r.min + vec2(8.0, 0.0), r.max - vec2(18.0, 0.0)), Align::Min, now, ui_font(12.0), t.text);
    let c = pos2(r.right() - 10.0, r.center().y);
    p.add(Shape::convex_polygon(vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)], t.muted, Stroke::NONE));
    let mut out = None;
    Popup::menu(&resp).show(|ui| {
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            ui.set_min_width(r.width() - 12.0);
            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| for (i, s) in items().iter().enumerate() { if ui.selectable_label(s == now, s).clicked() { out = Some(i); } });
        });
    });
    out
}

/// Marks everything in a text field that just got the keyboard, so typing replaces it.
pub fn mark_all(ctx: &Context, id: Id, s: &str) {
    let mut st = text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    st.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(s.chars().count()))));
    st.store(ctx, id);
}

/// Pages side by side in one sunken bar; returns the one pressed.
pub fn tabs(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug + Copy, names: &[&str], now: usize) -> Option<usize> {
    let t = th();
    sunken(ui.painter(), r, 9);
    let w = (r.width() - 6.0) / names.len() as f32;
    let mut hit = None;
    for (i, n) in names.iter().enumerate() {
        let q = Rect::from_min_size(pos2(r.left() + 3.0 + w * i as f32, r.top() + 3.0), vec2(w, r.height() - 6.0));
        let x = ui.interact(q, ui.scope_id().with(("tab", id, i)), Sense::click());
        if i == now { raised(ui.painter(), q, 7, false); ui.painter().hline(q.left() + 5.0..=q.right() - 5.0, q.bottom() - 1.0, Stroke::new(2.0, t.accent)); }
        put_in(ui.painter(), q, Align::Center, n, bold(12.0), if i == now || x.hovered() { t.text } else { t.muted });
        if x.clicked() && i != now { hit = Some(i); }
    }
    hit
}

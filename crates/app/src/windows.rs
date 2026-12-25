//! The floating windows: moving, sizing, snapping to edges and halves, and remembering where they were.
use crate::app::App;
use crate::look::*;
use crate::widgets::*;
use eframe::egui::*;
use musico_core::store::Settings;
use serde_json::json;

#[derive(Clone, PartialEq, Debug)]
pub enum Win { Playlist, Rack, Mixer, Piano, Settings, Pads, Keys, Recorder, Voice, Looper, Sounds, Agents, Copilot, Patterns, Beats, Icons, Support, About, Export, Try, Inst(String), Fx(String) }
impl Win {
    fn save_name(&self) -> Option<&'static str> { Some(match self { Win::Playlist => "playlist", Win::Rack => "rack", Win::Mixer => "mixer", Win::Piano => "piano", Win::Settings => "settings", Win::Pads => "pads", Win::Keys => "keys", Win::Recorder => "recorder", Win::Voice => "voice", Win::Looper => "looper", Win::Sounds => "sounds", Win::Agents => "agents", Win::Copilot => "copilot", Win::Patterns => "patterns", Win::Beats => "beats", Win::Icons => "icons", Win::Support => "support", Win::About => "about", Win::Export => "export", _ => return None }) }
    fn id(&self) -> Id { Id::unique(("win", format!("{self:?}"))) }
    fn layer(&self) -> LayerId { LayerId::new(Order::Middle, self.id()) }
    fn min(&self) -> Vec2 { match self { Win::Try => vec2(560.0, 220.0), Win::Inst(_) => vec2(520.0, 220.0), Win::Fx(_) => vec2(300.0, 140.0), Win::Mixer => vec2(480.0, 280.0), Win::Voice => vec2(820.0, 560.0), Win::Looper => vec2(920.0, 560.0), Win::Sounds => vec2(560.0, 300.0), _ => vec2(380.0, 200.0) } }
}

/// Places are kept relative to the workspace.
struct One { win: Win, rect: Rect, open: bool, full: bool, back: Option<Rect>, fit: bool }
pub struct Wins { all: Vec<One>, fresh: bool, snap: Option<Rect>, grab: Option<Vec2>, space: Vec2 }

pub const HEAD: f32 = 32.0;

impl Wins {
    pub fn load(set: &Settings) -> Wins {
        let mut w = Wins { all: vec![], fresh: true, snap: None, grab: None, space: Vec2::splat(700.0) };
        for k in [Win::Playlist, Win::Rack, Win::Mixer, Win::Piano, Win::Settings, Win::Pads, Win::Keys, Win::Recorder, Win::Voice, Win::Looper, Win::Sounds, Win::Agents, Win::Copilot, Win::Export, Win::Patterns, Win::Beats, Win::Icons, Win::Support, Win::About] {
            let v = &set.v.get("windows").and_then(|v| v.get(k.save_name()?)).cloned().unwrap_or_default();
            let n = |i: usize| v["r"][i].as_f64().map(|x| x as f32);
            if let (Some(a), Some(b), Some(c), Some(d)) = (n(0), n(1), n(2), n(3)) {
                w.fresh = false;
                w.all.push(One { rect: Rect::from_min_size(pos2(a, b), vec2(c, d)), open: v["open"] == true && k != Win::Voice, full: v["full"] == true, back: None, fit: false, win: k });
            }
        }
        w
    }
    pub fn save(&self, set: &mut Settings) {
        let v: serde_json::Map<_, _> = self.all.iter().filter_map(|o| Some((o.win.save_name()?.to_string(), json!({"r": [o.rect.min.x, o.rect.min.y, o.rect.width(), o.rect.height()], "open": o.open, "full": o.full})))).collect();
        set.set("windows", v);
    }
    /// The three main windows, laid out to fill the workspace.
    pub fn arrange(&mut self, ws: Vec2) {
        let h = (ws.y * 0.55).round();
        let w = (ws.x * 0.48).round();
        for (k, r) in [(Win::Playlist, Rect::from_min_size(pos2(0.0, 0.0), vec2(ws.x, h))), (Win::Rack, Rect::from_min_max(pos2(0.0, h + 4.0), pos2(w, ws.y))), (Win::Mixer, Rect::from_min_max(pos2(w + 4.0, h + 4.0), ws.to_pos2()))] {
            self.all.retain(|o| o.win != k);
            self.all.push(One { win: k, rect: r, open: true, full: false, back: None, fit: false });
        }
    }
    fn place(&self, w: &Win) -> Rect {
        let n = self.all.iter().filter(|o| o.open && matches!(o.win, Win::Inst(_) | Win::Fx(_))).count() as f32 % 6.0 * 26.0;
        let (p, s) = match w { Win::Piano => (pos2(24.0, 24.0), vec2(1180.0, 600.0)), Win::Settings => (pos2(160.0, 30.0), vec2(860.0, 620.0)), Win::Recorder => (pos2(380.0, 40.0), vec2(500.0, 520.0)), Win::Agents => (pos2(300.0, 40.0), vec2(580.0, 560.0)), Win::Copilot => (pos2(560.0, 24.0), vec2(540.0, 640.0)), Win::Sounds => (pos2(180.0, 30.0), vec2(960.0, 600.0)), Win::Looper => (pos2(70.0, 14.0), vec2(1110.0, 660.0)), Win::Voice => (pos2(120.0, 14.0), vec2(1000.0, 660.0)), Win::Patterns => (pos2(60.0, 60.0), vec2(580.0, 360.0)), Win::Beats => (pos2(120.0, 40.0), vec2(900.0, 600.0)), Win::Icons => (pos2(270.0, 60.0), vec2(560.0, 520.0)), Win::Export => (pos2(330.0, 90.0), vec2(560.0, 390.0)), Win::Support | Win::About => (pos2(300.0, 50.0), vec2(560.0, 470.0)), Win::Try => (pos2(240.0, 60.0), vec2(740.0, 250.0)), Win::Pads => (pos2(200.0, 40.0), vec2(620.0, 520.0)), Win::Keys => (pos2(180.0, 50.0), vec2(520.0, 520.0)),
            Win::Inst(_) => (pos2(90.0 + n, 40.0 + n), vec2(760.0, 470.0)), Win::Fx(_) => (pos2(260.0 + n, 70.0 + n), vec2(470.0, 250.0)), _ => (pos2(40.0, 40.0), vec2(800.0, 420.0)) };
        Rect::from_min_size(p, s)
    }
    pub fn open(&mut self, ctx: &Context, w: Win) {
        if let Some(o) = self.all.iter_mut().find(|o| o.win == w) { o.open = true; } else { let rect = self.place(&w); self.all.push(One { rect, open: true, full: false, back: None, fit: matches!(w, Win::Inst(_) | Win::Fx(_)), win: w.clone() }); }
        // on a small screen: all of it in sight, and smaller if it must be
        let space = self.space;
        if let Some(o) = self.all.iter_mut().find(|o| o.win == w && !o.full) {
            let size = o.rect.size().min(space.max(w.min()));
            o.rect = Rect::from_min_size(o.rect.min.min((space - size).to_pos2()).max(Pos2::ZERO), size);
        }
        ctx.move_to_top(w.layer());
    }
    pub fn close(&mut self, w: &Win) { if let Some(o) = self.all.iter_mut().find(|o| o.win == *w) { o.open = false; } self.all.retain(|o| o.open || o.win.save_name().is_some()); }
    /// A new instrument or effect window becomes as tall as what is in it.
    pub fn fit(&mut self, w: &Win, body: f32) { if let Some(o) = self.all.iter_mut().find(|o| o.win == *w && o.fit) { 
        // no taller than the workspace, and all of it in sight
        o.fit = false;
        let h = (HEAD + body).min(self.space.y.max(300.0));
        o.rect = Rect::from_min_size(pos2(o.rect.min.x, o.rect.min.y.min((self.space.y - h).max(0.0))), vec2(o.rect.width(), h));
    } }
    /// The window under a point of the workspace.
    pub fn at(&self, ctx: &Context, p: Pos2) -> Option<Win> { let l = ctx.layer_id_at(p)?; self.all.iter().find(|o| o.open && o.win.layer() == l).map(|o| o.win.clone()) }
    pub fn is_open(&self, w: &Win) -> bool { self.all.iter().any(|o| o.open && o.win == *w) }
    pub fn toggle(&mut self, ctx: &Context, w: Win) { if self.is_open(&w) && self.top(ctx).as_ref() == Some(&w) { self.close(&w); } else { self.open(ctx, w); } }
    pub fn close_devices(&mut self) { self.all.retain(|o| o.win.save_name().is_some()); }
    /// The window in front.
    pub fn top(&self, ctx: &Context) -> Option<Win> {
        let order: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
        order.iter().rev().find_map(|l| self.all.iter().find(|o| o.open && o.win.layer() == *l).map(|o| o.win.clone()))
    }
}

impl App {
    pub fn workspace(&mut self, ui: &mut Ui, ws: Rect) {
        self.wins.space = ws.size();
        let t = th();
        shade(ui.painter(), ws, 0, t.ws1, t.ws2);
        if self.wins.fresh { self.wins.arrange(ws.size()); self.wins.fresh = false; }
        let ctx = ui.ctx().clone();
        let list: Vec<Win> = self.wins.all.iter().filter(|o| o.open).map(|o| o.win.clone()).collect();
        for w in list { self.window(&ctx, ws, &w); }
        if let Some(r) = self.wins.snap {
            let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("snap")));
            p.rect(r.translate(ws.min.to_vec2()).shrink(4.0), 10, alpha(t.accent, 0.16), Stroke::new(2.0, alpha(t.accent, 0.8)), StrokeKind::Inside);
        }
    }

    fn window(&mut self, ctx: &Context, ws: Rect, w: &Win) {
        let Some(i) = self.wins.all.iter().position(|o| o.win == *w) else { return };
        let size = ws.size();
        {
            // the window's own window can shrink: keep every header within reach
            let o = &mut self.wins.all[i];
            let s = o.rect.size().max(w.min()).min(size);
            let min = pos2(o.rect.min.x.clamp(80.0 - s.x, (size.x - 80.0).max(0.0)), o.rect.min.y.clamp(0.0, (size.y - HEAD).max(0.0)));
            o.rect = Rect::from_min_size(min, s);
        }
        let rel = if self.wins.all[i].full { Rect::from_min_size(Pos2::ZERO, size) } else { self.wins.all[i].rect };
        let r = rel.translate(ws.min.to_vec2());
        let front = self.wins.top(ctx).as_ref() == Some(w);
        let t = th();
        Area::new(w.id()).order(Order::Middle).fixed_pos(r.min).constrain(false).movable(false).fade_in(false).default_size(r.size()).show(ctx, |ui| {
            ui.set_clip_rect(ws.intersect(r.expand(30.0)));
            ui.allocate_rect(r, Sense::click_and_drag()); // nothing below hears clicks meant for this window
            let p = ui.painter().clone();
            p.add(Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(if front { 130 } else { 70 }) }.as_shape(r, 9));
            p.rect_filled(r, 9, t.win);
            let head = Rect::from_min_size(r.min, vec2(r.width(), HEAD));
            shade(&p, head, CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, if front { t.whead1 } else { mix(t.whead1, t.win, 0.45) }, if front { t.whead2 } else { mix(t.whead2, t.win, 0.45) });
            p.hline(head.x_range(), head.bottom(), Stroke::new(1.0, t.line));
            let drag = ui.interact(head, ui.scope_id().with("head"), Sense::click_and_drag());
            self.drag_window(ctx, ws, i, &drag);
            drag.context_menu(|ui| self.head_menu(ui, ws.size(), w));

            let (name, ic, color) = self.title(w);
            icon(&p, head.min + vec2(19.0, 16.0), 15.0, &ic, color);
            let g = line(&p, &name, bold(12.5), t.text, 260.0);
            let at = head.min + vec2(35.0, 16.0 - g.size().y / 2.0);
            let end = at.x + g.size().x;
            p.galley(at, g, t.text);
            let close = Rect::from_center_size(pos2(r.right() - 17.0, head.center().y), Vec2::splat(22.0));
            let max = close.translate(vec2(-24.0, 0.0));
            for (k, rr, ic) in [(0, close, "close"), (1, max, "max")] {
                let x = ui.interact(rr, ui.scope_id().with(("ctl", k)), Sense::click());
                if x.hovered() { p.rect_filled(rr, 5, if k == 0 { t.accent } else { t.panel3 }); }
                icon(&p, rr.center(), 11.0, ic, if x.hovered() { t.text } else { t.muted });
                if x.clicked() { if k == 0 { self.wins.close(w); } else { let o = &mut self.wins.all[i]; o.full ^= true; } }
            }
            let free = Rect::from_min_max(pos2(end + 14.0, head.top() + 5.0), pos2(max.left() - 6.0, head.bottom() - 5.0));
            let body = Rect::from_min_max(pos2(r.left() + 1.0, head.bottom() + 1.0), r.max - vec2(1.0, 1.0));
            let mut inner = ui.new_child(UiBuilder::new().max_rect(body).id_salt("body"));
            inner.set_clip_rect(ws.intersect(Rect::from_min_max(head.min, body.max)));
            self.view(&mut inner, w, free, body);
            p.rect_stroke(r, 9, Stroke::new(1.0, if front { t.line2 } else { t.line }), StrokeKind::Inside);
            if let Some(i) = self.wins.all.iter().position(|o| o.win == *w && !o.full) { self.size_window(ui, ws, i, r); }
        });
    }

    fn head_menu(&mut self, ui: &mut Ui, s: Vec2, w: &Win) {
        crate::menus::header(ui, &self.title(w).0);
        let free = self.set.flag("no_snap");
        let Some(o) = self.wins.all.iter_mut().find(|o| o.win == *w) else { return };
        if ui.add(Button::new(if o.full { "Restore" } else { "Maximize" }).shortcut_text("Double-click")).clicked() { o.full ^= true; }
        let h = s * 0.5;
        for (n, r) in [("Snap to the left half", Rect::from_min_size(Pos2::ZERO, vec2(h.x, s.y))), ("Snap to the right half", Rect::from_min_size(pos2(h.x, 0.0), vec2(h.x, s.y))), ("Snap to the top half", Rect::from_min_size(Pos2::ZERO, vec2(s.x, h.y))), ("Snap to the bottom half", Rect::from_min_size(pos2(0.0, h.y), vec2(s.x, h.y))), ("Center", Rect::from_center_size(h.to_pos2(), o.rect.size()))] {
            if ui.button(n).clicked() { if n != "Center" { o.back = Some(o.rect); } o.full = false; o.rect = r; }
        }
        if ui.selectable_label(!free, "Snap to edges").clicked() { self.set.set("no_snap", !free); }
        ui.separator();
        if ui.add(Button::new("Close").shortcut_text("Esc")).clicked() { self.wins.close(w); }
    }

    fn drag_window(&mut self, ctx: &Context, ws: Rect, i: usize, d: &Response) {
        let Some(ptr) = ctx.pointer_latest_pos() else { return };
        let q = (ptr - ws.min).to_pos2();
        let (sx, sy) = (ws.width(), ws.height());
        if d.double_clicked() { let o = &mut self.wins.all[i]; o.full ^= true; return; }
        if d.drag_started() {
            let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(ptr);
            let q0 = (from - ws.min).to_pos2();
            let o = &mut self.wins.all[i];
            if o.full { // pulled off the top: comes back to its own size under the pointer
                o.full = false;
                let k = q0.x / sx;
                o.rect = Rect::from_min_size(pos2(q0.x - o.rect.width() * k, 0.0), o.rect.size());
            } else if let Some(b) = o.back.take() { let k = (q0.x - o.rect.left()) / o.rect.width(); o.rect = Rect::from_min_size(pos2(q0.x - b.width() * k, o.rect.top()), b.size()); }
            self.wins.grab = Some(q0 - o.rect.min);
        }
        if d.dragged() && let Some(g) = self.wins.grab {
            let mut min = q - g;
            let s = self.wins.all[i].rect.size();
            // stick to the edges of the workspace and of other windows
            let (mut xs, mut ys) = (vec![0.0, sx], vec![0.0, sy]);
            for (j, o) in self.wins.all.iter().enumerate() { if j != i && o.open && !o.full { xs.extend([o.rect.left() - 4.0, o.rect.right() + 4.0, o.rect.left(), o.rect.right()]); ys.extend([o.rect.top() - 4.0, o.rect.bottom() + 4.0, o.rect.top(), o.rect.bottom()]); } }
            let near = |v: f32, len: f32, at: &[f32]| at.iter().flat_map(|a| [*a, *a - len]).filter(|a| (a - v).abs() < 7.0).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v);
            if !ctx.input(|i| i.modifiers.alt) && !self.set.flag("no_snap") { min.x = near(min.x, s.x, &xs); min.y = near(min.y, s.y, &ys); }
            self.wins.all[i].rect = Rect::from_min_size(min, s);
            // as in Windows 11: a side takes half, a corner a quarter, the top everything
            let (l, r, t, b) = (q.x < 6.0, q.x > sx - 6.0, q.y < 6.0, q.y > sy - 6.0);
            let (nt, nb) = (q.y < sy * 0.2, q.y > sy * 0.8);
            let x = if l { 0.0 ..= sx / 2.0 } else if r { sx / 2.0 ..= sx } else { 0.0 ..= sx };
            let y = if (l || r) && nt { 0.0 ..= sy / 2.0 } else if (l || r) && nb { sy / 2.0 ..= sy } else { 0.0 ..= sy };
            self.wins.snap = (l || r || t && !b).then(|| Rect::from_x_y_ranges(x, y));
        }
        if d.drag_stopped() {
            self.wins.grab = None;
            if let Some(s) = self.wins.snap.take() {
                let o = &mut self.wins.all[i];
                if s.width() == sx { o.full = true; o.rect.min.y = o.rect.min.y.max(20.0); } else { o.back = Some(o.rect); o.rect = s; }
            }
        }
    }

    fn size_window(&mut self, ui: &mut Ui, ws: Rect, i: usize, r: Rect) {
        const E: f32 = 5.0;
        let min = self.wins.all[i].win.min();
        for (k, (l, t, rt, b)) in [(true, false, false, false), (false, true, false, false), (false, false, true, false), (false, false, false, true), (true, true, false, false), (false, true, true, false), (true, false, false, true), (false, false, true, true)].into_iter().enumerate() {
            let c = if k > 3 { 10.0 } else { E };
            let x = if l { r.left() - 2.0..=r.left() + c } else if rt { r.right() - c..=r.right() + 2.0 } else { r.left() + 10.0..=r.right() - 10.0 };
            let y = if t { r.top() - 2.0..=r.top() + c.min(4.0) } else if b { r.bottom() - c..=r.bottom() + 2.0 } else { r.top() + 10.0..=r.bottom() - 10.0 };
            let cur = match (l || rt, t || b) { (true, false) => CursorIcon::ResizeHorizontal, (false, true) => CursorIcon::ResizeVertical, _ if (l && t) || (rt && b) => CursorIcon::ResizeNwSe, _ => CursorIcon::ResizeNeSw };
            let d = ui.interact(Rect::from_x_y_ranges(x, y), ui.scope_id().with(("size", k)), Sense::drag()).on_hover_and_drag_cursor(cur);
            if d.dragged() && let Some(p) = ui.ctx().pointer_latest_pos() {
                let q = (p - ws.min).to_pos2();
                let o = &mut self.wins.all[i];
                o.back = None;
                if l { o.rect.min.x = q.x.min(o.rect.max.x - min.x).max(0.0); }
                if t { o.rect.min.y = q.y.min(o.rect.max.y - min.y).max(0.0); }
                if rt { o.rect.max.x = q.x.max(o.rect.min.x + min.x).min(ws.width()); }
                if b { o.rect.max.y = q.y.max(o.rect.min.y + min.y).min(ws.height()); }
            }
        }
    }

    fn title(&self, w: &Win) -> (String, String, Color32) {
        let (t, s) = (th(), self.doc.song());
        let x = |a: &str, b: &str, c| (a.to_string(), b.to_string(), c);
        match w {
            Win::Playlist => x("Playlist · Arrangement", "win:playlist", hex("#5BC0F8")), Win::Rack => (format!("Channel rack · {}", s.cur().name), "win:rack".into(), hex("#9BD36A")), Win::Mixer => x("Mixer", "win:mixer", t.amber),
            Win::Piano => (format!("Piano roll · {}", s.channel(&self.ch).map_or("", |c| c.name.as_str())), "win:piano".into(), t.accent), Win::Settings => x("Settings", "win:gear", hex("#8C9BFF")), Win::Recorder => x("Recorder", "mic", t.accent), Win::Agents => x("AI agents", "sparkle", t.pulse), Win::Copilot => x("AI Co-pilot", "win:copilot", t.accent), Win::Sounds => x("Sound library", "down", hex("#D9A066")), Win::Looper => x("Looper", "win:looper", hex("#35D46A")), Win::Voice => x("Voice Live", "win:voicelive", hex("#FF8A3D")), Win::Patterns => x("Patterns", "win:patterns", hex("#FF8A3D")), Win::Beats => x("Pattern templates", "grid", hex("#FF8A3D")), Win::Icons => x("Icon library", "files", t.pulse), Win::Support => x("Support Musi-Co", "heart", hex("#FF4D6D")), Win::About => x("About Musi-Co", "note", t.accent), Win::Export => x("Export", "export", t.accent), Win::Try => (self.try_name(), "piano".into(), t.accent), Win::Pads => x("Drum pad", "win:drumpad", t.pulse), Win::Keys => x("Shortcuts", "keyboard", t.muted),
            Win::Inst(id) => s.channel(id).map_or(x("", "note", t.muted), |c| { let u = musico_core::defs::instrument(c.synth.as_deref().unwrap_or("sampler")); (c.name.clone(), u.map_or("note", |u| &u.glyph).into(), hex(&c.color)) }),
            Win::Fx(id) => s.mixer.iter().enumerate().find_map(|(i, m)| m.fx.iter().find(|f| f.id == *id).map(|f| (format!("{} · {}", f.label(), if i == 0 { "Master".into() } else { format!("{i} {}", m.name) }), "knob".to_string(), t.accent))).unwrap_or(x("", "knob", t.muted)),
        }
    }
    fn view(&mut self, ui: &mut Ui, w: &Win, head: Rect, body: Rect) {
        match w {
            Win::Playlist => self.playlist_ui(ui, head, body), Win::Rack => self.rack_ui(ui, head, body), Win::Mixer => self.mixer_ui(ui, body), Win::Piano => self.piano_ui(ui, head, body),
            Win::Settings => self.settings_ui(ui, body), Win::Recorder => self.recorder_ui(ui, body), Win::Voice => self.voice_ui(ui, body), Win::Looper => self.looper_ui(ui, body), Win::Sounds => self.sounds_ui(ui, body), Win::Agents => self.agents_ui(ui, body), Win::Copilot => self.copilot_ui(ui, body), Win::Patterns => self.patterns_ui(ui, body), Win::Beats => self.beats_ui(ui, body), Win::Icons => self.icons_ui(ui, body), Win::Support => self.support_ui(ui, body), Win::About => self.about_ui(ui, body), Win::Export => self.export_ui(ui, body), Win::Try => self.try_ui(ui, body), Win::Pads => self.pads_ui(ui, head, body), Win::Keys => self.keys_ui(ui, body),
            Win::Inst(id) => self.inst_ui(ui, head, body, id), Win::Fx(id) => self.fx_ui(ui, head, body, id),
        }
    }
    /// Lays small buttons from the left in a window's header; returns the one pressed.
    pub fn head_btns(&self, ui: &mut Ui, x: &mut f32, r: Rect, names: &[(&str, bool)]) -> Option<usize> {
        let mut hit = None;
        for (i, (n, on)) in names.iter().enumerate() {
            // “icon|words”
            let (ic, n) = n.split_once('|').unwrap_or(("", n));
            let room = match (ic, n) { ("", _) => 0.0, (_, "") => 8.0, _ => 19.0 };
            let w = line(ui.painter(), n, ui_font(12.0), th().text, 200.0).size().x + 16.0 + room;
            if *x + w > r.right() { break; }
            let q = Rect::from_min_size(pos2(*x, r.top()), vec2(w.max(26.0), r.height()));
            if btn(ui, q, ("h", n, ic), "", *on).clicked() { hit = Some(i); }
            let c = if *on { th().ink } else { th().text };
            if !ic.is_empty() { icon(ui.painter(), pos2(if n.is_empty() { q.center().x } else { q.left() + 15.0 }, q.center().y), 13.0, ic, c); }
            put_in(ui.painter(), Rect::from_min_max(pos2(q.left() + 4.0 + room, q.top()), pos2(q.right() - 4.0, q.bottom())), Align::Center, n, ui_font(12.0), c);
            *x += w.max(26.0) + 5.0;
        }
        hit
    }
}

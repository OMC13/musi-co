//! The two rows at the top: menus, transport, clock, and the buttons that open windows.
use crate::app::{App, SNAPS};
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use crate::vst::Found;
use eframe::egui::*;
use musico_core::defs::defs;
use musico_core::engine::Cmd;

const ROW1: f32 = 52.0;
const ROW2: f32 = 42.0;
/// The width of each of the window's own buttons, and of the edge that sizes it.
const WB: f32 = 42.0;
const EDGE: f32 = 5.0;

/// Musi-Co draws its own title bar. Windows 11 still gives the window round corners and a shadow.
pub fn frame(cc: &eframe::CreationContext) {
    #[cfg(windows)]
    if let Ok(h) = raw_window_handle::HasWindowHandle::window_handle(cc) && let raw_window_handle::RawWindowHandle::Win32(w) = h.as_raw() {
        use windows_sys::Win32::Graphics::Dwm::*;
        let round = DWMWCP_ROUND;
        // SAFETY: the handle is this thread's own window, and both calls only read what they are pointed at
        unsafe {
            DwmSetWindowAttribute(w.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const round).cast(), size_of_val(&round) as u32);
            DwmExtendFrameIntoClientArea(w.hwnd.get() as _, &windows_sys::Win32::UI::Controls::MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
        }
    }
    #[cfg(not(windows))]
    let _ = cc;
}

impl App {
    /// Draws the bar and returns what is left below it.
    pub fn top(&mut self, ui: &mut Ui, all: Rect) -> Rect {
        let t = th();
        let r1 = Rect::from_min_size(all.min, vec2(all.width(), ROW1));
        let r2 = Rect::from_min_size(r1.left_bottom(), vec2(all.width(), ROW2));
        shade(ui.painter(), Rect::from_min_max(r1.min, r2.max), 0, t.top1, t.top2);
        ui.painter().hline(r1.x_range(), r1.bottom(), Stroke::new(1.0, alpha(t.line, 0.6)));
        ui.painter().hline(r2.x_range(), r2.bottom(), Stroke::new(1.0, t.line));
        let cy = r1.center().y;
        // what is free of buttons moves the window
        let bar = ui.interact(r1, Id::unique("titlebar"), Sense::click_and_drag());
        if bar.double_clicked() { self.maximize(); } else if bar.drag_started() { self.ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        let x = ui.interact(Rect::from_min_size(pos2(r1.left() + 6.0, cy - 15.0), vec2(104.0, 30.0)), Id::unique("logo"), Sense::click()).on_hover_text(if self.projects.open { "Back to the song" } else { "Project library" });
        if x.hovered() || self.projects.open { ui.painter().rect_filled(x.rect, 8, alpha(t.panel3, 0.8)); }
        logo(ui.painter(), Rect::from_min_size(pos2(r1.left() + 10.0, cy - 13.0), Vec2::splat(26.0)));
        if x.clicked() { if self.projects.open { self.projects.open = false; } else { self.library(); } }
        put(ui.painter(), pos2(r1.left() + 44.0, cy), Align2::LEFT_CENTER, "Musi-Co", bold(16.0), t.text);

        let compact = r1.width() < 1500.0;
        let mut m = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r1.left() + 114.0, cy - 13.0), pos2(r1.left() + 640.0, cy + 13.0))).layout(Layout::left_to_right(Align::Center)));
        self.menus(&mut m, compact);
        let menu_end = m.min_rect().right();
        let end = self.corner(ui, r1);

        // transport, in the middle when there is room
        let w = 420.0;
        let x0 = (r1.center().x - w * 0.5 - 20.0).min(end - w - 340.0).max(menu_end + 8.0);
        let tr = Rect::from_min_size(pos2(x0, r1.top() + 4.0), vec2(w, ROW1 - 8.0));
        sunken(ui.painter(), tr, 10);
        let song = self.doc.song().song_mode();
        for (i, (n, s)) in [("PAT", false), ("SONG", true)].into_iter().enumerate() {
            let r = Rect::from_min_size(tr.min + vec2(7.0, 5.0 + 18.0 * i as f32), vec2(42.0, 16.0));
            let x = ui.interact(r, ui.scope_id().with(("mode", i)), Sense::click()).on_hover_text("Play the pattern or the whole song (L)");
            if song == s { shade(ui.painter(), r, 3, mix(t.amber, Color32::WHITE, 0.2), t.amber); } else { raised(ui.painter(), r, 3, x.hovered()); }
            put_in(ui.painter(), r, Align::Center, n, bold(9.5), if song == s { t.ink } else { t.muted });
            if x.clicked() { self.set_mode(s); }
        }
        let playing = self.playing();
        for (i, (ic, hint)) in [("play", "Play (Space)"), ("stop", "Stop (Space)"), ("rec", "Record your voice, an instrument, or the notes you play")].into_iter().enumerate() {
            let c = pos2(tr.left() + 76.0 + 43.0 * i as f32, tr.center().y);
            let r = Rect::from_center_size(c, Vec2::splat(35.0));
            let x = ui.interact(r, ui.scope_id().with(("tr", i)), Sense::click()).on_hover_text(hint);
            let on = (i == 0 && playing) || (i == 2 && self.recording);
            if on { shade(ui.painter(), r, 17, t.accent2, t.accent); } else { shade(ui.painter(), r, 17, mix(t.raise1, t.text, if x.hovered() { 0.16 } else { 0.05 }), t.raise2); }
            ui.painter().circle_stroke(c, 17.5, Stroke::new(1.0, t.line));
            icon(ui.painter(), c, 15.0, ic, if on { t.ink } else if i == 2 { t.accent } else { t.text });
            if x.clicked() { match i { 0 => self.play(), 1 => if self.playing() { self.stop(); } else { self.send(Cmd::Panic); self.list.mark = 0.0; self.send(Cmd::Seek(0.0)); }, _ => self.record() } }
        }
        self.tempo(ui, Rect::from_min_size(tr.min + vec2(192.0, 4.0), vec2(96.0, 36.0)));
        let pos = self.pos();
        let sig = self.doc.song().sig;
        let beat = pos.rem_euclid(sig);
        let clock = Rect::from_min_size(tr.min + vec2(294.0, 4.0), vec2(120.0, 36.0));
        lcd(ui.painter(), clock, "B:S:T", &format!("{}:{:02}:{:02}", (pos / sig).floor() as i64 + 1, (beat * 4.0).floor() as i64 + 1, ((beat * 4.0).fract() * 24.0) as i64));

        // right of the transport, as much as fits
        let mut x = tr.right() + 10.0;
        let mut next = |w: f32| { let r = Rect::from_min_size(pos2(x, cy - 13.0), vec2(w, 26.0)); if r.right() > end { return None; } x += w + 5.0; Some(r) };
        if let Some(r) = next(32.0) && icon_btn(ui, r, "met", "metronome", self.metro, "Metronome").clicked() { self.metro ^= true; let m = self.metro; self.send(Cmd::Metronome(m)); }
        if let Some(r) = next(32.0) && icon_btn(ui, r, "typ", "keyboard", self.typing, "Play notes with the computer's keys (Ctrl+T)").clicked() { self.set_typing(!self.typing); }
        let mic_hint = match &self.mic { Some(m) => format!("Recorder. The microphone is on: {m}"), None => "Recorder. The microphone is off".into() };
        if let Some(r) = next(32.0) && icon_btn(ui, r, "mic", "win:mic", self.wins.is_open(&Win::Recorder), &mic_hint).clicked() { self.toggle(Win::Recorder); }
        if let Some(o) = next(70.0) {
            sunken(ui.painter(), o, 6);
            for (s, by, r) in [("−", -1, Rect::from_min_size(o.min, vec2(22.0, 26.0))), ("+", 1, Rect::from_min_size(o.right_top() - vec2(22.0, 0.0), vec2(22.0, 26.0)))] {
                let b = ui.interact(r, ui.scope_id().with(("oct", by)), Sense::click()).on_hover_text("Octave of the computer's keys (Alt+↑ ↓)");
                put(ui.painter(), r.center(), Align2::CENTER_CENTER, s, ui_font(13.0), if b.hovered() { t.text } else { t.muted });
                if b.clicked() { self.octave = (self.octave + by).clamp(0, 8); }
            }
            put(ui.painter(), o.center(), Align2::CENTER_CENTER, format!("C{}", self.octave + 1).as_str(), mono(11.5), t.accent);
        }
        let vol = f64::from(self.doc.song().mixer[0].vol_db);
        if let Some(r) = next(30.0) && let Some(v) = knob(ui, r.expand2(vec2(0.0, 2.0)), "master", vol, &Range::new(-48.0, 6.0, 0.0).unit("dB"), "Main volume", t.accent) { self.edit(|d| d.mixer[0].vol_db = v as f32); }
        let sc = Rect::from_min_max(pos2(x, r1.top() + 9.0), pos2((x + 96.0).min(end - 2.0), r1.bottom() - 9.0));
        let load = self.remote.as_ref().map_or(0.0, |r| r.shared.load());
        if sc.width() > 30.0 { self.scope(ui, sc); ui.interact(sc, ui.scope_id().with("scope"), Sense::hover()).on_hover_text(format!("What leaves the mixer. The sound engine uses {:.0}% of its time", load * 100.0)); }
        if end - sc.right() > 66.0 { put(ui.painter(), pos2(sc.right() + 10.0, cy), Align2::LEFT_CENTER, format!("CPU {:.0}%", load * 100.0).as_str(), mono(10.0), if load > 0.8 { t.accent } else { t.dim }); }

        // second row, laid out from the right
        let c2 = r2.center().y;
        let mut x = r2.right() - 12.0;
        let s = self.song();
        if r2.width() > 1150.0 && let Some(c) = s.channel(&self.ch) {
            let g = line(ui.painter(), &c.name, bold(12.0), t.text, 110.0);
            x -= g.size().x.max(60.0);
            ui.painter().circle_filled(pos2(x - 8.0, c2), 3.5, hex(&c.color));
            ui.painter().galley(pos2(x, c2 - g.size().y / 2.0), g, t.text);
            x -= 24.0;
        }
        x -= 118.0;
        let names = || SNAPS.iter().map(|s| s.0.to_string()).collect();
        if let Some(i) = pick(ui, Rect::from_min_size(pos2(x, c2 - 12.0), vec2(118.0, 24.0)), "snap", SNAPS[self.snap].0, names) { self.snap = i; }
        put(ui.painter(), pos2(x - 8.0, c2), Align2::RIGHT_CENTER, "Snap", ui_font(12.0), t.muted);
        x -= 52.0;
        for (w, ic, hint) in [(Some(Win::Copilot), "win:copilot", "AI Co-pilot: make music, help with the mix, master (F11)"), (Some(Win::Try), "win:library", "Plugin library (F8)"), (None, "win:browser", "Browser (Alt+F8)"), (Some(Win::Patterns), "win:patterns", "Patterns (Shift+F4)"), (Some(Win::Mixer), "win:mixer", "Mixer (F9)"), (Some(Win::Looper), "win:looper", "Looper: five loops for voice and beatbox (Shift+F2)"), (Some(Win::Voice), "win:voicelive", "Voice Live: beatbox and sing into instruments (Shift+F3)"), (Some(Win::Pads), "win:drumpad", "Drum pad (F3)"), (Some(Win::Piano), "win:piano", "Piano roll (F7)"), (Some(Win::Rack), "win:rack", "Channel rack (F6)"), (Some(Win::Playlist), "win:playlist", "Playlist (F5)")] {
            if ic == "win:patterns" { x -= 7.0; ui.painter().vline(x + 1.0, c2 - 9.0..=c2 + 9.0, Stroke::new(1.0, t.line2)); x -= 3.0; }
            x -= 42.0;
            let on = match &w { None => self.browser.open, Some(Win::Try) => self.shelf.open, Some(w) => self.wins.is_open(w) };
            if win_btn(ui, Rect::from_min_size(pos2(x, c2 - 16.0), vec2(38.0, 32.0)), ic, on).on_hover_text(hint).clicked() { match w { None => self.browser.open ^= true, Some(w) => self.toggle(w) } }
        }
        x -= 234.0;
        let pb = Rect::from_min_size(pos2(x, c2 - 15.0), vec2(226.0, 30.0));
        sunken(ui.painter(), pb, 8);
        let sq = |x: f32| Rect::from_min_size(pos2(x, c2 - 12.0), vec2(24.0, 24.0));
        for (ic, by, rr) in [("prev", -1, sq(pb.left() + 4.0)), ("next", 1, sq(pb.right() - 54.0))] {
            let b = ui.interact(rr, ui.scope_id().with(ic), Sense::click());
            icon(ui.painter(), rr.center(), 13.0, ic, if b.hovered() { t.text } else { t.muted });
            if b.clicked() { self.step_pattern(by); }
        }
        let b = ui.interact(sq(pb.right() - 28.0), ui.scope_id().with("addp"), Sense::click()).on_hover_text("New pattern (F4)");
        icon(ui.painter(), b.rect.center(), 13.0, "plus", if b.hovered() { t.text } else { t.muted });
        if b.clicked() { self.new_pattern(); }
        self.pattern_pick(ui, Rect::from_min_max(pos2(pb.left() + 30.0, c2 - 12.0), pos2(pb.right() - 58.0, c2 + 12.0)), "toppat");

        // the edges of Musi-Co's own window
        self.edges(ui, all);
        let info = Rect::from_min_max(pos2(r2.left() + 10.0, c2 - 13.0), pos2(x - 10.0, c2 + 13.0));
        if info.width() > 60.0 {
            sunken(ui.painter(), info, 6);
            let name = format!("{}{}", s.name, if self.doc.dirty() { " •" } else { "" });
            let g = line(ui.painter(), &name, bold(12.0), t.amber, info.width() * 0.5);
            let at = pos2(info.left() + 10.0, c2 - g.size().y / 2.0);
            let e = at.x + g.size().x + 12.0;
            ui.painter().galley(at, g, t.amber);
            self.hint_at = Some(Rect::from_min_max(pos2(e, info.top()), info.max - vec2(8.0, 0.0)));
            if ui.interact(info, ui.scope_id().with("song"), Sense::click()).on_hover_text("Double-click to rename the song").double_clicked() { self.rename_song(); }
        }
        Rect::from_min_max(r2.left_bottom() + vec2(0.0, 1.0), all.max)
    }
    /// Opens a window, or closes it when it is in front.
    pub fn toggle(&mut self, w: Win) {
        if w == Win::Try { if self.shelf.open { self.shelf.open = false; } else { self.open_shelf(); } return; }
        if self.wins.is_open(&w) && self.wins.top(&self.ctx).as_ref() == Some(&w) { return self.wins.close(&w); }
        match w { Win::Recorder => self.open_recorder(), Win::Voice => self.open_voice(), Win::Looper => self.open_looper(), Win::Sounds => self.open_sounds(), w => self.wins.open(&self.ctx.clone(), w) }
    }
    fn maximized(&self) -> bool { self.ctx.input(|i| i.viewport().maximized.unwrap_or(false)) }
    fn maximize(&self) { self.ctx.send_viewport_cmd(ViewportCommand::Maximized(!self.maximized())); }
    /// Updates, support, agents, settings and the window's own buttons. Returns where they begin.
    fn corner(&mut self, ui: &mut Ui, r1: Rect) -> f32 {
        let t = th();
        let cy = r1.center().y;
        let mut x = r1.right();
        let full = self.maximized();
        for (k, ic, hint) in [(0, "win:x", "Close"), (1, if full { "win:restore" } else { "win:max" }, if full { "Restore" } else { "Maximize" }), (2, "win:min", "Minimize")] {
            x -= WB;
            let r = Rect::from_min_size(pos2(x, r1.top()), vec2(WB, ROW1 - 1.0));
            let b = ui.interact(r, ui.scope_id().with(("own", k)), Sense::click());
            if b.hovered() { ui.painter().rect_filled(r, 0, if k == 0 { hex("#C42B1C") } else { alpha(t.text, 0.09) }); }
            icon(ui.painter(), r.center(), 14.0, ic, if b.hovered() { if k == 0 { Color32::WHITE } else { t.text } } else { t.muted });
            if b.on_hover_text(hint).clicked() { match k { 0 => self.ctx.send_viewport_cmd(ViewportCommand::Close), 1 => self.maximize(), _ => self.ctx.send_viewport_cmd(ViewportCommand::Minimized(true)) } }
        }
        x -= 8.0;
        let mut round = |ui: &mut Ui, k: &str, w: f32, on: bool| {
            x -= w;
            let r = Rect::from_min_size(pos2(x, cy - 16.0), vec2(w, 32.0));
            x -= 7.0;
            let b = ui.interact(r, ui.scope_id().with(("corner", k)), Sense::click());
            if on { glow(ui.painter(), r, 16, t.accent); }
            raised(ui.painter(), r, 16, b.hovered());
            if on { ui.painter().rect_stroke(r, 16, Stroke::new(1.5, t.accent), StrokeKind::Inside); }
            b
        };
        let b = round(ui, "set", 32.0, self.wins.is_open(&Win::Settings));
        icon(ui.painter(), b.rect.center(), 18.0, "win:gear", t.text);
        if b.on_hover_text("Settings (F10)").clicked() { self.toggle(Win::Settings); }
        let n = self.agents.busy();
        let b = round(ui, "mcp", 66.0, self.wins.is_open(&Win::Agents));
        let c = pos2(b.rect.left() + 16.0, cy);
        if n { ui.painter().circle_filled(c, 7.0, alpha(t.pulse, 0.25)); }
        ui.painter().circle_filled(c, 4.0, if n { t.pulse } else { t.dim });
        put(ui.painter(), pos2(c.x + 9.0, cy), Align2::LEFT_CENTER, "MCP", bold(11.5), if n { t.text } else { t.muted });
        if b.on_hover_text("Let AI agents (Claude, Cursor…) work on the song").clicked() { self.toggle(Win::Agents); }
        let b = round(ui, "heart", 32.0, self.wins.is_open(&Win::Support));
        icon(ui.painter(), b.rect.center(), if b.hovered() { 19.0 } else { 17.0 }, "win:heart", hex("#FF4D6D"));
        if b.on_hover_text("Support Musi-Co ♥").clicked() { self.toggle(Win::Support); }
        let new = self.update_waits().map(String::from);
        let b = round(ui, "bell", 32.0, false);
        icon(ui.painter(), b.rect.center(), 17.0, "win:bell", if new.is_some() { t.text } else { t.muted });
        if new.is_some() { let c = b.rect.center() + vec2(6.0, -7.0); ui.painter().circle_filled(c, 5.5, t.top1); ui.painter().circle_filled(c, 4.0, t.accent); }
        let b = b.on_hover_text(match &new { Some(v) => format!("Musi-Co {v} is ready"), None => "Updates".into() });
        if b.clicked() && new.is_none() { self.look_for_update(true); }
        Popup::from_toggle_button_response(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_width(330.0); ui.label(RichText::new("Updates").font(bold(14.0))); self.update_ui(ui); });
        x
    }
    /// The window has no frame of its own, so its edges are sized here.
    fn edges(&mut self, ui: &Ui, all: Rect) {
        if self.maximized() || self.ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) { return; }
        use viewport::ResizeDirection as D;
        self.ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("rim"))).rect_stroke(all, 0, Stroke::new(1.0, th().line2), StrokeKind::Inside);
        let _ = ui;
        for (k, (x, y, d, c)) in [(1, 0, D::North, CursorIcon::ResizeVertical), (1, 2, D::South, CursorIcon::ResizeVertical), (0, 1, D::West, CursorIcon::ResizeHorizontal), (2, 1, D::East, CursorIcon::ResizeHorizontal), (0, 0, D::NorthWest, CursorIcon::ResizeNwSe), (2, 2, D::SouthEast, CursorIcon::ResizeNwSe), (2, 0, D::NorthEast, CursorIcon::ResizeNeSw), (0, 2, D::SouthWest, CursorIcon::ResizeNeSw)].into_iter().enumerate() {
            let span = |i: i32, a: f32, b: f32| match i { 0 => (a, a + EDGE), 1 => (a + EDGE, b - EDGE), _ => (b - EDGE, b) };
            let ((l, r), (t, b)) = (span(x, all.left(), all.right()), span(y, all.top(), all.bottom()));
            let r = Rect::from_min_max(pos2(l, t), pos2(r, b));
            Area::new(Id::unique(("edge", k))).order(Order::Foreground).fixed_pos(r.min).constrain(false).movable(false).fade_in(false).default_size(r.size()).show(&self.ctx, |ui| {
                let e = ui.allocate_rect(r, Sense::drag()).on_hover_cursor(c);
                if e.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) { ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d)); }
            });
        }
    }
    /// The hint for what is under the pointer; drawn last, when it is known.
    pub fn show_hint(&mut self, ui: &Ui) {
        let Some(r) = self.hint_at else { return };
        let idle = "Space plays · F5 playlist · F6 channel rack · F7 piano roll · F9 mixer · F8 plugin library · F1 all shortcuts";
        put_in(ui.painter(), r, Align::Min, if self.hint.is_empty() { idle } else { &self.hint }, ui_font(12.0), th().muted);
    }

    pub fn pattern_pick(&mut self, ui: &mut Ui, r: Rect, id: &str) {
        let s = self.song();
        let p = s.cur();
        let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
        raised(ui.painter(), r, 5, resp.hovered());
        ui.painter().rect_filled(Rect::from_center_size(pos2(r.left() + 13.0, r.center().y), Vec2::splat(11.0)), 3, hex(&p.color));
        put_in(ui.painter(), Rect::from_min_max(r.min + vec2(24.0, 0.0), r.max - vec2(6.0, 0.0)), Align::Min, &p.name, ui_font(12.0), th().text);
        let mut go = None;
        Popup::menu(&resp).show(|ui| ScrollArea::vertical().max_height(400.0).show(ui, |ui| { ui.set_min_width(170.0); for p in &s.patterns { if ui.selectable_label(p.id == s.current_pattern, &p.name).clicked() { go = Some(p.id.clone()); } } }));
        if let Some(g) = go { self.go_pattern(&g); }
    }

    fn tempo(&mut self, ui: &mut Ui, r: Rect) {
        let bpm = self.doc.song().bpm;
        let resp = ui.interact(r, ui.scope_id().with("bpm"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical).on_hover_text("Drag or use the wheel (Shift: by 0.1). Double-click to type.");
        lcd(ui.painter(), r, "BPM", &format!("{bpm:.3}"));
        let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        let id = resp.id.with("acc");
        let mut acc = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(0.0);
        if resp.dragged() { acc -= f64::from(resp.drag_delta().y) * 0.35; } else if resp.hovered() { acc += f64::from(ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y))) * 0.02; }
        let n = acc.trunc();
        ui.data_mut(|d| d.insert_temp(id, acc - n));
        if n != 0.0 { let v = ((bpm + n * fine) * 1000.0).round() / 1000.0; self.edit(|d| d.bpm = v.clamp(20.0, 300.0)); }
        if resp.double_clicked() { self.ask = Some(crate::app::Ask::Name("Tempo (BPM)".into(), format!("{bpm}"), Box::new(|a, s| match s.parse::<f64>() { Ok(v) if v.is_finite() => a.edit(|d| d.bpm = v.clamp(20.0, 300.0)), _ => a.fail("The tempo has to be a number.") }))); }
    }

    fn scope(&mut self, ui: &Ui, r: Rect) {
        let t = th();
        let p = ui.painter();
        p.rect_filled(r, 5, t.meter);
        p.rect_stroke(r, 5, Stroke::new(1.0, t.line), StrokeKind::Outside);
        let Some(m) = &self.remote else { return };
        let v = m.shared.scope();
        // start at a rising zero crossing so the picture stands still
        let from = (1..v.len() / 2).find(|&i| v[i - 1] <= 0.0 && v[i] > 0.0).unwrap_or(0);
        let n = r.width() as usize;
        let pts = (0..n).map(|i| pos2(r.left() + i as f32, r.center().y - v[(from + i * 1000 / n).min(v.len() - 1)].clamp(-1.0, 1.0) * (r.height() * 0.46))).collect();
        p.line(pts, Stroke::new(1.3, t.accent));
    }

    fn menus(&mut self, ui: &mut Ui, compact: bool) {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        ui.spacing_mut().button_padding = vec2(7.0, 4.0);
        if compact { ui.menu_button(RichText::new("MENU").font(ui_font(11.5)).color(th().muted), |ui| { ui.set_min_width(130.0); self.menu_list(ui); }); } else { self.menu_list(ui); }
    }
    fn menu_list(&mut self, ui: &mut Ui) {
        let menu = |ui: &mut Ui, n: &str, f: &mut dyn FnMut(&mut Ui)| { ui.menu_button(RichText::new(n).font(ui_font(11.5)).color(th().muted), |ui| { ui.set_min_width(230.0); f(ui); }); };
        let it = |ui: &mut Ui, n: &str, k: &str| ui.add(Button::new(n).shortcut_text(k).frame(false).min_size(vec2(218.0, 0.0))).clicked();
        let ctx = self.ctx.clone();
        menu(ui, "FILE", &mut |ui| {
            if it(ui, "New project…", "Ctrl+N") { self.new_project(); }
            if it(ui, "Project library", "Ctrl+O") { self.library(); }
            if it(ui, "Open a .musico file…", "Ctrl+Shift+O") { self.open_file(); }
            ui.separator();
            if it(ui, "Save", "Ctrl+S") { self.save(); }
            if it(ui, "Save as a .musico file…", "Ctrl+Shift+S") { self.save_file(); }
            if it(ui, "Rename the song…", "") { self.rename_song(); }
            ui.menu_button("Auto-save", |ui| { let now = self.set.num("autosave").unwrap_or(0.0); for m in crate::settings::EVERY { if ui.selectable_label(now == m, crate::settings::every(m)).clicked() { self.set.set("autosave", m); } } });
            ui.separator();
            if it(ui, "Export WAV…", "Ctrl+R") { self.wins.open(&self.ctx.clone(), Win::Export); }
            if it(ui, "Master and export…", "Ctrl+Shift+R") { self.open_copilot(2); self.master_wav(); }
            if it(ui, "Add a sound file…", "") && let Some(f) = crate::app::ask_sound() { self.add_sound_file(&f, None); }
            ui.separator();
            if it(ui, "Open the song's folder", "") { let f = self.doc.folder.clone(); self.show_folder(&f); }
        });
        menu(ui, "EDIT", &mut |ui| {
            if it(ui, "Undo", "Ctrl+Z") { self.doc.undo(); }
            if it(ui, "Redo", "Ctrl+Y") { self.doc.redo(); }
            ui.separator();
            if it(ui, "Quantize notes", "Ctrl+Q") { self.quantize(); }
        });
        menu(ui, "ADD", &mut |ui| {
            ui.menu_button("Instrument", |ui| if let Some(k) = inst_menu(ui, &self.plugins(true)) { self.add_inst(&k, ""); });
            let n = if self.ins == 0 { "Effect on the master".to_string() } else { format!("Effect on mixer track {}", self.ins) };
            ui.menu_button(n, |ui| if let Some(k) = fx_menu(ui, &self.plugins(false)) { let i = self.ins; self.add_fx(i, &k); });
            if it(ui, "Pattern", "F4") { self.new_pattern(); }
            if it(ui, "Mixer track", "") { self.edit(|d| { let n = d.mixer.len(); d.mixer.push(musico_core::model::Insert::new(n)); }); }
            if it(ui, "Playlist track", "") { self.edit(|d| { d.add_track(); }); }
        });
        menu(ui, "PATTERNS", &mut |ui| {
            if it(ui, "New pattern", "F4") { self.new_pattern(); }
            if it(ui, "Pattern templates…", "") { self.wins.open(&ctx, Win::Beats); }
            ui.menu_button("From a template", |ui| {
                let mut g: Vec<&str> = vec![];
                for x in &defs().templates { if !g.contains(&x.genre.as_str()) { g.push(&x.genre); } }
                ScrollArea::vertical().max_height(460.0).show(ui, |ui| for g in g { ui.menu_button(g, |ui| for x in defs().templates.iter().filter(|x| x.genre == g) { if ui.button(format!("{} · {} BPM", x.name, x.bpm)).clicked() { self.template(x); } }); });
            });
            if it(ui, "Rename…", "F2") { self.rename_pattern(); }
            if it(ui, "Clone", "") { self.clone_pattern(); }
            ui.separator();
            if self.doc.song().patterns.len() > 1 && it(ui, "Delete this pattern", "") { let id = self.doc.song().current_pattern.clone(); self.delete_pattern(&id); }
            ui.separator();
            let s = self.song();
            ScrollArea::vertical().max_height(300.0).show(ui, |ui| for p in &s.patterns { if ui.selectable_label(p.id == s.current_pattern, &p.name).clicked() { self.go_pattern(&p.id); ui.close(); } });
        });
        menu(ui, "VIEW", &mut |ui| {
            for (n, k, w) in [("Playlist", "F5", Win::Playlist), ("Channel rack", "F6", Win::Rack), ("Piano roll", "F7", Win::Piano), ("Mixer", "F9", Win::Mixer), ("Drum pad", "F3", Win::Pads)] { if it(ui, n, k) { self.wins.open(&ctx, w); } }
            if it(ui, "Voice Live", "Shift+F3") { self.open_voice(); }
            if it(ui, "AI Co-pilot", "F11") { self.open_copilot(0); }
            if it(ui, "Looper", "Shift+F2") { self.open_looper(); }
            if it(ui, "Patterns", "Shift+F4") { self.wins.open(&ctx, Win::Patterns); }
            if it(ui, "Plugin library", "F8") { self.open_shelf(); }
            if it(ui, "Browser", "Alt+F8") { self.browser.open ^= true; }
            ui.separator();
            let mut snap = !self.set.flag("no_snap");
            if ui.checkbox(&mut snap, "Windows snap to edges").changed() { self.set.set("no_snap", !snap); }
            if it(ui, "Reset window layout", "") { self.arrange = true; }
            ui.menu_button("Colours", |ui| for (k, v) in &defs().themes { if ui.selectable_label(self.set.get("theme") == k, v["label"].as_str().unwrap_or(k)).clicked() { self.set.set("theme", k.as_str()); self.dress(); } });
        });
        menu(ui, "OPTIONS", &mut |ui| {
            for (n, k, p) in [("Settings…", "F10", "General"), ("Audio settings", "", "Audio"), ("MIDI and keyboard", "", "MIDI & keyboard"), ("Appearance and themes", "", "Appearance"), ("Plugins (VST3)", "", "Plugins (VST3)")] { if it(ui, n, k) { self.open_settings(p); } }
            if it(ui, "AI agents (MCP)", "") { self.open_agents(); }
            ui.separator();
            if it(ui, "Look for plugins again", "") { self.scan_plugins(); }
            ui.separator();
            if ui.checkbox(&mut self.metro, "Metronome").changed() { let m = self.metro; self.send(Cmd::Metronome(m)); }
            let mut on = self.typing;
            if ui.checkbox(&mut on, "The keyboard plays notes (Ctrl+T)").changed() { self.set_typing(on); }
        });
        menu(ui, "TOOLS", &mut |ui| {
            if it(ui, "Plugin library", "F8") { self.open_shelf(); }
            if it(ui, "Sound library", "Shift+F8") { self.open_sounds(); }
            if it(ui, "Record audio…", "") { self.open_recorder(); }
            if it(ui, "Voice Live", "Shift+F3") { self.open_voice(); }
            if it(ui, "Looper", "Shift+F2") { self.open_looper(); }
            if it(ui, "Drum pad", "F3") { self.wins.open(&ctx, Win::Pads); }
            if it(ui, "Pattern templates", "") { self.wins.open(&ctx, Win::Beats); }
            ui.separator();
            if it(ui, "Generate music (AI)", "F11") { self.open_copilot(0); }
            if it(ui, "Mix assistant", "Shift+F9") { self.open_copilot(1); }
            if it(ui, "Master", "") { self.open_copilot(2); }
            ui.separator();
            if it(ui, "Get free plugins", "") { self.open_settings("Plugins (VST3)"); }
            if it(ui, "Icon library", "") { self.wins.open(&ctx, Win::Icons); }
            if it(ui, "AI agents (MCP)", "") { self.open_agents(); }
        });
        menu(ui, "HELP", &mut |ui| {
            if it(ui, "Shortcuts", "F1") { self.wins.open(&ctx, Win::Keys); }
            if let Some(v) = self.update_waits().map(String::from) { if it(ui, &format!("Update to Musi-Co {v}…"), "") { self.open_settings("Updates"); } }
            else if it(ui, "Look for a newer version", "") { self.look_for_update(true); self.open_settings("Updates"); }
            if it(ui, "Musi-Co on GitHub", "") { ctx.open_url(OpenUrl::new_tab(crate::help::HOME)); }
            if it(ui, "Report a problem", "") { ctx.open_url(OpenUrl::new_tab(format!("{}/issues", crate::help::HOME))); }
            ui.separator();
            if it(ui, "Support Musi-Co ♥", "") { self.wins.open(&ctx, Win::Support); }
            if it(ui, "About Musi-Co", "") { self.wins.open(&ctx, Win::About); }
            ui.label(RichText::new(format!("Musi-Co {} (Rust)", musico_core::VERSION)).color(th().dim).size(11.0));
        });
    }
}

/// A button that opens a window: lit and underlined while it is open.
fn win_btn(ui: &mut Ui, r: Rect, ic: &str, on: bool) -> Response {
    let t = th();
    let x = ui.interact(r, ui.scope_id().with(("win", ic)), Sense::click());
    let p = ui.painter();
    let q = if x.hovered() && !x.is_pointer_button_down_on() { r.translate(vec2(0.0, -1.0)) } else { r };
    if on { glow(p, q, 8, t.accent); shade(p, q, 8, mix(t.raise1, Color32::WHITE, 0.15), t.raise2); } else { raised(p, q, 8, x.hovered()); }
    if on {
        p.rect_stroke(q, 8, Stroke::new(1.0, t.line), StrokeKind::Outside);
        // the line under it follows the round corners
        p.with_clip_rect(Rect::from_min_max(pos2(q.left(), q.bottom() - 4.0), q.max)).rect_stroke(q, 8, Stroke::new(2.0, t.accent), StrokeKind::Inside);
    }
    icon(p, q.center(), 20.0, ic, if on { t.accent2 } else if x.hovered() { t.text } else { t.muted });
    x
}

/// Plugins at the end of a menu.
fn plugin_items(ui: &mut Ui, plugins: &[Found], hit: &mut Option<String>) {
    if plugins.is_empty() { return; }
    ui.label(RichText::new("VST3 plugins").size(10.5).color(th().dim));
    for f in plugins { if ui.button(&f.name).on_hover_text(&f.vendor).clicked() { *hit = Some(f.key()); ui.close(); } }
}
pub fn inst_menu(ui: &mut Ui, plugins: &[Found]) -> Option<String> {
    let mut hit = None;
    ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
        for (k, u) in &defs().instruments { if ui.button(&u.label).on_hover_text(&u.about).clicked() { hit = Some(k.clone()); ui.close(); } }
        plugin_items(ui, plugins, &mut hit);
    });
    hit
}
/// The effects by group; the one chosen.
pub fn fx_menu(ui: &mut Ui, plugins: &[Found]) -> Option<String> {
    let mut hit = None;
    let mut groups: Vec<&str> = vec![];
    for (_, u) in &defs().effects { if !groups.contains(&u.group.as_str()) { groups.push(&u.group); } }
    ScrollArea::vertical().max_height(460.0).show(ui, |ui| { for g in groups {
        ui.label(RichText::new(g).size(10.5).color(th().dim));
        for (k, u) in defs().effects.iter().filter(|x| x.1.group == g) { if ui.button(&u.label).on_hover_text(&u.about).clicked() { hit = Some(k.clone()); ui.close(); } }
    } plugin_items(ui, plugins, &mut hit); });
    hit
}

pub fn lcd(p: &Painter, r: Rect, label: &str, v: &str) {
    let t = th();
    p.rect_filled(r, 6, t.meter);
    p.rect_stroke(r, 6, Stroke::new(1.0, t.line), StrokeKind::Outside);
    put(p, r.min + vec2(9.0, 4.0), Align2::LEFT_TOP, label, mono(8.0), t.dim);
    put_in(p, Rect::from_min_max(r.min + vec2(9.0, 13.0), r.max - vec2(4.0, 1.0)), Align::Min, v, mono(17.0), t.lcd);
}

//! The settings: pages at the left, each a list of rows.
use crate::app::{App, SNAPS};
use crate::audio::Pick;
use crate::look::*;
use crate::recorder::level;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::defs;
use std::sync::Arc;

/// How often a song is saved by itself, in minutes.
pub const EVERY: [f64; 5] = [0.0, 1.0, 2.0, 5.0, 10.0];
pub fn every(m: f64) -> String { if m == 0.0 { "Only when I save".into() } else if m == 1.0 { "Every minute".into() } else { format!("Every {m} minutes") } }

/// The pages, in groups; the last two open windows of their own.
const PANES: [&[(&str, &str)]; 4] = [
    &[("General", "set:general"), ("Appearance", "set:appearance"), ("Audio", "set:audio"), ("MIDI & keyboard", "set:midi"), ("Plugins (VST3)", "set:plugins")],
    &[("Updates", "set:updates"), ("Shortcuts", "set:keys"), ("About", "set:about")],
    &[("AI agents (MCP)", "set:plugins")],
    &[("Support Musi-Co", "win:heart")],
];
const ACCENTS: [&str; 10] = ["#FF5A3C", "#FF9F1C", "#E8B04B", "#9BD04A", "#2FD3B5", "#4FC3F7", "#8C9BFF", "#C98BFF", "#FF3CAC", "#E70013"];
const AUTO: &str = "Automatic";

/// A row: its name and what it is for at the left. Returns the place of its control.
fn row(ui: &mut Ui, name: &str, about: &str, h: f32) -> Rect {
    let t = th();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h.max(if about.is_empty() { 34.0 } else { 46.0 })), Sense::hover());
    let left = 216.0f32.min(r.width() * 0.45);
    let name_at = if about.is_empty() { r.center().y } else { r.center().y - 9.0 };
    put_in(ui.painter(), Rect::from_center_size(pos2(r.left() + left * 0.5 - 6.0, name_at), vec2(left - 12.0, 18.0)), Align::Min, name, bold(12.5), t.text);
    if !about.is_empty() { put_in(ui.painter(), Rect::from_center_size(pos2(r.left() + left * 0.5 - 6.0, r.center().y + 9.0), vec2(left - 12.0, 16.0)), Align::Min, about, ui_font(10.5), t.muted); }
    ui.painter().hline(r.x_range(), r.bottom() + 2.0, Stroke::new(1.0, alpha(t.line2, 0.7)));
    Rect::from_min_max(pos2(r.left() + left, r.top()), r.max)
}
fn mid(r: Rect, h: f32) -> Rect { Rect::from_center_size(r.center(), vec2(r.width(), h)) }
fn choose(ui: &mut Ui, name: &str, about: &str, now: &str, items: Vec<String>) -> Option<usize> { let r = row(ui, name, about, 0.0); pick(ui, mid(r, 28.0), name, now, || items) }
/// A switch that slides.
fn switch(ui: &mut Ui, name: &str, about: &str, on: bool) -> bool {
    let r = row(ui, name, about, 0.0);
    let t = th();
    let q = Rect::from_min_size(pos2(r.left(), r.center().y - 10.0), vec2(38.0, 20.0));
    let x = ui.interact(q.expand2(vec2(3.0, 4.0)), ui.scope_id().with(("switch", name)), Sense::click());
    let k = ui.ctx().animate_bool(x.id, on);
    if on { shade(ui.painter(), q, 10, t.accent2, t.accent); } else { sunken(ui.painter(), q, 10); }
    ui.painter().circle_filled(pos2(q.left() + 10.0 + 18.0 * k, q.center().y), 7.5, if on { t.ink } else { t.muted });
    put(ui.painter(), pos2(q.right() + 10.0, q.center().y), Align2::LEFT_CENTER, if on { "On" } else { "Off" }, ui_font(12.0), t.muted);
    x.clicked()
}
/// A slider with its value after it.
fn slide(ui: &mut Ui, r: Rect, id: &str, v: f64, rg: &Range) -> Option<f64> {
    let t = th();
    let bar = Rect::from_min_max(pos2(r.left() + 6.0, r.center().y - 3.0), pos2(r.right() - 72.0, r.center().y + 3.0));
    let x = ui.interact(bar.expand2(vec2(6.0, 9.0)), ui.scope_id().with(("slide", id)), Sense::click_and_drag());
    let mut new = None;
    if x.double_clicked() { new = Some(rg.def); } else if (x.dragged() || x.clicked()) && let Some(p) = x.interact_pointer_pos() { new = Some(rg.from01(f64::from((p.x - bar.left()) / bar.width()))); }
    let v = new.unwrap_or(v);
    let at = bar.left() + bar.width() * rg.to01(v) as f32;
    ui.painter().rect_filled(bar, 3, t.sink1);
    ui.painter().rect_filled(Rect::from_min_max(bar.min, pos2(at, bar.bottom())), 3, t.accent);
    ui.painter().circle_filled(pos2(at, bar.center().y), 7.5, t.accent);
    ui.painter().circle_filled(pos2(at, bar.center().y), 3.0, t.ink);
    put(ui.painter(), pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, &rg.show(v), mono(11.0), t.muted);
    new
}
/// Rows on a panel, with a title and a badge.
fn card(ui: &mut Ui, ic: &str, title: &str, badge: Option<(&str, Color32)>, f: impl FnOnce(&mut Ui)) {
    let t = th();
    Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(10).inner_margin(14.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        icon(ui.painter(), pos2(r.left() + 9.0, r.center().y), 18.0, ic, t.accent);
        put(ui.painter(), pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, title, head(14.0), t.text);
        if let Some((s, c)) = badge {
            let g = line(ui.painter(), s, bold(10.5), c, 330.0);
            let q = Rect::from_min_max(pos2(r.right() - g.size().x - 16.0, r.center().y - 9.0), pos2(r.right(), r.center().y + 9.0));
            ui.painter().rect_filled(q, 5, alpha(c, 0.16));
            ui.painter().galley(pos2(q.left() + 8.0, q.center().y - g.size().y / 2.0), g, c);
        }
        f(ui);
    });
    ui.add_space(4.0);
}

impl App {
    pub fn open_settings(&mut self, pane: &'static str) { self.pane = pane; self.wins.open(&self.ctx.clone(), Win::Settings); }
    pub fn settings_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let nav = Rect::from_min_size(body.min, vec2(186.0, body.height()));
        shade(ui.painter(), nav, CornerRadius { sw: 8, ..Default::default() }, t.bg2, t.bg);
        ui.painter().vline(nav.right(), nav.y_range(), Stroke::new(1.0, t.line));
        let mut y = nav.top() + 10.0;
        for (g, list) in PANES.iter().enumerate() {
            if g == 1 || g == 2 { ui.painter().hline(nav.left() + 14.0..=nav.right() - 14.0, y + 5.0, Stroke::new(1.0, t.line2)); y += 12.0; }
            for (name, ic) in *list {
                let r = Rect::from_min_size(pos2(nav.left() + 9.0, y), vec2(nav.width() - 18.0, 33.0));
                y += 35.0;
                let x = ui.interact(r, ui.scope_id().with(("pane", name)), Sense::click());
                let on = self.pane == *name;
                if on { raised(ui.painter(), r, 7, false); ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(3.0, r.height() - 8.0)), 1, t.accent); } else if x.hovered() { ui.painter().rect_filled(r, 7, alpha(t.panel3, 0.7)); }
                icon(ui.painter(), pos2(r.left() + 18.0, r.center().y), 16.0, ic, if *ic == "win:heart" { hex("#FF4D6D") } else if on { t.text } else { t.muted });
                put(ui.painter(), pos2(r.left() + 35.0, r.center().y), Align2::LEFT_CENTER, name, if on { bold(12.0) } else { ui_font(12.0) }, if on { t.text } else { t.muted });
                if x.clicked() { match g { 2 => self.open_agents(), 3 => self.wins.open(&self.ctx.clone(), Win::Support), _ => self.pane = name } }
            }
        }
        let rest = Rect::from_min_max(pos2(nav.right() + 1.0, body.top()), body.max);
        match self.pane { "Shortcuts" => return self.keys_ui(ui, rest), "About" => return self.about_ui(ui, rest), _ => {} }
        let mut c = ui.new_child(UiBuilder::new().max_rect(rest.shrink2(vec2(18.0, 12.0))).id_salt(self.pane));
        ScrollArea::vertical().id_salt(self.pane).auto_shrink(false).show(&mut c, |ui| {
            ui.set_max_width(ui.available_width() - 14.0);
            ui.spacing_mut().item_spacing.y = 7.0;
            match self.pane { "Appearance" => self.pane_look(ui), "Audio" => self.pane_audio(ui), "MIDI & keyboard" => self.pane_midi(ui), "Plugins (VST3)" => self.pane_plugins(ui), "Updates" => self.pane_updates(ui), _ => self.pane_general(ui) }
        });
    }

    fn pane_general(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("General").font(head(15.0)));
        if let Some(i) = choose(ui, "Auto-save", "Off: closing without saving asks first.", &every(self.set.num("autosave").unwrap_or(0.0)), EVERY.map(every).into()) { self.set.set("autosave", EVERY[i]); }
        if switch(ui, "Typing keyboard to piano", "Letters play notes (Ctrl+T).", self.typing) { self.set_typing(!self.typing); }
        if let Some(i) = choose(ui, "Keyboard octave", "The octave of the bottom row, Z to M.", &format!("C{}", self.octave + 1), (1..=9).map(|n| format!("C{n}")).collect()) { self.octave = i as i32; self.set.set("octave", i as f64); }
        if let Some(i) = choose(ui, "Default snap", "The grid of the playlist and piano roll.", SNAPS[self.snap].0, SNAPS.iter().map(|s| s.0.to_string()).collect()) { self.snap = i; self.set.set("snap", i as f64); }
        if switch(ui, "Metronome", "A click on every beat while playing.", self.metro) { self.metro ^= true; let m = self.metro; self.set.set("metronome", m); self.send(musico_core::engine::Cmd::Metronome(m)); }
        let snap = !self.set.flag("no_snap");
        if switch(ui, "Windows snap to edges", "Hold Alt while dragging to place freely.", snap) { self.set.set("no_snap", snap); }
        let look = !self.set.flag("no_update_check");
        if switch(ui, "Look for updates at start", "The bell at the top shows a new version.", look) { self.set.set("no_update_check", look); }
        let lib = !self.set.flag("library_hidden");
        if switch(ui, "Project library at start", "Off: the last song opens at once.", lib) { self.set.set("library_hidden", lib); }
        let r = row(ui, "Window layout", "Puts every window back.", 0.0);
        if btn(ui, Rect::from_min_size(mid(r, 28.0).min, vec2(130.0, 28.0)), "arrange", "Reset layout", false).clicked() { self.arrange = true; }
        let r = row(ui, "Song folder", "Your songs, recordings and exports.", 0.0);
        if btn(ui, Rect::from_min_size(mid(r, 28.0).min, vec2(130.0, 28.0)), "folder", "Open folder", false).clicked() { let f = self.doc.folder.clone(); self.show_folder(&f); }
    }

    fn pane_look(&mut self, ui: &mut Ui) {
        let t = th();
        ui.label(RichText::new("Theme").font(head(15.0)));
        let now = if self.set.get("theme").is_empty() { "musico" } else { self.set.get("theme") }.to_string();
        let cols = ((ui.available_width() + 10.0) / 160.0).floor().max(2.0) as usize;
        let w = (ui.available_width() + 10.0) / cols as f32 - 10.0;
        let all: Vec<_> = defs().themes.iter().collect();
        for list in all.chunks(cols) {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 106.0), Sense::hover());
            for (i, (k, v)) in list.iter().enumerate() {
                let q = Rect::from_min_size(pos2(r.left() + (w + 10.0) * i as f32, r.top()), vec2(w, 102.0));
                let x = ui.interact(q, ui.scope_id().with(("theme", k)), Sense::click());
                let (p, z) = (ui.painter(), theme_of(v));
                p.rect_filled(q, 10, t.sink1);
                let a = Rect::from_min_size(q.min + vec2(9.0, 9.0), vec2(w - 18.0, 64.0));
                p.rect_filled(a, 6, z.bg);
                shade(p, Rect::from_min_size(a.min, vec2(a.width(), 17.0)), CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, z.top1, z.top2);
                for (j, (c, w)) in [(z.accent, 16.0), (z.pulse, 16.0), (z.muted, 26.0)].into_iter().enumerate() { p.rect_filled(Rect::from_min_size(a.min + vec2(6.0 + 19.0 * j as f32, 6.0), vec2(w, 5.0)), 2, c); }
                let k3 = (a.width() - 20.0) / 3.0;
                for (j, (c, d)) in [(z.panel2, z.panel), (z.step1, z.step2), (z.step_on1, z.step_on2)].into_iter().enumerate() { shade(p, Rect::from_min_size(a.min + vec2(6.0 + (k3 + 4.0) * j as f32, 22.0), vec2(k3, 36.0)), 4, c, d); }
                put(p, pos2(q.left() + 11.0, q.bottom() - 15.0), Align2::LEFT_CENTER, v["label"].as_str().unwrap_or(k), bold(12.0), t.text);
                if **k == now { p.rect_stroke(q, 10, Stroke::new(2.0, t.accent), StrokeKind::Inside); } else if x.hovered() { p.rect_stroke(q, 10, Stroke::new(1.0, t.dim), StrokeKind::Inside); }
                if x.clicked() { self.set.set("theme", k.as_str()); self.dress(); }
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Accent colour").font(head(15.0)));
        let own = Color32::from_hex(self.set.get("accent")).ok();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            for c in std::iter::once(None).chain(ACCENTS.map(|c| Some(hex(c)))) {
                let (r, x) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                let p = ui.painter();
                match c { Some(c) => { p.circle_filled(r.center(), 11.5, c); } None => for k in 0..12 { let a = k as f32 / 12.0 * std::f32::consts::TAU; p.circle_filled(r.center() + vec2(a.cos(), a.sin()) * 6.5, 5.0, Color32::from(ecolor::Hsva::new(k as f32 / 12.0, 0.65, 0.95, 1.0))); } }
                if own == c || x.hovered() { p.circle_stroke(r.center(), 13.0, Stroke::new(2.0, if own == c { t.text } else { t.dim })); }
                if x.on_hover_text(if c.is_none() { "The theme's own accent" } else { "Use this colour" }).clicked() { self.set.set("accent", c.map_or(String::new(), |c| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))); self.dress(); }
            }
            let mut c = own.unwrap_or(t.accent);
            if ui.color_edit_button_srgba(&mut c).on_hover_text("Any other colour").changed() { self.set.set("accent", format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())); self.dress(); }
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Size and icons").font(head(15.0)));
        let zs = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
        let z = self.set.num("zoom").unwrap_or(1.0);
        if let Some(i) = choose(ui, "Size of everything", "Text, buttons and windows.", &format!("{:.0}%", z * 100.0), zs.iter().map(|z| format!("{:.0}%", z * 100.0)).collect()) { self.set.set("zoom", zs[i]); self.ctx.set_zoom_factor(zs[i] as f32); }
        let r = mid(row(ui, "Browser icons", "Each folder has its own icon and colour.", 0.0), 28.0);
        if btn(ui, Rect::from_min_size(r.min, vec2(150.0, 28.0)), "icons", "Open the icon library", false).clicked() { self.wins.open(&self.ctx.clone(), Win::Icons); }
        if btn(ui, Rect::from_min_size(r.min + vec2(158.0, 0.0), vec2(112.0, 28.0)), "noicons", "Reset all icons", false).clicked() { self.reset_icons(); }
    }

    fn pane_audio(&mut self, ui: &mut Ui) {
        let t = th();
        let mut w = self.want.clone();
        let list = |v: &[String]| std::iter::once(AUTO.to_string()).chain(v.iter().cloned()).collect::<Vec<_>>();
        let or = |s: &str| if s.is_empty() { AUTO.to_string() } else { s.to_string() };
        let ms = f64::from(self.buffer) * 2.0 / f64::from(self.sr) * 1000.0;
        let state = if self.opening { "Starting…".into() } else if self.buffer == 0 { "No sound card".into() } else { format!("{} Hz · {ms:.0} ms", self.sr) };
        card(ui, "lib:headphones", "Output", Some((&state, t.accent)), |ui| {
            let kinds = ["Windows audio (WASAPI)", "ASIO (low latency)"];
            if let Some(i) = choose(ui, "Driver", "How Musi-Co plays sound.", kinds[usize::from(w.asio)], kinds.map(String::from).into()) { w.asio = i == 1; w.out = self.set.get(if w.asio { "asio" } else { "out" }).into(); }
            let outs = if w.asio { &self.lists.asio } else { &self.lists.outs };
            if let Some(i) = choose(ui, if w.asio { "ASIO driver" } else { "Output device" }, if w.asio { "Your interface's own driver is the fastest." } else { "Speakers or headphones." }, &or(&w.out), list(outs)) { w.out = if i == 0 { String::new() } else { outs[i - 1].clone() }; }
            if w.asio && self.lists.asio.is_empty() { ui.label(RichText::new("Windows has no ASIO driver. Install the driver of your audio interface, then start Musi-Co again.").color(t.amber).size(12.0)); }
            let vol = f64::from(self.doc.song().mixer[0].vol_db);
            let r = row(ui, "Volume", "The master track.", 0.0);
            if let Some(v) = slide(ui, r, "vol", vol, &Range::new(-48.0, 6.0, 0.0).unit("dB")) { self.edit(|d| d.mixer[0].vol_db = v as f32); }
            let r = row(ui, "Output level", "Moves while Musi-Co plays.", 0.0);
            for c in 0..2 { level(ui.painter(), Rect::from_min_size(pos2(r.left(), r.center().y - 9.0 + 10.0 * c as f32), vec2(r.width(), 8.0)), self.levels[0][c], true); }
            let r = mid(row(ui, "Speaker test", "Three notes on each side.", 0.0), 28.0);
            for (i, (n, l, rr)) in [("Left", 1.0, 0.0), ("Both", 1.0, 1.0), ("Right", 0.0, 1.0)].into_iter().enumerate() { if btn(ui, Rect::from_min_size(r.min + vec2(76.0 * i as f32, 0.0), vec2(70.0, 28.0)), ("side", i), n, false).clicked() { self.hear(Arc::new(three_notes(l, rr))); } }
            let sizes = [0u32, 64, 128, 256, 512, 1024, 2048];
            let show = |n: u32| if n == 0 { AUTO.to_string() } else { format!("{n} samples ({:.1} ms)", n as f32 / self.sr * 1000.0) };
            if let Some(i) = choose(ui, "Buffer size", "Smaller is faster, but can crackle.", &show(w.buffer), sizes.iter().map(|n| show(*n)).collect()) { w.buffer = sizes[i]; }
            let rates = [0u32, 44100, 48000, 88200, 96000];
            let hz = |n: u32| if n == 0 { AUTO.to_string() } else { format!("{n} Hz") };
            if let Some(i) = choose(ui, "Sample rate", "Automatic suits nearly everyone.", &hz(w.rate), rates.iter().map(|n| hz(*n)).collect()) { w.rate = rates[i]; }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Restart the sound engine").clicked() { self.reopen(); }
                if ui.button("Copy the sound card's details").on_hover_text("Something doesn't work? Paste them into your message.").clicked() { let s = self.sound_report(); ui.ctx().copy_text(s); self.say("Copied"); }
            });
            if let Some(e) = &self.trouble { ui.label(RichText::new(e).color(t.amber).size(12.0)); }
        });
        let live = match &self.mic { Some(_) if w.asio => ("Live · ASIO", t.pulse), Some(_) => ("Live", t.pulse), None => ("Off", t.muted) };
        card(ui, "lib:mic", "Input (microphone)", Some(live), |ui| {
            if switch(ui, "Microphone", "Voice Live and the looper turn it on too.", w.mic_on) { w.mic_on ^= true; }
            if !w.asio && let Some(i) = choose(ui, "Device", "Your mic, headset or audio interface.", &or(&w.mic), list(&self.lists.mics)) { w.mic = if i == 0 { String::new() } else { self.lists.mics[i - 1].clone() }; }
            let picks = [(Pick::First, "Input 1 (mono)"), (Pick::Second, "Input 2 (mono)"), (Pick::Both, "Inputs 1 + 2 (stereo)")];
            if let Some(i) = choose(ui, "Input", "The socket your cable is in.", picks.iter().find(|p| p.0 == w.pick).map_or("", |p| p.1), picks.iter().map(|p| p.1.to_string()).collect()) { w.pick = picks[i].0; }
            let v = match w.pick { Pick::First => self.in_levels[0], Pick::Second => self.in_levels[1], Pick::Both => self.in_levels[0].max(self.in_levels[1]) };
            let r = row(ui, "Level", "Green and yellow are good, never red.", 0.0);
            level(ui.painter(), Rect::from_min_max(pos2(r.left(), r.center().y - 6.0), pos2(r.right() - 72.0, r.center().y + 6.0)), if self.mic.is_some() { v } else { 0.0 }, true);
            let db = 20.0 * v.max(1e-6).log10();
            put(ui.painter(), pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, &if self.mic.is_some() && db > -80.0 { format!("{db:.0} dB") } else { "—".into() }, mono(11.0), if v > 0.98 { t.accent } else { t.muted });
            let r = row(ui, "Input gain", "Makes the microphone louder or quieter.", 0.0);
            if let Some(v) = slide(ui, r, "gain", self.set.num("mic_gain").unwrap_or(0.0), &Range::new(-12.0, 36.0, 0.0).unit("dB")) { self.set.set("mic_gain", v); self.monitor(); }
            let hear = self.set.flag("monitor");
            if switch(ui, "Hear yourself", "Use headphones, or it will howl.", hear) { self.set.set("monitor", !hear); self.monitor(); }
            let r = mid(row(ui, "Mic check", "Records 3 seconds and plays them.", 0.0), 28.0);
            let left = self.mic_check.map(|t| (3.0 - t.elapsed().as_secs_f32()).max(0.0));
            let b = btn(ui, Rect::from_min_size(r.min, vec2(150.0, 28.0)), "check", &match left { Some(s) => format!("Recording… {s:.0}"), None => "Start mic check".into() }, left.is_some());
            if b.clicked() { if self.mic.is_some() { self.check_mic(); } else { self.fail("Turn the microphone on first."); } }
            ui.add_space(4.0);
            if ui.button("Open the recorder").on_hover_text("Goes through a recording step by step").clicked() { self.open_recorder(); }
        });
        card(ui, "set:audio", "All audio devices", None, |ui| {
            for (g, ic, list, used) in [("Windows · outputs", "lib:headphones", &self.lists.outs, (!w.asio).then_some(&w.out)), ("Windows · inputs", "lib:mic", &self.lists.mics, (!w.asio && w.mic_on).then_some(&w.mic)), ("ASIO drivers", "set:audio", &self.lists.asio, w.asio.then_some(&w.out))] {
                if list.is_empty() { continue; }
                ui.label(RichText::new(g).font(bold(11.0)).color(t.muted));
                for n in list {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                    let on = used == Some(n);
                    if on { ui.painter().rect_filled(r, 6, alpha(t.accent, 0.12)); }
                    icon(ui.painter(), pos2(r.left() + 13.0, r.center().y), 14.0, ic, if on { t.accent } else { t.muted });
                    put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 28.0, r.top()), r.max - vec2(60.0, 0.0)), Align::Min, n, ui_font(12.0), t.text);
                    if on { put(ui.painter(), pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, "In use", bold(10.5), t.accent); }
                }
            }
            if ui.button("Look again").clicked() { self.audio.list(); }
        });
        if w != self.want { self.want = w; self.reopen(); }
    }

    fn pane_midi(&mut self, ui: &mut Ui) {
        let t = th();
        ui.label(RichText::new("MIDI keyboards").font(head(15.0)));
        self.midi_ui(ui);
        ui.add_space(6.0);
        ui.label(RichText::new("Computer keyboard").font(head(15.0)));
        ui.label(RichText::new("Ctrl+T turns it on or off. − and + at the top change the octave.").size(12.0).color(t.muted));
        for (keys, about) in [("Z S X D C V G B H N J M", "C to B, the lower octave"), ("Q 2 W 3 E R 5 T 6 Y 7 U", "C to B, the upper octave"), ("I O", "The next notes")] {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            for (i, k) in keys.split(' ').enumerate() {
                let q = Rect::from_min_size(pos2(r.left() + 27.0 * i as f32, r.top() + 5.0), vec2(24.0, 24.0));
                raised(ui.painter(), q, 5, false);
                put(ui.painter(), q.center(), Align2::CENTER_CENTER, k, mono(11.0), t.text);
            }
            put(ui.painter(), pos2(r.left() + 340.0, r.center().y), Align2::LEFT_CENTER, about, ui_font(12.0), t.muted);
        }
    }

    fn pane_plugins(&mut self, ui: &mut Ui) {
        let t = th();
        let small = |ui: &mut Ui, s: &str, c: Color32| { ui.label(RichText::new(s).size(12.0).color(c)); };
        ui.label(RichText::new("Your plugins").font(head(15.0)));
        let (n, bad, running, now) = { let s = self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()); (s.list.len(), s.bad.clone(), s.running, s.now.clone()) };
        small(ui, &if running { if now.is_empty() { "Looking for plugins…".into() } else { now } } else { format!("{n} plugins found on this computer. They are in the browser, under Plugins.") }, t.pulse);
        let mut dirs = crate::app::folders(&self.set);
        let (had, mut look) = (dirs.len(), false);
        dirs.retain(|d| { let mut keep = true; ui.horizontal(|ui| { if ui.small_button("Remove").clicked() { keep = false; } small(ui, &d.display().to_string(), t.text); }); keep });
        ui.horizontal(|ui| {
            if ui.add_enabled(!running, Button::new("Look again")).clicked() { look = true; }
            if ui.add_enabled(!running, Button::new("Add a plugin folder…")).clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() { dirs.push(d); look = true; }
            if ui.button("Open Musi-Co's plugin folder").clicked() { let d = self.plugin_dir(); self.show_folder(&d); }
        });
        if look || dirs.len() != had { self.set.set("plugin_folders", dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>()); self.scan_plugins(); }
        if !bad.is_empty() { ui.collapsing(format!("{} could not be opened", bad.len()), |ui| for (p, e) in &bad { ui.label(RichText::new(p.file_name().unwrap_or_default().to_string_lossy()).size(12.0)); ui.label(RichText::new(e).color(t.amber).size(11.5)); }); }
        ui.add_space(6.0);
        ui.label(RichText::new("Free plugins").font(head(15.0)));
        small(ui, "One click downloads the plugin from its maker's own page and adds it to Musi-Co. Install others with their own installer, then press Look again.", t.muted);
        self.free_list(ui);
    }

    fn pane_updates(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Updates").font(head(15.0)));
        self.update_ui(ui);
        ui.add_space(6.0);
        let look = !self.set.flag("no_update_check");
        if switch(ui, "Look for updates at start", "The bell at the top shows a new version.", look) { self.set.set("no_update_check", look); }
    }
}

/// C, E and G, one after the other.
fn three_notes(l: f32, r: f32) -> musico_core::sample::Sample {
    let sr = 44100.0f32;
    let one = (0..(sr * 0.9) as usize).map(|i| { let s = i as f32 / sr; let k = (s / 0.25).floor().min(2.0); let x = s - k * 0.25; let f = [523.25, 659.26, 783.99][k as usize]; (x * f * std::f32::consts::TAU).sin() * (x * 200.0).min(1.0) * (-x * 7.0).exp() * 0.4 }).collect::<Vec<f32>>();
    musico_core::sample::Sample { l: one.iter().map(|x| x * l).collect(), r: Some(one.iter().map(|x| x * r).collect()), sr }
}

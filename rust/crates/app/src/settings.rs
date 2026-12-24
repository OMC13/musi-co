//! Settings, the list of songs, the drum pad and the shortcuts.
use crate::app::{App, Ask};
use crate::audio::Pick;
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::defs;

impl App {
    pub fn settings_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))));
        let mut w = self.want.clone();
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 9.0;
            let title = |ui: &mut Ui, s: &str| { ui.add_space(4.0); ui.label(RichText::new(s).font(bold(14.0))); };
            let row = |ui: &mut Ui, name: &str, now: &str, items: Vec<String>| -> Option<usize> {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 27.0), Sense::hover());
                put(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, name, ui_font(12.5), t.muted);
                pick(ui, Rect::from_min_max(pos2(r.left() + 170.0, r.top()), r.max), name, now, || items)
            };
            title(ui, "Sound");
            let kinds = ["Windows (WASAPI)", "ASIO"];
            if let Some(i) = row(ui, "Driver", kinds[usize::from(w.asio)], kinds.map(String::from).into()) { w.asio = i == 1; w.out = self.set.get(if w.asio { "asio" } else { "out" }).into(); }
            const AUTO: &str = "Automatic";
            let list = |v: &[String]| std::iter::once(AUTO.to_string()).chain(v.iter().cloned()).collect::<Vec<_>>();
            let or = |s: &str| if s.is_empty() { AUTO.to_string() } else { s.to_string() };
            let outs = if w.asio { &self.lists.asio } else { &self.lists.outs };
            if let Some(i) = row(ui, if w.asio { "ASIO driver" } else { "Speakers" }, &or(&w.out), list(outs)) { w.out = if i == 0 { String::new() } else { outs[i - 1].clone() }; }
            if w.asio && self.lists.asio.is_empty() { ui.label(RichText::new("Windows has no ASIO driver. Install the driver of your audio interface, then start Musi-Co again.").color(t.amber).size(12.0)); }
            let sizes = [0u32, 64, 128, 256, 512, 1024, 2048];
            let ms = |n: u32| if n == 0 { AUTO.to_string() } else { format!("{n} samples ({:.1} ms)", n as f32 / self.sr * 1000.0) };
            if let Some(i) = row(ui, "Buffer", &ms(w.buffer), sizes.iter().map(|n| ms(*n)).collect()) { w.buffer = sizes[i]; }
            let rates = [0u32, 44100, 48000, 88200, 96000];
            let hz = |n: u32| if n == 0 { AUTO.to_string() } else { format!("{n} Hz") };
            if let Some(i) = row(ui, "Sample rate", &hz(w.rate), rates.iter().map(|n| hz(*n)).collect()) { w.rate = rates[i]; }
            title(ui, "Microphone");
            if let Some(i) = row(ui, "Microphone", if w.mic_on { "On" } else { "Off" }, vec!["Off".into(), "On".into()]) { w.mic_on = i == 1; }
            if w.mic_on {
                if !w.asio && let Some(i) = row(ui, "Device", &or(&w.mic), list(&self.lists.mics)) { w.mic = if i == 0 { String::new() } else { self.lists.mics[i - 1].clone() }; }
                let picks = [(Pick::First, "Input 1"), (Pick::Second, "Input 2"), (Pick::Both, "Inputs 1 + 2 (stereo)")];
                if let Some(i) = row(ui, "Input", picks.iter().find(|p| p.0 == w.pick).map_or("", |p| p.1), picks.iter().map(|p| p.1.to_string()).collect()) { w.pick = picks[i].0; }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(170.0, 48.0), Sense::hover());
                    put(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, "Level", ui_font(12.5), t.muted);
                    let (k, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                    let g = self.set.num("mic_gain").unwrap_or(0.0);
                    if let Some(v) = knob(ui, k, "gain", g, &Range::new(-12.0, 36.0, 0.0).unit("dB"), "Microphone gain", t.accent) { self.set.set("mic_gain", v); self.monitor(); }
                    let (m, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 14.0), Sense::hover());
                    let v = self.remote.as_ref().map_or(0.0, |r| r.shared.take_input());
                    let id = ui.scope_id().with("lvl");
                    let lv = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0).max(0.0) * 0.9;
                    let lv = lv.max(v);
                    ui.data_mut(|d| d.insert_temp(id, lv));
                    ui.painter().rect_filled(m, 4, t.meter);
                    let x = ((20.0 * lv.max(1e-5).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
                    ui.painter().rect_filled(Rect::from_min_size(m.min, vec2(m.width() * x, m.height())), 4, if lv > 0.98 { t.accent } else { hex("#3DD47A") });
                });
                let mut hear = self.set.flag("monitor");
                if ui.checkbox(&mut hear, "Hear the microphone while playing (use headphones)").changed() { self.set.set("monitor", hear); self.monitor(); }
            }
            let state = format!("{} · {} Hz{}{}", self.device, self.sr, if self.buffer > 0 { format!(" · {} samples ({:.1} ms)", self.buffer, self.buffer as f32 / self.sr * 1000.0) } else { String::new() }, self.mic.as_ref().map(|m| format!(" · microphone: {m}")).unwrap_or_default());
            ui.label(RichText::new(state).color(t.pulse).size(12.0));
            if ui.button("Copy the sound card's details").on_hover_text("Something doesn't work? Paste them into your message.").clicked() { let s = self.sound_report(); ui.ctx().copy_text(s); self.say("Copied"); }
            if let Some(e) = &self.trouble { ui.label(RichText::new(e).color(t.amber).size(12.0)); }
            title(ui, "MIDI");
            self.midi_ui(ui);
            title(ui, "VST3 plugins");
            let (n, bad, running, now) = { let s = self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()); (s.list.len(), s.bad.clone(), s.running, s.now.clone()) };
            ui.label(RichText::new(if running { if now.is_empty() { "Looking for plugins…".into() } else { now } } else { format!("{n} plugins found on this computer") }).color(t.pulse).size(12.0));
            let mut dirs = crate::app::folders(&self.set);
            let (had, mut look) = (dirs.len(), false);
            dirs.retain(|d| { let mut keep = true; ui.horizontal(|ui| { if ui.small_button("Remove").clicked() { keep = false; } ui.label(RichText::new(d.display().to_string()).size(12.0)); }); keep });
            ui.horizontal(|ui| {
                if ui.add_enabled(!running, Button::new("Look again")).clicked() { look = true; }
                if ui.add_enabled(!running, Button::new("Add a folder…")).clicked() && let Some(d) = rfd::FileDialog::new().pick_folder() { dirs.push(d); look = true; }
            });
            if look || dirs.len() != had { self.set.set("plugin_folders", dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>()); self.scan_plugins(); }
            if !bad.is_empty() { ui.collapsing(format!("{} could not be opened", bad.len()), |ui| for (p, e) in &bad { ui.label(RichText::new(p.file_name().unwrap_or_default().to_string_lossy()).size(12.0)); ui.label(RichText::new(e).color(t.amber).size(11.5)); }); }
            title(ui, "Look");
            let now = self.set.get("theme").to_string();
            let names: Vec<(&String, String)> = defs().themes.iter().map(|(k, v)| (k, v["label"].as_str().unwrap_or(k).to_string())).collect();
            if let Some(i) = row(ui, "Colours", names.iter().find(|n| *n.0 == now).map_or(&names[0].1, |n| &n.1), names.iter().map(|n| n.1.clone()).collect()) { self.set.set("theme", names[i].0.as_str()); set_theme(&self.ctx, names[i].0); }
            let zs = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
            let z = self.set.num("zoom").unwrap_or(1.0);
            if let Some(i) = row(ui, "Size", &format!("{:.0}%", z * 100.0), zs.iter().map(|z| format!("{:.0}%", z * 100.0)).collect()) { self.set.set("zoom", zs[i]); self.ctx.set_zoom_factor(zs[i] as f32); }
            title(ui, "Updates");
            self.update_ui(ui);
        });
        if w != self.want { self.want = w; self.reopen(); }
    }

    pub fn songs_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(12.0, 10.0))));
        let list = std::mem::take(&mut self.songs);
        let mut act = None;
        c.horizontal(|ui| {
            if ui.button("New song").clicked() { self.new_song(); self.wins.close(&Win::Songs); }
            if ui.button("Open a .musico file…").clicked() { self.open_file(); }
        });
        c.add_space(6.0);
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, s) in list.iter().enumerate() {
                let (r, x) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 46.0), Sense::click());
                let here = s.folder == self.doc.folder;
                ui.painter().rect_filled(r, 7, if x.hovered() || here { t.panel3 } else { t.panel });
                ui.painter().rect_stroke(r, 7, Stroke::new(1.0, if here { t.accent } else { t.line }), StrokeKind::Inside);
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(14.0, 5.0), vec2(r.width() - 150.0, 20.0)), Align::Min, &s.name, bold(13.0), t.text);
                put(ui.painter(), r.min + vec2(14.0, 33.0), Align2::LEFT_CENTER, &format!("{} BPM · {} channels · {}", s.bpm, s.channels, ago(s.modified)), ui_font(11.0), t.muted);
                if s.old { put(ui.painter(), pos2(r.right() - 14.0, r.center().y), Align2::RIGHT_CENTER, "installed Musi-Co", ui_font(11.0), t.amber); }
                else if x.hovered() && !here {
                    let b = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), Vec2::splat(26.0));
                    if icon_btn(ui, b, ("del", i), "trash", false, "Move to the deleted songs").clicked() { act = Some((i, true)); }
                }
                if x.clicked() && !here { act = Some((i, false)); }
            }
            if list.is_empty() { ui.label("No songs yet."); }
        });
        if let Some((i, del)) = act {
            let s = list[i].clone();
            if del {
                self.ask = Some(Ask::Sure(format!("Delete “{}”?", s.name), "It goes to the “deleted” folder, where you can still find it.".into(), Box::new(move |a| {
                    let to = a.dirs.own.join("deleted");
                    let r = std::fs::create_dir_all(&to).and_then(|()| std::fs::rename(&s.folder, to.join(s.folder.file_name().unwrap_or_default())));
                    if let Err(e) = r { a.fail(e.to_string()); }
                    a.library();
                })));
            } else { self.wins.close(&Win::Songs); self.open_song(s); }
        }
        if self.songs.is_empty() { self.songs = list; }
    }

    pub fn pads_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let s = self.song();
        let chans: Vec<usize> = s.channels.iter().enumerate().filter(|(_, c)| c.kind == "sampler").map(|(i, _)| i).take(16).collect();
        let g = body.shrink(12.0);
        let (w, h) = (g.width() / 4.0, g.height() / 4.0);
        for k in 0..16 {
            // from the bottom left, as on a drum machine
            let r = Rect::from_min_size(pos2(g.left() + (k % 4) as f32 * w, g.bottom() - (k / 4 + 1) as f32 * h), vec2(w, h)).shrink(4.0);
            let Some(c) = chans.get(k).map(|i| &s.channels[*i]) else { sunken(ui.painter(), r, 8); continue };
            let x = ui.interact(r, ui.scope_id().with(k), Sense::click_and_drag());
            let color = hex(&c.color);
            let lv = self.ch_levels.get(chans[k]).copied().unwrap_or(0.0).min(1.0);
            shade(ui.painter(), r, 8, mix(t.raise1, color, 0.12 + lv * 0.8), mix(t.raise2, color, 0.08 + lv * 0.6));
            ui.painter().rect_stroke(r, 8, Stroke::new(1.0, mix(t.line, color, 0.4)), StrokeKind::Inside);
            put_in(ui.painter(), r.shrink(6.0), Align::Center, &c.name, bold(12.0), t.text);
            if x.contains_pointer() && ui.input(|i| i.pointer.primary_pressed()) { self.ch = c.id.clone(); self.key_on(c.root, 105.0); self.key_off(c.root); }
        }
        if chans.is_empty() { put_in(ui.painter(), g, Align::Center, "Add drum sounds to the channel rack to play them here.", ui_font(12.5), t.muted); }
    }

    pub fn keys_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(16.0, 10.0))));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| for (k, s) in [
            ("Space", "Play and stop"), ("L", "Pattern or song"), ("F5 · F6 · F7 · F9", "Playlist, channel rack, piano roll, mixer"), ("F8", "Browser"), ("Shift+F8", "Sound library"), ("Shift+F9", "Mix and master"), ("F3 · Shift+F3", "Drum pad, Voice Live"), ("Shift+F2", "Looper"), ("1 to 5 · Q to T", "In the looper: record and play, stop (Shift: clear)"), ("A to F · Z to V", "In the looper: voice effects, loop effects"), ("F11", "Make music with AI"), ("F10", "Settings"), ("F4 · F2", "New pattern, rename it"),
            ("Z to M, Q to O", "Play notes (Ctrl+T turns it on and off)"), ("Alt+↑ ↓", "Octave of those keys"), ("Ctrl+S · Ctrl+O · Ctrl+N", "Save, my songs, new song"), ("Ctrl+Shift+S · Ctrl+Shift+O", "Save or open a .musico file"), ("Ctrl+R", "Export WAV"),
            ("Ctrl+Z · Ctrl+Y", "Undo, redo"), ("Ctrl+A · Ctrl+C · Ctrl+V · Delete", "Select all, copy, paste, delete"), ("Ctrl+B", "Repeat what is selected right after itself"), ("Ctrl+Q", "Quantize notes"), ("Arrow keys", "Move the selected notes or clips (Shift: an octave)"),
            ("Ctrl+wheel · Shift+wheel", "Zoom, scroll sideways"), ("Ctrl+drag", "Select in a box"), ("Shift+drag", "Copy while moving"), ("Alt while dragging", "Ignore the grid"), ("Shift on a knob", "Finer; double-click puts it back"),
        ] {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 21.0), Sense::hover());
            put(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, k, bold(12.0), t.accent2);
            put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 205.0, r.top()), r.max), Align::Min, s, ui_font(12.5), t.text);
        });
    }
}

fn ago(t: std::time::SystemTime) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    let n = |v: u64, w: &str| format!("{v} {w}{} ago", if v == 1 { "" } else { "s" });
    match s { 0..60 => "just now".into(), 60..3600 => n(s / 60, "minute"), 3600..86400 => n(s / 3600, "hour"), _ => n(s / 86400, "day") }
}

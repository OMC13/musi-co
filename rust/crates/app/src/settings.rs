//! The settings.
use crate::app::App;
use crate::audio::Pick;
use crate::look::*;
use crate::widgets::*;
use eframe::egui::*;
use musico_core::defs::defs;

/// How often a song is saved by itself, in minutes.
pub const EVERY: [f64; 5] = [0.0, 1.0, 2.0, 5.0, 10.0];
pub fn every(m: f64) -> String { if m == 0.0 { "Only when I save".into() } else if m == 1.0 { "Every minute".into() } else { format!("Every {m} minutes") } }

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
            title(ui, "Saving");
            if let Some(i) = row(ui, "Save the song", &every(self.set.num("autosave").unwrap_or(0.0)), EVERY.map(every).into()) { self.set.set("autosave", EVERY[i]); }
            title(ui, "Updates");
            self.update_ui(ui);
        });
        if w != self.want { self.want = w; self.reopen(); }
    }
}

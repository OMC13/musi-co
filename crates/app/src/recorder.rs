//! The recorder: the microphone, its level, where the take goes, and the button. In that order, so nothing is missed.
use crate::app::{App, Ask};
use crate::audio::Pick;
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::model::Insert;

/// Below this a microphone gives nothing but its own hiss.
pub const QUIET: f32 = 0.003;

impl App {
    /// The record button of the transport.
    pub fn record(&mut self) {
        if self.recording { self.stop_recording(); }
        else if self.wins.is_open(&Win::Recorder) && self.mic.is_some() { self.record_voice(); }
        else if self.wins.is_open(&Win::Recorder) { self.open_recorder(); }
        else { self.ask = Some(Ask::Record); }
    }
    pub fn open_recorder(&mut self) {
        self.wins.open(&self.ctx.clone(), Win::Recorder);
        // not through the effects of the kick: a track of its own
        let s = self.song();
        let used = |i: usize| s.channels.iter().any(|c| c.kind != "audio" && c.insert == Some(i));
        if self.ins == 0 || used(self.ins) {
            let free = |i: &usize| !used(*i);
            if let Some(i) = (1..s.mixer.len()).filter(free).find(|i| s.mixer[*i].name == "Vocals").or_else(|| (1..s.mixer.len()).find(free)) { self.ins = i; }
        }
        if self.mic.is_none() { self.want.mic_on = true; self.reopen(); }
    }

    pub fn recorder_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 14.0))));
        let mut w = self.want.clone();
        let ready = self.mic.is_some();
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let width = ui.available_width() - 12.0;
            let step = |ui: &mut Ui, n: &str, s: &str| {
                let (r, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
                let c = pos2(r.left() + 11.0, r.center().y);
                ui.painter().circle_filled(c, 10.5, t.accent);
                put(ui.painter(), c, Align2::CENTER_CENTER, n, bold(12.0), t.ink);
                put(ui.painter(), pos2(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, s, bold(13.5), t.text);
            };
            let line = |ui: &mut Ui, h: f32| { let (r, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover()); Rect::from_min_max(pos2(r.left() + 32.0, r.top()), r.max) };

            step(ui, "1", "Microphone");
            let r = line(ui, 27.0);
            if w.asio {
                let s = match &self.mic { Some(m) => format!("Through ASIO: {m}"), None => "ASIO".into() };
                put_in(ui.painter(), r, Align::Min, &s, ui_font(12.5), t.text);
            } else {
                let all: Vec<String> = std::iter::once("The microphone Windows uses".to_string()).chain(self.lists.mics.iter().cloned()).collect();
                if let Some(i) = pick(ui, r, "mic", if w.mic.is_empty() { &all[0] } else { &w.mic }, || all.clone()) { w.mic = if i == 0 { String::new() } else { all[i].clone() }; w.mic_on = true; }
            }
            if !ready {
                let r = line(ui, 27.0);
                if self.opening { put_in(ui.painter(), r, Align::Min, "Starting the microphone…", ui_font(12.5), t.muted); }
                else if btn(ui, Rect::from_min_size(r.min, vec2(190.0, 26.0)), "on", "Turn the microphone on", true).clicked() { self.want.mic_on = true; w.mic_on = true; self.reopen(); }
                if !self.opening && let Some(e) = &self.trouble {
                    ui.horizontal_wrapped(|ui| { ui.add_space(32.0); ui.label(RichText::new(e).color(t.amber).size(12.0)); });
                    ui.horizontal_wrapped(|ui| { ui.add_space(32.0); ui.label(RichText::new("Check that Windows allows desktop apps to use the microphone: Settings › Privacy & security › Microphone.").color(t.muted).size(12.0)); });
                }
            }

            step(ui, "2", "Level: sing or play at full voice");
            for (i, name, p) in [(0usize, "Input 1", Pick::First), (1, "Input 2", Pick::Second)] {
                let r = line(ui, 24.0);
                let on = w.pick == p || w.pick == Pick::Both;
                if btn(ui, Rect::from_min_size(r.min, vec2(76.0, 23.0)), ("in", i), name, on).on_hover_text("Record this input").clicked() { w.pick = p; }
                let v = self.in_levels[i];
                let m = Rect::from_min_max(pos2(r.left() + 86.0, r.top() + 5.0), pos2(r.right() - 62.0, r.top() + 19.0));
                level(ui.painter(), m, if ready { v } else { 0.0 }, on);
                let db = 20.0 * v.max(1e-6).log10();
                put(ui.painter(), pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, &if ready && db > -80.0 { format!("{db:.0} dB") } else { "—".into() }, mono(11.0), if v > 0.98 { t.accent } else { t.muted });
            }
            let r = line(ui, 24.0);
            if btn(ui, Rect::from_min_size(r.min, vec2(162.0, 23.0)), "both", "Both, in stereo", w.pick == Pick::Both).clicked() { w.pick = Pick::Both; }
            // the usual reason for an empty take: the cable is in the other input
            let (mine, other) = match w.pick { Pick::First => (0, 1), Pick::Second => (1, 0), Pick::Both => (0, 0) };
            if ready && mine != other && self.in_peaks[mine] < QUIET && self.in_peaks[other] > QUIET * 4.0 {
                let r = line(ui, 27.0);
                put_in(ui.painter(), Rect::from_min_max(r.min, r.max - vec2(110.0, 0.0)), Align::Min, &format!("The sound comes from input {}.", other + 1), bold(12.5), t.amber);
                if btn(ui, Rect::from_min_size(pos2(r.right() - 104.0, r.top()), vec2(104.0, 25.0)), "swap", &format!("Use input {}", other + 1), true).clicked() { w.pick = if other == 1 { Pick::Second } else { Pick::First }; }
            }
            let r = line(ui, 48.0);
            let g = self.set.num("mic_gain").unwrap_or(0.0);
            put(ui.painter(), pos2(r.left(), r.center().y), Align2::LEFT_CENTER, "Gain", ui_font(12.5), t.muted);
            if let Some(v) = knob(ui, Rect::from_min_size(r.min + vec2(40.0, 2.0), Vec2::splat(44.0)), "gain", g, &Range::new(-12.0, 36.0, 0.0).unit("dB"), "Microphone gain", t.accent) { self.set.set("mic_gain", v); self.monitor(); }
            let mut hear = self.set.flag("monitor");
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 104.0, r.top() + 12.0), r.max)));
            if u.checkbox(&mut hear, "Hear myself").on_hover_text("Use headphones: with loudspeakers it whistles.").changed() { self.set.set("monitor", hear); self.monitor(); }
            let mut vol = self.set.num("monitor_vol").unwrap_or(1.0) * 100.0;
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 214.0, r.top() + 12.0), r.max)));
            u.spacing_mut().slider_width = 90.0;
            if u.add_enabled(hear, Slider::new(&mut vol, 0.0..=150.0).suffix("%").fixed_decimals(0)).on_hover_text("How loud you hear yourself. It does not change what is recorded.").changed() { self.set.set("monitor_vol", vol / 100.0); self.monitor(); }

            let r = line(ui, 28.0);
            let left = self.mic_check.map(|t| (3.0 - t.elapsed().as_secs_f32()).max(0.0));
            if btn(ui, Rect::from_min_size(r.min, vec2(162.0, 26.0)), "check", &match left { Some(s) => format!("Recording… {s:.0}"), None => "Mic check (3 s)".into() }, left.is_some()).clicked() { if ready { self.check_mic(); } else { self.fail("Turn the microphone on first."); } }
            put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 174.0, r.top()), r.max), Align::Min, "Records three seconds and plays them", ui_font(11.5), t.muted);

            step(ui, "3", "Mixer track of the take");
            let r = line(ui, 27.0);
            let s = self.song();
            let names: Vec<String> = std::iter::once("New track “Vocals”".to_string()).chain(s.mixer.iter().enumerate().skip(1).map(|(i, m)| format!("{i} · {}", m.name))).collect();
            if let Some(i) = pick(ui, r, "to", names.get(self.ins.max(1)).map_or("", |s| s.as_str()), || names.clone()) {
                self.ins = if i > 0 { i } else {
                    self.edit(|d| {
                        let used: Vec<usize> = d.channels.iter().filter_map(|c| c.insert).collect();
                        let k = (1..d.mixer.len()).find(|i| !used.contains(i) && d.mixer[*i].fx.is_empty()).unwrap_or_else(|| { let n = d.mixer.len(); d.mixer.push(Insert::new(n)); n });
                        d.mixer[k].name = "Vocals".into();
                        k
                    })
                };
                self.monitor();
            }

            step(ui, "4", "Record");
            let r = line(ui, 46.0);
            let b = Rect::from_min_size(r.min, vec2(r.width(), 42.0));
            let x = ui.interact(b, ui.scope_id().with("rec"), if ready { Sense::click() } else { Sense::hover() });
            if ready { glow(ui.painter(), b, 21, t.accent); shade(ui.painter(), b, 21, if x.hovered() { mix(t.accent2, Color32::WHITE, 0.15) } else { t.accent2 }, t.accent); } else { raised(ui.painter(), b, 21, false); }
            let ink = if ready { Color32::WHITE } else { t.dim };
            let name = match self.rec_since.filter(|_| self.recording) { Some(at) => { let s = at.elapsed().as_secs(); format!("Stop   {}:{:02}", s / 60, s % 60) } None => "Record".into() };
            let g = put(ui.painter(), b.center() + vec2(12.0, 0.0), Align2::CENTER_CENTER, &name, head(15.0), ink);
            icon(ui.painter(), pos2(g.left() - 16.0, b.center().y), 16.0, if self.recording { "stop" } else { "rec" }, ink);
            if x.clicked() { if self.recording { self.stop_recording(); } else { self.record_voice(); } }
            let r = line(ui, 18.0);
            put_in(ui.painter(), r, Align::Min, "The song plays from the marker while you record. Space stops.", ui_font(11.5), t.muted);
        });
        if w != self.want && !self.recording { self.want = w; self.reopen(); }
    }

    /// Everything about the sound card in a few lines, to send when something is wrong.
    pub fn sound_report(&self) -> String {
        let w = &self.want;
        format!("Musi-Co {}\ndriver: {} · chosen output: {:?} · microphone: {} {:?} {:?} · asked for {} Hz, {} samples\nrunning: {} · {} Hz · {} samples · microphone {:?}\ntrouble: {:?}\nloudest so far: input 1 {:.4}, input 2 {:.4}\noutputs: {:?}\nmicrophones: {:?}\nASIO drivers: {:?}\n",
            musico_core::VERSION, if w.asio { "ASIO" } else { "WASAPI" }, w.out, if w.mic_on { "on" } else { "off" }, w.mic, w.pick, w.rate, w.buffer, self.device, self.sr, self.buffer, self.mic, self.trouble, self.in_peaks[0], self.in_peaks[1], self.lists.outs, self.lists.mics, self.lists.asio)
    }
}

/// A level lying down: green, amber, red.
pub fn level(p: &Painter, r: Rect, v: f32, on: bool) {
    let t = th();
    p.rect_filled(r, 4, t.meter);
    let x = ((20.0 * v.max(1e-5).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
    for (a, b, c) in [(0.0, 0.7, hex("#3DD47A")), (0.7, 0.92, t.amber), (0.92, 1.0, hex("#FF3B30"))] {
        if x > a { p.rect_filled(Rect::from_min_max(pos2(r.left() + r.width() * a, r.top()), pos2(r.left() + r.width() * x.min(b), r.bottom())), 2, if on { c } else { alpha(c, 0.35) }); }
    }
}

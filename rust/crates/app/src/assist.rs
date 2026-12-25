//! The mix assistant and mastering.
use crate::app::App;
use crate::look::*;
use crate::mcp::Reply;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::mix::{self, Report};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// How an export is finished.
#[derive(Clone)]
pub struct Finish { pub lufs: f64, pub like: Option<PathBuf> }
pub struct Assist { job: Option<(mpsc::Receiver<Option<Report>>, Arc<AtomicU32>)>, pub report: Option<Report>, lufs: f64, like: Option<PathBuf>, pub made: Option<(PathBuf, mix::Mastered)>, /** the last file that was exported */ pub last: Option<PathBuf>, /** kept here, so that the audio thread is never the one to throw a whole song away */ heard: Vec<Arc<musico_core::sample::Sample>> }
impl Default for Assist { fn default() -> Assist { Assist { job: None, report: None, lufs: -14.0, like: None, made: None, last: None, heard: vec![] } } }
impl Assist { pub fn keep(&mut self, s: Arc<musico_core::sample::Sample>) { self.heard.push(s); if self.heard.len() > 3 { self.heard.remove(0); } } }
pub fn told(r: &Report) -> Value {
    json!({"mix_lufs": r.lufs, "mix_peak_db": r.peak_db, "tracks": r.tracks.iter().map(|t| json!({"track": t.0, "name": t.1, "lufs": t.2, "peak_db": t.3, "voice": t.4})).collect::<Vec<_>>(), "suggestions": r.advice.iter().map(|a| json!({"id": a.id, "title": a.title, "why": a.why})).collect::<Vec<_>>()})
}

impl App {
    pub fn open_copilot(&mut self, tab: usize) { self.copilot = tab; self.wins.open(&self.ctx.clone(), Win::Copilot); }
    /// Three pages: make music, help with the mix, and the master.
    pub fn copilot_ui(&mut self, ui: &mut Ui, body: Rect) {
        let r = Rect::from_min_size(body.min + vec2(12.0, 10.0), vec2(body.width() - 24.0, 34.0));
        if let Some(i) = tabs(ui, r, "copilot", &["Generate", "Mix", "Master"], self.copilot) { self.copilot = i; }
        let rest = Rect::from_min_max(pos2(body.left(), r.bottom() + 2.0), body.max);
        match self.copilot { 0 => self.cloud_ui(ui, rest), 1 => self.mix_ui(ui, rest), _ => self.master_ui(ui, rest) }
    }
    pub fn analyze(&mut self, tell: Option<Reply>) {
        if self.assist.job.is_some() { if let Some(t) = tell { let _ = t.send(Err("The mix is being listened to already.".into())); } return; }
        let mut s = (*self.song()).clone();
        if !s.playlist.clips.is_empty() { s.mode = "song".into(); }
        self.bank.retry();
        let mut plugs = self.vst.for_export(&s, &self.doc.folder, 48000.0);
        let (tx, rx) = mpsc::channel();
        let part = Arc::new(AtomicU32::new(0));
        let (bank, ctx, p) = (self.bank.clone(), self.ctx.clone(), part.clone());
        std::thread::spawn(move || {
            let (table, _) = plugs.ready();
            let r = mix::analyze(&s, &bank, table, 48000.0, |x| { p.store((x * 1000.0) as u32, Ordering::Relaxed); ctx.request_repaint(); true });
            if let Some(t) = tell { let _ = t.send(r.as_ref().map(told).ok_or_else(|| "stopped".into())); }
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.assist.job = Some((rx, part));
    }
    pub fn assist_frame(&mut self) {
        match self.assist.job.as_ref().map(|j| j.0.try_recv()) {
            Some(Ok(r)) => { self.assist.job = None; self.assist.report = r; }
            Some(Err(mpsc::TryRecvError::Disconnected)) => { self.assist.job = None; self.fail("The mix could not be listened to."); }
            _ => {}
        }
    }
    /// Does what was advised: these, or all of it. Returns what was done.
    pub fn follow_advice(&mut self, ids: Option<&[String]>) -> Vec<String> {
        let Some(r) = &mut self.assist.report else { return vec![] };
        let (now, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut r.advice).into_iter().partition(|a| ids.is_none_or(|v| v.contains(&a.id)));
        r.advice = rest;
        if !now.is_empty() { self.edit(|d| for a in &now { mix::apply(d, &a.acts); }); }
        now.into_iter().map(|a| a.title).collect()
    }
    pub fn master_wav(&mut self) {
        if self.export.is_some() { return; }
        let Some(f) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_directory(self.doc.folder.join("exports")).set_file_name(format!("{} (master).wav", self.song().name)).save_file() else { return };
        let how = Finish { lufs: self.assist.lufs, like: self.assist.like.clone() };
        self.export_to(f, None, Some(how));
    }

    /// Two ways out: the mix as it is, or mastered; and the file that came out.
    pub fn export_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let s = self.song();
        let r = body.shrink2(vec2(16.0, 14.0));
        let whole = !s.playlist.clips.is_empty();
        let secs = if whole { s.playlist.clips.iter().map(|c| c.start + c.len).fold(0.0, f64::max) } else { s.pattern_beats(s.cur()) } * 60.0 / s.bpm;
        put_in(ui.painter(), Rect::from_min_size(r.min, vec2(r.width(), 20.0)), Align::Min, &format!("{} · about {}:{:02}", if whole { "The whole song in the playlist".into() } else { format!("The pattern “{}”: the playlist is empty", s.cur().name) }, secs as u64 / 60, secs as u64 % 60), ui_font(12.5), t.muted);
        let lufs = self.assist.lufs;
        let like = self.assist.like.as_ref().and_then(|p| p.file_name()).map(|n| format!(" It takes on the tone of {}.", n.to_string_lossy()));
        let free = self.export.is_none();
        for (i, (ic, name, about, go)) in [("lib:wave", "WAV mix".to_string(), "Exactly as you hear it. For more work in another program.".to_string(), "Export…"), ("win:copilot", format!("Mastered WAV ({lufs:.0} LUFS)"), format!("Loud and ready for streaming.{} Its loudness and a reference song are in the AI Co-pilot, under Master.", like.unwrap_or_default()), "Master and export…")].into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2(0.0, 30.0 + 98.0 * i as f32), vec2(r.width(), 88.0));
            shade(ui.painter(), q, 10, t.panel3, t.panel);
            ui.painter().rect_stroke(q, 10, Stroke::new(1.0, t.line), StrokeKind::Inside);
            let b = Rect::from_center_size(pos2(q.left() + 38.0, q.center().y), Vec2::splat(46.0));
            shade(ui.painter(), b, 10, alpha(t.accent, 0.3), alpha(t.accent, 0.1));
            icon(ui.painter(), b.center(), 24.0, ic, t.accent2);
            let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(b.right() + 14.0, q.top() + 13.0), pos2(q.right() - 168.0, q.bottom()))));
            u.spacing_mut().item_spacing.y = 3.0;
            u.label(RichText::new(name).font(bold(14.0)));
            u.label(RichText::new(about).size(11.5).color(t.muted));
            if btn(ui, Rect::from_min_size(pos2(q.right() - 158.0, q.center().y - 16.0), vec2(146.0, 32.0)), ("exp", i), go, i == 1 && free).clicked() && free { if i == 0 { self.export_wav(); } else { self.master_wav(); } }
        }
        let q = Rect::from_min_max(pos2(r.left(), r.top() + 232.0), r.max);
        let Some(f) = self.assist.last.clone() else { put_in(ui.painter(), Rect::from_min_size(q.min, vec2(q.width(), 20.0)), Align::Min, "The file goes where you choose; the song's own “exports” folder is offered first.", ui_font(11.5), t.dim); return };
        ui.painter().rect(q, 10, alpha(t.pulse, 0.07), Stroke::new(1.0, alpha(t.pulse, 0.4)), StrokeKind::Inside);
        put_in(ui.painter(), Rect::from_min_size(q.min + vec2(14.0, 9.0), vec2(q.width() - 28.0, 20.0)), Align::Min, &f.file_name().unwrap_or_default().to_string_lossy(), bold(13.0), t.text);
        let made = self.assist.made.as_ref().filter(|m| m.0 == f).map(|(_, m)| format!("From {:.1} to {:.1} LUFS, peak {:.1} dB", m.before, m.after, m.peak_db));
        put_in(ui.painter(), Rect::from_min_size(q.min + vec2(14.0, 28.0), vec2(q.width() - 28.0, 16.0)), Align::Min, &made.unwrap_or_else(|| f.parent().map_or(String::new(), |p| p.display().to_string())), ui_font(11.5), t.muted);
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(q.min + vec2(14.0, 50.0), q.max)).layout(Layout::left_to_right(Align::Min)));
        if u.button("Listen").clicked() { match musico_core::sample::decode(&f) { Ok(s) => self.hear(Arc::new(s)), Err(e) => self.fail(e) } }
        if u.button("Stop").clicked() { self.send(musico_core::engine::Cmd::Preview(None)); }
        if cfg!(windows) && u.button("Show the file").clicked() { let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", f.display())).spawn(); }
    }
    fn mix_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let w = ui.available_width() - 12.0;
            let note = |ui: &mut Ui, s: &str| { ui.label(RichText::new(s).size(12.0).color(t.muted)); };
            ui.label(RichText::new("Mix").font(bold(15.0)));
            note(ui, "Musi-Co listens to every mixer track of the song and says what could be better. A track whose name says vocal or voice is taken as the singer.");
            let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
            if let Some((_, p)) = &self.assist.job {
                put(ui.painter(), r.left_center(), Align2::LEFT_CENTER, "Listening…", ui_font(12.5), t.pulse);
                let b = Rect::from_min_max(pos2(r.left() + 90.0, r.center().y - 4.0), pos2(r.right(), r.center().y + 4.0));
                ui.painter().rect_filled(b, 4, t.sink1);
                ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(b.width() * p.load(Ordering::Relaxed) as f32 / 1000.0, 8.0)), 4, t.accent);
                ui.ctx().request_repaint_after(Duration::from_millis(80));
            } else if btn(ui, Rect::from_min_size(r.min, vec2(150.0, 30.0)), "listen", if self.assist.report.is_some() { "Listen again" } else { "Listen to my mix" }, true).clicked() { self.analyze(None); }
            if let Some(rep) = self.assist.report.clone() {
                let (r, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
                for (i, (n, v)) in [("LOUDNESS", format!("{:.1} LUFS", rep.lufs)), ("PEAK", format!("{:.1} dB", rep.peak_db))].into_iter().enumerate() { crate::top::lcd(ui.painter(), Rect::from_min_size(r.min + vec2(158.0 * i as f32, 2.0), vec2(150.0, 42.0)), n, &v); }
                if rep.tracks.is_empty() { ui.label("Nothing plays yet. Add some sound first."); }
                else if rep.advice.is_empty() { ui.label(RichText::new("Nothing more to suggest.").color(t.pulse)); }
                let mut take = None;
                for a in &rep.advice {
                    let (r, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
                    ui.painter().rect_filled(r, 7, t.panel);
                    ui.painter().rect_stroke(r, 7, Stroke::new(1.0, t.line), StrokeKind::Inside);
                    put_in(ui.painter(), Rect::from_min_size(r.min + vec2(12.0, 5.0), vec2(r.width() - 100.0, 19.0)), Align::Min, &a.title, bold(12.5), t.text);
                    put_in(ui.painter(), Rect::from_min_size(r.min + vec2(12.0, 24.0), vec2(r.width() - 100.0, 17.0)), Align::Min, &a.why, ui_font(11.5), t.muted);
                    if btn(ui, Rect::from_min_size(pos2(r.right() - 74.0, r.top() + 10.0), vec2(64.0, 26.0)), ("do", &a.id), "Apply", false).clicked() { take = Some(vec![a.id.clone()]); }
                }
                if let Some(v) = take { self.follow_advice(Some(&v)); }
                if rep.advice.len() > 1 && ui.button("Apply all").clicked() { self.follow_advice(None); self.say("Applied. Ctrl+Z takes it back."); }
                if !rep.tracks.is_empty() { ui.collapsing("Loudness of each track", |ui| Grid::new("lufs").num_columns(3).spacing(vec2(22.0, 5.0)).show(ui, |ui| for (i, n, l, p, v) in &rep.tracks { ui.label(format!("{i} · {n}{}", if *v { " (voice)" } else { "" })); ui.label(format!("{l:.1} LUFS")); ui.label(RichText::new(format!("peak {p:.1} dB")).color(t.muted)); ui.end_row(); })); }
            }
        });
    }
    fn master_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let w = ui.available_width() - 12.0;
            let note = |ui: &mut Ui, s: &str| { ui.label(RichText::new(s).size(12.0).color(t.muted)); };
            ui.label(RichText::new("Master").font(bold(15.0)));
            note(ui, "The last step: the whole song at the loudness of released music, with no peak over -1 dB.");
            ui.horizontal(|ui| { ui.label("Loudness"); ui.add(Slider::new(&mut self.assist.lufs, -20.0..=-6.0).step_by(0.5).suffix(" LUFS")); note(ui, "-14 suits YouTube and Spotify"); });
            ui.horizontal(|ui| {
                ui.label("Sound like");
                let n = self.assist.like.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                if ui.button(n.unwrap_or_else(|| "Choose a song…".into())).on_hover_text("Your song takes on the balance of low and high notes of this one").clicked() && let Some(f) = rfd::FileDialog::new().add_filter("Sound", &["wav", "mp3", "flac", "ogg", "m4a", "aif", "aiff"]).pick_file() { self.assist.like = Some(f); }
                if self.assist.like.is_some() && ui.small_button("Without").clicked() { self.assist.like = None; }
            });
            let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
            if btn(ui, Rect::from_min_size(r.min, vec2(150.0, 30.0)), "master", "Master and export…", self.export.is_none()).clicked() { self.master_wav(); }
            if let Some((f, m)) = &self.assist.made {
                let (f, m) = (f.clone(), (m.before, m.after, m.peak_db));
                ui.label(RichText::new(format!("{}: from {:.1} to {:.1} LUFS, peak {:.1} dB", f.file_name().unwrap_or_default().to_string_lossy(), m.0, m.1, m.2)).color(t.pulse));
                ui.horizontal(|ui| {
                    if ui.button("Listen").clicked() { match musico_core::sample::decode(&f) { Ok(s) => { self.hear(Arc::new(s)); } Err(e) => self.fail(e) } }
                    if ui.button("Stop").clicked() { self.send(musico_core::engine::Cmd::Preview(None)); }
                    if cfg!(windows) && ui.button("Show the file").clicked() { let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", f.display())).spawn(); }
                });
            }
        });
    }
}

//! The project library: every song in one screen, with its name, cover, icon and colour. The logo opens and closes it.
use crate::app::{App, Ask};
use crate::look::*;
use crate::widgets::*;
use eframe::egui::*;
use musico_core::library::{self, COLOURS, ICONS, Listed};
use musico_core::model::Song;
use musico_core::store::Doc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::SystemTime;

type Cover = (PathBuf, SystemTime);
/// Making a song, or changing the look of one.
struct Dialog { song: Option<Listed>, name: String, bpm: f64, colour: String, icon: String, fresh: bool }
pub struct Projects { pub open: bool, fresh: bool, find: String, sort: u8, list: Vec<Listed>, dialog: Option<Dialog>, pics: HashMap<Cover, Option<TextureHandle>>, tx: Sender<(Cover, Option<ColorImage>)>, rx: Receiver<(Cover, Option<ColorImage>)> }
impl Default for Projects { fn default() -> Self { let (tx, rx) = channel(); Projects { open: false, fresh: false, find: String::new(), sort: 0, list: vec![], dialog: None, pics: HashMap::new(), tx, rx } } }

enum Do { Open(Listed), Rename(Listed), Look(Listed), Pick(Listed), Bare(Listed), Set(Listed, Option<String>, Option<String>), Delete(Listed), New, File, Close }

fn cap(s: &str) -> String { s[..1].to_uppercase() + &s[1..] }
/// A picture cut to a square, small enough for the cards.
fn read_cover(p: &Path) -> Option<ColorImage> {
    const N: u32 = 384;
    let im = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.resize_to_fill(N, N, image::imageops::FilterType::Triangle).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([N as usize; 2], &im))
}
fn face(p: &Painter, r: Rect, colour: Color32, glyph: &str, pic: Option<TextureId>) {
    if let Some(id) = pic { p.add(epaint::RectShape::filled(r, 12, Color32::WHITE).with_texture(id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); return; }
    shade(p, r, 12, mix(colour, Color32::WHITE, 0.14), mix(colour, Color32::BLACK, 0.55));
    icon(p, r.center(), r.width() * 0.32, &format!("lib:{glyph}"), Color32::from_white_alpha(240));
}

impl Projects { pub fn dialog(&self) -> bool { self.dialog.is_some() } }
impl App {
    pub fn library(&mut self) { self.projects.list = library::list(&self.dirs); self.projects.open = true; self.projects.fresh = true; self.projects.find.clear(); }
    pub fn new_project(&mut self) {
        if !self.projects.open { self.library(); }
        let n = self.projects.list.iter().filter(|l| !l.old).count();
        self.projects.dialog = Some(Dialog { song: None, name: format!("Song {}", n + 1), bpm: 130.0, colour: COLOURS[n % COLOURS.len()].into(), icon: "note".into(), fresh: true });
    }
    fn cover_of(&mut self, l: &Listed) -> Option<TextureId> {
        let k = l.cover.clone()?;
        if let Some(t) = self.projects.pics.get(&k) { return t.as_ref().map(TextureHandle::id); }
        self.projects.pics.insert(k.clone(), None);
        let (tx, ctx) = (self.projects.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let c = read_cover(&k.0); let _ = tx.send((k, c)); ctx.request_repaint(); });
        None
    }

    /// Covers everything under the top bar while it is open.
    pub fn projects_ui(&mut self, ws: Rect) {
        if !self.projects.open { return; }
        while let Ok((k, c)) = self.projects.rx.try_recv() { if let Some(c) = c { let t = self.ctx.load_texture("cover", c, TextureOptions::LINEAR); self.projects.pics.insert(k, Some(t)); } }
        let t = th();
        let ctx = self.ctx.clone();
        let mut act = None;
        let here = self.doc.folder.clone();
        let q = self.projects.find.trim().to_lowercase();
        let mut list: Vec<Listed> = self.projects.list.iter().cloned().map(|mut l| { if l.folder == here { l.name = self.doc.song().name.clone(); l.unsaved = self.doc.dirty(); } l }).filter(|l| q.is_empty() || l.name.to_lowercase().contains(&q)).collect();
        match self.projects.sort { 1 => list.sort_by_key(|l| l.name.to_lowercase()), 2 => list.sort_by(|a, b| b.created.total_cmp(&a.created)), _ => list.sort_by_key(|l| l.folder != here) }
        let all = self.projects.list.len();
        Area::new(Id::unique("projects")).order(Order::Foreground).fixed_pos(ws.min).constrain(false).movable(false).default_size(ws.size()).show(&ctx, |ui| {
            ui.set_clip_rect(ws);
            ui.allocate_rect(ws, Sense::click_and_drag());
            shade(ui.painter(), ws, 0, mix(t.ws1, Color32::BLACK, 0.12), t.ws2);
            // a warm light from the corner
            let mut m = Mesh::default();
            m.colored_vertex(ws.min, alpha(t.accent, 0.13));
            for k in 0..=24 { let g = k as f32 / 24.0 * std::f32::consts::FRAC_PI_2; m.colored_vertex(ws.min + vec2(g.cos() * 900.0, g.sin() * 560.0), Color32::TRANSPARENT); if k > 0 { m.add_triangle(0, k, k + 1); } }
            ui.painter().add(m);
            let top = Rect::from_min_size(ws.min + vec2(26.0, 16.0), vec2(ws.width() - 52.0, 34.0));
            let r = put(ui.painter(), top.left_center(), Align2::LEFT_CENTER, "Projects", head(20.0), t.text);
            put(ui.painter(), pos2(r.right() + 12.0, top.center().y + 2.0), Align2::LEFT_CENTER, &format!("{all} song{}", if all == 1 { "" } else { "s" }), ui_font(12.0), t.muted);
            let mut x = top.right();
            let mut right = |w: f32| { x -= w; let r = Rect::from_min_size(pos2(x, top.top() + 2.0), vec2(w, 30.0)); x -= 8.0; r };
            let r = right(128.0);
            if ui.put(r, Button::new(RichText::new("+ New project").font(bold(12.5)).color(t.ink)).fill(t.accent).min_size(r.size())).clicked() { act = Some(Do::New); }
            if btn(ui, right(150.0), "file", "Open .musico file…", false).clicked() { act = Some(Do::File); }
            const SORT: [&str; 3] = ["Last edited", "Name", "Newest"];
            if let Some(i) = pick(ui, right(120.0), "sort", SORT[self.projects.sort as usize], || SORT.map(String::from).into()) { self.projects.sort = i as u8; }
            let f = right(230.0);
            sunken(ui.painter(), f, 8);
            let e = ui.put(f.shrink2(vec2(10.0, 5.0)), TextEdit::singleline(&mut self.projects.find).hint_text(RichText::new("Search songs…").color(t.dim)).frame(Frame::NONE).font(ui_font(13.0)));
            let typing = e.has_focus() || e.lost_focus();
            if std::mem::take(&mut self.projects.fresh) && self.projects.dialog.is_none() { e.request_focus(); }
            if typing && self.projects.dialog.is_none() && self.ask.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) { if self.projects.find.is_empty() { act = Some(Do::Close); } else { self.projects.find.clear(); e.request_focus(); } }

            let foot = Rect::from_min_max(pos2(top.left(), ws.bottom() - 46.0), pos2(top.right(), ws.bottom() - 12.0));
            let mut start = !self.set.flag("library_hidden");
            if ui.put(Rect::from_min_size(foot.min, vec2(270.0, 30.0)), Checkbox::new(&mut start, "Show the library when Musi-Co opens")).changed() { self.set.set("library_hidden", !start); }
            let back = format!("Back to “{}”", self.doc.song().name);
            let w = (line(ui.painter(), &back, ui_font(12.0), t.text, 300.0).size().x + 26.0).min(330.0);
            if btn(ui, Rect::from_min_size(pos2(foot.right() - w, foot.top()), vec2(w, 30.0)), "back", &back, false).clicked() { act = Some(Do::Close); }

            let area = Rect::from_min_max(pos2(top.left(), top.bottom() + 14.0), pos2(top.right() + 10.0, foot.top() - 10.0));
            let mut c = ui.new_child(UiBuilder::new().max_rect(area));
            const GAP: f32 = 16.0;
            let n = ((area.width() - 14.0 + GAP) / (204.0 + GAP)).floor().max(1.0);
            let w = ((area.width() - 14.0 + GAP) / n - GAP).min(236.0);
            let size = vec2(w, w + 52.0);
            let mut cards: Vec<Option<&Listed>> = if q.is_empty() { vec![None] } else { vec![] };
            cards.extend(list.iter().map(Some));
            ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                for row in cards.chunks(n as usize) { ui.horizontal(|ui| for l in row {
                    let (r, x) = ui.allocate_exact_size(size, Sense::click());
                    if !ui.is_rect_visible(r) { continue; }
                    let sq = Rect::from_min_size(r.min, Vec2::splat(w));
                    let cur = l.is_some_and(|l| l.folder == here);
                    let back = if x.hovered() { t.panel3 } else { t.panel };
                    if cur { glow(ui.painter(), r, 12, alpha(t.accent, 0.7)); }
                    // the cover fills the card up to its edges; the words lie over its foot
                    let foot = |ui: &Ui| {
                        ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), sq.bottom() - 6.0), r.max), CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, back);
                        ui.painter().rect_stroke(r, 12, Stroke::new(if cur { 2.0 } else { 1.0 }, if cur { t.accent } else if x.hovered() { t.line2 } else { t.line }), StrokeKind::Inside);
                    };
                    let text = |a: &str, b: &str, dot: bool| {
                        put_in(ui.painter(), Rect::from_min_size(pos2(r.left() + 12.0, sq.bottom() + 5.0), vec2(w - if dot { 38.0 } else { 24.0 }, 20.0)), Align::Min, a, bold(13.0), t.text);
                        put_in(ui.painter(), Rect::from_min_size(pos2(r.left() + 12.0, sq.bottom() + 25.0), vec2(w - 24.0, 18.0)), Align::Min, b, ui_font(11.0), t.muted);
                        if dot { ui.painter().circle_filled(pos2(r.right() - 16.0, sq.bottom() + 15.0), 4.0, t.amber); }
                    };
                    let Some(l) = l else {
                        ui.painter().rect_filled(r, 12, alpha(t.panel, if x.hovered() { 0.9 } else { 0.45 }));
                        let k = r.shrink(1.0);
                        ui.painter().extend(Shape::dashed_line(&[k.left_top(), k.right_top(), k.right_bottom(), k.left_bottom(), k.left_top()], Stroke::new(1.0, if x.hovered() { t.accent } else { t.dim }), 5.0, 4.0));
                        ui.painter().circle_filled(sq.center(), 27.0, alpha(t.accent, if x.hovered() { 0.4 } else { 0.2 }));
                        icon(ui.painter(), sq.center(), 24.0, "plus", t.accent);
                        text("New project", "Start an empty song", false);
                        if x.clicked() { act = Some(Do::New); }
                        continue;
                    };
                    let pic = self.cover_of(l);
                    face(ui.painter(), sq, hex(&l.colour), &l.icon, pic);
                    foot(ui);
                    text(&l.name, &format!("{} BPM · {} channel{} · {}", (l.bpm * 100.0).round() / 100.0, l.channels, if l.channels == 1 { "" } else { "s" }, ago(l.modified)), l.unsaved);
                    if cur || l.old {
                        let g = line(ui.painter(), if cur { "Open now" } else { "installed Musi-Co" }, bold(10.0), Color32::WHITE, w);
                        let b = Rect::from_min_size(sq.min + vec2(7.0, 7.0), g.size() + vec2(14.0, 7.0));
                        ui.painter().rect_filled(b, 6, Color32::from_black_alpha(165));
                        ui.painter().galley(b.min + vec2(7.0, 3.5), g, Color32::WHITE);
                    }
                    if x.clicked() { act = Some(Do::Open((*l).clone())); }
                    x.context_menu(|ui| card_menu(ui, l, cur, &mut act));
                    if (x.hovered() || x.contains_pointer()) && !l.old {
                        let m = icon_btn(ui, Rect::from_min_size(pos2(sq.right() - 33.0, sq.top() + 6.0), vec2(27.0, 23.0)), ("more", &l.folder), "more", false, "Rename, cover, icon, colour");
                        if m.clicked() { act = Some(Do::Look((*l).clone())); }
                    }
                }); }
                if cards.is_empty() { ui.label(RichText::new(format!("No song is called “{}”.", self.projects.find.trim())).color(t.muted)); }
            });
        });
        self.project_dialog();
        let Some(a) = act else { return };
        let mut done = Ok(());
        match a {
            Do::Close => self.projects.open = false,
            Do::New => self.new_project(),
            Do::File => self.open_file(),
            Do::Open(l) => if l.folder == here { self.projects.open = false; } else { self.open_song(l); },
            Do::Look(l) => self.projects.dialog = Some(Dialog { name: l.name.clone(), bpm: l.bpm, colour: l.colour.clone(), icon: l.icon.clone(), song: Some(l), fresh: true }),
            Do::Rename(l) => self.ask = Some(Ask::Name("Rename the song".into(), l.name.clone(), Box::new(move |a, s| { let r = a.name_project(&l, &s); a.looked(r); }))),
            Do::Set(l, c, i) => done = library::set_look(&l.folder, c.as_deref(), i.as_deref()),
            Do::Bare(l) => done = library::remove_cover(&l.folder),
            Do::Pick(l) => self.pick_cover(&l),
            Do::Delete(l) => self.ask = Some(Ask::Sure(format!("Delete “{}”?", l.name), "It goes to the “deleted” folder, where you can still find it.".into(), Box::new(move |a| {
                let to = a.dirs.own.join("deleted");
                let r = std::fs::create_dir_all(&to).and_then(|()| std::fs::rename(&l.folder, to.join(l.folder.file_name().unwrap_or_default())));
                a.looked(r.map_err(|e| e.to_string()));
            }))),
        }
        self.looked(done);
    }
    /// Reads the songs again after one of them changed.
    fn looked(&mut self, r: Result<(), String>) { if let Err(e) = r { self.fail(e); } if self.projects.open { self.projects.list = library::list(&self.dirs); } }
    /// The open song is renamed like any other change to it, so it can be undone.
    fn name_project(&mut self, l: &Listed, name: &str) -> Result<(), String> {
        if l.folder != self.doc.folder { return library::rename(&l.folder, name); }
        self.edit(|d| d.name = name.trim().into());
        self.ctx.send_viewport_cmd(ViewportCommand::Title(format!("{} · Musi-Co", name.trim())));
        Ok(())
    }
    fn pick_cover(&mut self, l: &Listed) {
        if let Some(f) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif"]).pick_file() { let r = library::set_cover(&l.folder, &f); self.looked(r); }
    }

    fn project_dialog(&mut self) {
        let Some(mut d) = self.projects.dialog.take() else { return };
        let (t, ctx) = (th(), self.ctx.clone());
        let mut done = None;
        // the cover may have changed since the dialog came up
        let song = d.song.as_ref().and_then(|s| self.projects.list.iter().find(|l| l.folder == s.folder)).cloned();
        let pic = song.as_ref().and_then(|l| self.cover_of(l));
        let (mut choose, mut bare) = (false, false);
        let m = Modal::new(Id::unique("project")).show(&ctx, |ui| {
            ui.set_width(480.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(if song.is_some() { "Edit look" } else { "New project" }).font(head(16.0)));
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(136.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(132.0), Sense::hover());
                    face(ui.painter(), r, hex(&d.colour), &d.icon, pic);
                    if let Some(l) = &song {
                        choose = ui.button(if l.cover.is_some() { "Change picture…" } else { "Choose a picture…" }).clicked();
                        bare = l.cover.is_some() && ui.button("Remove picture").clicked();
                    }
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Name").font(bold(12.0)));
                    let e = ui.add(TextEdit::singleline(&mut d.name).char_limit(80).desired_width(f32::INFINITY).margin(vec2(8.0, 7.0)));
                    if std::mem::take(&mut d.fresh) { e.request_focus(); mark_all(ui.ctx(), e.id, &d.name); }
                    if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { done = Some(true); }
                    ui.add_space(6.0);
                    if song.is_none() {
                        ui.label(RichText::new("Tempo (BPM)").font(bold(12.0)));
                        ui.add(DragValue::new(&mut d.bpm).range(20.0..=300.0).speed(0.5).max_decimals(2));
                    } else { ui.label(RichText::new("A cover picture shows in place of the icon. Remove the picture to see the icon and colour again.").size(11.5).color(t.muted)); }
                });
            });
            ui.add_space(10.0);
            ui.label(RichText::new("Colour").font(bold(12.0)));
            ui.horizontal(|ui| for c in COLOURS {
                let (r, x) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                ui.painter().rect_filled(r.shrink(3.0), 6, hex(c));
                if d.colour.eq_ignore_ascii_case(c) || x.hovered() { ui.painter().rect_stroke(r, 8, Stroke::new(2.0, if x.hovered() { t.muted } else { t.text }), StrokeKind::Inside); }
                if x.clicked() { d.colour = c.into(); }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Icon").font(bold(12.0)));
            for row in ICONS.chunks(8) { ui.horizontal(|ui| for i in row {
                let (r, x) = ui.allocate_exact_size(vec2(50.0, 38.0), Sense::click());
                raised(ui.painter(), r, 7, x.hovered());
                if d.icon == *i { ui.painter().rect_stroke(r, 7, Stroke::new(1.6, hex(&d.colour)), StrokeKind::Inside); }
                icon(ui.painter(), r.center(), 20.0, &format!("lib:{i}"), if d.icon == *i { hex(&d.colour) } else { t.text });
                if x.on_hover_text(cap(i)).clicked() { d.icon = (*i).into(); }
            }); }
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::new(RichText::new(if song.is_some() { "Save" } else { "Create" }).color(t.ink)).fill(t.accent)).clicked() { done = Some(true); }
                if ui.button("Cancel").clicked() { done = Some(false); }
            });
        });
        if choose && let Some(l) = &song { self.pick_cover(l); }
        if bare && let Some(l) = &song { let r = library::remove_cover(&l.folder); self.looked(r); }
        if m.should_close() && done.is_none() { done = Some(false); }
        match (done, song) {
            (None, _) => self.projects.dialog = Some(d),
            (Some(false), _) => {}
            (Some(true), Some(l)) => {
                if d.name.trim().is_empty() { self.fail("A song needs a name."); self.projects.dialog = Some(d); return; }
                let mut r = library::set_look(&l.folder, Some(&d.colour), Some(&d.icon));
                if r.is_ok() && d.name.trim() != l.name { r = self.name_project(&l, &d.name); }
                self.looked(r);
            }
            (Some(true), None) => self.leave(move |a| {
                let n = d.name.trim();
                let s = Song::new(if n.is_empty() { "Untitled" } else { n }, d.bpm);
                let made = Doc::create(&a.dirs, s);
                if let Ok(m) = &made && let Err(e) = library::set_look(&m.folder, Some(&d.colour), Some(&d.icon)) { a.fail(e); }
                a.take(made);
            }),
        }
    }
}

fn card_menu(ui: &mut Ui, l: &Listed, cur: bool, act: &mut Option<Do>) {
    crate::menus::header(ui, &l.name);
    let l = || l.clone();
    if ui.button(if cur { "Back to this song" } else { "Open" }).clicked() { *act = Some(Do::Open(l())); }
    // the songs of the installed Musi-Co are only read
    if l().old { return; }
    if ui.button("Rename…").clicked() { *act = Some(Do::Rename(l())); }
    if ui.button("Edit look…").clicked() { *act = Some(Do::Look(l())); }
    ui.separator();
    if ui.button("Choose a cover picture…").clicked() { *act = Some(Do::Pick(l())); }
    if l().cover.is_some() && ui.button("Remove the cover").clicked() { *act = Some(Do::Bare(l())); }
    ui.menu_button("Icon", |ui| for i in ICONS { if ui.selectable_label(l().cover.is_none() && l().icon == i, cap(i)).clicked() { *act = Some(Do::Set(l(), None, Some(i.into()))); } });
    ui.menu_button("Colour", |ui| for c in COLOURS {
        let b = ui.add(Button::new(format!("      {c}")));
        ui.painter().rect_filled(Rect::from_center_size(pos2(b.rect.left() + 13.0, b.rect.center().y), Vec2::splat(12.0)), 3, hex(c));
        if b.clicked() { *act = Some(Do::Set(l(), Some(c.into()), None)); }
    });
    if !cur { ui.separator(); if ui.button("Delete…").clicked() { *act = Some(Do::Delete(l())); } }
}

fn ago(t: SystemTime) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match s { 0..60 => "just now".into(), 60..3600 => format!("{} min ago", s / 60), 3600..86400 => format!("{} h ago", s / 3600), _ => { let d = s / 86400; format!("{d} day{} ago", if d == 1 { "" } else { "s" }) } }
}

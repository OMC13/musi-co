//! The browser on the left: the song's parts, instruments, effects and sounds, to click, double-click or drag.
use crate::app::{App, Drag, sound_name};
use crate::look::*;
use crate::menus::header;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::defs;
use musico_core::packs;
use musico_core::store::{Dirs, Settings};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Instant, SystemTime};

/// A folder of sounds: of a pack, downloaded, or chosen by the user (then `root` is the folder chosen).
#[derive(Clone)]
struct Pack { name: String, files: Vec<String>, root: Option<PathBuf> }
pub struct Browser { pub open: bool, find: String, on: HashSet<String>, packs: Vec<Pack>, found: Option<Receiver<Vec<Pack>>>, own: (PathBuf, Option<Instant>, [Vec<String>; 2]), /// The folder whose icon is being changed.
    pub icon_of: String }
enum Leaf { Pattern(String), Channel(String), Track(usize), Drag(Drag), Do(u8) }
struct Row { depth: u8, key: Option<String>, name: String, glyph: String, color: Color32, count: usize, leaf: Option<Leaf>, tip: String }
const SOUNDS: [&str; 7] = ["wav", "mp3", "flac", "ogg", "aif", "aiff", "m4a"];
fn is_sound(p: &Path) -> bool { p.extension().and_then(|x| x.to_str()).is_some_and(|x| SOUNDS.contains(&x.to_lowercase().as_str())) }
/// The folders of sounds chosen by the user.
fn user_folders(set: &Settings) -> Vec<PathBuf> { set.v.get("sample_folders").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect() }

impl Browser {
    pub fn packs(&self) -> Vec<(String, Vec<String>)> { self.packs.iter().map(|p| (p.name.clone(), p.files.clone())).collect() }
    pub fn new(ctx: &Context, dirs: &Dirs, set: &Settings) -> Browser {
        let mut b = Browser { open: true, find: String::new(), on: ["song", "inst", "packs"].map(String::from).into(), packs: packs::list().into_iter().map(|(name, files)| Pack { name, files, root: None }).collect(), found: None, own: Default::default(), icon_of: "packs".into() };
        b.look(ctx, dirs, set);
        b
    }
    /// Looks for sounds on the disk again, on the side: a folder of the user can hold thousands.
    pub fn look(&mut self, ctx: &Context, dirs: &Dirs, set: &Settings) {
        let (tx, rx) = channel();
        self.found = Some(rx);
        let (dirs, mine, ctx) = (dirs.clone(), user_folders(set), ctx.clone());
        std::thread::spawn(move || {
            let mut m: BTreeMap<String, Vec<String>> = packs::list().into_iter().collect();
            // packs and downloaded sounds that are already on this computer
            for root in [&dirs.old, &dirs.own] { for (dir, pre) in [("packs", "pack"), ("sounds", "sound")] { scan(&root.join(dir), &root.join(dir), 0, &mut |rel, _| if let Some((folder, _)) = rel.rsplit_once('/') { m.entry(folder.into()).or_default().push(format!("{pre}:{rel}")); }); } }
            let mut out: Vec<Pack> = m.into_iter().map(|(name, files)| Pack { name, files, root: None }).collect();
            for root in mine {
                let title = root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
                // the folder itself stays in the list even when it is empty, so it can be removed
                let mut m: BTreeMap<String, Vec<String>> = [(title.clone(), vec![])].into();
                scan(&root, &root, 0, &mut |rel, p| m.entry(rel.rsplit_once('/').map_or_else(|| title.clone(), |(f, _)| format!("{title}/{f}"))).or_default().push(format!("user:{}", p.display())));
                out.extend(m.into_iter().map(|(name, files)| Pack { name, files, root: Some(root.clone()) }));
            }
            for p in &mut out { p.files.sort(); p.files.dedup(); }
            let _ = tx.send(out);
            ctx.request_repaint();
        });
    }
    /// The recordings and the exports of the open song, read again now and then.
    fn own(&mut self, song: &Path) {
        if self.own.0 == song && self.own.1.is_some_and(|t| t.elapsed().as_secs() < 2) { return; }
        let read = |dir: &str| { let mut v: Vec<(SystemTime, String)> = std::fs::read_dir(song.join(dir)).into_iter().flatten().flatten().filter(|f| is_sound(&f.path())).map(|f| (f.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), f.file_name().to_string_lossy().into_owned())).collect(); v.sort_by(|a, b| b.cmp(a)); v.into_iter().map(|x| x.1).collect() };
        self.own = (song.into(), Some(Instant::now()), [read("media"), read("exports")]);
    }
}
fn scan(root: &Path, dir: &Path, depth: u8, f: &mut dyn FnMut(&str, &Path)) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { if depth < 4 { scan(root, &p, depth + 1, f); } continue; }
        if !is_sound(&p) { continue; }
        if let Ok(rel) = p.strip_prefix(root) { f(&rel.to_string_lossy().replace('\\', "/"), &p); }
    }
}
fn pack_look(n: &str) -> (String, Color32) {
    let l = n.to_lowercase();
    defs().pack_icons.iter().find(|(k, _)| l.contains(k.as_str())).map_or(("disc".into(), hex("#8C9BFF")), |(_, v)| (v[0].as_str().unwrap_or("disc").into(), hex(v[1].as_str().unwrap_or("#8C9BFF"))))
}

impl App {
    /// Reads the folders of sounds again.
    pub fn browser_look(&mut self) { self.browser.look(&self.ctx, &self.dirs, &self.set); }
    /// Every folder with its key, name, symbol and colour, for the icon library.
    pub fn browser_folders(&self) -> Vec<(String, String, String, Color32)> { self.rows(true).into_iter().filter_map(|r| Some((r.key?, r.name, r.glyph, r.color))).collect() }
    /// The rows that show; `all` for every folder, open or not.
    fn rows(&self, all: bool) -> Vec<Row> {
        let (t, s) = (th(), self.doc.song());
        let q = if all { String::new() } else { self.browser.find.trim().to_lowercase() };
        let mut out: Vec<Row> = vec![];
        // a group with its rows; while searching, only the rows that match and the groups that hold them
        let group = |depth: u8, key: &str, name: &str, glyph: &str, color: Color32, count: usize, kids: &mut dyn FnMut() -> Vec<Row>| {
            let kids: Vec<Row> = if q.is_empty() { if all || self.browser.on.contains(key) { kids() } else { vec![] } } else if name.to_lowercase().contains(&q) { kids() } else { kids().into_iter().filter(|r| r.key.is_some() || r.name.to_lowercase().contains(&q)).collect() };
            if !q.is_empty() && kids.is_empty() { return vec![]; }
            let count = if q.is_empty() { count } else { kids.iter().filter(|k| k.depth == depth + 1).count() };
            let (glyph, color) = self.folder_look(key, glyph, color);
            let mut v = vec![Row { depth, key: Some(key.into()), name: name.into(), glyph, color, count, leaf: None, tip: "Right-click for more".into() }];
            v.extend(kids);
            v
        };
        let leaf = |depth: u8, name: &str, color: Color32, leaf: Leaf, tip: &str| Row { depth, key: None, name: name.into(), glyph: String::new(), color, count: 0, leaf: Some(leaf), tip: tip.into() };
        out.extend(group(0, "song", "Current project", "star", t.amber, 3, &mut || {
            let mut kids = group(1, "pat", "Patterns", "grid", hex("#FF8A3D"), s.patterns.len(), &mut || s.patterns.iter().map(|p| leaf(2, &p.name, hex(&p.color), Leaf::Pattern(p.id.clone()), "Click to choose it, or drag it to the playlist")).collect());
            kids.extend(group(1, "chan", "Channels", "bars", hex("#9BD36A"), s.channels.len(), &mut || s.channels.iter().map(|c| leaf(2, &c.name, hex(&c.color), Leaf::Channel(c.id.clone()), "Click to choose it, double-click to open it")).collect()));
            kids.extend(group(1, "mix", "Mixer", "mixer", t.amber, s.mixer.len(), &mut || s.mixer.iter().enumerate().map(|(i, m)| leaf(2, &if i == 0 { m.name.clone() } else { format!("{i} · {}", m.name) }, t.amber, Leaf::Track(i), "Click to choose this mixer track")).collect()));
            kids
        }));
        out.extend(group(0, "inst", "Instruments", "piano", hex("#FF5A3C"), defs().instruments.len(), &mut || defs().instruments.iter().flat_map(|(k, u)| {
            let c = hex(&u.color);
            group(1, &format!("i:{k}"), &u.label, &u.glyph, c, u.presets.len(), &mut || u.presets.keys().map(|p| leaf(2, p, c, Leaf::Drag(Drag::Inst(k.clone(), p.clone())), "Click to try it, double-click or drag to add it")).collect())
        }).collect()));
        let fc = hex("#8C9BFF");
        out.extend(group(0, "fx", "Effects", "knob", fc, defs().effects.len(), &mut || defs().effects.iter().map(|(k, u)| leaf(1, &u.label, fc, Leaf::Drag(Drag::Fx(k.clone())), &format!("{}. Double-click to add it to the selected mixer track, or drag it onto one", u.about.trim_end_matches('.')))).collect()));
        let vc = hex("#B78CFF");
        let (list, running) = { let s = self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()); (s.list.clone(), s.running) };
        let part = |inst: bool| list.iter().filter(|f| f.inst == inst).map(|f| leaf(2, &f.name, vc, Leaf::Drag(if inst { Drag::Inst(f.key(), String::new()) } else { Drag::Fx(f.key()) }), &format!("{} · {}. Double-click or drag to add it", f.vendor, f.kind))).collect::<Vec<_>>();
        out.extend(group(0, "vst", if running { "Plugins (looking…)" } else { "Plugins" }, "plug", vc, 2, &mut || {
            let n = list.iter().filter(|f| f.inst).count();
            let mut kids = group(1, "vi", "Instruments", "piano", vc, n, &mut || part(true));
            kids.extend(group(1, "vf", "Effects", "knob", vc, list.len() - n, &mut || part(false)));
            kids.push(leaf(1, "Get free plugins…", hex("#9BD04A"), Leaf::Do(0), "Opens the sound library"));
            kids
        }));
        let sound = |depth: u8, src: &str, c: Color32| leaf(depth, &sound_name(src), c, Leaf::Drag(Drag::Sound(src.into())), "Click to hear it, double-click to add it, or drag it to the rack or playlist");
        out.extend(group(0, "packs", "Packs", "box", t.pulse, self.browser.packs.len(), &mut || {
            let mut v: Vec<Row> = self.browser.packs.iter().flat_map(|p| {
                let (g, c) = if p.root.is_some() { ("folder".into(), hex("#A0A4AE")) } else { pack_look(&p.name) };
                group(1, &format!("p:{}", p.name), &p.name, &g, c, p.files.len(), &mut || p.files.iter().map(|x| sound(2, x, c)).collect())
            }).collect();
            v.push(leaf(1, "+ Add a sample folder…", t.muted, Leaf::Do(1), "The sounds in it show here; nothing is copied"));
            v
        }));
        let [rec, made] = &self.browser.own.2;
        out.extend(group(0, "rec", "Recorded", "mic", hex("#FF3B30"), rec.len(), &mut || rec.iter().map(|f| sound(1, &format!("media:{f}"), hex("#FF5A3C"))).collect()));
        out.extend(group(0, "made", "Rendered", "disc", hex("#4FC3F7"), made.len(), &mut || {
            let mut v: Vec<Row> = made.iter().map(|f| sound(1, &format!("user:{}", self.doc.folder.join("exports").join(f).display()), hex("#4FC3F7"))).collect();
            v.push(leaf(1, "Open the exports folder", t.muted, Leaf::Do(2), "In the computer's own file window"));
            v
        }));
        out.extend(group(0, "ai", "AI", "sparkle", hex("#FF8A3D"), 4, &mut || [("Make music and voices", 3), ("Mix assistant", 4), ("Master", 4), ("AI agents (MCP)", 5)].map(|(n, k)| leaf(1, n, hex("#FF8A3D"), Leaf::Do(k), "Click to open it")).into()));
        out
    }

    fn add_sound_folder(&mut self) {
        let Some(d) = rfd::FileDialog::new().pick_folder() else { return };
        let mut v = user_folders(&self.set);
        if !v.contains(&d) { v.push(d); }
        self.keep_sound_folders(&v);
        self.browser.on.insert("packs".into());
    }
    fn keep_sound_folders(&mut self, v: &[PathBuf]) { self.set.set("sample_folders", v.iter().map(|d| d.to_string_lossy().into_owned()).collect::<Vec<_>>()); self.browser_look(); }

    /// The menu of a row.
    fn row_menu(&mut self, ui: &mut Ui, row: &Row) {
        let ctx = self.ctx.clone();
        let leaf = match (&row.leaf, &row.key) {
            (Some(l), _) => l,
            (None, Some(k)) => {
                header(ui, &row.name);
                let open = self.browser.on.contains(k);
                if ui.button(if open { "Collapse" } else { "Expand" }).clicked() { if open { self.browser.on.remove(k); } else { self.browser.on.insert(k.clone()); } }
                if ui.button("Change icon…").clicked() { self.browser.icon_of = k.clone(); self.wins.open(&ctx, Win::Icons); }
                let own = self.set.v.get("icons").is_some_and(|v| v.get(k).is_some());
                if ui.add_enabled(own, Button::new("Reset icon")).clicked() { self.set_folder_look(k, None); }
                if k == "packs" || k.starts_with("p:") {
                    ui.separator();
                    if ui.button("Add a sample folder…").clicked() { self.add_sound_folder(); }
                    if ui.button("Look again").clicked() { self.browser_look(); }
                    let root = self.browser.packs.iter().find(|p| k.strip_prefix("p:") == Some(&p.name)).and_then(|p| p.root.clone());
                    if let Some(r) = root {
                        if ui.button("Open the folder").clicked() { self.show_folder(&r); }
                        if ui.button("Remove this folder from Musi-Co").on_hover_text("Its files stay where they are").clicked() { let v: Vec<PathBuf> = user_folders(&self.set).into_iter().filter(|d| *d != r).collect(); self.keep_sound_folders(&v); }
                    }
                }
                if k == "rec" || k == "made" { let d = self.doc.folder.join(if k == "rec" { "media" } else { "exports" }); if ui.button("Open the folder").clicked() { self.show_folder(&d); } }
                ui.separator();
                if ui.button("Expand all").clicked() { let v = self.browser_folders(); self.browser.on.extend(v.into_iter().map(|f| f.0)); }
                if ui.button("Collapse all").clicked() { self.browser.on.clear(); }
                return;
            }
            _ => return,
        };
        let s = self.song();
        match leaf {
            Leaf::Pattern(id) => self.pattern_menu(ui, id),
            Leaf::Channel(id) => self.channel_menu(ui, id),
            Leaf::Track(k) => self.strip_menu(ui, *k),
            Leaf::Drag(Drag::Sound(x)) => {
                header(ui, &row.name);
                if ui.button("Hear it").clicked() { self.preview(x); }
                if ui.button("Add as a new channel").clicked() { self.add_sampler(x); }
                let c = s.channel(&self.ch).filter(|c| c.kind == "sampler");
                if ui.add_enabled(c.is_some(), Button::new(c.map_or("Load into the selected sampler".into(), |c| format!("Load into “{}”", c.name)))).clicked() { let (id, x) = (self.ch.clone(), x.clone()); self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.name = sound_name(&x); c.sample = Some(x); }); }
                if ui.button("Place in the playlist").clicked() { self.add_clip(x, None); }
                if let Some(d) = musico_core::sample::file_of(x, &self.dirs.roots(&self.doc.folder)).and_then(|p| p.parent().map(Path::to_path_buf)) && ui.button("Open its folder").clicked() { self.show_folder(&d); }
            }
            Leaf::Drag(Drag::Inst(k, p)) => {
                header(ui, &row.name);
                let own = musico_core::defs::instrument(k).is_some();
                if own && ui.button("Try it").clicked() { self.try_inst(k, p); }
                if ui.button("Add as a new channel").clicked() { self.add_inst(k, p); }
                let c = s.channel(&self.ch).filter(|c| own && k != "sampler" && c.kind == "synth");
                if ui.add_enabled(c.is_some(), Button::new(c.map_or("Load into the selected channel".into(), |c| format!("Load into “{}”", c.name)))).clicked() { let id = self.ch.clone(); self.edit(|d| if let Some(c) = d.channel_mut(&id) { c.synth = Some(k.clone()); c.preset = Some(p.clone()); c.params.clear(); c.name = p.clone(); }); }
            }
            Leaf::Drag(Drag::Fx(k)) => {
                header(ui, &row.name);
                let n = self.ins;
                if ui.button(format!("Add to {}", s.mixer.get(n).map_or("the mixer", |m| m.name.as_str()))).clicked() { self.add_fx(n, k); }
                if n != 0 && ui.button("Add to the master").clicked() { self.add_fx(0, k); }
            }
            Leaf::Drag(Drag::Pattern(_)) | Leaf::Do(_) => { header(ui, &row.name); if ui.button("Open").clicked() && let Leaf::Do(k) = leaf { self.browser_do(*k); } }
        }
    }
    fn browser_do(&mut self, k: u8) { match k { 0 => self.open_sounds(), 1 => self.add_sound_folder(), 2 => { let d = self.doc.folder.join("exports"); self.show_folder(&d); } 3 => self.open_cloud(), 4 => self.open_copilot(1), _ => self.open_agents() } }

    pub fn browser_ui(&mut self, ui: &mut Ui, area: Rect) -> Rect {
        if !self.browser.open { return area; }
        const W: f32 = 250.0;
        let t = th();
        let r = Rect::from_min_size(area.min, vec2(W, area.height()));
        shade(ui.painter(), r, 0, t.bg2, t.bg);
        ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, t.line));
        put(ui.painter(), r.min + vec2(9.0, 14.0), Align2::LEFT_CENTER, "BROWSER", bold(10.0), t.muted);
        let f = Rect::from_min_size(r.min + vec2(8.0, 26.0), vec2(W - 17.0, 27.0));
        sunken(ui.painter(), f, 6);
        ui.put(f.shrink2(vec2(9.0, 4.0)), TextEdit::singleline(&mut self.browser.find).hint_text(RichText::new("Search…").color(t.dim)).frame(Frame::NONE).margin(vec2(0.0, 1.0)).font(ui_font(12.5)));
        if let Some(v) = self.browser.found.as_ref().and_then(|r| r.try_recv().ok()) { self.browser.packs = v; self.browser.found = None; }
        let song = self.doc.folder.clone();
        self.browser.own(&song);
        let rows = self.rows(false);
        const H: f32 = 24.0;
        let lr = Rect::from_min_max(r.min + vec2(0.0, 60.0), r.max - vec2(2.0, 0.0));
        let mut act = None;
        let mut c = ui.new_child(UiBuilder::new().max_rect(lr));
        c.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(&mut c, H, rows.len(), |ui, range| for i in range {
            let row = &rows[i];
            let (rr, _) = ui.allocate_exact_size(vec2(lr.width() - 10.0, H), Sense::hover());
            let resp = ui.interact(rr, ui.scope_id().with((i, &row.name)), if matches!(row.leaf, Some(Leaf::Drag(_) | Leaf::Pattern(_))) { Sense::click_and_drag() } else { Sense::click() });
            let p = ui.painter();
            let here = match &row.leaf { Some(Leaf::Channel(id)) => *id == self.ch, Some(Leaf::Pattern(id)) => *id == self.doc.song().current_pattern, Some(Leaf::Track(k)) => *k == self.ins, _ => false };
            if resp.hovered() || here { p.rect_filled(rr.shrink2(vec2(4.0, 1.0)), 5, alpha(t.panel3, if here { 0.9 } else { 0.55 })); }
            let x = rr.left() + 12.0 + f32::from(row.depth) * 26.0;
            for d in 0..row.depth { p.vline(rr.left() + 16.0 + f32::from(d) * 26.0, rr.y_range(), Stroke::new(1.0, alpha(t.line2, 0.6))); }
            if let Some(k) = &row.key {
                let open = !self.browser.find.is_empty() || self.browser.on.contains(k);
                let c = pos2(x + 4.0, rr.center().y);
                p.add(Shape::convex_polygon(if open { vec![c + vec2(-3.0, -1.5), c + vec2(3.0, -1.5), c + vec2(0.0, 2.5)] } else { vec![c + vec2(-1.5, -3.0), c + vec2(2.5, 0.0), c + vec2(-1.5, 3.0)] }, t.dim, Stroke::NONE));
                folder(p, Rect::from_min_size(pos2(x + 16.0, rr.center().y - 7.5), vec2(20.0, 14.0)), row.color, &row.glyph);
                put_in(p, Rect::from_min_max(pos2(x + 44.0, rr.top()), pos2(rr.right() - 26.0, rr.bottom())), Align::Min, &row.name, ui_font(12.5), t.text);
                put(p, pos2(rr.right() - 6.0, rr.center().y), Align2::RIGHT_CENTER, &row.count.to_string(), mono(9.0), t.dim);
                if resp.hovered() { self.hint = row.tip.clone(); }
                if resp.clicked() { act = Some((i, 0)); }
            } else {
                p.rect_filled(Rect::from_center_size(pos2(x + 8.0, rr.center().y), Vec2::splat(7.0)), 2, row.color);
                put_in(p, Rect::from_min_max(pos2(x + 20.0, rr.top()), pos2(rr.right() - 4.0, rr.bottom())), Align::Min, &row.name, ui_font(12.5), mix(t.text, t.muted, 0.35));
                match &row.leaf { Some(Leaf::Drag(d)) => resp.dnd_set_drag_payload(d.clone()), Some(Leaf::Pattern(id)) => resp.dnd_set_drag_payload(Drag::Pattern(id.clone())), _ => {} }
                if resp.hovered() { self.hint = row.tip.clone(); }
                if resp.double_clicked() { act = Some((i, 2)); } else if resp.clicked() { act = Some((i, 1)); }
            }
            resp.context_menu(|ui| { ui.set_min_width(200.0); self.row_menu(ui, row); });
        });
        if let Some((i, how)) = act {
            let row = &rows[i];
            match (&row.leaf, how) {
                (None, _) => if let Some(k) = &row.key { if !self.browser.on.remove(k) { self.browser.on.insert(k.clone()); } },
                (Some(Leaf::Pattern(id)), _) => self.go_pattern(id),
                (Some(Leaf::Channel(id)), h) => { self.ch = id.clone(); if h == 2 { self.wins.open(&self.ctx.clone(), Win::Inst(id.clone())); } }
                (Some(Leaf::Track(k)), _) => { self.ins = *k; self.monitor(); self.wins.open(&self.ctx.clone(), Win::Mixer); }
                (Some(Leaf::Drag(Drag::Sound(s))), 2) => self.add_sampler(s),
                (Some(Leaf::Drag(Drag::Sound(s))), _) => self.preview(s),
                (Some(Leaf::Drag(Drag::Inst(k, p))), 2) => { self.wins.close(&Win::Try); self.add_inst(k, p); }
                (Some(Leaf::Drag(Drag::Inst(k, p))), _) if musico_core::defs::instrument(k).is_some() => self.try_inst(k, p),
                (Some(Leaf::Do(k)), 1) => self.browser_do(*k),
                (Some(Leaf::Drag(Drag::Fx(k))), 2) => { let n = self.ins; self.add_fx(n, k); }
                _ => {}
            }
        }
        Rect::from_min_max(pos2(r.right() + 1.0, area.top()), area.max)
    }

    /// What is being dragged goes along with the pointer.
    pub fn drag_label(&self) {
        let t = th();
        if let (Some(d), Some(p)) = (DragAndDrop::payload::<Drag>(&self.ctx), self.ctx.pointer_latest_pos()) {
            let n = match &*d { Drag::Sound(s) => sound_name(s), Drag::Inst(k, p) => crate::vst::unkey(k).map_or_else(|| p.clone(), |x| x.0.into()), Drag::Fx(k) => crate::app::new_fx(k).label().to_string(), Drag::Pattern(id) => self.doc.song().pattern(id).map(|p| p.name.clone()).unwrap_or_default() };
            let pt = self.ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("drag")));
            let g = pt.layout_no_wrap(n, bold(12.0), t.ink);
            let r = Rect::from_min_size(p + vec2(12.0, 8.0), g.size() + vec2(18.0, 10.0));
            pt.rect_filled(r, 6, t.accent);
            pt.galley(r.min + vec2(9.0, 5.0), g, t.ink);
        }
    }
}

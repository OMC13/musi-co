//! The browser on the left: the song's parts, instruments, effects and sounds, to click, double-click or drag.
use crate::app::{App, Drag, sound_name};
use crate::look::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::defs;
use musico_core::packs;
use musico_core::store::Dirs;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::path::Path;

pub struct Browser { pub open: bool, find: String, on: HashSet<String>, packs: Vec<(String, Vec<String>)> }
enum Leaf { Pattern(String), Channel(String), Track(usize), Drag(Drag) }
struct Row { depth: u8, key: Option<String>, name: String, glyph: String, color: Color32, count: usize, leaf: Option<Leaf>, tip: String }

impl Browser {
    pub fn packs(&self) -> &[(String, Vec<String>)] { &self.packs }
    /// After a sound was added on disk.
    pub fn look(&mut self, dirs: &Dirs) { self.packs = Browser::new(dirs).packs; }
    pub fn new(dirs: &Dirs) -> Browser {
        let mut m: BTreeMap<String, Vec<String>> = packs::list().into_iter().collect();
        // packs and downloaded sounds that are already on this computer
        for root in [&dirs.old, &dirs.own] { for (dir, pre) in [("packs", "pack"), ("sounds", "sound")] { scan(&root.join(dir), &root.join(dir), pre, 0, &mut m); } }
        for v in m.values_mut() { v.sort(); v.dedup(); }
        Browser { open: true, find: String::new(), on: ["song", "inst", "packs"].map(String::from).into(), packs: m.into_iter().collect() }
    }
}
fn scan(root: &Path, dir: &Path, pre: &str, depth: u8, m: &mut BTreeMap<String, Vec<String>>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        if p.is_dir() { if depth < 4 { scan(root, &p, pre, depth + 1, m); } continue; }
        if !p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["wav", "mp3", "flac", "ogg", "aif", "aiff", "m4a"].contains(&x.to_lowercase().as_str())) { continue; }
        let Ok(rel) = p.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let Some((folder, _)) = rel.rsplit_once('/') else { continue };
        m.entry(folder.into()).or_default().push(format!("{pre}:{rel}"));
    }
}
fn pack_look(n: &str) -> (String, Color32) {
    let l = n.to_lowercase();
    defs().pack_icons.iter().find(|(k, _)| l.contains(k.as_str())).map_or(("disc".into(), hex("#8C9BFF")), |(_, v)| (v[0].as_str().unwrap_or("disc").into(), hex(v[1].as_str().unwrap_or("#8C9BFF"))))
}

impl App {
    fn rows(&self) -> Vec<Row> {
        let (t, s) = (th(), self.doc.song());
        let q = self.browser.find.trim().to_lowercase();
        let mut out: Vec<Row> = vec![];
        let on = |k: &str| !q.is_empty() || self.browser.on.contains(k);
        // a group with its rows; while searching, only the rows that match and the groups that hold them
        let group = |depth: u8, key: &str, name: &str, glyph: &str, color: Color32, kids: Vec<Row>| {
            let kids: Vec<Row> = if q.is_empty() || name.to_lowercase().contains(&q) { kids } else { kids.into_iter().filter(|r| r.key.is_some() || r.name.to_lowercase().contains(&q)).collect() };
            if !q.is_empty() && kids.is_empty() { return vec![]; }
            let mut v = vec![Row { depth, key: Some(key.into()), name: name.into(), glyph: glyph.into(), color, count: kids.iter().filter(|k| k.depth == depth + 1).count(), leaf: None, tip: String::new() }];
            if on(key) { v.extend(kids); }
            v
        };
        let leaf = |depth: u8, name: &str, color: Color32, leaf: Leaf, tip: &str| Row { depth, key: None, name: name.into(), glyph: String::new(), color, count: 0, leaf: Some(leaf), tip: tip.into() };
        let mut kids = group(1, "pat", "Patterns", "grid", hex("#FF8A3D"), s.patterns.iter().map(|p| leaf(2, &p.name, hex(&p.color), Leaf::Pattern(p.id.clone()), "Click to choose it, or drag it to the playlist")).collect());
        kids.extend(group(1, "chan", "Channels", "bars", hex("#9BD36A"), s.channels.iter().map(|c| leaf(2, &c.name, hex(&c.color), Leaf::Channel(c.id.clone()), "Click to choose it, double-click to open it")).collect()));
        kids.extend(group(1, "mix", "Mixer", "mixer", t.amber, s.mixer.iter().enumerate().map(|(i, m)| leaf(2, &if i == 0 { m.name.clone() } else { format!("{i} · {}", m.name) }, t.amber, Leaf::Track(i), "Click to choose this mixer track")).collect()));
        out.extend(group(0, "song", "Current project", "star", t.amber, kids));
        let mut kids = vec![];
        for (k, u) in &defs().instruments {
            let c = hex(&u.color);
            kids.extend(group(1, &format!("i:{k}"), &u.label, &u.glyph, c, u.presets.keys().map(|p| leaf(2, p, c, Leaf::Drag(Drag::Inst(k.clone(), p.clone())), "Double-click or drag to add it")).collect()));
        }
        out.extend(group(0, "inst", "Instruments", "piano", hex("#FF5A3C"), kids));
        out.extend(group(0, "fx", "Effects", "knob", hex("#8C9BFF"), defs().effects.iter().map(|(k, u)| leaf(1, &u.label, hex("#8C9BFF"), Leaf::Drag(Drag::Fx(k.clone())), &u.about)).collect()));
        let vc = hex("#B78CFF");
        let (list, running) = { let s = self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()); (s.list.clone(), s.running) };
        let part = |inst: bool| list.iter().filter(|f| f.inst == inst).map(|f| leaf(2, &f.name, vc, Leaf::Drag(if inst { Drag::Inst(f.key(), String::new()) } else { Drag::Fx(f.key()) }), &format!("{} · {}. Double-click or drag to add it", f.vendor, f.kind))).collect::<Vec<_>>();
        let mut kids = group(1, "vi", "Instruments", "piano", vc, part(true));
        kids.extend(group(1, "vf", "Effects", "knob", vc, part(false)));
        out.extend(group(0, "vst", if running { "Plugins (looking…)" } else { "Plugins" }, "box", vc, kids));
        let mut kids = vec![];
        for (n, v) in &self.browser.packs {
            let (g, c) = pack_look(n);
            kids.extend(group(1, &format!("p:{n}"), n, &g, c, v.iter().map(|x| leaf(2, &sound_name(x), c, Leaf::Drag(Drag::Sound(x.clone())), "Click to hear it, double-click to add it, or drag it to the rack or playlist")).collect()));
        }
        out.extend(group(0, "packs", "Packs", "box", t.pulse, kids));
        out
    }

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
        let rows = self.rows();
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
                if resp.clicked() { act = Some((i, 0)); }
            } else {
                p.rect_filled(Rect::from_center_size(pos2(x + 8.0, rr.center().y), Vec2::splat(7.0)), 2, row.color);
                put_in(p, Rect::from_min_max(pos2(x + 20.0, rr.top()), pos2(rr.right() - 4.0, rr.bottom())), Align::Min, &row.name, ui_font(12.5), mix(t.text, t.muted, 0.35));
                match &row.leaf { Some(Leaf::Drag(d)) => resp.dnd_set_drag_payload(d.clone()), Some(Leaf::Pattern(id)) => resp.dnd_set_drag_payload(Drag::Pattern(id.clone())), _ => {} }
                if resp.hovered() { self.hint = row.tip.clone(); }
                if resp.double_clicked() { act = Some((i, 2)); } else if resp.clicked() { act = Some((i, 1)); }
            }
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
                (Some(Leaf::Drag(Drag::Inst(k, p))), 2) => self.add_inst(k, p),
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

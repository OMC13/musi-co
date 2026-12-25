//! The playlist: patterns and recordings along the song.
use crate::app::{App, Drag, Tool};
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::model::*;
use std::collections::HashSet;

enum Act {
    /// The clips being moved, as they were, and where they were taken: beat, track.
    Move(Vec<Clip>, f64, i64),
    /// Which clip, as it was, and whether its left edge moves.
    Size(Clip, bool),
    /// The right button: a menu when it is let go, deleting once it moves.
    Right(Pos2, Option<String>),
    Paint(f64), Erase, Mute(HashSet<String>), Box(Pos2), Seek, Pan(Pos2, Vec2),
}
pub struct List { pub mark: f64, pub sel: HashSet<String>, pub clip: Vec<Clip>, /// The sound that a click places, instead of the pattern.
    pub brush: Option<String>, zoom: f32, at: Vec2, act: Option<Act> }
impl Default for List { fn default() -> Self { List { mark: 0.0, sel: HashSet::new(), clip: vec![], brush: None, zoom: 22.0, at: Vec2::ZERO, act: None } } }

impl List { /// Scrolls so that this beat is near the left edge.
    pub fn show(&mut self, beat: f64) { self.at.x = (beat as f32 * self.zoom - 40.0).max(0.0); } }

const PICK: f32 = 134.0;
const HEADS: f32 = 132.0;
const RULER: f32 = 24.0;
const TH: f32 = 46.0;

impl App {
    pub fn playlist_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect) {
        let t = th();
        let s = self.song();
        let mut x = head.left();
        let tools = [Tool::Draw, Tool::Paint, Tool::Delete, Tool::Mute];
        let b: Vec<(&str, bool)> = ["t:draw|Draw", "t:paint|Paint", "t:erase|Delete", "t:mute|Mute"].into_iter().zip(tools.iter().map(|k| *k == self.tool)).collect();
        if let Some(i) = self.head_btns(ui, &mut x, head, &b) { self.tool = tools[i]; }
        x += 8.0;
        if let Some(i) = self.head_btns(ui, &mut x, head, &[("−", false), ("+", false)]) { self.list.zoom = (self.list.zoom * if i == 0 { 0.75 } else { 1.333 }).clamp(3.0, 300.0); }

        let mut left = body.left();
        if body.width() > 620.0 { self.pattern_list(ui, Rect::from_min_size(body.min, vec2(PICK, body.height()))); left += PICK; }
        let grid = Rect::from_min_max(pos2(left + HEADS, body.top() + RULER), body.max);
        let ruler = Rect::from_min_max(pos2(grid.left(), body.top()), pos2(body.right(), grid.top()));
        let resp = ui.interact(grid, ui.scope_id().with("grid"), Sense::click_and_drag());
        let rr = ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());
        let ptr = ui.ctx().pointer_latest_pos().unwrap_or_default();

        if ui.rect_contains_pointer(body) {
            let (d, ctrl, shift, zoom) = ui.input_mut(|i| (std::mem::take(&mut i.smooth_scroll_delta), i.modifiers.command, i.modifiers.shift, i.zoom_delta()));
            if ctrl || zoom != 1.0 {
                let old = self.list.zoom;
                self.list.zoom = (old * zoom).clamp(3.0, 300.0);
                let b = (ptr.x - grid.left() + self.list.at.x) / old; // the beat under the pointer stays there
                self.list.at.x += b * (self.list.zoom - old);
            } else { self.list.at -= if shift && d.x == 0.0 { vec2(d.y, 0.0) } else { d }; }
        }
        let z = self.list.zoom;
        let end = s.song_beats().max(64.0) as f32 + 64.0;
        self.list.at = self.list.at.clamp(Vec2::ZERO, vec2((end * z - grid.width()).max(0.0), (s.playlist.tracks.len() as f32 * TH - grid.height()).max(0.0)));
        // while playing, turn the page when the playhead leaves the view
        let live = s.song_mode() && self.playing();
        let now = if s.song_mode() { self.pos() } else { self.list.mark };
        if live && self.list.act.is_none() { let x = now as f32 * z - self.list.at.x; if x > grid.width() - 20.0 || x < 0.0 { self.list.at.x = (now as f32 * z - 40.0).max(0.0); } }
        let at = self.list.at;
        let bx = |b: f64| grid.left() + b as f32 * z - at.x;
        let ty = |k: usize| grid.top() + k as f32 * TH - at.y;

        // the grid
        let p = ui.painter().with_clip_rect(grid.intersect(ui.clip_rect()));
        p.rect_filled(grid, 0, t.cv_bg);
        for k in 0..s.playlist.tracks.len() { let y = ty(k); if y > grid.bottom() || y + TH < grid.top() { continue; } p.rect_filled(Rect::from_min_size(pos2(grid.left(), y), vec2(grid.width(), TH - 1.0)), 0, if k % 2 == 0 { t.row_a } else { t.row_b }); }
        let from = f64::from(at.x / z);
        let step = if z > 60.0 { 0.25 } else if z > 12.0 { 1.0 } else { s.sig };
        let mut b = (from / step).floor() * step;
        while bx(b) < grid.right() { let bar = (b / s.sig).fract().abs() < 1e-6; p.vline(bx(b), grid.y_range(), Stroke::new(1.0, if bar { t.grid_bar } else if b.fract() == 0.0 { t.grid_beat } else { alpha(t.grid_beat, 0.5) })); b += step; }

        // the clips
        let ids: Vec<Rect> = s.playlist.clips.iter().map(|c| Rect::from_min_size(pos2(bx(c.start), ty(c.track) + 1.0), vec2((c.len as f32 * z).max(3.0), TH - 3.0))).collect();
        for (c, r) in s.playlist.clips.iter().zip(&ids) {
            if !r.intersects(grid) { continue; }
            let off = c.mute || s.playlist.tracks.get(c.track).is_some_and(|t| t.mute);
            self.clip(&p, &s, c, *r, off, self.list.sel.contains(&c.id));
        }

        // what the mouse does
        let hit = resp.contains_pointer().then(|| ids.iter().rposition(|r| r.contains(ptr))).flatten();
        let beat = f64::from((ptr.x - grid.left() + at.x) / z).max(0.0);
        let track = (((ptr.y - grid.top() + at.y) / TH).floor().max(0.0) as usize).min(s.playlist.tracks.len().saturating_sub(1));
        let (down, press, sec, mid, dbl, m) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.secondary_down(), i.pointer.button_down(PointerButton::Middle), i.pointer.button_double_clicked(PointerButton::Primary), i.modifiers));
        let edge = hit.map(|i| { let r = ids[i]; let e = (r.width() * 0.25).min(8.0); (ptr.x > r.right() - e, ptr.x < r.left() + e && r.width() > 24.0) });
        if resp.contains_pointer() {
            ui.ctx().set_cursor_icon(match (hit, edge) { (_, Some((a, b))) if (a || b) && self.tool == Tool::Draw => CursorIcon::ResizeHorizontal, (Some(_), _) if self.tool == Tool::Draw => CursorIcon::Move, _ => CursorIcon::Default });
            self.hint = "Click places the pattern, drag moves, edges change the length, right-click shows more, right-drag deletes, Ctrl+drag selects, Shift+drag copies".into();
            if dbl && let Some(i) = hit {
                let c = &s.playlist.clips[i];
                if c.kind == "pattern" { self.go_pattern(&c.target.clone()); self.wins.open(&self.ctx.clone(), Win::Rack); }
                self.list.act = None;
            } else if press { self.press(&s, hit, edge, beat, track, m, ptr); }
            if ui.input(|i| i.pointer.secondary_pressed()) && self.list.act.is_none() { self.list.act = Some(Act::Right(ptr, hit.map(|i| s.playlist.clips[i].id.clone()))); }
            if mid && self.list.act.is_none() { self.list.act = Some(Act::Pan(ptr, at)); }
        }
        if rr.contains_pointer() && press { self.list.act = Some(Act::Seek); }
        if !down && !sec && !mid { if matches!(self.list.act, Some(Act::Move(..) | Act::Size(..))) && ui.input(|i| i.pointer.any_released()) { self.edit(|d| { let n = d.playlist.clips.iter().map(|c| c.track + 1).max().unwrap_or(0); while d.playlist.tracks.len() < n { d.add_track(); } }); }
            if let Some(Act::Right(at, id)) = self.list.act.take() {
                if let Some(id) = &id && !self.list.sel.contains(id) { self.list.sel = [id.clone()].into(); }
                let b = self.snapped(beat);
                self.spot = Some((at, id.map_or(crate::menus::Spot::Line(track, b), crate::menus::Spot::Clip), false));
            } }
        self.drag(ui, &s, grid, hit, beat, track, ptr, &ids);

        // drop from the browser
        if resp.dnd_hover_payload::<Drag>().is_some() { let b = self.snapped(beat); p.rect_stroke(Rect::from_min_size(pos2(bx(b), ty(track) + 1.0), vec2(4.0 * z, TH - 3.0)), 4, Stroke::new(1.5, t.accent), StrokeKind::Inside); }
        if let Some(d) = resp.dnd_release_payload::<Drag>() {
            let b = self.snapped(beat);
            match &*d { Drag::Pattern(id) => { self.edit(|d| { d.place_pattern(id, b, track); d.mode = "song".into(); }); } Drag::Sound(x) => self.add_clip(x, Some((b, track))), Drag::Inst(k, p) => self.add_inst(k, p), Drag::Fx(_) => {} }
        }

        // ruler, track heads, playhead
        let rp = ui.painter().with_clip_rect(ruler.intersect(ui.clip_rect()));
        rp.rect_filled(ruler, 0, t.ruler);
        let every = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0].into_iter().find(|e| *e as f32 * s.sig as f32 * z > 36.0).unwrap_or(64.0);
        let mut bar = (from / s.sig / every).floor() * every;
        while bx(bar * s.sig) < ruler.right() { let x = bx(bar * s.sig); rp.vline(x, (ruler.bottom() - 9.0)..=ruler.bottom(), Stroke::new(1.0, t.dim)); put(&rp, pos2(x + 4.0, ruler.center().y), Align2::LEFT_CENTER, &format!("{}", bar as i64 + 1), mono(10.5), t.muted); bar += every; }
        let mx = bx(self.list.mark);
        rp.add(Shape::convex_polygon(vec![pos2(mx - 1.0, ruler.top()), pos2(mx + 8.0, ruler.top()), pos2(mx - 1.0, ruler.top() + 10.0)], t.accent, Stroke::NONE));
        let hp = ui.painter().with_clip_rect(ui.clip_rect());
        hp.rect_filled(Rect::from_min_max(pos2(left, body.top()), pos2(grid.left(), grid.top())), 0, t.ruler);
        put(&hp, pos2(left + 10.0, ruler.center().y), Align2::LEFT_CENTER, "SONG", bold(10.5), t.muted);
        self.heads(ui, &s, Rect::from_min_max(pos2(left, grid.top()), pos2(grid.left(), grid.bottom())), at.y);
        let x = bx(now);
        if s.song_mode() || self.list.mark > 0.0 { p.vline(x, grid.y_range(), Stroke::new(1.5, if live { hex("#FFFFFF") } else { alpha(t.text, 0.7) })); }
    }

    fn press(&mut self, s: &Song, hit: Option<usize>, edge: Option<(bool, bool)>, beat: f64, track: usize, m: Modifiers, ptr: Pos2) {
        self.wins.open(&self.ctx.clone(), Win::Playlist);
        if m.command { if !m.shift { self.list.sel.clear(); } self.list.act = Some(Act::Box(ptr)); return; }
        match (self.tool, hit) {
            (Tool::Delete, _) => self.list.act = Some(Act::Erase),
            (Tool::Mute, _) => self.list.act = Some(Act::Mute(HashSet::new())),
            (_, Some(i)) => {
                let c = s.playlist.clips[i].clone();
                if !self.list.sel.contains(&c.id) { self.list.sel = [c.id.clone()].into(); }
                if c.kind == "pattern" { self.go_pattern(&c.target); }
                if let Some((r, l)) = edge.filter(|(r, l)| *r || *l) { let _ = r; self.list.act = Some(Act::Size(c, l)); return; }
                let mut v: Vec<Clip> = s.playlist.clips.iter().filter(|c| self.list.sel.contains(&c.id)).cloned().collect();
                if m.shift {
                    for c in &mut v { c.id = uid(); }
                    self.list.sel = v.iter().map(|c| c.id.clone()).collect();
                    let n = v.clone();
                    self.edit(|d| d.playlist.clips.extend(n));
                }
                self.list.act = Some(Act::Move(v, beat, track as i64));
            }
            (tool, None) => {
                self.list.sel.clear();
                let b = self.snapped(beat);
                let new = self.stamp(b, track);
                if tool == Tool::Paint { self.list.act = Some(Act::Paint(b)); }
                else if let Some(c) = new.and_then(|id| self.doc.song().playlist.clips.iter().find(|c| c.id == id).cloned()) { self.list.sel = [c.id.clone()].into(); self.list.act = Some(Act::Move(vec![c], beat, track as i64)); }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn drag(&mut self, ui: &Ui, s: &Song, grid: Rect, hit: Option<usize>, beat: f64, track: usize, ptr: Pos2, ids: &[Rect]) {
        let Some(mut act) = self.list.act.take() else { return };
        match &mut act {
            Act::Seek => { let b = self.rounded(beat); if (b - self.list.mark).abs() > 1e-9 || ui.input(|i| i.pointer.primary_pressed()) { self.list.mark = b; if s.song_mode() { self.send(Cmd::Seek(b)); } } }
            Act::Pan(from, at) => self.list.at = *at - (ptr - *from),
            Act::Right(from, id) => if (ptr - *from).length() > 5.0 { let id = id.take(); act = Act::Erase; if let Some(id) = id { self.list.sel.remove(&id); self.edit(|d| d.playlist.clips.retain(|c| c.id != id)); } },
            Act::Erase => if let Some(i) = hit { let id = s.playlist.clips[i].id.clone(); self.list.sel.remove(&id); self.edit(|d| d.playlist.clips.retain(|c| c.id != id)); },
            Act::Mute(done) => if let Some(i) = hit { let id = s.playlist.clips[i].id.clone(); if done.insert(id.clone()) { self.edit(|d| for c in &mut d.playlist.clips { if c.id == id { c.mute ^= true; } }); } },
            Act::Paint(last) => {
                let len = self.brush_len();
                let b = *last + ((beat - *last) / len).floor() * len;
                let taken = s.playlist.clips.iter().any(|c| c.track == track && c.start < b + len - 1e-6 && b < c.start + c.len - 1e-6);
                if b >= 0.0 && !taken { self.stamp(b, track); }
            }
            Act::Move(v, b0, t0) => {
                let lead = v.iter().map(|c| c.start).fold(f64::MAX, f64::min);
                let first = v.first().map_or(0.0, |c| c.start);
                let by = (self.rounded(first + beat - *b0) - first).max(-lead);
                let dt = (track as i64 - *t0).max(-(v.iter().map(|c| c.track).min().unwrap_or(0) as i64));
                let moved = v.iter().filter_map(|c| s.playlist.clips.iter().find(|x| x.id == c.id).map(|x| (x.start - c.start - by).abs() > 1e-9 || x.track as i64 != c.track as i64 + dt)).any(|x| x);
                if moved { self.edit(|d| for c in v.iter() { if let Some(x) = d.playlist.clips.iter_mut().find(|x| x.id == c.id) { x.start = c.start + by; x.track = (c.track as i64 + dt) as usize; } }); }
            }
            Act::Size(c, left) => {
                let b = self.rounded(beat);
                let least = if self.snap_beats() > 0.0 { self.snap_beats().min(c.len) } else { 0.05 };
                let audio = c.kind == "audio";
                let bps = s.bpm / 60.0;
                let mut n = c.clone();
                if *left {
                    let mut by = b.min(c.start + c.len - least) - c.start;
                    if audio { by = by.max(-c.off * bps); }
                    by = by.max(-c.start);
                    n.start += by; n.len -= by;
                    n.off = if audio { c.off + by / bps } else { let l = s.pattern(&c.target).map_or(4.0, |p| s.pattern_beats(p)); (c.off + by).rem_euclid(l) };
                } else {
                    n.len = (b - c.start).max(least);
                    if let (true, Some(d)) = (audio, c.dur_sec) { n.len = n.len.min(((d - c.off) * bps).max(0.05)); }
                }
                if s.playlist.clips.iter().any(|x| x.id == n.id && ((x.len - n.len).abs() > 1e-9 || (x.start - n.start).abs() > 1e-9)) { self.edit(|d| if let Some(x) = d.playlist.clips.iter_mut().find(|x| x.id == n.id) { *x = n; }); }
            }
            Act::Box(from) => {
                let r = Rect::from_two_pos(*from, ptr);
                let p = ui.painter().with_clip_rect(grid);
                p.rect(r, 2, alpha(th().accent, 0.12), Stroke::new(1.0, th().accent), StrokeKind::Inside);
                self.list.sel = s.playlist.clips.iter().zip(ids).filter(|(_, b)| b.intersects(r)).map(|(c, _)| c.id.clone()).collect();
            }
        }
        self.list.act = Some(act);
    }

    /// The sound chosen for placing: its channel, and how long it is in seconds.
    fn sound_brush(&self) -> Option<(String, f64)> {
        let s = self.doc.song();
        let c = s.channel(self.list.brush.as_deref()?).filter(|c| c.kind == "audio")?;
        let d = s.playlist.clips.iter().filter(|x| x.target == c.id).find_map(|x| x.dur_sec).or_else(|| Some(self.bank.wait(c.file.as_deref()?).ok()?.secs()))?;
        Some((c.id.clone(), d))
    }
    fn brush_len(&self) -> f64 { let s = self.doc.song(); self.sound_brush().map_or_else(|| s.pattern_beats(s.cur()), |b| b.1 * s.bpm / 60.0) }
    /// Places the chosen pattern or sound; its id.
    fn stamp(&mut self, start: f64, track: usize) -> Option<String> {
        let b = self.sound_brush();
        self.edit(|d| {
            d.mode = "song".into();
            let Some((id, secs)) = b else { let id = d.current_pattern.clone(); return d.place_pattern(&id, start, track) };
            let c = Clip { id: uid(), track, kind: "audio".into(), target: id, start, len: secs * d.bpm / 60.0, dur_sec: Some(secs), ..Default::default() };
            let id = c.id.clone();
            d.playlist.clips.push(c);
            Some(id)
        })
    }

    fn clip(&mut self, p: &Painter, s: &Song, c: &Clip, r: Rect, off: bool, sel: bool) {
        let t = th();
        let (name, color) = if c.kind == "pattern" { s.pattern(&c.target).map_or(("?", t.dim), |x| (x.name.as_str(), hex(&x.color))) } else { s.channel(&c.target).map_or(("?", t.dim), |x| (x.name.as_str(), hex(&x.color))) };
        let color = if off { mix(color, t.dim, 0.75) } else { color };
        p.rect_filled(r, 4, mix(color, t.cv_bg, 0.72));
        let top = Rect::from_min_size(r.min, vec2(r.width(), 13.0));
        p.rect_filled(top, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, color);
        if r.width() > 14.0 { let g = line(p, name, ui_font(10.0), hex("#101216"), r.width() - 8.0); p.galley(top.min + vec2(5.0, 0.5), g, hex("#101216")); }
        let b = Rect::from_min_max(pos2(r.left() + 1.0, top.bottom() + 2.0), r.max - vec2(1.0, 3.0));
        let vis = b.intersect(p.clip_rect());
        let z = r.width() / c.len as f32;
        let ink = mix(color, Color32::WHITE, 0.62);
        if vis.width() <= 0.0 {}
        else if c.kind == "pattern" {
            if let Some(pt) = s.pattern(&c.target) {
                let len = s.pattern_beats(pt);
                let q = p.with_clip_rect(vis);
                let rows = pt.data.len().max(1) as f32;
                let (lo, hi) = pt.data.values().flat_map(|c| &c.notes).fold((127, 0), |(a, b), n| (a.min(n.p), b.max(n.p)));
                let nh = (b.height() / ((hi - lo) as f32 + 1.0).max(8.0)).min(4.0);
                let mut base = -c.off.rem_euclid(len);
                while base < c.len {
                    let x0 = r.left() + base as f32 * z;
                    if x0 < vis.right() && x0 + len as f32 * z > vis.left() {
                        for (k, d) in pt.data.values().enumerate() {
                            let y = b.top() + (k as f32 + 0.5) / rows * b.height();
                            for (i, _) in d.steps.iter().enumerate().filter(|(_, s)| s.is_on()) { q.rect_filled(Rect::from_min_size(pos2(x0 + i as f32 * 0.25 * z, y - 1.0), vec2((0.25 * z - 1.0).max(1.0), 2.5)), 0, ink); }
                            for n in &d.notes { let y = b.bottom() - ((n.p - lo) as f32 + 1.0) * b.height() / ((hi - lo) as f32 + 1.0).max(8.0); q.rect_filled(Rect::from_min_size(pos2(x0 + n.s as f32 * z, y), vec2((n.d as f32 * z - 1.0).max(1.0), nh.max(1.5))), 0, ink); }
                        }
                    }
                    base += len;
                }
            }
        } else if let Some(w) = s.channel(&c.target).and_then(|x| x.file.clone()).and_then(|f| self.wave(&f)) {
            let dur = c.dur_sec.unwrap_or(1.0).max(0.01);
            let per = w.len() as f64 / dur; // points a second
            let secs = |x: f32| c.off + f64::from((x - r.left()) / z) * 60.0 / s.bpm;
            let mut m = Mesh::default();
            let mut x = vis.left().floor();
            while x < vis.right() {
                let (i0, i1) = ((secs(x) * per) as usize, (secs(x + 1.0) * per) as usize + 1);
                if i0 >= w.len() { break; }
                let v = w[i0..i1.min(w.len())].iter().fold(0f32, |a, b| a.max(*b)).min(1.0);
                m.add_colored_rect(Rect::from_center_size(pos2(x + 0.5, b.center().y), vec2(1.0, (v * b.height()).max(1.0))), ink);
                x += 1.0;
            }
            p.add(m);
        }
        p.rect_stroke(r, 4, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { Color32::WHITE } else { mix(color, Color32::BLACK, 0.25) }), StrokeKind::Inside);
    }

    fn heads(&mut self, ui: &mut Ui, s: &Song, r: Rect, y: f32) {
        let t = th();
        let mut u = ui.new_child(UiBuilder::new().max_rect(r).id_salt("heads"));
        u.set_clip_rect(r.intersect(ui.clip_rect()));
        u.painter().rect_filled(r, 0, t.panel);
        for (k, tr) in s.playlist.tracks.iter().enumerate() {
            let h = Rect::from_min_size(pos2(r.left(), r.top() + k as f32 * TH - y), vec2(r.width(), TH - 1.0));
            if !h.intersects(r) { continue; }
            shade(u.painter(), h, 0, t.panel3, t.panel);
            let x = u.interact(h, u.scope_id().with(k), Sense::click());
            put_in(u.painter(), Rect::from_min_size(h.min + vec2(10.0, 5.0), vec2(90.0, 18.0)), Align::Min, &tr.name, ui_font(12.0), if tr.mute { t.dim } else { t.text });
            if led(&mut u, pos2(h.right() - 14.0, h.center().y), 4.5, ("tm", k), !tr.mute, t.pulse, "Track on or off").clicked() { self.edit(|d| d.playlist.tracks[k].mute ^= true); }
            x.context_menu(|ui| self.track_menu(ui, k));
            if x.double_clicked() { self.ask = Some(crate::app::Ask::Name("Rename the track".into(), tr.name.clone(), Box::new(move |a, s| a.edit(|d| if let Some(t) = d.playlist.tracks.get_mut(k) { t.name = s; })))); }
        }
    }

    fn pattern_list(&mut self, ui: &mut Ui, r: Rect) {
        let t = th();
        shade(ui.painter(), r, 0, t.panel, t.bg2);
        put(ui.painter(), r.min + vec2(9.0, 16.0), Align2::LEFT_CENTER, "Patterns", bold(10.0), t.dim);
        let s = self.song();
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(6.0, 28.0), r.max - vec2(2.0, 4.0))).id_salt("plpat"));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for p in &s.patterns {
                let (b, x) = ui.allocate_exact_size(vec2(r.width() - 20.0, 26.0), Sense::click_and_drag());
                let on = p.id == s.current_pattern && self.list.brush.is_none();
                ui.painter().rect_filled(b, 5, if on { t.panel3 } else if x.hovered() { t.panel2 } else { t.sink2 });
                ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(3.0, b.height())), 1, hex(&p.color));
                put_in(ui.painter(), b.shrink2(vec2(9.0, 0.0)), Align::Min, &p.name, ui_font(12.0), if on { t.text } else { t.muted });
                x.dnd_set_drag_payload(Drag::Pattern(p.id.clone()));
                if x.clicked() { self.go_pattern(&p.id); }
                if x.double_clicked() { self.wins.open(&self.ctx.clone(), Win::Rack); }
                x.context_menu(|ui| self.pattern_menu(ui, &p.id));
            }
            let (b, _) = ui.allocate_exact_size(vec2(r.width() - 20.0, 26.0), Sense::hover());
            if btn(ui, b, "newpat", "+ Pattern", false).clicked() { self.new_pattern(); }
            let sounds: Vec<&Channel> = s.channels.iter().filter(|c| c.kind == "audio").collect();
            if !sounds.is_empty() { ui.add_space(6.0); ui.label(RichText::new("Sounds").font(bold(10.0)).color(t.dim)); }
            for c in sounds {
                let (b, x) = ui.allocate_exact_size(vec2(r.width() - 20.0, 26.0), Sense::click());
                let on = self.list.brush.as_ref() == Some(&c.id);
                ui.painter().rect_filled(b, 5, if on { t.panel3 } else if x.hovered() { t.panel2 } else { t.sink2 });
                ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(3.0, b.height())), 1, hex(&c.color));
                put_in(ui.painter(), b.shrink2(vec2(9.0, 0.0)), Align::Min, &c.name, ui_font(12.0), if on { t.text } else { t.muted });
                if x.on_hover_text("Click it, then click in the playlist to place it again").clicked() { self.list.brush = Some(c.id.clone()); }
            }
        });
    }
}

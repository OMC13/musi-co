//! The piano roll: the notes of one channel in the current pattern.
use crate::app::App;
use crate::look::*;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::model::*;
use std::collections::HashSet;

enum Act { /// The right button: a menu when it is let go, deleting once it moves.
    Right(Pos2, Option<usize>), Move(Vec<(usize, Note)>, f64, i32), Size(Vec<(usize, Note)>, f64), Erase, Grow(usize), Box(Pos2), Vel, Key(i32), Pan(Pos2, Vec2), Seek }
pub struct Roll { pub sel: HashSet<usize>, pub clip: Vec<Note>, pub erase: bool, zoom: f32, at: Vec2, act: Option<Act>, pub len: f64, seen: bool, sound: Option<(i32, f64)> }
impl Default for Roll { fn default() -> Self { Roll { sel: HashSet::new(), clip: vec![], erase: false, zoom: 64.0, at: Vec2::ZERO, act: None, len: 1.0, seen: false, sound: None } } }

const KW: f32 = 56.0;
const NH: f32 = 14.0;
const RULER: f32 = 22.0;
const VEL: f32 = 72.0;
fn black(p: i32) -> bool { matches!(p.rem_euclid(12), 1 | 3 | 6 | 8 | 10) }

impl App {
    pub fn piano_ui(&mut self, ui: &mut Ui, head: Rect, body: Rect) {
        let t = th();
        let s = self.song();
        let mut x = head.left();
        let w = 130f32.min(head.right() - x - 60.0);
        if w > 60.0 {
            let chans: Vec<&Channel> = s.channels.iter().filter(|c| c.kind != "audio").collect();
            let name = s.channel(&self.ch).map_or("", |c| c.name.as_str()).to_string();
            if let Some(i) = pick(ui, Rect::from_min_size(pos2(x, head.top()), vec2(w, head.height())), "rollch", &name, || chans.iter().map(|c| c.name.clone()).collect()) { self.ch = chans[i].id.clone(); self.roll.sel.clear(); self.roll.seen = false; }
            x += w + 6.0;
        }
        if let Some(i) = self.head_btns(ui, &mut x, head, &[("t:draw|Draw", !self.roll.erase), ("t:erase|Delete", self.roll.erase)]) { self.roll.erase = i == 1; }
        if x + 76.0 < head.right() {
            let now = crate::menus::LENGTHS.iter().find(|l| (l.0 - self.roll.len).abs() < 1e-6).map_or_else(|| format!("{:.2}", self.roll.len), |l| l.1.into());
            if let Some(i) = pick(ui, Rect::from_min_size(pos2(x, head.top()), vec2(70.0, head.height())), "notelen", &now, || crate::menus::LENGTHS.iter().map(|l| l.1.into()).collect()) { self.roll.len = crate::menus::LENGTHS[i].0; }
            x += 75.0;
        }
        match self.head_btns(ui, &mut x, head, &[("t:magnet|Quantize", false), ("Clear", false), ("−", false), ("+", false)]) {
            Some(0) => self.quantize(),
            Some(1) => { let id = self.ch.clone(); self.roll.sel.clear(); self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { c.notes.clear(); }); }
            Some(k) => self.roll.zoom = (self.roll.zoom * if k == 2 { 0.75 } else { 1.333 }).clamp(12.0, 600.0),
            None => {}
        }
        self.take_ui(ui, &mut x, head);
        let empty = vec![];
        let notes: &Vec<Note> = s.cur().data.get(&self.ch).map_or(&empty, |c| &c.notes);
        let len = s.pattern_beats(s.cur());
        let grid = Rect::from_min_max(body.min + vec2(KW, RULER), body.max - vec2(0.0, VEL));
        let keys = Rect::from_min_max(pos2(body.left(), grid.top()), pos2(grid.left(), grid.bottom()));
        let vel = Rect::from_min_max(pos2(grid.left(), grid.bottom() + 1.0), body.max);
        let ruler = Rect::from_min_max(pos2(grid.left(), body.top()), pos2(body.right(), grid.top()));
        if !self.roll.seen {
            // the first look at a channel: its notes in the middle, or the octave around C5
            self.roll.seen = true;
            let mid = if notes.is_empty() { 60.0 } else { notes.iter().map(|n| n.p as f32).sum::<f32>() / notes.len() as f32 };
            self.roll.at = vec2(0.0, (127.5 - mid) * NH - grid.height() / 2.0);
        }
        let resp = ui.interact(grid, ui.scope_id().with("roll"), Sense::click_and_drag());
        let kr = ui.interact(keys, ui.scope_id().with("keys"), Sense::click_and_drag());
        let vr = ui.interact(vel, ui.scope_id().with("vel"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        let rr = ui.interact(ruler, ui.scope_id().with("rruler"), Sense::click_and_drag());
        let ptr = ui.ctx().pointer_latest_pos().unwrap_or_default();
        if ui.rect_contains_pointer(body) {
            let (d, ctrl, shift, zoom) = ui.input_mut(|i| (std::mem::take(&mut i.smooth_scroll_delta), i.modifiers.command, i.modifiers.shift, i.zoom_delta()));
            if ctrl || zoom != 1.0 { let old = self.roll.zoom; self.roll.zoom = (old * zoom).clamp(12.0, 600.0); let b = (ptr.x - grid.left() + self.roll.at.x) / old; self.roll.at.x += b * (self.roll.zoom - old); }
            else { self.roll.at -= if shift && d.x == 0.0 { vec2(d.y, 0.0) } else { d }; }
        }
        let z = self.roll.zoom;
        self.roll.at = self.roll.at.clamp(Vec2::ZERO, vec2(((len as f32 + 16.0) * z - grid.width()).max(0.0), (128.0 * NH - grid.height()).max(0.0)));
        let at = self.roll.at;
        let bx = |b: f64| grid.left() + b as f32 * z - at.x;
        let py = |p: i32| grid.top() + (127 - p) as f32 * NH - at.y;

        let p = ui.painter().with_clip_rect(grid.intersect(ui.clip_rect()));
        for k in 0..128 { let y = py(k); if y > grid.bottom() || y + NH < grid.top() { continue; } p.rect_filled(Rect::from_min_size(pos2(grid.left(), y), vec2(grid.width(), NH - 1.0)), 0, if black(k) { t.pr_black } else { t.pr_white }); }
        let step = if z > 150.0 { 0.125 } else if z > 34.0 { 0.25 } else { 1.0 };
        let mut b = (f64::from(at.x / z) / step).floor() * step;
        while bx(b) < grid.right() { let bar = (b / s.sig).fract().abs() < 1e-6; p.vline(bx(b), grid.y_range(), Stroke::new(1.0, if bar { t.dim } else if b.fract() == 0.0 { t.grid_bar } else { t.grid_line })); b += step; }
        // past the end of the pattern
        let e = bx(len);
        if e < grid.right() { p.rect_filled(Rect::from_min_max(pos2(e.max(grid.left()), grid.top()), grid.max), 0, Color32::from_black_alpha(if t.dark { 90 } else { 30 })); }
        // the other channels, faintly
        for (id, c) in &s.cur().data { if *id != self.ch { for n in &c.notes { p.rect_filled(Rect::from_min_size(pos2(bx(n.s), py(n.p)), vec2((n.d as f32 * z - 1.0).max(2.0), NH - 1.0)), 2, alpha(t.muted, 0.14)); } } }
        let color = s.channel(&self.ch).map_or(t.accent, |c| hex(&c.color));
        let rects: Vec<Rect> = notes.iter().map(|n| Rect::from_min_size(pos2(bx(n.s), py(n.p)), vec2((n.d as f32 * z - 1.0).max(3.0), NH - 1.0))).collect();
        for (i, (n, r)) in notes.iter().zip(&rects).enumerate() {
            if !r.intersects(grid) { continue; }
            let sel = self.roll.sel.contains(&i);
            let c = if sel { mix(color, Color32::WHITE, 0.45) } else { color };
            shade(&p, *r, 3, mix(c, Color32::WHITE, 0.12), mix(c, Color32::BLACK, 0.28 * (1.0 - n.v / 127.0) + 0.08));
            p.rect_stroke(*r, 3, Stroke::new(1.0, if sel { Color32::WHITE } else { mix(c, Color32::BLACK, 0.45) }), StrokeKind::Inside);
            if r.width() > 26.0 { put(&p, r.min + vec2(4.0, 0.5), Align2::LEFT_TOP, &note_name(n.p), ui_font(9.0), hex("#14161B")); }
        }

        let hit = resp.contains_pointer().then(|| rects.iter().rposition(|r| r.contains(ptr))).flatten();
        let beat = f64::from((ptr.x - grid.left() + at.x) / z).max(0.0);
        let pitch = (127 - ((ptr.y - grid.top() + at.y) / NH).floor() as i32).clamp(0, 127);
        let (down, press, sec, mid, m) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.secondary_down(), i.pointer.button_down(PointerButton::Middle), i.modifiers));
        let edge = hit.is_some_and(|i| ptr.x > rects[i].right() - (rects[i].width() * 0.3).min(8.0));
        if resp.contains_pointer() {
            ui.ctx().set_cursor_icon(if edge { CursorIcon::ResizeHorizontal } else if hit.is_some() { CursorIcon::Move } else { CursorIcon::Default });
            self.hint = format!("{} · click adds, drag moves, the right edge changes the length, right-click shows more, right-drag deletes, Ctrl+drag selects", note_name(pitch));
            if press {
                self.wins.open(&self.ctx.clone(), Win::Piano);
                if m.command { if !m.shift { self.roll.sel.clear(); } self.roll.act = Some(Act::Box(ptr)); }
                else if self.roll.erase { self.roll.act = Some(Act::Erase); }
                else if !self.ch.is_empty() {
                    let i = match hit {
                        Some(i) => { if !self.roll.sel.contains(&i) { self.roll.sel = [i].into(); } self.roll.len = notes[i].d; i }
                        None => {
                            let n = Note { s: self.snapped(beat), d: self.roll.len, p: pitch, v: 100.0, ..Default::default() };
                            let id = self.ch.clone();
                            let i = self.edit(|d| { let c = d.cur_mut().data.entry(id).or_default(); c.notes.push(n); c.notes.len() - 1 });
                            self.roll.sel = [i].into();
                            i
                        }
                    };
                    let s = self.song();
                    let all = &s.cur().data[&self.ch].notes;
                    if m.shift && hit.is_some() {
                        // copies stay where they are; the originals move on
                        let v: Vec<Note> = self.roll.sel.iter().map(|i| all[*i].clone()).collect();
                        let id = self.ch.clone();
                        self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { c.notes.extend(v); });
                    }
                    let v: Vec<(usize, Note)> = self.roll.sel.iter().map(|i| (*i, all[*i].clone())).collect();
                    let n = all[i].clone();
                    self.sound(n.p, n.v);
                    // a new note grows with the mouse, from its first grid step
                    self.roll.act = Some(if hit.is_none() { Act::Grow(i) } else if edge { Act::Size(v, beat) } else { Act::Move(v, beat, pitch) });
                }
            }
            if ui.input(|i| i.pointer.secondary_pressed()) && self.roll.act.is_none() { self.roll.act = Some(Act::Right(ptr, hit)); }
            if mid && self.roll.act.is_none() { self.roll.act = Some(Act::Pan(ptr, at)); }
        }
        if press && vr.contains_pointer() { self.roll.act = Some(Act::Vel); }
        if press && rr.contains_pointer() { self.roll.act = Some(Act::Seek); }
        if press && kr.contains_pointer() { self.roll.act = Some(Act::Key(pitch)); self.key_on(pitch, 100.0); }
        if !down && !sec && !mid { match self.roll.act.take() {
            Some(Act::Key(k)) => self.key_off(k),
            Some(Act::Right(at, i)) => {
                if let Some(i) = i && !self.roll.sel.contains(&i) { self.roll.sel = [i].into(); }
                let b = self.snapped(beat);
                self.spot = Some((at, if i.is_some() { crate::menus::Spot::Note } else { crate::menus::Spot::Roll(pitch, b) }, false));
            }
            _ => {}
        } }
        self.roll_drag(ui, beat, pitch, ptr, hit, &rects, vel, &bx);
        if let Some((k, until)) = self.roll.sound && ui.input(|i| i.time) > until { self.roll.sound = None; self.send_key(k, None); }

        // velocities
        let vp = ui.painter().with_clip_rect(vel.intersect(ui.clip_rect()));
        vp.rect_filled(vel, 0, t.cv_bg);
        for (i, n) in notes.iter().enumerate() {
            let x = bx(n.s);
            let y = vel.bottom() - 4.0 - (vel.height() - 10.0) * n.v / 127.0;
            let c = if self.roll.sel.contains(&i) { mix(color, Color32::WHITE, 0.45) } else { color };
            vp.vline(x + 2.0, y..=vel.bottom(), Stroke::new(2.0, alpha(c, 0.8)));
            vp.circle_filled(pos2(x + 2.0, y), 3.2, c);
        }
        let corner = Rect::from_min_max(pos2(body.left(), vel.top()), pos2(vel.left(), body.bottom()));
        ui.painter().rect_filled(corner, 0, t.panel);
        put(ui.painter(), corner.min + vec2(6.0, 12.0), Align2::LEFT_CENTER, "Velocity", ui_font(10.0), t.muted);
        ui.painter().hline(body.x_range(), vel.top() - 0.5, Stroke::new(1.0, t.line));

        // the keyboard on the left
        let kp = ui.painter().with_clip_rect(keys.intersect(ui.clip_rect()));
        kp.rect_filled(keys, 0, t.key_w);
        let held: HashSet<i32> = self.held.values().map(|v| v.1).chain(match self.roll.act { Some(Act::Key(k)) => Some(k), _ => None }).chain(self.roll.sound.map(|x| x.0)).collect();
        for k in 0..128 {
            let y = py(k);
            if y > keys.bottom() || y + NH < keys.top() { continue; }
            let r = Rect::from_min_size(pos2(keys.left(), y), vec2(KW, NH));
            if held.contains(&k) && !black(k) { kp.rect_filled(r, 0, t.accent2); }
            if black(k) { kp.rect_filled(Rect::from_min_size(r.min, vec2(KW * 0.6, NH - 1.0)), 2, if held.contains(&k) { t.accent } else { t.key_b }); }
            else { kp.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::from_black_alpha(60))); }
            if k % 12 == 0 { put(&kp, pos2(r.right() - 4.0, r.center().y), Align2::RIGHT_CENTER, &note_name(k), ui_font(9.5), hex("#3A3E47")); }
        }
        // ruler and playhead
        let rp = ui.painter().with_clip_rect(ruler.intersect(ui.clip_rect()));
        ui.painter().rect_filled(Rect::from_min_max(body.min, ruler.max), 0, t.ruler);
        let mut bar = (f64::from(at.x / z) / s.sig).floor();
        while bx(bar * s.sig) < ruler.right() { let x = bx(bar * s.sig); rp.vline(x, (ruler.bottom() - 8.0)..=ruler.bottom(), Stroke::new(1.0, t.dim)); put(&rp, pos2(x + 4.0, ruler.center().y), Align2::LEFT_CENTER, &format!("{}", bar as i64 + 1), mono(10.5), t.muted); bar += 1.0; }
        if !s.song_mode() && self.playing() { p.vline(bx(self.pos()), grid.y_range(), Stroke::new(1.5, t.text)); }
    }

    fn send_key(&mut self, pitch: i32, vel: Option<f32>) {
        let Some(i) = self.doc.song().channels.iter().position(|c| c.id == self.ch) else { return };
        self.send(match vel { Some(vel) => Cmd::On { ch: i as u32, pitch, vel }, None => Cmd::Off { ch: i as u32, pitch } });
    }
    /// A short listen to a note that was placed or moved.
    fn sound(&mut self, pitch: i32, vel: f32) {
        if self.playing() { return; }
        if let Some((k, _)) = self.roll.sound.take() { self.send_key(k, None); }
        self.send_key(pitch, Some(vel));
        self.roll.sound = Some((pitch, self.ctx.input(|i| i.time) + 0.35));
    }

    #[allow(clippy::too_many_arguments)]
    fn roll_drag(&mut self, ui: &Ui, beat: f64, pitch: i32, ptr: Pos2, hit: Option<usize>, rects: &[Rect], vel: Rect, bx: &dyn Fn(f64) -> f32) {
        let Some(mut act) = self.roll.act.take() else { return };
        let id = self.ch.clone();
        let s = self.song();
        let notes = s.cur().data.get(&id).map(|c| c.notes.as_slice()).unwrap_or(&[]);
        match &mut act {
            Act::Move(v, b0, p0) => {
                let lead = v.iter().map(|n| n.1.s).fold(f64::MAX, f64::min);
                let by = (self.rounded(lead + beat - *b0) - lead).max(-lead);
                let (lo, hi) = (v.iter().map(|n| n.1.p).min().unwrap_or(0), v.iter().map(|n| n.1.p).max().unwrap_or(127));
                let dp = (pitch - *p0).clamp(-lo, 127 - hi);
                let old = v.first().and_then(|(i, n)| notes.get(*i).map(|x| (x.s - n.s, x.p - n.p)));
                if old.is_some_and(|(a, b)| (a - by).abs() > 1e-9 || b != dp) {
                    self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for (i, n) in v.iter() { if let Some(x) = c.notes.get_mut(*i) { x.s = n.s + by; x.p = n.p + dp; } } });
                    if old.is_some_and(|o| o.1 != dp) && let Some((_, n)) = v.first() { self.sound(n.p + dp, n.v); }
                }
            }
            Act::Size(v, b0) => {
                let Some(base) = v.iter().find(|(i, _)| rects.get(*i).is_some()).map(|x| x.1.clone()) else { return };
                let by = self.rounded(base.s + base.d + beat - *b0) - base.s - base.d;
                let least = if self.snap_beats() > 0.0 { self.snap_beats().min(0.25) } else { 0.03 };
                let changed = v.iter().any(|(i, n)| notes.get(*i).is_some_and(|x| (x.d - (n.d + by).max(least)).abs() > 1e-9));
                if changed { self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for (i, n) in v.iter() { if let Some(x) = c.notes.get_mut(*i) { x.d = (n.d + by).max(least); } } }); }
                self.roll.len = (base.d + by).max(least);
            }
            Act::Right(from, i) => if (ptr - *from).length() > 5.0 { let i = *i; act = Act::Erase; if let Some(i) = i && hit != Some(i) { self.roll.sel.clear(); self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) && i < c.notes.len() { c.notes.remove(i); }); } },
            Act::Grow(i) => if let Some(n) = notes.get(*i) {
                let q = if self.snap_beats() > 0.0 { self.snap_beats() } else { 0.05 };
                let d = (((beat - n.s) / q - 1e-6).ceil() * q).max(q);
                // a plain click keeps the length chosen before
                if beat > n.s + n.d || (beat < n.s + n.d - q && ui.input(|i| i.pointer.is_decidedly_dragging())) { let i = *i; self.roll.len = d; self.edit(|x| if let Some(c) = x.cur_mut().data.get_mut(&id) { c.notes[i].d = d; }); }
            },
            Act::Erase => if let Some(i) = hit { self.roll.sel.clear(); self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) && i < c.notes.len() { c.notes.remove(i); }); },
            Act::Box(from) => {
                let r = Rect::from_two_pos(*from, ptr);
                ui.painter().rect(r, 2, alpha(th().accent, 0.12), Stroke::new(1.0, th().accent), StrokeKind::Inside);
                self.roll.sel = rects.iter().enumerate().filter(|(_, b)| b.intersects(r)).map(|(i, _)| i).collect();
            }
            Act::Vel => {
                let v = ((vel.bottom() - 4.0 - ptr.y) / (vel.height() - 10.0) * 127.0).clamp(1.0, 127.0);
                // the notes that begin nearest to the pointer; only the selected ones when some are
                let near = notes.iter().enumerate().filter(|(i, _)| self.roll.sel.len() < 2 || self.roll.sel.contains(i)).map(|(_, n)| (bx(n.s) + 2.0 - ptr.x).abs()).fold(f32::MAX, f32::min);
                if near < 9.0 {
                    let hits: Vec<usize> = notes.iter().enumerate().filter(|(i, n)| (self.roll.sel.len() < 2 || self.roll.sel.contains(i)) && (bx(n.s) + 2.0 - ptr.x).abs() <= near + 0.5 && (n.v - v).abs() > 0.4).map(|(i, _)| i).collect();
                    if !hits.is_empty() { self.edit(|d| if let Some(c) = d.cur_mut().data.get_mut(&id) { for i in hits { c.notes[i].v = v.round(); } }); }
                }
            }
            Act::Key(k) => if pitch != *k { self.key_off(*k); self.key_on(pitch, 100.0); *k = pitch; },
            Act::Pan(from, at) => self.roll.at = *at - (ptr - *from),
            Act::Seek => if !s.song_mode() { self.send(Cmd::Seek(beat.min(s.pattern_beats(s.cur()) - 0.01))); },
        }
        self.roll.act = Some(act);
    }
}

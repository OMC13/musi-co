//! What moves in an instrument's window: its wave, its envelope, and a picture of the instrument itself.
use crate::app::App;
use crate::look::*;
use crate::shelf::TRIAL;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::defs::{num, text};
use musico_core::engine::EYES;
use musico_core::model::Params;
use std::f32::consts::{PI, TAU};

/// What is seen of one channel.
#[derive(Default)]
struct Seen { id: String, wave: Vec<f32>, notes: Vec<i32>, layers: [u32; 4], counts: Vec<u32>, hits: Vec<(i32, f64)>, breath: Vec<(Vec2, Vec2, f32)> }
/// The channels whose windows are open, as many as the engine can look at.
#[derive(Default)]
pub struct Eyes { seen: Vec<Seen>, asked: Vec<String> }

impl App {
    /// Tells the engine which channels to look at, and takes what it saw.
    pub fn eyes_frame(&mut self) {
        let mut ids = std::mem::take(&mut self.eyes.asked);
        ids.truncate(EYES);
        if self.eyes.seen.iter().map(|s| &s.id).ne(&ids) {
            let mut old = std::mem::take(&mut self.eyes.seen);
            self.eyes.seen = ids.into_iter().map(|id| old.iter().position(|s| s.id == id).map_or_else(|| Seen { id, ..Default::default() }, |i| { let mut s = old.swap_remove(i); s.counts.clear(); s })).collect();
        }
        let Some(r) = &self.remote else { return };
        let song = self.doc.song();
        let now = self.ctx.input(|i| i.time);
        for (k, e) in r.shared.eyes.iter().enumerate() {
            let Some(s) = self.eyes.seen.get_mut(k) else { e.watch(None); continue };
            let at = if s.id == TRIAL { Some(song.channels.len()) } else { song.channels.iter().position(|c| c.id == s.id) };
            e.watch(at.map(|i| i as u32));
            (s.wave, s.notes, s.layers) = (e.wave(), e.notes(), e.layers());
            let c = e.hits();
            if s.counts.len() == c.len() { for p in 0..c.len() { if c[p] != s.counts[p] { s.hits.push((p as i32, now)); } } }
            s.counts = c;
            s.hits.retain(|h| now - h.1 < 2.5);
            // strings swing and skins ring on after the last note
            if !s.notes.is_empty() || !s.hits.is_empty() || s.breath.iter().any(|b| b.2 > 0.02) { self.ctx.request_repaint_after(std::time::Duration::from_millis(16)); }
        }
    }
    fn look_at(&mut self, id: &str) -> Option<usize> {
        if !self.eyes.asked.iter().any(|a| a == id) { let front = self.wins.top(&self.ctx) == Some(if id == TRIAL { Win::Try } else { Win::Inst(id.into()) }); if front { self.eyes.asked.insert(0, id.into()); } else { self.eyes.asked.push(id.into()); } }
        self.eyes.seen.iter().position(|s| s.id == id)
    }

    /// The wave of a channel, standing still.
    pub fn wave_view(&mut self, p: &Painter, r: Rect, id: &str, c: Color32) {
        glass(p, r);
        let p = p.with_clip_rect(r.shrink(1.0));
        p.hline(r.x_range(), r.center().y, Stroke::new(1.0, Color32::from_white_alpha(18)));
        let Some(s) = self.look_at(id).map(|i| &self.eyes.seen[i]) else { return };
        let v = &s.wave;
        if v.is_empty() { return; }
        let from = (1..v.len() / 2).find(|&i| v[i - 1] <= 0.0 && v[i] > 0.0).unwrap_or(0);
        // quiet instruments are drawn a little larger
        let k = (0.8 / v.iter().fold(0f32, |a, x| a.max(x.abs())).max(0.12)).min(4.0);
        let n = r.width() as usize;
        p.line((0..n).map(|i| pos2(r.left() + i as f32, r.center().y - (v[(from + i * v.len() / 2 / n).min(v.len() - 1)] * k).clamp(-1.0, 1.0) * r.height() * 0.45)).collect(), Stroke::new(1.5, c));
    }

    /// The picture of an instrument, moving with what it plays. False: it has none.
    pub fn picture(&mut self, p: &Painter, r: Rect, id: &str, kind: &str) -> bool {
        if !matches!(kind, "winds" | "brass" | "strings" | "mallets" | "membrane" | "mezwed" | "keys" | "organ" | "pluck" | "citra") { return false; }
        let i = self.look_at(id);
        let now = self.ctx.input(|i| i.time);
        let mut none = Seen::default();
        let s = i.map_or(&mut none, |i| &mut self.eyes.seen[i]);
        draw(&p.with_clip_rect(r), r, kind, s, now);
        p.rect_stroke(r, 7, Stroke::new(1.0, th().line), StrokeKind::Inside);
        true
    }
}

fn glass(p: &Painter, r: Rect) { p.rect_filled(r, 7, hex("#12141A")); p.rect_stroke(r, 7, Stroke::new(1.0, th().line), StrokeKind::Inside); }
/// A filled band with colours from one point to the next, between two edges.
fn band(p: &Painter, edge: &[(Pos2, Pos2)], a: Color32, b: Color32) {
    let mut m = Mesh::default();
    for (x, y) in edge { m.colored_vertex(*x, a); m.colored_vertex(*y, b); }
    for i in 0..edge.len().saturating_sub(1) as u32 * 2 { m.add_triangle(i, i + 1, i + 2); }
    p.add(m);
}
fn oval(p: &Painter, c: Pos2, r: Vec2, f: Color32) { p.add(epaint::EllipseShape::filled(c, r, f)); }

fn draw(p: &Painter, r: Rect, kind: &str, s: &mut Seen, now: f64) {
    let (w, h, c) = (r.width(), r.height(), r.center());
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    let (a, b) = match kind { "winds" => ("#2B1D10", "#160E07"), "brass" => ("#2A2008", "#120D02"), "strings" => ("#3A1A0C", "#1A0A04"), "mallets" => ("#22160E", "#0E0805"), "membrane" => ("#1E1710", "#0C0906"), "mezwed" => ("#0B2A4A", "#061628"), "pluck" => ("#2B1A0E", "#120A04"), "citra" => ("#2A1C04", "#120C02"), _ => ("#17191F", "#0B0C10") };
    shade(p, r, 7, hex(a), hex(b));
    let age = |t: f64| (now - t) as f32;
    // a string from left to right that swings by `amp`
    let string = |y: f32, x0: f32, amp: f32, speed: f32, st: Stroke| {
        let n = ((w - 2.0 * x0) / 3.0) as usize;
        p.line((0..=n).map(|i| { let k = i as f32 / n as f32; at(x0 + k * (w - 2.0 * x0), y + amp * (k * PI).sin() * ((now * f64::from(speed)) as f32 % TAU + i as f32 * 0.85).sin()) }).collect(), st);
    };
    match kind {
        "winds" => {
            let y = h / 2.0;
            let tube = Rect::from_min_max(at(24.0, y - 11.0), at(w - 24.0, y + 11.0));
            shade(p, Rect::from_min_max(tube.min, pos2(tube.right(), c.y)), CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 }, hex("#F4D7A1"), hex("#C9954F"));
            shade(p, Rect::from_min_max(pos2(tube.left(), c.y), tube.max), CornerRadius { nw: 0, ne: 0, sw: 11, se: 11 }, hex("#C9954F"), hex("#7A5426"));
            let shut = s.notes.last().map_or(0, |n| (8.0 - (n.rem_euclid(12) as f32 / 11.0) * 8.0).round() as usize);
            for i in 0..8 { let q = at(94.0 + i as f32 * (w - 158.0) / 7.0, y); p.circle_filled(q, 5.0, hex(if i < shut { "#3A2412" } else { "#1A0F06" })); if i < shut { p.circle_stroke(q, 5.0, Stroke::new(1.5, hex("#F8E3B9"))); } }
            if !s.notes.is_empty() { for k in 0..2 { let q = ((now * 997.0 + f64::from(k) * 0.37).fract() as f32, (now * 613.0 + f64::from(k) * 0.71).fract() as f32); s.breath.push((vec2(w - 26.0, y + (q.0 - 0.5) * 16.0), vec2(1.2 + q.1 * 2.0, (q.0 - 0.5) * 0.9), 1.0)); } }
            for b in &mut s.breath { b.0 += b.1; b.2 *= 0.93; p.circle_filled(r.min + b.0, 2.0, Color32::from_rgba_unmultiplied(255, 236, 200, (b.2 * 150.0) as u8)); }
            s.breath.retain(|b| b.2 > 0.02);
        }
        "brass" => {
            let (cx, cy) = (w - 70.0, h / 2.0);
            for x in &s.hits { let a = age(x.1); arc_at(p, at(cx, cy), 20.0 + a * 120.0, Stroke::new(3.0, Color32::from_rgba_unmultiplied(255, 214, 102, ((1.0 - a / 1.6).max(0.0) * 180.0) as u8))); }
            // the bell opens towards the right
            let half = |x: f32| if x < cx - 40.0 { 6.0 + (x - 30.0) / (cx - 70.0) * 2.0 } else { let k = (x - cx + 40.0) / 40.0; 8.0 + k * k * k * (h * 0.42 - 8.0).min(36.0) };
            let xs: Vec<f32> = (0..=60).map(|i| 30.0 + (cx - 30.0) * i as f32 / 60.0).collect();
            band(p, &xs.iter().map(|&x| (at(x, cy - half(x)), at(x, cy))).collect::<Vec<_>>(), hex("#FFF0B3"), hex("#E8B23A"));
            band(p, &xs.iter().map(|&x| (at(x, cy), at(x, cy + half(x)))).collect::<Vec<_>>(), hex("#E8B23A"), hex("#8A5A00"));
            oval(p, at(cx, cy), vec2(8.0, half(cx)), hex("#5A3A00"));
            for i in 0..3 { let on = s.notes.first().is_some_and(|n| (n + i) % 3 == 0); let v = Rect::from_min_size(at(90.0 + i as f32 * 26.0, cy - if on { 18.0 } else { 24.0 }), vec2(12.0, 15.0)); p.rect_filled(v, 3, hex(if on { "#FFF5CC" } else { "#B07D1A" })); }
        }
        "strings" => {
            for (i, n) in ["G", "D", "A", "E"].iter().enumerate() {
                let y = 22.0 + i as f32 * (h - 44.0) / 3.0;
                let on = s.notes.iter().any(|p| ((p - 48).div_euclid(7)).clamp(0, 3) as usize == i);
                if on { string(y, 20.0, 5.0, 60.0, Stroke::new(6.0, Color32::from_rgba_unmultiplied(255, 176, 96, 40))); }
                string(y, 20.0, if on { 5.0 } else { 0.0 }, 60.0, if on { Stroke::new(2.0, hex("#FFE3B0")) } else { Stroke::new(1.2, hex("#B98A5A")) });
                put(p, at(6.0, y), Align2::LEFT_CENTER, n, ui_font(10.0), hex("#D8B48A"));
            }
            if !s.notes.is_empty() { let x = w / 2.0 + ((now * 2.2) as f32).sin() * w * 0.18; let lean = h * 0.06; p.line_segment([at(x + lean, 6.0), at(x - lean, h - 6.0)], Stroke::new(8.0, hex("#B79C70"))); p.line_segment([at(x + lean - 2.0, 6.0), at(x - lean - 2.0, h - 6.0)], Stroke::new(2.5, hex("#EDE1C8"))); }
        }
        "mallets" => {
            const N: usize = 14;
            let bw = (w - 40.0) / N as f32;
            for i in 0..N {
                let glow = s.hits.iter().filter(|x| x.0.rem_euclid(N as i32) as usize == i).map(|x| (-age(x.1) * 2.5).exp()).fold(0.0, f32::max);
                let bh = h * (0.85 - i as f32 / N as f32 * 0.45);
                let b = Rect::from_min_size(at(22.0 + i as f32 * bw, (h - bh) / 2.0), vec2(bw - 4.0, bh));
                shade(p, b, 4, mix(hex("#C17A3F"), hex("#FFDC96"), glow * 0.85), mix(hex("#7A3F1A"), hex("#FFC870"), glow * 0.7));
                for y in [b.top() + 8.0, b.bottom() - 8.0] { p.circle_filled(pos2(b.center().x, y), 2.0, hex("#2A1408")); }
            }
        }
        "membrane" => {
            let big = w.min(h * 2.0) * 0.38;
            oval(p, c, vec2(big + 8.0, big * 0.42 + 6.0), hex("#5A3A1C"));
            oval(p, c, vec2(big, big * 0.42), hex("#D9BC87"));
            oval(p, c - vec2(big * 0.12, big * 0.06), vec2(big * 0.75, big * 0.28), hex("#EAD6AE"));
            for x in &s.hits { let q = age(x.1) * big * 1.6; if q < big { p.add(epaint::EllipseShape::stroke(c, vec2(q, q * 0.42), Stroke::new(2.0, Color32::from_rgba_unmultiplied(90, 50, 10, ((1.0 - q / big) * 180.0) as u8)))); } }
        }
        "mezwed" => {
            let star = |q: Pos2, k: f32| { let v: Vec<Pos2> = (0..16).map(|i| { let (a, r) = (i as f32 / 16.0 * TAU + 0.39, if i % 2 == 1 { k * 0.72 } else { k }); q + vec2(a.cos(), a.sin()) * r }).collect(); p.add(Shape::closed_line(v, Stroke::new(1.5, Color32::from_white_alpha(20)))); };
            for (j, y) in (0..).map(|j| (j, -10.0 + j as f32 * 56.0)).take_while(|y| y.1 < h + 40.0) { let mut x = (j % 2) as f32 * 28.0; while x < w + 40.0 { star(at(x, y), 16.0); x += 56.0; } }
            // the Tunisian flag, waving
            let pulse = s.hits.iter().map(|x| (-age(x.1) * 4.0).exp()).fold(0.0, f32::max);
            let fh = (h * 0.62).min(w * 0.42) * (1.0 + pulse * 0.06);
            let wave = (now * if s.notes.is_empty() { 1.2 } else { 4.0 }) as f32;
            let q = |k: f32, y: f32| pos2(c.x + (k - 0.5) * fh * 1.5, c.y + y * fh / 2.0 + (wave + k * 7.0).sin() * fh * 0.03 * k);
            band(p, &(0..=20).map(|i| (q(i as f32 / 20.0, -1.0), q(i as f32 / 20.0, 1.0))).collect::<Vec<_>>(), hex("#E70013"), hex("#D20011"));
            let k = fh / 4.0;
            for (dx, r, f) in [(0.0, 1.0, "#FFFFFF"), (0.0, 0.75, "#E70013"), (0.25, 0.6, "#FFFFFF")] { p.circle_filled(c + vec2(dx * k, 0.0), r * k, hex(f)); }
            let (m, red) = (c + vec2(k * 0.2, 0.0), hex("#E70013"));
            let pt = |i: usize| { let (a, r) = (PI + i as f32 * PI / 5.0, if i % 2 == 1 { 0.382 } else { 1.0 } * k * 0.45); m + vec2(a.cos(), a.sin()) * r };
            for i in (0..10).step_by(2) { p.add(Shape::convex_polygon(vec![m, pt((i + 9) % 10), pt(i), pt(i + 1)], red, Stroke::NONE)); }
        }
        "pluck" => {
            p.circle_filled(at(w * 0.72, h / 2.0), h * 0.32, hex("#3A220F"));
            for i in 0..6 {
                let amp = s.hits.iter().filter(|x| (x.0 - 40).div_euclid(6).clamp(0, 5) == i).map(|x| 6.0 * (-age(x.1) * 2.2).exp()).fold(0.0, f32::max);
                string(16.0 + i as f32 * (h - 32.0) / 5.0, 12.0, amp, 70.0, Stroke::new(1.0 + i as f32 * 0.25, hex(if amp > 0.2 { "#FFE8C0" } else { "#C4A27A" })));
            }
        }
        "citra" => for (i, col) in ["#FFB627", "#9BD04A", "#FF7A3D", "#F2D94E"].iter().enumerate() {
            let cell = Rect::from_min_size(at(16.0 + i as f32 * (w - 32.0) / 4.0, 14.0), vec2((w - 32.0) / 4.0 - 10.0, h - 28.0));
            p.rect_filled(cell, 8, Color32::from_black_alpha(85));
            let v = (s.layers[i] as f32 / 4.0).min(1.0);
            let bh = (cell.height() - 12.0) * (0.12 + v * 0.88);
            shade(p, Rect::from_min_max(pos2(cell.left() + 6.0, cell.bottom() - 6.0 - bh), cell.max - vec2(6.0, 6.0)), 6, hex(col), mix(hex(col), Color32::BLACK, 0.5));
            put(p, cell.min + vec2(9.0, 13.0), Align2::LEFT_CENTER, &format!("Layer {}", i + 1), bold(11.0), hex("#FFF4D6"));
        },
        _ => {
            const LO: i32 = 48;
            let black = |k: i32| matches!(k.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
            let kw = (w - 20.0) / 29.0;
            let mut n = 0;
            let mut top = vec![];
            for k in LO..LO + 49 {
                let on = s.notes.contains(&k);
                if black(k) { top.push((n, on)); continue; }
                p.rect_filled(Rect::from_min_size(at(10.0 + n as f32 * kw, 14.0), vec2(kw - 1.5, h - 28.0)), 2, if on { th().accent } else { hex("#ECEAE4") });
                n += 1;
            }
            for (n, on) in top { p.rect_filled(Rect::from_min_size(at(10.0 + n as f32 * kw - kw * 0.3, 14.0), vec2(kw * 0.6, (h - 28.0) * 0.6)), 2, if on { th().accent2 } else { hex("#16181D") }); }
        }
    }
}
fn arc_at(p: &Painter, c: Pos2, rad: f32, s: Stroke) { crate::widgets::arc(p, c, rad, -1.2, 1.2, s); }

/// The loudness of a note from its start to its end.
pub fn envelope(p: &Painter, r: Rect, prm: &Params) {
    glass(p, r);
    let c = th().accent;
    let get = |k: &[&str]| k.iter().find(|k| prm.contains_key(**k)).map(|k| num(prm, k));
    let decay = get(&["a_decay", "decay"]);
    let Some(a) = get(&["a_attack", "attack"]).or(decay.map(|_| 0.003)) else { put(p, r.center(), Align2::CENTER_CENTER, "No envelope", ui_font(11.0), th().muted); return };
    let (d, sus, rel) = (decay.unwrap_or(0.3), get(&["a_sustain", "sustain"]).unwrap_or(0.0).clamp(0.0, 1.0), get(&["a_release", "release"]).unwrap_or(0.08));
    let k = (r.width() - 16.0) / (a + d + 0.4 + rel).max(1e-3);
    let (lo, hi) = (r.bottom() - 9.0, r.top() + 18.0);
    let y = lo - (lo - hi) * sus;
    let mut x = r.left() + 8.0;
    let mut v = vec![pos2(x, lo)];
    for (w, y) in [(a, hi), (d, y), (0.4, y), (rel, lo)] { x += w * k; v.push(pos2(x, y)); }
    band(p, &v.iter().map(|q| (*q, pos2(q.x, lo))).collect::<Vec<_>>(), alpha(c, 0.35), alpha(c, 0.04));
    p.line(v, Stroke::new(2.0, c));
    put(p, r.min + vec2(9.0, 10.0), Align2::LEFT_CENTER, "ENVELOPE", bold(9.0), th().muted);
}

/// Two turns of each oscillator (thin) and of what they make together (thick).
pub fn oscillators(p: &Painter, r: Rect, prm: &Params) {
    glass(p, r);
    let q = p.with_clip_rect(r.shrink(1.0));
    q.hline(r.x_range(), r.center().y, Stroke::new(1.0, Color32::from_white_alpha(18)));
    let turn = |k: f32| (k * TAU).sin();
    let sum = |l: &[(f32, f32)], x: f32, by: f32| l.iter().map(|(n, a)| a * turn(n * x)).sum::<f32>() / by;
    let shape = |w: &str, x: f32| { let x = x.fract(); match w {
        "sine" => turn(x), "triangle" => 1.0 - 4.0 * (x - 0.5).abs(), "sawtooth" => 2.0 * x - 1.0, "square" => if x < 0.5 { 1.0 } else { -1.0 }, "pulse" => if x < 0.25 { 1.0 } else { -0.6 }, "thin pulse" => if x < 0.1 { 1.0 } else { -0.3 },
        "organ" => sum(&[(1.0, 1.0), (2.0, 0.8), (3.0, 0.6), (4.0, 0.45), (6.0, 0.3), (8.0, 0.25)], x, 2.4), "bell" => sum(&[(1.0, 1.0), (2.0, 0.5), (3.0, 0.15), (5.0, 0.35), (7.0, 0.12), (9.0, 0.2)], x, 1.8), "noise" => (x * 9871.3).sin() * (x * 3121.7).cos(), _ => 0.0 } };
    let n = r.width() as usize;
    let (mut mix, mut all) = (vec![0f32; n], 0f32);
    let line = |v: &[f32], by: f32, s: Stroke| { q.line(v.iter().enumerate().map(|(i, y)| pos2(r.left() + i as f32, r.center().y - y / by * r.height() * 0.38)).collect(), s); };
    for (o, c) in [("o1", "#FF5A3C"), ("o2", "#2FD3B5"), ("o3", "#E8B04B")] {
        let lvl = num(prm, &format!("{o}_level"));
        if lvl <= 0.0 { continue; }
        all += lvl;
        let (k, w) = (2f32.powf(num(prm, &format!("{o}_coarse")) / 12.0), text(prm, &format!("{o}_wave")));
        let v: Vec<f32> = (0..n).map(|i| shape(w, i as f32 / n as f32 * 2.0 * k) * lvl).collect();
        for (m, x) in mix.iter_mut().zip(&v) { *m += x; }
        line(&v, 1.0, Stroke::new(1.0, alpha(hex(c), 0.55)));
    }
    let sub = num(prm, "sub");
    if sub > 0.0 { all += sub; for (i, m) in mix.iter_mut().enumerate() { *m += (PI * i as f32 / n as f32 * 2.0).sin() * sub; } }
    line(&mix, all.max(1.0), Stroke::new(2.0, hex("#F3F1EC")));
    put(p, r.min + vec2(9.0, 10.0), Align2::LEFT_CENTER, "OSCILLATORS", bold(9.0), th().muted);
}

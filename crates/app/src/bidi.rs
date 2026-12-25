//! Puts the words of Arabic text in the right order. egui shapes each Arabic word well, but it lays the words out from left to right, so "ليالي القيروان" would read backwards. This turns them round just before the picture is drawn.
use eframe::egui::{Context, FullOutput, Galley, Plugin, Shape, epaint::text::{Glyph, Row}};
use std::sync::Arc;

pub struct Bidi;
impl Plugin for Bidi {
    fn debug_name(&self) -> &'static str { "arabic word order" }
    fn output_hook(&mut self, _: &Context, out: &mut FullOutput) { for c in &mut out.shapes { shape(&mut c.shape); } }
}

fn shape(s: &mut Shape) {
    match s { Shape::Vec(v) => v.iter_mut().for_each(shape), Shape::Text(t) if t.galley.rows.iter().any(|r| !turns(&r.glyphs).is_empty()) => galley(Arc::make_mut(&mut t.galley)), _ => {} }
}
fn galley(g: &mut Galley) { for r in &mut g.rows { let t = turns(&r.glyphs); if !t.is_empty() { row(Arc::make_mut(&mut r.row), &t); } } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Right, Left, Digit, Other }
fn kind(c: char) -> Kind {
    match c {
        '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}' | '0'..='9' => Kind::Digit,
        '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}' => Kind::Right,
        c if c.is_alphabetic() => Kind::Left,
        _ => Kind::Other,
    }
}

/// The stretches of a line that read from right to left, each as its pieces (from, to) in the order they were typed. A single word needs no turning and is left out.
fn turns(g: &[Glyph]) -> Vec<Vec<(usize, usize)>> { if g.iter().any(|g| kind(g.chr) == Kind::Right) { pieces(&g.iter().map(|g| kind(g.chr)).collect::<Vec<_>>()) } else { vec![] } }
fn pieces(k: &[Kind]) -> Vec<Vec<(usize, usize)>> {
    let (mut out, mut i) = (vec![], 0);
    while i < k.len() {
        if k[i] != Kind::Right { i += 1; continue; }
        let mut end = i;
        for (j, k) in k.iter().enumerate().skip(i) { match k { Kind::Right => end = j, Kind::Left => break, _ => {} } }
        let (mut v, mut a) = (vec![], i);
        while a <= end {
            let mut b = a + 1;
            // a number such as 3.5 keeps its own order
            while b <= end && k[a] != Kind::Other && (k[b] == k[a] || (k[a] == Kind::Digit && k[b] == Kind::Other && k.get(b + 1) == Some(&Kind::Digit))) { b += 1; }
            v.push((a, b)); a = b;
        }
        if v.len() > 1 { out.push(v); }
        i = end + 1;
    }
    out
}

fn row(r: &mut Row, turns: &[Vec<(usize, usize)>]) {
    let last = r.visuals.glyph_vertex_range.end;
    for t in turns {
        let left = |r: &Row, a: usize| r.glyphs[a].pos.x;
        let end = r.glyphs[t[t.len() - 1].1 - 1].max_x();
        // read every place first, then move
        let from: Vec<f32> = t.iter().map(|p| left(r, p.0)).chain([end]).collect();
        let mut x = from[0];
        for (n, &(a, b)) in t.iter().enumerate().rev() {
            let by = x - from[n];
            x += from[n + 1] - from[n];
            let v = r.glyphs[a].first_vertex as usize..r.glyphs.get(b).map_or(last, |g| g.first_vertex as usize);
            for g in &mut r.glyphs[a..b] { g.pos.x += by; }
            if let Some(v) = r.visuals.mesh.vertices.get_mut(v) { for v in v { v.pos.x += by; } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(s: &str) -> Vec<Vec<String>> { let c: Vec<char> = s.chars().collect(); pieces(&c.iter().map(|c| kind(*c)).collect::<Vec<_>>()).iter().map(|t| t.iter().map(|&(a, b)| c[a..b].iter().collect()).collect()).collect() }
    #[test]
    fn only_lines_with_several_arabic_words_turn() {
        assert!(of("Kairouan Nights 2").is_empty());
        assert!(of("أوتار · Strings").is_empty());
        assert_eq!(of("ليالي القيروان · Kairouan Nights"), vec![vec!["ليالي", " ", "القيروان"]]);
        assert_eq!(of("A لحن 3.5 جديد B"), vec![vec!["لحن", " ", "3.5", " ", "جديد"]]);
    }
    #[test]
    fn the_first_word_ends_up_on_the_right() {
        let ctx = Context::default();
        crate::look::fonts(&ctx);
        let mut far = vec![];
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let mut g = ui.painter().layout_no_wrap("ليالي القيروان".into(), crate::look::ui_font(14.0), eframe::egui::Color32::WHITE);
            let width = g.rows[0].size.x;
            galley(Arc::make_mut(&mut g));
            let r = &g.rows[0];
            let at = |c: char| r.glyphs.iter().find(|g| g.chr == c).unwrap();
            assert!(at('ي').pos.x > at('ق').pos.x);
            assert!(r.glyphs.iter().all(|g| g.pos.x > -1.0 && g.max_x() < width + 2.0));
            far.push(r.visuals.mesh.vertices[at('ي').first_vertex as usize].pos.x > r.visuals.mesh.vertices[at('ق').first_vertex as usize].pos.x);
        });
        out.textures_delta.clear();
        assert!(far.iter().all(|f| *f) && !far.is_empty());
    }
}

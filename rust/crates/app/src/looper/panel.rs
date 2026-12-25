//! The looper's front: a small screen with four knobs, pads with lights, five tracks with their rings, and the sheets that open over them.
use super::*;
use crate::look::*;
use crate::look::mix;
use crate::widgets::*;
use musico_core::defs::{Def, Unit};
use serde_json::{Value, json};

/// What the small screen shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Page { Home, Track, Fx(usize, usize), Rhythm, Setup, Io, Memory, Menu }
/// What lies over the panel.
#[derive(Clone, Copy, PartialEq)]
pub enum Sheet { Fx(usize, usize), Bounce, Keys }

/// One of the four values under the screen, and what its knob does: steps, and whether they are fine ones.
struct Item { label: String, val: String, turn: Turn }
type Turn = Box<dyn FnOnce(&mut App, i32, bool)>;
#[derive(Default)]
struct View { title: String, pages: usize, items: Vec<Item> }

const REC: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
const DUB: Color32 = Color32::from_rgb(0xFF, 0xB0, 0x20);
const GO: Color32 = Color32::from_rgb(0x35, 0xD4, 0x6A);
const REST: Color32 = Color32::from_rgb(0x2F, 0x7A, 0x4A);
const INK: Color32 = Color32::from_rgb(0x0D, 0x14, 0x10);
const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE8, 0xEC);
const GREY: Color32 = Color32::from_rgb(0x9E, 0xA2, 0xAD);
const GLOW: Color32 = Color32::from_rgb(0x8D, 0xF5, 0xCF);
const PINK: Color32 = Color32::from_rgb(0xFF, 0xB4, 0xAE);
const MENU: [&str; 8] = ["MEMORY", "REC / PLAY SETUP", "INPUT / OUTPUT", "RHYTHM", "KEYS & MIDI", "BOUNCE TRACKS", "SEND LOOPS TO PLAYLIST", "CLEAR ALL TRACKS"];
const ACTS: [&str; 4] = ["LOAD", "SAVE", "NAME", "CLEAR"];
const LEN: [u32; 9] = [0, 1, 2, 3, 4, 6, 8, 12, 16];
const BEATS: [&str; 6] = ["2/4", "3/4", "4/4", "5/4", "6/4", "7/4"];
const ON: [&str; 2] = ["OFF", "ON"];
const SIDE: [&str; 2] = ["INPUT FX", "TRACK FX"];

fn opt(label: &str, now: usize, names: &[&str], set: impl FnOnce(&mut App, usize) + 'static) -> Item {
    let n = names.len();
    Item { label: label.into(), val: names.get(now).unwrap_or(&"").to_uppercase(), turn: Box::new(move |a, d, _| set(a, (now as i32 + d).clamp(0, n as i32 - 1) as usize)) }
}
fn num(label: &str, now: f64, (min, max, step): (f64, f64, f64), val: String, set: impl FnOnce(&mut App, f64) + 'static) -> Item {
    Item { label: label.into(), val, turn: Box::new(move |a, d, fine| { let s = step * 0.1; set(a, (((now + f64::from(d) * step * if fine { 0.1 } else { 1.0 }) / s).round() * s).clamp(min, max)); }) }
}
fn note(label: &str, val: String) -> Item { Item { label: label.into(), val, turn: Box::new(|_, _, _| {}) } }
fn db(v: f32) -> String { if v <= -60.0 { "-INF".into() } else { format!("{v:.1} dB") } }
fn at<T: PartialEq>(all: &[T], x: &T) -> usize { all.iter().position(|y| y == x).unwrap_or(0) }

// ---- the hardware ----
fn plate(p: &Painter, r: Rect) {
    p.add(Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 10));
    shade(p, r, 10, hex("#24272E"), hex("#1A1C21"));
    p.rect_stroke(r, 10, Stroke::new(1.0, hex("#0B0C0F")), StrokeKind::Outside);
    p.hline(r.left() + 6.0..=r.right() - 6.0, r.top() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(18)));
}
fn cap(p: &Painter, x: f32, y: f32, s: &str) { put(p, pos2(x, y), Align2::LEFT_CENTER, s, bold(10.0), GREY); }
/// A pad's face: dark, or lit from `a` to `b`. Gives the place for what is written on it.
fn face(ui: &Ui, r: Rect, x: &Response, lit: Option<(Color32, Color32)>) -> Rect {
    let p = ui.painter();
    let down = x.is_pointer_button_down_on();
    let r = if down { r.translate(vec2(0.0, 1.0)) } else { r };
    p.rect_filled(r.translate(vec2(0.0, 2.0)), 7, Color32::from_black_alpha(120));
    let (a, b) = lit.unwrap_or(if x.hovered() { (hex("#434853"), hex("#30343C")) } else { (hex("#3A3E47"), hex("#2A2D34")) });
    shade(p, r, 7, a, b);
    p.rect_stroke(r, 7, Stroke::new(1.0, hex("#08090B")), StrokeKind::Outside);
    p.hline(r.left() + 4.0..=r.right() - 4.0, r.top() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(if down { 6 } else { 30 })));
    r
}
/// A small pad; it works as it goes down.
fn pad(ui: &mut Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, label: &str, on: bool, ink: Color32, hint: &str) -> bool {
    let x = ui.interact(r, ui.scope_id().with(("pad", id)), Sense::click_and_drag());
    let r = face(ui, r, &x, on.then(|| (hex("#5BE58A"), hex("#2DB65A"))));
    put_in(ui.painter(), r.shrink2(vec2(3.0, 0.0)), Align::Center, label, bold(10.5), if on { INK } else { ink });
    let hit = struck(ui, &x);
    if !hint.is_empty() { x.on_hover_text(hint); }
    hit
}
/// Goes down in this frame; on a slow screen it may have come up again already.
fn struck(ui: &Ui, x: &Response) -> bool { (x.is_pointer_button_down_on() || x.clicked()) && ui.input(|i| i.pointer.primary_pressed()) }
fn light(p: &Painter, c: Pos2, on: bool, color: Color32) {
    if on { for (r, a) in [(8.0, 0.12), (5.5, 0.25)] { p.circle_filled(c, r, alpha(color, a)); } p.circle_filled(c, 3.5, color); p.circle_filled(c - vec2(1.0, 1.0), 1.2, Color32::from_white_alpha(170)); }
    else { p.circle_filled(c, 3.5, hex("#14161A")); p.circle_stroke(c, 3.5, Stroke::new(1.0, Color32::BLACK)); }
}

impl App {
    /// The key and the pad of a button, for its hint.
    fn loop_hint(&self, what: &str, i: usize) -> String {
        let all: Vec<String> = [self.deck.key(i).map(|k| k.name().to_string()), self.pad_of(i)].into_iter().flatten().collect();
        format!("{what} ({})", if all.is_empty() { "no key".into() } else { all.join(" · ") })
    }
    fn loop_go(&mut self, p: Page) { let d = &mut self.deck; d.page = if d.page == p { Page::Home } else { p }; d.sub = 0; if p == Page::Memory { d.look(); } }
    fn loop_view(&self) -> View {
        let (d, c) = (&self.deck, self.deck.s.cfg);
        let page = |title: String, mut all: Vec<Vec<Item>>| { let n = all.len(); let k = d.sub.min(n - 1); View { title, pages: n, items: all.swap_remove(k) } };
        let tempo = || num("TEMPO", c.bpm, (40.0, 250.0, 1.0), format!("{:.1}", c.bpm), |a, v| { a.deck.s.cfg.bpm = v; a.deck.s.cfg.follow = false; a.loop_tempo(); });
        let beat = || opt("BEAT", c.beats.clamp(2, 7) as usize - 2, &BEATS, |a, i| { a.deck.s.cfg.beats = i as u32 + 2; a.deck.s.cfg.follow = false; });
        let level = |n: &str| num(n, f64::from(c.rhythm), (-60.0, 6.0, 0.5), db(c.rhythm), |a, v| a.deck.s.cfg.rhythm = v as f32);
        let pattern = |n: &str| opt(n, c.pattern, &RHYTHMS.map(|r| r.0), |a, i| a.deck.s.cfg.pattern = i);
        match d.page {
            Page::Home => page(String::new(), vec![vec![tempo(), Item { label: "MEMORY".into(), val: format!("M{:02}", d.s.memory), turn: Box::new(|a, n, _| a.loop_memory(n)) }, pattern("RHYTHM"), level("RHY LEVEL")]]),
            Page::Track => {
                let (i, t) = (d.sel, d.s.tracks[d.sel]);
                let names = ["PLAY", "REC", "START / STOP", "MIX"];
                let yes = move |label: &str, now: bool, f: fn(&mut Set) -> &mut bool| opt(label, usize::from(now), &ON, move |a, n| *f(&mut a.deck.s.tracks[i]) = n == 1);
                let secs = move |label: &str, now: f32, f: fn(&mut Set) -> &mut f32| num(label, f64::from(now), (0.1, 16.0, 0.1), format!("{now:.1} s"), move |a, v| *f(&mut a.deck.s.tracks[i]) = v as f32);
                page(format!("TRACK {} · {}", i + 1, names[d.sub.min(3)]), vec![
                    vec![yes("REVERSE", t.reverse, |t| &mut t.reverse), yes("1 SHOT", t.one_shot, |t| &mut t.one_shot), opt("SPEED", at(&[0.5, 1.0, 2.0], &t.speed), &["HALF", "NORMAL", "DOUBLE"], move |a, n| a.deck.s.tracks[i].speed = [0.5, 1.0, 2.0][n]), yes("LOOP SYNC", t.sync, |t| &mut t.sync)],
                    vec![opt("DUB MODE", usize::from(t.replace), &["OVERDUB", "REPLACE"], move |a, n| a.deck.s.tracks[i].replace = n == 1), opt("MEASURE", at(&LEN, &t.measures), &["AUTO", "1", "2", "3", "4", "6", "8", "12", "16"], move |a, n| a.deck.s.tracks[i].measures = LEN[n]), yes("BOUNCE IN", t.others, |t| &mut t.others), num("DUB KEEP", f64::from(t.keep), (0.0, 1.0, 0.05), format!("{:.0}%", t.keep * 100.0), move |a, v| a.deck.s.tracks[i].keep = v as f32)],
                    vec![opt("START", usize::from(t.fade), &["AT ONCE", "FADE IN"], move |a, n| a.deck.s.tracks[i].fade = n == 1), opt("STOP", at(&[End::Now, End::Fade, End::Loop], &t.end), &["AT ONCE", "FADE OUT", "LOOP END"], move |a, n| a.deck.s.tracks[i].end = [End::Now, End::Fade, End::Loop][n]), secs("FADE IN", t.fade_in, |t| &mut t.fade_in), secs("FADE OUT", t.fade_out, |t| &mut t.fade_out)],
                    vec![num("LEVEL", f64::from(t.level), (-60.0, 6.0, 0.5), db(t.level), move |a, v| a.deck.s.tracks[i].level = v as f32), num("PAN", f64::from(t.pan), (-1.0, 1.0, 0.05), if t.pan.abs() < 0.01 { "C".into() } else { format!("{}{:.0}", if t.pan < 0.0 { "L" } else { "R" }, t.pan.abs() * 50.0) }, move |a, v| a.deck.s.tracks[i].pan = v as f32), yes("TRACK FX", t.fx, |t| &mut t.fx), opt("INPUT", usize::from(t.input), &["MUTE", "ON"], move |a, n| a.deck.s.tracks[i].input = n == 1)],
                ])
            }
            Page::Fx(side, slot) => {
                let f = &d.s.fx[side][d.s.bank[side]][slot];
                let Some(x) = find(&f.kind) else { return View::default() };
                let all: Vec<&str> = effects().iter().map(|e| e.1.short.as_str()).collect();
                let now = effects().iter().position(|e| e.0 == f.kind).unwrap_or(0);
                let mut pages = vec![vec![opt("TYPE", now, &all, move |a, n| a.loop_kind(side, slot, &effects()[n].0)), opt("SW MODE", usize::from(f.hold), &["TOGGLE", "MOMENT"], move |a, n| a.deck.fx(side, slot).hold = n == 1), opt("BANK", d.s.bank[side], &["1", "2", "3", "4"], move |a, n| if a.deck.s.bank[side] != n { a.loop_bank(side, n); }), opt("SLOT", slot, &["A", "B", "C", "D"], move |a, n| { a.deck.page = Page::Fx(side, n); a.deck.near[side] = n; })]];
                let p = x.params(&f.own);
                let mut all = x.knobs().into_iter().map(|k| fx_item(side, slot, &k, &p)).peekable();
                while all.peek().is_some() { pages.push(all.by_ref().take(4).collect()); }
                page(format!("{} {} · {}", SIDE[side], ["A", "B", "C", "D"][slot], x.short), pages)
            }
            Page::Rhythm => page("RHYTHM".into(), vec![
                vec![pattern("PATTERN"), opt("KIT", c.kit, &KITS.map(|k| k.0), |a, i| a.deck.s.cfg.kit = i), level("LEVEL"), opt("COUNT-IN", usize::from(c.count_in), &ON, |a, i| a.deck.s.cfg.count_in = i == 1)],
                vec![tempo(), beat(), opt("TEMPO FROM", usize::from(c.follow), &["LOOPER", "THE SONG"], |a, i| a.deck.s.cfg.follow = i == 1)],
            ]),
            Page::Setup => page("REC / PLAY SETUP".into(), vec![vec![
                opt("QUANTIZE", at(&[Quant::Off, Quant::Measure, Quant::Loop], &c.quant), &["OFF", "MEASURE", "LOOP"], |a, i| a.deck.s.cfg.quant = [Quant::Off, Quant::Measure, Quant::Loop][i]),
                opt("AFTER REC", usize::from(c.then_play), &["OVERDUB", "PLAY"], |a, i| a.deck.s.cfg.then_play = i == 1),
                opt("1ST LOOP", usize::from(c.first_sets), &["KEEP TEMPO", "SETS TEMPO"], |a, i| a.deck.s.cfg.first_sets = i == 1), beat(),
            ]]),
            Page::Io => {
                let all = [From::Mic, From::Mix, From::Song];
                let late = f64::from(self.buffer) * 2.0 / f64::from(self.sr) * 1000.0 + d.s.later;
                page("INPUT / OUTPUT".into(), vec![
                    vec![opt("SOURCE", at(&all, &c.from), &["MIC", "MIC + SONG", "SONG"], move |a, i| a.deck.s.cfg.from = all[i]), opt("MONITOR", usize::from(c.monitor), &ON, |a, i| a.deck.s.cfg.monitor = i == 1), num("OFFSET", d.s.later, (-100.0, 300.0, 1.0), format!("{:.0} ms", d.s.later), |a, v| a.deck.s.later = v), note("LOOP DELAY", format!("{late:.0} ms"))],
                    vec![num("INPUT LVL", f64::from(c.input), (-60.0, 12.0, 0.5), db(c.input), |a, v| a.deck.s.cfg.input = v as f32), num("OUTPUT LVL", f64::from(c.out), (-60.0, 6.0, 0.5), db(c.out), |a, v| a.deck.s.cfg.out = v as f32)],
                ])
            }
            Page::Memory => {
                let m = d.names.get(d.s.memory).cloned().flatten();
                page("MEMORY · ENTER DOES IT".into(), vec![vec![
                    Item { label: "MEMORY".into(), val: format!("M{:02} {}", d.s.memory, if m.is_some() { "FULL" } else { "FREE" }), turn: Box::new(|a, n, _| a.loop_memory(n)) },
                    opt("ACTION", d.act, &ACTS, |a, i| a.deck.act = i), note("NAME", m.as_ref().map_or("(EMPTY)".into(), |m| m.0.clone())), note("LOOPS", m.map_or("-".into(), |m| m.1)),
                ]])
            }
            Page::Menu => page("MENU".into(), vec![vec![Item { label: "SELECT".into(), val: String::new(), turn: Box::new(|a, n, _| a.deck.line = (a.deck.line as i32 + n).clamp(0, MENU.len() as i32 - 1) as usize) }]]),
        }
    }
    fn loop_enter(&mut self) {
        match self.deck.page {
            Page::Menu => match self.deck.line {
                0 => self.loop_go(Page::Memory), 1 => self.loop_go(Page::Setup), 2 => self.loop_go(Page::Io), 3 => self.loop_go(Page::Rhythm),
                4 => self.deck.sheet = Some(Sheet::Keys), 5 => self.deck.sheet = Some(Sheet::Bounce), 6 => self.ask_loops(Job::Playlist),
                _ => self.ask = Some(Ask::Sure("Clear all tracks?".into(), "The loops on all five tracks go. Saved memories stay as they are.".into(), Box::new(|a| { a.loop_do(Do::Wipe); a.deck.tell("All cleared".into()); }))),
            },
            Page::Memory => self.loop_act(),
            Page::Home => self.loop_go(Page::Memory),
            _ => {}
        }
    }
    fn loop_act(&mut self) {
        let m = self.deck.s.memory;
        let name = self.deck.names.get(m).cloned().flatten().map(|x| x.0);
        let bare = self.deck.now.tracks.iter().all(|t| t.len == 0);
        match (self.deck.act, name) {
            (1, _) if bare => self.fail("There are no loops to save yet."),
            (1, None) => self.ask = Some(Ask::Name("Name of this set of loops".into(), format!("Loops {m}"), Box::new(move |a, s| a.ask_loops(Job::Save(m, s))))),
            (1, Some(n)) => self.ask = Some(Ask::Name(format!("Replace memory {m:02}? Its loops will be gone."), n, Box::new(move |a, s| a.ask_loops(Job::Save(m, s))))),
            (_, None) => self.deck.tell("Empty memory".into()),
            (0, Some(_)) if bare => if let Err(e) = self.load_loops(m) { self.fail(e); },
            (0, Some(_)) => self.ask = Some(Ask::Sure("Open these loops?".into(), "They replace the loops that are in the looper now.".into(), Box::new(move |a| if let Err(e) = a.load_loops(m) { a.fail(e); }))),
            (2, Some(n)) => self.ask = Some(Ask::Name("Name of this set of loops".into(), n, Box::new(move |a, s| a.name_loops(m, s)))),
            (_, Some(n)) => self.ask = Some(Ask::Sure(format!("Clear memory {m:02}, “{n}”?"), "Its loops are deleted from your computer.".into(), Box::new(move |a| a.drop_loops(m)))),
        }
    }
    fn loop_kind(&mut self, side: usize, slot: usize, kind: &str) { let hold = find(kind).is_some_and(|x| x.hold); *self.deck.fx(side, slot) = Fx { kind: kind.into(), own: Params::new(), hold }; self.loop_fx(side, slot, true); }
    fn loop_turned(&mut self, side: usize, slot: usize, new: Vec<(String, Value)>) {
        let f = self.deck.fx(side, slot).clone();
        let Some(x) = find(&f.kind) else { return };
        let p = x.params(&f.own);
        let base = |p: &Params| rebuild_key("reverb", p);
        self.deck.fx(side, slot).own.extend(new);
        let own = self.deck.fx(side, slot).own.clone();
        // a reverb of another size has to be built again
        let big = p.contains_key("decay") && base(&p) != base(&x.params(&own));
        self.loop_fx(side, slot, big);
    }

    // ---- drawing it ----
    pub fn looper_ui(&mut self, ui: &mut Ui, body: Rect) {
        let b = body.shrink(12.0);
        shade(ui.painter(), body, 0, hex("#17191E"), hex("#0F1013"));
        if self.deck.held.is_some() && !ui.input(|i| i.pointer.any_down()) && !ui.input(|i| self.deck.held.is_some_and(|(a, b)| self.deck.key(10 + a * 4 + b).is_some_and(|k| i.key_down(k)))) { self.loop_release(); }
        if self.deck.stop_at.is_some() && !ui.input(|i| i.pointer.any_down()) { self.deck.stop_at = None; }
        let h = (b.height() * 0.5).clamp(262.0, 306.0);
        let w = (b.width() - 20.0) / 3.35;
        let top = |x: f32, k: f32| Rect::from_min_size(pos2(b.left() + x, b.top()), vec2(w * k, h));
        self.loop_in(ui, top(0.0, 1.0));
        self.loop_mid(ui, top(w + 10.0, 1.25));
        self.loop_right(ui, top(w * 2.25 + 20.0, 1.1));
        let low = Rect::from_min_max(pos2(b.left(), b.top() + h + 10.0), b.max);
        let w = (low.width() + 10.0) / TRACKS as f32;
        for i in 0..TRACKS { self.loop_track(ui, Rect::from_min_size(pos2(low.left() + w * i as f32, low.top()), vec2(w - 10.0, low.height())), i); }
        if let Some(s) = self.deck.sheet { self.loop_sheet(ui, body, s); }
    }
    fn loop_in(&mut self, ui: &mut Ui, r: Rect) {
        plate(ui.painter(), r);
        let r = r.shrink(11.0);
        let a = put(ui.painter(), pos2(r.left(), r.top() + 9.0), Align2::LEFT_CENTER, "MUSI-CO", bold(15.0), Color32::WHITE);
        put(ui.painter(), pos2(a.right() + 8.0, r.top() + 10.0), Align2::LEFT_CENTER, "LOOPER 5", bold(12.0), GO);
        let y = r.top() + 26.0;
        let k = Rect::from_min_size(pos2(r.left(), y), Vec2::splat(46.0));
        if let Some(v) = knob(ui, k, "in", f64::from(self.deck.s.cfg.input), &Range::new(-30.0, 12.0, 0.0).unit("dB"), "Input", th().accent) { self.deck.s.cfg.input = v as f32; }
        put(ui.painter(), pos2(k.center().x, k.bottom() + 8.0), Align2::CENTER_CENTER, "INPUT", bold(9.5), GREY);
        meter(ui.painter(), Rect::from_min_size(pos2(k.right() + 10.0, y), vec2(10.0, 60.0)), if self.mic.is_some() { self.in_levels[0].max(self.in_levels[1]) } else { 0.0 });
        let x = k.right() + 30.0;
        if pad(ui, Rect::from_min_size(pos2(x, y), vec2(46.0, 27.0)), "mon", "MON", self.deck.s.cfg.monitor, TEXT, "Hear yourself through the input effects. Use headphones.") { self.deck.s.cfg.monitor ^= true; }
        if pad(ui, Rect::from_min_size(pos2(x, y + 33.0), vec2(46.0, 27.0)), "mic", "MIC", self.mic.is_some(), TEXT, "The microphone on and off") { self.want.mic_on = self.mic.is_none(); self.reopen(); }
        // where the clock is
        let q = Rect::from_min_max(pos2(x + 58.0, y), pos2(r.right(), y + 60.0));
        if q.width() > 60.0 {
            let (n, beats) = (&self.deck.now, self.deck.s.cfg.beats);
            let (p, bar) = (ui.painter(), n.measure.floor());
            p.rect_filled(q, 7, hex("#0B0C0F")); p.rect_stroke(q, 7, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
            put(p, pos2(q.center().x, q.top() + 13.0), Align2::CENTER_CENTER, if n.running && bar < 0.0 { "COUNT-IN" } else { "BAR" }, bold(8.5), GREY);
            put(p, pos2(q.center().x, q.top() + 29.0), Align2::CENTER_CENTER, &if n.running && bar >= 0.0 { format!("{}", bar + 1.0) } else { "–".into() }, mono(16.0), if n.running { GLOW } else { hex("#3A3E47") });
            let w = ((q.width() - 12.0) / beats as f32).min(15.0);
            let beat = ((n.measure - bar) * f64::from(beats)) as u32;
            for k in 0..beats { p.circle_filled(pos2(q.center().x + (k as f32 - (beats - 1) as f32 / 2.0) * w, q.bottom() - 11.0), (w * 0.3).min(4.0), if n.running && beat == k { if k == 0 { REC } else { GO } } else { hex("#23262D") }); }
        }
        self.loop_fxs(ui, Rect::from_min_max(pos2(r.left(), y + 74.0), r.max), 0);
    }
    /// The four effects of one side, its banks, and the two ways to change them.
    fn loop_fxs(&mut self, ui: &mut Ui, r: Rect, side: usize) {
        cap(ui.painter(), r.left(), r.top() + 6.0, SIDE[side]);
        let k = (r.height() / 145.0).clamp(0.86, 1.25);
        let w = (r.width() + 6.0) / 4.0;
        let cell = |i: usize, y: f32, h: f32| Rect::from_min_size(pos2(r.left() + w * i as f32, r.top() + y * k), vec2(w - 6.0, h * k));
        for slot in 0..4 {
            let q = cell(slot, 17.0, 48.0);
            let f = self.deck.fx(side, slot).clone();
            let on = self.deck.pressed[side][slot];
            let x = ui.interact(q, ui.scope_id().with(("fx", side, slot)), Sense::click_and_drag());
            if self.deck.near[side] == slot { ui.painter().rect_stroke(q.expand(2.0), 9, Stroke::new(1.0, alpha(GO, 0.5)), StrokeKind::Outside); }
            if on { glow(ui.painter(), q, 7, GO); }
            let q = face(ui, q, &x, on.then(|| (hex("#3B6B4C"), hex("#234031"))));
            light(ui.painter(), pos2(q.center().x, q.top() + 9.0), on, GO);
            put(ui.painter(), pos2(q.center().x, q.top() + 23.0 * k), Align2::CENTER_CENTER, ["A", "B", "C", "D"][slot], bold(12.0), TEXT);
            put_in(ui.painter(), Rect::from_min_max(pos2(q.left() + 2.0, q.bottom() - 17.0), pos2(q.right() - 2.0, q.bottom() - 4.0)), Align::Center, find(&f.kind).map_or("", |x| x.short.as_str()), mono(9.0), GLOW);
            if struck(ui, &x) { self.loop_press(side, slot); }
            if x.secondary_clicked() { self.deck.near[side] = slot; self.deck.sheet = Some(Sheet::Fx(side, slot)); }
            x.on_hover_ui(|ui| { ui.label(format!("{}{}", find(&f.kind).map_or("", |x| x.label.as_str()), if f.hold { ", while held" } else { "" })); ui.label(RichText::new(format!("{} Right-click to edit it.", self.loop_hint("On and off", 10 + side * 4 + slot))).color(GREY)); });
        }
        for b in 0..4 {
            let hint = self.loop_hint(&format!("Four more effects: bank {}", b + 1), 28 + side * 4 + b);
            if pad(ui, cell(b, 73.0, 25.0), ("bank", side, b), &format!("{}", b + 1), self.deck.s.bank[side] == b, TEXT, &hint) && self.deck.s.bank[side] != b { self.loop_bank(side, b); }
        }
        let near = self.deck.near[side];
        let half = |i: usize| { let q = cell(i * 2, 106.0, 30.0); Rect::from_min_size(q.min, vec2(w * 2.0 - 6.0, q.height())) };
        if pad(ui, half(0), ("edit", side), "EDIT", false, TEXT, "Choose the effect and turn all its knobs") { self.deck.sheet = Some(Sheet::Fx(side, near)); }
        let on = matches!(self.deck.page, Page::Fx(s, _) if s == side);
        if pad(ui, half(1), ("screen", side), "SCREEN", on, TEXT, "Shows the last effect pressed on the screen, for the four knobs") { let p = if on { self.deck.page } else { Page::Fx(side, near) }; self.loop_go(p); }
    }
    fn loop_mid(&mut self, ui: &mut Ui, r: Rect) {
        plate(ui.painter(), r);
        let r = r.shrink(11.0);
        let nav = Rect::from_min_max(pos2(r.left(), r.bottom() - 30.0), r.max);
        let encs = Rect::from_min_max(pos2(r.left(), nav.top() - 66.0), pos2(r.right(), nav.top() - 6.0));
        let bezel = Rect::from_min_max(r.min, pos2(r.right(), encs.top() - 8.0));
        let v = self.loop_view();
        self.loop_lcd(ui, bezel, &v);

        let (w, pages) = (encs.width() / 4.0, v.pages);
        for (k, it) in v.items.into_iter().map(Some).chain(std::iter::repeat_with(|| None)).take(4).enumerate() {
            let q = Rect::from_min_size(pos2(encs.left() + w * k as f32, encs.top()), vec2(w, encs.height()));
            let c = pos2(q.center().x, q.top() + 21.0);
            let x = ui.interact(Rect::from_center_size(c, Vec2::splat(46.0)), ui.scope_id().with(("enc", k)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
            let (p, dim) = (ui.painter(), if it.is_some() { 1.0 } else { 0.35 });
            p.circle_filled(c + vec2(0.0, 2.0), 20.5, Color32::from_black_alpha(140));
            // the ribbed edge
            for n in 0..24 { let a = self.deck.turned[k] + n as f32 * std::f32::consts::TAU / 24.0; let d = vec2(a.cos(), a.sin()); p.line_segment([c + d * 17.5, c + d * 20.5], Stroke::new(1.5, alpha(hex("#4A4F5A"), dim))); }
            shade(p, Rect::from_center_size(c, Vec2::splat(35.0)), 18, alpha(hex("#5A606B"), dim), alpha(hex("#272A31"), dim));
            p.circle_stroke(c, 17.5, Stroke::new(1.0, Color32::BLACK));
            if x.hovered() || x.dragged() { p.circle_stroke(c, 21.5, Stroke::new(1.5, alpha(GO, 0.55))); }
            let a = self.deck.turned[k] - std::f32::consts::FRAC_PI_2;
            let d = vec2(a.cos(), a.sin());
            p.line_segment([c + d * 6.0, c + d * 14.0], Stroke::new(3.0, alpha(TEXT, dim)));
            let Some(it) = it else { continue };
            put(p, pos2(c.x, q.bottom() - 6.0), Align2::CENTER_CENTER, &it.label, bold(9.0), GREY);
            // seven points of dragging, or one notch of the wheel, is a step
            let id = x.id.with("left");
            let mut steps = 0;
            if x.dragged() { let v = ui.data(|m| m.get_temp::<f32>(id)).unwrap_or(0.0) - x.drag_delta().y; steps = (v / 7.0) as i32; ui.data_mut(|m| m.insert_temp(id, v - steps as f32 * 7.0)); }
            if x.hovered() { steps += ui.input(|i| i.events.iter().filter_map(|e| if let Event::MouseWheel { delta, .. } = e { (delta.y != 0.0).then(|| delta.y.signum() as i32) } else { None }).sum::<i32>()); }
            x.on_hover_text("Drag or scroll to change the value on the screen. Shift for fine steps.");
            if steps != 0 { self.deck.turned[k] += steps as f32 * 0.26; let fine = ui.input(|i| i.modifiers.shift); (it.turn)(self, steps, fine); }
        }

        let part = [1.2, 0.7, 0.7, 1.0, 1.2];
        let unit = (nav.width() - 24.0) / part.iter().sum::<f32>();
        let mut x = nav.left();
        for (k, (n, hint)) in [("MENU", ""), ("left", "Page back"), ("right", "Next page"), ("EXIT", ""), ("ENTER", "")].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(x, nav.top()), vec2(unit * part[k], nav.height()));
            x = q.right() + 6.0;
            let hit = pad(ui, q, ("nav", k), if k == 1 || k == 2 { "" } else { n }, false, if k == 4 { GLOW } else { TEXT }, hint);
            if k == 1 || k == 2 { let (c, s) = (q.center(), if k == 1 { -1.0 } else { 1.0 }); ui.painter().add(Shape::convex_polygon(vec![c + vec2(5.0 * s, 0.0), c + vec2(-4.0 * s, -5.5), c + vec2(-4.0 * s, 5.5)], TEXT, Stroke::NONE)); }
            if hit { match k {
                0 => self.loop_go(Page::Menu),
                1 => self.deck.sub = self.deck.sub.saturating_sub(1), 2 => self.deck.sub = (self.deck.sub + 1).min(pages.saturating_sub(1)),
                3 => { self.deck.page = if matches!(self.deck.page, Page::Setup | Page::Io | Page::Memory) { Page::Menu } else { Page::Home }; self.deck.sub = 0; }
                _ => self.loop_enter(),
            } }
        }
    }
    fn loop_lcd(&mut self, ui: &mut Ui, bezel: Rect, v: &View) {
        let p = ui.painter();
        p.rect_filled(bezel, 9, hex("#08090B"));
        p.hline(bezel.left() + 8.0..=bezel.right() - 8.0, bezel.bottom() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(20)));
        let r = bezel.shrink(7.0);
        let (bg, fg, dim) = (hex("#0C1714"), GLOW, hex("#3F7D6A"));
        glow(p, r, 5, hex("#2FD3B5"));
        shade(p, r, 5, hex("#12231D"), hex("#0A1411"));
        let p = &p.with_clip_rect(r);
        // the lines of the glass
        let mut y = r.top() + 1.0; while y < r.bottom() { p.hline(r.x_range(), y, Stroke::new(0.5, Color32::from_black_alpha(38))); y += 3.0; }
        let (d, c, n) = (&self.deck, &self.deck.s.cfg, &self.deck.now);
        let k = r.height() / 146.0;
        let (x0, x1, y0) = (r.left() + 9.0, r.right() - 9.0, r.top());
        let bpm = if n.running { n.bpm } else { c.bpm };
        let bar = n.measure.floor();
        let pos = if !n.running { "STOP".into() } else if bar < 0.0 { "COUNT".into() } else { format!("{}.{}", bar + 1.0, ((n.measure - bar) * f64::from(c.beats)) as u32 + 1) };
        let say = put(p, pos2(x1, y0 + 13.0 * k), Align2::RIGHT_CENTER, &format!("{bpm:.1} {}/4 {pos}", c.beats), mono(12.5), fg);
        let m = d.names.get(d.s.memory).cloned().flatten().map_or(String::new(), |m| format!(" {}", m.0.to_uppercase()));
        put_in(p, Rect::from_min_max(pos2(x0, y0 + 4.0 * k), pos2(say.left() - 10.0, y0 + 22.0 * k)), Align::Min, &format!("M{:02}{m}", d.s.memory), mono(12.5), fg);
        p.hline(x0..=x1, y0 + 25.0 * k, Stroke::new(1.0, dim));
        if let Some((s, at)) = &d.flash { if at.elapsed().as_secs_f32() < 1.6 { put_in(p, Rect::from_min_max(pos2(x0, y0 + 26.0 * k), pos2(x1, r.bottom())), Align::Center, s, mono(17.0), fg); ui.request_repaint(); return; } }
        let four = (x1 - x0 + 4.0) / 4.0;
        match d.page {
            Page::Home => {
                for (side, name) in ["IN", "TR"].into_iter().enumerate() {
                    let y = y0 + (30.0 + 21.0 * side as f32) * k;
                    put(p, pos2(x0, y + 8.5 * k), Align2::LEFT_CENTER, name, mono(9.5), dim);
                    let w = (x1 - x0 - 20.0 + 3.0) / 4.0;
                    for slot in 0..4 {
                        let q = Rect::from_min_size(pos2(x0 + 20.0 + w * slot as f32, y), vec2(w - 3.0, 17.0 * k));
                        let on = d.pressed[side][slot];
                        if on { p.rect_filled(q, 1, fg); } else { p.rect_stroke(q, 1, Stroke::new(1.0, dim), StrokeKind::Inside); }
                        put_in(p, q.shrink2(vec2(4.0, 0.0)), Align::Min, find(&d.s.fx[side][d.s.bank[side]][slot].kind).map_or("", |x| x.short.as_str()), mono(9.5), if on { bg } else { fg });
                    }
                }
                let quant = match c.quant { Quant::Off => "OFF", Quant::Measure => "MEASURE", Quant::Loop => "LOOP" };
                put_in(p, Rect::from_min_max(pos2(x0, y0 + 74.0 * k), pos2(x1, y0 + 92.0 * k)), Align::Min, &format!("QUANT {quant} · RHYTHM {}{} · {}", RHYTHMS[c.pattern].0.to_uppercase(), if n.rhythm { " ON" } else { "" }, if c.then_play { "REC→PLAY" } else { "REC→DUB" }), mono(9.0), dim);
            }
            Page::Menu => {
                put(p, pos2(x0, y0 + 35.0 * k), Align2::LEFT_CENTER, &v.title, mono(11.5), fg);
                put(p, pos2(x1, y0 + 35.0 * k), Align2::RIGHT_CENTER, "1ST KNOB, THEN ENTER", mono(9.0), dim);
                let first = d.line.saturating_sub(1).min(MENU.len() - 4);
                for (i, s) in MENU.iter().enumerate().skip(first).take(4) {
                    let q = Rect::from_min_size(pos2(x0 - 3.0, y0 + (46.0 + 24.0 * (i - first) as f32) * k), vec2(x1 - x0 + 6.0, 21.0 * k));
                    if i == d.line { p.rect_filled(q, 1, fg); }
                    put_in(p, q.shrink2(vec2(7.0, 0.0)), Align::Min, s, mono(11.0), if i == d.line { bg } else { fg });
                }
            }
            _ => {
                put(p, pos2(x0, y0 + 37.0 * k), Align2::LEFT_CENTER, &v.title, mono(11.5), fg);
                if v.pages > 1 { put(p, pos2(x1, y0 + 37.0 * k), Align2::RIGHT_CENTER, &format!("{}/{}", d.sub.min(v.pages - 1) + 1, v.pages), mono(11.0), dim); }
                // the shape of what is on the page: the track's loop
                if d.page == Page::Track { let t = n.tracks[d.sel]; let q = Rect::from_min_max(pos2(x0, y0 + 56.0 * k), pos2(x1, y0 + 74.0 * k)); p.rect_stroke(q, 1, Stroke::new(1.0, dim), StrokeKind::Inside); if t.len > 0 { p.rect_filled(Rect::from_min_size(q.min, vec2(q.width() * t.pos.clamp(0.0, 1.0), q.height())).shrink(3.0), 0, fg); } else { put_in(p, q, Align::Center, if t.state == State::Rec { "RECORDING" } else { "EMPTY" }, mono(9.0), dim); } }
            }
        }
        if d.page != Page::Menu { for (i, it) in v.items.iter().enumerate() {
            let x = x0 + four * i as f32;
            p.hline(x..=x + four - 5.0, y0 + 98.0 * k, Stroke::new(1.0, dim));
            put_in(p, Rect::from_min_size(pos2(x + 1.0, y0 + 102.0 * k), vec2(four - 6.0, 15.0 * k)), Align::Min, &it.label, mono(9.0), dim);
            put_in(p, Rect::from_min_size(pos2(x + 1.0, y0 + 118.0 * k), vec2(four - 6.0, 19.0 * k)), Align::Min, &it.val, mono(12.0), fg);
        } }
    }
    fn loop_right(&mut self, ui: &mut Ui, r: Rect) {
        plate(ui.painter(), r);
        let r = r.shrink(11.0);
        let all = Rect::from_min_max(pos2(r.left(), r.bottom() - 38.0), r.max);
        let low = all.top() - 82.0;
        self.loop_fxs(ui, Rect::from_min_max(r.min, pos2(r.right(), low)), 1);
        let w = (r.width() - 54.0) / 3.0;
        let on = (self.deck.now.rhythm && self.deck.now.running, self.deck.now.tracks[self.deck.last]);
        let beat = self.deck.now.running && ((self.deck.now.measure.rem_euclid(1.0)) * f64::from(self.deck.s.cfg.beats)).fract() < 0.25;
        let q = |i: usize, k: usize| Rect::from_min_size(pos2(r.left() + w * i as f32, low + 13.0 + 32.0 * k as f32), vec2(w - 6.0, 27.0));
        for (i, s) in ["RHYTHM", "TEMPO", "LOOPS"].into_iter().enumerate() { cap(ui.painter(), q(i, 0).left(), low + 5.0, s); }
        let h = [self.loop_hint("Rhythm start and stop", 20), self.loop_hint("Tap the tempo", 21), self.loop_hint("Undo or redo the last thing done to a track", 19), self.loop_hint("Mix tracks into one; the key does it again", 22), self.loop_hint("Every track together", 18)];
        if pad(ui, q(0, 0), "rhy", "START/STOP", on.0, TEXT, &h[0]) { self.loop_do(Do::Rhythm(None)); }
        if pad(ui, q(0, 1), "rhye", "EDIT", self.deck.page == Page::Rhythm, TEXT, "The rhythm on the screen") { self.loop_go(Page::Rhythm); }
        if pad(ui, q(1, 0), "tap", "TAP", beat, TEXT, &h[1]) { self.loop_tap(); }
        if pad(ui, q(1, 1), "undo", if on.1.redo { "REDO" } else { "UNDO" }, on.1.undo || on.1.redo, TEXT, &h[2]) { self.loop_undo(); }
        if pad(ui, q(2, 0), "bnc", "BOUNCE", false, TEXT, &h[3]) { self.deck.sheet = Some(Sheet::Bounce); }
        if pad(ui, q(2, 1), "keys", "KEYS & MIDI", false, TEXT, "Every button on your own key or pad") { self.deck.sheet = Some(Sheet::Keys); }
        let k = Rect::from_min_size(pos2(r.right() - 46.0, low + 12.0), Vec2::splat(46.0));
        put(ui.painter(), pos2(k.center().x, low + 5.0), Align2::CENTER_CENTER, "OUTPUT", bold(10.0), GREY);
        if let Some(v) = knob(ui, k, "out", f64::from(self.deck.s.cfg.out), &Range::new(-40.0, 6.0, 0.0).unit("dB"), "Output", th().accent) { self.deck.s.cfg.out = v as f32; }
        put(ui.painter(), pos2(k.center().x, k.bottom() + 8.0), Align2::CENTER_CENTER, "LEVEL", bold(9.5), GREY);

        let run = self.deck.now.tracks.iter().any(|t| matches!(t.state, State::Rec | State::Dub | State::Play));
        let x = ui.interact(all, ui.scope_id().with("all"), Sense::click_and_drag());
        let q = face(ui, all, &x, run.then(|| (hex("#2F6B45"), hex("#1F4A30"))));
        light(ui.painter(), pos2(q.center().x, q.top() + 9.0), run, GO);
        put(ui.painter(), pos2(q.center().x, q.bottom() - 13.0), Align2::CENTER_CENTER, "ALL START / STOP", bold(12.0), if run { Color32::WHITE } else { TEXT });
        if struck(ui, &x) { self.loop_do(Do::All(None)); }
        x.on_hover_text(&h[4]);
    }
    fn loop_track(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        plate(ui.painter(), r);
        let n = self.deck.now.tracks[i];
        let r = r.shrink(10.0);
        let s = self.deck.s.tracks[i];
        let color = match n.state { State::Rec => REC, State::Dub => DUB, State::Play => GO, State::Stop => REST, State::Empty => hex("#3A3E47") };
        let head = |x: f32, w: f32| Rect::from_min_size(pos2(x, r.top()), vec2(w, 28.0));
        if pad(ui, head(r.left(), 32.0), ("sel", i), &format!("{}", i + 1), self.deck.page == Page::Track && self.deck.sel == i, TEXT, "How this track records and plays, on the screen") {
            if self.deck.page == Page::Track && self.deck.sel != i { self.deck.sel = i; } else { self.deck.sel = i; self.loop_go(Page::Track); }
        }
        let hint = self.loop_hint("Sends this track through the track effects", 36 + i);
        if pad(ui, head(r.right() - 34.0, 34.0), ("tfx", i), "FX", s.fx, TEXT, &hint) { self.deck.s.tracks[i].fx ^= true; }
        let say = match (n.wait, n.state) {
            (Some(Wait::Stop), _) => "TO ITS END".into(), (Some(_), _) => "WAIT".to_string(), (_, State::Rec) if n.ending => "TO THE BAR".into(), (_, State::Rec) => format!("REC {:.1}s", n.rec), (_, State::Dub) => if s.replace { "REPLACE" } else { "OVERDUB" }.into(), (_, State::Empty) => "EMPTY".into(),
            _ => format!("{}{}{}", if n.measures > 0 { format!("{} BAR{}", n.measures, if n.measures == 1 { "" } else { "S" }) } else { format!("{:.1}s", n.len as f32 / self.sr) }, if s.reverse { " REV" } else { "" }, if s.speed > 1.0 { " ×2" } else if s.speed < 1.0 { " ½" } else { "" }),
        };
        put_in(ui.painter(), Rect::from_min_max(pos2(r.left() + 36.0, r.top()), pos2(r.right() - 38.0, r.top() + 28.0)), Align::Center, &say, mono(10.0), if n.state == State::Empty { GREY } else { TEXT });

        // the ring of light around the big pad: sixteen lamps, once round the loop
        let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - 38.0), r.max);
        let area = Rect::from_min_max(pos2(r.left(), r.top() + 34.0), pos2(r.right() - 38.0, foot.top() - 8.0));
        let (c, rad) = (area.center(), (area.width().min(area.height()) / 2.0).clamp(30.0, 105.0));
        let blink = ui.input(|i| i.time * 5.5) as i64 % 2 == 0;
        let on = if n.state == State::Empty { 0 } else { ((n.pos * 16.0).round() as usize).max(1) };
        let (p, step, w) = (ui.painter(), std::f32::consts::TAU / 16.0, rad * 0.13);
        p.circle_filled(c, rad, hex("#141519"));
        for k in 0..16 {
            let lit = if n.wait.is_some() { blink } else { match n.state { State::Rec | State::Dub | State::Play => k < on, State::Stop => true, State::Empty => false } };
            let col = match n.wait { Some(Wait::Rec) => REC, Some(_) => GO, None => color };
            let a = k as f32 * step - std::f32::consts::FRAC_PI_2 + 0.06;
            if lit { arc(p, c, rad - w, a, a + step - 0.12, Stroke::new(w * 2.0, alpha(col, 0.18))); }
            arc(p, c, rad - w, a, a + step - 0.12, Stroke::new(w, if lit { col } else { hex("#23262D") }));
        }
        let q = Rect::from_center_size(c, Vec2::splat(rad * 1.38));
        let x = ui.interact(q, ui.scope_id().with(("main", i)), Sense::click_and_drag());
        let p = ui.painter();
        let live = n.state != State::Empty;
        if live { let k = 0.12 + self.deck.peaks[i].min(1.0) * 0.5; p.circle_filled(c, q.width() / 2.0 + 4.0, alpha(color, k)); }
        p.circle_filled(c + vec2(0.0, 2.5), q.width() / 2.0 + 1.0, hex("#08090B"));
        let q = if x.is_pointer_button_down_on() { q.translate(vec2(0.0, 1.5)) } else { q };
        let (a, b) = if live { (mix(color, Color32::WHITE, 0.2), mix(color, Color32::BLACK, 0.3)) } else if x.hovered() { (hex("#454A55"), hex("#23262C")) } else { (hex("#3A3E47"), hex("#1D1F24")) };
        shade(p, q, (q.width() / 2.0).min(255.0) as u8, a, b);
        p.circle_stroke(q.center(), q.width() / 2.0 - 3.0, Stroke::new(1.0, Color32::from_white_alpha(26)));
        let ink = if live { Color32::WHITE } else { GREY };
        icon(p, q.center() - vec2(0.0, 8.0), (rad * 0.32).clamp(14.0, 28.0), match n.state { State::Empty | State::Dub => "rec", State::Rec | State::Stop => "play", State::Play => "plus" }, if n.state == State::Empty { REC } else { ink });
        put(p, q.center() + vec2(0.0, rad * 0.16 + 7.0), Align2::CENTER_CENTER, "REC/PLAY", bold((rad * 0.13).clamp(8.5, 11.5)), ink);
        if struck(ui, &x) { self.loop_main(i); }
        x.on_hover_text(self.loop_hint("Record, then play or add a layer", i));

        let f = Rect::from_min_max(pos2(r.right() - 32.0, area.top()), pos2(r.right(), area.bottom()));
        meter(ui.painter(), Rect::from_min_max(pos2(f.left(), f.top() + 7.0), pos2(f.left() + 5.0, f.bottom() - 7.0)), self.deck.peaks[i]);
        if let Some(v) = fader(ui, Rect::from_min_max(pos2(f.left() + 7.0, f.top()), f.max), ("lv", i), f64::from(s.level), &Range::new(-60.0, 6.0, 0.0).unit("dB"), "Level") { self.deck.s.tracks[i].level = v as f32; }

        let st = Rect::from_min_max(foot.min, pos2(foot.right() - 60.0, foot.bottom()));
        let x = ui.interact(st, ui.scope_id().with(("stop", i)), Sense::click_and_drag());
        let stopped = n.state == State::Stop;
        let q = face(ui, st, &x, stopped.then(|| (hex("#5A2B2B"), hex("#3D1D1D"))));
        light(ui.painter(), pos2(q.center().x, q.top() + 9.0), stopped, REC);
        put(ui.painter(), pos2(q.center().x, q.bottom() - 13.0), Align2::CENTER_CENTER, "STOP", bold(11.0), TEXT);
        if struck(ui, &x) { self.deck.last = i; self.loop_do(Do::Stop(i)); self.deck.stop_at = Some((i, Instant::now())); }
        x.on_hover_text(self.loop_hint("Stop. Hold it to clear the track", 5 + i));
        let hint = format!("Shift+{}. Undo brings it back.", i + 1);
        if pad(ui, Rect::from_min_max(pos2(st.right() + 6.0, foot.top()), foot.max), ("clr", i), "CLEAR", false, PINK, &hint) { self.deck.last = i; self.loop_do(Do::Clear(i)); }
    }

    // ---- what opens over it ----
    fn loop_sheet(&mut self, ui: &mut Ui, body: Rect, s: Sheet) {
        let veil = ui.interact(body, ui.scope_id().with("veil"), Sense::click_and_drag());
        ui.painter().rect_filled(body, 0, Color32::from_black_alpha(150));
        let (w, h) = match s { Sheet::Fx(..) => (720.0, 380.0), Sheet::Bounce => (520.0, 270.0), Sheet::Keys => (640.0, 520.0) };
        let r = Rect::from_center_size(body.center(), vec2(w, h).min(body.size() - vec2(24.0, 24.0)));
        let _ = ui.interact(r, ui.scope_id().with("sheet"), Sense::click_and_drag());
        ui.painter().add(Shadow { offset: [0, 14], blur: 40, spread: 0, color: Color32::from_black_alpha(200) }.as_shape(r, 12));
        shade(ui.painter(), r, 12, hex("#2A2D34"), hex("#1C1E23"));
        ui.painter().rect_stroke(r, 12, Stroke::new(1.0, hex("#08090B")), StrokeKind::Outside);
        let title = match s { Sheet::Fx(a, b) => format!("{} {} · BANK {}", SIDE[a], ["A", "B", "C", "D"][b], self.deck.s.bank[a] + 1), Sheet::Bounce => "BOUNCE TRACKS".into(), Sheet::Keys => "KEYS & MIDI".into() };
        put(ui.painter(), pos2(r.left() + 16.0, r.top() + 20.0), Align2::LEFT_CENTER, &title, mono(12.5), GLOW);
        let x = ui.interact(Rect::from_center_size(pos2(r.right() - 20.0, r.top() + 20.0), Vec2::splat(26.0)), ui.scope_id().with("shut"), Sense::click()).on_hover_text("Close (Esc)");
        icon(ui.painter(), x.rect.center(), 14.0, "win:x", if x.hovered() { TEXT } else { GREY });
        ui.painter().hline(r.left() + 1.0..=r.right() - 1.0, r.top() + 40.0, Stroke::new(1.0, hex("#0B0C0F")));
        if x.clicked() || (veil.clicked() && !r.contains(veil.interact_pointer_pos().unwrap_or(r.center()))) { self.deck.sheet = None; self.deck.learn = None; self.learn_pad(None); return; }
        let r = Rect::from_min_max(r.min + vec2(16.0, 52.0), r.max - vec2(16.0, 14.0));
        match s { Sheet::Fx(a, b) => self.loop_edit(ui, r, a, b), Sheet::Bounce => self.loop_bounce(ui, r), Sheet::Keys => self.loop_keys(ui, r) }
    }
    fn loop_edit(&mut self, ui: &mut Ui, r: Rect, side: usize, slot: usize) {
        for (g, name) in ["BANK", "SLOT"].into_iter().enumerate() {
            let x = r.left() + 210.0 * g as f32;
            cap(ui.painter(), x, r.top() + 13.0, name);
            for k in 0..4 {
                let on = if g == 0 { self.deck.s.bank[side] == k } else { slot == k };
                if pad(ui, Rect::from_min_size(pos2(x + 40.0 + 38.0 * k as f32, r.top()), vec2(33.0, 26.0)), ("ed", g, k), if g == 0 { ["1", "2", "3", "4"][k] } else { ["A", "B", "C", "D"][k] }, on, TEXT, "") && !on { if g == 0 { self.loop_bank(side, k); } else { self.deck.sheet = Some(Sheet::Fx(side, k)); self.deck.near[side] = k; } return; }
            }
        }
        let f = self.deck.fx(side, slot).clone();
        let on = self.deck.pressed[side][slot];
        if pad(ui, Rect::from_min_size(pos2(r.right() - 90.0, r.top()), vec2(90.0, 26.0)), "try", if on { "TURN OFF" } else { "TURN ON" }, on, TEXT, "") { let now = !on; self.deck.pressed[side][slot] = now; self.loop_do(Do::Press { side, slot, on: now }); }
        let y = r.top() + 38.0;
        let q = Rect::from_min_size(pos2(r.left(), y), vec2(220.0, 28.0));
        let resp = ui.interact(q, ui.scope_id().with("kind"), Sense::click()).on_hover_text("Choose the effect");
        sunken(ui.painter(), q, 6);
        put_in(ui.painter(), q.shrink2(vec2(10.0, 0.0)), Align::Min, find(&f.kind).map_or("", |x| x.label.as_str()), ui_font(12.5), th().text);
        icon(ui.painter(), pos2(q.right() - 14.0, q.center().y), 10.0, "caret", th().muted);
        let mut kind = None;
        Popup::menu(&resp).show(|ui| ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            let mut g = "";
            for (k, x) in effects() { if x.group != g { g = &x.group; ui.label(RichText::new(g).size(10.5).color(th().dim)); } if ui.selectable_label(*k == f.kind, &x.label).clicked() { kind = Some(k.clone()); ui.close(); } }
        }));
        if let Some(k) = kind { self.loop_kind(side, slot, &k); return; }
        for (i, (n, hold)) in [("TOGGLE", false), ("WHILE HELD", true)].into_iter().enumerate() {
            if pad(ui, Rect::from_min_size(pos2(q.right() + 10.0 + 98.0 * i as f32, y), vec2(93.0, 28.0)), ("hold", i), n, f.hold == hold, TEXT, if hold { "On while the button is held" } else { "Press on, press off" }) { self.deck.fx(side, slot).hold = hold; }
        }
        if pad(ui, Rect::from_min_size(pos2(r.right() - 90.0, y), vec2(90.0, 28.0)), "reset", "RESET", false, TEXT, "The effect as it came") { self.loop_kind(side, slot, &f.kind); return; }
        let Some(x) = find(&f.kind) else { return };
        let u = Unit { label: String::new(), color: String::new(), about: String::new(), family: String::new(), group: String::new(), glyph: String::new(), defs: x.knobs(), presets: Default::default(), defaults: Default::default() };
        let p = x.params(&f.own);
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), y + 42.0), r.max)));
        let mut new = vec![];
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| { let a = ui.available_rect_before_wrap(); new = self.controls(ui, a, &u, &p, th().accent); });
        if !new.is_empty() { self.loop_turned(side, slot, new); }
    }
    fn loop_bounce(&mut self, ui: &mut Ui, r: Rect) {
        let mut c = ui.new_child(UiBuilder::new().max_rect(r));
        c.label(RichText::new("The tracks you pick are mixed into one as you hear them now: level, pan, direction and speed. Undo on that track takes it back.").size(12.0).color(GREY));
        let y = c.min_rect().bottom() + 14.0;
        for (g, name) in ["FROM", "TO"].into_iter().enumerate() {
            let y = y + 40.0 * g as f32;
            cap(ui.painter(), r.left(), y + 14.0, name);
            for k in 0..TRACKS {
                let s = &mut self.deck.s;
                let on = if g == 0 { s.down[k] && k != s.onto } else { s.onto == k };
                if pad(ui, Rect::from_min_size(pos2(r.left() + 50.0 + 46.0 * k as f32, y), vec2(40.0, 28.0)), ("bn", g, k), &format!("{}", k + 1), on, TEXT, "") { if g == 1 { s.onto = k; } else if k != s.onto { s.down[k] ^= true; } }
            }
        }
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(r.left(), y + 86.0), vec2(300.0, 24.0))));
        c.checkbox(&mut self.deck.s.empty, "Empty the tracks it came from");
        let any = (0..TRACKS).any(|k| self.deck.s.down[k] && k != self.deck.s.onto);
        let go = format!("BOUNCE TO TRACK {}", self.deck.s.onto + 1);
        if pad(ui, Rect::from_min_size(pos2(r.right() - 170.0, r.bottom() - 32.0), vec2(170.0, 32.0)), "bgo", &go, any, TEXT, "") && any { self.ask_loops(Job::Down); self.deck.sheet = None; }
    }
    fn loop_keys(&mut self, ui: &mut Ui, r: Rect) {
        let mut c = ui.new_child(UiBuilder::new().max_rect(r));
        c.label(RichText::new("Click a cell, then press the key, or hit the pad, knob or pedal. Esc stops waiting. A key moves from the button that had it.").size(12.0).color(GREY));
        c.add_space(6.0);
        let h = r.bottom() - c.cursor().top() - 40.0;
        ScrollArea::vertical().auto_shrink(false).max_height(h).show(&mut c, |ui| for (i, (name, _)) in BUTTONS.iter().enumerate() {
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::hover());
            if !ui.is_rect_visible(q) { continue; }
            ui.painter().hline(q.x_range(), q.bottom() - 0.5, Stroke::new(1.0, Color32::from_white_alpha(10)));
            put(ui.painter(), pos2(q.left() + 4.0, q.center().y), Align2::LEFT_CENTER, name, ui_font(12.5), TEXT);
            for col in 0..2 {
                let waits = if col == 0 { self.deck.learn == Some(i) } else { self.pad_waits() == Some(i) };
                let has = if col == 0 { self.deck.key(i).map(|k| k.name().to_string()) } else { self.pad_of(i) };
                let b = Rect::from_min_size(pos2(q.left() + 190.0 + if col == 0 { 0.0 } else { 160.0 }, q.top() + 2.0), vec2(if col == 0 { 124.0 } else { 180.0 }, 24.0));
                let x = ui.interact(b, ui.scope_id().with(("cell", i, col)), Sense::click());
                ui.painter().rect_filled(b, 5, if waits { GO } else { hex("#14161A") });
                ui.painter().rect_stroke(b, 5, Stroke::new(1.0, if x.hovered() { alpha(GO, 0.6) } else { hex("#08090B") }), StrokeKind::Outside);
                put_in(ui.painter(), b.shrink2(vec2(8.0, 0.0)), Align::Min, if waits { if col == 0 { "PRESS A KEY…" } else { "HIT A PAD…" } } else { has.as_deref().unwrap_or("—") }, mono(10.5), if waits { INK } else { GLOW });
                if x.clicked() { self.deck.learn = (col == 0 && !waits).then_some(i); self.learn_pad((col == 1 && !waits).then_some(i)); }
                if has.is_some() {
                    let x = ui.interact(Rect::from_center_size(pos2(b.right() + 13.0, b.center().y), Vec2::splat(20.0)), ui.scope_id().with(("drop", i, col)), Sense::click()).on_hover_text("Remove");
                    icon(ui.painter(), x.rect.center(), 10.0, "win:x", if x.hovered() { PINK } else { GREY });
                    if x.clicked() { if col == 0 { self.deck.s.keys.insert(i, String::new()); } else { self.drop_pad(Some(i)); } }
                }
            }
        });
        if pad(ui, Rect::from_min_size(pos2(r.right() - 150.0, r.bottom() - 28.0), vec2(150.0, 28.0)), "rst", "RESET ALL", false, PINK, "Every key as it came, and no pads") {
            self.ask = Some(Ask::Sure("Reset the keys?".into(), "Every key goes back as it came, and all MIDI pads are removed.".into(), Box::new(|a| { a.deck.s.keys.clear(); a.drop_pad(None); })));
        }
    }
}
/// A setting of an effect as one of the four values on the screen.
fn fx_item(side: usize, slot: usize, d: &Def, p: &Params) -> Item {
    let (label, k) = (d.label.to_uppercase(), d.k.clone());
    let now = p.get(&d.k).cloned().unwrap_or(d.def.clone());
    match d.kind.as_deref() {
        Some("select") => {
            let names: Vec<String> = d.opts.iter().enumerate().map(|(i, o)| d.labels.get(i).cloned().unwrap_or_else(|| o.as_str().map_or(o.to_string(), String::from))).collect();
            let opts = d.opts.clone();
            opt(&label, at(&d.opts, &now), &names.iter().map(String::as_str).collect::<Vec<_>>(), move |a, i| if let Some(v) = opts.get(i) { a.loop_turned(side, slot, vec![(k, v.clone())]); })
        }
        Some("toggle") => { let b = now.is_boolean(); opt(&label, usize::from(now.as_bool().unwrap_or(now.as_f64().unwrap_or(0.0) != 0.0)), &ON, move |a, i| a.loop_turned(side, slot, vec![(k, if b { json!(i == 1) } else { json!(i) })])) }
        _ => {
            let (rg, v) = (Range::of(d), now.as_f64().unwrap_or(0.0));
            let step = d.step.unwrap_or((d.max - d.min) / 50.0);
            Item { label, val: rg.show(v), turn: Box::new(move |a, n, fine| { let v = if rg.log { v * if fine { 1.005f64 } else { 1.04 }.powi(n) } else { v + f64::from(n) * step * if fine { 0.1 } else { 1.0 } }; a.loop_turned(side, slot, vec![(k, json!(v.clamp(rg.min, rg.max)))]); }) }
        }
    }
}

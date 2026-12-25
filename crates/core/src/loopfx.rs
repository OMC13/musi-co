//! The looper's effects: Musi-Co's own with other settings, and the ones here, which move with the looper's beat.
use crate::defs::{Def, effect, num, text};
use crate::fx::{Ctx, Proc, make};
use crate::model::Params;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::f32::consts::{PI, SQRT_2, TAU};
use std::sync::OnceLock;

/// One effect of the looper, from data/looper.json.
#[derive(Deserialize, Clone, Debug)]
pub struct LoopFx {
    pub label: String,
    /// For the small screen.
    pub short: String,
    pub group: String,
    /// The mixer effect it is made of, or
    #[serde(default)]
    base: Option<String>,
    /// one of those below.
    #[serde(default)]
    beat: Option<String>,
    /// Works while its button is held.
    #[serde(default)]
    pub hold: bool,
    #[serde(default)]
    preset: Params,
    #[serde(default)]
    hide: Vec<String>,
    #[serde(default)]
    defs: Vec<Def>,
}
impl LoopFx {
    /// The knobs.
    pub fn knobs(&self) -> Vec<Def> {
        let all = self.base.as_ref().and_then(|b| effect(b)).map_or(&self.defs, |u| &u.defs);
        all.iter().filter(|d| !self.hide.contains(&d.k)).map(|d| Def { def: self.preset.get(&d.k).unwrap_or(&d.def).clone(), ..d.clone() }).collect()
    }
    /// All its settings: what was changed over what it starts with.
    pub fn params(&self, own: &Params) -> Params {
        let mut p = self.base.as_ref().and_then(|b| effect(b)).map(|u| u.defaults.clone()).unwrap_or_default();
        for d in &self.defs { p.insert(d.k.clone(), d.def.clone()); }
        p.extend(self.preset.iter().chain(own).map(|(k, v)| (k.clone(), v.clone())));
        p
    }
    pub fn make(&self, p: &Params, sr: f32, bpm: f32) -> Option<Box<dyn Proc>> {
        match (&self.base, &self.beat) { (Some(b), _) => make(b, p, sr, bpm), (_, Some(m)) => { let mut f = Box::new(Beat::new(m, sr)?); f.set(p, bpm); Some(f) } _ => None }
    }
}
#[derive(Deserialize)]
struct Raw { effects: Map<String, Value>, banks: Banks }
/// Four banks of four for the input, and for the tracks.
#[derive(Deserialize, Clone)]
pub struct Banks { pub input: [[String; 4]; 4], pub tracks: [[String; 4]; 4] }
fn data() -> &'static (Vec<(String, LoopFx)>, Banks) {
    static D: OnceLock<(Vec<(String, LoopFx)>, Banks)> = OnceLock::new();
    D.get_or_init(|| {
        let r: Raw = serde_json::from_str(include_str!("../data/looper.json")).expect("looper.json");
        (r.effects.into_iter().map(|(k, v)| (k, serde_json::from_value(v).expect("looper.json"))).collect(), r.banks)
    })
}
pub fn effects() -> &'static [(String, LoopFx)] { &data().0 }
pub fn find(k: &str) -> Option<&'static LoopFx> { effects().iter().find(|x| x.0 == k).map(|x| &x.1) }
pub fn banks() -> &'static Banks { &data().1 }

/// A filter that can move every sample without clicking.
#[derive(Clone, Copy, Default)]
struct Svf { a: f32, b: f32 }
struct Out { lp: f32, bp: f32, hp: f32 }
impl Svf {
    fn tick(&mut self, x: f32, g: f32, k: f32) -> Out {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let (a2, v3) = (g * a1, x - self.b);
        let (v1, v2) = (a1 * self.a + a2 * v3, self.b + a2 * self.a + g * a2 * v3);
        self.a = 2.0 * v1 - self.a; self.b = 2.0 * v2 - self.b;
        Out { lp: v2, bp: v1, hp: x - k * v1 - v2 }
    }
}
/// The sound of the last seconds.
struct Past { b: Vec<[f32; 2]>, w: usize }
impl Past {
    fn new(n: usize) -> Past { Past { b: vec![[0.0; 2]; n], w: 0 } }
    fn put(&mut self, x: [f32; 2]) { self.b[self.w] = x; self.w = (self.w + 1) % self.b.len(); }
    /// `d` samples before the newest.
    fn ago(&self, d: f32) -> [f32; 2] {
        let n = self.b.len();
        let d = d.clamp(0.0, (n - 2) as f32);
        let (k, f) = (d.floor() as usize, d.fract());
        let (a, c) = (self.b[(self.w + 2 * n - 1 - k) % n], self.b[(self.w + 2 * n - 2 - k) % n]);
        [a[0] + (c[0] - a[0]) * f, a[1] + (c[1] - a[1]) * f]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Slicer, Roll, Sweep, Isolator, Ring, Radio, Vibrato, Freeze, RevDelay, ModDelay, Granular, Warp, Twist, Scatter, BeatShift, Vinyl, SlowGear, Pump, TouchWah, StepFilter, Pan, Vocoder, OscBot, Bend }
const SLICES: [&[u8; 16]; 8] = [b"x.x.x.x.x.x.x.x.", b"xx.xxx.xxx.xx.x.", b"x..x..x..x..x.x.", b"xxx.xxx.xxx.xxx.", b"x.xxx.xx.x.xx.xx", b"xx..xx..xx..xx..", b"x...x...x...x...", b"x.x.xx.xx.x.xxx."];
const SCATTER: [[usize; 16]; 4] = [[0, 1, 2, 3, 0, 1, 2, 3, 8, 9, 10, 11, 8, 9, 14, 15], [0, 0, 2, 2, 4, 4, 6, 6, 8, 8, 10, 10, 12, 12, 14, 14], [0, 1, 0, 1, 4, 5, 4, 5, 8, 9, 8, 9, 12, 12, 12, 12], [3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12]];
const CHORDS: [&[f32]; 6] = [&[0.0], &[0.0, 12.0], &[0.0, 7.0], &[0.0, 4.0, 7.0], &[0.0, 3.0, 7.0], &[0.0, 7.0, 12.0, 19.0]];
#[derive(Clone, Copy)]
struct Grain { k: usize, n: usize, d: f32, rate: f32, pan: f32 }

/// An effect that follows the beat, or is held for a moment.
struct Beat {
    mode: Mode, sr: f32, p: [f32; 8], past: Past, held: Vec<[f32; 2]>, grains: Vec<Grain>, f: [Svf; 16], bands: Vec<(Svf, Svf, f32)>,
    trig: bool, t: f64, env: f32, lfo: f32, osc: [f32; 4], seed: u32, len: usize, at: f32, age: f32, going: bool, step: i64, target: f32, skip: bool, gate: bool, fb: [f32; 2],
}
impl Beat {
    fn new(mode: &str, sr: f32) -> Option<Beat> {
        use Mode::*;
        let (m, keep) = match mode {
            "slicer" => (Slicer, 0.0), "roll" => (Roll, 4.0), "sweep" => (Sweep, 0.0), "isolator" => (Isolator, 0.0), "ring" => (Ring, 0.0), "radio" => (Radio, 0.0), "vibrato" => (Vibrato, 0.1), "freeze" => (Freeze, 2.0),
            "revdelay" => (RevDelay, 6.0), "moddelay" => (ModDelay, 4.2), "granular" => (Granular, 3.0), "warp" => (Warp, 4.0), "twist" => (Twist, 6.0), "scatter" => (Scatter, 9.0), "beatshift" => (BeatShift, 9.0), "vinyl" => (Vinyl, 0.1),
            "slowgear" => (SlowGear, 0.0), "pump" => (Pump, 0.0), "touchwah" => (TouchWah, 0.0), "stepfilter" => (StepFilter, 0.0), "mpan" => (Pan, 0.0), "vocoder" => (Vocoder, 0.0), "oscbot" => (OscBot, 0.0), "pbend" => (Bend, 0.2),
            _ => return None,
        };
        Some(Beat { mode: m, sr, p: [0.0; 8], past: Past::new((sr * keep) as usize + 4), held: vec![[0.0; 2]; match m { Freeze => (sr * 2.0) as usize, Roll => (sr * 4.0) as usize, _ => 0 }], grains: Vec::with_capacity(24), f: [Svf::default(); 16], bands: vec![(Svf::default(), Svf::default(), 0.0); if m == Vocoder { 14 } else { 0 }],
            trig: false, t: 0.0, env: 0.0, lfo: 0.0, osc: [0.0; 4], seed: 12345, len: 0, at: 0.0, age: 0.0, going: false, step: i64::MIN, target: 0.5, skip: false, gate: false, fb: [0.0; 2] })
    }
    fn rnd(&mut self) -> f32 { self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); self.seed as f32 / 4294967296.0 }
    fn tick(&mut self, x: [f32; 2], b: f64, spb: f32) -> [f32; 2] {
        use Mode::*;
        let (sr, p) = (self.sr, self.p);
        let g = |hz: f32| (PI * hz.min(sr * 0.45) / sr).tan();
        let near = |secs: f32| 1.0 - (-1.0 / (secs * sr)).exp();
        // the share of the effect is the last setting
        let wet = |y: [f32; 2]| [x[0] + (y[0] - x[0]) * p[7], x[1] + (y[1] - x[1]) * p[7]];
        let both = |v: f32| [v, v];
        let edge = |f: f32| (f * 40.0).min((1.0 - f) * 40.0).min(1.0);
        match self.mode {
            Slicer => {
                let s = b / f64::from(p[1]);
                let on = SLICES[p[0] as usize % 8][(s.floor() as i64).rem_euclid(16) as usize] == b'x' && s.rem_euclid(1.0) < f64::from(p[2]);
                self.env += (if on { 1.0 } else { 0.0 } - self.env) * near(if on { 0.004 } else { 0.009 });
                let k = 1.0 - p[3] + p[3] * self.env;
                [x[0] * k, x[1] * k]
            }
            Roll => {
                self.past.put(x);
                if std::mem::take(&mut self.trig) {
                    // the piece began on the last grid line: what was played since then is its start
                    self.len = ((p[0] * spb) as usize).clamp(64, self.held.len());
                    self.at = ((b / f64::from(p[0])).rem_euclid(1.0) as f32 * self.len as f32).round() % self.len as f32;
                    self.age = self.at; self.going = true;
                    for k in 0..self.at as usize { self.held[k] = self.past.ago(self.at - k as f32); }
                }
                if !self.going { return x; }
                let k = self.at as usize;
                if (self.age as usize) < self.len { self.held[k] = x; self.age += 1.0; }
                self.at = ((k + 1) % self.len) as f32;
                wet(self.held[k])
            }
            Sweep => {
                let ph = (b / f64::from(p[1])).rem_euclid(1.0) as f32;
                let k = g(p[2] * (p[3] / p[2]).powf(1.0 - (ph * 2.0 - 1.0).abs()));
                std::array::from_fn(|c| { let o = self.f[c].tick(x[c], k, 1.0 / p[4]); match p[0] as i32 { 1 => o.hp, 2 => o.bp, _ => o.lp } })
            }
            Isolator => {
                let (lo, hi) = (g(250.0), g(2500.0));
                std::array::from_fn(|c| {
                    let f = &mut self.f[c * 8..c * 8 + 8];
                    let low = f[0].tick(x[c], lo, SQRT_2).lp; let low = f[1].tick(low, lo, SQRT_2).lp;
                    let r = f[2].tick(x[c], lo, SQRT_2).hp; let r = f[3].tick(r, lo, SQRT_2).hp;
                    let mid = f[4].tick(r, hi, SQRT_2).lp; let mid = f[5].tick(mid, hi, SQRT_2).lp;
                    let top = f[6].tick(r, hi, SQRT_2).hp; let top = f[7].tick(top, hi, SQRT_2).hp;
                    low * p[0] + mid * p[1] + top * p[2]
                })
            }
            Ring => { self.osc[0] = (self.osc[0] + p[0] / sr).fract(); let m = (self.osc[0] * TAU).sin(); wet([x[0] * m, x[1] * m]) }
            Radio => {
                let n = (self.rnd() - 0.5) * p[2];
                let n = if self.rnd() < 0.002 { n * 8.0 } else { n };
                let v = self.f[0].tick((x[0] + x[1]) * 0.5, g(p[0]), 1.0 / 1.6).bp;
                both((v * p[1]).tanh() / p[1].tanh() * 0.9 + n)
            }
            Vibrato => {
                self.past.put(x);
                self.lfo = (self.lfo + p[0] / sr).fract();
                wet(self.past.ago((0.002 + p[1] * 0.004 * (1.0 + (TAU * self.lfo).sin())) * sr))
            }
            Freeze => {
                self.past.put(x);
                if std::mem::take(&mut self.trig) {
                    self.len = ((p[0] * sr) as usize).clamp(256, self.held.len());
                    self.at = 0.0; self.age = 0.0; self.env = 0.0; self.going = true;
                    for k in 0..self.len { self.held[k] = self.past.ago((self.len - 1 - k) as f32); }
                }
                if !self.going { return x; }
                let n = self.len;
                let (a, c) = (self.at as usize, (self.at as usize + n / 2) % n);
                let (wa, wc) = ((PI * a as f32 / n as f32).sin().powi(2), (PI * c as f32 / n as f32).sin().powi(2));
                self.at = ((a + 1) % n) as f32;
                self.env += (1.0 - self.env) * near(p[1]);
                let y: [f32; 2] = std::array::from_fn(|i| (self.held[a][i] * wa + self.held[c][i] * wc) * self.env * p[2] + x[i] * p[3]);
                wet(y)
            }
            RevDelay => {
                let n = (p[0] * spb).clamp(64.0, (self.past.b.len() / 2 - 2) as f32).round();
                self.at = (self.at + 1.0) % n;
                let k = (self.at / 256.0).min((n - self.at) / 256.0).min(1.0);
                let y = self.past.ago(2.0 * self.at).map(|v| v * k);
                self.past.put([x[0] + y[0] * p[1], x[1] + y[1] * p[1]]);
                wet(y)
            }
            ModDelay => {
                let n = (p[0] * spb).min(self.past.b.len() as f32 - sr * 0.02);
                self.lfo = (self.lfo + p[2] / sr).fract();
                let (md, a) = (p[3] * 0.006 * sr, TAU * self.lfo);
                let (l, r, k) = (self.past.ago(n + md * (1.0 + a.sin()))[0], self.past.ago(n + md * (1.0 + a.cos()))[1], g(p[4]));
                let y = [self.f[0].tick(l, k, 1.2).lp, self.f[1].tick(r, k, 1.2).lp];
                self.past.put([x[0] + y[0] * p[1], x[1] + y[1] * p[1]]);
                wet(y)
            }
            Granular => {
                self.past.put([x[0] + self.fb[0] * p[5], x[1] + self.fb[1] * p[5]]);
                let n = p[0] * sr;
                if self.rnd() < p[1] / sr && self.grains.len() < 24 {
                    let up = if self.rnd() < p[3] { 12.0 } else { 0.0 };
                    let rate = 2f32.powf((p[2] + up) / 12.0);
                    let (d, pan) = (n * rate.max(1.0) + self.rnd() * p[4] * sr, self.rnd() * 2.0 - 1.0);
                    self.grains.push(Grain { k: 0, n: n as usize, d, rate, pan });
                }
                let mut y = [0f32; 2];
                for q in &mut self.grains {
                    let v = self.past.ago(q.d - q.k as f32 * (q.rate - 1.0));
                    let v = (v[0] + v[1]) * 0.5 * (PI * q.k as f32 / q.n as f32).sin().powi(2);
                    y[0] += v * (1.0 - q.pan.max(0.0) * 0.7); y[1] += v * (1.0 + q.pan.min(0.0) * 0.7);
                    q.k += 1;
                }
                self.grains.retain(|q| q.k < q.n);
                let k = 1.0 / (p[1] * p[0]).sqrt().max(1.0);
                self.fb = y.map(|v| v * k);
                wet(self.fb)
            }
            Warp => {
                self.past.put(x);
                if std::mem::take(&mut self.trig) { self.at = 0.0; self.age = 0.0; self.going = true; }
                if !self.going { return x; }
                self.age += 1.0;
                let rate = (1.0 - (self.age / (p[0] * spb)).min(1.0)).powf(p[1]);
                // how far the tape has fallen behind
                self.at = (self.at + 1.0 - rate).min((self.past.b.len() - 2) as f32);
                let k = (rate * 100.0).min(1.0);
                wet(self.past.ago(self.at).map(|v| v * k))
            }
            Twist => {
                self.past.put(x);
                if std::mem::take(&mut self.trig) { self.at = 0.0; self.age = 0.0; self.len = ((p[0] * spb) as usize).max(256); self.going = true; }
                if !self.going { return x; }
                self.age += 1.0;
                let (k, n) = ((self.age / (p[1] * spb)).min(1.0), self.len as f32);
                self.at = (self.at + 2f32.powf(k * p[2] / 12.0)) % n;
                // the loop is what was heard just before the button
                let y = self.past.ago((self.age - 1.0 + n - self.at).min((self.past.b.len() - 2) as f32));
                let c = g(400.0 * 40f32.powf(k));
                wet([self.f[0].tick(y[0], c, 1.4).lp, self.f[1].tick(y[1], c, 1.4).lp])
            }
            Scatter => {
                self.past.put(x);
                let s = b / f64::from(p[1]);
                let (i, f) = (s.floor() as i64, s.rem_euclid(1.0) as f32);
                if i != self.step { self.step = i; self.skip = self.rnd() > p[2]; }
                let k = i.rem_euclid(16) as usize;
                let back = (k + 16 - SCATTER[p[0] as usize % 4][k]) % 16;
                if self.skip || back == 0 { return x; }
                let (y, w) = (self.past.ago(back as f32 * p[1] * spb), edge(f));
                wet([y[0] * w + x[0] * (1.0 - w), y[1] * w + x[1] * (1.0 - w)])
            }
            BeatShift => { self.past.put(x); wet(self.past.ago(p[0] * spb)) }
            Vinyl => {
                self.past.put(x);
                self.lfo = (self.lfo + 0.55 / sr).fract();
                let y = self.past.ago((0.003 + p[0] * 0.0025 * (TAU * self.lfo).sin()) * sr);
                let c = if self.rnd() < p[1] * 0.0015 { (self.rnd() - 0.5) * 0.6 * p[1] } else { 0.0 };
                let n = self.f[2].tick(c, g(3000.0), 2.0).bp + (self.rnd() - 0.5) * 0.006 * p[1];
                let k = g(p[2]);
                wet([self.f[0].tick(y[0], k, 0.9).lp + n, self.f[1].tick(y[1], k, 0.9).lp + n])
            }
            SlowGear => {
                self.env = x[0].abs().max(x[1].abs()).max(self.env * (-1.0 / (0.03 * sr)).exp());
                if self.env > p[0] && !self.gate { self.gate = true; self.at = 0.0; }
                if self.env < p[0] * 0.3 { self.gate = false; }
                self.at = (self.at + 1.0 / (p[1].max(0.02) * sr)).min(1.0);
                let k = self.at * self.at;
                wet([x[0] * k, x[1] * k])
            }
            Pump => { let k = 1.0 - p[1] * (-(b / f64::from(p[0])).rem_euclid(1.0) as f32 * p[2]).exp(); wet([x[0] * k, x[1] * k]) }
            TouchWah => {
                let v = (x[0].abs() + x[1].abs()) * 0.5;
                self.env += (v - self.env) * near(if v > self.env { 0.002 } else { 0.08 });
                let k = (self.env * p[0]).min(1.0);
                let c = g(if p[4] > 0.5 { p[2] * (p[1] / p[2]).powf(k) } else { p[1] * (p[2] / p[1]).powf(k) });
                wet([self.f[0].tick(x[0], c, 1.0 / p[3]).bp * 2.0, self.f[1].tick(x[1], c, 1.0 / p[3]).bp * 2.0])
            }
            StepFilter => {
                let i = (b / f64::from(p[0])).floor() as i64;
                if i != self.step { self.step = i; let mut h = (i as u32).wrapping_mul(2654435761); h ^= h >> 15; self.target = (h % 1000) as f32 / 1000.0; }
                self.at += (self.target - self.at) * near(p[4]);
                let c = g(p[1] * (p[2] / p[1]).powf(self.at));
                wet([self.f[0].tick(x[0], c, 1.0 / p[3]).lp, self.f[1].tick(x[1], c, 1.0 / p[3]).lp])
            }
            Pan => { let (a, m) = ((p[0] + 1.0) * PI / 4.0, (x[0] + x[1]) * 0.5 * SQRT_2); wet([m * a.cos(), m * a.sin()]) }
            Vocoder | OscBot => {
                let ch = CHORDS[p[1] as usize % 6];
                let mut car = 0.0;
                for (o, up) in self.osc.iter_mut().zip(ch) {
                    *o = (*o + 440.0 * 2f32.powf((p[0] + up - 69.0) / 12.0) / sr).fract();
                    car += if p[2] > 0.5 { if *o < 0.5 { 1.0 } else { -1.0 } } else { 2.0 * *o - 1.0 } / ch.len() as f32;
                }
                let v = (x[0] + x[1]) * 0.5;
                if self.mode == OscBot {
                    self.env += (v.abs() - self.env) * near(if v.abs() > self.env { 0.003 } else { 0.06 });
                    return wet(both(self.f[0].tick(car, g(p[3] * (0.3 + (self.env * 6.0).min(1.0))), 0.8).lp * (self.env * 4.0).min(1.5)));
                }
                let mut y = 0.0;
                for (k, (a, s, e)) in self.bands.iter_mut().enumerate() {
                    let (c, q) = (g(120.0 * 70f32.powf(k as f32 / 13.0)), 1.0 / 6.0);
                    let l = (a.tick(v, c, q).bp * q).abs();
                    *e += (l - *e) * near(if l > *e { 0.002 } else { 0.03 });
                    y += s.tick(car, c, q).bp * q * *e;
                }
                wet(both((y * 6.0 * p[3]).tanh() + self.f[0].tick(v, g(6000.0), 0.7).hp * p[4]))
            }
            Bend => {
                self.past.put(x);
                if std::mem::take(&mut self.trig) { self.at = 0.0; }
                let s = p[0].abs() / (p[1] * spb).max(1.0);
                self.at += (p[0] - self.at).clamp(-s, s);
                let w = (0.06 * sr).round();
                self.age = (self.age + 1.0 - 2f32.powf(self.at / 12.0)).rem_euclid(w);
                let (d2, k) = ((self.age + w / 2.0) % w, (PI * self.age / w).sin().powi(2));
                let (a, c) = (self.past.ago(self.age), self.past.ago(d2));
                wet([a[0] * k + c[0] * (1.0 - k), a[1] * k + c[1] * (1.0 - k)])
            }
        }
    }
}
impl Proc for Beat {
    fn set(&mut self, p: &Params, _: f32) {
        use Mode::*;
        let n = |k: &str| num(p, k);
        let mix = if p.contains_key("mix") { n("mix") } else { 1.0 };
        let gain = |k: &str| if n(k) <= -40.0 { 0.0 } else { 10f32.powf(n(k) / 20.0) };
        let square = if text(p, "wave") == "square" { 1.0 } else { 0.0 };
        let v: [f32; 5] = match self.mode {
            Slicer => [n("pattern"), n("step").max(0.01), n("duty"), n("depth"), 0.0], Roll => [n("len").max(0.01), 0.0, 0.0, 0.0, 0.0],
            Sweep => [match text(p, "type") { "highpass" => 1.0, "bandpass" => 2.0, _ => 0.0 }, n("rate").max(0.01), n("min").max(20.0), n("max").max(20.0), n("q").max(0.1)],
            Isolator => [gain("low"), gain("mid"), gain("high"), 0.0, 0.0], Ring => [n("freq"), 0.0, 0.0, 0.0, 0.0], Radio => [n("tone"), 10f32.powf(n("drive") / 20.0), n("noise"), 0.0, 0.0],
            Vibrato => [n("rate"), n("depth"), 0.0, 0.0, 0.0], Freeze => [n("len"), n("attack").max(0.001), n("level"), n("through"), 0.0], RevDelay => [n("time"), n("feedback"), 0.0, 0.0, 0.0], ModDelay => [n("time"), n("feedback"), n("rate"), n("depth"), n("tone")],
            Granular => { self.p[5] = n("feedback"); [n("size").max(0.005), n("density"), n("pitch"), n("octaves"), n("spray")] }
            Warp => [n("time").max(0.1), n("curve"), 0.0, 0.0, 0.0], Twist => [n("len"), n("time").max(0.1), n("rise"), 0.0, 0.0], Scatter => [n("type"), n("step").max(0.01), n("depth"), 0.0, 0.0], BeatShift => [n("shift"), 0.0, 0.0, 0.0, 0.0],
            Vinyl => [n("wow"), n("noise"), n("tone"), 0.0, 0.0], SlowGear => [10f32.powf(n("sens") / 20.0), n("rise"), 0.0, 0.0, 0.0], Pump => [n("rate").max(0.01), n("depth"), n("release"), 0.0, 0.0], TouchWah => [n("sens"), n("low"), n("high"), n("q").max(0.1), n("down")],
            StepFilter => [n("step").max(0.01), n("low"), n("high"), n("q").max(0.1), n("smooth").max(0.0005)], Pan => [n("pos"), 0.0, 0.0, 0.0, 0.0],
            Vocoder => [n("note"), n("chord"), square, n("level"), n("sib")], OscBot => [n("note"), n("chord"), square, n("tone"), 0.0], Bend => [n("bend"), n("time"), 0.0, 0.0, 0.0],
        };
        self.p[..5].copy_from_slice(&v);
        self.p[7] = mix;
    }
    fn start(&mut self) { self.trig = true; }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], cx: &Ctx) {
        let per = cx.when.bpm / 60.0 / f64::from(self.sr);
        let spb = (1.0 / per) as f32;
        // without a running clock the effects keep a beat of their own
        let from = if cx.when.playing { self.t = cx.when.beat; cx.when.beat } else { self.t };
        for i in 0..l.len() { let y = self.tick([l[i], r[i]], from + i as f64 * per, spb); l[i] = y[0]; r[i] = y[1]; }
        self.t += l.len() as f64 * per;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plug::When;
    const SR: f32 = 48000.0;
    fn run(k: &str, own: Value, x: &[f32], press: usize) -> Vec<f32> {
        let f = find(k).unwrap();
        let p = f.params(own.as_object().unwrap());
        let mut e = f.make(&p, SR, 120.0).unwrap();
        let mut out = vec![];
        for (b, c) in x.chunks(64).enumerate() {
            if b * 64 == press { e.start(); }
            let (mut l, mut r) = (c.to_vec(), c.to_vec());
            e.run(&mut l, &mut r, &Ctx { when: When { bpm: 120.0, beat: (b * 64) as f64 / 24000.0, playing: true }, bpm: 120.0, side: None });
            out.extend(l);
        }
        out
    }
    fn sine(f: f32, n: usize) -> Vec<f32> { (0..n).map(|i| (TAU * f * i as f32 / SR).sin() * 0.4).collect() }
    #[test]
    fn every_looper_effect_runs_and_stays_sane() {
        let x: Vec<f32> = sine(220.0, 192000).iter().enumerate().map(|(i, v)| v * if (i / 12000) % 2 == 0 { 1.0 } else { 0.05 }).collect();
        assert_eq!(effects().len(), 62);
        for (k, _) in effects() {
            let y = run(k, serde_json::json!({}), &x, 48000);
            let peak = y.iter().fold(0f32, |a, v| a.max(v.abs()));
            assert!(y.iter().all(|v| v.is_finite()) && peak > 0.01 && peak < 6.0, "{k}: {peak}");
        }
        for b in banks().input.iter().chain(&banks().tracks).flatten() { assert!(find(b).is_some(), "{b}"); }
    }
    #[test]
    fn a_roll_repeats_the_last_piece_on_the_grid() {
        // every sample says when it was, so the output shows what is repeated
        let x: Vec<f32> = (0..480000).map(|i| i as f32).collect();
        // a sixteenth is 6000 samples; pressed 1600 samples into the ninth
        let y = run("roll", serde_json::json!({}), &x, 49600 / 64 * 64);
        for i in (49600..480000).step_by(997) { let want = 48000 + i % 6000; assert!((y[i] - want as f32).abs() < 2.0, "{i}: {} not {want}", y[i]); }
    }
    #[test]
    fn a_tape_stops_and_a_slicer_cuts() {
        let x = sine(440.0, 96000);
        let peak = |v: &[f32]| v.iter().fold(0f32, |a, v| a.max(v.abs()));
        let y = run("tapestop", serde_json::json!({"time": 1}), &x, 24000);
        assert!(peak(&y[..24000]) > 0.39 && peak(&y[49000..]) < 1e-3);
        let y = run("slicer", serde_json::json!({"pattern": 6}), &x, 0);
        assert!(peak(&y[1000..3000]) > 0.35 && peak(&y[12000..23000]) < 0.01);
    }
}

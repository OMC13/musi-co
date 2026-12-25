//! Voice Live: listens to the microphone and plays instruments as the sound is made. A beatbox hit is measured 6, 12 or
//! 20 ms after it starts, compared with the person's own takes, and fires its channel in the same block; a hummed or sung
//! note is followed every 2.5 ms. Both follow the noise of the room and react only to what stands out from it.
//! `Listener` runs in the audio thread and never allocates; `Model` is worked out by the window.
use crate::dsp::{Biquad, Coef, Shape};
use crate::swift::{Check, PIECE};
use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MAX: usize = 8;
const NB: usize = 13;
const EDGES: [f32; NB + 1] = [40.0, 90.0, 160.0, 250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 4000.0, 6300.0, 10000.0, 14000.0, 20000.0];
const D: usize = 36;
type V = [f32; D];
/// Which measures belong together: 0 energy per band, 1 simple ones, 2 the shape of the sound, 3 tone and time.
const GROUP: [u8; D] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 3, 3, 3, 3, 3, 3];
/// Tried on the person's own takes; the one that tells their sounds apart best is used.
const WEIGHTS: [[f32; 4]; 5] = [[1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 0.35, 1.0], [0.5, 1.0, 1.0, 1.4], [1.0, 0.6, 0.7, 2.2], [0.35, 1.0, 1.6, 1.0]];

/// What a hit sounds like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Feat {
    pub bands: [f32; NB], pub mfcc: [f32; 12], pub env: [f32; 3],
    pub cen: f32, pub zcr: f32, pub flat: f32, pub rise: f32, pub roll: f32, pub peaky: f32, pub period: f32, pub low_decay: f32, pub peak: f32,
}
/// One take, measured at every response time, so that any setting can use it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Take { pub f6: Feat, pub f12: Feat, pub f20: Feat }
impl Take { fn at(&self, ms: u32) -> &Feat { match ms { 6 => &self.f6, 20 => &self.f20, _ => &self.f12 } } }

impl Feat {
    fn vec(&self) -> V {
        let mut v = [0.0; D];
        for i in 0..NB { v[i] = (self.bands[i] + 1e-3).log10(); }
        v[13] = self.cen.max(50.0).log2() / 2.0; v[14] = self.zcr * 4.0; v[15] = self.flat * 3.0; v[16] = self.rise;
        for i in 0..12 { v[17 + i] = self.mfcc[i] / 10.0; }
        v[29] = self.roll.max(50.0).log2() / 2.0; v[30] = self.peaky; v[31] = self.period;
        for i in 0..3 { v[32 + i] = self.env[i] * 2.0; }
        v[35] = self.low_decay;
        v
    }
    /// A steady voiced sound (humming, a hummed bass), not a hit: it does not fade within the window and has a clear pitch.
    pub fn tonal(&self) -> bool {
        if self.env[2] < 0.24 || self.low_decay <= -0.35 || self.flat >= 0.35 { return false; }
        // a kick peaks in its first moments; a hum swells, and a swelling sound needs less proof of pitch
        if self.rise > 0.35 { return self.period > 0.5 || self.peaky > 0.45; }
        self.rise > 0.2 && (self.period > 0.72 || self.peaky > 0.62)
    }
    pub fn velocity(&self) -> f32 { let db = 20.0 * self.peak.max(1e-5).log10(); (20.0 + (db + 46.0) / 44.0 * 107.0).round().clamp(20.0, 127.0) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Kick, Snare, Hat, Ohat, Bass, Clap, Rim, Tom, Crash, #[default] Custom }
impl Kind {
    fn template(self) -> Option<[f32; NB]> {
        Some(match self {
            Kind::Kick => [0.18, 0.32, 0.22, 0.11, 0.06, 0.04, 0.025, 0.015, 0.01, 0.005, 0.003, 0.002, 0.0],
            Kind::Bass => [0.22, 0.36, 0.2, 0.09, 0.05, 0.035, 0.02, 0.012, 0.008, 0.004, 0.002, 0.001, 0.0],
            Kind::Snare => [0.01, 0.03, 0.06, 0.09, 0.12, 0.13, 0.13, 0.12, 0.11, 0.09, 0.06, 0.04, 0.01],
            Kind::Hat | Kind::Ohat => [0.0, 0.0, 0.003, 0.005, 0.008, 0.012, 0.02, 0.04, 0.08, 0.17, 0.3, 0.27, 0.09],
            _ => return None,
        })
    }
}

/// How well the person's own takes are told apart, each one left out in turn.
#[derive(Clone, Copy, Debug)]
pub struct Test { pub acc: f32, pub n: usize, pub worst: Option<(usize, usize)>, d90: f32 }

/// Everything the listener needs to know a hit, worked out once.
#[derive(Clone, Default)]
pub struct Model {
    pub ms: u32, kinds: Vec<Kind>, vecs: Vec<Vec<V>>, have: Vec<usize>, trained: bool, sd: Vec<f32>, w: Vec<f32>, rej: f32, sure: f32,
    marks: Vec<Vec<usize>>, alike: Vec<Vec<bool>>, lim: Vec<Vec<f32>>, tonal: Vec<bool>, min_peak: f32, pub test: Option<Test>, early: Vec<Model>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How { Trained, Rule, /** a hummed note: the melody's */ Tonal, /** nothing like the person's sounds */ Ignored }
#[derive(Clone, Copy, Debug)]
pub struct Hit { pub to: [Option<u8>; 2], pub class: Option<u8>, pub how: How, pub sure: f32, d: f32 }

fn cosine(a: &[f32; NB], b: &[f32; NB]) -> f32 { let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0); for i in 0..NB { ab += a[i] * b[i]; aa += a[i] * a[i]; bb += b[i] * b[i]; } ab / (aa * bb).max(1e-12).sqrt() }

impl Model {
    pub fn new(kinds: &[Kind], takes: &[Vec<Take>], ms: u32, looks: bool) -> Model {
        let mut m = Model { ms, kinds: kinds.to_vec(), rej: f32::MAX, sure: 1.01, ..Default::default() };
        let n = kinds.len();
        let feats: Vec<Vec<&Feat>> = (0..n).map(|i| takes.get(i).map(|t| t.iter().map(|t| t.at(ms)).collect()).unwrap_or_default()).collect();
        m.vecs = feats.iter().map(|f| f.iter().map(|f| f.vec()).collect()).collect();
        m.have = (0..n).filter(|i| feats[*i].len() >= 2).collect();
        let mut peaks: Vec<f32> = feats.iter().flatten().map(|f| f.peak).collect();
        peaks.sort_by(f32::total_cmp);
        if peaks.len() >= 6 { m.min_peak = 0.3 * peaks[peaks.len() / 5]; }
        m.tonal = feats.iter().map(|f| f.len() >= 2 && f.iter().filter(|f| f.tonal()).count() * 2 >= f.len()).collect();
        // the average sound of each: energy per band
        let t: Vec<Option<[f32; NB]>> = (0..n).map(|i| if feats[i].len() >= 2 { let mut a = [0.0; NB]; for f in &feats[i] { for (x, y) in a.iter_mut().zip(&f.bands) { *x += y / feats[i].len() as f32; } } Some(a) } else { kinds[i].template() }).collect();
        // two sounds that are much alike (a hat and an open hat) are never heard as both at once
        m.alike = (0..n).map(|a| (0..n).map(|b| matches!((&t[a], &t[b]), (Some(x), Some(y)) if cosine(x, y) > 0.93)).collect()).collect();
        // the bands where each one stands out most from the others
        m.marks = (0..n).map(|c| {
            let Some(own) = &t[c] else { return vec![] };
            let others: Vec<&[f32; NB]> = (0..n).filter(|o| *o != c && !m.alike[c][*o]).filter_map(|o| t[o].as_ref()).collect();
            if others.is_empty() { return vec![]; }
            let mut v: Vec<(usize, f32)> = (0..NB).map(|i| (i, ((own[i] + 1e-3) / (others.iter().map(|o| o[i]).fold(0.0, f32::max) + 1e-3)).ln())).collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            v.into_iter().take(3).filter(|x| x.1 > 0.7).map(|x| x.0).collect()
        }).collect();
        // how loud the marks of `c` can be inside `o` alone
        let pres = |b: &[f32; NB], c: usize| m.marks[c].iter().map(|i| b[*i]).sum::<f32>();
        const S: f32 = 0.5;
        m.lim = (0..n).map(|c| (0..n).map(|o| {
            let own: Vec<f32> = feats[o].iter().map(|f| pres(&f.bands, c)).collect();
            let l = if own.len() >= 3 {
                let k = own.len() as f32;
                let mean = own.iter().sum::<f32>() / k;
                let sd = (own.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / k).sqrt();
                (mean + (3.0 + 3.0 * S) * sd).max(own.iter().copied().fold(0.0, f32::max) * (1.2 + S))
            } else { t[o].as_ref().map_or(0.0, |b| pres(b, c)) * (2.0 + 3.0 * S) };
            l.max(0.015 + 0.03 * S)
        }).collect()).collect();
        if m.have.len() >= 2 {
            m.sd = m.spread();
            let mut best: Option<(Vec<f32>, Option<Test>)> = None;
            for w in WEIGHTS {
                m.w = GROUP.iter().map(|g| w[*g as usize]).collect();
                let t = m.try_out();
                if best.as_ref().is_none_or(|b| matches!((t, b.1), (Some(t), Some(o)) if t.acc > o.acc + 0.005)) { best = Some((m.w.clone(), t)); }
                if t.is_none() { break; }
            }
            if let Some((w, t)) = best { m.w = w; m.test = t; }
            m.trained = true;
            m.sure = m.sure_from();
            if let Some(t) = m.test { m.rej = (t.d90 * 2.2).max(1.2); }
        }
        if looks { m.early = [6, 12].into_iter().filter(|e| *e < ms).map(|e| Model::new(kinds, takes, e, false)).filter(|e| e.trained && e.sure <= 0.9).collect(); }
        m
    }
    /// How much each measure differs within the person's own sounds: those that stay put count most.
    fn spread(&self) -> Vec<f32> {
        let (mut sd, mut n) = (vec![0f32; D], 0usize);
        for c in &self.have {
            let xs = &self.vecs[*c];
            for i in 0..D { let m = xs.iter().map(|x| x[i]).sum::<f32>() / xs.len() as f32; sd[i] += xs.iter().map(|x| (x[i] - m).powi(2)).sum::<f32>(); }
            n += xs.len() - 1;
        }
        sd.iter().map(|v| (v / n.max(1) as f32).sqrt().max(0.08)).collect()
    }
    fn dist(&self, a: &V, b: &V) -> f32 { let (mut s, mut ws) = (0.0, 0.0); for i in 0..D { s += self.w[i] * ((a[i] - b[i]) / self.sd[i]).powi(2); ws += self.w[i]; } (s / ws).sqrt() }
    /// The three closest takes of each sound vote. Gives the sound, how far it is and how sure (0.5 to 1).
    fn nearest(&self, v: &V, skip: Option<(usize, usize)>) -> (usize, f32, f32) {
        let (mut b1, mut b2) = ((0, f32::INFINITY), f32::INFINITY);
        for &c in &self.have {
            let mut top = [f32::INFINITY; 3];
            for (k, x) in self.vecs[c].iter().enumerate() {
                if skip == Some((c, k)) { continue; }
                let mut d = self.dist(v, x);
                for t in &mut top { if d < *t { std::mem::swap(t, &mut d); } }
            }
            let k = top.iter().filter(|t| t.is_finite()).count();
            let d = if k == 0 { f32::INFINITY } else { top[..k].iter().sum::<f32>() / k as f32 };
            if d < b1.1 { b2 = b1.1; b1 = (c, d); } else if d < b2 { b2 = d; }
        }
        (b1.0, b1.1, if b2.is_finite() { b2 / (b1.1 + b2 + 1e-9) } else { 1.0 })
    }
    fn tested(&self) -> Vec<usize> { self.have.iter().copied().filter(|c| self.vecs[*c].len() >= 3).collect() }
    fn try_out(&self) -> Option<Test> {
        let have = self.tested();
        if have.len() < 2 { return None; }
        let (mut ok, mut n, mut ds, mut wrong) = (0, 0, vec![], std::collections::HashMap::new());
        for c in have { for (k, x) in self.vecs[c].iter().enumerate() {
            let r = self.nearest(x, Some((c, k)));
            n += 1; ds.push(r.1);
            if r.0 == c { ok += 1; } else { *wrong.entry((c.min(r.0), c.max(r.0))).or_insert(0) += 1; }
        } }
        ds.sort_by(f32::total_cmp);
        let worst = wrong.into_iter().max_by_key(|w| w.1).filter(|w| f64::from(w.1) >= (n as f64 * 0.08).max(2.0)).map(|w| w.0);
        Some(Test { acc: ok as f32 / n as f32, n, worst, d90: ds[(ds.len() as f32 * 0.9) as usize] })
    }
    /// How sure an early look has to be: past the surest mistake on the person's own takes.
    fn sure_from(&self) -> f32 {
        let have = self.tested();
        if have.len() < 2 { return 1.01; }
        let mut worst = 0f32;
        for c in have { for (k, x) in self.vecs[c].iter().enumerate() { let r = self.nearest(x, Some((c, k))); if r.0 != c { worst = worst.max(r.2); } } }
        (worst + 0.04).clamp(0.6, 0.9)
    }
    fn find(&self, k: Kind) -> Option<usize> { self.kinds.iter().position(|x| *x == k) }

    /// Which of the sounds a hit is. `pitch`: the voice also plays notes, so hummed sounds go to the melody.
    pub fn decide(&self, f: &Feat, pitch: bool, both: bool) -> Hit {
        let tonal = f.tonal();
        let one = |c: Option<usize>, how, sure, d| Hit { to: [if matches!(how, How::Trained | How::Rule) { c.map(|c| c as u8) } else { None }, None], class: c.map(|c| c as u8), how, sure, d };
        if !self.trained {
            // a guess without training, by the spread of energy
            let fit = |k: Kind| { let t = k.template().unwrap_or_default(); let (mut xt, mut tt, mut xx) = (0.0, 0.0, 0.0); for i in 0..NB { xt += f.bands[i] * t[i]; tt += t[i] * t[i]; xx += f.bands[i] * f.bands[i]; } xx - xt * xt / tt };
            let k = [Kind::Kick, Kind::Snare, Kind::Hat].into_iter().min_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap_or(Kind::Kick);
            let c = match k {
                Kind::Hat => self.find(Kind::Hat).or_else(|| self.find(Kind::Ohat)),
                Kind::Kick if tonal && self.find(Kind::Bass).is_some() => return one(self.find(Kind::Bass), How::Rule, 0.5, 0.0),
                k => self.find(k),
            };
            return one(c, if pitch && tonal { How::Tonal } else { How::Rule }, 0.5, 0.0);
        }
        let (c, d, sure) = self.nearest(&f.vec(), None);
        if pitch && tonal && !self.tonal[c] && d >= self.rej.min(1e6) * 0.45 { return one(Some(c), How::Tonal, sure, d); }
        if d > self.rej {
            // far from every sound alone, but it may be two of them
            if both && let Some((a, b)) = self.two(&f.bands) { return Hit { to: [Some(a as u8), Some(b as u8)], class: Some(c as u8), how: How::Trained, sure, d }; }
            return one(Some(c), How::Ignored, sure, d);
        }
        let mut h = one(Some(c), How::Trained, sure, d);
        if both && let Some((a, b)) = self.two(&f.bands) { h.to = [Some(a as u8), Some(b as u8)]; }
        h
    }
    /// Two sounds at once (a kick with a hat): the marks of each are louder than they ever are in the other alone.
    fn two(&self, x: &[f32; NB]) -> Option<(usize, usize)> {
        let pres = |c: usize| self.marks[c].iter().map(|i| x[*i]).sum::<f32>();
        let ok = |c: usize| self.vecs[c].len() >= 3 && !self.marks[c].is_empty();
        let n = self.kinds.len();
        let mut best: Option<((usize, usize), f32)> = None;
        for a in (0..n).filter(|c| ok(*c)) { for b in (a + 1..n).filter(|c| ok(*c)) {
            if self.alike[a][b] { continue; }
            let sc = (pres(a) / self.lim[a][b]).min(pres(b) / self.lim[b][a]);
            if sc <= 1.0 { continue; }
            if (0..n).any(|c| c != a && c != b && ok(c) && !self.alike[c][a] && !self.alike[c][b] && pres(c) > self.lim[c][a].max(self.lim[c][b])) { continue; }
            if best.is_none_or(|x| sc > x.1) { best = Some(((a, b), sc)); }
        } }
        best.map(|b| b.0)
    }
    fn early(&self, f: &Feat, pitch: bool, both: bool) -> Option<Hit> {
        let h = self.decide(f, pitch, both);
        (h.how == How::Trained && h.sure >= self.sure && h.d <= self.rej * 0.7).then_some(h)
    }
}

// ---- notes ----
pub const NOTES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const SCALES: [(&str, &str, &[usize]); 8] = [("chromatic", "Every note", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]), ("major", "Major", &[0, 2, 4, 5, 7, 9, 11]), ("minor", "Minor", &[0, 2, 3, 5, 7, 8, 10]), ("hijaz", "Hijaz", &[0, 1, 4, 5, 7, 8, 10]),
    ("mpent", "Minor pentatonic", &[0, 3, 5, 7, 10]), ("Mpent", "Major pentatonic", &[0, 2, 4, 7, 9]), ("blues", "Blues", &[0, 3, 5, 6, 7, 10]), ("dorian", "Dorian", &[0, 2, 3, 5, 7, 9, 10])];
pub type Allowed = [bool; 12];
pub fn allowed(root: usize, scale: &str) -> Allowed { let mut a = [false; 12]; for s in SCALES.iter().find(|s| s.0 == scale).unwrap_or(&SCALES[0]).2 { a[(root + s) % 12] = true; } a }
/// The nearest allowed note.
fn snap(m: f32, al: &Allowed) -> i32 {
    let r = m.round() as i32;
    let ok = |p: i32| al[p.rem_euclid(12) as usize];
    if ok(r) { return r; }
    for k in 1..12 {
        let (dn, up) = (r - k, r + k);
        match (ok(dn), ok(up)) { (true, true) => return if m - dn as f32 <= up as f32 - m { dn } else { up }, (true, false) => return dn, (false, true) => return up, _ => {} }
    }
    r
}
/// The key that fits the time spent on each of the 12 notes: its root, and whether it is minor.
pub fn key_of(hist: &[f32; 12]) -> (usize, bool) {
    const P: [[f32; 12]; 2] = [[6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88], [6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17]];
    let mean = |a: &[f32; 12]| a.iter().sum::<f32>() / 12.0;
    let (hm, mut best) = (mean(hist), (0, false, f32::MIN));
    for (k, p) in P.iter().enumerate() { let pm = mean(p); for r in 0..12 {
        let (mut num, mut a, mut b) = (0.0, 0.0, 0.0);
        for i in 0..12 { let (x, y) = (hist[(i + r) % 12] - hm, p[i] - pm); num += x * y; a += x * x; b += y * y; }
        let c = num / (a * b).max(1e-12).sqrt();
        if c > best.2 { best = (r, k == 1, c); }
    } }
    (best.0, best.1)
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Chord { #[default] One, Triad, Seventh, Power, Octave }
/// The notes a sung note plays, in the key.
/// The notes that sound for `p`, stacked in thirds of the scale.
pub fn chord(p: i32, al: &Allowed, c: Chord) -> ([i32; 4], usize) {
    match c {
        Chord::One => ([p, 0, 0, 0], 1), Chord::Power => ([p, p + 7, p + 12, 0], 3), Chord::Octave => ([p, p + 12, 0, 0], 2),
        _ => {
            let n = if c == Chord::Seventh { 4 } else { 3 };
            if al.iter().all(|x| *x) || !al.iter().any(|x| *x) { return ([p, p + 4, p + 7, p + 10], n); }
            let (mut out, mut q) = ([p; 4], p);
            for o in &mut out[1..n] { let mut steps = 0; while steps < 2 { q += 1; if al[q.rem_euclid(12) as usize] { steps += 1; } } *o = q; }
            (out, n)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading { pub f: f32, pub conf: f32, pub rms: f32, pub dt: f32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev { On(i32, f32), Off(i32) }

/// From pitch readings to notes. A note starts, or changes to another, only where the voice has arrived: a singer slides
/// into a note, out of it and between two of them, and none of that is meant as notes. So the slope of the pitch decides,
/// not only how far it is from the last note.
pub struct Tracker {
    steady: f32, octave: i32, al: Allowed,
    pub note: Option<i32>, sung: i32, pub raw: Option<f32>, unv: f32, since: f32, hold: f32, hold_max: f32, hold_min: Option<f32>,
    /// The last readings of an unbroken voice, newest last: note, sureness, loudness.
    past: [(f32, f32, f32); PAST], n: usize, new: f32, away: f32, oct: f32, pk: f32, dip: Option<f32>, re: bool,
    /// What the note check heard, and how long ago (ms). It comes 30 to 50 ms late, so it never starts a note or holds one
    /// back: it only says which octave the voice is in, which echo and bright vowels hide from the fast reader.
    ai: Option<(f32, f32)>,
}
const PAST: usize = 64;
fn midi(f: f32) -> f32 { 69.0 + 12.0 * (f / 440.0).log2() }
fn loud(rms: f32) -> f32 { let db = 20.0 * rms.max(1e-5).log10(); (35.0 + (db + 48.0) / 40.0 * 92.0).round().clamp(30.0, 127.0) }

/// A straight line through the last readings.
struct Line { mean: f32, /** half tones a second */ slope: f32, /** the farthest reading from the line */ off: f32, sure: f32 }

impl Tracker {
    fn new() -> Tracker { Tracker { steady: 0.5, octave: 0, al: [true; 12], note: None, sung: 0, raw: None, unv: 0.0, since: 0.0, hold: 0.0, hold_max: 0.0, hold_min: None, past: [(0.0, 0.0, 0.0); PAST], n: 0, new: 0.0, away: 0.0, oct: 0.0, pk: 0.0, dip: None, re: false, ai: None } }
    /// No new note for a moment: a drum hit just fired, and its burst, or its fading low tail, is not a sung note.
    fn hold_off(&mut self, ms: f32) { self.hold = self.hold.max(ms); self.hold_max = 250.0; self.hold_min = None; self.fresh(); }
    fn fresh(&mut self) { self.n = 0; self.new = 0.0; self.away = 0.0; }
    fn begin(&mut self, m: f32, rms: f32, ev: &mut impl FnMut(Ev)) {
        if let Some(p) = self.note { ev(Ev::Off(p)); }
        self.sung = snap(m, &self.al);
        let p = self.sung + 12 * self.octave;
        (self.note, self.since, self.away, self.oct, self.re, self.pk, self.dip) = (Some(p), 0.0, 0.0, 0.0, false, rms, None);
        ev(Ev::On(p, loud(rms)));
    }
    fn line(&self, ms: f32, dt: f32) -> Option<Line> {
        let k = ((ms / dt).round() as usize + 1).clamp(3, PAST);
        if self.n < k { return None; }
        let s = &self.past[self.n - k..self.n];
        let (mid, mean) = ((k - 1) as f32 / 2.0, s.iter().map(|x| x.0).sum::<f32>() / k as f32);
        let (mut xy, mut xx) = (0.0, 0.0);
        for (i, x) in s.iter().enumerate() { let i = i as f32 - mid; xy += i * (x.0 - mean); xx += i * i; }
        let b = xy / xx;
        Some(Line { mean, slope: b * 1000.0 / dt, off: s.iter().enumerate().map(|(i, x)| (x.0 - mean - b * (i as f32 - mid)).abs()).fold(0.0, f32::max), sure: s.iter().map(|x| x.1).fold(1.0, f32::min) })
    }

    pub fn feed(&mut self, r: Reading, ev: &mut impl FnMut(Ev)) {
        let (s, dt, rms) = (self.steady.clamp(0.0, 1.0), r.dt, r.rms);
        const SURE: f32 = 0.88;
        if let Some(a) = &mut self.ai { a.1 += dt; if a.1 > 90.0 { self.ai = None; } }
        if self.hold > 0.0 { self.hold -= dt; }
        if self.hold_max > 0.0 {
            self.hold_max -= dt;
            let low = self.hold_min.map_or(rms, |m| m.min(rms));
            self.hold_min = Some(low);
            if self.hold <= 0.0 { if rms < 1.5 * low + 1e-4 && self.hold_max > 0.0 { self.hold = dt; } else { self.hold_max = 0.0; } }
        }
        if !(r.f > 60.0 && r.f < 1400.0 && r.conf >= 0.7 + 0.12 * s) {
            // silence ends a note quickly; a moment of unclear pitch inside one does not
            self.fresh();
            if let Some(p) = self.note {
                self.unv += if r.f == 0.0 && r.conf == 0.0 { 2.0 * dt } else { dt };
                if self.unv >= 7.5 { self.re = true; }
                if self.unv >= 24.0 + 36.0 * s { ev(Ev::Off(p)); self.note = None; self.raw = None; self.re = false; }
            }
            return;
        }
        self.unv = 0.0;
        let mut m = midi(r.f);
        let mut agreed = None;
        if let Some((n, age)) = self.ai { let k = ((m - n) / 12.0).round(); if (m - n - 12.0 * k).abs() < 0.7 { m -= 12.0 * k; agreed = Some(age); } }
        // a moment exactly an octave away is a mistake of the pitch reader; an octave leap that holds is real
        if self.note.is_some() && ((m - self.sung as f32).abs() - 12.0).abs() < 0.7 { self.oct += if agreed.is_some() { 1000.0 } else { dt }; if self.oct < 50.0 + 50.0 * s { m += if m > self.sung as f32 { -12.0 } else { 12.0 }; } } else { self.oct = 0.0; }
        self.raw = Some(m);
        // a leap between two readings is not a slide: what came before says nothing about where the voice goes now
        if self.n > 0 && (m - self.past[self.n - 1].0).abs() > 2.0 { self.n = 0; self.new = 0.0; }
        if self.n == PAST { self.past.copy_within(PAST / 2.., 0); self.n = PAST / 2; }
        self.past[self.n] = (m, r.conf, rms); self.n += 1; self.new += dt;
        let start = self.note.is_none() || self.re;
        if !start {
            self.since += dt;
            // the note began in the wrong octave: it moves at once
            if agreed.is_some_and(|a| a + 5.0 < self.since) && ((m - self.sung as f32).abs() - 12.0).abs() < 0.7 && snap(m, &self.al) != self.sung { self.begin(m, rms, ev); return; }
        }
        if self.hold > 0.0 { self.fresh(); return; }
        if start {
            // perhaps an octave leap: the next moments tell
            if self.oct > 0.0 && self.oct < 50.0 + 50.0 * s { return; }
            // clear and still: play now. A voice that slides into the note is waited for, but not for ever.
            let Some(l) = self.line(ON_MS + 5.0 * s, dt) else { return };
            let still = l.slope.abs() < ON_SLOPE && l.off < 0.3 && (l.sure >= SURE || self.new >= 15.0 + 10.0 * s);
            // a slide that slows down is about to arrive: a little further on
            let was = self.n >= 9 && { let q = &self.past[self.n - 9..self.n]; (q[4].0 - q[0].0) / (l.slope + 1e-6) > 1.3 * 4.0 * dt / 1000.0 };
            let to = if was { m + l.slope * ON_AHEAD } else { m };
            if still || self.new >= 130.0 { let k = self.past[..self.n].iter().rev().take(8).map(|x| x.2).fold(0.0, f32::max); self.begin(to, k, ev); }
            return;
        }
        // a new attack inside a note: the voice dips (a consonant) and comes back
        self.pk = rms.max(self.pk * 0.5f32.powf(dt / 300.0));
        let least = 25.0 + 65.0 * s;
        if rms < (0.55 - 0.1 * s) * self.pk { self.dip = Some(self.dip.map_or(rms, |d| d.min(rms))); }
        else if self.dip.is_some_and(|d| rms > 1.7 * d) && rms > 0.62 * self.pk && self.since >= least * 0.6 { self.dip = None; self.re = true; self.n = 1; self.past[0] = (m, r.conf, rms); self.new = dt; return; }
        else if rms > 0.7 * self.pk { self.dip = None; }
        // another note: the voice is well past the middle between the two, and has come to rest there
        let far = |x: f32| (x - self.sung as f32).abs() >= 0.65 + 0.25 * s;
        if far(m) { self.away += dt; } else { self.away = 0.0; }
        if self.away < STAY || self.since < least { return; }
        let Some(l) = self.line(STAY + 8.0 * s, dt) else { return };
        if l.slope.abs() < SLOPE && l.off < 0.35 && far(l.mean) && (l.sure >= SURE - 0.02 || self.away >= 2.0 * STAY) { if snap(m, &self.al) != self.sung { self.begin(m, rms, ev); } return; }
        // a wide vibrato around another note is never at rest: its middle counts
        if self.away >= 150.0 && let Some(l) = self.line(150.0, dt) && l.slope.abs() < 6.0 && far(l.mean) && snap(l.mean, &self.al) != self.sung { self.begin(l.mean, rms, ev); }
    }
}
/// How long the pitch is watched before a note starts, and before it changes (ms); how fast it may still move then (half
/// tones a second); and how far ahead of a slowing slide its end is guessed (seconds).
const ON_MS: f32 = 10.0;
const STAY: f32 = 16.0;
const ON_SLOPE: f32 = 12.0;
const SLOPE: f32 = 10.0;
/// How long a take is listened to, in ms.
pub const LOOK: u32 = 20;
const ON_AHEAD: f32 = 0.03;

// ---- the listener ----
/// What the window decides.
#[derive(Clone)]
pub struct Setup {
    pub model: Model, pub drums: bool, pub pitch: bool, pub both: bool, pub training: bool, /** use the note check */ pub ai: bool,
    /// 0 to 1: how soft a hit still counts, how quiet a note, how much wobble is ignored.
    pub sens: f32, pub gate: f32, pub steady: f32, pub octave: i32, pub allowed: Allowed, pub chord: Chord,
    /// The scale chords are built from.
    pub tones: Allowed,
    /// The channels, by their key in the plan: one for each sound, and the melody's.
    pub pads: [Option<(u64, i32)>; MAX], pub melody: Option<u64>,
}
#[derive(Clone, Copy, Debug)]
pub enum News {
    /// A take while training.
    Take(Take),
    Hit { hit: Hit, vel: f32, beat: f64 },
    On { pitch: i32, vel: f32, beat: f64 }, Off { pitch: i32, beat: f64 },
    /// What is heard now, for the picture: the note (when clear) and how loud.
    Heard { m: Option<f32>, note: Option<i32>, rms: f32 },
    /// The loudest moment of the last 30 ms with what a mouth sound has to pass, and the same for singing.
    Level { hit: [f32; 2], sung: [f32; 2] },
    /// The delay test is over: how long after each click a clap came in, in seconds.
    Round([Option<f32>; CLICKS]),
}
/// The delay test: so many clicks, the first after a second, so far apart.
pub const CLICKS: usize = 8;
pub const APART: f32 = 0.6;
/// What to play, at which sample of the block.
#[derive(Clone, Copy, Debug)]
pub enum Do { Pad(u8, f32), On(i32, f32), Off(i32) }

struct Spec { n: usize, fft: Arc<dyn RealToComplex<f32>>, win: Vec<f32>, mel: Vec<(usize, Vec<f32>)> }
const RING: usize = 16384;
struct Pend { o: usize, stage: usize }
pub struct Listener {
    pub set: Box<Setup>, sr: f32, ring: Vec<f32>, total: usize,
    fast: f32, slow: f32, noise: f32, armed: bool, peak: f32, last: Option<usize>, pend: Option<Pend>, rel: f32, att: f32, up: f32, down: f32,
    specs: [Spec; 2], dct: Vec<[f32; 24]>, time: Vec<f32>, freq: Vec<Complex32>, scratch: Vec<Complex32>, pw: Vec<f32>, back: Vec<f32>, xs: Vec<f32>,
    pub trk: Tracker, lp: Biquad, dec: usize, dc: usize, dsr: f32, dring: Vec<f32>, dn: usize, hop: usize, since: usize, tmax: usize, w: usize, d: Vec<f32>, frame: Vec<f32>, pnoise: f32, tau: f32, shown: u32, playing: ([i32; 4], usize),
    /// Loudest and what has to be passed, for the mouth and for the voice; samples since they were told.
    bar: [[f32; 2]; 2], told: usize,
    /// The note check, the piece being collected for it, and how many samples it was sent.
    pub check: Option<Check>, piece: ([f32; PIECE], usize), sent: u64,
}

impl Listener {
    pub fn new(sr: f32, set: Setup) -> Listener {
        let mut pl = RealFftPlanner::new();
        let hz2m = |f: f32| 2595.0 * (1.0 + f / 700.0).log10();
        let m2hz = |m: f32| 700.0 * (10f32.powf(m / 2595.0) - 1.0);
        let mut spec = |n: usize| {
            let (lo, hi) = (hz2m(40.0), hz2m(16000f32.min(sr / 2.0 - 100.0)));
            let pts: Vec<f32> = (0..26).map(|i| m2hz(lo + (hi - lo) * i as f32 / 25.0)).collect();
            let mel = (0..24).map(|m| {
                let (a, c, b) = (pts[m], pts[m + 1], pts[m + 2]);
                let w: Vec<(usize, f32)> = (1..n / 2).filter_map(|k| { let f = k as f32 * sr / n as f32; (f > a && f < b).then(|| (k, if f <= c { (f - a) / (c - a) } else { (b - f) / (b - c) })) }).collect();
                // a band narrower than one bin takes the nearest
                if w.is_empty() { (((c * n as f32 / sr).round() as usize).clamp(1, n / 2 - 1), vec![1.0]) } else { (w[0].0, w.iter().map(|x| x.1).collect()) }
            }).collect();
            Spec { n, fft: pl.plan_fft_forward(n), win: (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (n - 1) as f32).cos()).collect(), mel }
        };
        let specs = [spec(512), spec(1024)];
        let dec = ((sr / 16000.0).round() as usize).max(1);
        let dsr = sr / dec as f32;
        let tmax = (dsr / 65.0).round() as usize;
        let w = (dsr * 0.018).round() as usize;
        Listener {
            set: Box::new(set), sr, ring: vec![0.0; RING], total: 0,
            fast: 0.0, slow: 0.0, noise: 0.002, armed: true, peak: 0.0, last: None, pend: None, rel: (-1.0 / (0.004 * sr)).exp(), att: 1.0 - (-1.0 / (0.02 * sr)).exp(), up: 1.0 - (-1.0 / (1.5 * sr)).exp(), down: 1.0 - (-1.0 / (0.15 * sr)).exp(),
            scratch: vec![Complex32::default(); specs.iter().map(|s| s.fft.get_scratch_len()).max().unwrap_or(0)], specs,
            dct: (1..=12).map(|k| std::array::from_fn(|i| (std::f32::consts::PI * k as f32 * (i as f32 + 0.5) / 24.0).cos() * (2f32 / 24.0).sqrt())).collect(),
            time: vec![0.0; 1024], freq: vec![Complex32::default(); 513], pw: vec![0.0; 512], back: vec![0.0; 512], xs: vec![0.0; 256],
            trk: Tracker::new(), lp: Biquad::with(Coef::new(Shape::Low, (0.45 * dsr).min(4000.0), -3.01, 0.0, sr)), dec, dc: 0, dsr, dring: vec![0.0; 2048], dn: 0, hop: (dsr * 0.0025).round() as usize, since: 0, tmax, w,
            d: vec![1.0; tmax + 2], frame: vec![0.0; w + tmax + 2], pnoise: 0.001, tau: 0.0, shown: 0, playing: ([0; 4], 0), bar: [[0.0; 2]; 2], told: 0, check: None, piece: ([0.0; PIECE], 0), sent: 0,
        }
    }
    /// Samples a second of what the note check is sent.
    pub fn slow_rate(&self) -> f32 { self.dsr }
    /// The melody's notes that sound now.
    pub fn sounding(&self) -> &[i32] { &self.playing.0[..self.playing.1] }
    /// New settings in; the old ones come back, to be thrown away elsewhere.
    pub fn change(&mut self, s: Box<Setup>) -> Box<Setup> { let (a, b) = (s.steady, s.octave); (self.trk.steady, self.trk.octave, self.trk.al) = (a, b, s.allowed); std::mem::replace(&mut self.set, s) }

    fn spectrum(&mut self, start: usize, k: usize, back: bool) {
        let s = &self.specs[k];
        for i in 0..s.n { self.time[i] = self.ring[start.wrapping_add(i) % RING] * s.win[i]; }
        let _ = s.fft.process_with_scratch(&mut self.time[..s.n], &mut self.freq[..s.n / 2 + 1], &mut self.scratch);
        let out = if back { &mut self.back } else { &mut self.pw };
        for (o, c) in out.iter_mut().zip(&self.freq[..s.n / 2]) { *o = c.norm_sqr(); }
    }
    /// What the hit sounds like in the `after` samples from its start `o`, minus the sound of the room just before it.
    fn features(&mut self, o: usize, after: usize) -> Feat {
        let sr = self.sr;
        let k = usize::from(after as f32 >= 0.01 * sr);
        let n = self.specs[k].n;
        // offset by whole rings so that nothing goes below zero
        let o = o + RING * 4;
        self.spectrum(o + after - n, k, false);
        self.spectrum(o - n - 32, k, true);
        let mut f = Feat::default();
        let (mut tot, mut ls, mut cnt, mut lm, mut lsum, mut ln) = (0f32, 0f32, 0, 0f32, 0f32, 0);
        for i in 1..n / 2 {
            let (v, hz) = ((self.pw[i] - self.back[i]).max(0.0), i as f32 * sr / n as f32);
            self.pw[i] = v; tot += v; f.cen += v * hz;
            if hz >= 200.0 { ls += (v + 1e-12).ln(); cnt += 1; }
            if (50.0..=500.0).contains(&hz) { lm = lm.max(v); lsum += v; ln += 1; }
            if let Some(b) = (0..NB).find(|b| hz < EDGES[b + 1]) { f.bands[b] += v; }
        }
        let tot = tot.max(1e-12);
        f.cen /= tot;
        for b in &mut f.bands { *b /= tot; }
        let mut acc = 0.0;
        for i in 1..n / 2 { acc += self.pw[i]; if acc >= 0.85 * tot { f.roll = i as f32 * sr / n as f32; break; } }
        let mut lg = [0f32; 24];
        for (l, (a, w)) in lg.iter_mut().zip(&self.specs[k].mel) { let e: f32 = w.iter().zip(&self.pw[*a..]).map(|(w, p)| w * p).sum(); *l = 10.0 * (e / tot + 1e-5).log10(); }
        for (m, row) in f.mfcc.iter_mut().zip(&self.dct) { *m = row.iter().zip(&lg).map(|(a, b)| a * b).sum(); }
        let (mut z, mut prev, mut at, mut y, mut l1, mut l2) = (0, 0f32, 0, 0f32, 0f32, 0f32);
        let a = 1.0 - (-std::f32::consts::TAU * 250.0 / sr).exp();
        for i in 0..after {
            let v = self.ring[(o + i) % RING];
            if v.abs() > f.peak { f.peak = v.abs(); at = i; }
            if i > 0 && (v >= 0.0) != (prev >= 0.0) { z += 1; }
            prev = v;
            f.env[(i * 3 / after).min(2)] += v * v;
            y += (v - y) * a;
            if i < after / 2 { l1 += y * y; } else { l2 += y * y; }
        }
        let et = f.env.iter().sum::<f32>().max(1e-12);
        for e in &mut f.env { *e /= et; }
        f.low_decay = (((l2 + 1e-10) / (l1 + 1e-10)).log10() / 2.0).clamp(-2.0, 1.0);
        f.zcr = z as f32 / after as f32; f.rise = at as f32 / after as f32;
        // how tonal: the strongest repeat of the waveform, at about 8 kHz
        let dd = ((sr / 8000.0).round() as usize).max(1);
        let m = (after / dd).min(self.xs.len());
        for i in 0..m { self.xs[i] = (0..dd).map(|j| self.ring[(o + i * dd + j) % RING]).sum::<f32>() / dd as f32; }
        for lag in ((sr / dd as f32 / 700.0).round() as usize).max(2)..=m / 2 {
            let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
            for i in 0..m - lag { let (a, b) = (self.xs[i], self.xs[i + lag]); xy += a * b; xx += a * a; yy += b * b; }
            f.period = f.period.max(xy / (xx * yy + 1e-12).sqrt());
        }
        if cnt > 0 { f.flat = ((ls / cnt as f32).exp() / (tot / (n / 2) as f32 + 1e-12)).min(1.0); }
        if ln > 0 && lsum > 0.05 * tot { f.peaky = ((lm / (lsum / ln as f32) + 1e-9).log10() / 1.2).clamp(0.0, 1.0); }
        f
    }

    /// Hears one block. `act` plays, `news` tells the window.
    pub fn hear(&mut self, x: &[f32], beat: f64, act: &mut dyn FnMut(usize, Do), news: &mut dyn FnMut(News)) {
        if self.set.drums || self.set.training { self.beat(x, beat, act, news); }
        if self.set.pitch && !self.set.training { self.pitch(x, beat, act, news); } else { self.quiet(act); }
        self.total += x.len();
        self.told += x.len();
        if self.told as f32 > self.sr * 0.03 { self.told = 0; news(News::Level { hit: std::mem::take(&mut self.bar[0]), sung: std::mem::take(&mut self.bar[1]) }); }
    }
    fn quiet(&mut self, act: &mut dyn FnMut(usize, Do)) { self.trk.note = None; for p in &self.playing.0[..std::mem::take(&mut self.playing.1)] { act(0, Do::Off(*p)); } }

    fn beat(&mut self, x: &[f32], beat: f64, act: &mut dyn FnMut(usize, Do), news: &mut dyn FnMut(News)) {
        let sr = self.sr;
        let (s, train, pitch, both) = (self.set.sens, self.set.training, self.set.pitch, self.set.both);
        let (ratio, refr) = (3.2 - 1.6 * s, (0.06 * sr) as usize);
        let mut floor = (0.2 * 0.05f32.powf(s)).max(self.noise * (6.0 - 3.0 * s));
        if !train { floor = floor.max(self.set.model.min_peak * (1.5 - 1.2 * s)); }
        let len = |ms: u32| (ms as f32 / 1000.0 * sr).round() as usize;
        let after = len(if train { LOOK } else { self.set.model.ms.max(6) });
        for (i, &v) in x.iter().enumerate() {
            let n = self.total + i;
            self.ring[n % RING] = v;
            self.fast = v.abs().max(self.fast * self.rel);
            self.slow += (self.fast - self.slow) * self.att;
            self.bar[0] = [self.bar[0][0].max(self.fast), floor];
            let since = self.last.map_or(usize::MAX, |l| n - l);
            if self.armed && self.pend.is_none() && since > (0.3 * sr) as usize { self.noise += (self.fast - self.noise) * if self.fast < self.noise { self.down } else { self.up }; }
            if !self.armed { self.peak = self.peak.max(self.fast); if self.fast < 0.55 * self.peak || since > (0.6 * sr) as usize { self.armed = true; } }
            if self.armed && self.pend.is_none() && n > (0.08 * sr) as usize && since > refr && self.fast > floor && self.fast > ratio * (self.slow + 1e-4) {
                (self.armed, self.last, self.peak, self.pend) = (false, Some(n), self.fast, Some(Pend { o: n, stage: 0 }));
            }
            let Some(p) = &mut self.pend else { continue };
            let (o, age) = (p.o, n - p.o);
            if train {
                if age < after { continue; }
                self.pend = None;
                let t = Take { f20: self.features(o, after), f12: self.features(o, len(12)), f6: self.features(o, len(6)) };
                news(News::Take(t));
                continue;
            }
            // a clear sound is often certain after a few ms: play it then, and leave the longer look for sounds that start alike
            let mut done = None;
            if let Some(ms) = self.set.model.early.get(p.stage).map(|e| e.ms) && age >= len(ms) {
                let k = p.stage;
                p.stage += 1;
                let f = self.features(o, len(ms));
                done = self.set.model.early[k].early(&f, pitch, both).map(|h| (h, f));
            }
            if done.is_none() && age >= after { let f = self.features(o, after); done = Some((self.set.model.decide(&f, pitch, both), f)); }
            let Some((h, f)) = done else { continue };
            self.pend = None;
            if h.to[0].is_some() && pitch { self.trk.hold_off(70.0); }
            for t in h.to.iter().flatten() { act(i, Do::Pad(*t, f.velocity())); }
            news(News::Hit { hit: h, vel: f.velocity(), beat });
        }
    }

    fn pitch(&mut self, x: &[f32], beat: f64, act: &mut dyn FnMut(usize, Do), news: &mut dyn FnMut(News)) {
        for (i, v) in x.iter().enumerate() {
            let y = self.lp.tick(0, *v);
            self.dc += 1;
            if self.dc < self.dec { continue; }
            self.dc = 0;
            self.dring[self.dn % 2048] = y;
            self.dn += 1; self.since += 1;
            if let Some(c) = self.check.as_mut().filter(|_| self.set.ai) {
                self.piece.0[self.piece.1] = y; self.piece.1 += 1;
                if self.piece.1 == PIECE { self.piece.1 = 0; if c.to.push(self.piece.0).is_ok() { self.sent += PIECE as u64; } }
                while let Ok(h) = c.from.pop() { self.trk.ai = (h.sure >= 0.55 && h.m > 30.0 && h.m < 100.0).then(|| (h.m, self.sent.saturating_sub(h.at) as f32 / self.dsr * 1000.0)); }
            }
            if self.since < self.hop || self.dn < self.w + self.tmax { continue; }
            self.since = 0;
            let r = self.yin();
            let mut ev = [None; 4];
            let mut n = 0;
            self.trk.feed(r, &mut |e| if n < 4 { ev[n] = Some(e); n += 1; });
            for e in ev.into_iter().flatten() {
                match e {
                    Ev::Off(p) => { for q in &self.playing.0[..std::mem::take(&mut self.playing.1)] { act(i, Do::Off(*q)); } news(News::Off { pitch: p, beat }); }
                    Ev::On(p, vel) => { self.playing = chord(p, &self.set.tones, self.set.chord); for q in &self.playing.0[..self.playing.1] { act(i, Do::On(*q, vel)); } news(News::On { pitch: p, vel, beat }); }
                }
            }
            self.shown += 1;
            if self.shown >= 4 { self.shown = 0; news(News::Heard { m: self.trk.raw.filter(|_| r.f > 0.0 && r.conf > 0.6), note: self.trk.note, rms: r.rms }); }
        }
    }
    /// The pitch now (YIN, de Cheveigné and Kawahara 2002), over about two periods of the last note heard.
    fn yin(&mut self) -> Reading {
        let (t, dt) = (self.tmax, self.hop as f32 / self.dsr * 1000.0);
        let w = if self.tau > 0.0 { ((self.tau * 2.0).round() as usize).clamp((self.dsr * 0.006) as usize, self.w) } else { (self.dsr * 0.012) as usize };
        let start = self.dn - (w + t);
        for i in 0..w + t { self.frame[i] = self.dring[(start + i) % 2048]; }
        let now = &self.frame[t..w + t];
        let rms = (now.iter().map(|x| x * x).sum::<f32>() / w as f32).sqrt();
        // a fixed level from the slider, and always clearly above the room's own noise
        let gate = (0.03 * 0.06f32.powf(self.set.gate)).max(self.pnoise * (5.0 - 2.5 * self.set.gate));
        self.bar[1] = [self.bar[1][0].max(rms), gate];
        if rms < gate { self.pnoise += (rms - self.pnoise) * if rms < self.pnoise { 0.1 } else { 0.002 }; self.tau = 0.0; return Reading { f: 0.0, conf: 0.0, rms, dt }; }
        let mut run = 0.0;
        let d = &mut self.d;
        d[0] = 1.0;
        for tau in 1..=t {
            let sum: f32 = now.iter().zip(&self.frame[t - tau..]).map(|(a, b)| (a - b) * (a - b)).sum();
            run += sum;
            d[tau] = if run > 0.0 { sum * tau as f32 / run } else { 1.0 };
        }
        let (mut best, mut bv, mut tau) = (0, 1.0, (self.dsr / 1100.0).round() as usize);
        while tau < t {
            if d[tau] < 0.12 { while tau + 1 < t && d[tau + 1] < d[tau] { tau += 1; } best = tau; bv = d[tau]; break; }
            if d[tau] < bv { bv = d[tau]; best = tau; }
            tau += 1;
        }
        if best < 1 || bv > 0.3 { self.tau = 0.0; return Reading { f: 0.0, conf: 1.0 - bv, rms, dt }; }
        // an octave too high: a strong second harmonic can dip almost as low at half the period
        if best * 2 + 1 < t && bv > 0.03 {
            let b2 = [best * 2, best * 2 - 1, best * 2 + 1].into_iter().min_by(|a, b| d[*a].total_cmp(&d[*b])).unwrap_or(best * 2);
            if d[b2] < bv * 0.6 { best = b2; bv = d[b2]; }
        }
        let (a, b, c) = (d[best - 1], d[best], d[best + 1]);
        let den = a - 2.0 * b + c;
        self.tau = best as f32 + if den.abs() > 1e-12 { 0.5 * (a - c) / den } else { 0.0 };
        Reading { f: self.dsr / self.tau, conf: 1.0 - bv, rms, dt }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The fast reader hears the voice an octave too high; the note check, a little later, puts it right.
    #[test]
    fn the_note_check_settles_the_octave() {
        let play = |tell: Option<usize>| {
            let (mut t, mut got) = (Tracker::new(), vec![]);
            for i in 0..80 {
                if let Some(k) = tell && i >= k && (i - k) % 6 == 0 { t.ai = Some((57.02, 35.0)); }
                t.feed(Reading { f: 440.0, conf: 0.95, rms: 0.1, dt: 2.5 }, &mut |e| got.push(e));
            }
            got.into_iter().filter_map(|e| if let Ev::On(p, _) = e { Some(p) } else { None }).collect::<Vec<_>>()
        };
        assert_eq!(play(None), [69]);
        assert_eq!(play(Some(0)), [57]);
        assert_eq!(play(Some(17)), [69, 57]);
    }
}

//! Listening to a mix as an engineer would: how loud each part is, where voice and music get in each other's way,
//! what to do about it, and the last step that makes a song as loud and full as the ones it will be played among.
use crate::defs::{effect, resolve};
use crate::dsp::{Biquad, Coef, Shape};
use crate::engine::{Engine, once};
use crate::model::{Fx, Params, Song};
use crate::plan::Planner;
use crate::sample::Bank;
use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

fn db(x: f64) -> f64 { 10.0 * (x + 1e-12).log10() }

// ---- loudness, as ITU-R BS.1770 defines it ----
#[derive(Clone, Copy)]
struct Sec { b: [f64; 3], a: [f64; 2], z: [[f64; 2]; 2] }
impl Sec {
    fn tick(&mut self, c: usize, x: f64) -> f64 { let z = &mut self.z[c]; let y = self.b[0] * x + z[0]; z[0] = self.b[1] * x - self.a[0] * y + z[1]; z[1] = self.b[2] * x - self.a[1] * y; y }
}
/// How the ear weighs sound: a shelf for the head, then less of the lowest notes.
fn weigh(sr: f64) -> [Sec; 2] {
    let k = (std::f64::consts::PI * 1_681.974_450_955_533 / sr).tan();
    let (q, vh) = (0.707_175_236_955_419_6, 10f64.powf(3.999_843_853_973_347 / 20.0));
    let vb = vh.powf(0.499_666_774_154_541_6);
    let n = 1.0 + k / q + k * k;
    let shelf = Sec { b: [(vh + vb * k / q + k * k) / n, 2.0 * (k * k - vh) / n, (vh - vb * k / q + k * k) / n], a: [2.0 * (k * k - 1.0) / n, (1.0 - k / q + k * k) / n], z: [[0.0; 2]; 2] };
    let k = (std::f64::consts::PI * 38.135_470_876_024_44 / sr).tan();
    let q = 0.500_327_037_323_877_3;
    let n = 1.0 + k / q + k * k;
    [shelf, Sec { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / n, (1.0 - k / q + k * k) / n], z: [[0.0; 2]; 2] }]
}
struct Loud { f: [Sec; 2], sum: f64, n: usize, step: usize, /** energy of each tenth of a second */ tenths: Vec<f64> }
impl Loud {
    fn new(sr: f32) -> Loud { Loud { f: weigh(f64::from(sr)), sum: 0.0, n: 0, step: (sr / 10.0) as usize, tenths: vec![] } }
    fn push(&mut self, l: &[f32], r: &[f32]) {
        for (a, b) in l.iter().zip(r) {
            for (c, x) in [*a, *b].into_iter().enumerate() { let y = self.f[0].tick(c, f64::from(x)); let y = self.f[1].tick(c, y); self.sum += y * y; }
            self.n += 1;
            if self.n == self.step { self.tenths.push(self.sum / self.n as f64); (self.sum, self.n) = (0.0, 0); }
        }
    }
    fn lufs(&self) -> f64 {
        let blocks: Vec<f64> = self.tenths.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
        let over = |t: f64| { let v: Vec<f64> = blocks.iter().copied().filter(|e| -0.691 + 10.0 * e.max(1e-30).log10() > t).collect(); if v.is_empty() { None } else { Some(-0.691 + 10.0 * (v.iter().sum::<f64>() / v.len() as f64).log10()) } };
        over(-70.0).and_then(|t| over(t - 10.0)).unwrap_or(-70.0)
    }
}
pub fn lufs(l: &[f32], r: &[f32], sr: f32) -> f64 { let mut m = Loud::new(sr); m.push(l, r); m.lufs() }

// ---- one mixer track, listened to while it is rendered ----
const FFT: usize = 4096;
const HOP: usize = 2048;
const BANDS: [(f32, f32); 8] = [(20.0, 90.0), (90.0, 300.0), (200.0, 500.0), (800.0, 1600.0), (1600.0, 3500.0), (3500.0, 6000.0), (20.0, 120.0), (120.0, 2000.0)];
struct Ear { loud: Loud, peak: f32, buf: Vec<f32>, fft: Arc<dyn RealToComplex<f32>>, win: Arc<Vec<f32>>, sr: f32, /** level above the rumble (90 Hz) and band energies, 2048 samples apart */ frames: Vec<(f64, [f64; 8])> }
impl Ear {
    fn new(sr: f32, fft: &Arc<dyn RealToComplex<f32>>, win: &Arc<Vec<f32>>) -> Ear { Ear { loud: Loud::new(sr), peak: 0.0, buf: vec![], fft: fft.clone(), win: win.clone(), sr, frames: vec![] } }
    fn push(&mut self, l: &[f32], r: &[f32]) {
        self.loud.push(l, r);
        for (a, b) in l.iter().zip(r) { self.peak = self.peak.max(a.abs()).max(b.abs()); self.buf.push((a + b) * 0.5); }
        while self.buf.len() >= FFT {
            let e = self.buf[..HOP].iter().map(|x| f64::from(x * x)).sum::<f64>() / HOP as f64;
            let (mut bands, mut level) = ([0f64; 8], 0f64);
            if e > 1e-12 {
                let mut x: Vec<f32> = self.buf[..FFT].iter().zip(self.win.iter()).map(|(a, w)| a * w).collect();
                let mut y = self.fft.make_output_vec();
                if self.fft.process(&mut x, &mut y).is_ok() { for (b, (lo, hi)) in bands.iter_mut().zip(BANDS) { let k = |f: f32| (f * FFT as f32 / self.sr).ceil() as usize; *b = y[k(lo)..k(hi).min(y.len())].iter().map(|c| f64::from(c.norm_sqr())).sum(); }
                    // 3/8: what the window leaves of the energy
                    level = y[(90.0 * FFT as f32 / self.sr) as usize..].iter().map(|c| f64::from(c.norm_sqr())).sum::<f64>() * 2.0 / (FFT as f64 * FFT as f64 * 0.375); }
            }
            self.frames.push((db(level), bands));
            self.buf.drain(..HOP);
        }
    }
    /// The energy of a band over the frames that count.
    fn band(&self, k: usize, on: &dyn Fn(usize) -> bool) -> f64 { let v: Vec<f64> = self.frames.iter().enumerate().filter(|f| on(f.0)).map(|f| f.1.1[k]).collect(); db(v.iter().sum::<f64>() / v.len().max(1) as f64) }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Act { Add { track: usize, kind: String, params: Params }, Gain { track: usize, db: f32 } }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Advice { pub id: String, pub title: String, pub why: String, pub acts: Vec<Act> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report { pub lufs: f64, pub peak_db: f64, /** track, name, loudness, peak, is it a voice */ pub tracks: Vec<(usize, String, f64, f64, bool)>, pub advice: Vec<Advice> }

const VOICE: [&str; 9] = ["vocal", "vox", "voice", "sing", "rap", "mic", "recording", "صوت", "غناء"];
fn is_voice(d: &Song, i: usize) -> bool {
    let n = d.mixer[i].name.to_lowercase();
    // whole words: "rap" is not in "trap"
    VOICE.iter().any(|w| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w || (w.len() > 3 && x.starts_with(w))))
}

/// Renders the song and says what could be better. `progress` as in `engine::render`.
pub fn analyze(d: &Song, bank: &Bank, plugs: Option<Arc<dyn crate::plug::Plugs>>, sr: f32, mut progress: impl FnMut(f32) -> bool) -> Option<Report> {
    let mut planner = Planner::new(sr);
    planner.plugs = plugs;
    let plan = planner.plan_wait(d, bank);
    let total = (plan.loop_len * 60.0 / plan.bpm * f64::from(sr)) as usize;
    let used: Vec<usize> = (1..d.mixer.len()).filter(|i| d.channels.iter().any(|c| c.insert == Some(*i)) || d.mixer.iter().any(|m| m.route == Some(*i))).collect();
    let to = |i: usize| d.mixer[i].route.unwrap_or(0).min(d.mixer.len() - 1);
    let voices: Vec<usize> = used.iter().copied().filter(|i| is_voice(d, *i)).collect();
    // the whole voice and the whole music: what goes to the master, each part counted once
    let sum_v: Vec<usize> = voices.iter().copied().filter(|i| !voices.contains(&to(*i))).collect();
    let sum_m: Vec<usize> = used.iter().copied().filter(|i| !voices.contains(i) && to(*i) == 0 && !voices.iter().any(|v| to(*v) == *i)).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
    let win = Arc::new((0..FFT).map(|i| 0.5 - 0.5 * (i as f32 / FFT as f32 * std::f32::consts::TAU).cos()).collect::<Vec<f32>>());
    let ear = || Ear::new(sr, &fft, &win);
    let mut ears: Vec<Ear> = used.iter().map(|_| ear()).collect();
    let (mut all, mut v, mut m) = (ear(), ear(), ear());
    let mut e: Engine = once(sr, plan);
    let mut at = 0;
    while at < total {
        e.block();
        at += crate::voice::BLOCK;
        let sum = |of: &[usize]| { let (mut l, mut r) = ([0f32; crate::voice::BLOCK], [0f32; crate::voice::BLOCK]); for i in of { let (a, b) = e.track(*i); for j in 0..l.len() { l[j] += a[j]; r[j] += b[j]; } } (l, r) };
        for (k, i) in used.iter().enumerate() { let (l, r) = e.track(*i); ears[k].push(l, r); }
        if !voices.is_empty() { let x = sum(&sum_v); v.push(&x.0, &x.1); let x = sum(&sum_m); m.push(&x.0, &x.1); }
        let (l, r) = e.track(0);
        all.push(l, r);
        if at % (crate::voice::BLOCK * 512) == 0 && !progress(at as f32 / total.max(1) as f32) { return None; }
    }
    let heard: Vec<(usize, &Ear)> = used.iter().copied().zip(&ears).filter(|(_, e)| e.peak > 1e-4).collect();
    let pk = |e: &Ear| 20.0 * f64::from(e.peak.max(1e-6)).log10();
    let round = |x: f64| (x * 10.0).round() / 10.0;
    let mut rep = Report { lufs: round(all.loud.lufs()), peak_db: round(pk(&all)), tracks: heard.iter().map(|(i, e)| (*i, d.mixer[*i].name.clone(), round(e.loud.lufs()), round(pk(e)), voices.contains(i))).collect(), advice: vec![] };
    if heard.is_empty() { return Some(rep); }
    let has = |i: usize, k: &str| d.mixer[i].fx.iter().any(|f| f.kind == k && f.enabled);
    let name = |i: usize| d.mixer[i].name.as_str();
    let mut say = |id: String, title: String, why: String, acts: Vec<Act>| rep.advice.push(Advice { id, title, why, acts });
    let add = |i: usize, k: &str, p: Value| Act::Add { track: i, kind: k.into(), params: p.as_object().cloned().unwrap_or_default() };
    let hv: Vec<_> = heard.iter().filter(|(i, _)| voices.contains(i)).collect();
    let hm: Vec<_> = heard.iter().filter(|(i, _)| !voices.contains(i)).collect();
    let by = |a: &&&(usize, &Ear), b: &&&(usize, &Ear)| a.1.loud.lufs().total_cmp(&b.1.loud.lufs());
    if let (Some((vi, ve)), Some((mi, _))) = (hv.iter().max_by(by), hm.iter().max_by(by)) {
        let (vi, mi) = (*vi, *mi);
        // only while the voice sounds
        let top = v.frames.iter().map(|f| f.0).fold(-120.0, f64::max);
        let on = |k: usize| v.frames.get(k).is_some_and(|f| f.0 > top - 35.0);
        if !has(vi, "eq") && ve.band(0, &on) > ve.band(1, &on) - 12.0 { say("lowcut_voice".into(), format!("Low cut on {} at 90 Hz", name(vi)), "There is rumble and room noise under the voice.".into(), vec![add(vi, "eq", json!({"hp": 90}))]); }
        let mut lev: Vec<f64> = ve.frames.iter().enumerate().filter(|f| on(f.0)).map(|f| f.1.0).collect();
        lev.sort_by(f64::total_cmp);
        let pct = |p: f64| lev[((lev.len() - 1) as f64 * p) as usize];
        if lev.len() > 10 && !has(vi, "comp") && pct(0.95) - pct(0.15) > 10.0 {
            say("comp_voice".into(), format!("Compress {} 4:1", name(vi)), format!("Loud and quiet words are {:.0} dB apart. The voice will sit more steadily.", pct(0.95) - pct(0.15)), vec![add(vi, "comp", json!({"threshold": round(pct(0.6)).clamp(-60.0, 0.0), "ratio": 4, "attack": 0.005, "release": 0.12, "makeup": 2}))]);
        }
        let (lv, lm) = (v.loud.lufs(), m.loud.lufs());
        if lv > -69.0 && lm > -69.0 {
            if lv < lm - 1.0 { let up = round((lm - lv + 1.5).min(9.0)); say("voice_level".into(), format!("Raise {} by {up} dB", name(vi)), format!("The voice is {:.1} dB quieter than the music.", lm - lv), vec![Act::Gain { track: vi, db: up as f32 }]); }
            let (_, hz) = [(2, 320), (3, 1100), (4, 2500), (5, 4500)].into_iter().map(|(b, hz)| (v.band(b, &on).min(m.band(b, &on)), hz)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 1100));
            if !has(mi, "eq") { say(format!("carve_{mi}"), format!("Lower {hz} Hz on {} by 3 dB", name(mi)), "That is where the voice and the music compete most.".into(), vec![add(mi, "eq", json!({"mid_freq": hz, "mid_gain": -3, "mid_q": 1.2}))]); }
            if (lv - lm).abs() < 4.0 && !has(mi, "ducker") { say(format!("duck_{mi}"), format!("Duck {} under the voice", name(mi)), "Words get buried when both play at full level.".into(), vec![add(mi, "ducker", json!({"source": vi, "amount": 3, "attack": 0.01, "release": 0.3}))]); }
        }
        if !has(vi, "reverb") { say("verb_voice".into(), format!("A light reverb on {}", name(vi)), "A dry voice sounds pasted on top of the music.".into(), vec![add(vi, "reverb", json!({"decay": 1.6, "mix": 0.14}))]); }
    } else {
        let mut by: Vec<(f64, usize)> = heard.iter().map(|(i, e)| (e.loud.lufs(), *i)).collect();
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        if by.len() > 1 && by[0].0 - by[1].0 > 6.0 { let i = by[0].1; say(format!("tame_{i}"), format!("Lower {} by 3 dB", name(i)), "It is much louder than everything else.".into(), vec![Act::Gain { track: i, db: -3.0 }]); }
        // a low cut on each part that has no business down there
        for (i, e) in &heard {
            let n = name(*i).to_lowercase();
            if ["kick", "808", "bass", "sub", "tom", "darbuk", "darbouk"].iter().any(|k| n.contains(k)) || has(*i, "eq") { continue; }
            let on = |k: usize| e.frames.get(k).is_some_and(|f| f.0 > -60.0);
            if e.band(6, &on) > e.band(7, &on) - 15.0 { say(format!("lowcut_{i}"), format!("Low cut on {} at 120 Hz", name(*i)), "Keeps the low end clear for the kick and the bass.".into(), vec![add(*i, "eq", json!({"hp": 120}))]); }
        }
    }
    if rep.peak_db > -1.0 { let p = rep.peak_db; let down = round((p + 3.0).clamp(3.0, 12.0)); rep.advice.push(Advice { id: "headroom".into(), title: format!("Lower the master by {down} dB"), why: format!("The mix peaks at {p} dB and may crackle."), acts: vec![Act::Gain { track: 0, db: -down as f32 }] }); }
    Some(rep)
}
pub fn apply(d: &mut Song, acts: &[Act]) {
    for a in acts {
        match a {
            Act::Add { track, kind, params } => if let Some(m) = d.mixer.get_mut(*track).filter(|m| m.fx.len() < 10) { m.fx.push(Fx { params: params.clone(), ..Fx::new(kind) }); },
            Act::Gain { track, db } => if let Some(m) = d.mixer.get_mut(*track) { m.vol_db = ((m.vol_db + db) * 10.0).round() / 10.0; },
        }
    }
}

// ---- mastering ----
pub struct Audio { pub l: Vec<f32>, pub r: Vec<f32> }
pub struct Mastered { pub before: f64, pub after: f64, pub peak_db: f64 }
/// The highest point between the samples too: four times as many, by a windowed sinc.
fn peaks4(x: &[f32]) -> Vec<f32> {
    const T: usize = 12;
    let taps: Vec<[f32; T]> = (1..4).map(|p| std::array::from_fn(|i| { let t = i as f32 - (T / 2 - 1) as f32 - p as f32 / 4.0; let s = if t.abs() < 1e-6 { 1.0 } else { (std::f32::consts::PI * t).sin() / (std::f32::consts::PI * t) }; s * (0.5 + 0.5 * (std::f32::consts::PI * t / (T / 2) as f32).cos()) })).collect();
    (0..x.len()).map(|i| {
        let mut p = x[i].abs();
        for h in &taps { let mut y = 0.0; for (k, c) in h.iter().enumerate() { let j = i as isize + k as isize - (T / 2 - 1) as isize; if j >= 0 && (j as usize) < x.len() { y += c * x[j as usize]; } } p = p.max(y.abs()); }
        p
    }).collect()
}
/// Keeps every peak under `top`: the gain goes down smoothly just before a peak and comes back after it.
fn limit(l: &mut [f32], r: &mut [f32], top: f32, sr: f32) {
    let n = l.len();
    let need: Vec<f32> = peaks4(l).iter().zip(peaks4(r)).map(|(a, b)| (top / a.max(b).max(1e-9)).min(1.0)).collect();
    let ahead = (sr * 0.004) as usize;
    let back = 1.0 - (-1.0 / (0.08 * sr)).exp();
    // the lowest gain needed within the next 4 ms, then its mean over 4 ms: at a peak all of the mean is low enough
    let mut low = vec![1f32; n];
    let mut q = std::collections::VecDeque::<usize>::new();
    for i in (0..n).rev() { while q.back().is_some_and(|j| need[*j] >= need[i]) { q.pop_back(); } q.push_back(i); while q.front().is_some_and(|j| *j > i + ahead) { q.pop_front(); } low[i] = need[q[0]]; }
    let (mut sum, mut g) = (ahead as f64, 1f32);
    let mut held = vec![1f32; n];
    for i in 0..n { g = if low[i] < g { low[i] } else { g + (low[i] - g) * back }; held[i] = g; }
    for i in 0..n {
        sum += f64::from(held[i]) - if i >= ahead { f64::from(held[i - ahead]) } else { 1.0 };
        let g = (sum / ahead as f64) as f32;
        l[i] *= g; r[i] *= g;
    }
}
/// The mean spectrum of the louder half of a song: middle and sides.
fn colour(l: &[f32], r: &[f32]) -> [Vec<f64>; 2] {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
    let win: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (i as f32 / FFT as f32 * std::f32::consts::TAU).cos()).collect();
    let hop = HOP.max(l.len() / 3000);
    let mut v: Vec<(f64, usize)> = (0..l.len().saturating_sub(FFT)).step_by(hop).map(|i| ((i..i + FFT).step_by(4).map(|k| f64::from(l[k] * l[k] + r[k] * r[k])).sum(), i)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.truncate((v.len() / 2).max(1));
    let mut out = [vec![0f64; FFT / 2 + 1], vec![0f64; FFT / 2 + 1]];
    let mut y = fft.make_output_vec();
    for (_, i) in &v { for (c, o) in out.iter_mut().enumerate() {
        let s = if c == 0 { 0.5 } else { -0.5 };
        let mut x: Vec<f32> = (0..FFT).map(|k| (l[i + k] * 0.5 + r[i + k] * s) * win[k]).collect();
        if fft.process(&mut x, &mut y).is_ok() { for (o, y) in o.iter_mut().zip(&y) { *o += f64::from(y.norm_sqr()) / v.len() as f64; } }
    } }
    out
}
/// A filter that takes one colour to another, smooth over a third of an octave and never more than 9 dB.
fn bridge(from: &[f64], to: &[f64], sr: f32) -> Vec<f32> {
    let n = from.len();
    let mean = |v: &[f64], k: usize| { let (a, b) = (((k as f64) * 0.89) as usize, (((k as f64) * 1.12).ceil() as usize + 1).min(n)); v[a..b].iter().sum::<f64>() / (b - a) as f64 };
    let hz = |k: usize| k as f32 * sr / FFT as f32;
    let mut g: Vec<f64> = (0..n).map(|k| if from.iter().sum::<f64>() < 1e-9 || to.iter().sum::<f64>() < 1e-9 { 0.0 } else { (10.0 * ((mean(to, k) + 1e-9) / (mean(from, k) + 1e-9)).log10()).clamp(-9.0, 9.0) }).collect();
    let (lo, hi) = ((0..n).find(|k| hz(*k) >= 35.0).unwrap_or(1), (0..n).rev().find(|k| hz(*k) <= 16000.0).unwrap_or(n - 1));
    for k in 0..n { if k < lo { g[k] = g[lo]; } if k > hi { g[k] = g[hi]; } }
    let mut spec: Vec<Complex<f32>> = g.iter().map(|g| Complex::new(10f64.powf(g / 20.0) as f32, 0.0)).collect();
    let mut h = vec![0f32; FFT];
    let _ = RealFftPlanner::<f32>::new().plan_fft_inverse(FFT).process(&mut spec, &mut h);
    h.rotate_right(FFT / 2);
    for (i, x) in h.iter_mut().enumerate() { *x *= (0.5 - 0.5 * (i as f32 / FFT as f32 * std::f32::consts::TAU).cos()) / FFT as f32; }
    h
}
/// Through a filter, without moving the sound in time.
fn filter(x: &[f32], h: &[f32]) -> Vec<f32> {
    let n = FFT * 4;
    let hop = n - h.len();
    let mut p = RealFftPlanner::<f32>::new();
    let (f, b) = (p.plan_fft_forward(n), p.plan_fft_inverse(n));
    let mut hs = f.make_output_vec();
    let mut t = h.to_vec(); t.resize(n, 0.0);
    let _ = f.process(&mut t, &mut hs);
    let mut out = vec![0f32; x.len() + n];
    for (i, c) in x.chunks(hop).enumerate() {
        let mut t = c.to_vec(); t.resize(n, 0.0);
        let mut s = f.make_output_vec();
        let _ = f.process(&mut t, &mut s);
        for (a, b) in s.iter_mut().zip(&hs) { *a *= *b; }
        (s[0].im, s[n / 2].im) = (0.0, 0.0);
        let _ = b.process(&mut s, &mut t);
        for (o, y) in out[i * hop..].iter_mut().zip(&t) { *o += y / n as f32; }
    }
    out.drain(..FFT / 2);
    out.truncate(x.len());
    out
}
/// Makes the finished song: cleans the lowest end, holds it together, takes on the colour of `like` if there is one,
/// and brings it to `target` LUFS with no peak over -1 dB.
pub fn master(s: &mut Audio, sr: f32, target: f64, like: Option<&crate::sample::Sample>) -> Result<Mastered, String> {
    if let Some(end) = (0..s.l.len()).rev().find(|i| s.l[*i].abs().max(s.r[*i].abs()) > 1e-4) { let n = (end + sr as usize / 2).min(s.l.len()); s.l.truncate(n); s.r.truncate(n); }
    let before = lufs(&s.l, &s.r, sr);
    if before <= -69.0 { return Err("There is nothing to hear in this song yet.".into()); }
    let mut hp = Biquad::with(Coef::new(Shape::High, 25.0, -3.01, 0.0, sr));
    for i in 0..s.l.len() { s.l[i] = hp.tick(0, s.l[i]); s.r[i] = hp.tick(1, s.r[i]); }
    if let Some(m) = like {
        let mr = m.r.as_ref().unwrap_or(&m.l);
        if m.l.len() < (m.sr * 3.0) as usize { return Err("The reference song is too short: it needs a few seconds at least.".into()); }
        let (l, r) = if (m.sr - sr).abs() < 1.0 { (m.l.clone(), mr.clone()) } else { (to_rate(&m.l, m.sr, sr), to_rate(mr, m.sr, sr)) };
        // both at one loudness first, so that only the colour differs
        let k = 10f64.powf((lufs(&l, &r, sr) - before) / 10.0);
        let (a, b) = (colour(&s.l, &s.r), colour(&l, &r));
        let h: Vec<Vec<f32>> = a.iter().zip(&b).map(|(a, b)| bridge(&a.iter().map(|x| x * k).collect::<Vec<_>>(), b, sr)).collect();
        let (mid, side): (Vec<f32>, Vec<f32>) = s.l.iter().zip(&s.r).map(|(l, r)| ((l + r) * 0.5, (l - r) * 0.5)).unzip();
        let (mid, side) = (filter(&mid, &h[0]), filter(&side, &h[1]));
        for i in 0..s.l.len() { (s.l[i], s.r[i]) = (mid[i] + side[i], mid[i] - side[i]); }
    }
    // a gentle compressor holds the parts together. It works the same for quiet and loud mixes
    let lift = 10f64.powf((-16.0 - lufs(&s.l, &s.r, sr)) / 20.0) as f32;
    for x in s.l.iter_mut().chain(s.r.iter_mut()) { *x *= lift; }
    let p = resolve(effect("comp").ok_or("comp")?, None, json!({"threshold": -18, "ratio": 1.6, "attack": 0.03, "release": 0.25, "knee": 12, "makeup": 0}).as_object().ok_or("comp")?);
    let mut c = crate::fx::make("comp", &p, sr, 120.0).ok_or("comp")?;
    crate::fx::offline(&mut *c, &mut s.l, &mut s.r, 120.0);
    // the limiter takes some loudness away: go again until it is right
    let mut gain = target - lufs(&s.l, &s.r, sr);
    let mut out = (vec![], vec![]);
    let most = gain + 15.0;
    for _ in 0..8 {
        let k = 10f64.powf(gain / 20.0) as f32;
        out = (s.l.iter().map(|x| x * k).collect::<Vec<f32>>(), s.r.iter().map(|x| x * k).collect::<Vec<f32>>());
        limit(&mut out.0, &mut out.1, 0.885, sr);
        let off = target - lufs(&out.0, &out.1, sr);
        if off.abs() < 0.15 || gain >= most { break; }
        gain = (gain + off * 1.3).min(most);
    }
    (s.l, s.r) = out;
    let pk = peaks4(&s.l).into_iter().chain(peaks4(&s.r)).fold(0f32, f32::max);
    Ok(Mastered { before, after: lufs(&s.l, &s.r, sr), peak_db: 20.0 * f64::from(pk.max(1e-6)).log10() })
}
/// Good enough to measure a song by; never heard.
fn to_rate(x: &[f32], from: f32, to: f32) -> Vec<f32> { let k = f64::from(from / to); (0..(x.len() as f64 / k) as usize).map(|i| { let p = i as f64 * k; let j = p as usize; let f = (p - j as f64) as f32; let a = x[j.min(x.len() - 1)]; a + (x[(j + 1).min(x.len() - 1)] - a) * f }).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::Rng;
    const SR: f32 = 48000.0;
    fn sine(f: f32, a: f32, secs: f32) -> Vec<f32> { (0..(secs * SR) as usize).map(|i| (i as f32 * f / SR * std::f32::consts::TAU).sin() * a).collect() }
    #[test]
    fn loudness_is_what_the_standard_says() {
        // BS.1770: a 997 Hz sine at full level in one channel is -3.01 LUFS; EBU 3341: -23 dB in both is -23 LUFS
        let x = sine(997.0, 1.0, 5.0);
        assert!((lufs(&x, &vec![0.0; x.len()], SR) + 3.01).abs() < 0.05);
        let x = sine(1000.0, 10f32.powf(-23.0 / 20.0), 20.0);
        assert!((lufs(&x, &x, SR) + 23.0).abs() < 0.1);
        // the quiet part does not count
        let mut y = x.clone(); y.extend(sine(1000.0, 0.001, 20.0));
        assert!((lufs(&y, &y, SR) + 23.0).abs() < 0.15);
        let x: Vec<f32> = (0..441000).map(|i| (i as f32 * 1000.0 / 44100.0 * std::f32::consts::TAU).sin() * 0.0708).collect();
        assert!((lufs(&x, &x, 44100.0) + 23.0).abs() < 0.1);
    }
    fn music(secs: f32) -> Vec<f32> { let mut r = Rng(7); (0..(secs * SR) as usize).map(|i| { let t = i as f32 / SR; let e = (-(t % 0.5) * 9.0).exp(); (t * 60.0 * 6.283).sin() * e * 0.6 + r.next() * 0.04 * (-(t % 0.25) * 20.0).exp() + (t * 440.0 * 6.283).sin() * 0.05 }).collect() }
    #[test]
    fn a_master_is_loud_and_never_over() {
        for target in [-14.0, -9.0] {
            let x = music(12.0);
            let mut s = Audio { r: x.iter().map(|x| x * 0.8).collect(), l: x };
            s.l.extend(vec![0.0; 96000]); s.r.extend(vec![0.0; 96000]);
            let m = master(&mut s, SR, target, None).unwrap();
            assert!((m.after - target).abs() < 0.5, "{} {}", target, m.after);
            assert!(m.peak_db <= -0.95, "{}", m.peak_db);
            assert!(s.l.len() < (12.6 * SR) as usize);
        }
        assert!(master(&mut Audio { l: vec![0.0; 48000], r: vec![0.0; 48000] }, SR, -14.0, None).is_err());
    }
    #[test]
    fn a_master_takes_the_colour_of_the_reference() {
        let mut r = Rng(3);
        let white: Vec<f32> = (0..480_000).map(|_| r.next() * 0.2).collect();
        // the reference: the same noise with less on top
        let mut f = Biquad::with(Coef::new(Shape::Low, 2000.0, -3.01, 0.0, SR));
        let dark: Vec<f32> = white.iter().map(|x| f.tick(0, *x)).collect();
        let high = |x: &[f32]| { let c = colour(x, x); let k = |hz: f32| (hz * FFT as f32 / SR) as usize; db(c[0][k(4000.0)..k(5000.0)].iter().sum::<f64>()) - db(c[0][k(400.0)..k(1400.0)].iter().sum::<f64>()) };
        let mut s = Audio { l: white.clone(), r: white.clone() };
        let like = crate::sample::Sample { l: dark.clone(), r: None, sr: SR };
        master(&mut s, SR, -14.0, Some(&like)).unwrap();
        let (a, b, c) = (high(&white), high(&s.l), high(&dark));
        assert!(b < a - 7.0 && b > c - 1.0, "{a} {b} {c}");
    }
    #[test]
    fn it_hears_a_quiet_voice() {
        let bank = Bank::new();
        let dir = std::env::temp_dir().join(format!("musico-mix-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("media")).unwrap();
        bank.set_roots(crate::sample::Roots { song: dir.clone(), data: vec![] });
        // words, loud and soft, over 50 Hz rumble
        let v: Vec<f32> = (0..384_000).map(|i| { let t = i as f32 / SR; let w = if t % 1.0 < 0.6 { if (t as i32) % 2 == 0 { 0.08 } else { 0.015 } } else { 0.0 }; (1..12).map(|h| (t * 180.0 * h as f32 * 6.283).sin() / h as f32).sum::<f32>() * w + (t * 50.0 * 6.283).sin() * 0.05 }).collect();
        crate::sample::write_wav(&dir.join("media/v.wav"), &v, None, 48000).unwrap();
        crate::sample::write_wav(&dir.join("media/m.wav"), &music(8.0), None, 48000).unwrap();
        let mut d = Song::starter("t", 120.0);
        d.add_audio("media:m.wav", "Trap beat", 0.0, 8.0, None, None);
        d.add_audio("media:v.wav", "Vocal", 0.0, 8.0, None, None);
        d.mode = "song".into();
        let r = analyze(&d, &bank, None, SR, |_| true).unwrap();
        assert_eq!(r.tracks.iter().map(|t| (t.1.as_str(), t.4)).collect::<Vec<_>>(), [("Trap beat", false), ("Vocal", true)]);
        let ids: Vec<&str> = r.advice.iter().map(|a| a.id.as_str()).collect();
        for k in ["lowcut_voice", "comp_voice", "voice_level", "verb_voice"] { assert!(ids.contains(&k), "{k}: {ids:?}"); }
        let gap = |r: &Report| r.tracks[1].2 - r.tracks[0].2;
        for a in &r.advice { apply(&mut d, &a.acts); }
        let r2 = analyze(&d, &bank, None, SR, |_| true).unwrap();
        assert!(gap(&r2) > gap(&r) + 2.0);
        assert!(!r2.advice.iter().any(|a| ["lowcut_voice", "comp_voice", "verb_voice"].contains(&a.id.as_str())));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

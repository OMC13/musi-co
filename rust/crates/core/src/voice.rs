//! Every built-in instrument is made of the same voice: a source (oscillators, a sample or a plucked string), noise,
//! filters, envelopes, vibrato and tremolo. An instrument is the recipe that fills a voice in when a note starts.
//! Nothing here allocates while playing: voices and their buffers are made with the channel.
use crate::defs::{num, text};
use crate::dsp::*;
use crate::model::Params;
use crate::sample::Sample;
use std::sync::Arc;

pub const BLOCK: usize = 64;
const MAX_OSC: usize = 30;
const CTL: usize = 16; // filters and vibrato move every 16 samples

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Sampler, Osc3, Bass808, Keys, Supersaw, Pluck, Organ, Winds, Brass, Strings, Mallets, Membrane, Mezwed, Citra, Real }

impl Kind {
    pub fn named(s: &str) -> Option<Kind> {
        use Kind::*;
        Some(match s {
            "sampler" => Sampler, "osc3" => Osc3, "bass808" => Bass808, "keys" => Keys, "supersaw" => Supersaw, "pluck" => Pluck, "organ" => Organ,
            "winds" => Winds, "brass" => Brass, "strings" => Strings, "mallets" => Mallets, "membrane" => Membrane, "mezwed" => Mezwed, "citra" => Citra, "real" => Real,
            _ => return None,
        })
    }
}

/// What an instrument needs to play a note: made on the window's side, read by the audio thread.
pub struct Patch {
    pub kind: Kind,
    pub p: Params,
    pub root: f32,
    pub sample: Option<Arc<Sample>>,
    /// The recordings of a real instrument.
    pub keys: Option<crate::real::Keys>,
    /// The wave of instruments whose shape depends on their knobs (winds, organ).
    pub wave: Option<Arc<Wave>>,
    pub layers: Vec<Layer>,
}
pub struct Layer { pub patch: Patch, pub vol: f32, pub pan: f32, pub oct: i32 }

impl Patch {
    pub fn new(kind: Kind, p: Params, root: i32, sample: Option<Arc<Sample>>) -> Patch {
        let g = |k: &str| num(&p, k);
        let wave = match kind {
            Kind::Winds => {
                let (tone, reed) = (g("tone"), g("reed"));
                let roll = 2.4 - 1.9 * tone;
                Some(Arc::new(Wave::from_harmonics(move |n| if n <= 28 { (if n % 2 == 0 { 1.0 - reed * 0.92 } else { 1.0 }) / (n as f32).powf(roll) } else { 0.0 })))
            }
            Kind::Organ => {
                let mut h = [0f32; 18];
                for (i, bar) in [0.5f32, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0].iter().enumerate() { h[(bar * 2.0) as usize] += g(&format!("d{}", i + 1)) / 8.0; }
                Some(Arc::new(Wave::from_harmonics(move |n| if n < 18 { h[n] } else { 0.0 })))
            }
            _ => None,
        };
        let mut layers = vec![];
        if kind == Kind::Citra {
            for i in 1..=4 {
                let k = |s: &str| format!("l{i}_{s}");
                let eng = text(&p, &k("engine"));
                let (Some(lk), Some(u)) = (Kind::named(eng), crate::defs::instrument(eng)) else { continue };
                if g(&k("on")) < 0.5 || matches!(lk, Kind::Citra | Kind::Sampler | Kind::Real) { continue; }
                let pr = Some(text(&p, &k("preset"))).filter(|n| u.presets.contains_key(*n)).or_else(|| u.presets.keys().next().map(|s| s.as_str()));
                let patch = Patch::new(lk, crate::defs::resolve(u, pr, &Params::new()), root, None);
                layers.push(Layer { patch, vol: g(&k("vol")), pan: g(&k("pan")), oct: g(&k("oct")) as i32 });
            }
        }
        Patch { kind, p, root: root as f32, sample, keys: None, wave, layers }
    }
    /// One-channel sounds sit in the middle at -3 dB, as they do in Web Audio.
    pub fn mono(&self) -> bool {
        match self.kind {
            Kind::Supersaw | Kind::Pluck | Kind::Brass | Kind::Strings | Kind::Citra => false,
            Kind::Sampler => self.sample.as_ref().is_none_or(|s| s.r.is_none()),
            Kind::Real => self.keys.as_ref().is_none_or(|k| k.zones.iter().filter_map(|z| z.1.as_ref()).all(|s| s.r.is_none())),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Default)]
enum Glide { #[default] None, Exp { k: f32, left: u32, to: f32 }, Steps { t: [u32; 3], f: [f32; 3] } }

#[derive(Clone, Copy, Default, PartialEq)]
enum Env1 { #[default] Flat, Hit { v: f32, da: f32, peak: f32, k: f32 }, Fall { v: f32, k: f32, end: f32 } }
impl Env1 {
    /// 2 ms up to `peak`, then falls with time constant `tau`.
    fn hit(peak: f32, attack: f32, tau: f32, sr: f32) -> Env1 { Env1::Hit { v: 0.0, da: peak / (attack * sr).max(1.0), peak, k: approach(tau, sr) } }
    fn fall(from: f32, to: f32, tau: f32, sr: f32) -> Env1 { Env1::Fall { v: from, k: approach(tau, sr), end: to } }
    /// Faded out for good: nothing more to compute.
    fn over(&self) -> bool { matches!(self, Env1::Hit { v, da, .. } if *da == 0.0 && *v < 1e-6) || matches!(self, Env1::Fall { v, end, .. } if *end == 0.0 && *v < 1e-6) }
    /// The next `n` samples as a straight line (first value, step), unless it is still rising.
    fn ramp(&mut self, n: usize) -> Option<(f32, f32)> {
        let (v, k, end) = match self { Env1::Flat => return Some((1.0, 0.0)), Env1::Hit { da, .. } if *da > 0.0 => return None, Env1::Hit { v, k, .. } => (v, *k, 0.0), Env1::Fall { v, k, end } => (v, *k, *end) };
        let from = *v;
        *v = end + (from - end) * (1.0 - k).powi(n as i32);
        Some((from, (*v - from) / n as f32))
    }
    #[inline]
    fn tick(&mut self) -> f32 {
        match self {
            Env1::Flat => 1.0,
            Env1::Hit { v, da, peak, k } => { if *da > 0.0 { *v += *da; if *v >= *peak { *v = *peak; *da = 0.0; } } else { *v -= *v * *k; } *v }
            Env1::Fall { v, k, end } => { *v += (*end - *v) * *k; *v }
        }
    }
}

struct Osc {
    wave: Arc<Wave>, phase: f32, freq: f32, glide: Glide, cents: f32, lip: f32, lip_left: f32, vib: bool, gl: f32, gr: f32, env: Env1, delay: u32,
    /// Bends the frequency of oscillator `.0` by its output times its envelope, instead of being heard.
    to: Option<u8>, direct: bool,
}
struct Noise { f: [Biquad; 2], nf: u8, env: Env1, gain: f32, route: Route }
#[derive(Clone, Copy, PartialEq)]
enum Route { Filter, Amp, Out }

#[derive(Default)]
struct Player { smp: Option<Arc<Sample>>, pos: f64, rate: f64, reverse: bool, looped: Option<f64> }
#[derive(Default)]
struct Pluck { on: bool, buf: Vec<f32>, n: usize, i: usize, decay: f32, fade: f32, l: f32, r: f32 }

pub struct Voice {
    pub on: bool,
    pub pitch: i32,
    pub age: u32,
    pub layer: u8,
    start: u32,
    hold: Option<u32>,
    released: bool,
    rel: f32,
    cut_by_next: bool,
    osc: Vec<Osc>,
    noise: Vec<Noise>,
    ply: Player,
    plk: Pluck,
    shaper: f32,
    filt: Vec<(Biquad, Shape, f32, f32)>,
    // moving cutoff of the first filter
    cut: Option<Cut>,
    amp: Adsr,
    trem: Option<(f32, f32, f32, f32)>, // phase, rate, base, depth
    vib: Option<(f32, f32, f32, f32)>,  // phase, rate, cents, delay (s)
    lfo: Option<(f32, f32, f32, bool)>, // phase, rate, depth (cents or Hz), to the cutoff
    lfo_now: f32,
    rng: Rng,
}
#[derive(Clone, Copy)]
struct Cut { v: f32, from: f32, top: f32, sus: f32, attack: u32, k: f32 }

impl Voice {
    fn new(seed: u32, pluck: bool, sr: f32) -> Voice {
        Voice {
            on: false, pitch: 0, age: 0, layer: 0, start: 0, hold: None, released: false, rel: 0.1, cut_by_next: false,
            osc: Vec::with_capacity(MAX_OSC), noise: Vec::with_capacity(4), ply: Player::default(),
            plk: Pluck { buf: if pluck { vec![0.0; (sr / 8.0) as usize] } else { vec![] }, ..Default::default() },
            shaper: 0.0, filt: Vec::with_capacity(6), cut: None, amp: Adsr::default(), trem: None, vib: None, lfo: None, lfo_now: 0.0,
            rng: Rng(0x9E37_79B9u32.wrapping_mul(seed + 1) | 1),
        }
    }
    fn reset(&mut self, pitch: i32, start: u32, hold: Option<u32>) {
        self.on = true; self.pitch = pitch; self.age = 0; self.start = start; self.hold = hold; self.released = false; self.rel = 0.1; self.cut_by_next = false;
        self.osc.clear(); self.noise.clear(); self.filt.clear(); self.ply = Player::default(); self.plk.on = false;
        self.shaper = 0.0; self.cut = None; self.trem = None; self.vib = None; self.lfo = None; self.lfo_now = 0.0;
    }
    fn osc(&mut self, wave: &Arc<Wave>, freq: f32, cents: f32, gain: f32) -> usize {
        if self.osc.len() < MAX_OSC {
            self.osc.push(Osc { wave: wave.clone(), phase: 0.0, freq, glide: Glide::None, cents, lip: 0.0, lip_left: 0.0, vib: true, gl: gain, gr: gain, env: Env1::Flat, delay: 0, to: None, direct: false });
        }
        self.osc.len() - 1
    }
    fn noise(&mut self, gain: f32, env: Env1, route: Route, f: &[(Shape, f32, f32, f32)], sr: f32) {
        if self.noise.len() == 4 { return; }
        let mut n = Noise { f: [Biquad::default(); 2], nf: f.len().min(2) as u8, env, gain, route };
        for (i, (s, fr, q, g)) in f.iter().take(2).enumerate() { n.f[i] = Biquad::with(Coef::new(*s, *fr, *q, *g, sr)); }
        self.noise.push(n);
    }
    fn filter(&mut self, s: Shape, f: f32, q: f32, g: f32, sr: f32) {
        if self.filt.len() < 6 { self.filt.push((Biquad::with(Coef::new(s, f, q, g, sr)), s, q, g)); }
    }
    pub fn release(&mut self, fast: bool, sr: f32) {
        if self.released && !fast { return; }
        self.released = true;
        self.amp.release(if fast { 0.012 } else { self.rel }, sr);
    }

    /// Adds this voice to `l` and `r`. Returns false when it has ended.
    fn run(&mut self, l: &mut [f32], r: &mut [f32], sr: f32) -> bool {
        let n = l.len();
        let mut i = (self.start as usize).min(n);
        self.start -= i as u32;
        while i < n {
            let end = (i + CTL - (self.age as usize % CTL)).min(n);
            if let Some(h) = self.hold {
                if self.age >= h && !self.released { self.release(false, sr); }
            }
            self.control(sr, end - i);
            self.audio(&mut l[i..end], &mut r[i..end], sr);
            self.age += (end - i) as u32;
            i = end;
        }
        for f in &mut self.filt { f.0.flush(); }
        let secs = self.age as f32 / sr;
        if self.amp.silent() || (self.plk.on && (self.plk.fade < 0.0005 || secs > 12.0)) { self.on = false; }
        if let Some(s) = &self.ply.smp {
            if self.ply.looped.is_none() && self.ply.pos >= s.l.len() as f64 { self.on = false; }
        }
        self.on
    }

    fn control(&mut self, sr: f32, n: usize) {
        if let Some((ph, rate, depth, _)) = &mut self.lfo {
            *ph = (*ph + *rate * n as f32 / sr).fract();
            self.lfo_now = (*ph * std::f32::consts::TAU).sin() * *depth;
        }
        let lfo_cut = matches!(self.lfo, Some((_, _, _, true)));
        if self.cut.is_some() || lfo_cut {
            if let Some(f) = self.filt.first_mut() {
                let mut hz = 1000.0;
                if let Some(c) = &mut self.cut {
                    if self.age < c.attack { c.v = c.from + (c.top - c.from) * self.age as f32 / c.attack as f32; }
                    else { if self.age < c.attack + n as u32 { c.v = c.top; } c.v += (c.sus - c.v) * (1.0 - (1.0 - c.k).powi(n as i32)); }
                    hz = c.v;
                }
                if lfo_cut { hz += self.lfo_now; }
                f.0.c = Coef::new(f.1, hz.clamp(20.0, 20000.0), f.2, f.3, sr);
            }
        }
    }

    fn audio(&mut self, l: &mut [f32], r: &mut [f32], sr: f32) {
        let n = l.len();
        let (mut bl, mut br) = ([0f32; CTL], [0f32; CTL]);   // into the filters
        let (mut al, mut dl) = ([0f32; CTL], [0f32; CTL]);   // straight to the amp, and straight out
        let mut fm = [[0f32; CTL]; 2];                        // frequency bend (Hz) for one carrier at a time
        let mut fm_of = usize::MAX;
        let mut vib = 0.0;
        if let Some((ph, rate, cents, delay)) = &mut self.vib {
            *ph = (*ph + *rate * n as f32 / sr).fract();
            let t = self.age as f32 / sr - *delay;
            vib = (*ph * std::f32::consts::TAU).sin() * *cents * (t / 0.35).clamp(0.0, 1.0);
        }
        let lfo_cents = if matches!(self.lfo, Some((_, _, _, false))) { self.lfo_now } else { 0.0 };
        for o in &mut self.osc {
            if o.delay as usize >= n { o.delay -= n as u32; continue; }
            if o.env.over() { if o.to.is_none() { fm_of = usize::MAX; } continue; }
            match &mut o.glide {
                Glide::None => {}
                Glide::Exp { k, left, to } => { if (*left as usize) > n { o.freq *= k.powi(n as i32); *left -= n as u32; } else { o.freq = *to; o.glide = Glide::None; } }
                Glide::Steps { t, f } => { for j in 0..3 { if self.age >= t[j] && f[j] > 0.0 { o.freq = f[j]; } } }
            }
            let mut cents = o.cents + lfo_cents;
            if o.vib { cents += vib; }
            if o.lip_left > 0.0 { cents -= o.lip * o.lip_left; o.lip_left -= n as f32 / (0.07 * sr); }
            let inc = o.freq * 2f32.powf(cents / 1200.0) / sr;
            let first = o.delay as usize; o.delay = 0;
            if let Some(c) = o.to {
                // a modulator: remember its bend for the carrier that follows it
                let slot = if fm_of == c as usize { 1 } else { fm[0] = [0.0; CTL]; fm[1] = [0.0; CTL]; fm_of = c as usize; 0 };
                let t = o.wave.level(inc);
                for x in fm[slot][first..n].iter_mut() { *x = read(t, o.phase) * o.env.tick(); o.phase += inc; o.phase -= o.phase.floor(); }
                continue;
            }
            // the carrier of the modulators just seen
            let bent = fm_of != usize::MAX;
            let table = o.wave.level(inc);
            let mono = o.gl == o.gr;
            if !bent && !o.direct && let Some((mut e, de)) = o.env.ramp(n - first) {
                // the common case, kept simple enough to be fast
                let (mut ph, gl, gr) = (o.phase, o.gl, o.gr);
                for (x, y) in bl[first..n].iter_mut().zip(&mut br[first..n]) {
                    let s = read(table, ph) * e;
                    *x += s * gl; *y += s * gr;
                    e += de;
                    ph += inc;
                    if ph >= 1.0 { ph -= 1.0; }
                }
                o.phase = ph;
                continue;
            }
            for j in first..n {
                let e = o.env.tick();
                let s = read(table, o.phase) * e;
                if o.direct { dl[j] += s * o.gl; } else if mono { bl[j] += s * o.gl; br[j] += s * o.gl; } else { bl[j] += s * o.gl; br[j] += s * o.gr; }
                o.phase += if bent { inc + (fm[0][j] + fm[1][j]) / sr } else { inc };
                o.phase -= o.phase.floor();
            }
            if bent { fm_of = usize::MAX; }
        }
        for z in self.noise.iter_mut().filter(|z| !z.env.over()) {
            for j in 0..n {
                let mut x = self.rng.next();
                for f in &mut z.f[..z.nf as usize] { x = f.tick(0, x); }
                x *= z.gain * z.env.tick();
                match z.route { Route::Filter => { bl[j] += x; br[j] += x; } Route::Amp => al[j] += x, Route::Out => dl[j] += x }
            }
        }
        if let Some(s) = &self.ply.smp {
            let len = s.l.len();
            let right = s.r.as_deref().unwrap_or(&s.l);
            for j in 0..n {
                if let Some(from) = self.ply.looped { if self.ply.pos >= (len - 1) as f64 { self.ply.pos = from; } }
                let i0 = self.ply.pos as usize;
                if i0 + 1 >= len { self.ply.pos = len as f64; break; }
                let f = (self.ply.pos - i0 as f64) as f32;
                let (a, b) = if self.ply.reverse { (len - 1 - i0, len - 2 - i0) } else { (i0, i0 + 1) };
                bl[j] += s.l[a] + (s.l[b] - s.l[a]) * f;
                br[j] += right[a] + (right[b] - right[a]) * f;
                self.ply.pos += self.ply.rate;
            }
        }
        if self.plk.on {
            let p = &mut self.plk;
            for j in 0..n {
                let k = if p.i + 1 == p.n { 0 } else { p.i + 1 };
                let s = p.buf[p.i];
                p.buf[p.i] = (s + p.buf[k]) * 0.5 * p.decay;
                p.i = k;
                if self.released { p.fade *= 0.9985; }
                l[j] += s * p.fade * p.l;
                r[j] += s * p.fade * p.r;
            }
            return;
        }
        if self.shaper > 0.0 {
            let k = self.shaper; let t = 1.0 / k.tanh();
            for j in 0..n { bl[j] = (k * bl[j].clamp(-1.0, 1.0)).tanh() * t; br[j] = (k * br[j].clamp(-1.0, 1.0)).tanh() * t; }
        }
        for (f, ..) in &mut self.filt { for j in 0..n { bl[j] = f.tick(0, bl[j]); br[j] = f.tick(1, br[j]); } }
        let mut trem = 1.0;
        if let Some((ph, rate, base, depth)) = &mut self.trem {
            *ph = (*ph + *rate * n as f32 / sr).fract();
            trem = *base + *depth * (*ph * std::f32::consts::TAU).sin();
        }
        for j in 0..n {
            let a = self.amp.tick() * trem;
            l[j] += (bl[j] + al[j]) * a + dl[j];
            r[j] += (br[j] + al[j]) * a + dl[j];
        }
    }
}

fn exp_glide(from: f32, to: f32, secs: f32, sr: f32) -> Glide {
    let left = (secs * sr).max(1.0);
    Glide::Exp { k: (to / from).powf(1.0 / left), left: left as u32, to }
}
fn pan_mono(x: f32) -> (f32, f32) { let a = (x.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4; (a.cos(), a.sin()) }

/// All the notes of one channel.
pub struct Voices {
    v: Vec<Voice>,
    sr: f32,
    last: Option<usize>,
    last_f: f32,
    held: u32,
    rng: Rng,
    post: Post,
}
/// Effects that belong to the instrument and act on all its notes together (organ drive and leslie, the pluck's body).
#[derive(Default)]
struct Post { f: [Biquad; 2], ph: f32, sig: [f32; 4] }

impl Voices {
    pub fn new(patch: &Patch, sr: f32) -> Voices {
        let pluck = patch.kind == Kind::Pluck || patch.layers.iter().any(|l| l.patch.kind == Kind::Pluck);
        let n = if patch.kind == Kind::Citra { 64 } else { 32 };
        Voices { v: (0..n).map(|i| Voice::new(i, pluck, sr)).collect(), sr, last: None, last_f: 0.0, held: 0, rng: Rng(0x1234_5677), post: Post::default() }
    }

    /// `at`: samples from now. `dur`: length in samples, or none while a key is held.
    pub fn note_on(&mut self, patch: &Patch, pitch: i32, vel: f32, at: u32, dur: Option<u32>) {
        self.held += 1;
        if patch.kind == Kind::Citra {
            for (i, l) in patch.layers.iter().enumerate() { self.start(&l.patch, pitch + 12 * l.oct, vel, at, dur, i as u8); }
        } else { self.start(patch, pitch, vel, at, dur, 0); }
    }
    pub fn note_off(&mut self, patch: &Patch, pitch: i32) {
        self.held = self.held.saturating_sub(1);
        let sr = self.sr;
        for v in self.v.iter_mut().filter(|v| v.on && v.hold.is_none()) {
            let (pt, k) = match patch.layers.get(v.layer as usize) { Some(l) if patch.kind == Kind::Citra => (pitch + 12 * l.oct, l.patch.kind), _ => (pitch, patch.kind) };
            if v.pitch == pt && k != Kind::Membrane { v.release(false, sr); }
        }
    }
    pub fn all_off(&mut self) { self.held = 0; let sr = self.sr; for v in self.v.iter_mut().filter(|v| v.on) { v.release(true, sr); if v.plk.on { v.on = false; } } }
    /// Every note that has begun: its pitch, its layer, whether it began in the last `n` samples, and whether it is held.
    pub fn each(&self, n: u32, f: &mut impl FnMut(i32, u8, bool, bool)) { for v in self.v.iter().filter(|v| v.on && v.start == 0 && v.age > 0) { f(v.pitch, v.layer, v.age <= n, !v.released); } }
    pub fn active(&self) -> usize { self.v.iter().filter(|v| v.on).count() }

    fn take(&mut self) -> usize {
        self.v.iter().position(|v| !v.on).unwrap_or_else(|| {
            // all busy: the oldest note gives its place, a released one first
            (0..self.v.len()).max_by_key(|&i| (self.v[i].released, self.v[i].age)).unwrap_or(0)
        })
    }

    fn start(&mut self, patch: &Patch, pitch: i32, vel: f32, at: u32, dur: Option<u32>, layer: u8) {
        let sr = self.sr;
        let p = &patch.p;
        let g = |k: &str| num(p, k);
        let vel = (vel / 127.0).clamp(0.0, 1.0);
        let w = waves();
        let prev = self.last.filter(|&i| self.v[i].on && self.v[i].layer == layer);
        let idx = self.take();
        let r1 = self.rng.next();
        let mut rnd = Rng(self.rng.0 | 1);

        // what a new note does to the one before it
        let cuts = match patch.kind { Kind::Sampler => g("cut") > 0.5, Kind::Osc3 => g("mono") > 0.5, Kind::Bass808 => true, _ => false };
        let prev_alive = prev.is_some_and(|i| !self.v[i].released);
        if cuts { if let Some(i) = prev { if i != idx { self.v[i].release(true, sr); } } }

        if patch.kind == Kind::Mezwed && g("drone") > 0.5 && !self.v.iter().any(|v| v.on && v.pitch == -1 && !v.released) {
            let d = self.v.iter().position(|v| !v.on && !std::ptr::eq(v, &self.v[idx]));
            if let Some(d) = d {
                let v = &mut self.v[d];
                v.reset(-1, at, dur.map(|x| x + (g("release") * sr) as u32));
                v.layer = layer; v.rel = 0.3;
                v.amp = Adsr::new(0.25, 1.0, 1.0, g("drone_level") * g("volume") * 0.5, sr);
                for iv in [0.0, 7.0] { let c = rnd.next() * 3.0; v.osc(&w.saw, mtof(g("drone_pitch") + iv), c, 1.0); }
                v.filter(Shape::Low, 1800.0, 1.0, 0.0, sr);
            }
        } else if patch.kind == Kind::Mezwed && let Some(d) = self.v.iter_mut().find(|v| v.on && v.pitch == -1) {
            // the drone goes on until the last note ends
            d.hold = match (d.hold, dur) { (Some(h), Some(x)) => Some(h.max(d.age + at + x + (g("release") * sr) as u32)), _ => None };
        }

        let last_f = self.last_f;
        let v = &mut self.v[idx];
        v.reset(pitch, at, dur);
        v.layer = layer;
        let pf = pitch as f32;
        match patch.kind {
            Kind::Citra => { v.on = false; return; }
            Kind::Sampler => {
                let Some(s) = patch.sample.as_ref().filter(|s| s.l.len() > 1) else { v.on = false; return };
                let semis = if g("track") > 0.5 { pf - patch.root } else { 0.0 } + g("pitch") + g("fine") / 100.0;
                let len = s.l.len() as f64;
                let off = f64::from(g("start")).min(0.98) * len;
                let looped = (g("loop") > 0.5).then(|| (f64::from(g("loop_start")) * len).max(off).min(0.98 * len));
                v.ply = Player { smp: Some(s.clone()), pos: off, rate: 2f64.powf(f64::from(semis) / 12.0) * f64::from(s.sr) / f64::from(sr), reverse: g("reverse") > 0.5, looped };
                if g("cutoff") < 19500.0 { v.filter(Shape::Low, g("cutoff"), g("reso"), 0.0, sr); }
                v.amp = Adsr::new(g("attack").max(0.0015), g("decay"), g("sustain"), vel.powf(g("vel_sens")) * g("gain"), sr);
                v.rel = g("release");
                if g("hold") < 0.5 && looped.is_none() { v.hold = v.hold.map(|_| u32::MAX); }
            }
            Kind::Real => {
                let Some((n, s)) = patch.keys.as_ref().and_then(|k| k.pick(pitch)).filter(|k| k.1.l.len() > 1) else { v.on = false; return };
                let kit = patch.keys.as_ref().is_some_and(|k| k.kit);
                let semis = if kit { 0.0 } else { pf - n as f32 } + g("pitch") + g("fine") / 100.0;
                let off = (f64::from(g("start")) * f64::from(s.sr)).min(s.l.len() as f64 * 0.5);
                v.ply = Player { smp: Some(s.clone()), pos: off, rate: 2f64.powf(f64::from(semis) / 12.0) * f64::from(s.sr) / f64::from(sr), reverse: false, looped: None };
                if g("tone") < 0.995 { v.filter(Shape::Low, 200.0 * 100f32.powf(g("tone")), 0.5, 0.0, sr); }
                v.amp = Adsr::new(g("attack").max(0.002), 1.0, 1.0, vel.powf(1.0 + g("velsens") * 1.5) * g("volume"), sr);
                v.rel = if kit { g("release").max(0.6) } else { g("release") };
                if kit || g("hold") < 0.5 { v.hold = v.hold.map(|_| u32::MAX); }
            }
            Kind::Osc3 => {
                let f = mtof(pf + 12.0 * g("octave"));
                let from = (g("mono") > 0.5 && g("glide") > 0.0 && last_f > 0.0).then_some(last_f);
                let shape = Shape::named(text(p, "f_type"));
                let cut = g("cutoff").min(19000.0);
                v.filter(shape, cut, g("reso"), 0.0, sr);
                if g("f_env") > 0.0 || (g("lfo_depth") > 0.0 && text(p, "lfo_target") == "cutoff") {
                    let e = g("f_env");
                    v.cut = Some(Cut { v: cut, from: cut, top: (cut * 2f32.powf(e)).min(19000.0), sus: (cut * 2f32.powf(e * g("f_sustain"))).min(19000.0), attack: (g("f_attack").max(0.001) * sr) as u32, k: approach(g("f_decay").max(0.01) / 3.0, sr) });
                }
                if g("lfo_depth") > 0.0 {
                    let to_cut = text(p, "lfo_target") == "cutoff";
                    v.lfo = Some((0.0, g("lfo_rate"), if to_cut { g("lfo_depth") * cut } else { g("lfo_depth") * 100.0 }, to_cut));
                }
                v.amp = Adsr::new(g("a_attack"), g("a_decay"), g("a_sustain"), vel * g("volume"), sr);
                v.rel = g("a_release");
                let uni = g("unison").round().clamp(1.0, 7.0) as usize;
                let keys = [["o1_wave", "o1_coarse", "o1_fine", "o1_level"], ["o2_wave", "o2_coarse", "o2_fine", "o2_level"], ["o3_wave", "o3_coarse", "o3_fine", "o3_level"]];
                let fm = g("fm") > 0.0 && text(p, "o2_wave") != "noise";
                let slide = |v: &mut Voice, i: usize, ff: f32| if let Some(x) = from { v.osc[i].freq = x * ff / f; v.osc[i].glide = exp_glide(x * ff / f, ff, g("glide"), sr); };
                for (o, k) in keys.iter().enumerate() {
                    let lvl = g(k[3]) / (uni as f32).sqrt();
                    if lvl <= 0.0 { continue; }
                    let Some(wave) = wave_named(text(p, k[0])) else { v.noise(lvl, Env1::Flat, Route::Filter, &[], sr); continue };
                    let ff = f * 2f32.powf(g(k[1]) / 12.0);
                    for u in 0..uni {
                        let spread = if uni > 1 { g("spread") * (u as f32 / (uni - 1) as f32 * 2.0 - 1.0) } else { 0.0 };
                        if o == 0 && fm && v.osc.len() + 2 <= MAX_OSC {
                            let m = v.osc(wave_named(text(p, "o2_wave")).unwrap_or(&w.sine), f * 2f32.powf(g("o2_coarse") / 12.0), g("o2_fine") + spread, 1.0);
                            let ff2 = v.osc[m].freq;
                            slide(v, m, ff2);
                            v.osc[m].to = Some(m as u8 + 1);
                            let d = g("fm") * ff * 4.0;
                            v.osc[m].env = if g("fm_decay") > 0.0 { Env1::fall(d, d * 0.15, g("fm_decay") / 3.0, sr) } else { Env1::fall(d, d, 1.0, sr) };
                        }
                        let i = v.osc(wave, ff, g(k[2]) + spread, lvl);
                        slide(v, i, ff);
                    }
                }
                if g("sub") > 0.0 { let i = v.osc(&w.sine, f / 2.0, 0.0, g("sub")); slide(v, i, f / 2.0); }
                self.last_f = f;
            }
            Kind::Bass808 => {
                let f = mtof(pf + g("tune"));
                let i = v.osc(&w.sine, f, 0.0, 1.0);
                let (from, secs) = if prev_alive && g("glide") > 0.0 && last_f > 0.0 { (last_f, g("glide")) } else { (f * 2f32.powf(g("punch") / 12.0), g("punch_time").max(0.005)) };
                v.osc[i].freq = from; v.osc[i].glide = exp_glide(from, f, secs, sr);
                v.shaper = 1.0 + g("drive") * 8.0;
                v.filter(Shape::Low, g("tone"), 1.0, 0.0, sr);
                v.amp = Adsr::new(0.003, g("decay").max(0.05) * 0.75, 0.0, vel * g("volume"), sr);
                v.rel = 0.06;
                if g("click") > 0.0 && !prev_alive {
                    let c = v.osc(&w.square, 1500.0, 0.0, 1.0);
                    v.osc[c].direct = true; v.osc[c].env = Env1::fall(g("click") * 0.3 * vel, 0.0, 0.0018, sr);
                }
                if g("note_len") < 0.5 { v.hold = v.hold.map(|_| u32::MAX); }
                self.last_f = f;
            }
            Kind::Keys => {
                let f = mtof(pf);
                let m = v.osc(&w.sine, f * g("ratio"), 0.0, 1.0);
                v.osc[m].to = Some(2); v.osc[m].env = Env1::fall(g("index") * f * (0.5 + vel), g("index") * f * 0.15, g("index_decay").max(0.02) / 3.0, sr);
                let t = v.osc(&w.sine, f * 14.0, 0.0, 1.0);
                v.osc[t].to = Some(2); v.osc[t].env = Env1::fall(g("tine") * f * 2.0 * vel, 0.0, 0.006, sr);
                v.osc(&w.sine, f, 0.0, 1.0);
                v.filter(Shape::Low, g("bright"), 1.0, 0.0, sr);
                v.amp = Adsr::new(g("attack"), g("decay"), g("sustain"), vel * g("volume"), sr);
                v.rel = g("release");
                if g("trem_depth") > 0.0 { v.trem = Some((0.0, g("trem_rate"), 1.0 - g("trem_depth") / 2.0, g("trem_depth") / 2.0)); }
            }
            Kind::Supersaw => {
                let f = mtof(pf + 12.0 * g("octave"));
                let n = g("voices").round().clamp(1.0, 9.0) as usize;
                v.filter(Shape::Low, g("cutoff"), g("reso"), 0.0, sr);
                v.amp = Adsr::new(g("attack"), g("decay"), g("sustain"), vel * g("volume"), sr);
                v.rel = g("release");
                for i in 0..n {
                    let x = if n > 1 { i as f32 / (n - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
                    let lvl = if i == n / 2 { g("center") } else { 1.0 - g("center") } / (n as f32).sqrt();
                    let c = x * g("detune") + rnd.next() * 1.5;
                    let o = v.osc(&w.saw, f, c, lvl);
                    let (a, b) = pan_mono(x * g("stereo"));
                    v.osc[o].gl *= a; v.osc[o].gr *= b;
                    v.osc[o].phase = rnd.unit();
                }
                if g("sub") > 0.0 { v.osc(&w.sine, f / 2.0, 0.0, g("sub") * 0.5); }
            }
            Kind::Pluck => {
                let f = mtof(pf);
                let n = ((sr / f).round() as usize).clamp(2, v.plk.buf.len().max(2));
                if v.plk.buf.len() < n { v.on = false; return; }
                let a = g("bright").clamp(0.01, 0.99);
                let mut y = 0.0;
                for x in &mut v.plk.buf[..n] { y += a * (rnd.next() - y); *x = y * vel; }
                let pan = r1 * 0.5 * g("width");
                v.plk.on = true; v.plk.n = n; v.plk.i = 0; v.plk.fade = 1.0; v.plk.decay = 0.97 + 0.0299 * g("sustain");
                v.plk.l = 1.0 - pan.max(0.0); v.plk.r = 1.0 + pan.min(0.0);
                v.amp = Adsr::new(0.001, 1.0, 1.0, 1.0, sr);
                if g("note_len") < 0.5 { v.hold = v.hold.map(|_| u32::MAX); }
            }
            Kind::Organ => {
                let f = mtof(pf);
                v.osc(patch.wave.as_ref().unwrap_or(&w.sine), f / 2.0, 0.0, 1.0);
                v.amp = Adsr::new(0.006, 0.1, 1.0, g("volume") * 0.35, sr);
                v.rel = 0.06;
                if g("perc") > 0.0 { let c = v.osc(&w.sine, f * 3.0, 0.0, 1.0); v.osc[c].direct = true; v.osc[c].env = Env1::fall(g("perc") * 0.25, 0.0, 0.08, sr); }
            }
            Kind::Winds => {
                let f = mtof(pf + 12.0 * g("octave"));
                v.amp = Adsr::new(g("attack"), 0.3, 0.85 + 0.15 * vel, vel * g("volume"), sr);
                v.rel = g("release");
                let o = v.osc(patch.wave.as_ref().unwrap_or(&w.sine), f, 0.0, 1.0 - g("breath") * 0.45);
                if g("scoop") > 0.0 { let a = f * 2f32.powf(-g("scoop") / 12.0); v.osc[o].freq = a; v.osc[o].glide = exp_glide(a, f, 0.09, sr); }
                v.filter(Shape::Low, (f * (2.5 + g("tone") * 14.0) * (0.7 + 0.5 * vel)).min(18000.0), 0.5, 0.0, sr);
                if g("vib_depth") > 0.0 { v.vib = Some((0.0, g("vib_rate"), g("vib_depth"), g("vib_delay"))); }
                if g("breath") > 0.0 { v.noise(g("breath") * 0.55, Env1::Flat, Route::Amp, &[(Shape::Band, (f * 2.0).min(16000.0), 1.2, 0.0)], sr); }
                if g("chiff") > 0.0 { v.noise(1.0, Env1::fall(g("chiff") * 0.6 * vel, 0.0, 0.022, sr), Route::Out, &[(Shape::Band, (f * 5.0).min(16000.0), 2.0, 0.0)], sr); }
            }
            Kind::Brass => {
                let f = mtof(pf + 12.0 * g("octave"));
                let n = g("section").round().clamp(1.0, 6.0) as usize;
                let br = g("bright");
                v.amp = Adsr::new(g("attack"), 0.25, 0.8, vel * g("volume") / (n as f32).sqrt() * 1.3, sr);
                v.rel = g("release");
                let base = f * (1.2 + br * 5.0);
                let top = (f * (2.0 + br * 12.0) * (0.5 + vel) * (1.0 + g("blare"))).min(18000.0);
                v.filter(Shape::Low, base, 1.1, 0.0, sr);
                v.cut = Some(Cut { v: base, from: base, top, sus: (base * (1.0 + br * 2.0)).min(18000.0), attack: ((g("attack") * 1.4).max(0.01) * sr) as u32, k: approach(0.25, sr) });
                if g("mute") > 0.5 { v.filter(Shape::Band, 1600.0, 1.6, 0.0, sr); }
                if g("growl") > 0.0 { v.trem = Some((0.0, 27.0, 1.0 - g("growl") * 0.4, g("growl") * 0.4)); }
                for i in 0..n {
                    let x = if n > 1 { i as f32 / (n - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
                    let (a, b) = pan_mono(x * 0.6);
                    for (wv, lvl) in [(&w.saw, 1.0), (&w.square, 0.25)] {
                        let c = x * g("spread") + rnd.next() * 2.0;
                        let o = v.osc(wv, f, c, lvl);
                        let os = &mut v.osc[o];
                        os.gl *= a; os.gr *= b; os.lip = g("lip"); os.lip_left = 1.0; os.delay = (i as f32 * 0.004 * sr) as u32;
                    }
                }
                if g("vibrato") > 0.0 { v.vib = Some((0.0, 5.5, g("vibrato"), 0.35)); }
            }
            Kind::Strings => {
                let f = mtof(pf + 12.0 * g("octave"));
                let n = g("ensemble").round().clamp(1.0, 8.0) as usize;
                v.amp = Adsr::new(g("attack"), 0.4, 0.9, vel * g("volume") / (n as f32).sqrt() * 1.4, sr);
                v.rel = g("release");
                if g("tremolo") > 0.0 { v.trem = Some((0.0, 11.0, 1.0 - g("tremolo") * 0.5, g("tremolo") * 0.5)); }
                v.filter(Shape::Low, (1500.0 + g("bow") * 9000.0 * (0.6 + 0.4 * vel)).min(18000.0), 0.6, 0.0, sr);
                let body: [(f32, f32); 3] = match text(p, "size") {
                    "viola" => [(360.0, 6.0), (1250.0, 4.0), (2600.0, 3.0)], "cello" => [(210.0, 7.0), (820.0, 4.0), (2000.0, 3.0)],
                    "bass" => [(100.0, 7.0), (450.0, 4.0), (1200.0, 2.0)], _ => [(480.0, 6.0), (1550.0, 4.0), (3200.0, 3.0)],
                };
                for (bf, bg) in body { v.filter(Shape::Peak, bf, 1.8, bg * g("body"), sr); }
                for i in 0..n {
                    let x = if n > 1 { i as f32 / (n - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
                    let (a, b) = pan_mono(x * 0.7);
                    let c = x * g("spread") + rnd.next() * 3.0;
                    let o = v.osc(&w.saw, f, c, 1.0);
                    v.osc[o].gl = a; v.osc[o].gr = b;
                    if n > 1 { v.osc[o].delay = (rnd.unit() * 0.015 * sr) as u32; }
                }
                if g("vib_depth") > 0.0 { v.vib = Some((0.0, g("vib_rate"), g("vib_depth"), g("vib_delay"))); }
                if g("pressure") > 0.0 { v.noise(g("pressure") * 0.12, Env1::Flat, Route::Amp, &[(Shape::Band, (f * 3.0).min(15000.0), 0.8, 0.0)], sr); }
            }
            Kind::Mallets => {
                let f = mtof(pf + 12.0 * g("octave"));
                let m: &[(f32, f32, f32)] = match text(p, "material") {
                    "xylophone" => &[(1.0, 1.0, 1.0), (3.0, 0.5, 0.5), (6.0, 0.2, 0.25)],
                    "vibraphone" => &[(1.0, 1.0, 1.0), (4.0, 0.25, 0.5), (10.0, 0.1, 0.25)],
                    "glockenspiel" => &[(1.0, 1.0, 1.0), (2.71, 0.45, 0.7), (5.15, 0.25, 0.5)],
                    "kalimba" => &[(1.0, 1.0, 1.0), (5.4, 0.25, 0.3), (13.1, 0.08, 0.15)],
                    "steel" => &[(1.0, 1.0, 1.0), (2.0, 0.5, 0.8), (3.0, 0.35, 0.6), (4.1, 0.15, 0.4)],
                    "bell" => &[(0.5, 0.6, 1.6), (1.0, 1.0, 1.0), (1.19, 0.5, 0.8), (1.5, 0.4, 0.7), (2.0, 0.35, 0.5), (2.74, 0.2, 0.4)],
                    "handpan" => &[(1.0, 1.0, 1.0), (2.0, 0.55, 0.75), (2.98, 0.3, 0.5), (4.2, 0.1, 0.3)],
                    _ => &[(1.0, 1.0, 1.0), (3.99, 0.35, 0.35), (10.65, 0.12, 0.15)],
                };
                let hard = g("hard");
                let mut longest = 0f32;
                for (i, (ratio, a, d)) in m.iter().enumerate() {
                    if f * ratio > 19000.0 { continue; }
                    let res = if i == 0 { 1.0 + g("resonator") } else { 1.0 };
                    let lvl = a * if i == 0 { 1.0 } else { hard.powf(0.6) * (0.4 + vel) } * res;
                    let dec = (g("decay") * d * res).max(0.05);
                    let o = v.osc(&w.sine, f * ratio, 0.0, 1.0);
                    v.osc[o].env = Env1::hit(lvl, 0.002, dec / 4.0, sr);
                    longest = longest.max(dec);
                }
                if hard > 0.05 { v.noise(1.0, Env1::fall(hard * 0.25 * vel, 0.0, 0.006, sr), Route::Amp, &[(Shape::Low, 800.0 + hard * 9000.0, 1.0, 0.0)], sr); }
                // the bars ring by themselves: the envelope only closes the note when it has faded
                v.amp = Adsr::new(0.001, 0.1, 1.0, vel * g("volume"), sr);
                if g("motor") > 0.0 { v.trem = Some((0.0, g("motor"), 0.7, 0.3)); }
                if g("damp") > 0.5 { v.rel = 0.08; } else { v.rel = longest * 0.4; if v.hold.is_some() { v.hold = Some((longest * 2.2 * sr) as u32); } }
            }
            Kind::Membrane => {
                let f = mtof(pf + g("tune"));
                v.filter(Shape::Low, g("body"), 1.0, 0.0, sr);
                let mut longest = 0f32;
                for (i, ratio) in [1.0f32, 1.59, 2.14, 2.3, 2.65, 2.92].iter().enumerate() {
                    let lvl = if i == 0 { 1.0 } else { g("ring") * (0.6 / i as f32) };
                    if lvl <= 0.001 { continue; }
                    let fr = f * ratio;
                    let from = (fr * 2f32.powf(g("drop") / 12.0)).min(18000.0);
                    let dec = g("decay") * if i == 0 { 1.0 } else { 0.45 / (i as f32).sqrt() };
                    let o = v.osc(&w.sine, from, 0.0, 1.0);
                    v.osc[o].glide = exp_glide(from, fr, g("drop_time").max(0.005), sr);
                    v.osc[o].env = Env1::hit(lvl, 0.002, dec.max(0.01) / 4.0, sr);
                    longest = longest.max(dec);
                }
                if g("slap") > 0.0 { v.noise(1.0, Env1::fall(g("slap") * vel, 0.0, 0.012 + g("slap_len") * 0.05, sr), Route::Amp, &[(Shape::Band, g("slap_tone"), 0.9, 0.0)], sr); }
                if g("jingle") > 0.0 { v.noise(1.0, Env1::hit(g("jingle") * 0.5 * vel, 0.004, 0.08, sr), Route::Amp, &[(Shape::High, 5500.0, 1.0, 0.0), (Shape::Peak, 8000.0, 2.0, 8.0)], sr); }
                v.amp = Adsr::new(0.001, 0.1, 1.0, vel * g("volume"), sr);
                v.rel = 0.05;
                v.hold = Some(((longest * 1.5 + 0.1).max(0.8) * sr) as u32);
            }
            Kind::Mezwed => {
                let f = mtof(pf + 12.0 * g("octave"));
                let orn = g("ornament");
                v.amp = Adsr::new(g("attack"), 0.2, 0.9, vel * g("volume"), sr);
                v.rel = g("release");
                v.shaper = 1.0 + g("drive") * 7.0;
                v.filter(Shape::Peak, g("formant"), 2.6, g("nasal") * 16.0, sr);
                v.filter(Shape::Peak, g("formant") * 2.1, 3.0, g("nasal") * 9.0, sr);
                v.filter(Shape::Low, (f * 9.0).min(16000.0), 0.4, 0.0, sr);
                let wave = wave_named(text(p, "source")).unwrap_or(&w.saw);
                let at = |s: f32| (s * sr) as u32;
                for det in [-g("chanters"), g("chanters")] {
                    let o = v.osc(wave, f, det, 0.5);
                    if orn > 0.05 {
                        // an ornament: a fast grace note from above, then a lower mordent
                        v.osc[o].freq = f * 2f32.powf(2.0 / 12.0);
                        let low = if orn > 0.5 { f * 2f32.powf(-1.0 / 12.0) } else { 0.0 };
                        v.osc[o].glide = Glide::Steps { t: [at(0.02 + orn * 0.04), at(0.07 + orn * 0.04), at(0.1 + orn * 0.05)], f: [f, low, f] };
                    }
                }
                if g("vib_depth") > 0.0 { v.vib = Some((0.0, g("vib_rate"), g("vib_depth"), 0.2)); }
                if g("breath") > 0.0 { v.noise(g("breath") * 0.4, Env1::Flat, Route::Amp, &[(Shape::Band, (f * 2.5).min(15000.0), 1.0, 0.0)], sr); }
            }
        }
        self.last = Some(idx);
    }

    /// Fills `l` and `r` with the channel's sound (at most BLOCK samples). Returns false when it is silent.
    pub fn render(&mut self, patch: &Patch, l: &mut [f32], r: &mut [f32]) -> bool {
        l.fill(0.0); r.fill(0.0);
        let sr = self.sr;
        if patch.kind == Kind::Citra {
            let vol = num(&patch.p, "volume");
            let mut any = false;
            for (i, ly) in patch.layers.iter().enumerate() {
                let (mut tl, mut tr) = ([0f32; BLOCK], [0f32; BLOCK]);
                let n = l.len();
                let mut some = false;
                for v in self.v.iter_mut().filter(|v| v.on && v.layer as usize == i) { v.run(&mut tl[..n], &mut tr[..n], sr); some = true; }
                if !some { continue; }
                any = true;
                self.post.run(&ly.patch, &mut tl[..n], &mut tr[..n], sr);
                let (a, b) = strip_pan(ly.pan, ly.patch.mono());
                for j in 0..n { let (x, y) = b.apply(a, tl[j], tr[j]); l[j] += x * ly.vol * vol; r[j] += y * ly.vol * vol; }
            }
            // voices of a layer that was switched off
            let n_layers = patch.layers.len();
            for v in self.v.iter_mut().filter(|v| v.on && v.layer as usize >= n_layers) { v.on = false; }
            return any;
        }
        let mut any = false;
        for v in self.v.iter_mut().filter(|v| v.on) { v.run(l, r, sr); any = true; }
        if any || matches!(patch.kind, Kind::Pluck) { self.post.run(patch, l, r, sr); }
        any
    }
}

impl Post {
    fn run(&mut self, patch: &Patch, l: &mut [f32], r: &mut [f32], sr: f32) {
        let g = |k: &str| num(&patch.p, k);
        match patch.kind {
            Kind::Organ => {
                let k = 1.0 + g("drive") * 6.0; let t = 1.0 / k.tanh();
                let d = g("leslie_depth") * 0.3; let inc = g("leslie") / sr;
                for j in 0..l.len() {
                    let m = 1.0 - d + d * (self.ph * std::f32::consts::TAU).sin();
                    self.ph = (self.ph + inc).fract();
                    l[j] = (k * l[j].clamp(-1.0, 1.0)).tanh() * t * m; r[j] = (k * r[j].clamp(-1.0, 1.0)).tanh() * t * m;
                }
            }
            Kind::Pluck => {
                let sig = [g("body"), g("body_freq"), g("body_gain"), g("volume")];
                if sig != self.sig {
                    self.sig = sig;
                    self.f[0].c = Coef::new(Shape::Low, sig[0], 1.0, 0.0, sr);
                    self.f[1].c = Coef::new(Shape::Peak, sig[1], 1.4, sig[2], sr);
                }
                for j in 0..l.len() {
                    let x = self.f[0].tick(0, l[j]); l[j] = self.f[1].tick(0, x) * sig[3];
                    let y = self.f[0].tick(1, r[j]); r[j] = self.f[1].tick(1, y) * sig[3];
                }
                self.f[0].flush(); self.f[1].flush();
            }
            _ => {}
        }
    }
}

/// How a stereo signal is panned: gains for left and right, and what crosses over.
#[derive(Clone, Copy)]
pub enum PanLaw { Mono, Left, Right }
impl PanLaw {
    #[inline]
    pub fn apply(self, g: (f32, f32), l: f32, r: f32) -> (f32, f32) {
        match self { PanLaw::Mono => (l * g.0, l * g.1), PanLaw::Left => (l + r * g.0, r * g.1), PanLaw::Right => (l * g.0, r + l * g.1) }
    }
}
/// The StereoPannerNode rules: equal power for one channel, folding over for two.
pub fn strip_pan(pan: f32, mono: bool) -> ((f32, f32), PanLaw) {
    let pan = pan.clamp(-1.0, 1.0);
    if mono { return (pan_mono(pan), PanLaw::Mono); }
    let x = if pan <= 0.0 { pan + 1.0 } else { pan } * std::f32::consts::FRAC_PI_2;
    ((x.cos(), x.sin()), if pan <= 0.0 { PanLaw::Left } else { PanLaw::Right })
}

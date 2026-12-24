//! Building blocks: band-limited waves, filters, envelopes, noise. The filters use the Web Audio formulas, so sounds match
//! the earlier versions of Musi-Co.
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

pub fn mtof(p: f32) -> f32 { 440.0 * 2f32.powf((p - 69.0) / 12.0) }
pub fn db(x: f32) -> f32 { 10f32.powf(x / 20.0) }

const N: usize = 2048;
const LEVELS: usize = 11;

/// One wave shape at several bandwidths, so high notes do not alias.
pub struct Wave { levels: Vec<Vec<f32>> }

impl Wave {
    /// From harmonic amplitudes (sine parts, starting at the first harmonic), scaled to a peak of 1 like Web Audio does.
    pub fn from_harmonics(amp: impl Fn(usize) -> f32) -> Wave { Self::build(|n| (0.0, amp(n))) }
    pub fn from_cosines(amp: impl Fn(usize) -> f32) -> Wave { Self::build(|n| (amp(n), 0.0)) }

    fn build(amp: impl Fn(usize) -> (f32, f32)) -> Wave {
        let top = N / 2;
        let parts: Vec<(f32, f32)> = (0..=top).map(|n| if n == 0 { (0.0, 0.0) } else { amp(n) }).collect();
        let mut planner = realfft::RealFftPlanner::<f32>::new();
        let c2r = planner.plan_fft_inverse(N);
        let mut levels = Vec::with_capacity(LEVELS);
        let mut scale = 1.0;
        for l in 0..LEVELS {
            let keep = top >> l;
            let mut spec = c2r.make_input_vec();
            for (n, s) in spec.iter_mut().enumerate() {
                if n > 0 && n <= keep && n < top { s.re = parts[n].0 * 0.5; s.im = -parts[n].1 * 0.5; }
            }
            let mut t = vec![0f32; N];
            c2r.process(&mut spec, &mut t).expect("wave size");
            if l == 0 {
                let peak = t.iter().fold(0f32, |a, x| a.max(x.abs()));
                scale = if peak > 1e-9 { 1.0 / peak } else { 1.0 };
            }
            for x in &mut t { *x *= scale; }
            t.push(t[0]);
            levels.push(t);
        }
        Wave { levels }
    }

    /// The table for a note whose phase moves `inc` cycles per sample.
    #[inline]
    pub fn level(&self, inc: f32) -> &[f32] {
        let most = 0.5 / inc.abs().max(1e-6); // harmonics that fit below half the sample rate
        let l = ((N as f32 / 2.0) / most).log2().ceil().clamp(0.0, (LEVELS - 1) as f32) as usize;
        &self.levels[l]
    }
}

#[inline]
pub fn read(t: &[f32], phase: f32) -> f32 {
    let x = phase * N as f32;
    let i = (x as usize).min(N - 1);
    let f = x - i as f32;
    t[i] + (t[i + 1] - t[i]) * f
}

pub struct Waves { pub sine: Arc<Wave>, pub triangle: Arc<Wave>, pub saw: Arc<Wave>, pub square: Arc<Wave>, pub pulse: Arc<Wave>, pub thin: Arc<Wave>, pub organ: Arc<Wave>, pub bell: Arc<Wave> }

pub fn waves() -> &'static Waves {
    static W: OnceLock<Waves> = OnceLock::new();
    W.get_or_init(|| {
        let list = |v: &'static [(usize, f32)]| Wave::from_harmonics(move |n| v.iter().find(|x| x.0 == n).map_or(0.0, |x| x.1));
        let pulse = |w: f32| Wave::from_cosines(move |n| if n < 64 { 2.0 * (n as f32 * PI * w).sin() / (n as f32 * PI) } else { 0.0 });
        let sq = |n: usize| if n % 2 == 1 { 4.0 / (n as f32 * PI) } else { 0.0 };
        Waves {
            sine: Arc::new(Wave::from_harmonics(|n| (n == 1) as u8 as f32)),
            triangle: Arc::new(Wave::from_harmonics(|n| if n % 2 == 1 { 8.0 / (PI * PI * (n * n) as f32) * if n % 4 == 1 { 1.0 } else { -1.0 } } else { 0.0 })),
            saw: Arc::new(Wave::from_harmonics(|n| 2.0 / (n as f32 * PI) * if n % 2 == 1 { 1.0 } else { -1.0 })),
            square: Arc::new(Wave::from_harmonics(sq)),
            pulse: Arc::new(pulse(0.25)),
            thin: Arc::new(pulse(0.1)),
            organ: Arc::new(list(&[(1, 1.0), (2, 0.8), (3, 0.6), (4, 0.45), (6, 0.3), (8, 0.25)])),
            bell: Arc::new(list(&[(1, 1.0), (2, 0.5), (3, 0.15), (5, 0.35), (7, 0.12), (9, 0.2)])),
        }
    })
}

/// None for "noise".
pub fn wave_named(n: &str) -> Option<&'static Arc<Wave>> {
    let w = waves();
    Some(match n {
        "triangle" => &w.triangle,
        "sawtooth" => &w.saw,
        "square" => &w.square,
        "pulse" => &w.pulse,
        "thin pulse" => &w.thin,
        "organ" => &w.organ,
        "bell" => &w.bell,
        "noise" => return None,
        _ => &w.sine,
    })
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Shape { #[default] Low, High, Band, Notch, Peak, LowShelf, HighShelf, All }

impl Shape {
    pub fn named(s: &str) -> Shape {
        match s { "highpass" => Shape::High, "bandpass" => Shape::Band, "notch" => Shape::Notch, _ => Shape::Low }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Coef { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32 }

impl Coef {
    /// `q` is in dB for low and high pass and plain for the others, as in Web Audio.
    pub fn new(shape: Shape, freq: f32, q: f32, gain: f32, sr: f32) -> Coef {
        let f = (freq / sr).clamp(0.0, 0.5);
        if f >= 0.4999 {
            // above everything we can hear: a low pass lets all through, a high pass nothing
            return if matches!(shape, Shape::High | Shape::Band) { Coef::default() } else { Coef { b0: 1.0, ..Default::default() } };
        }
        let f = f.max(1e-5);
        let w = f64::from(f) * std::f64::consts::TAU;
        let (s, c) = w.sin_cos();
        let q = f64::from(q);
        let a = 10f64.powf(f64::from(gain) / 40.0);
        let lin = |q: f64| s / (2.0 * q.max(1e-4));
        let (b0, b1, b2, a0, a1, a2) = match shape {
            Shape::Low => { let al = s / (2.0 * 10f64.powf(q / 20.0)); ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al) }
            Shape::High => { let al = s / (2.0 * 10f64.powf(q / 20.0)); ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al) }
            Shape::Band => { let al = lin(q); (al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al) }
            Shape::Notch => { let al = lin(q); (1.0, -2.0 * c, 1.0, 1.0 + al, -2.0 * c, 1.0 - al) }
            Shape::All => { let al = lin(q); (1.0 - al, -2.0 * c, 1.0 + al, 1.0 + al, -2.0 * c, 1.0 - al) }
            Shape::Peak => { let al = lin(q); (1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a) }
            Shape::LowShelf => {
                let al = s / 2.0 * std::f64::consts::SQRT_2; let r = 2.0 * a.sqrt() * al;
                (a * ((a + 1.0) - (a - 1.0) * c + r), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - r),
                 (a + 1.0) + (a - 1.0) * c + r, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - r)
            }
            Shape::HighShelf => {
                let al = s / 2.0 * std::f64::consts::SQRT_2; let r = 2.0 * a.sqrt() * al;
                (a * ((a + 1.0) + (a - 1.0) * c + r), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - r),
                 (a + 1.0) - (a - 1.0) * c + r, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - r)
            }
        };
        Coef { b0: (b0 / a0) as f32, b1: (b1 / a0) as f32, b2: (b2 / a0) as f32, a1: (a1 / a0) as f32, a2: (a2 / a0) as f32 }
    }

    /// Gain at a frequency, for drawing curves.
    pub fn response(&self, freq: f32, sr: f32) -> f32 {
        let w = TAU * freq / sr;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let n = ((self.b0 + self.b1 * c1 + self.b2 * c2).powi(2) + (self.b1 * s1 + self.b2 * s2).powi(2)).sqrt();
        let d = ((1.0 + self.a1 * c1 + self.a2 * c2).powi(2) + (self.a1 * s1 + self.a2 * s2).powi(2)).sqrt();
        n / d.max(1e-9)
    }
}

/// A stereo filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad { pub c: Coef, z: [[f32; 2]; 2] }

impl Biquad {
    pub fn with(c: Coef) -> Self { Biquad { c, z: [[0.0; 2]; 2] } }
    #[inline]
    pub fn tick(&mut self, ch: usize, x: f32) -> f32 {
        let (c, z) = (&self.c, &mut self.z[ch]);
        let y = c.b0 * x + z[0];
        z[0] = c.b1 * x - c.a1 * y + z[1];
        z[1] = c.b2 * x - c.a2 * y;
        y
    }
    /// Clears what is left in the filter when it is too small to hear (tiny numbers slow the processor down).
    #[inline]
    pub fn flush(&mut self) {
        for z in self.z.iter_mut().flatten() {
            if z.abs() < 1e-15 || !z.is_finite() { *z = 0.0; }
        }
    }
}

/// White noise.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u32);
impl Rng {
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
    pub fn unit(&mut self) -> f32 { self.next() * 0.5 + 0.5 }
}

/// How much of a step an exponential approach covers in one sample.
#[inline]
pub fn approach(tau: f32, sr: f32) -> f32 { 1.0 - (-1.0 / (tau.max(1e-5) * sr)).exp() }

/// Attack in a line, then an exponential fall to the sustain level, then an exponential release.
#[derive(Clone, Copy, Debug, Default)]
pub struct Adsr { v: f32, peak: f32, sus: f32, da: f32, kd: f32, kr: f32, stage: u8 }

impl Adsr {
    pub fn new(a: f32, d: f32, s: f32, peak: f32, sr: f32) -> Adsr {
        Adsr { v: 0.0, peak, sus: peak * s, da: peak / (a.max(0.001) * sr), kd: approach(d.max(0.005) / 3.0, sr), kr: 0.0, stage: 0 }
    }
    pub fn release(&mut self, r: f32, sr: f32) { self.kr = approach(r.max(0.005) / 4.0, sr); self.stage = 2; }
    #[inline]
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            0 => { self.v += self.da; if self.v >= self.peak { self.v = self.peak; self.stage = 1; } }
            1 => self.v += (self.sus - self.v) * self.kd,
            _ => self.v -= self.v * self.kr,
        }
        self.v
    }
    pub fn silent(&self) -> bool { self.stage > 0 && self.v < 2e-5 && (self.stage == 2 || self.sus < 2e-5) }
}

/// Reads a delay line `d` samples back.
#[inline]
pub fn tap(buf: &[f32], w: usize, d: f32) -> f32 {
    let n = buf.len();
    let i = d as usize;
    let f = d - i as f32;
    let a = buf[(w + n - i % n) % n];
    let b = buf[(w + n - (i + 1) % n) % n];
    a + (b - a) * f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_pass_and_cut() {
        let sr = 48000.0;
        let lp = Coef::new(Shape::Low, 1000.0, 0.0, 0.0, sr);
        assert!((lp.response(50.0, sr) - 1.0).abs() < 0.02 && lp.response(10000.0, sr) < 0.02);
        let pk = Coef::new(Shape::Peak, 1000.0, 1.0, 6.0, sr);
        assert!((pk.response(1000.0, sr) - db(6.0)).abs() < 0.02);
        let ls = Coef::new(Shape::LowShelf, 100.0, 1.0, -12.0, sr);
        assert!((ls.response(5.0, sr) - db(-12.0)).abs() < 0.02 && (ls.response(8000.0, sr) - 1.0).abs() < 0.02);
    }
    #[test]
    fn high_notes_have_no_harmonics_above_the_limit() {
        let inc = 0.2; // a note with room for two harmonics only
        let t = waves().saw.level(inc);
        // correlate with the 4th harmonic: must be gone
        let h4: f32 = (0..2048).map(|i| t[i] * (TAU * 4.0 * i as f32 / 2048.0).sin()).sum::<f32>() / 1024.0;
        assert!(h4.abs() < 1e-3);
    }
}

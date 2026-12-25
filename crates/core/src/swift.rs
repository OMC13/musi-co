//! The note check of Voice Live: SwiftF0 (MIT licence, see data/SWIFTF0-LICENSE), a small network that hears which note a
//! voice sings. It is slower than the listener's own reader but does not mistake octaves. Runs in a thread of its own.
use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

/// Samples a reading looks at, at 16 kHz, and frames in it.
pub const WINDOW: usize = 2048;
const HOP: usize = 256;
const T: usize = WINDOW / HOP;
/// Bands of the picture it sees, and notes it can answer.
const F: usize = 128;
const NOTES: usize = 95;
const SR: f32 = 16000.0;
static DATA: &[u8] = include_bytes!("../data/swiftf0.bin");

/// A layer: `o` outputs from `i` inputs, a kernel of `kf` bands (`dil` apart) and `kt` frames.
struct Conv { o: usize, i: usize, kf: usize, kt: usize, dil: usize, top: usize, w: Vec<f32>, b: Vec<f32> }
/// Values of `c` channels, by channel, frame and band.
struct Grid { f: usize, v: Vec<f32> }
struct Spec { n: usize, fft: Arc<dyn RealToComplex<f32>>, win: Vec<f32>, bands: Vec<(u32, u32, f32)> }
pub struct Swift { specs: Vec<Spec>, convs: Vec<Conv>, time: Vec<f32>, freq: Vec<Complex32> }

impl Conv {
    fn run(&self, x: &Grid, out: usize) -> Grid {
        let mut v = vec![0f32; self.o * T * out];
        for o in 0..self.o { for t in 0..T {
            let y = &mut v[(o * T + t) * out..][..out];
            y.fill(self.b[o]);
            for i in 0..self.i { for kt in 0..self.kt {
                let Some(s) = (t + kt).checked_sub(self.kt / 2).filter(|s| *s < T) else { continue };
                let row = &x.v[(i * T + s) * x.f..][..x.f];
                for kf in 0..self.kf {
                    // band f of the output reads band f + at - top
                    let w = self.w[((o * self.i + i) * self.kf + kf) * self.kt + kt];
                    let at = kf * self.dil;
                    let from = self.top.saturating_sub(at);
                    let first = from + at - self.top;
                    let n = (out - from).min(x.f.saturating_sub(first));
                    for (y, x) in y[from..from + n].iter_mut().zip(&row[first..]) { *y += w * x; }
                }
            } }
        } }
        Grid { f: out, v }
    }
}
fn relu(mut g: Grid) -> Grid { for x in &mut g.v { *x = x.max(0.0); } g }
fn plus(mut a: Grid, b: &Grid) -> Grid { for (a, b) in a.v.iter_mut().zip(&b.v) { *a += b; } a }

impl Default for Swift { fn default() -> Self { Self::new() } }
impl Swift {
    pub fn new() -> Swift {
        let mut at = 0;
        let mut word = || { let b = DATA[at..at + 4].try_into().unwrap(); at += 4; b };
        const SHAPES: [[usize; 6]; 18] = [[12, 3, 3, 3, 1, 1], [12, 12, 7, 3, 1, 3], [12, 12, 7, 3, 1, 3], [12, 12, 7, 1, 17, 51], [12, 12, 7, 1, 17, 51], [12, 12, 5, 1, 27, 54], [12, 12, 5, 1, 27, 54], [12, 12, 3, 1, 40, 40], [12, 12, 3, 1, 40, 40],
            [12, 12, 3, 1, 48, 48], [12, 12, 3, 1, 48, 48], [12, 12, 7, 3, 2, 6], [12, 12, 7, 3, 2, 6], [4, 12, 3, 3, 1, 1], [4, 4, 5, 1, 1, 2], [1, 4, 1, 1, 1, 0], [16, 5, 1, 3, 1, 0], [1, 16, 1, 1, 1, 0]];
        let convs = SHAPES.map(|[o, i, kf, kt, dil, top]| Conv { o, i, kf, kt, dil, top, w: (0..o * i * kf * kt).map(|_| f32::from_le_bytes(word())).collect(), b: (0..o).map(|_| f32::from_le_bytes(word())).collect() }).into();
        let mut pl = RealFftPlanner::new();
        let specs = [1024, 2048, 512].map(|n| {
            let k = u32::from_le_bytes(word());
            let to: Vec<u32> = (0..k).map(|_| u32::from_le_bytes(word())).collect();
            Spec { n, fft: pl.plan_fft_forward(n), win: (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect(), bands: to.into_iter().map(|i| (i / F as u32, i % F as u32, f32::from_le_bytes(word()))).collect() }
        }).into();
        Swift { specs, convs, time: vec![0.0; 2048], freq: vec![Complex32::default(); 1025] }
    }
    /// The pitch (Hz) and how sure it is (0 to 1), for each frame of 16 ms. The last frame hears only half of itself.
    pub fn hear(&mut self, x: &[f32; WINDOW]) -> [(f32, f32); T] {
        let mut g = Grid { f: F, v: vec![0.0; 3 * T * F] };
        for (c, s) in self.specs.iter().enumerate() { for t in 0..T {
            for i in 0..s.n { self.time[i] = (t * HOP + i).checked_sub(s.n / 2).and_then(|k| x.get(k)).map_or(0.0, |v| v * s.win[i]); }
            let _ = s.fft.process(&mut self.time[..s.n], &mut self.freq[..s.n / 2 + 1]);
            let row = &mut g.v[(c * T + t) * F..][..F];
            for (bin, band, w) in &s.bands { row[*band as usize] += self.freq[*bin as usize].norm() * w; }
            for v in row { *v = (*v + 1e-8).ln(); }
        } }
        let mean: [f32; T] = std::array::from_fn(|t| (0..3).map(|c| g.v[(c * T + t) * F..][..F].iter().sum::<f32>()).sum::<f32>() / (3 * F) as f32);
        let c = &self.convs;
        let mut y = relu(c[0].run(&g, F));
        for k in (1..13).step_by(2) { let z = relu(c[k].run(&y, F)); y = relu(plus(c[k + 1].run(&z, F), &y)); }
        let cut = Grid { f: 96, v: y.v.chunks(F).flat_map(|r| &r[..96]).copied().collect() };
        let y = relu(c[13].run(&cut, NOTES));
        let notes = c[15].run(&y, NOTES);
        let top: Vec<f32> = c[14].run(&y, NOTES).v.chunks(NOTES).map(|r| r.iter().copied().fold(f32::MIN, f32::max)).chain(mean).collect();
        let sure = c[17].run(&relu(c[16].run(&Grid { f: 1, v: top }, 1)), 1);
        std::array::from_fn(|t| {
            let r = &notes.v[t * NOTES..][..NOTES];
            let k = (0..NOTES).fold(0, |a, b| if r[b] > r[a] { b } else { a });
            let (mut p, mut all) = (0.0, 0.0);
            for i in k.saturating_sub(1)..=(k + 1).min(NOTES - 1) { let e = (r[i] - r[k]).exp(); all += e; p += e * (3.847_484_5 + i as f32 * (7.646_712 - 3.847_484_5) / 94.0); }
            ((p / all).exp(), 1.0 / (1.0 + (-sure.v[t]).exp()))
        })
    }
}

/// A piece of the voice for the check, and what it heard: the note, how sure, and which of the samples sent it is about.
pub const PIECE: usize = 64;
#[derive(Clone, Copy, Debug)]
pub struct Heard { pub m: f32, pub sure: f32, pub at: u64 }
/// The audio thread's end. The thread behind it ends when this is thrown away.
pub struct Check { pub to: Producer<[f32; PIECE]>, pub from: Consumer<Heard> }
impl Check {
    /// `sr`: samples a second of what will be sent.
    pub fn start(sr: f32) -> Option<Check> {
        let (to, mut rx) = RingBuffer::<[f32; PIECE]>::new(128);
        let (mut tx, from) = RingBuffer::new(32);
        std::thread::Builder::new().name("note check".into()).spawn(move || {
            let mut net = Swift::new();
            let (mut win, mut fresh, mut got, mut pos, mut prev) = (Box::new([0f32; WINDOW]), 0, 0u64, 0f32, 0f32);
            let step = sr / SR;
            while !rx.is_abandoned() {
                let mut any = false;
                while let Ok(p) = rx.pop() {
                    any = true;
                    // to 16 kHz: a straight line between samples does, since nothing above 4 kHz is left in it
                    let mut y = [0f32; PIECE * 3];
                    let mut n = 0;
                    while pos <= (PIECE - 1) as f32 && n < y.len() {
                        let i = pos.floor();
                        let (a, b) = (if i < 0.0 { prev } else { p[i as usize] }, p[((i + 1.0) as usize).min(PIECE - 1)]);
                        y[n] = a + (b - a) * (pos - i); n += 1; pos += step;
                    }
                    pos -= PIECE as f32; prev = p[PIECE - 1];
                    win.copy_within(n.., 0); win[WINDOW - n..].copy_from_slice(&y[..n]);
                    fresh += n; got += PIECE as u64;
                }
                if fresh >= HOP {
                    fresh = 0;
                    // a quiet room is not worth the work
                    let e = win[WINDOW / 2..].iter().map(|x| x * x).sum::<f32>() / (WINDOW / 2) as f32;
                    if e > 1e-8 {
                        // the newest frame that has most of its sound
                        let (f, sure) = net.hear(&win)[T - 2];
                        let ago = ((2 * HOP) as f32 * step) as u64;
                        let _ = tx.push(Heard { m: 69.0 + 12.0 * (f / 440.0).log2(), sure, at: got.saturating_sub(ago) });
                    }
                }
                if !any { std::thread::sleep(std::time::Duration::from_millis(4)); }
            }
        }).ok()?;
        Some(Check { to, from })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same sounds through the original model (ONNX Runtime) gave these.
    #[test]
    fn answers_as_the_original() {
        let mut s = Swift::new();
        for (f0, want) in WANT {
            let mut r = 7u32;
            let mut hiss = || { r = r.wrapping_mul(1664525).wrapping_add(1013904223); ((r >> 8) as f32 / 8388608.0 - 1.0) * 0.004 };
            let x: [f32; WINDOW] = std::array::from_fn(|i| hiss() + (1..6).map(|k| 0.2 / k as f32 * (std::f64::consts::TAU * f0 * f64::from(k) * i as f64 / 16000.0).sin() as f32).sum::<f32>());
            let t = std::time::Instant::now();
            let y = s.hear(&x);
            println!("{f0} Hz: {:?} and {:?} in {:.1} ms", y[3], y[6], t.elapsed().as_secs_f64() * 1000.0);
            for (k, w) in [(6, want[0]), (3, want[1])] { assert!((y[k].0 / w.0 - 1.0).abs() < 2e-3 && (y[k].1 - w.1).abs() < 0.01, "{f0} Hz frame {k}: {:?}, not {w:?}", y[k]); }
        }
    }
    const WANT: [(f64, [(f32, f32); 2]); 4] = [(82.4, [(82.4679, 0.90835), (82.4079, 0.97529)]),(110.0, [(110.2569, 0.99264), (109.7628, 0.99443)]),(220.0, [(220.1942, 0.95872), (220.3787, 0.96736)]),(523.25, [(524.7957, 0.93667), (523.6689, 0.96638)])];
}

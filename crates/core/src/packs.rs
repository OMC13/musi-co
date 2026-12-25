//! The built-in sample packs. Every sound is made here from formulas when it is first needed, so there is nothing to
//! download and nothing copyrighted. Folders of the installed Musi-Co are used when they are there (see `Roots`).
use crate::dsp::{Biquad, Coef, Rng, Shape};
use crate::sample::Sample;
use std::f32::consts::{PI, TAU};

const SR: f32 = 44100.0;
type Y = Vec<f32>;

fn ns(sec: f32) -> usize { (sec * SR) as usize }
fn gen_t(sec: f32, f: impl Fn(f32) -> f32) -> Y { (0..ns(sec)).map(|i| f(i as f32 / SR)).collect() }
fn noise(n: usize, seed: u32) -> Y { let mut r = Rng((seed + 1).wrapping_mul(2_654_435_761) | 1); for _ in 0..8 { r.next(); } (0..n).map(|_| r.next()).collect() }
fn env(t: f32, decay: f32, attack: f32) -> f32 { (t / attack).min(1.0) * (-t * decay).exp() }
fn e(t: f32, decay: f32) -> f32 { env(t, decay, 0.001) }
fn mtof(m: f32) -> f32 { crate::dsp::mtof(m) }
fn mul(mut y: Y, f: impl Fn(f32) -> f32) -> Y { for (i, x) in y.iter_mut().enumerate() { *x *= f(i as f32 / SR); } y }
fn add(mut a: Y, b: &[f32], g: f32) -> Y { for (x, y) in a.iter_mut().zip(b) { *x += y * g; } a }
fn hiss(sec: f32, seed: u32, f: impl Fn(f32) -> f32) -> Y { mul(noise(ns(sec), seed), f) }
fn hit(sec: f32, seed: u32, decay: f32) -> Y { hiss(sec, seed, |t| e(t, decay)) }
/// A sine whose frequency is given over time.
fn osc(sec: f32, f: impl Fn(f32) -> f32) -> Y { let mut p = 0f64; (0..ns(sec)).map(|i| { p += f64::from(f(i as f32 / SR) / SR); ((p.fract() as f32) * TAU).sin() }).collect() }
fn sweep(sec: f32, f0: f32, f1: f32, rate: f32) -> Y { osc(sec, |t| f1 + (f0 - f1) * (-t * rate).exp()) }
fn sins(sec: f32, fs: &[(f32, f32)]) -> Y { gen_t(sec, |t| fs.iter().map(|(f, a)| (TAU * f * t).sin() * a).sum()) }

// filters: gentle ones for low and high pass, a bell for the rest
fn hp(y: Y, f: f32) -> Y { let lo = lp(y.clone(), f); add(y, &lo, -1.0) }
fn lp(mut y: Y, f: f32) -> Y { let g = (PI * (f / SR).min(0.49)).tan(); let k = g / (1.0 + g); let mut s = 0.0; for x in &mut y { let v = (*x - s) * k; let o = v + s; s = o + v; *x = o; } y }
fn bell(mut y: Y, f: f32, db: f32, q: f32) -> Y { let mut b = Biquad::with(Coef::new(Shape::Peak, f, q, db, SR)); for x in &mut y { *x = b.tick(0, *x); } y }
fn drive(mut y: Y, db: f32) -> Y { let g = crate::dsp::db(db); for x in &mut y { *x = (*x * g).tanh(); } y }
fn rate(mut y: Y, sr: f32) -> Y { for _ in 0..2 { let mut b = Biquad::with(Coef::new(Shape::Low, sr * 0.46, 0.0, 0.0, SR)); for x in &mut y { *x = b.tick(0, *x); } } y }
fn room(y: Y, size: f32, wet: f32) -> Y {
    let fb = size * 0.28 + 0.7;
    let mut out = vec![0f32; y.len()];
    for n in [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617] {
        let (mut b, mut last) = (vec![0f32; n], 0.0);
        for (i, x) in y.iter().enumerate() { let o = b[i % n]; last = o * 0.8 + last * 0.2; b[i % n] = x * 0.015 + last * fb; out[i] += o; }
    }
    for n in [556, 441, 341, 225] {
        let mut b = vec![0f32; n];
        for (i, x) in out.iter_mut().enumerate() { let o = b[i % n]; b[i % n] = *x + o * 0.5; *x = o - *x; }
    }
    y.iter().zip(&out).map(|(a, b)| a * (1.0 - wet * 0.5) * 2.0 + b * wet * 3.0).collect()
}
fn chorus(y: Y) -> Y { (0..y.len()).map(|i| { let d = (0.007 + 0.0011 * (TAU * 0.6 * i as f32 / SR).sin()) * SR; let p = i as f32 - d; let w = if p < 1.0 { 0.0 } else { let k = p as usize; y[k] + (y[k + 1] - y[k]) * (p - k as f32) }; y[i] * 0.65 + w * 0.35 }).collect() }

// ---- drums
fn kick(seed: u32, f0: f32, f1: f32, rate: f32, dec: f32, click: f32, sec: f32) -> Y {
    let mut y = mul(sweep(sec, f0, f1, rate), |t| e(t, dec));
    for (x, n) in y.iter_mut().zip(noise(240, seed)) { *x += n * click; }
    y
}
fn snare(seed: u32, tone: f32, ndec: f32, tdec: f32, sec: f32, cut: f32) -> Y { hp(add(hit(sec, seed, ndec), &gen_t(sec, |t| (TAU * tone * t).sin() * e(t, tdec)), 0.5), cut) }
fn clap(seed: u32, sec: f32, tail: f32, f: f32) -> Y {
    let y = hiss(sec, seed, |t| [0.0, 0.011, 0.023, 0.034].iter().enumerate().filter(|(_, d)| t >= **d).map(|(k, d)| (-(t - d) * if k < 3 { 70.0 } else { tail }).exp()).sum());
    hp(bell(y, f, 9.0, 0.8), 400.0)
}
fn hat(seed: u32, sec: f32, dec: f32, cut: f32) -> Y { hp(hit(sec, seed, dec), cut) }
fn tone(f: f32, sec: f32, dec: f32, harm: &[f32], seed: u32, nz: f32) -> Y {
    let y = gen_t(sec, |t| harm.iter().enumerate().map(|(i, h)| (TAU * f * h * t).sin() / (i + 1) as f32).sum());
    mul(add(y, &hit(sec, seed, dec * 4.0), nz), |t| e(t, dec))
}
fn b808(f: f32, sec: f32, dec: f32, d: f32) -> Y { sweep(sec, f + 60.0, f, 35.0).iter().enumerate().map(|(i, x)| (d * x).tanh() * env(i as f32 / SR, dec, 0.002)).collect() }
fn riser() -> Y {
    let y = hiss(2.0, 9, |t| (t / 2.0).powi(2)); let n = y.len() / 8;
    (0..8).flat_map(|i| { let c = (150.0 * 2f32.powi(i)).min(16000.0); lp(hp(y[i as usize * n..(i as usize + 1) * n].to_vec(), c * 0.6), (c * 1.8).min(19000.0)) }).collect()
}
fn impact() -> Y { add(mul(sweep(2.5, 120.0, 30.0, 6.0), |t| e(t, 2.0)), &lp(hit(2.5, 10, 3.0), 2000.0), 0.5) }
fn doum() -> Y { add(mul(sweep(0.7, 140.0, 90.0, 18.0), |t| e(t, 5.5)), &hit(0.7, 21, 60.0), 0.15) }
fn tak(seed: u32, f: f32) -> Y { add(mul(sins(0.18, &[(f, 1.0), (f * 1.52, 0.6), (f * 2.3, 0.4)]), |t| e(t, 38.0)), &hit(0.18, seed, 90.0), 0.8) }
fn ka() -> Y { hp(bell(hit(0.12, 23, 55.0), 2400.0, 8.0, 1.2), 900.0) }
fn roll() -> Y { let h: Vec<_> = (0..12).map(|i| { let d = i as f32 * 0.045; (d, tak(30 + i, 700.0 + 25.0 * (i % 3) as f32), (0.5 + 0.5 * (i % 2) as f32) * (0.4 + 0.6 * d / 0.5)) }).collect(); place(0.6, &h) }
fn bendir() -> Y { add(mul(sweep(1.2, 95.0, 70.0, 10.0), |t| e(t, 3.5)), &lp(hp(hit(1.2, 24, 4.0), 1100.0), 3000.0), 0.35) }
fn riq() -> Y {
    let j = sins(0.45, &[(4200.0, 0.25), (5600.0, 0.25), (7100.0, 0.25), (8900.0, 0.25)]); let n = noise(j.len(), 25);
    add(j.iter().zip(&n).enumerate().map(|(i, (x, n))| x * e(i as f32 / SR, 9.0) * (1.0 + 0.3 * n)).collect(), &hat(25, 0.45, 12.0, 6000.0), 0.3)
}
fn shaker() -> Y { hp(hiss(0.18, 26, |t| (PI * (t / 0.12).min(1.0)).sin().powi(2)), 5000.0) }
fn ride(seed: u32) -> Y {
    let y = gen_t(1.6, |t| [3150.0, 4730.0, 5911.0, 7340.0, 8800.0].iter().enumerate().map(|(i, f)| (TAU * f * t + i as f32).sin()).sum::<f32>() / 5.0 * 0.6);
    mul(add(y, &hp(noise(ns(1.6), seed), 6000.0), 0.4), |t| e(t, 2.5))
}
fn crash(seed: u32) -> Y { hp(hit(2.4, seed, 1.6), 3500.0) }
fn vinyl_snare() -> Y { drive(lp(snare(31, 200.0, 11.0, 22.0, 0.4, 150.0), 7000.0), 6.0) }

// ---- notes and loops
fn place(sec: f32, hits: &[(f32, Y, f32)]) -> Y { let mut y = vec![0f32; ns(sec)]; for (at, x, g) in hits { for (o, v) in y.iter_mut().skip(ns(*at)).zip(x) { *o += v * g; } } y }
fn beat(bpm: f32, beats: f32, pat: Vec<(f32, &Y, f32)>) -> Y { let s = 60.0 / bpm; place(beats * s, &pat.into_iter().map(|(b, x, g)| (b * s, x.clone(), g)).collect::<Vec<_>>()) }
/// Band-limited saw or square with vibrato (cents).
fn reed_osc(square: bool, f: f32, sec: f32, vib: f32, vr: f32, det: f32, ph0: f32) -> Y {
    let n = ((16000.0 / f.max(20.0)) as usize).clamp(1, 60); let mut p = ph0 / TAU;
    (0..ns(sec)).map(|i| {
        let t = i as f32 / SR; p = (p + f * 2f32.powf((det + vib * (TAU * vr * t).sin()) / 1200.0) / SR).fract();
        (1..=n).step_by(1 + square as usize).map(|k| (k as f32 * p * TAU).sin() / k as f32).sum::<f32>() * if square { 0.8 } else { 0.6 }
    }).collect()
}
fn saw(f: f32, sec: f32) -> Y { reed_osc(false, f, sec, 0.0, 5.5, 0.0, 0.0) }
fn shape(t: f32, a: f32, d: f32, s: f32, len: f32, r: f32) -> f32 { (if t < a { t / a } else { s + (1.0 - s) * (-(t - a) / d).exp() }) * (1.0 - ((t - (len - r)) / r).clamp(0.0, 1.0)) }
fn guitar(root: f32, iv: &[f32], sec: f32, mute: bool, gain: f32) -> Y {
    let mut y = vec![0f32; ns(sec)];
    for (i, v) in iv.iter().enumerate() { y = add(y, &reed_osc(false, mtof(root + v), sec, 0.0, 5.5, (i as f32 - 1.0) * 6.0, 0.0), 1.0); }
    let y = mul(add(y, &hit(sec, 50, 120.0), 0.6), |t| env(t, if mute { 18.0 } else { 1.6 }, 0.003));
    let y = lp(drive(hp(y, 90.0), gain), if mute { 1500.0 } else { 4800.0 });
    bell(bell(y, 1100.0, 4.0, 0.8), 350.0, -4.0, 1.0)
}
fn bass(m: f32) -> Y { let f = mtof(m); lp(add(mul(add(sins(0.9, &[(f, 1.0)]), &saw(f, 0.9), 0.35), |t| env(t, 3.0, 0.004)), &hit(0.9, 51, 150.0), 0.15), 1800.0) }
fn upright(m: f32) -> Y {
    let f = mtof(m); let y = mul(sins(1.2, &[(f, 1.0), (f * 2.0, 0.4), (f * 3.0, 0.12)]), |t| env(t, 3.2, 0.006));
    lp(add(add(y, &mul(sweep(1.2, f * 3.0, f, 60.0), |t| e(t, 40.0)), 0.5), &hit(1.2, 52, 90.0), 0.1), 1400.0)
}
fn epiano(notes: &[f32], sec: f32, lofi: bool) -> Y {
    let y = gen_t(sec, |t| notes.iter().enumerate().map(|(i, m)| { let w = TAU * mtof(*m) * t; (w + w.sin() * 2.2 * (-t * 2.5).exp()).sin() * (-t * (0.9 + i as f32 * 0.05)).exp() * (1.0 + 0.15 * (TAU * 4.5 * t).sin()) }).sum::<f32>() * (t / 0.004).min(1.0));
    let y = chorus(y); if lofi { drive(rate(lp(y, 3200.0), 11025.0), 4.0) } else { y }
}
fn strings(notes: &[f32]) -> Y {
    let mut y = vec![0f32; ns(3.2)];
    for m in notes { for d in [-9.0, 0.0, 8.0] { y = add(y, &reed_osc(false, mtof(*m), 3.2, 10.0, 5.2 + d * 0.02, d, d), 1.0); } }
    room(bell(lp(mul(y, |t| shape(t, 0.6, 0.6, 0.85, 3.2, 0.6)), 5200.0), 450.0, 3.0, 1.0), 0.7, 0.35)
}
fn pizz(m: f32) -> Y { let f = mtof(m); let y = mul(add(sins(0.6, &[(f, 1.0)]), &saw(f, 0.6), 0.6), |t| env(t, 9.0, 0.002)); room(bell(lp(y, 2600.0), 500.0, 5.0, 1.4), 0.5, 0.25) }
fn timpani(m: f32, sec: f32, seed: u32) -> Y {
    let f = mtof(m); let y = gen_t(sec, |t| [(1.0, 1.0, 1.4), (1.5, 0.5, 2.2), (1.98, 0.3, 3.0), (2.44, 0.2, 4.0)].iter().map(|(r, a, d)| (TAU * f * r * t).sin() * a * (-t * d).exp()).sum::<f32>() * (t / 0.003).min(1.0));
    room(lp(add(y, &hit(sec, seed, 35.0), 0.35), 3000.0), 0.8, 0.3)
}
fn harp() -> Y {
    let h: Vec<_> = [55, 57, 59, 60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83, 84].iter().enumerate().map(|(i, m)| { let f = mtof(*m as f32); (i as f32 * 0.045, mul(sins(2.0, &[(f, 1.0), (f * 2.0, 0.3)]), |t| env(t, 2.5, 0.002)), 0.5) }).collect();
    room(place(2.8, &h), 0.7, 0.3)
}
fn orch_hit() -> Y {
    let mut y = vec![0f32; ns(1.6)];
    for m in [48.0, 55.0, 60.0, 64.0, 67.0, 72.0] { for d in [-7.0, 7.0] { y = add(y, &reed_osc(false, mtof(m), 1.6, 0.0, 5.5, d, 0.0), 1.0); } }
    let y = add(add(mul(y, |t| env(t, 3.2, 0.004)), &kick(58, 90.0, 40.0, 12.0, 4.0, 0.6, 1.6), 1.5), &hit(1.6, 58, 8.0), 0.4);
    room(lp(y, 7000.0), 0.85, 0.4)
}
fn triangle() -> Y { room(gen_t(2.5, |t| [(3800.0, 1.0), (5650.0, 1.4), (7900.0, 2.0), (10300.0, 2.6)].iter().map(|(f, d)| (TAU * f * t).sin() * (-t * d).exp()).sum::<f32>() / 3.0 * (t / 0.001).min(1.0)), 0.5, 0.2) }
fn snare_roll() -> Y { let h: Vec<_> = (0..44).map(|i| (i as f32 / 28.0, snare(60 + i, 190.0, 30.0, 40.0, 0.12, 300.0), 0.35 + 0.65 * i as f32 / 44.8)).collect(); room(place(1.9, &h), 0.4, 0.2) }
fn brush() -> Y { lp(hp(hiss(0.5, 61, |t| (PI * (t / 0.4).min(1.0)).sin().abs().powf(1.5) * 0.7), 1500.0), 9000.0) }
fn vibes(m: f32) -> Y { let f = mtof(m); room(gen_t(2.5, |t| ((TAU * f * t).sin() + 0.25 * (TAU * f * 4.0 * t).sin() * (-t * 3.0).exp()) * (-t * 1.3).exp() * (1.0 + 0.3 * (TAU * 5.0 * t).sin()) * (t / 0.002).min(1.0)), 0.5, 0.2) }
fn crackle(sec: f32, seed: u32) -> Y {
    let n = ns(sec); let mut r = Rng(seed * 7919 + 1); let mut y = vec![0f32; n];
    for _ in 0..(sec * 40.0) as usize { let at = (r.unit() * (n - 50) as f32) as usize; let g = r.next(); for k in 0..30 { y[at + k] += g * (-(k as f32) / 5.0).exp() * 0.5; } }
    add(lp(y, 7000.0), &hp(lp(noise(n, seed + 1), 5000.0), 800.0), 0.04)
}
fn lofi(y: Y) -> Y { drive(rate(lp(y, 6000.0), 12000.0), 3.0) }
fn china(seed: u32) -> Y {
    let y = mul(hp(bell(noise(ns(1.6), seed), 4200.0, 10.0, 2.0), 2500.0), |t| e(t, 2.2));
    drive(add(y, &mul(sins(1.6, &[(2900.0, 0.333), (3610.0, 0.333), (4470.0, 0.333)]), |t| e(t, 3.0)), 0.3), 6.0)
}
fn metal_kick() -> Y { let y = kick(67, 190.0, 52.0, 40.0, 11.0, 0.9, 0.35); add(y, &hp(hit(0.01, 67, 300.0), 3000.0), 1.2) }
fn drill_808(m1: f32, m2: f32, sec: f32, at: f32) -> Y {
    let (a, b) = (mtof(m1), mtof(m2));
    lp(osc(sec, |t| a + (b - a) * ((t - at) / 0.08).clamp(0.0, 1.0) + 50.0 * (-t * 40.0).exp()).iter().enumerate().map(|(i, x)| (2.0 * x).tanh() * env(i as f32 / SR, 1.2, 0.002)).collect(), 5000.0)
}
fn drill_snare(seed: u32) -> Y { bell(add(snare(seed, 240.0, 20.0, 35.0, 0.3, 400.0), &mul(sins(0.3, &[(330.0, 1.0)]), |t| e(t, 18.0)), 0.4), 1800.0, 5.0, 1.0) }

// ---- Tunisia
fn tn_doum() -> Y { add(add(mul(sweep(0.75, 150.0, 92.0, 22.0), |t| e(t, 5.0)), &mul(sweep(0.75, 240.0, 150.0, 22.0), |t| e(t, 9.0)), 0.25), &hit(0.75, 70, 70.0), 0.18) }
fn tn_tek(f: f32) -> Y { bell(add(mul(sins(0.16, &[(f, 1.0), (f * 1.48, 0.7), (f * 2.21, 0.45)]), |t| e(t, 42.0)), &hit(0.16, 71, 95.0), 0.9), 3200.0, 4.0, 1.0) }
fn tn_sak() -> Y { hp(bell(hit(0.1, 72, 70.0), 2800.0, 9.0, 1.4), 1200.0) }
fn tbal() -> Y { lp(add(mul(sweep(1.0, 110.0, 62.0, 14.0), |t| e(t, 4.2)), &hit(1.0, 73, 45.0), 0.3), 2500.0) }
fn tbal_stick() -> Y { bell(hp(add(hit(0.2, 74, 60.0), &mul(sins(0.2, &[(900.0, 1.0)]), |t| e(t, 50.0)), 0.6), 600.0), 2200.0, 6.0, 1.0) }
fn clack(seed: u32) -> Y { hp(add(mul(sins(0.16, &[(2900.0, 0.25), (4300.0, 0.25), (6100.0, 0.25), (7900.0, 0.25)]), |t| e(t, 45.0)), &hit(0.16, seed, 120.0), 0.7), 1500.0) }
fn tar() -> Y { let j = mul(bell(hp(noise(ns(0.9), 77), 5000.0), 8200.0, 8.0, 2.0), |t| e(t, 7.0)); add(mul(sweep(0.9, 180.0, 120.0, 18.0), |t| e(t, 6.0) * 0.8), &j, 0.5) }
fn reed(m: f32, sec: f32, kind: &str) -> Y {
    let f = mtof(m);
    if kind == "gasba" {
        let y = gen_t(sec, |t| (1..5).map(|k| { let k = k as f32; (TAU * f * k * t + (TAU * 5.2 * t).sin() * 0.02 * k).sin() / (k * k) }).sum());
        let y = add(y, &hp(lp(noise(ns(sec), 78), (f * 4.0).min(9000.0)), f * 0.8), 0.55);
        return room(mul(y, |t| shape(t, 0.09, 0.3, 0.85, sec, 0.2)), 0.4, 0.2);
    }
    let y = if kind == "mezwed" {
        // a grace note from above, then a quick mordent
        let mut p = 0f32;
        (0..ns(sec)).map(|i| { let t = i as f32 / SR; let g = if t < 0.04 { 2.0 } else if t > 0.09 && t < 0.12 { -1.0 } else { 0.0 }; p = (p + f * 2f32.powf(g / 12.0) / SR).fract(); (1..40).map(|k| (k as f32 * p * TAU).sin() / k as f32).sum::<f32>() * 0.6 * (1.0 + 0.05 * (TAU * 6.0 * t).sin()) }).collect()
    } else { mul(add(reed_osc(true, f, sec, 14.0, 6.0, 0.0, 0.0), &reed_osc(true, f, sec, 14.0, 6.1, 7.0, 0.0), 1.0), |_| 0.5) };
    let y = y.iter().enumerate().map(|(i, x)| (1.8 * x).tanh() * shape(i as f32 / SR, 0.025, 0.2, 0.9, sec, 0.12)).collect();
    let form = if kind == "mezwed" { 1300.0 } else { 2200.0 };
    room(hp(lp(bell(bell(y, form, 10.0, 2.5), form * 2.1, 6.0, 3.0), 7000.0), 200.0), 0.35, 0.18)
}
fn mezwed_riff() -> Y {
    let s = 60.0 / 110.0; let mut at = 0.0;
    let h: Vec<_> = [(62, 0.25), (63, 0.25), (66, 0.5), (67, 0.25), (66, 0.25), (63, 0.25), (62, 0.75)].iter().map(|(m, d)| { let r = (at, reed(*m as f32, d * s + 0.08, "mezwed"), 0.8); at += d * s; r }).collect();
    place(at + 0.5, &h)
}

type Entry = (&'static str, fn() -> Y);
pub const PACKS: &[(&str, &[Entry])] = &[
    ("Musi Arabic Perc", &[("Bendir", bendir), ("Darbuka Doum", doum), ("Darbuka Ka", ka), ("Darbuka Roll", roll), ("Darbuka Tak", || tak(22, 720.0)), ("Darbuka Tak Hi", || tak(29, 860.0)),
        ("Finger Snap", || bell(hit(0.08, 34, 70.0), 2500.0, 12.0, 2.0)), ("Hand Clap", || clap(33, 0.3, 30.0, 1000.0)), ("Riq", riq)]),
    ("Musi Boom Bap", &[("Crash", || crash(28)), ("Hat", || lp(hat(12, 0.09, 45.0, 5000.0), 9000.0)), ("Hat Open", || hat(13, 0.35, 10.0, 5000.0)), ("Kick", || lp(kick(11, 120.0, 52.0, 18.0, 8.0, 0.5, 0.5), 4000.0)), ("Ride", || ride(27)), ("Shaker", shaker), ("Snare", vinyl_snare)]),
    ("Musi Drill", &[("808 Long", || drill_808(43.0, 43.0, 2.2, 9.0)), ("808 Slide Down", || drill_808(46.0, 41.0, 1.6, 0.55)), ("808 Slide Up", || drill_808(43.0, 46.0, 1.6, 0.55)), ("Hat", || hat(112, 0.06, 80.0, 7000.0)), ("Hat Open", || hat(113, 0.35, 10.0, 7000.0)),
        ("Hat Roll Loop 140", || { let (h, a, b) = (hat(96, 0.06, 80.0, 7000.0), drill_snare(68), drill_snare(97)); let mut p = vec![(2.0, &a, 1.0), (6.5, &b, 1.0)];
            for k in 0..8 { let k0 = k as f32; if k == 3 || k == 7 { for i in 0..6 { p.push((k0 + i as f32 / 6.0, &h, 0.5 + 0.08 * i as f32)); } } else { p.push((k0, &h, 0.8)); p.push((k0 + 0.5, &h, 0.55)); } } beat(140.0, 8.0, p) }),
        ("Kick", || kick(110, 180.0, 50.0, 30.0, 7.0, 0.4, 0.6)), ("Perc Rim", || tone(1900.0, 0.06, 90.0, &[1.0], 114, 0.5)), ("Snare", || drill_snare(68)), ("Snare Rim", || drill_snare(111))]),
    ("Musi FX", &[("Impact", impact), ("Noise Sweep", || hp(hiss(1.5, 41, |t| (PI * t / 1.5).sin()), 1500.0)), ("Reverse Crash", || { let mut y = crash(40); y.reverse(); y }), ("Riser", riser)]),
    ("Musi House", &[("Clap", || clap(15, 0.5, 12.0, 1500.0)), ("Hat", || hat(16, 0.05, 90.0, 8000.0)), ("Hat Open", || hat(17, 0.3, 12.0, 7500.0)), ("Kick", || kick(14, 140.0, 50.0, 22.0, 9.0, 0.35, 0.45)), ("Shaker", shaker), ("Snare", || snare(18, 210.0, 18.0, 30.0, 0.3, 250.0)),
        ("Tom", || mul(sweep(0.5, 130.0, 90.0, 15.0), |t| e(t, 8.0)))]),
    ("Musi Jazz", &[("Brush Swish", brush), ("Brush Tap", || hp(add(hit(0.25, 62, 25.0), &mul(sins(0.25, &[(220.0, 1.0)]), |t| e(t, 30.0)), 0.4), 700.0)), ("Hi-Hat Foot", || hp(bell(hit(0.12, 63, 50.0), 7000.0, 6.0, 1.5), 3500.0)),
        ("Kick (soft)", || lp(kick(150, 110.0, 50.0, 14.0, 9.0, 0.15, 0.45), 2500.0)), ("Rhodes Cmaj9", || epiano(&[48.0, 55.0, 59.0, 62.0, 64.0], 2.6, false)), ("Rhodes Dm9", || epiano(&[50.0, 57.0, 60.0, 64.0, 65.0], 2.6, false)), ("Rhodes G13", || epiano(&[43.0, 53.0, 59.0, 64.0, 69.0], 2.6, false)),
        ("Ride Ping", || ride(152)), ("Rimshot", || room(tone(1500.0, 0.1, 60.0, &[1.0, 1.8], 151, 0.6), 0.3, 0.2)), ("Upright Bass C", || upright(36.0)), ("Upright Bass F", || upright(41.0)), ("Upright Bass G", || upright(43.0)), ("Vibes C", || vibes(72.0)), ("Vibes E", || vibes(76.0))]),
    ("Musi Lo-fi", &[("Guitar Chord (lo-fi)", || lofi(guitar(52.0, &[0.0, 4.0, 7.0, 11.0], 2.2, false, 0.0))), ("Hat (dusty)", || lofi(hat(161, 0.08, 40.0, 5000.0))), ("Keys Dm9", || epiano(&[50.0, 57.0, 60.0, 64.0, 65.0], 3.0, true)), ("Keys Em7", || epiano(&[52.0, 55.0, 59.0, 62.0], 3.0, true)), ("Keys Fmaj7", || epiano(&[53.0, 57.0, 60.0, 64.0], 3.0, true)),
        ("Kick (dusty)", || lofi(kick(160, 110.0, 48.0, 16.0, 8.0, 0.3, 0.5))),
        ("Lo-fi Beat Loop 85", || { let (k, s, h) = (lofi(kick(98, 110.0, 48.0, 16.0, 8.0, 0.3, 0.5)), lofi(vinyl_snare()), lofi(hat(99, 0.08, 40.0, 5000.0))); let mut p = vec![(0.0, &k, 1.0), (1.5, &k, 0.7), (2.25, &k, 0.6), (1.0, &s, 0.9), (3.0, &s, 0.9)];
            for i in 0..8 { p.push((i as f32 * 0.5 + if i % 2 == 1 { 0.08 } else { 0.0 }, &h, 0.5)); } add(beat(85.0, 4.0, p), &crackle(4.0 * 60.0 / 85.0, 100), 0.6) }),
        ("Rim (dusty)", || lofi(tone(1600.0, 0.08, 70.0, &[1.0], 162, 0.4))), ("Snare (dusty)", || lofi(vinyl_snare())), ("Tape Hiss", || hp(lp(noise(ns(4.0), 164), 6000.0), 1500.0)), ("Vinyl Crackle", || crackle(4.0, 163))]),
    ("Musi Metal", &[("Blast Loop 180", || { let (k, s, c) = (metal_kick(), snare(94, 230.0, 25.0, 35.0, 0.25, 300.0), china(95)); let mut p: Vec<_> = (0..16).map(|i| (i as f32 * 0.25, &k, 0.85)).collect(); p.extend([(1.0, &s, 1.0), (3.0, &s, 1.0), (0.0, &c, 0.6), (2.0, &c, 0.5)]); beat(180.0, 4.0, p) }),
        ("China", || china(66)), ("Chug D", || guitar(38.0, &[0.0, 7.0], 0.3, true, 40.0)), ("Crash", || crash(131)), ("Dissonant Stab", || guitar(38.0, &[0.0, 6.0, 13.0], 1.2, false, 40.0)), ("Hat", || hat(132, 0.07, 60.0, 7000.0)), ("Kick", metal_kick),
        ("Power Chord D5 (drop)", || guitar(38.0, &[0.0, 7.0, 12.0], 1.8, false, 40.0)), ("Power Chord F5", || guitar(41.0, &[0.0, 7.0, 12.0], 1.8, false, 40.0)), ("Power Chord G#5", || guitar(44.0, &[0.0, 7.0, 12.0], 1.8, false, 40.0)), ("Snare", || snare(130, 230.0, 25.0, 35.0, 0.25, 300.0))]),
    ("Musi Orchestra", &[("Cymbal Crash", || room(crash(141), 0.8, 0.35)), ("Harp Glissando", harp), ("Orchestra Hit", orch_hit), ("Pizzicato A", || pizz(69.0)), ("Pizzicato C", || pizz(60.0)), ("Pizzicato E", || pizz(64.0)), ("Pizzicato G", || pizz(67.0)), ("Snare Roll", snare_roll),
        ("Strings Amin Swell", || strings(&[45.0, 57.0, 60.0, 64.0])), ("Strings Cmaj Swell", || strings(&[48.0, 55.0, 64.0, 72.0])), ("Timpani High", || timpani(45.0, 2.5, 56)), ("Timpani Low", || timpani(38.0, 2.5, 56)),
        ("Timpani Roll", || place(2.4, &(0..25).map(|i| (i as f32 * 0.06, timpani(40.0, 1.2, 140 + i), 0.25 + 0.03 * i as f32)).collect::<Vec<_>>())), ("Triangle", triangle)]),
    ("Musi Rock", &[("Bass A", || bass(45.0)), ("Bass E", || bass(40.0)), ("Crash", || crash(124)), ("Hat", || hat(122, 0.09, 45.0, 6000.0)), ("Hat Open", || hat(123, 0.4, 9.0, 5500.0)), ("Kick", || kick(120, 150.0, 50.0, 22.0, 8.0, 0.6, 0.5)), ("Palm Mute E", || guitar(40.0, &[0.0, 7.0], 0.4, true, 28.0)),
        ("Power Chord A5", || guitar(45.0, &[0.0, 7.0, 12.0], 1.6, false, 28.0)), ("Power Chord D5", || guitar(50.0, &[0.0, 7.0, 12.0], 1.6, false, 28.0)), ("Power Chord E5", || guitar(40.0, &[0.0, 7.0, 12.0], 1.6, false, 28.0)), ("Power Chord G5", || guitar(43.0, &[0.0, 7.0, 12.0], 1.6, false, 28.0)), ("Ride", || ride(125)),
        ("Rock Beat Loop 120", || { let (k, s, h, c) = (kick(90, 150.0, 50.0, 22.0, 8.0, 0.6, 0.5), room(snare(91, 190.0, 12.0, 22.0, 0.4, 140.0), 0.4, 0.25), hat(92, 0.09, 45.0, 6000.0), crash(93)); let mut p = vec![(0.0, &c, 0.6), (0.0, &k, 1.0), (2.0, &k, 0.9), (2.5, &k, 0.7), (1.0, &s, 1.0), (3.0, &s, 1.0)];
            for i in 0..8 { p.push((i as f32 * 0.5, &h, if i % 2 == 1 { 0.6 } else { 0.8 })); } beat(120.0, 4.0, p) }),
        ("Snare", || room(snare(121, 190.0, 12.0, 22.0, 0.4, 140.0), 0.4, 0.25)), ("Tom Floor", || room(mul(sweep(0.9, 130.0, 85.0, 12.0), |t| e(t, 5.0)), 0.4, 0.2)), ("Tom Hi", || room(mul(sweep(0.6, 260.0, 190.0, 14.0), |t| e(t, 7.0)), 0.4, 0.2)), ("Tom Mid", || room(mul(sweep(0.7, 190.0, 135.0, 14.0), |t| e(t, 6.0)), 0.4, 0.2))]),
    ("Musi Trap", &[("808 Long", || b808(49.0, 1.8, 1.5, 1.8)), ("808 Short", || b808(52.0, 0.7, 4.5, 2.4)), ("Clap", || clap(3, 0.4, 18.0, 1200.0)), ("Hat", || hat(4, 0.07, 70.0, 7000.0)), ("Hat Open", || hat(5, 0.45, 8.0, 6500.0)), ("Kick", || kick(0, 170.0, 48.0, 28.0, 6.0, 0.3, 0.6)),
        ("Perc", || tone(520.0, 0.25, 22.0, &[1.0, 1.7], 7, 0.1)), ("Rim", || tone(1700.0, 0.08, 80.0, &[1.0], 6, 0.4)), ("Snare", || snare(1, 200.0, 15.0, 28.0, 0.35, 180.0))]),
    ("Musi Tunisia", &[("Bendir", bendir), ("Chkachek", || place(0.35, &[(0.0, clack(76), 0.7), (0.045, clack(77), 0.55), (0.09, clack(78), 1.0)])), ("Chkachek Clack", || clack(81)), ("Darbouka Doum", tn_doum), ("Darbouka Sak", tn_sak), ("Darbouka Tek", || tn_tek(760.0)), ("Darbouka Tek Hi", || tn_tek(900.0)),
        ("Fazzani Loop 100", || { let (d, t, k) = (tn_doum(), tn_tek(760.0), tn_sak()); let mut p = vec![]; for b in [0.0, 4.0] { p.extend([(b, &d, 1.0), (b + 0.75, &t, 0.6), (b + 1.0, &k, 0.5), (b + 1.5, &d, 0.9), (b + 2.0, &t, 0.9), (b + 2.5, &k, 0.45), (b + 3.0, &d, 0.8), (b + 3.5, &t, 0.7), (b + 3.75, &k, 0.5)]); } beat(100.0, 8.0, p) }),
        ("Gasba A", || reed(69.0, 1.8, "gasba")), ("Gasba D", || reed(74.0, 1.8, "gasba")), ("Mezwed A", || reed(69.0, 1.4, "mezwed")), ("Mezwed D", || reed(62.0, 1.4, "mezwed")), ("Mezwed Eb", || reed(63.0, 1.4, "mezwed")), ("Mezwed F#", || reed(66.0, 1.4, "mezwed")), ("Mezwed G", || reed(67.0, 1.4, "mezwed")), ("Mezwed Riff 110", mezwed_riff),
        ("Stambeli Loop 120", || { let (c, b) = (clack(80), tbal()); let mut p: Vec<_> = (0..24).map(|i| (i as f32 / 3.0, &c, if i % 3 == 0 { 0.9 } else { 0.55 })).collect(); p.extend([(0.0, &b, 1.0), (1.33, &b, 0.7), (2.0, &b, 0.9), (4.0, &b, 1.0), (5.33, &b, 0.7), (6.0, &b, 0.9)]); beat(120.0, 8.0, p) }),
        ("Tar", tar), ("Tbal", tbal), ("Tbal Stick", tbal_stick), ("Zokra A", || reed(69.0, 1.3, "zokra")), ("Zokra D", || reed(74.0, 1.3, "zokra"))]),
];

pub fn make(pack: &str, name: &str) -> Option<Sample> {
    let f = PACKS.iter().find(|p| p.0 == pack)?.1.iter().find(|s| s.0 == name)?.1;
    let mut l = f();
    let peak = l.iter().fold(0f32, |a, x| a.max(x.abs())).max(1e-9);
    for x in &mut l { *x *= 0.6 / peak; if !x.is_finite() { *x = 0.0; } }
    Some(Sample { l, r: None, sr: SR })
}
/// Every pack with its sounds, as the names songs use.
pub fn list() -> Vec<(String, Vec<String>)> { PACKS.iter().map(|(p, s)| (p.to_string(), s.iter().map(|x| format!("pack:{p}/{}.wav", x.0)).collect())).collect() }

/// A sound for a drum's role ("kick", "doum"…), from the pack of the genre first.
pub fn sample_for(role: &str, genre: &str) -> Option<String> {
    let home = match genre {
        "Drill" | "Dubstep" => "Musi Drill", "Boom Bap" | "Drum & Bass" => "Musi Boom Bap", "Lo-fi" => "Musi Lo-fi", "House" | "Techno" | "Disco" | "UK Garage" => "Musi House", "Rock" | "Funk" | "Pop" => "Musi Rock",
        "Metal" => "Musi Metal", "Jazz" => "Musi Jazz", "Tunisian" => "Musi Tunisia", "Arabic" => "Musi Arabic Perc", _ => "Musi Trap",
    };
    let fits = |n: &str| { let n = n.to_lowercase(); let loops = n.contains("loop") || n.contains("roll"); !loops && match role {
        "hat" => n.starts_with("hat") && !n.contains("open"), "ohat" => n.contains("hat open"), "snare" => n.starts_with("snare"), "chk" => n == "chkachek", "tbal" => n == "tbal", "sak" => n.contains("sak") || n.ends_with(" ka"),
        "tek" => n.contains("tek") || n.contains("tak"), "perc" => n.contains("perc") || n.contains("shaker"), "crash" => n.contains("crash") && !n.contains("reverse"), r => n.contains(r) } };
    let order = [home, "Musi Tunisia", "Musi Arabic Perc", "Musi Trap", "Musi House", "Musi Boom Bap", "Musi Rock", "Musi Jazz"];
    order.iter().find_map(|p| PACKS.iter().find(|x| x.0 == *p)?.1.iter().find(|s| fits(s.0)).map(|s| format!("pack:{p}/{}.wav", s.0)))
}
pub fn role_label(role: &str) -> &'static str {
    match role { "kick" => "Kick", "snare" => "Snare", "clap" => "Clap", "hat" => "Hat", "ohat" => "Open Hat", "rim" => "Rim", "perc" => "Perc", "shaker" => "Shaker", "tom" => "Tom", "crash" => "Crash", "ride" => "Ride", "doum" => "Doum", "tek" => "Tek", "sak" => "Sak", "chk" => "Chkachek", "bendir" => "Bendir", _ => "Tbal" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_is_made_and_loud() {
        std::thread::scope(|s| for (p, list) in PACKS { s.spawn(move || for (n, _) in *list {
            let x = make(p, n).unwrap();
            assert!(x.l.len() > 300, "{p}/{n}");
            assert!((x.l.iter().fold(0f32, |a, v| a.max(v.abs())) - 0.6).abs() < 0.01, "{p}/{n}");
        }); });
    }
    #[test]
    fn every_template_finds_its_sounds() {
        for t in &crate::defs::defs().templates { for r in t.rows.keys() { assert!(sample_for(r, &t.genre).is_some(), "{} {r}", t.name); } }
    }
}

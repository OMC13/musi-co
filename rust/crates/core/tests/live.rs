//! Voice Live on made-up sounds: hits that are like a kick, a snare and a hat, and a voice that sings.
use musico_core::live::*;
const SR: f32 = 48000.0;

struct Rng(u32);
impl Rng { fn n(&mut self) -> f32 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); (self.0 >> 8) as f32 / 8388608.0 - 1.0 } }
/// A mouth sound: a "b" (low and short), a "k" (wide noise), a "ts" (bright noise), each a little different every time.
fn hit(k: usize, r: &mut Rng, loud: f32) -> Vec<f32> {
    let (mut ph, mut l1, mut l2) = (0.0, 0.0, 0.0);
    let v = 1.0 + 0.12 * r.n();
    (0..(SR * 0.09) as usize).map(|i| {
        let t = i as f32 / SR;
        let n = r.n();
        let att = (t / 0.0008).min(1.0);
        loud * att * match k {
            0 => { ph += (70.0 * v + 110.0 * (-t / 0.02).exp()) / SR; ((ph * std::f32::consts::TAU).sin() + 0.12 * n * (-t / 0.004).exp()) * (-t / 0.03).exp() }
            1 => { l1 += (n - l1) * 0.35 * v; ph += 210.0 * v / SR; (l1 * 1.2 + 0.25 * (ph * std::f32::consts::TAU).sin()) * (-t / 0.03).exp() }
            _ => { l1 += (n - l1) * 0.6; l2 += (l1 - l2) * 0.6; (n - l2) * 0.8 * (-t / 0.02).exp() }
        }
    }).collect()
}
fn setup(model: Model) -> Setup { Setup { model, drums: true, pitch: false, both: true, training: false, sens: 0.4, gate: 0.5, steady: 0.5, octave: 0, allowed: [true; 12], chord: Chord::One, tones: [true; 12], pads: [None; MAX], melody: None } }
fn hear(l: &mut Listener, x: &[f32]) -> (Vec<(usize, Do)>, Vec<News>) {
    let (mut a, mut n) = (vec![], vec![]);
    for (b, c) in x.chunks(64).enumerate() { l.hear(c, 0.0, &mut |i, d| a.push((b * 64 + i, d)), &mut |e| n.push(e)); }
    (a, n)
}
fn room(secs: f32, r: &mut Rng) -> Vec<f32> { (0..(secs * SR) as usize).map(|_| r.n() * 0.0015).collect() }
fn add(x: &mut [f32], at: usize, s: &[f32]) { for (a, b) in x[at..].iter_mut().zip(s) { *a += b; } }
const KINDS: [Kind; 3] = [Kind::Kick, Kind::Snare, Kind::Hat];

fn train(r: &mut Rng) -> Vec<Vec<Take>> {
    (0..3).map(|k| {
        let mut l = Listener::new(SR, Setup { training: true, ..setup(Model::new(&KINDS, &[], 12, true)) });
        let mut x = room(6.0, r);
        for i in 0..10 { let loud = 0.4 + 0.3 * r.n().abs(); add(&mut x, 24000 + i * 24000, &hit(k, r, loud)); }
        let t: Vec<Take> = hear(&mut l, &x).1.into_iter().filter_map(|n| if let News::Take(t) = n { Some(t) } else { None }).collect();
        assert_eq!(t.len(), 10, "sound {k}");
        t
    }).collect()
}
fn play(l: &mut Listener, r: &mut Rng, n: usize) -> (usize, usize, f32) {
    let mut x = room(1.0 + n as f32 * 0.25, r);
    let want: Vec<(usize, usize)> = (0..n).map(|i| (24000 + i * 12000, (i * 7 + i / 3) % 3)).collect();
    for (at, k) in &want { let loud = 0.35 + 0.4 * r.n().abs(); add(&mut x, *at, &hit(*k, r, loud)); }
    let got: Vec<(usize, u8)> = hear(l, &x).0.into_iter().filter_map(|(t, d)| if let Do::Pad(k, _) = d { Some((t, k)) } else { None }).collect();
    let (mut ok, mut late) = (0, 0f32);
    for (at, k) in &want { if let Some(g) = got.iter().find(|g| g.0 >= *at && g.0 < at + 6000) && g.1 as usize == *k { ok += 1; late = late.max((g.0 - at) as f32 / SR * 1000.0); } }
    (ok, got.len(), late)
}

#[test]
fn hits_fire_the_right_drum_soon() {
    let mut r = Rng(7);
    // without training
    let (ok, all, late) = play(&mut Listener::new(SR, setup(Model::new(&KINDS, &[], 12, true))), &mut r, 60);
    println!("untrained: {ok}/60 right, {all} heard, {late:.1} ms at most");
    assert!(ok >= 54 && all <= 63 && late < 14.0);
    // with ten takes of each
    let m = Model::new(&KINDS, &train(&mut r), 12, true);
    assert!(m.test.unwrap().acc > 0.95);
    let (ok, all, late) = play(&mut Listener::new(SR, setup(m)), &mut r, 120);
    println!("trained: {ok}/120 right, {all} heard, {late:.1} ms at most");
    assert!(ok >= 116 && all <= 124 && late < 14.0);
}

#[test]
fn two_sounds_at_once_play_both() {
    let mut r = Rng(3);
    let m = Model::new(&KINDS, &train(&mut r), 12, true);
    let mut l = Listener::new(SR, setup(m));
    let mut x = room(6.0, &mut r);
    for i in 0..10 { add(&mut x, 24000 + i * 24000, &hit(0, &mut r, 0.5)); add(&mut x, 24000 + i * 24000, &hit(2, &mut r, 0.35)); }
    let a = hear(&mut l, &x).0;
    let both = (0..10).filter(|i| { let t = 24000 + i * 24000; [0u8, 2].iter().all(|k| a.iter().any(|(at, d)| *at >= t && *at < t + 2000 && matches!(d, Do::Pad(p, _) if p == k))) }).count();
    println!("{both}/10 with both");
    assert!(both >= 7);
}

/// A voice: some harmonics, vibrato, and a slide into each note.
fn sing(notes: &[(f32, f32)], vib: f32) -> Vec<f32> {
    let (mut ph, mut cur, mut t) = (0f32, notes[0].0, 0f32);
    let mut out = vec![0.0; 9600];
    for (p, secs) in notes {
        for i in 0..(secs * SR) as usize {
            cur += (p - cur) * (1.0 - (-1.0 / (0.012 * SR)).exp());
            t += 1.0 / SR;
            let f = 440.0 * 2f32.powf((cur - 69.0 + vib * (t * 34.5).sin()) / 12.0);
            ph = (ph + f / SR).fract();
            let w = ph * std::f32::consts::TAU;
            let g = (i as f32 / 300.0).min(1.0);
            out.push(0.2 * g.max(0.4) * (w.sin() + 0.6 * (2.0 * w).sin() + 0.3 * (3.0 * w).sin() + 0.2 * (4.0 * w).sin()));
        }
    }
    out.extend(vec![0.0; 9600]);
    out
}
fn sung(x: &[f32], f: impl FnOnce(&mut Setup)) -> (Vec<(usize, i32)>, usize) {
    let mut s = Setup { drums: false, pitch: true, ..setup(Model::new(&KINDS, &[], 12, true)) };
    f(&mut s);
    let mut l = Listener::new(SR, s.clone());
    l.change(Box::new(s));
    let mut r = Rng(1);
    let x: Vec<f32> = x.iter().map(|v| v + 0.0005 * r.n()).collect();
    let a = hear(&mut l, &x).0;
    (a.iter().filter_map(|(t, d)| if let Do::On(p, _) = d { Some((*t, *p)) } else { None }).collect(), a.iter().filter(|a| matches!(a.1, Do::Off(_))).count())
}
#[test]
fn a_melody_comes_out_note_by_note() {
    let tune = [(57.0, 0.4), (60.0, 0.3), (62.0, 0.12), (64.0, 0.12), (62.0, 0.12), (60.0, 0.5), (69.0, 0.4)];
    let (on, off) = sung(&sing(&tune, 0.0), |_| ());
    assert_eq!(on.iter().map(|x| x.1).collect::<Vec<_>>(), tune.map(|t| t.0 as i32));
    assert_eq!(on.len(), off);
    let mut at = 9600.0;
    for (o, t) in on.iter().zip(&tune) { let late = (o.0 as f32 - at) / SR * 1000.0; assert!((0.0..75.0).contains(&late), "{late} ms for {}", t.0); at += t.1 * SR; }
    // vibrato of nearly half a tone each way stays one note
    assert_eq!(sung(&sing(&[(64.0, 1.5)], 0.45), |_| ()).0.len(), 1);
    // only the notes of C major
    let (on, _) = sung(&sing(&[(61.2, 0.5), (66.3, 0.5)], 0.0), |s| s.allowed = allowed(0, "major"));
    assert_eq!(on.iter().map(|x| x.1).collect::<Vec<_>>(), [62, 67]);
    // chords that fit the key
    let (on, off) = sung(&sing(&[(62.0, 0.5)], 0.0), |s| { s.allowed = allowed(0, "major"); s.tones = s.allowed; s.chord = Chord::Triad; });
    assert_eq!(on.iter().map(|x| x.1).collect::<Vec<_>>(), [62, 65, 69]);
    assert_eq!(off, 3);
}
#[test]
fn the_key_is_found() {
    let mut h = [0.0; 12];
    for (n, w) in [(9, 5.0), (0, 3.0), (4, 3.0), (2, 1.0), (7, 1.0), (11, 0.7), (5, 1.0)] { h[n] = w; }
    assert_eq!(key_of(&h), (9, true));
}

/// Through the engine: a hit plays its channel in the same block, and a sung note holds an instrument and lets go of it.
#[test]
fn the_voice_plays_the_song() {
    use musico_core::{engine::{Cmd, Engine}, model::{NewChannel, Song}, plan::{key, Planner}, sample::Bank};
    let bank = Bank::new();
    let mut d = Song::new("t", 120.0);
    d.channels.clear();
    let kick = d.add_channel("Kick", NewChannel::Sampler("pack:Musi Trap/Kick.wav"));
    let organ = d.add_channel("Organ", NewChannel::Synth("organ", ""));
    bank.wait("pack:Musi Trap/Kick.wav").unwrap();
    let run = |x: &[f32], s: Setup| {
        let (mut e, mut r) = Engine::new(SR, Planner::new(SR).plan(&d, &bank));
        let mut mic = r.mic.take().unwrap();
        assert!(r.send(Cmd::Live(Some(Box::new(Listener::new(SR, s))))));
        let mut out = vec![];
        for c in x.chunks_exact(128) { for v in c { mic.push([*v; 2]).unwrap(); } let mut o = [0f32; 256]; e.fill(&mut o, 2); out.extend(o.chunks(2).map(|f| f[0].abs().max(f[1].abs()))); }
        out
    };
    let mut r = Rng(5);
    let mut x = room(1.5, &mut r);
    add(&mut x, 24000, &hit(0, &mut r, 0.6));
    let mut s = setup(Model::new(&KINDS, &[], 12, true));
    s.pads[0] = Some((key(&kick), 60));
    let o = run(&x, s.clone());
    let first = o.iter().position(|v| *v > 0.02).unwrap();
    println!("the drum sounds {:.1} ms after the voice", (first as f32 - 24000.0) / SR * 1000.0);
    assert!((24000..24000 + 1100).contains(&first));
    (s.drums, s.pitch, s.melody) = (false, true, Some(key(&organ)));
    let mut x = sing(&[(60.0, 0.8)], 0.0);
    x.extend(vec![0.0; 48000]);
    let o = run(&x, s);
    let max = |a: f32, b: f32| o[(a * SR) as usize..(b * SR) as usize].iter().copied().fold(0.0, f32::max);
    assert!(max(0.0, 0.19) < 1e-4 && max(0.4, 0.9) > 0.02 && max(1.8, 2.1) < 1e-3, "{} {} {}", max(0.0, 0.19), max(0.4, 0.9), max(1.8, 2.1));
}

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
fn setup(model: Model) -> Setup { Setup { model, drums: true, pitch: false, both: true, training: false, ai: false, sens: 0.4, gate: 0.5, steady: 0.5, octave: 0, allowed: [true; 12], chord: Chord::One, tones: [true; 12], pads: [None; MAX], melody: None } }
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
    let mut d = Song::starter("t", 120.0);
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

/// How a voice goes from one note to the next.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// "ta ta": the voice stops, a consonant, and the next note is reached from below or above while it already sounds
    Ta,
    /// "da da": the voice gets softer but never stops, and the pitch slides across
    Da,
    /// one breath: a slide from note to note, this many ms
    Slide(f32),
}
/// A more lifelike voice than `sing`: a pulse from the throat through three resonances of the mouth, breath noise, a
/// pitch that is never quite still, notes that are reached by a scoop and let go with a fall, in a room that echoes.
fn voice(notes: &[f32], secs: f32, way: Way, seed: u32) -> (Vec<f32>, Vec<usize>) {
    let mut r = Rng(seed);
    let (mut pitch, mut amp, mut burst, mut starts) = (vec![notes[0]; 9600], vec![0f32; 9600], vec![0f32; 9600], vec![]);
    for (k, &p) in notes.iter().enumerate() {
        let n = (secs * SR) as usize;
        let from = if k > 0 { notes[k - 1] } else { p };
        let (scoop, tc) = (if p >= from { -1.5 - 2.5 * r.n().abs() } else { 1.0 + 2.0 * r.n().abs() }, 0.018 + 0.025 * r.n().abs());
        let fall = -2.0 - 3.0 * r.n().abs();
        starts.push(pitch.len());
        for i in 0..n {
            let (t, left) = (i as f32 / SR, (n - i) as f32 / SR);
            let last = k + 1 == notes.len();
            match way {
                Way::Ta => {
                    // 60 ms closed, 12 ms of "t", then the vowel
                    let on = ((t - 0.0) / 0.02).clamp(0.0, 1.0) * (left - 0.07).clamp(0.0, 0.05) / 0.05;
                    pitch.push(p + scoop * (-t / tc).exp() + fall * (1.0 - (left - 0.06) / 0.08).clamp(0.0, 1.0).powi(2)); amp.push(on);
                    burst.push(if left < 0.014 && !last { 0.12 } else { 0.0 });
                }
                Way::Da => { let g = if k > 0 { (t / 0.07).min(1.0) } else { 1.0 }; let g = 0.5 - 0.5 * (g * std::f32::consts::PI).cos(); pitch.push(from + (p - from) * g); amp.push((if k > 0 { 0.35 + 0.65 * (t / 0.05).min(1.0) } else { (t / 0.03).min(1.0) }) * (0.35 + 0.65 * (left / 0.05).min(1.0))); burst.push(0.0); }
                Way::Slide(ms) => { let g = if k > 0 { (t / (ms / 1000.0)).min(1.0) } else { 1.0 }; let g = 0.5 - 0.5 * (g * std::f32::consts::PI).cos(); pitch.push(from + (p - from) * g); amp.push(if last { (left / 0.05).min(1.0) } else { 1.0 }); burst.push(0.0); }
            }
        }
    }
    let end = *pitch.last().unwrap(); pitch.extend(vec![end; 9600]); amp.extend(vec![0.0; 9600]); burst.extend(vec![0.0; 9600]);
    let (mut ph, mut wob, mut slow, mut g1, mut x) = (0f32, 0f32, 0f32, 0f32, vec![]);
    let mut res = [[0f32; 2]; 3];
    for i in 0..pitch.len() {
        wob += (r.n() - wob) * 0.002; slow += (r.n() - slow) * 0.0002;
        let f = 440.0 * 2f32.powf((pitch[i] + 2.0 * wob + 4.0 * slow - 69.0) / 12.0);
        ph += f / SR;
        if ph >= 1.0 { ph -= 1.0; }
        // the throat opens slowly and shuts fast
        let flow = if ph < 0.6 { (std::f32::consts::PI * ph / 0.6).sin().powi(2) } else { 0.0 };
        let d = flow - g1; g1 = flow;
        let e = d * amp[i] * 6.0 + r.n() * 0.004 * amp[i] + r.n() * burst[i];
        let mut y = 0.0;
        for (q, (fr, bw, g)) in res.iter_mut().zip([(700.0, 90.0, 1.0), (1200.0, 110.0, 0.6), (2600.0, 160.0, 0.3)]) {
            let (a, w) = ((-std::f32::consts::PI * bw / SR).exp(), std::f32::consts::TAU * fr / SR);
            let v = e * (1.0 - a) * 4.0 + 2.0 * a * w.cos() * q[0] - a * a * q[1];
            q[1] = q[0]; q[0] = v; y += g * v;
        }
        x.push(y);
    }
    // the room: a few echoes
    let dry = x.clone();
    for (d, g) in [(0.011, 0.12), (0.019, 0.09), (0.031, 0.06), (0.047, 0.04)] { let d = (d * SR) as usize; for i in d..x.len() { x[i] += g * dry[i - d]; } }
    let pk = x.iter().fold(0f32, |a, b| a.max(b.abs()));
    for v in &mut x { *v *= 0.35 / pk; }
    (x, starts)
}
/// Notes sung one by one: how many extra ones play, how many are missed, and how late the right ones are (ms).
fn count(way: Way, secs: f32, steady: f32) -> (usize, usize, usize, Vec<f32>) {
    let (mut extra, mut miss, mut all, mut late) = (0, 0, 0, vec![]);
    for (k, tune) in [[45.0, 59.0, 45.0, 57.0], [50.0, 57.0, 62.0, 55.0], [60.0, 64.0, 67.0, 60.0], [57.0, 69.0, 64.0, 71.0], [48.0, 50.0, 52.0, 53.0]].iter().enumerate() { for seed in 0..6 {
        let (x, starts) = voice(tune, secs, way, 77 + seed * 13 + k as u32);
        let (on, _) = sung(&x, |s| s.steady = steady);
        let mut good = [false; 4];
        for (t, p) in &on {
            let i = starts.iter().rposition(|s| *t + 480 >= *s).unwrap_or(0);
            if *p == tune[i] as i32 && !good[i] { good[i] = true; late.push((*t as f32 - starts[i] as f32) / SR * 1000.0); } else { extra += 1; }
        }
        miss += good.iter().filter(|g| !**g).count(); all += 4;
    } }
    late.sort_by(f32::total_cmp);
    (extra, miss, all, late)
}
#[test]
fn separate_notes_play_only_themselves() {
    // of 120 notes sung each way: the most that may play besides them, and the most that may be missed
    for (way, secs, most, lost) in [(Way::Ta, 0.4, 3, 0), (Way::Ta, 0.22, 6, 5), (Way::Da, 0.35, 2, 0), (Way::Da, 0.18, 2, 0), (Way::Slide(60.0), 0.35, 2, 0), (Way::Slide(120.0), 0.4, 2, 0), (Way::Slide(250.0), 0.6, 12, 0)] {
        for steady in [0.2, 0.5, 0.8] {
            let (extra, miss, all, late) = count(way, secs, steady);
            println!("{way:?} {secs} s, steadiness {steady}: {extra} extra, {miss} missed of {all}, late {:.0} ms (middle), {:.0} ms (9 of 10)", late[late.len() / 2], late[late.len() * 9 / 10]);
            if steady == 0.5 { assert!(extra <= most && miss <= lost); }
        }
    }
}

/// The delay test hears its own clicks through a cable that is 90 ms long.
#[test]
fn the_round_trip_is_measured() {
    use musico_core::{engine::{Cmd, Engine}, model::Song, plan::Planner, sample::Bank};
    let (mut e, mut r) = Engine::new(SR, Planner::new(SR).plan_wait(&Song::new("", 120.0), &Bank::new()));
    let mut mic = r.mic.take().unwrap();
    assert!(r.send(Cmd::Live(Some(Box::new(Listener::new(SR, Setup { training: true, ..setup(Model::default()) }))))));
    assert!(r.send(Cmd::Measure(true)));
    let mut wire = std::collections::VecDeque::from(vec![0f32; (SR * 0.09) as usize]);
    let mut got = vec![];
    for _ in 0..(SR * 7.0) as usize / 128 {
        for _ in 0..128 { mic.push([wire.pop_front().unwrap(); 2]).unwrap(); }
        let mut o = [0f32; 256];
        e.fill(&mut o, 2);
        wire.extend(o.iter().step_by(2));
        while let Ok(n) = r.live.pop() { if let News::Round(h) = n { got.push(h); } }
    }
    assert_eq!(got.len(), 1);
    for h in got[0] { assert!((h.expect("every click is heard") - 0.09).abs() < 0.005, "{:?}", got[0]); }
}

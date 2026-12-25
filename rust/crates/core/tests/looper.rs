//! The looper, played by pressing its buttons at known moments.
use musico_core::loopfx::find;
use musico_core::looper::*;
const SR: f32 = 48000.0;
const B: usize = 64;

struct Rig { l: Box<Looper>, h: Hold, t: usize, out: Vec<f32>, now: Now, tempo: Option<f64>, tapes: Vec<Tape> }
impl Rig {
    fn new(c: Config) -> Rig { let (mut l, h) = Looper::new(SR, c); for i in 0..TRACKS { l.act(Do::Track(i, Set { fx: false, ..Set::default() })); } Rig { l, h, t: 0, out: vec![], now: Now::default(), tempo: None, tapes: vec![] } }
    /// Runs until the sample `to`, hearing `x(sample)`.
    fn until(&mut self, to: usize, x: impl Fn(usize) -> f32) {
        while self.t < to {
            let i: [f32; B] = std::array::from_fn(|k| x(self.t + k));
            let (mut a, mut b) = ([0f32; B], [0f32; B]);
            self.l.run((&i, &i), (&[0.0; B], &[0.0; B]), (&mut a, &mut b));
            self.out.extend(a);
            self.t += B;
            while let Some(n) = self.h.next() { match n { Tell::Now(n) => self.now = *n, Tell::Tempo(b) => self.tempo = Some(b), Tell::Tape(_, t) => self.tapes.push(*t) } }
            // as fast as a sound card at most a few hundred times over: the thread that makes memory has to keep up
            if self.t % (B * 256) == 0 { std::thread::sleep(std::time::Duration::from_millis(2)); }
        }
    }
    fn tape(&mut self, i: usize) -> Tape { self.l.act(Do::Get(i, Box::default())); let n = self.tapes.len(); let t = self.t; self.until(t + B, |_| 0.0); self.tapes.remove(n) }
}
fn quiet() -> Config { Config { monitor: false, ..Config::default() } }
/// A wave that never repeats soon: every place in it is different.
fn wave(i: usize) -> f32 { let t = i as f32 / SR; ((t * 311.0).sin() + (t * 1777.0).sin()) * 0.2 }
fn near(a: f32, b: f32) { assert!((a - b).abs() < 2e-3, "{a} {b}"); }

#[test]
fn the_first_loop_sets_the_tempo_and_the_second_follows() {
    let mut r = Rig::new(Config { then_play: true, late: 480, ..quiet() });
    r.until(B * 100, |_| 0.0);
    let a = r.t;
    r.l.act(Do::Main(0));
    // 1.92 s: one measure of four beats at 125
    let end = a + 92160;
    r.until(end, wave);
    r.l.act(Do::Main(0));
    r.until(end + 92160 * 3, |i| if i < end + 480 { wave(i) } else { 0.0 });
    assert!((r.tempo.unwrap() - 125.0).abs() < 1e-9);
    assert_eq!((r.now.tracks[0].state, r.now.tracks[0].len, r.now.tracks[0].measures), (State::Play, 92160, 1));
    // what was sung 480 samples late plays in time
    for k in (1000..92000).step_by(333) { near(r.out[end + 92160 + k], wave(a + 480 + k)); }
    // pressed in the middle of a measure: waits for the bar; pressed a little late: cut to the bar
    let bar = end + 92160 * 4;
    r.until(bar - 20032, |_| 0.0);
    r.l.act(Do::Main(1));
    r.until(bar - B * 40, |_| 0.0);
    assert_eq!(r.now.tracks[1].wait, Some(Wait::Rec));
    r.until(bar + 92160 * 2 + 6400, wave);
    r.l.act(Do::Main(1));
    r.until(bar + 92160 * 6, |i| if i < bar + 92160 * 2 + 6400 { wave(i) } else { 0.0 });
    let t = r.now.tracks[1];
    assert_eq!((t.len, t.measures), (92160 * 2, 2));
    let t = r.tape(1).frames();
    for k in (7000..180000).step_by(777) { near(t[k][0], wave(bar + 480 + k)); }
}

#[test]
fn layers_undo_and_clear() {
    let mut r = Rig::new(Config { first_sets: false, bpm: 120.0, ..quiet() });
    let m = 96000;
    r.l.act(Do::Track(0, Set { fx: false, measures: 1, ..Set::default() }));
    r.l.act(Do::Main(0));
    r.until(m, |_| 0.1);
    // on to overdub by itself
    r.until(m * 2 - B, |_| 0.2);
    assert_eq!(r.now.tracks[0].state, State::Dub);
    r.until(m * 2, |_| 0.2);
    r.l.act(Do::Main(0));
    r.until(m * 3, |_| 0.5);
    near(r.out[m * 2 + 40000], 0.3);
    r.l.act(Do::Main(0)); // a layer
    r.until(m * 3 + m / 2, |_| 0.25);
    r.l.act(Do::Main(0));
    r.until(m * 5, |_| 0.0);
    near(r.out[m * 4 + 20000], 0.55); near(r.out[m * 4 + 70000], 0.3);
    r.l.act(Do::Undo(0)); r.until(m * 6, |_| 0.0); near(r.out[m * 5 + 20000], 0.3);
    r.l.act(Do::Undo(0)); r.until(m * 7, |_| 0.0); near(r.out[m * 6 + 20000], 0.55);
    // cleared, and back
    r.l.act(Do::Clear(0)); r.l.act(Do::Rhythm(Some(true))); r.until(m * 7 + 6400, |_| 0.0);
    assert_eq!((r.now.tracks[0].state, r.now.tracks[0].redo), (State::Empty, true));
    r.l.act(Do::Undo(0)); r.l.act(Do::Rhythm(Some(false))); r.until(m * 8, |_| 0.0);
    near(r.out[m * 7 + 30000], 0.55);
    // a tape read while a new layer is played over it stays as it was
    r.l.act(Do::Get(0, Box::default()));
    r.l.act(Do::Track(0, Set { fx: false, replace: true, ..Set::default() }));
    r.l.act(Do::Main(0));
    r.until(m * 9, |_| -0.4);
    near(r.tapes[0].frames()[20000][0], 0.55);
    near(r.tape(0).frames()[20000][0], -0.4);
}

#[test]
fn ways_of_playing() {
    let mut r = Rig::new(Config { bpm: 120.0, ..quiet() });
    let x: Vec<[f32; 2]> = (0..96000).map(|i| [i as f32 / 1e6; 2]).collect();
    r.l.act(Do::Load(0, Box::new(Tape::new(&x, 1, 0.0)), false));
    let go = |r: &mut Rig, s: Set, n: usize| { r.l.act(Do::Track(0, Set { fx: false, ..s })); let a = r.t; r.l.act(Do::All(Some(true))); r.until(a + n, |_| 0.0); let o = r.out[a..].to_vec(); r.l.act(Do::All(Some(false))); let t = r.t; r.until(t + 6400, |_| 0.0); o };
    let o = go(&mut r, Set { reverse: true, ..Set::default() }, 96000); near(o[30000], 0.065999);
    let o = go(&mut r, Set { speed: 0.5, ..Set::default() }, 192000); near(o[100000], 0.05);
    let o = go(&mut r, Set { speed: 2.0, ..Set::default() }, 192000); near(o[60000], 0.024);
    let o = go(&mut r, Set { one_shot: true, ..Set::default() }, 192000); near(o[60000], 0.06); near(o[100000], 0.0);
    let o = go(&mut r, Set { pan: 1.0, ..Set::default() }, 96000); near(o[60000], 0.0);
    let o = go(&mut r, Set { fade: true, fade_in: 1.0, ..Set::default() }, 96000); near(o[24000], 0.012);
    // the song ends a loop at its end
    r.l.act(Do::Track(0, Set { fx: false, end: End::Loop, ..Set::default() })); r.l.act(Do::Main(0));
    let a = r.t; r.until(a + 32000, |_| 0.0); r.l.act(Do::Stop(0)); r.until(a + 128000, |_| 0.0);
    near(r.out[a + 90000], 0.09); near(r.out[a + 110000], 0.0);
}

#[test]
fn rhythm_count_in_and_mixing_down() {
    let mut r = Rig::new(Config { bpm: 120.0, count_in: true, first_sets: false, then_play: true, ..quiet() });
    r.l.act(Do::Main(2));
    r.until(96000, |_| 0.0);
    // four clicks, then it records from the bar
    let hits = (0..4).filter(|k| r.out[k * 24000..k * 24000 + 2000].iter().any(|v| v.abs() > 0.05)).count();
    assert_eq!(hits, 4);
    r.until(96000 * 2, wave);
    r.l.act(Do::Main(2));
    r.until(96000 * 2 + B * 60, |_| 0.0);
    assert_eq!((r.now.tracks[2].state, r.now.tracks[2].len), (State::Play, 96000));
    let t = r.tape(2);
    near(t.frames()[50000][0], wave(96000 + 50000));
    let two = Tape::new(&vec![[0.25; 2]; 192000], 2, 0.0);
    let m = mix(&[(t, Set { level: -6.0206, ..Set::default() }), (two, Set { pan: 1.0, ..Set::default() })], 120.0, 4, SR);
    assert_eq!((m.len, m.measures), (192000, 2));
    let f = m.frames();
    near(f[96000 + 50000][0], wave(96000 + 50000) * 0.5); near(f[50000][1], wave(96000 + 50000) * 0.5 + 0.25);
    // every rhythm sounds
    for p in 0..RHYTHMS.len() { let mut r = Rig::new(Config { pattern: p, kit: p % 3, ..quiet() }); r.l.act(Do::Rhythm(None)); r.until(96000, |_| 0.0); let k = r.out.iter().fold(0f32, |a, v| a.max(v.abs())); assert!((0.05..1.0).contains(&k), "{}: {k}", RHYTHMS[p].0); }
}

#[test]
fn effects_on_the_way_in_and_on_the_tracks() {
    let mut r = Rig::new(Config { bpm: 120.0, ..quiet() });
    let f = find("isolator").unwrap();
    let own = serde_json::json!({"low": -40, "mid": -40, "high": -40});
    let make = || f.make(&f.params(own.as_object().unwrap()), SR, 120.0);
    r.l.act(Do::Fx { side: 0, slot: 1, proc: make() }); r.l.act(Do::Fx { side: 1, slot: 0, proc: make() });
    r.l.act(Do::Config(Config { bpm: 120.0, monitor: true, ..Config::default() }));
    let peak = |v: &[f32]| v.iter().fold(0f32, |a, v| a.max(v.abs()));
    r.until(24000, wave); assert!(peak(&r.out[12000..]) > 0.1);
    r.l.act(Do::Press { side: 0, slot: 1, on: true });
    r.until(48000, wave); assert!(peak(&r.out[36000..]) < 1e-3, "{}", peak(&r.out[36000..]));
    r.l.act(Do::Load(0, Box::new(Tape::new(&vec![[0.3; 2]; 96000], 1, 0.0)), false)); r.l.act(Do::Main(0));
    r.until(96000, |_| 0.0); near(r.out[90000], 0.3);
    r.l.act(Do::Press { side: 1, slot: 0, on: true }); r.l.act(Do::Track(0, Set::default()));
    r.until(192000, |_| 0.0); assert!(r.out[190000].abs() < 1e-3);
}

/// The sound card is opened again: the loops go on in the new engine.
#[test]
fn another_sound_card_keeps_the_loops() {
    use musico_core::{engine::{Cmd, Engine}, looper::{Config, Do, Looper, State, Tape, Tell}, model::Song, plan::Planner, sample::Bank};
    let (sr, bank, d) = (48000.0, Bank::new(), Song::starter("t", 120.0));
    let go = |e: &mut Engine| { let mut top = 0f32; for _ in 0..400 { let mut o = [0f32; 256]; e.fill(&mut o, 2); top = o.iter().fold(top, |a, b| a.max(b.abs())); } top };
    let (mut e, mut r) = Engine::new(sr, Planner::new(sr).plan(&d, &bank));
    let (l, mut h) = Looper::new(sr, Config { bpm: 120.0, ..Config::default() });
    assert!(r.send(Cmd::Looper(l)));
    let x: Vec<[f32; 2]> = (0..96000).map(|i| [(i as f32 * 0.05).sin() * 0.4; 2]).collect();
    assert!(r.send(Cmd::Loop(Do::Load(0, Box::new(Tape::new(&x, 1, 0.0)), false))));
    assert!(r.send(Cmd::Loop(Do::All(Some(true)))));
    assert!(go(&mut e) > 0.1);
    drop(e);
    let mut l = r.rescue().expect("the looper comes back");
    l.sr = sr;
    let (mut e, mut r) = Engine::new(sr, Planner::new(sr).plan(&d, &bank));
    assert!(r.send(Cmd::Looper(l)));
    assert!(go(&mut e) > 0.1);
    let mut last = None;
    while let Some(t) = h.next() { if let Tell::Now(n) = t { last = Some(n); } }
    assert_eq!(last.unwrap().tracks[0].state, State::Play);
}

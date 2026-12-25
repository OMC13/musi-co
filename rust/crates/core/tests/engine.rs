use musico_core::defs::defs;
use musico_core::engine::{Cmd, Engine, render};
use musico_core::model::*;
use musico_core::plan::Planner;
use musico_core::sample::{Bank, Roots};
use musico_core::library::list;
use musico_core::store::{Dirs, Doc};
use serde_json::json;

const SR: f32 = 48000.0;
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
fn freq(x: &[f32]) -> f32 { x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * SR / x.len() as f32 }
/// A song with one instrument playing one note for two beats at 120 BPM (one second).
fn one(synth: &str, preset: &str, pitch: i32) -> Song {
    let mut d = Song::starter("t", 120.0);
    d.channels.clear();
    for p in &mut d.patterns { p.data.clear(); }
    let id = if synth == "sampler" { d.add_channel("s", NewChannel::Sampler("pack:Musi Tunisia/Zokra A.wav")) } else { d.add_channel("s", NewChannel::Synth(synth, preset)) };
    d.channel_mut(&id).unwrap().preset = Some(preset.into());
    d.cur_mut().data.insert(id, Cell { notes: vec![Note { s: 0.0, d: 2.0, p: pitch, v: 100.0, ..Default::default() }], ..Default::default() });
    d
}

#[test]
fn every_preset_of_every_instrument_sounds_and_ends() {
    let bank = Bank::new();
    // recorded instruments come from the internet: a plain tone stands in for each recording
    let dir = std::env::temp_dir().join(format!("musico-engine-{}", std::process::id()));
    bank.set_roots(Roots { song: dir.clone(), data: vec![dir.clone()] });
    bank.set_fetch(std::sync::Arc::new(|_: &str, to: &std::path::Path| {
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        let mut w = hound::WavWriter::create(to, hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
        for i in 0..96000 { w.write_sample(((i as f32 * 0.0345).sin() * 12000.0) as i16).unwrap(); }
        w.finalize().map_err(|e| e.to_string())
    }));
    let all: Vec<(String, String)> = defs().instruments.iter().flat_map(|(k, u)| u.presets.keys().map(move |p| (k.clone(), p.clone()))).collect();
    assert!(all.len() > 90);
    std::thread::scope(|s| for part in all.chunks(all.len().div_ceil(4)) {
        let bank = &bank;
        s.spawn(move || for (k, p) in part {
            let (l, r) = render(&one(k, p, 60), bank, None, SR, 14.0, |_| true).unwrap();
            assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{k}/{p}");
            let peak = l.iter().fold(0f32, |a, x| a.max(x.abs()));
            assert!(peak > 0.01 && peak < 1.0, "{k}/{p} peaks at {peak}");
            assert!(rms(&l[l.len() - 24000..]) < 1e-3, "{k}/{p} never ends");
        });
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn notes_are_in_tune() {
    let bank = Bank::new();
    for (k, p, hz) in [("keys", "Mellow Rhodes", 440.0), ("winds", "Flute", 440.0), ("mallets", "Marimba", 440.0)] {
        let (l, _) = render(&one(k, p, 69), &bank, None, SR, 0.0, |_| true).unwrap();
        let got = freq(&l[9600..33600]);
        assert!((got - hz).abs() < 8.0, "{k}/{p}: {got}");
    }
}

#[test]
fn steps_land_on_the_sample() {
    let bank = Bank::new();
    let mut d = Song::starter("t", 120.0);
    let hat = d.channels.iter().find(|c| c.name == "Hat").unwrap().id.clone();
    d.cur_mut().data.retain(|k, _| *k == hat);
    let (l, _) = render(&d, &bank, None, SR, 0.0, |_| true).unwrap();
    // hats every half beat: 12000 samples apart, silence just before each
    for i in 0..8 {
        let at = i * 12000;
        assert!(rms(&l[at..at + 480]) > 0.01, "step {i}");
        if i > 0 { assert!(rms(&l[at - 100..at - 2]) < rms(&l[at..at + 480]) * 0.1, "step {i} is early"); }
    }
}

#[test]
fn mixer_mute_solo_route_and_pan() {
    let bank = Bank::new();
    let base = one("osc3", "Saw Lead", 60);
    let go = |f: &dyn Fn(&mut Song)| { let mut d = base.clone(); f(&mut d); let (l, r) = render(&d, &bank, None, SR, 0.0, |_| true).unwrap(); (rms(&l), rms(&r)) };
    let ins = base.channels[0].insert.unwrap();
    let (l, r) = go(&|_| ());
    assert!(l > 0.02 && (l - r).abs() < 1e-4);
    assert!(go(&|d| d.mixer[ins].mute = true).0 < 1e-6);
    assert!(go(&|d| d.mixer[ins + 1].solo = true).0 < 1e-6);
    assert!((go(&|d| d.mixer[ins].solo = true).0 - l).abs() < 0.01);
    let half = go(&|d| { d.mixer[ins].route = Some(5); d.mixer[5].vol_db = -6.0206; }).0;
    assert!((half / l - 0.5).abs() < 0.02, "{half} {l}");
    let (pl, pr) = go(&|d| d.mixer[ins].pan = -1.0);
    assert!(pr < 1e-4 && pl > l);
}

#[test]
fn the_ducker_follows_its_source() {
    let bank = Bank::new();
    let mut d = one("supersaw", "Trance Lead", 60);
    let ins = d.channels[0].insert.unwrap();
    let k = d.add_channel("Kick", NewChannel::Sampler("pack:Musi House/Kick.wav"));
    let kin = d.channel(&k).unwrap().insert.unwrap();
    d.cur_mut().data.insert(k.clone(), Cell { steps: steps_from("....x..........."), ..Default::default() });
    d.mixer[kin].route = Some(0);
    let mut f = Fx::new("ducker");
    f.params = json!({"source": kin, "amount": 24, "release": 0.4}).as_object().unwrap().clone();
    d.mixer[ins].fx.push(f);
    // compare with the kick's track silent after the ducker's tap: only the ducked lead is left in the difference
    let (l, _) = render(&d, &bank, None, SR, 0.0, |_| true).unwrap();
    let before = rms(&l[19000..23900]);
    let after = rms(&l[31000..33000]); // the kick is over, the ducker still holds
    assert!(after < before * 0.8, "{before} {after}");
}

#[test]
fn playlist_clips_offsets_mutes_and_audio() {
    let bank = Bank::new();
    let mut d = Song::starter("t", 120.0);
    d.mode = "song".into();
    let p = d.patterns[0].id.clone();
    d.place_pattern(&p, 4.0, 0);
    let ev = musico_core::plan::events(&d);
    assert!(ev.iter().all(|e| e.beat >= 4.0 && e.beat < 8.0) && ev.len() == 12);
    d.playlist.clips[0].off = 2.0; d.playlist.clips[0].len = 1.0;
    assert_eq!(musico_core::plan::events(&d).len(), 3); // kick and two hats from the middle of the pattern
    d.playlist.tracks[0].mute = true;
    assert!(musico_core::plan::events(&d).is_empty());
    d.add_audio("pack:Musi Rock/Crash.wav", "x", 2.0, 2.4, None, Some(1));
    let (l, _) = render(&d, &bank, None, SR, 0.0, |_| true).unwrap();
    assert!(rms(&l[..47900]) < 1e-6 && rms(&l[48000..60000]) > 0.01);
}

#[test]
fn live_engine_loops_and_takes_changes_while_playing() {
    let bank = Bank::new();
    let mut d = one("keys", "Electric Piano", 60);
    let mut pl = Planner::new(SR);
    let (mut e, mut r) = Engine::new(SR, pl.plan(&d, &bank));
    r.send(Cmd::Play(0.0));
    let mut run = |secs: f32| { let mut o = vec![0f32; (secs * SR) as usize * 2]; for c in o.chunks_mut(2 * 333) { e.fill(c, 2); } o };
    assert!(rms(&run(1.0)) > 0.01);
    assert!((r.shared.pos() - 2.0).abs() < 0.01);
    run(1.5);
    assert!(r.shared.pos() < 1.01, "it starts over");
    // swap the instrument under the playhead a few times
    for k in ["organ", "pluck", "citra", "strings", "bass808"] {
        d.channels[0].synth = Some(k.into()); d.channels[0].preset = None;
        assert!(r.send(Cmd::Plan(Box::new(pl.plan(&d, &bank)))));
        let o = run(2.0);
        assert!(rms(&o) > 0.003 && o.iter().all(|x| x.is_finite()), "{k}");
    }
    r.send(Cmd::Stop); run(0.5);
    assert!(rms(&run(0.2)) < 1e-3);
    // a held key sounds until it is let go
    r.send(Cmd::Plan(Box::new({ d.channels[0].synth = Some("organ".into()); pl.plan(&d, &bank) })));
    r.send(Cmd::On { ch: 0, pitch: 60, vel: 100.0 });
    run(1.0); assert!(rms(&run(0.5)) > 0.01);
    r.send(Cmd::Off { ch: 0, pitch: 60 }); run(0.5); assert!(rms(&run(0.2)) < 1e-3);
}

#[test]
fn microphone_is_heard_and_recorded() {
    let bank = Bank::new();
    let d = Song::starter("t", 120.0);
    let (mut e, mut r) = Engine::new(SR, Planner::new(SR).plan(&d, &bank));
    let mut mic = r.mic.take().unwrap(); let mut rec = r.rec.take().unwrap();
    r.send(Cmd::Monitor(Some((3, 1.0)))); r.send(Cmd::Record(true));
    let mut o = vec![0f32; 256];
    let mut heard = 0f32;
    for k in 0..50 { for i in 0..128 { let x = ((k * 128 + i) as f32 * 0.05).sin() * 0.5; mic.push([x, x]).unwrap(); } e.fill(&mut o, 2); heard = heard.max(rms(&o)); }
    assert!(heard > 0.3);
    let n = rec.slots(); assert_eq!(n, 50 * 128 * 2);
    assert!((0..n).map(|_| rec.pop().unwrap().abs()).fold(0.0, f32::max) > 0.45);
}

#[test]
fn songs_keep_everything_through_saving_undo_and_files() {
    let home = std::env::temp_dir().join(format!("musico-{}", uid()));
    let dirs = Dirs { own: home.join("own"), old: home.join("old") };
    // a song as the installed version writes it, with things this version does not know
    let old = dirs.old.join("projects/Old_1");
    std::fs::create_dir_all(old.join("media")).unwrap();
    std::fs::write(old.join("media/take.wav"), b"RIFFx").unwrap();
    let mut v = serde_json::to_value(Song::starter("أغنية", 98.5)).unwrap();
    v["master_pitch"] = json!(3); v["channels"][0]["fancy"] = json!({"a": [1, 2]});
    let ch = v["channels"][0]["id"].as_str().unwrap().to_string();
    v["patterns"][0]["data"][ch] = json!({"steps": [true, false, 90, null], "notes": [{"s": 0, "d": 1, "p": 60, "x": 1}]});
    std::fs::write(old.join("project.json"), v.to_string()).unwrap();
    let raw = std::fs::read(old.join("project.json")).unwrap();

    let l = list(&dirs); assert!(l.len() == 1 && l[0].old && l[0].name == "أغنية");
    let mut doc = Doc::import_old(&dirs, &old).unwrap();
    assert!(doc.folder.join("media/take.wav").exists() && doc.folder.starts_with(&dirs.own));
    doc.edit(|d| d.bpm = 120.0);
    assert!(doc.dirty()); doc.keep().unwrap();
    // as after a crash: the working copy is offered and brings the change back
    let mut again = Doc::open(&doc.folder).unwrap();
    assert!(again.recovery && again.song().bpm == 98.5);
    again.recover().unwrap(); assert_eq!(again.song().bpm, 120.0);
    assert!(again.undo() && again.song().bpm == 98.5 && again.redo() && again.song().bpm == 120.0);
    again.begin(); for i in 0..5 { again.edit(|d| d.bpm = 100.0 + f64::from(i)); } again.end();
    again.undo(); assert_eq!(again.song().bpm, 120.0);
    again.save().unwrap(); assert!(!again.dirty());

    let file = home.join("song.musico");
    again.export_file(&file, &dirs).unwrap();
    let back = Doc::import_file(&dirs, &file).unwrap();
    assert!(back.folder.join("media/take.wav").exists());
    let j = serde_json::to_value(&**back.song()).unwrap();
    assert_eq!(j["master_pitch"], 3); assert_eq!(j["channels"][0]["fancy"]["a"][1], 2);
    let st = &back.song().patterns[0].data[&back.song().channels[0].id];
    assert_eq!(st.steps.iter().map(|s| s.vel()).collect::<Vec<_>>(), [Some(100.0), None, Some(90.0), None]);
    assert_eq!(std::fs::read(old.join("project.json")).unwrap(), raw, "the installed version's song must stay as it was");
    std::fs::remove_dir_all(home).unwrap();
}

/// The engine must keep far ahead of the driver, even on a busy song.
#[test]
fn a_busy_song_renders_much_faster_than_it_plays() {
    let bank = Bank::new();
    let mut d = Song::starter("t", 140.0);
    for (k, p) in [("supersaw", "Trance Lead"), ("strings", "Cinematic Strings"), ("osc3", "Saw Lead"), ("citra", "Cinematic Ensemble"), ("brass", "Brass Section")] {
        let id = d.add_channel(k, NewChannel::Synth(k, p));
        let ins = d.channel(&id).unwrap().insert.unwrap();
        d.mixer[ins].fx = vec![Fx::new("eq"), Fx::new("comp"), Fx::new("reverb")];
        d.cur_mut().data.insert(id, Cell { notes: (0..16).map(|i| Note { s: f64::from(i / 4), d: 1.0, p: 48 + (i % 4) * 4 + i / 4, v: 100.0, ..Default::default() }).collect(), ..Default::default() });
    }
    let t = std::time::Instant::now();
    let (l, _) = render(&d, &bank, None, SR, 3.0, |_| true).unwrap();
    let (took, plays) = (t.elapsed().as_secs_f32(), l.len() as f32 / SR);
    println!("{:.1}x faster than real time", plays / took);
    assert!(took < plays * 0.7);
}

/// A plugin that only gives back its input, later.
struct Slow { past: std::collections::VecDeque<[f32; 2]>, out: Vec<[f32; 2]> }
impl musico_core::plug::Plug for Slow {
    fn begin(&mut self, _: &[musico_core::plug::Note], x: Option<(&[f32], &[f32])>, _: &musico_core::plug::When) {
        let (l, r) = x.unwrap();
        for i in 0..l.len() { self.past.push_back([l[i], r[i]]); self.out.push(self.past.pop_front().unwrap()); }
    }
    fn end(&mut self, l: &mut [f32], r: &mut [f32]) -> bool { for (i, x) in self.out.drain(..).enumerate() { (l[i], r[i]) = (x[0], x[1]); } true }
}
const HELD: usize = 1000;
struct Rack;
impl musico_core::plug::Plugs for Rack {
    fn rev(&self, _: &str) -> u64 { 1 }
    fn open(&self, _: &str) -> Option<Box<dyn musico_core::plug::Plug>> { Some(Box::new(Slow { past: vec![[0.0; 2]; HELD].into(), out: vec![] })) }
    fn late(&self, _: &str) -> usize { HELD }
}
#[test]
fn slow_plugins_do_not_pull_the_song_apart() {
    let bank = Bank::new();
    let clean = Song::starter("t", 120.0);
    let vst = |mix: f32| serde_json::from_value::<Fx>(json!({"id": uid(), "type": "vst", "enabled": true, "mix": mix, "params": {}})).unwrap();
    let mut d = clean.clone();
    // one after another, half mixed in, and on the master
    let track = d.channels[0].insert.unwrap();
    d.mixer[track].fx.push(vst(1.0));
    d.mixer[track].fx.push(vst(0.5));
    d.mixer[0].fx.push(vst(1.0));
    let (a, _) = render(&clean, &bank, None, SR, 0.0, |_| true).unwrap();
    let (b, _) = render(&d, &bank, Some(std::sync::Arc::new(Rack)), SR, 0.0, |_| true).unwrap();
    assert_eq!(a.len(), b.len());
    let off = a.iter().zip(&b).fold(0f32, |m, (x, y)| m.max((x - y).abs()));
    assert!(off < 1e-4 && rms(&a) > 0.01, "the two differ by {off}");
}

#[test]
fn an_eye_sees_the_notes_of_a_channel() {
    let mut s = Song::starter("Eye", 120.0);
    let id = s.add_channel("Lead", NewChannel::Synth("osc3", ""));
    let k = s.channels.iter().position(|c| c.id == id).unwrap() as u32;
    let plan = Planner::new(48000.0).plan(&std::sync::Arc::new(s), &Bank::new());
    let (mut e, mut r) = Engine::new(48000.0, plan);
    r.shared.eyes[1].watch(Some(k));
    let run = |e: &mut Engine| for _ in 0..40 { e.fill(&mut [0.0; 512], 2); };
    r.send(Cmd::On { ch: k, pitch: 60, vel: 100.0 });
    run(&mut e);
    assert_eq!((r.shared.eyes[1].notes(), r.shared.eyes[1].hits()[60]), (vec![60], 1));
    assert!(r.shared.eyes[1].wave().iter().any(|x| x.abs() > 0.01));
    r.send(Cmd::Off { ch: k, pitch: 60 });
    run(&mut e);
    assert!(r.shared.eyes[1].notes().is_empty() && r.shared.eyes[0].hits()[60] == 0);
}

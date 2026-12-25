//! Alone in its file: tests of one file run at the same time and take the processor from each other, files run one by one.
use musico_core::engine::render;
use musico_core::model::*;
use musico_core::sample::Bank;

const SR: f32 = 48000.0;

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

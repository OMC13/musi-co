//! What each instrument and effect costs, as a share of one core in real time.
use musico_core::{defs::defs, engine::render, model::*, sample::Bank};
fn main() {
    let bank = Bank::new();
    let song = |f: &dyn Fn(&mut Song, &str)| {
        let mut d = Song::starter("t", 120.0);
        d.channels.clear();
        d.cur_mut().data.clear();
        f(&mut d, "");
        let t = std::time::Instant::now();
        let (l, _) = render(&d, &bank, None, 48000.0, 4.0, |_| true).unwrap();
        100.0 * t.elapsed().as_secs_f32() / (l.len() as f32 / 48000.0)
    };
    let empty = song(&|_, _| ());
    println!("empty {empty:.2}%");
    for (k, u) in &defs().instruments {
        let mut all: Vec<(f32, &String)> = u.presets.keys().map(|p| (song(&|d, _| {
            let id = d.add_channel(k, NewChannel::Synth(k, p));
            d.cur_mut().data.insert(id, Cell { notes: (0..16).map(|i| Note { s: f64::from(i / 4), d: 1.0, p: 48 + (i % 4) * 4 + i / 4, v: 100.0, ..Default::default() }).collect(), ..Default::default() });
        }) - empty, p)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{k}: {:.2}% {} ... {:.2}%", all[0].0, all[0].1, all.last().unwrap().0);
    }
    for (k, _) in &defs().effects {
        println!("fx {k}: {:.2}%", song(&|d, _| d.mixer[1].fx.push(Fx::new(k))) - empty);
    }
}

//! The song, made ready for the audio thread: every note as an event, every knob resolved, new instruments and effects
//! already built. The window makes a plan after each change; the audio thread only swaps it in.
use crate::defs::{effect, instrument, num, resolve};
use crate::engine::ChanRt;
use crate::fx::{self, Proc};
use crate::model::{Params, Pattern, Song};
use crate::plug::{PlugFx, Plugs};
use crate::sample::{Bank, Sample};
use crate::voice::{Kind, Patch};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

pub fn key(id: &str) -> u64 { let mut h = DefaultHasher::new(); id.hash(&mut h); h.finish() }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event { pub beat: f64, pub ch: u32, pub pitch: i32, pub vel: f32, pub dur: f64 }
pub struct Region { pub ch: u32, pub start: f64, pub len: f64, pub off: f64, pub smp: Arc<Sample> }

/// Holds sound back, so that what a slow plugin works on and everything else arrive together.
#[derive(Default)]
pub struct Delay { buf: Vec<[f32; 2]>, at: usize }
impl Delay {
    fn new(n: usize) -> Delay { Delay { buf: vec![[0.0; 2]; n], at: 0 } }
    pub fn on(&self) -> bool { !self.buf.is_empty() }
    pub fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        if self.buf.is_empty() { return; }
        for (x, y) in l.iter_mut().zip(r) {
            let b = std::mem::replace(&mut self.buf[self.at], [*x, *y]);
            (*x, *y) = (b[0], b[1]);
            self.at = (self.at + 1) % self.buf.len();
        }
    }
    /// Goes on with what an earlier one still holds.
    pub fn follow(&mut self, old: &mut Delay) { if self.buf.len() == old.buf.len() { std::mem::swap(self, old); } }
}

pub struct ChanPlan { pub key: u64, pub patch: Option<Patch>, pub gain: f32, pub pan: f32, pub insert: usize, pub audio_mono: bool, pub late: Delay, pub rt: Option<Box<ChanRt>> }
pub struct FxPlan { pub key: u64, pub on: bool, pub mix: f32, pub params: Params, pub side: Option<usize>, pub late: usize, pub dry: Delay, pub proc: Option<Box<dyn Proc>> }
pub struct InsPlan { pub fx: Vec<FxPlan>, pub gain: f32, pub pan: f32, pub audible: bool, pub route: usize,
    /// For the audio clips that begin here, and for what goes on to the next track.
    pub clips: Delay, pub late: Delay }

pub struct Plan {
    pub bpm: f64, pub sig: f64, pub song_mode: bool, pub loop_len: f64, pub empty: bool,
    pub chans: Vec<ChanPlan>, pub ins: Vec<InsPlan>, pub order: Vec<usize>, pub events: Vec<Event>, pub regions: Vec<Region>,
    /// How many samples the whole mix comes late.
    pub late: usize,
}

/// Makes plans, and remembers what the audio thread already has so only new things are built.
pub struct Planner { pub plugs: Option<Arc<dyn Plugs>>, sr: f32, chans: HashMap<u64, String>, fx: HashMap<u64, String>, waves: std::collections::VecDeque<Arc<crate::dsp::Wave>> }

impl Planner {
    pub fn new(sr: f32) -> Planner { Planner { plugs: None, sr, chans: HashMap::new(), fx: HashMap::new(), waves: Default::default() } }

    pub fn plan(&mut self, d: &Song, bank: &Bank) -> Plan { self.build(d, &|s| bank.get(s)) }
    /// For export: waits until every sound is loaded.
    pub fn plan_wait(&mut self, d: &Song, bank: &Bank) -> Plan { self.build(d, &|s| bank.wait(s).ok()) }

    fn build(&mut self, d: &Song, get: &dyn Fn(&str) -> Option<Arc<Sample>>) -> Plan {
        let bpm = d.bpm as f32;
        let (mut kc, mut kf) = (HashMap::new(), HashMap::new());
        let slow = |id: &str| self.plugs.as_ref().map_or(0, |p| p.late(id)).min(self.sr as usize);
        let mut chans: Vec<ChanPlan> = d.channels.iter().map(|c| {
            let k = key(&c.id);
            let kind = match c.kind.as_str() { "sampler" => Some(Kind::Sampler), "synth" => c.synth.as_deref().and_then(Kind::named), _ => None };
            let patch = kind.map(|kd| {
                let u = instrument(if kd == Kind::Sampler { "sampler" } else { c.synth.as_deref().unwrap_or("") });
                let p = u.map(|u| resolve(u, c.preset.as_deref(), &c.params)).unwrap_or_default();
                let keys = if kd == Kind::Real { crate::real::Keys::get(crate::defs::text(&p, "lib"), get) } else { None };
                Patch { keys, ..Patch::new(kd, p, c.root, if kd == Kind::Sampler { c.sample.as_deref().and_then(get) } else { None }) }
            });
            let from = self.plugs.as_ref().filter(|_| c.kind == "vst");
            let sig = format!("{kind:?} {}", from.map_or(0, |p| p.rev(&c.id)));
            let rt = (self.chans.get(&k) != Some(&sig)).then(|| Box::new(ChanRt::new(patch.as_ref(), from.and_then(|p| p.open(&c.id)), self.sr)));
            kc.insert(k, sig);
            let audio = if c.kind == "audio" { c.file.as_deref().and_then(get) } else { None };
            ChanPlan { key: k, patch, gain: if c.mute { 0.0 } else { c.vol }, pan: c.pan, insert: c.insert.unwrap_or(0).min(d.mixer.len() - 1), audio_mono: audio.is_some_and(|s| s.r.is_none()), late: Delay::default(), rt }
        }).collect();

        let solo = d.mixer.iter().skip(1).any(|m| m.solo);
        let n = d.mixer.len();
        let mut ins: Vec<InsPlan> = d.mixer.iter().enumerate().map(|(i, m)| InsPlan {
            fx: m.fx.iter().filter_map(|f| {
                if f.kind == "vst" {
                    let (k, sig) = (key(&f.id), format!("vst {}", self.plugs.as_ref().map_or(0, |p| p.rev(&f.id))));
                    let proc = (self.fx.get(&k) != Some(&sig)).then(|| Box::new(PlugFx(self.plugs.as_ref().and_then(|p| p.open(&f.id)))) as Box<dyn Proc>);
                    kf.insert(k, sig);
                    return Some(FxPlan { key: k, on: f.enabled, mix: f.mix.clamp(0.0, 1.0), params: Params::default(), side: None, late: if f.enabled { slow(&f.id) } else { 0 }, dry: Delay::default(), proc });
                }
                let u = effect(&f.kind)?;
                let params = resolve(u, None, &f.params);
                let k = key(&f.id);
                let sig = fx::rebuild_key(&f.kind, &params);
                let proc = if self.fx.get(&k) != Some(&sig) { Some(fx::make(&f.kind, &params, self.sr, bpm)?) } else { None };
                kf.insert(k, sig);
                let side = (f.kind == "ducker").then(|| num(&params, "source") as usize).filter(|s| *s < n && *s != i);
                Some(FxPlan { key: k, on: f.enabled, mix: f.mix.clamp(0.0, 1.0), params, side, late: 0, dry: Delay::default(), proc })
            }).collect(),
            gain: 10f32.powf(m.vol_db / 20.0), pan: m.pan, audible: !m.mute && (i == 0 || !solo || m.solo), route: m.route.filter(|r| *r != i).unwrap_or(0).min(n - 1), clips: Delay::default(), late: Delay::default(),
        }).collect();
        (self.chans, self.fx) = (kc, kf);
        // notes may still sound with a wave from an earlier plan: keep the last ones, so the audio thread never frees one
        self.waves.extend(chans.iter().filter_map(|c| c.patch.as_ref()).flat_map(|p| p.layers.iter().map(|l| &l.patch).chain([p])).filter_map(|p| p.wave.clone()));
        while self.waves.len() > 512 { self.waves.pop_front(); }

        let order = order(&ins);
        let slow: Vec<usize> = d.channels.iter().map(|c| if c.kind == "vst" { slow(&c.id) } else { 0 }).collect();
        let late = line_up(&mut chans, &slow, &mut ins, &order);
        let loop_len = if d.song_mode() { d.song_beats() } else { d.pattern_beats(d.cur()) };
        Plan { bpm: d.bpm, sig: d.sig, song_mode: d.song_mode(), loop_len, empty: d.playlist.clips.is_empty(), order, late, chans, ins, events: events(d), regions: regions(d, get) }
    }
}

/// Everything that meets on a track waits for the slowest. Tells how late the whole mix is. The ducker's other track is
/// not waited for.
fn line_up(chans: &mut [ChanPlan], slow: &[usize], ins: &mut [InsPlan], order: &[usize]) -> usize {
    let mut comes = vec![0usize; ins.len()];
    let mut goes = vec![0usize; ins.len()];
    for (c, s) in chans.iter().zip(slow) { comes[c.insert] = comes[c.insert].max(*s); }
    for &i in order {
        goes[i] = comes[i] + ins[i].fx.iter().map(|f| f.late).sum::<usize>();
        if i != 0 { let to = ins[i].route; comes[to] = comes[to].max(goes[i]); }
    }
    for (c, s) in chans.iter_mut().zip(slow) { c.late = Delay::new(comes[c.insert] - s); }
    for i in 0..ins.len() {
        let to = ins[i].route;
        let m = &mut ins[i];
        m.clips = Delay::new(comes[i]);
        // tracks that feed each other in a circle can't all be on time
        if i != 0 { m.late = Delay::new(comes[to].saturating_sub(goes[i])); }
        for f in &mut m.fx { f.dry = Delay::new(f.late); }
    }
    goes[0]
}

/// Tracks in the order they must be mixed: a track after everything that feeds it, the master last.
fn order(ins: &[InsPlan]) -> Vec<usize> {
    fn visit(i: usize, ins: &[InsPlan], seen: &mut [bool], out: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[i], true) { return; }
        for j in 1..ins.len() { if j != i && ins[j].route == i { visit(j, ins, seen, out); } }
        for f in &ins[i].fx { if let Some(s) = f.side.filter(|s| *s != 0) { visit(s, ins, seen, out); } }
        out.push(i);
    }
    let (mut seen, mut out) = (vec![false; ins.len()], vec![]);
    visit(0, ins, &mut seen, &mut out);
    // tracks that only feed each other in a circle still get their turn
    for i in 0..ins.len() { visit(i, ins, &mut seen, &mut out); }
    out.retain(|i| *i != 0);
    out.push(0);
    out
}

/// Every note of what is playing (the pattern or the whole song), in order.
pub fn events(d: &Song) -> Vec<Event> {
    let chans: HashMap<&str, (u32, i32)> = d.channels.iter().enumerate().map(|(i, c)| (c.id.as_str(), (i as u32, c.root))).collect();
    let mut out = vec![];
    let mut emit = |p: &Pattern, base: f64, from: f64, to: f64| {
        for (cid, cell) in &p.data {
            let Some(&(ch, root)) = chans.get(cid.as_str()) else { continue };
            for (i, s) in cell.steps.iter().enumerate() {
                let beat = base + i as f64 * 0.25;
                if let Some(vel) = s.vel().filter(|_| beat >= from - 1e-9 && beat < to - 1e-9) { out.push(Event { beat: beat.max(0.0), ch, pitch: root, vel, dur: 0.25 }); }
            }
            for n in &cell.notes {
                let beat = base + n.s;
                if beat >= from - 1e-9 && beat < to - 1e-9 { out.push(Event { beat: beat.max(0.0), ch, pitch: n.p, vel: n.v, dur: n.d.min(to - beat) }); }
            }
        }
    };
    if !d.song_mode() {
        emit(d.cur(), 0.0, 0.0, f64::MAX);
    } else {
        for c in &d.playlist.clips {
            if c.kind != "pattern" || c.mute || d.playlist.tracks.get(c.track).is_some_and(|t| t.mute) { continue; }
            let Some(p) = d.pattern(&c.target) else { continue };
            let (pl, end) = (d.pattern_beats(p), c.start + c.len);
            let mut base = c.start - c.off.rem_euclid(pl);
            while base < end { emit(p, base, c.start, end); base += pl; }
        }
    }
    out.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    out
}

fn regions(d: &Song, get: &dyn Fn(&str) -> Option<Arc<Sample>>) -> Vec<Region> {
    if !d.song_mode() { return vec![]; }
    d.playlist.clips.iter().filter(|c| c.kind == "audio" && !c.mute && !d.playlist.tracks.get(c.track).is_some_and(|t| t.mute)).filter_map(|c| {
        let ch = d.channels.iter().position(|x| x.id == c.target)?;
        Some(Region { ch: ch as u32, start: c.start, len: c.len, off: c.off, smp: get(d.channels[ch].file.as_deref()?)? })
    }).collect()
}

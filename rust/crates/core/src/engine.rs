//! The audio engine: plays the plan, one small block at a time. Runs inside the driver's own callback, so what you play
//! or sing passes straight through. It never allocates, locks or waits.
use crate::fx::Ctx;
use crate::live::{APART, CLICKS, Do, LOOK, Listener, News, Setup};
use crate::looper::{self, Looper};
use crate::plan::{Plan, Planner};
use crate::sample::{Bank, Sample};
use crate::plug::{Plug, PlugVoice, When};
use crate::voice::{BLOCK, Patch, Voices, strip_pan};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

pub const METERS: usize = 128;
pub const SCOPE: usize = 2048;

/// What the engine tells the window, read without waiting.
/// How many channels can be looked at closely at once.
pub const EYES: usize = 4;
const WAVE: usize = 1024;
/// A close look at one channel, for the pictures in its instrument's window: its wave, its notes and its layers.
pub struct Eye { chan: AtomicU32, at: AtomicU32, wave: Vec<AtomicU32>, notes: [AtomicU32; 4], hits: Vec<AtomicU32>, layers: [AtomicU32; 4] }
impl Eye {
    fn new() -> Eye { let z = || AtomicU32::new(0); Eye { chan: AtomicU32::new(u32::MAX), at: z(), wave: (0..WAVE).map(|_| z()).collect(), notes: [z(), z(), z(), z()], hits: (0..128).map(|_| z()).collect(), layers: [z(), z(), z(), z()] } }
    /// Looks at a channel, by its place in the plan, or at none.
    pub fn watch(&self, chan: Option<u32>) { self.chan.store(chan.unwrap_or(u32::MAX), Relaxed); }
    pub fn wave(&self) -> Vec<f32> { let a = self.at.load(Relaxed) as usize; (0..WAVE).map(|i| f32::from_bits(self.wave[(a + i) % WAVE].load(Relaxed))).collect() }
    /// The notes that are held now.
    pub fn notes(&self) -> Vec<i32> { (0..128).filter(|p| self.notes[*p as usize / 32].load(Relaxed) >> (p % 32) & 1 == 1).collect() }
    /// How often each note has begun.
    pub fn hits(&self) -> Vec<u32> { self.hits.iter().map(|h| h.load(Relaxed)).collect() }
    /// How many notes each layer of a layered instrument plays.
    pub fn layers(&self) -> [u32; 4] { std::array::from_fn(|i| self.layers[i].load(Relaxed)) }
    fn see(&self, l: &[f32], r: &[f32], v: Option<&Voices>, held: impl Iterator<Item = u8>) {
        let a = self.at.load(Relaxed) as usize;
        for i in 0..l.len() { self.wave[(a + i) % WAVE].store(((l[i] + r[i]) * 0.5).to_bits(), Relaxed); }
        self.at.store(((a + l.len()) % WAVE) as u32, Relaxed);
        let (mut bits, mut layers) = ([0u32; 4], [0u32; 4]);
        let mut note = |p: i32, layer: u8, began: bool, holds: bool| {
            let Some(h) = usize::try_from(p).ok().and_then(|p| self.hits.get(p)) else { return };
            if began { h.store(h.load(Relaxed).wrapping_add(1), Relaxed); }
            if holds { bits[p as usize / 32] |= 1 << (p % 32); if let Some(n) = layers.get_mut(layer as usize) { *n += 1; } }
        };
        if let Some(v) = v { v.each(l.len() as u32, &mut note); }
        for p in held { let was = self.notes[p as usize / 32].load(Relaxed) >> (p % 32) & 1 == 1; note(i32::from(p), 0, !was, true); }
        for i in 0..4 { self.notes[i].store(bits[i], Relaxed); self.layers[i].store(layers[i], Relaxed); }
    }
}

pub struct Shared {
    pub playing: AtomicBool, pub recording: AtomicBool, pos: AtomicU64, rec_at: AtomicU64, load: AtomicU32,
    peaks: Vec<[AtomicU32; 2]>, chans: Vec<AtomicU32>, scope: Vec<AtomicU32>, at: AtomicU32, pub input: [AtomicU32; 2],
    /// How many samples plugins hold the mix back.
    pub late: AtomicU32, pub voices: AtomicU32, pub eyes: [Eye; EYES],
}
impl Shared {
    fn new() -> Shared {
        let z = || AtomicU32::new(0);
        Shared { playing: AtomicBool::new(false), recording: AtomicBool::new(false), pos: AtomicU64::new(0), rec_at: AtomicU64::new(0), load: z(), peaks: (0..METERS).map(|_| [z(), z()]).collect(), chans: (0..METERS).map(|_| z()).collect(),
            scope: (0..SCOPE).map(|_| z()).collect(), at: z(), input: [z(), z()], late: z(), voices: z(), eyes: std::array::from_fn(|_| Eye::new()) }
    }
    pub fn pos(&self) -> f64 { f64::from_bits(self.pos.load(Relaxed)) }
    /// The beat where the last recording began.
    pub fn rec_at(&self) -> f64 { f64::from_bits(self.rec_at.load(Relaxed)) }
    pub fn set_pos(&self, p: f64) { self.pos.store(p.to_bits(), Relaxed) }
    /// Share of the available time the engine needs, 0 to 1.
    pub fn load(&self) -> f32 { f32::from_bits(self.load.load(Relaxed)) }
    /// The loudest level of a mixer track since the last look.
    pub fn take_peak(&self, i: usize) -> [f32; 2] { self.peaks.get(i).map_or([0.0; 2], |p| [f32::from_bits(p[0].swap(0, Relaxed)), f32::from_bits(p[1].swap(0, Relaxed))]) }
    pub fn take_channel(&self, i: usize) -> f32 { self.chans.get(i).map_or(0.0, |p| f32::from_bits(p.swap(0, Relaxed))) }
    pub fn take_input(&self) -> f32 { f32::from_bits(self.input[0].swap(0, Relaxed)).max(f32::from_bits(self.input[1].swap(0, Relaxed))) }
    pub fn scope(&self) -> Vec<f32> { let a = self.at.load(Relaxed) as usize; (0..SCOPE).map(|i| f32::from_bits(self.scope[(a + i) % SCOPE].load(Relaxed))).collect() }
    fn up(a: &AtomicU32, v: f32) { if v > f32::from_bits(a.load(Relaxed)) { a.store(v.to_bits(), Relaxed); } }
}

pub enum Cmd {
    Plan(Box<Plan>),
    Play(f64), Stop, Seek(f64),
    On { ch: u32, pitch: i32, vel: f32 }, Off { ch: u32, pitch: i32 }, Panic,
    Preview(Option<Arc<Sample>>),
    Metronome(bool),
    /// Send the microphone to this mixer track, this loud, to hear it (none: not heard).
    Monitor(Option<(usize, f32)>), InputGain(f32),
    Record(bool),
    /// Voice Live: a listener to start with, or none to stop; then its settings as they change.
    Live(Option<Box<Listener>>), LiveSet(Box<Setup>),
    /// Clicks to clap along with, for a listener that is training: `News::Round` then says how late the claps came in.
    Measure(bool),
    /// The looper, and what its buttons do.
    Looper(Box<Looper>), Loop(looper::Do),
}

pub struct ChanRt { pub voices: Option<Voices>, pub plug: Option<PlugVoice>, gain: f32, pan: f32 }
impl ChanRt { pub fn new(p: Option<&Patch>, plug: Option<Box<dyn Plug>>, sr: f32) -> ChanRt { ChanRt { voices: p.map(|p| Voices::new(p, sr)), plug: plug.map(PlugVoice::new), gain: -1.0, pan: 0.0 } } }

struct Bus { inl: [f32; BLOCK], inr: [f32; BLOCK], clips: [[f32; BLOCK]; 2], some: bool, l: [f32; BLOCK], r: [f32; BLOCK], gain: f32, pan: f32, idle: u32 }

/// What the audio thread is done with. The window throws it away, because that can take time.
pub enum Old { Plan(#[allow(dead_code)] Box<Plan>), Live(#[allow(dead_code)] Box<Listener>), Set(#[allow(dead_code)] Box<Setup>), Looper(Box<Looper>), Loop(#[allow(dead_code)] looper::Do) }

/// The window's end of the wire.
pub struct Remote { pub tx: Producer<Cmd>, trash: Consumer<Old>, pub live: Consumer<News>, pub shared: Arc<Shared>, pub rec: Option<Consumer<f32>>, pub mic: Option<Producer<[f32; 2]>>,
    /// A second way in for notes, for the MIDI keyboards' own threads.
    pub keys: Option<Producer<Cmd>> }
impl Remote {
    /// False when the engine is not listening (no device runs).
    pub fn send(&mut self, c: Cmd) -> bool { while self.trash.pop().is_ok() {} self.tx.push(c).is_ok() }
    /// The looper with its loops, after the engine has ended.
    pub fn rescue(&mut self) -> Option<Box<Looper>> { std::iter::from_fn(|| self.trash.pop().ok()).find_map(|o| if let Old::Looper(l) = o { Some(l) } else { None }) }
}

/// The delay test: the samples since it began, the clicks made, what came in after each.
struct Trial { clock: u64, made: usize, heard: [Option<f32>; CLICKS] }
pub struct Engine {
    sr: f32, plan: Box<Plan>, rx: Consumer<Cmd>, keys: Consumer<Cmd>, trash: Producer<Old>, live: Option<Box<Listener>>, looper: Option<Box<Looper>>, news: Producer<News>, trial: Option<Trial>, shared: Arc<Shared>,
    bus: Vec<Bus>, playing: bool, pos: f64, len: f64, once: bool, fresh: bool,
    preview: Option<(Arc<Sample>, f64, f32)>, old_preview: Option<Arc<Sample>>,
    metro: bool, click: (f32, f32, f32), // phase, step, level
    mic: Consumer<[f32; 2]>, rec: Producer<f32>, recording: bool, monitor: Option<(usize, f32)>, in_gain: f32,
    carry: usize, outl: [f32; BLOCK], outr: [f32; BLOCK],
}

const BUSES: usize = 512;

/// Numbers too small to hear count as zero while this lives: fading tails would otherwise make the processor crawl.
pub struct QuickMath(u32);
impl QuickMath {
    #[cfg(target_arch = "x86_64")]
    pub fn on() -> QuickMath {
        let mut old = 0u32;
        // SAFETY: only reads and sets this thread's rounding flags (flush-to-zero, denormals-are-zero); Drop puts them back.
        unsafe {
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut old, options(nostack));
            let new = old | 0x8040;
            std::arch::asm!("ldmxcsr [{}]", in(reg) &new, options(nostack, readonly));
        }
        QuickMath(old)
    }
    #[cfg(not(target_arch = "x86_64"))]
    pub fn on() -> QuickMath { QuickMath(0) }
}
impl Drop for QuickMath {
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: restores the flags read in `on`.
        unsafe { std::arch::asm!("ldmxcsr [{}]", in(reg) &self.0, options(nostack, readonly)); }
    }
}

impl Drop for Engine { fn drop(&mut self) { if let Some(l) = self.looper.take() { let _ = self.trash.push(Old::Looper(l)); } } }
impl Engine {
    pub fn new(sr: f32, plan: Plan) -> (Engine, Remote) {
        let (tx, rx) = RingBuffer::new(1024);
        let (kp, keys) = RingBuffer::new(256);
        let (tt, tr) = RingBuffer::new(1100);
        let (mp, mc) = RingBuffer::new((sr * 0.5) as usize);
        let (np, nc) = RingBuffer::new(2048);
        let (rp, rc) = RingBuffer::new((sr * 20.0) as usize);
        let shared = Arc::new(Shared::new());
        let bus = (0..BUSES).map(|_| Bus { inl: [0.0; BLOCK], inr: [0.0; BLOCK], clips: [[0.0; BLOCK]; 2], some: false, l: [0.0; BLOCK], r: [0.0; BLOCK], gain: -1.0, pan: 0.0, idle: 0 }).collect();
        let e = Engine { sr, plan: Box::new(plan), rx, keys, trash: tt, live: None, looper: None, news: np, trial: None, shared: shared.clone(), bus, playing: false, pos: 0.0, len: 4.0, once: false, fresh: false, preview: None, old_preview: None, metro: false, click: (0.0, 0.0, 0.0),
            mic: mc, rec: rp, recording: false, monitor: None, in_gain: 1.0, carry: BLOCK, outl: [0.0; BLOCK], outr: [0.0; BLOCK] };
        (e, Remote { tx, trash: tr, live: nc, shared, rec: Some(rc), mic: Some(mp), keys: Some(kp) })
    }

    fn swap(&mut self, mut new: Box<Plan>) {
        for c in &mut new.chans {
            if let Some(o) = self.plan.chans.iter_mut().find(|o| o.key == c.key) { if c.rt.is_none() { c.rt = o.rt.take(); } c.late.follow(&mut o.late); }
        }
        for (m, o) in new.ins.iter_mut().zip(&mut self.plan.ins) { m.clips.follow(&mut o.clips); m.late.follow(&mut o.late); }
        for m in &mut new.ins {
            for f in &mut m.fx {
                if f.dry.on() && let Some(o) = self.plan.ins.iter_mut().flat_map(|o| &mut o.fx).find(|o| o.key == f.key) { f.dry.follow(&mut o.dry); }
                if f.proc.is_none() {
                    f.proc = self.plan.ins.iter_mut().flat_map(|o| &mut o.fx).find(|o| o.key == f.key).and_then(|o| o.proc.take());
                    if let Some(p) = &mut f.proc { p.set(&f.params, new.bpm as f32); }
                }
            }
        }
        self.shared.late.store(new.late as u32, Relaxed);
        let was = std::mem::replace(&mut self.plan, new);
        let _ = self.trash.push(Old::Plan(was)); // thrown away by the window
        if self.playing { self.set_len(self.pos); if !self.recording && self.pos >= self.len { self.pos %= self.len; } }
    }
    /// How far to play before starting over. Song mode plays on past its end to the next bar.
    fn set_len(&mut self, from: f64) {
        let p = &self.plan;
        self.len = if !p.song_mode { p.loop_len } else if p.empty { 512.0 * p.sig } else if from < p.loop_len { p.loop_len } else { ((from + 1e-6) / p.sig).ceil() * p.sig + p.sig };
    }
    fn quiet(&mut self) { for c in &mut self.plan.chans { if let Some(p) = c.rt.as_mut().and_then(|r| r.plug.as_mut()) { p.all_off(); } if let Some(v) = c.rt.as_mut().and_then(|r| r.voices.as_mut()) { v.all_off(); } } }

    /// Lets go of the notes a voice holds, on the channel they began on.
    fn release(&mut self) {
        let Some(l) = &self.live else { return };
        let Some(rt) = self.plan.chans.iter_mut().find(|c| Some(c.key) == l.set.melody).map(|c| (&c.patch, c.rt.as_mut())) else { return };
        let (patch, Some(rt)) = rt else { return };
        for p in l.sounding() { if let (Some(a), Some(v)) = (patch, &mut rt.voices) { v.note_off(a, *p); } if let Some(v) = &mut rt.plug { v.note_off(*p); } }
    }

    fn commands(&mut self) {
        while let Ok(c) = self.rx.pop().or_else(|_| self.keys.pop()) {
            match c {
                Cmd::Plan(p) => self.swap(p),
                Cmd::Play(b) => { self.quiet(); self.pos = b.max(0.0); if self.recording { self.shared.rec_at.store(self.pos.to_bits(), Relaxed); } self.set_len(self.pos); self.playing = true; self.fresh = true; }
                Cmd::Stop => { self.playing = false; self.quiet(); }
                Cmd::Seek(b) => { if self.playing { self.quiet(); } self.pos = b.max(0.0); self.set_len(self.pos); self.fresh = true; }
                Cmd::On { ch, pitch, vel } => if let Some(c) = self.plan.chans.get_mut(ch as usize) {
                    if let (Some(p), Some(v)) = (&c.patch, c.rt.as_mut().and_then(|r| r.voices.as_mut())) { v.note_on(p, pitch, vel, 0, None); }
                    if let Some(p) = c.rt.as_mut().and_then(|r| r.plug.as_mut()) { p.note_on(pitch, vel, 0, None); }
                },
                Cmd::Off { ch, pitch } => if let Some(c) = self.plan.chans.get_mut(ch as usize) {
                    if let (Some(p), Some(v)) = (&c.patch, c.rt.as_mut().and_then(|r| r.voices.as_mut())) { v.note_off(p, pitch); }
                    if let Some(p) = c.rt.as_mut().and_then(|r| r.plug.as_mut()) { p.note_off(pitch); }
                },
                Cmd::Panic => self.quiet(),
                Cmd::Preview(s) => { self.old_preview = None; self.old_preview = std::mem::replace(&mut self.preview, s.map(|s| (s, 0.0, 1.0))).map(|p| p.0); }
                Cmd::Metronome(on) => self.metro = on,
                Cmd::Monitor(m) => self.monitor = m,
                Cmd::InputGain(g) => self.in_gain = g,
                Cmd::Live(l) => { self.release(); if let Some(o) = std::mem::replace(&mut self.live, l) { let _ = self.trash.push(Old::Live(o)); } }
                Cmd::Measure(on) => self.trial = on.then_some(Trial { clock: 0, made: 0, heard: [None; CLICKS] }),
                Cmd::LiveSet(s) => { if self.live.as_ref().is_some_and(|l| l.set.melody != s.melody) { self.release(); } let o = match &mut self.live { Some(l) => l.change(s), None => s }; let _ = self.trash.push(Old::Set(o)); }
                Cmd::Looper(l) => if let Some(o) = self.looper.replace(l) { let _ = self.trash.push(Old::Looper(o)); },
                Cmd::Loop(d) => match &mut self.looper { Some(l) => l.act(d), None => { let _ = self.trash.push(Old::Loop(d)); } },
                Cmd::Record(on) => { self.recording = on; if on { self.shared.rec_at.store(self.pos.to_bits(), Relaxed); } self.shared.recording.store(on, Relaxed); }
            }
        }
    }

    /// Fills the driver's buffer (`ch` channels, interleaved). Any size works.
    pub fn fill(&mut self, out: &mut [f32], ch: usize) {
        let t0 = std::time::Instant::now();
        let frames = out.len() / ch.max(1);
        for f in out.chunks_exact_mut(ch.max(1)) {
            if self.carry == BLOCK { self.block(); self.carry = 0; }
            let (l, r) = (self.outl[self.carry], self.outr[self.carry]);
            self.carry += 1;
            if ch == 1 { f[0] = (l + r) * 0.5; } else { f.fill(0.0); f[0] = l; f[1] = r; }
        }
        let used = t0.elapsed().as_secs_f32() / (frames as f32 / self.sr).max(1e-6);
        let old = self.shared.load();
        self.shared.load.store((old + (used - old) * 0.05).to_bits(), Relaxed);
    }

    /// What a mixer track sent on in the last block.
    pub(crate) fn track(&self, i: usize) -> (&[f32; BLOCK], &[f32; BLOCK]) { (&self.bus[i].l, &self.bus[i].r) }
    pub(crate) fn block(&mut self) {
        let _quick = QuickMath::on();
        self.commands();
        const N: usize = BLOCK;
        let sr = self.sr;
        let n_ins = self.plan.ins.len().min(BUSES);
        for b in &mut self.bus[..n_ins] { b.inl = [0.0; N]; b.inr = [0.0; N]; }

        // the microphone
        let (mut ml, mut mr) = ([0f32; N], [0f32; N]);
        let have = self.mic.slots();
        for i in 0..N.min(have) { if let Ok([a, b]) = self.mic.pop() { ml[i] = a * self.in_gain; mr[i] = b * self.in_gain; } }
        if have > 0 {
            Shared::up(&self.shared.input[0], ml.iter().fold(0.0, |m, x| m.max(x.abs())));
            Shared::up(&self.shared.input[1], mr.iter().fold(0.0, |m, x| m.max(x.abs())));
            // the looper plays the voice itself, through its effects
            let mine = self.looper.as_ref().is_some_and(|l| l.cfg.monitor && !l.cfg.asleep);
            if let Some((b, g)) = self.monitor.filter(|m| m.0 < n_ins && !mine).map(|(m, g)| (&mut self.bus[m], g)) { for i in 0..N { b.inl[i] += ml[i] * g; b.inr[i] += mr[i] * g; } }
        }
        if let Some(t) = &mut self.trial {
            if t.made < CLICKS && t.clock as f32 >= (1.0 + APART * t.made as f32) * sr { self.click = (0.0, if t.made % 4 == 0 { 2200.0 } else { 1500.0 } / sr, 0.5); t.made += 1; }
            t.clock += N as u64;
            if t.clock as f32 > (1.5 + APART * CLICKS as f32) * sr { let _ = self.news.push(News::Round(t.heard)); self.trial = None; }
        }
        if let Some(l) = self.live.as_mut().filter(|_| have > 0) {
            let mut x = [0f32; N];
            for i in 0..N { x[i] = (ml[i] + mr[i]) * 0.5; }
            let (mut todo, mut n) = ([(0u32, Do::Off(0)); 48], 0);
            let (news, trial) = (&mut self.news, &mut self.trial);
            l.hear(&x, self.pos, &mut |at, d| if n < 48 { todo[n] = (at as u32, d); n += 1; }, &mut |e| {
                let (News::Take(_), Some(t)) = (&e, &mut *trial) else { let _ = news.push(e); return };
                // the first sound after each click counts; a clap can come a little early
                let at = (t.clock as f32 - N as f32 / 2.0) / sr - LOOK as f32 / 1000.0 - 1.0;
                let k = ((at + 0.04) / APART).floor();
                let off = at - k * APART;
                if k >= 0.0 && off < APART * 0.75 && let Some(h) = t.heard.get_mut(k as usize) && h.is_none() { *h = Some(off); }
            });
            for &(at, d) in &todo[..n] {
                let to = match d { Do::Pad(k, _) => l.set.pads[k as usize], _ => l.set.melody.map(|m| (m, 0)) };
                let Some((c, root)) = to.and_then(|(key, root)| Some((self.plan.chans.iter_mut().find(|c| c.key == key)?, root))) else { continue };
                let Some(rt) = c.rt.as_mut() else { continue };
                let (pitch, vel, dur) = match d { Do::Pad(_, v) => (root, v, Some((sr * 0.25) as u32)), Do::On(p, v) => (p, v, None), Do::Off(p) => (p, 0.0, None) };
                match (d, &c.patch, &mut rt.voices, &mut rt.plug) {
                    (Do::Off(_), Some(p), Some(v), _) => v.note_off(p, pitch),
                    (Do::Off(_), _, _, Some(v)) => v.note_off(pitch),
                    (_, Some(p), Some(v), _) => v.note_on(p, pitch, vel, at, dur),
                    (_, _, _, Some(v)) => v.note_on(pitch, vel, at, dur),
                    _ => {}
                }
            }
        }
        if self.recording { for i in 0..N { let _ = self.rec.push(ml[i]); let _ = self.rec.push(mr[i]); } }

        let when = When { bpm: self.plan.bpm, beat: self.pos, playing: self.playing };

        // notes and audio clips that fall in this block
        let bps = self.plan.bpm / 60.0 / f64::from(sr); // beats per sample
        if self.playing {
            let mut at = 0usize;
            while at < N {
                let left = ((self.len - self.pos) / bps).ceil().max(0.0) as usize;
                // a take doesn't start over: it goes on past the end of the song
                let on = self.once || self.recording;
                let n = if on { N - at } else { (N - at).min(left) };
                let (x0, x1) = (self.pos, self.pos + n as f64 * bps);
                let from = self.plan.events.partition_point(|e| e.beat < x0 - 1e-9);
                let mut k = from;
                while let Some(&e) = self.plan.events.get(k).filter(|e| e.beat < x1 - 1e-9 && (on || e.beat < self.len)) {
                    k += 1;
                    let c = &mut self.plan.chans[e.ch as usize];
                    let off = (at + ((e.beat - x0).max(0.0) / bps) as usize).min(N - 1) as u32;
                    let dur = Some(((e.dur / bps) as u32).max(1));
                    if let (Some(p), Some(v)) = (&c.patch, c.rt.as_mut().and_then(|r| r.voices.as_mut())) { v.note_on(p, e.pitch, e.vel, off, dur); }
                    if let Some(p) = c.rt.as_mut().and_then(|r| r.plug.as_mut()) && c.gain > 0.0 { p.note_on(e.pitch, e.vel, off, dur); }
                }
                self.regions(at, n, x0, bps);
                if self.metro {
                    let b = (x0 - 1e-9).ceil();
                    if b < x1 - 1e-9 { let strong = (b % self.plan.sig).abs() < 1e-6; self.click = (0.0, if strong { 1760.0 } else { 1320.0 } / sr, 0.25); }
                }
                self.pos = x1; at += n; self.fresh = false;
                if !on && self.pos >= self.len - 1e-9 { self.pos = 0.0; self.set_len(0.0); self.fresh = true; }
            }
        }

        // instruments into the mixer
        let (mut tl, mut tr) = ([0f32; N], [0f32; N]);
        let mut voices = 0;
        // plugins start together, each in its own process, while the built-in instruments play here
        for p in self.plan.chans.iter_mut().filter_map(|c| c.rt.as_mut()?.plug.as_mut()) { p.begin(&when); }
        for (ci, c) in self.plan.chans.iter_mut().enumerate() {
            let Some(rt) = c.rt.as_mut() else { continue };
            let (sound, mono) = match (&c.patch, &mut rt.voices, &mut rt.plug) {
                (Some(p), Some(v), _) => { let s = v.render(p, &mut tl, &mut tr); if s { voices += v.active() as u32; } (s, p.mono()) }
                (_, _, Some(p)) => (p.plug.end(&mut tl, &mut tr), false),
                _ => continue,
            };
            if rt.gain < 0.0 { rt.gain = c.gain; rt.pan = c.pan; }
            let eye = self.shared.eyes.iter().find(|e| e.chan.load(Relaxed) == ci as u32);
            if !sound { (rt.gain, rt.pan) = (c.gain, c.pan); if !c.late.on() { if let Some(e) = eye { e.see(&[0.0; N], &[0.0; N], None, std::iter::empty()); } continue; } tl = [0.0; N]; tr = [0.0; N]; }
            let g0 = rt.gain; let dg = (c.gain - g0) / N as f32;
            rt.gain = c.gain; rt.pan += (c.pan - rt.pan) * 0.3;
            let (k, law) = strip_pan(rt.pan, mono);
            let b = &mut self.bus[c.insert.min(n_ins - 1)];
            let mut peak = 0f32;
            for i in 0..N { let g = g0 + dg * i as f32; (tl[i], tr[i]) = law.apply(k, tl[i] * g, tr[i] * g); peak = peak.max(tl[i].abs()); }
            if let Some(e) = eye { e.see(&tl, &tr, rt.voices.as_ref(), rt.plug.iter().flat_map(|p| p.held())); }
            c.late.run(&mut tl, &mut tr);
            for i in 0..N { b.inl[i] += tl[i]; b.inr[i] += tr[i]; }
            if let Some(m) = self.shared.chans.get(ci) { Shared::up(m, peak); }
        }
        self.shared.voices.store(voices, Relaxed);

        // audio clips
        for (b, m) in self.bus[..n_ins].iter_mut().zip(&mut self.plan.ins) {
            if !b.some && !m.clips.on() { continue; }
            let [l, r] = &mut b.clips;
            m.clips.run(l, r);
            for i in 0..N { b.inl[i] += l[i]; b.inr[i] += r[i]; }
            (b.clips, b.some) = ([[0.0; N]; 2], false);
        }

        // the mixer
        let bpm = self.plan.bpm as f32;
        for o in 0..self.plan.order.len() {
            let i = self.plan.order[o];
            if i >= n_ins { continue; }
            let (mut l, mut r) = (self.bus[i].inl, self.bus[i].inr);
            let m = &mut self.plan.ins[i];
            let loud = l.iter().chain(&r).any(|x| x.abs() > 1e-7);
            // effects run on for a while after the sound stops, for their tails, then rest
            self.bus[i].idle = if loud { 0 } else { self.bus[i].idle.saturating_add(N as u32) };
            if self.bus[i].idle < (sr * 14.0) as u32 {
                for f in m.fx.iter_mut().filter(|f| f.on) {
                    let Some(p) = &mut f.proc else { continue };
                    let (mut dl, mut dr) = (l, r);
                    f.dry.run(&mut dl, &mut dr);
                    let side = f.side.filter(|s| *s < n_ins).map(|s| (&self.bus[s].l[..], &self.bus[s].r[..]));
                    p.run(&mut l, &mut r, &Ctx { when, bpm, side });
                    for j in 0..N {
                        if !l[j].is_finite() || !r[j].is_finite() { l[j] = 0.0; r[j] = 0.0; }
                        l[j] = dl[j] + (l[j] - dl[j]) * f.mix; r[j] = dr[j] + (r[j] - dr[j]) * f.mix;
                    }
                }
            }
            let want = if m.audible { m.gain } else { 0.0 };
            let b = &mut self.bus[i];
            if b.gain < 0.0 { b.gain = want; b.pan = m.pan; }
            let (g0, dg) = (b.gain, (want - b.gain) / N as f32);
            b.gain = want; b.pan += (m.pan - b.pan) * 0.3;
            let (k, law) = strip_pan(b.pan, false);
            let mut pk = [0f32; 2];
            for j in 0..N { let g = g0 + dg * j as f32; let (x, y) = law.apply(k, l[j] * g, r[j] * g); b.l[j] = x; b.r[j] = y; pk = [pk[0].max(x.abs()), pk[1].max(y.abs())]; }
            if let Some(p) = self.shared.peaks.get(i) { Shared::up(&p[0], pk[0]); Shared::up(&p[1], pk[1]); }
            if i != 0 {
                let (mut l, mut r, to) = (b.l, b.r, m.route.min(n_ins - 1));
                m.late.run(&mut l, &mut r);
                let t = &mut self.bus[to];
                for j in 0..N { t.inl[j] += l[j]; t.inr[j] += r[j]; }
            }
        }

        // out: the master, a sound being tried, the metronome
        (self.outl, self.outr) = (self.bus[0].l, self.bus[0].r);
        if let Some(l) = &mut self.looper { l.song = self.playing.then(|| self.pos / self.plan.sig); l.run((&ml, &mr), (&self.bus[0].l, &self.bus[0].r), (&mut self.outl, &mut self.outr)); }
        let mut over = false;
        if let Some((s, pos, g)) = &mut self.preview {
            let step = f64::from(s.sr) / f64::from(sr);
            let right = s.r.as_deref().unwrap_or(&s.l);
            for j in 0..N {
                let i = *pos as usize;
                if i + 1 >= s.l.len() { over = true; break; }
                let f = (*pos - i as f64) as f32;
                self.outl[j] += (s.l[i] + (s.l[i + 1] - s.l[i]) * f) * *g * 0.8;
                self.outr[j] += (right[i] + (right[i + 1] - right[i]) * f) * *g * 0.8;
                *pos += step;
            }
        }
        if over { self.old_preview = self.preview.take().map(|p| p.0); }
        if self.click.2 > 1e-4 {
            for j in 0..N { let x = (self.click.0 * std::f32::consts::TAU).sin() * self.click.2; self.outl[j] += x; self.outr[j] += x; self.click.0 = (self.click.0 + self.click.1).fract(); self.click.2 *= 1.0 - 110.0 / sr; }
        }
        let a = self.shared.at.load(Relaxed) as usize;
        for j in 0..N {
            self.outl[j] = self.outl[j].clamp(-1.0, 1.0); self.outr[j] = self.outr[j].clamp(-1.0, 1.0);
            self.shared.scope[(a + j) % SCOPE].store(((self.outl[j] + self.outr[j]) * 0.5).to_bits(), Relaxed);
        }
        self.shared.at.store(((a + N) % SCOPE) as u32, Relaxed);
        self.shared.set_pos(self.pos);
        self.shared.playing.store(self.playing, Relaxed);
    }

    /// Audio clips are read straight from their file's place under the playhead, so jumping around just works.
    fn regions(&mut self, at: usize, n: usize, x0: f64, bps: f64) {
        let sr = f64::from(self.sr);
        let fade = (0.002 * sr) as f64;
        for g in &self.plan.regions {
            let end = g.start + g.len;
            if end <= x0 || g.start >= x0 + n as f64 * bps { continue; }
            let c = &self.plan.chans[g.ch as usize];
            let Some(b) = self.bus.get_mut(c.insert) else { continue };
            b.some = true;
            let right = g.smp.r.as_deref().unwrap_or(&g.smp.l);
            let (k, law) = strip_pan(c.pan, c.audio_mono);
            let step = f64::from(g.smp.sr) / sr;
            let mut peak = 0f32;
            for j in 0..n {
                let into = (x0 + j as f64 * bps - g.start) / bps; // samples since the clip began
                let left = (end - x0) / bps - j as f64;
                if into < 0.0 || left <= 0.0 { continue; }
                let p = (g.off * sr + into) * step;
                let i = p as usize;
                if i + 1 >= g.smp.l.len() { break; }
                let f = (p - i as f64) as f32;
                let e = ((into + 1.0) / fade).min(left / fade).min(1.0) as f32 * c.gain;
                let (x, y) = law.apply(k, (g.smp.l[i] + (g.smp.l[i + 1] - g.smp.l[i]) * f) * e, (right[i] + (right[i + 1] - right[i]) * f) * e);
                b.clips[0][at + j] += x; b.clips[1][at + j] += y; peak = peak.max(x.abs());
            }
            if let Some(m) = self.shared.chans.get(g.ch as usize) { Shared::up(m, peak); }
        }
    }
}

/// An engine that plays a plan once, as fast as it is asked.
pub(crate) fn once(sr: f32, plan: Plan) -> Engine { let (mut e, _) = Engine::new(sr, plan); e.once = true; e.playing = true; e.len = f64::MAX; e }

/// Renders the pattern or the song to memory, faster than it plays. `progress` gets 0 to 1 and returns false to stop.
pub fn render(d: &crate::model::Song, bank: &Bank, plugs: Option<Arc<dyn crate::plug::Plugs>>, sr: f32, tail: f64, mut progress: impl FnMut(f32) -> bool) -> Option<(Vec<f32>, Vec<f32>)> {
    let mut planner = Planner::new(sr);
    planner.plugs = plugs;
    let plan = planner.plan_wait(d, bank);
    let secs = plan.loop_len * 60.0 / plan.bpm + tail;
    // what plugins hold back is cut from the start
    let late = plan.late;
    let total = (secs * f64::from(sr)) as usize + late;
    let mut e = once(sr, plan);
    let (mut l, mut r) = (Vec::with_capacity(total + BLOCK), Vec::with_capacity(total + BLOCK));
    while l.len() < total {
        e.block();
        l.extend_from_slice(&e.outl); r.extend_from_slice(&e.outr);
        if l.len() % (BLOCK * 512) == 0 && !progress(l.len() as f32 / total as f32) { return None; }
    }
    l.truncate(total); r.truncate(total);
    if late > 0 { l.drain(..late); r.drain(..late); }
    Some((l, r))
}

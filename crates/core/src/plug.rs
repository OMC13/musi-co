//! Room for instruments and effects that come from outside (VST3): the engine hands them a block and takes it back.
//! How they run, in a process of their own, is the program's business and not the engine's.
use crate::fx::{Ctx, Proc};
use crate::model::Params;
use crate::voice::BLOCK;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Note { pub at: u32, pub on: bool, pub pitch: u8, pub vel: f32 }
#[derive(Clone, Copy, Debug, Default)]
pub struct When { pub bpm: f64, pub beat: f64, pub playing: bool }

/// The audio thread's end of a plugin. Neither call may allocate.
pub trait Plug: Send {
    /// Hands over a block and returns at once, so several plugins can work at the same time.
    fn begin(&mut self, notes: &[Note], input: Option<(&[f32], &[f32])>, when: &When);
    /// Takes the block back. False: nothing came (it rests, it is late, or it is gone).
    fn end(&mut self, l: &mut [f32], r: &mut [f32]) -> bool;
}
/// Where the planner finds them, by the id of the channel or effect.
pub trait Plugs: Send + Sync {
    /// Changes whenever the plugin has to be fetched again. 0: not there (yet).
    fn rev(&self, id: &str) -> u64;
    fn open(&self, id: &str) -> Option<Box<dyn Plug>>;
    /// How many samples its sound comes late, by its own account.
    fn late(&self, _id: &str) -> usize { 0 }
}

/// An instrument from outside, with what the engine must remember for it: which notes sound, and until when.
pub struct PlugVoice { pub plug: Box<dyn Plug>, notes: Vec<Note>, held: Vec<(u8, Option<u32>)> }
impl PlugVoice {
    pub fn new(plug: Box<dyn Plug>) -> PlugVoice { PlugVoice { plug, notes: Vec::with_capacity(256), held: Vec::with_capacity(128) } }
    fn put(&mut self, n: Note) { if self.notes.len() < 256 { self.notes.push(n); } }
    pub fn note_on(&mut self, pitch: i32, vel: f32, at: u32, dur: Option<u32>) {
        let Ok(p) = u8::try_from(pitch) else { return };
        if p > 127 { return; }
        self.release(p, at);
        self.put(Note { at, on: true, pitch: p, vel: (vel / 127.0).clamp(0.01, 1.0) });
        // counted from the start of this block
        if self.held.len() < 128 { self.held.push((p, dur.map(|d| d.saturating_add(at)))); }
    }
    fn release(&mut self, p: u8, at: u32) { if let Some(i) = self.held.iter().position(|h| h.0 == p) { self.held.swap_remove(i); self.put(Note { at, on: false, pitch: p, vel: 0.0 }); } }
    pub fn note_off(&mut self, pitch: i32) { if let Ok(p) = u8::try_from(pitch) { self.release(p, 0); } }
    pub fn all_off(&mut self) { while let Some((p, _)) = self.held.pop() { self.put(Note { at: 0, on: false, pitch: p, vel: 0.0 }); } }
    /// The notes that are held now.
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ { self.held.iter().map(|h| h.0) }
    pub fn begin(&mut self, when: &When) {
        let mut i = 0;
        while i < self.held.len() {
            let (p, left) = self.held[i];
            match left {
                Some(d) if d < BLOCK as u32 => self.release(p, d),
                Some(d) => { self.held[i].1 = Some(d - BLOCK as u32); i += 1; }
                None => i += 1,
            }
        }
        // the end of a note comes before the start of the next one at the same moment
        self.notes.sort_unstable_by_key(|n| (n.at, n.on));
        self.plug.begin(&self.notes, None, when);
        self.notes.clear();
    }
}

/// An effect from outside, among the mixer's own. While it is not there, the sound goes past it.
pub struct PlugFx(pub Option<Box<dyn Plug>>);
impl Proc for PlugFx {
    fn set(&mut self, _: &Params, _: f32) {}
    fn run(&mut self, l: &mut [f32], r: &mut [f32], cx: &Ctx) {
        let Some(p) = &mut self.0 else { return };
        p.begin(&[], Some((l, r)), &cx.when);
        let (mut a, mut b) = ([0f32; BLOCK], [0f32; BLOCK]);
        if p.end(&mut a, &mut b) { l.copy_from_slice(&a[..l.len()]); r.copy_from_slice(&b[..r.len()]); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    struct Log(Arc<Mutex<Vec<Vec<Note>>>>);
    impl Plug for Log {
        fn begin(&mut self, n: &[Note], _: Option<(&[f32], &[f32])>, _: &When) { self.0.lock().unwrap().push(n.to_vec()); }
        fn end(&mut self, _: &mut [f32], _: &mut [f32]) -> bool { false }
    }
    #[test]
    fn every_note_ends_once_and_on_time() {
        let log = Arc::new(Mutex::new(vec![]));
        let mut v = PlugVoice::new(Box::new(Log(log.clone())));
        let w = When::default();
        v.note_on(60, 100.0, 10, Some(100)); // ends at 110: 46 into the second block
        v.begin(&w); v.begin(&w);
        v.note_on(64, 100.0, 0, None); v.begin(&w);
        v.note_on(64, 100.0, 5, None); v.begin(&w); // again: the first one ends where the second starts
        v.all_off(); v.begin(&w); v.begin(&w);
        let l = log.lock().unwrap();
        let k: Vec<Vec<(u32, bool, u8)>> = l.iter().map(|b| b.iter().map(|n| (n.at, n.on, n.pitch)).collect()).collect();
        assert_eq!(k, vec![vec![(10, true, 60)], vec![(46, false, 60)], vec![(0, true, 64)], vec![(5, false, 64), (5, true, 64)], vec![(0, false, 64)], vec![]]);
    }
}

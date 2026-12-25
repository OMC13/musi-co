//! MIDI keyboards and pads. Notes go straight from the keyboard's own thread to the sound engine, so they never wait for
//! the window; the window hears of them too, to record them. Pads and pedals can also press the looper's buttons.
use crate::app::App;
use crate::look::*;
use crate::looper::BUTTONS;
use eframe::egui::*;
use musico_core::engine::{Cmd, Remote, Shared};
use rtrb::Producer;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::Duration;

pub enum Ev { On { p: i32, vel: f32, pos: f64 }, Off { p: i32, pos: f64 }, Pad(String, bool), Learned(String) }

/// What the keyboards' threads need. The engine's thread never waits for this lock.
#[derive(Default)]
struct Port {
    out: Option<Producer<Cmd>>, shared: Option<Arc<Shared>>,
    /// The channel that is played.
    ch: Option<u32>,
    /// Keys that are down, with the channel they began on, and those that only the pedal still holds.
    down: HashMap<i32, u32>, held: HashMap<i32, u32>, pedal: bool,
    /// Pads that press buttons, while the looper is open.
    pads: Vec<String>, looper: bool, learn: bool,
    names: Vec<String>, trouble: String,
}
impl Port {
    fn pos(&self) -> f64 { self.shared.as_ref().map_or(0.0, |s| s.pos()) }
    fn send(&mut self, c: Cmd) { if let Some(o) = &mut self.out { let _ = o.push(c); } }
    fn lift(&mut self, p: i32, ch: u32, tell: &mut dyn FnMut(Ev)) { self.send(Cmd::Off { ch, pitch: p }); tell(Ev::Off { p, pos: self.pos() }); }
    fn free(&mut self, tell: &mut dyn FnMut(Ev)) { for (p, ch) in std::mem::take(&mut self.held) { self.lift(p, ch, tell); } }
    fn take(&mut self, m: &[u8], tell: &mut dyn FnMut(Ev)) {
        let &[st, a, b] = m else { return };
        let (kind, chan, p) = (st & 0xf0, st & 0x0f, i32::from(a));
        let (code, on) = match kind {
            0x90 | 0x80 => (format!("note:{chan}:{a}"), kind == 0x90 && b > 0),
            0xb0 => (format!("cc:{chan}:{a}"), b >= 64),
            _ => return,
        };
        // the wheel and the volume knob turn: they are never pads or pedals
        let pad = kind != 0xb0 || !matches!(a, 1 | 7);
        if self.learn && pad && on { self.learn = false; tell(Ev::Learned(code)); return; }
        if self.looper && pad && self.pads.contains(&code) { tell(Ev::Pad(code, on)); return; }
        match (kind, a) {
            (0xb0, 64) => { self.pedal = on; if !on { self.free(tell); } }
            (0xb0, 120 | 123) => { self.pedal = false; self.held.extend(self.down.drain()); self.free(tell); }
            (0xb0, _) => {}
            _ if on => {
                let Some(ch) = self.ch else { return };
                // the same key again, while it still sounds
                if let Some(c) = self.held.remove(&p).or_else(|| self.down.remove(&p)) { self.lift(p, c, tell); }
                self.down.insert(p, ch);
                self.send(Cmd::On { ch, pitch: p, vel: f32::from(b) });
                tell(Ev::On { p, vel: f32::from(b), pos: self.pos() });
            }
            _ => if let Some(ch) = self.down.remove(&p) { if self.pedal { self.held.insert(p, ch); } else { self.lift(p, ch, tell); } },
        }
    }
}
type Shares = Arc<Mutex<Port>>;
fn lock(p: &Shares) -> MutexGuard<'_, Port> { p.lock().unwrap_or_else(|p| p.into_inner()) }

pub struct Midi { port: Shares, rx: mpsc::Receiver<Ev>, learn: Option<usize>, pads: HashMap<String, usize> }
impl Midi {
    pub fn start(pads: &str, wake: impl Fn() + Send + Sync + 'static) -> Midi {
        let port = Shares::default();
        let (tx, rx) = mpsc::channel();
        let (p, wake) = (port.clone(), Arc::new(wake));
        // keyboards come and go while Musi-Co runs
        std::thread::spawn(move || {
            let mut open: HashMap<String, midir::MidiInputConnection<()>> = HashMap::new();
            loop {
                let mut trouble = String::new();
                let mut names = vec![];
                if let Ok(look) = midir::MidiInput::new("Musi-Co") {
                    let ports = look.ports();
                    open.retain(|id, _| ports.iter().any(|x| x.id() == *id));
                    for x in &ports {
                        let Ok(name) = look.port_name(x) else { continue };
                        if name.contains("Midi Through") { continue; }
                        if !open.contains_key(&x.id()) {
                            let Ok(mut i) = midir::MidiInput::new("Musi-Co") else { continue };
                            i.ignore(midir::Ignore::All);
                            let (p, tx, wake) = (p.clone(), tx.clone(), wake.clone());
                            match i.connect(x, "Musi-Co", move |_, m, ()| { lock(&p).take(m, &mut |e| { let _ = tx.send(e); }); wake(); }, ()) {
                                Ok(c) => { open.insert(x.id(), c); }
                                Err(_) => { trouble = format!("“{name}” could not be opened. Another program may be using it."); continue; }
                            }
                        }
                        names.push(name);
                    }
                }
                let changed = { let mut p = lock(&p); let c = p.names != names || p.trouble != trouble; (p.names, p.trouble) = (names, trouble); c };
                if changed { wake(); }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        let pads: HashMap<String, usize> = serde_json::from_str::<HashMap<String, usize>>(pads).unwrap_or_default().into_iter().filter(|x| x.1 < BUTTONS.len()).collect();
        lock(&port).pads = pads.keys().cloned().collect();
        Midi { port, rx, learn: None, pads }
    }
    /// The sound card was opened again.
    pub fn wire(&self, r: &mut Remote) { let mut p = lock(&self.port); p.out = r.keys.take(); p.shared = Some(r.shared.clone()); p.down.clear(); p.held.clear(); }
}
fn label(code: &str) -> String {
    let v: Vec<&str> = code.split(':').collect();
    match v[..] { ["note", c, n] => format!("Pad {n} (channel {})", c.parse::<u8>().unwrap_or(0) + 1), [_, c, n] => format!("Control {n} (channel {})", c.parse::<u8>().unwrap_or(0) + 1), _ => code.into() }
}

impl App {
    pub fn midi_frame(&mut self) {
        let ch = self.doc.song().channels.iter().position(|c| c.id == self.ch).map(|i| i as u32);
        let open = self.wins.is_open(&crate::windows::Win::Looper);
        { let mut p = lock(&self.midi.port); p.ch = ch; p.looper = open; }
        while let Ok(e) = self.midi.rx.try_recv() {
            match e {
                Ev::On { p, vel, pos } => if self.begin_take() {
                    // starting to play ended the note: it begins again, with the take
                    if let Some(ch) = ch { self.send(musico_core::engine::Cmd::On { ch, pitch: p, vel }); }
                    self.note_began(p, vel, 0.0);
                } else { self.note_began(p, vel, pos) },
                Ev::Off { p, pos } => self.note_ended(p, pos),
                Ev::Pad(code, on) => if let Some(&i) = self.midi.pads.get(&code) { self.looper_button(i, on) },
                Ev::Learned(code) => if let Some(i) = self.midi.learn.take() { self.midi.pads.retain(|_, x| *x != i); self.midi.pads.insert(code, i); self.keep_pads(); },
            }
        }
    }
    fn keep_pads(&mut self) {
        lock(&self.midi.port).pads = self.midi.pads.keys().cloned().collect();
        self.set.set("looper_pads", serde_json::to_string(&self.midi.pads).unwrap_or_default());
    }
    pub fn pad_of(&self, i: usize) -> Option<String> { self.midi.pads.iter().find(|x| *x.1 == i).map(|x| label(x.0)) }
    pub fn pad_waits(&self) -> Option<usize> { self.midi.learn }
    /// The next pad or pedal hit belongs to this button; None stops waiting.
    pub fn learn_pad(&mut self, i: Option<usize>) { self.midi.learn = i; lock(&self.midi.port).learn = i.is_some(); }
    pub fn drop_pad(&mut self, i: Option<usize>) { self.midi.pads.retain(|_, x| i.is_some_and(|i| *x != i)); self.keep_pads(); }
    /// The part of the settings window about MIDI.
    pub fn midi_ui(&mut self, ui: &mut Ui) {
        let t = th();
        let (names, trouble) = { let p = lock(&self.midi.port); (p.names.clone(), p.trouble.clone()) };
        let line = if names.is_empty() { "No MIDI keyboard is connected. Plug one in: it plays the chosen channel.".to_string() } else { format!("Connected: {}. It plays the chosen channel.", names.join(", ")) };
        ui.label(RichText::new(line).size(12.0).color(if names.is_empty() { t.muted } else { t.pulse }));
        if !trouble.is_empty() { ui.label(RichText::new(trouble).size(12.0).color(t.amber)); }
        let mut changed = false;
        ui.collapsing("Looper buttons on pads and pedals", |ui| {
            ui.label(RichText::new("Click Learn, then hit the pad or press the pedal. They press these buttons while the looper is open; at other times they play notes.").size(12.0).color(t.muted));
            Grid::new("pads").num_columns(3).spacing([14.0, 5.0]).show(ui, |ui| for (i, (name, _)) in BUTTONS.iter().enumerate() {
                ui.label(RichText::new(*name).size(12.0));
                let has = self.midi.pads.iter().find(|x| *x.1 == i).map(|x| x.0.clone());
                ui.label(RichText::new(has.as_deref().map_or("–".into(), label)).size(12.0).color(t.muted));
                ui.horizontal(|ui| {
                    let on = self.midi.learn == Some(i);
                    if ui.small_button(if on { "Waiting for a pad…" } else { "Learn" }).clicked() { self.midi.learn = (!on).then_some(i); lock(&self.midi.port).learn = !on; }
                    if has.is_some() && ui.small_button("Remove").clicked() { self.midi.pads.retain(|_, x| *x != i); changed = true; }
                });
                ui.end_row();
            });
        });
        if changed { self.keep_pads(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_pedal_and_pads() {
        let (tx, mut rx) = rtrb::RingBuffer::new(64);
        let mut p = Port { out: Some(tx), ch: Some(2), pads: vec!["note:9:36".into()], ..Default::default() };
        let mut run = |p: &mut Port, m: &[u8]| {
            let mut s = String::new();
            p.take(m, &mut |e| s += &match e { Ev::On { p, vel, .. } => format!("+{p}@{vel}"), Ev::Off { p, .. } => format!("-{p}"), Ev::Pad(c, on) => format!("{c}={on}"), Ev::Learned(c) => format!("learned {c}") });
            while let Ok(c) = rx.pop() { s += match c { Cmd::On { ch: 2, .. } => "!", Cmd::Off { ch: 2, .. } => ".", _ => "?" }; }
            s
        };
        assert_eq!(run(&mut p, &[0x90, 60, 90]), "+60@90!");
        p.ch = Some(5); // another channel is chosen: the key still ends where it began
        assert_eq!(run(&mut p, &[0x90, 60, 0]), "-60.");
        p.ch = Some(2);
        assert_eq!(run(&mut p, &[0xb0, 64, 127]) + &run(&mut p, &[0x90, 62, 80]) + &run(&mut p, &[0x80, 62, 0]), "+62@80!");
        assert_eq!(run(&mut p, &[0x90, 62, 70]), "-62+62@70.!");
        assert_eq!(run(&mut p, &[0x80, 62, 0]) + &run(&mut p, &[0xb0, 64, 0]), "-62.");
        assert_eq!(run(&mut p, &[0x99, 36, 100]) + &run(&mut p, &[0x89, 36, 0]), "+36@100!-36.");
        p.looper = true;
        assert_eq!(run(&mut p, &[0x99, 36, 100]) + &run(&mut p, &[0x89, 36, 0]), "note:9:36=truenote:9:36=false");
        p.learn = true;
        assert_eq!(run(&mut p, &[0xb0, 1, 100]) + &run(&mut p, &[0xb0, 20, 127]), "learned cc:0:20");
        assert_eq!(run(&mut p, &[0xf8]) + &run(&mut p, &[0xe0, 0, 64]), "");
    }
}

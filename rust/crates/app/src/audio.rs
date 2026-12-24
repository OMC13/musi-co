//! The sound card: ASIO or Windows (WASAPI) output, the microphone, and recording to a file. Everything that can block
//! happens on its own thread, so a slow driver never freezes the window.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, FromSample, Host, SampleFormat, SizedSample, Stream, StreamConfig};
use musico_core::engine::{Engine, Remote};
use musico_core::model::Song;
use musico_core::plan::Planner;
use musico_core::sample::Bank;
use rtrb::{Consumer, Producer};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Which inputs of the interface to use.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Pick { #[default] First, Second, Both }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Want { pub asio: bool, pub out: String, pub mic_on: bool, pub mic: String, pub pick: Pick, pub rate: u32, pub buffer: u32 }

pub struct Opened { pub remote: Remote, pub sr: f32, pub device: String, pub buffer: u32, pub mic: Option<String>, pub trouble: Option<String>, pub silent: bool,
    /// The loudest of each input since last asked, before the gain.
    pub inputs: Arc<[AtomicU32; 2]> }
#[derive(Default, Clone, Debug)]
pub struct Lists { pub outs: Vec<String>, pub mics: Vec<String>, pub asio: Vec<String> }

enum Msg { Open(Want), List, Lost, Close }
pub enum News { Opened(Box<Opened>), Lists(Lists) }
pub struct Audio { tx: Sender<Msg>, pub news: Receiver<News>, closed: Receiver<()> }

impl Audio {
    /// `wake` is called when there is news, so the window looks.
    pub fn start(wake: impl Fn() + Send + 'static) -> Audio {
        let (tx, rx) = mpsc::channel();
        let (ntx, news) = mpsc::channel();
        let back = tx.clone();
        let (ctx, closed) = mpsc::channel();
        std::thread::Builder::new().name("sound card".into()).spawn(move || { run(&rx, &back, &ntx, &wake); let _ = ctx.send(()); }).expect("a thread");
        Audio { tx, news, closed }
    }
    pub fn open(&self, w: Want) { let _ = self.tx.send(Msg::Open(w)); }
    pub fn list(&self) { let _ = self.tx.send(Msg::List); }
}
/// An ASIO driver that is still running when the program ends takes it down with a crash, and can stay busy.
impl Drop for Audio { fn drop(&mut self) { let _ = self.tx.send(Msg::Close); let _ = self.closed.recv_timeout(Duration::from_secs(3)); } }

/// What keeps the sound going: dropping it closes the device.
#[derive(Default)]
struct Running { streams: Vec<Stream>, silent: Option<Arc<AtomicBool>> }
impl Drop for Running { fn drop(&mut self) { if let Some(s) = &self.silent { s.store(true, Ordering::Relaxed); } self.streams.clear(); } }

fn run(rx: &Receiver<Msg>, back: &Sender<Msg>, news: &Sender<News>, wake: &(impl Fn() + Send + 'static)) {
    let mut now = Running::default();
    let mut want = Want::default();
    let mut last_loss: Option<Instant> = None;
    while let Ok(m) = rx.recv() {
        match m {
            Msg::List => { let _ = news.send(News::Lists(lists())); wake(); continue; }
            Msg::Close => break,
            Msg::Open(w) => want = w,
            Msg::Lost => {
                // one device can report its loss many times; give Windows a moment before trying again
                if last_loss.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) || now.streams.is_empty() { continue; }
                now = Running::default();
                std::thread::sleep(Duration::from_millis(700));
                last_loss = Some(Instant::now());
            }
        }
        drop(std::mem::take(&mut now));
        let mut trouble = None;
        let (r, o) = open(&want, back).or_else(|e| {
            trouble = Some(e);
            open(&Want { mic_on: false, ..want.clone() }, back).or_else(|_| open(&Want::default(), back))
        }).unwrap_or_else(|_| silent());
        now = r;
        let trouble = o.trouble.clone().or(trouble);
        if news.send(News::Opened(Box::new(Opened { trouble, ..o }))).is_err() { break; }
        wake();
    }
}

fn host(asio: bool) -> Result<Host, String> {
    #[cfg(windows)]
    if asio { return cpal::host_from_id(cpal::HostId::Asio).map_err(|e| format!("ASIO: {e}")); }
    if asio { return Err("ASIO is only on Windows.".into()); }
    Ok(cpal::default_host())
}
fn name(d: &Device) -> String { d.description().map(|x| x.name().to_string()).unwrap_or_default() }
fn asio_names() -> Vec<String> {
    #[cfg(windows)]
    return asio_sys::Asio::new().driver_names();
    #[cfg(not(windows))]
    vec![]
}
fn lists() -> Lists {
    let h = cpal::default_host();
    let mut l = Lists { outs: h.output_devices().map(|d| d.map(|d| name(&d)).collect()).unwrap_or_default(), mics: h.input_devices().map(|d| d.map(|d| name(&d)).collect()).unwrap_or_default(), asio: asio_names() };
    for v in [&mut l.outs, &mut l.mics, &mut l.asio] { v.retain(|n| !n.is_empty()); v.dedup(); }
    l
}

/// Nothing chosen: an interface's own driver before the general ones.
pub fn best_asio(names: &[String]) -> Option<&String> {
    let general = ["asio4all", "fl studio", "realtek", "voicemeeter"];
    names.iter().find(|n| !general.iter().any(|g| n.to_lowercase().contains(g))).or_else(|| names.first())
}

fn empty_engine(sr: f32) -> (Engine, Remote) {
    let mut d = Song::new("", 120.0);
    d.channels.clear(); d.patterns.truncate(1); d.patterns[0].data.clear();
    Engine::new(sr, Planner::new(sr).plan(&d, &Bank::new()))
}

fn open(w: &Want, back: &Sender<Msg>) -> Result<(Running, Opened), String> {
    let h = host(w.asio)?;
    let dev = if w.asio {
        let names = asio_names();
        let n = names.iter().find(|n| **n == w.out).or_else(|| best_asio(&names)).ok_or("Windows has no ASIO driver. Install the driver of your audio interface, then start Musi-Co again.")?;
        h.devices().map_err(|e| e.to_string())?.find(|d| name(d) == *n).ok_or_else(|| format!("{n} did not start. Another program may be using it."))?
    } else {
        let found = if w.out.is_empty() { None } else { h.output_devices().map_err(|e| e.to_string())?.find(|d| name(d) == w.out) };
        found.or_else(|| h.default_output_device()).ok_or("There is no sound device.")?
    };
    let dname = name(&dev);
    let err = |e: cpal::Error| format!("{dname}: {e}");
    let def = dev.default_output_config().map_err(err)?;
    let can = |r: u32| dev.supported_output_configs().is_ok_and(|mut c| c.any(|c| c.min_sample_rate() <= r && r <= c.max_sample_rate()));
    let mut rate = if w.rate != 0 && can(w.rate) { w.rate } else { def.sample_rate() };
    if rate == 0 { rate = [48000, 44100].into_iter().find(|r| can(*r)).unwrap_or(48000); }
    let ch = if w.asio { def.channels().min(2) } else { def.channels() };
    let sizes = if w.buffer != 0 { vec![BufferSize::Fixed(w.buffer), BufferSize::Default] } else { vec![BufferSize::Default] };
    let mut last = String::new();
    for size in sizes {
        let cfg = StreamConfig { channels: ch, sample_rate: rate, buffer_size: size };
        let (engine, mut remote) = empty_engine(rate as f32);
        let mut run = Running::default();
        let inputs = Arc::new([AtomicU32::new(0), AtomicU32::new(0)]);
        let (mut mic, mut trouble) = (None, None);
        // ASIO: the microphone comes through the same driver, and has to be asked for first
        if w.mic_on {
            match open_mic(w, &h, &dev, rate, size, remote.mic.take(), &inputs, back) {
                Ok((s, n)) => { run.streams.push(s); mic = Some(n); }
                Err(e) => trouble = Some(format!("The microphone did not start. {e}")),
            }
        }
        match output(&dev, cfg, def.sample_format(), engine, back) {
            Ok(s) => {
                run.streams.push(s);
                for s in &run.streams { s.play().map_err(err)?; }
                let buffer = run.streams.last().and_then(|s| s.buffer_size().ok()).unwrap_or(match size { BufferSize::Fixed(n) => n, _ => 0 });
                return Ok((run, Opened { remote, sr: rate as f32, device: dname, buffer, mic, trouble, silent: false, inputs }));
            }
            Err(e) => last = format!("{dname}: {e}"),
        }
    }
    Err(last)
}

fn lost(back: &Sender<Msg>) -> impl FnMut(cpal::Error) + Send + 'static {
    let back = back.clone();
    move |e| {
        use cpal::ErrorKind::*;
        if matches!(e.kind(), DeviceNotAvailable | StreamInvalidated | DeviceChanged) { let _ = back.send(Msg::Lost); }
    }
}

fn output(dev: &Device, cfg: StreamConfig, f: SampleFormat, engine: Engine, back: &Sender<Msg>) -> Result<Stream, cpal::Error> {
    fn go<T: SizedSample + FromSample<f32>>(dev: &Device, cfg: StreamConfig, mut e: Engine, back: &Sender<Msg>) -> Result<Stream, cpal::Error> {
        let ch = usize::from(cfg.channels);
        let mut tmp = vec![0f32; 1024 * ch];
        dev.build_output_stream(cfg, move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            for part in out.chunks_mut(1024 * ch) {
                let t = &mut tmp[..part.len()];
                e.fill(t, ch);
                for (o, x) in part.iter_mut().zip(t) { *o = T::from_sample(*x); }
            }
        }, lost(back), None)
    }
    match f {
        SampleFormat::I16 => go::<i16>(dev, cfg, engine, back),
        SampleFormat::I24 => go::<cpal::I24>(dev, cfg, engine, back),
        SampleFormat::I32 => go::<i32>(dev, cfg, engine, back),
        SampleFormat::F64 => go::<f64>(dev, cfg, engine, back),
        _ => go::<f32>(dev, cfg, engine, back),
    }
}

fn open_mic(w: &Want, h: &Host, out: &Device, rate: u32, size: BufferSize, to: Option<Producer<[f32; 2]>>, inputs: &Arc<[AtomicU32; 2]>, back: &Sender<Msg>) -> Result<(Stream, String), String> {
    let to = to.ok_or("")?;
    let dev = if w.asio { out.clone() } else {
        let found = if w.mic.is_empty() { None } else { h.input_devices().map_err(|e| e.to_string())?.find(|d| name(d) == w.mic) };
        found.or_else(|| h.default_input_device()).ok_or("Windows has no microphone.")?
    };
    let n = name(&dev);
    let def = dev.default_input_config().map_err(|e| format!("{n}: {e}"))?;
    let ch = if w.asio { def.channels().min(2) } else { def.channels() };
    let r = if w.asio { rate } else { def.sample_rate() };
    let cfg = StreamConfig { channels: ch, sample_rate: r, buffer_size: if w.asio { size } else { BufferSize::Default } };
    let feed = Feed::new(to, r as f32, rate as f32, w.asio, w.pick);
    let inputs = inputs.clone();
    let s = match def.sample_format() {
        SampleFormat::I16 => input::<i16>(&dev, cfg, feed, inputs, back),
        SampleFormat::I24 => input::<cpal::I24>(&dev, cfg, feed, inputs, back),
        SampleFormat::I32 => input::<i32>(&dev, cfg, feed, inputs, back),
        SampleFormat::F64 => input::<f64>(&dev, cfg, feed, inputs, back),
        _ => input::<f32>(&dev, cfg, feed, inputs, back),
    };
    s.map(|s| (s, n.clone())).map_err(|e| format!("{n}: {e}"))
}
fn input<T: SizedSample>(dev: &Device, cfg: StreamConfig, mut feed: Feed, inputs: Arc<[AtomicU32; 2]>, back: &Sender<Msg>) -> Result<Stream, cpal::Error> where f32: FromSample<T> {
    let ch = usize::from(cfg.channels.max(1));
    dev.build_input_stream(cfg, move |data: &[T], _: &cpal::InputCallbackInfo| {
        feed.begin(data.len() / ch);
        let mut top = [0f32; 2];
        for f in data.chunks_exact(ch) {
            let a = f[0].to_sample::<f32>();
            let b = f.get(1).map_or(a, |x| x.to_sample::<f32>());
            top = [top[0].max(a.abs()), if ch > 1 { top[1].max(b.abs()) } else { 0.0 }];
            feed.push(match feed.pick { Pick::First => [a, a], Pick::Second => [b, b], Pick::Both => [a, b] });
        }
        for (l, v) in inputs.iter().zip(top) { if v > f32::from_bits(l.load(Ordering::Relaxed)) { l.store(v.to_bits(), Ordering::Relaxed); } }
    }, lost(back), None)
}

/// Carries the microphone to the engine. When it comes from another device, its clock is never quite the same as the
/// speakers': the sound is stretched by a hair to keep the delay short and steady.
pub struct Feed { to: Producer<[f32; 2]>, size: usize, ratio: f64, same: bool, pub pick: Pick, last: [[f32; 2]; 4], at: f64, step: f64, target: f64, level: f64, skip: bool }
impl Feed {
    pub fn new(to: Producer<[f32; 2]>, from_sr: f32, to_sr: f32, same: bool, pick: Pick) -> Feed {
        let size = to.buffer().capacity();
        Feed { to, size, ratio: f64::from(from_sr / to_sr), same, pick, last: [[0.0; 2]; 4], at: 0.0, step: 1.0, target: 0.0, level: 0.0, skip: false }
    }
    pub fn begin(&mut self, frames: usize) {
        let fill = (self.size - self.to.slots()) as f64;
        let block = frames as f64 / self.ratio;
        self.target = self.target.max(block * 1.5).max(if self.same { 0.0 } else { 480.0 });
        self.level += (fill - self.level) * 0.02;
        self.step = self.ratio * (1.0 + ((self.level - self.target) / 48000.0 * 0.5).clamp(-0.004, 0.004));
        self.skip = fill > self.target * 4.0 + 1024.0; // far behind (the window or the computer slept): catch up at once
    }
    pub fn push(&mut self, x: [f32; 2]) {
        if self.skip { return; }
        if self.same { let _ = self.to.push(x); return; }
        self.last = [self.last[1], self.last[2], self.last[3], x];
        while self.at < 1.0 {
            let t = self.at as f32;
            let l = &self.last;
            let y = std::array::from_fn(|c| {
                let (a, b, d, e) = (l[0][c], l[1][c], l[2][c], l[3][c]);
                let (c1, c2, c3) = ((d - a) * 0.5, a - 2.5 * b + 2.0 * d - 0.5 * e, 0.5 * (e - a) + 1.5 * (b - d));
                ((c3 * t + c2) * t + c1) * t + b
            });
            let _ = self.to.push(y);
            self.at += self.step;
        }
        self.at -= 1.0;
    }
}

/// No sound device: time still passes, so songs play on the screen and can be edited and exported.
fn silent() -> (Running, Opened) {
    let (mut e, mut remote) = empty_engine(48000.0);
    // for trying things without a sound card: a WAV file, over and over, as the microphone
    let wav: Vec<f32> = std::env::var_os("MUSICO_MIC").and_then(|p| musico_core::sample::decode(std::path::Path::new(&p)).ok()).map(|s| s.l.to_vec()).unwrap_or_default();
    let mic = (!wav.is_empty()).then(|| "A sound file".to_string());
    let mut to = remote.mic.take();
    let inputs: Arc<[AtomicU32; 2]> = Default::default();
    let seen = inputs.clone();
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    std::thread::spawn(move || {
        let (mut buf, t0, mut done) = ([0f32; 960], Instant::now(), 0u64);
        while !s.load(Ordering::Relaxed) {
            let due = (t0.elapsed().as_secs_f64() * 48000.0) as u64;
            if due > done + 24000 { done = due; }
            while done < due {
                if !wav.is_empty() && let Some(m) = &mut to { for i in 0..480 { let v = wav[(done as usize + i) % wav.len()]; let _ = m.push([v; 2]); seen[0].fetch_max(v.abs().to_bits(), Ordering::Relaxed); } }
                e.fill(&mut buf, 2); done += 480;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    (Running { streams: vec![], silent: Some(stop) }, Opened { remote, sr: 48000.0, device: "No sound device".into(), buffer: 480, mic, trouble: Some("No sound device was found: you can work, but you will hear nothing.".into()), silent: true, inputs })
}

enum RecMsg { Start { path: PathBuf, sr: u32, stereo: bool }, Stop }
/// Writes the microphone to a WAV file as it comes in.
pub struct Recorder { tx: Sender<RecMsg>, 
    /// The file, its seconds and its loudest sound.
    pub done: Receiver<Result<(PathBuf, f64, f32), String>> }
impl Recorder {
    pub fn new(mut from: Consumer<f32>, wake: impl Fn() + Send + 'static) -> Recorder {
        let (tx, rx) = mpsc::channel();
        let (dtx, done) = mpsc::channel();
        std::thread::spawn(move || {
            let mut file: Option<(hound::WavWriter<std::io::BufWriter<std::fs::File>>, PathBuf, u32, f32, bool, u64)> = None;
            let mut ending = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(40)) {
                    Ok(RecMsg::Start { path, sr, stereo }) => {
                        while from.pop().is_ok() {}
                        let spec = hound::WavSpec { channels: 1 + u16::from(stereo), sample_rate: sr, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
                        match hound::WavWriter::create(&path, spec) { Ok(w) => file = Some((w, path, sr, 0.0, stereo, 0)), Err(e) => { let _ = dtx.send(Err(format!("The recording could not be written: {e}"))); wake(); } }
                    }
                    // the engine may still be handing over its last blocks: write once more, then close
                    Ok(RecMsg::Stop) => { std::thread::sleep(Duration::from_millis(80)); ending = true; }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => ending = true,
                }
                if let Some((w, _, _, top, stereo, n)) = &mut file {
                    let q = |x: f32| (x.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                    let mut bad = None;
                    while from.slots() >= 2 && bad.is_none() {
                        let (Ok(a), Ok(b)) = (from.pop(), from.pop()) else { break };
                        bad = w.write_sample(q(a)).and_then(|()| if *stereo { w.write_sample(q(b)) } else { Ok(()) }).err();
                        *top = top.max(a.abs()).max(b.abs());
                        *n += 1;
                    }
                    if bad.is_none() { bad = w.flush().err(); } // what is recorded survives a crash
                    if let Some(e) = bad { let _ = dtx.send(Err(format!("The recording stopped: {e}"))); file = None; wake(); }
                }
                if std::mem::take(&mut ending) {
                    if let Some((w, path, sr, top, _, n)) = file.take() { let _ = dtx.send(w.finalize().map(|()| (path, n as f64 / f64::from(sr), top)).map_err(|e| e.to_string())); wake(); }
                    if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) { break; }
                }
            }
        });
        Recorder { tx, done }
    }
    pub fn start(&self, path: PathBuf, sr: u32, stereo: bool) { let _ = self.tx.send(RecMsg::Start { path, sr, stereo }); }
    pub fn stop(&self) { let _ = self.tx.send(RecMsg::Stop); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_interfaces_own_driver_comes_first() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(best_asio(&n(&["ASIO4ALL v2", "UMC ASIO Driver", "Realtek ASIO"])).unwrap(), "UMC ASIO Driver");
        assert_eq!(best_asio(&n(&["Realtek ASIO"])).unwrap(), "Realtek ASIO");
        assert!(best_asio(&[]).is_none());
    }
    /// A 44.1 kHz microphone whose clock runs 0.1% fast, into 48 kHz: the delay must stay short and the pitch right.
    #[test]
    fn a_microphone_with_another_clock_stays_in_step() {
        let (p, mut c) = rtrb::RingBuffer::new(24000);
        let mut f = Feed::new(p, 44100.0, 48000.0, false, Pick::First);
        let (mut n, mut owed, mut out, mut empty, mut most) = (0u64, 0.0, vec![], 0, 0);
        for block in 0..20_000 {
            owed += 480.0 * 44100.0 / 48000.0 * 1.001;
            let k = owed as usize; owed -= k as f64;
            f.begin(k);
            for _ in 0..k { let x = (n as f32 * 440.0 / 44100.0).fract(); let x = (x * std::f32::consts::TAU).sin(); f.push([x, x]); n = (n + 1) % 44100; }
            for _ in 0..480 { match c.pop() { Ok(x) => if block > 19_800 { out.push(x[0]) }, Err(_) => if block > 2000 { empty += 1 } } }
            if block > 2000 { most = most.max(c.slots()); }
        }
        assert!(empty == 0, "{empty} gaps");
        assert!(most < 4000, "{most} frames behind");
        let hz = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * 48000.0 / out.len() as f32;
        assert!((hz - 440.0).abs() < 3.0, "{hz}");
    }
    #[test]
    fn a_recording_is_written() {
        let (mut p, c) = rtrb::RingBuffer::new(200_000);
        let r = Recorder::new(c, || ());
        let path = std::env::temp_dir().join(format!("musico-rec-{}.wav", std::process::id()));
        r.start(path.clone(), 48000, false);
        std::thread::sleep(Duration::from_millis(100));
        for i in 0..48000 { let x = (i as f32 * 0.05).sin() * 0.5; p.push(x).unwrap(); p.push(x).unwrap(); }
        r.stop();
        let (f, secs, top) = r.done.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert!((top - 0.5).abs() < 1e-3);
        assert!((secs - 1.0).abs() < 1e-6);
        let s = musico_core::sample::decode(&f).unwrap();
        assert!(s.l.len() == 48000 && s.r.is_none() && (s.l[31] - (31.0f32 * 0.05).sin() * 0.5).abs() < 1e-3);
        std::fs::remove_file(f).unwrap();
    }
    /// Plays a click through the real speakers while the real microphone records. On the build machine the speakers and
    /// the microphone are the two ends of a virtual cable, so the click must be in the file.
    fn sound_goes_round(asio: bool) {
        use musico_core::engine::Cmd;
        let a = Audio::start(|| ());
        a.list();
        let open = |w: Want| {
            a.open(w);
            loop { match a.news.recv_timeout(Duration::from_secs(30)).expect("the sound card answers") { News::Lists(l) => eprintln!("{l:?}"), News::Opened(o) => break o } }
        };
        // as a person does it: the speakers first, then the other driver by mistake, then the microphone
        for w in [Want { asio, ..Default::default() }, Want { asio: !asio, mic_on: true, ..Default::default() }, Want { asio, mic_on: true, buffer: 512, ..Default::default() }] {
            let o = open(w);
            eprintln!("{} · {} Hz · {} samples · microphone {:?} · {:?}", o.device, o.sr, o.buffer, o.mic, o.trouble);
            assert!(!o.silent && o.trouble.is_none());
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut o = open(Want { asio, mic_on: true, ..Default::default() });
        eprintln!("{} · {} Hz · {} samples · microphone {:?} · {:?}", o.device, o.sr, o.buffer, o.mic, o.trouble);
        assert!(!o.silent && o.mic.is_some() && o.trouble.is_none());
        let r = Recorder::new(o.remote.rec.take().unwrap(), || ());
        let path = std::env::temp_dir().join(format!("musico-round-{asio}.wav"));
        r.start(path.clone(), o.sr as u32, true);
        std::thread::sleep(Duration::from_millis(100));
        for c in [Cmd::Metronome(true), Cmd::Play(0.0), Cmd::Record(true)] { assert!(o.remote.send(c)); }
        std::thread::sleep(Duration::from_secs(4));
        o.remote.send(Cmd::Record(false));
        r.stop();
        let (f, secs, _) = r.done.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        let s = musico_core::sample::decode(&f).unwrap();
        let peak = |v: &[f32]| v.iter().fold(0f32, |m, x| m.max(x.abs()));
        let q = s.l.len() / 4;
        eprintln!("{secs:.2} s, peaks {:?}, heard back {:?}", s.l.chunks(q.max(1)).map(peak).collect::<Vec<_>>(), o.remote.shared.take_input());
        assert!((secs - 4.0).abs() < 0.5, "{secs} s recorded in 4");
        assert!(peak(&s.l) > 0.01, "silence");
    }
    #[test]
    #[ignore = "needs a sound card with its output wired to its input"]
    fn windows_sound_goes_round() { sound_goes_round(false); }
    #[test]
    #[ignore = "needs an ASIO driver with its output wired to its input"]
    fn asio_sound_goes_round() { sound_goes_round(true); }
}

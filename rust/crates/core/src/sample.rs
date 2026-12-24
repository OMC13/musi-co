//! Sounds in memory, and the bank that finds, decodes and keeps them.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};

pub struct Sample { pub l: Vec<f32>, pub r: Option<Vec<f32>>, pub sr: f32 }
impl Sample {
    pub fn secs(&self) -> f64 { self.l.len() as f64 / f64::from(self.sr) }
    /// The loudest points in `n` slices, for drawing.
    pub fn peaks(&self, n: usize) -> Vec<f32> {
        let len = self.l.len();
        (0..n).map(|i| {
            let (a, b) = (i * len / n, ((i + 1) * len / n).max(i * len / n + 1).min(len));
            self.l[a.min(len)..b].iter().step_by(((b - a.min(b)) / 256).max(1)).fold(0f32, |m, x| m.max(x.abs()))
        }).collect()
    }
}

pub fn decode(path: &Path) -> Result<Sample, String> {
    use symphonia::core::{codecs::audio::AudioDecoderOptions, errors::Error, formats::{TrackType, probe::Hint}, io::MediaSourceStream};
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
    let file = std::fs::File::open(path).map_err(|e| err(&e))?;
    let mut hint = Hint::new();
    if let Some(x) = path.extension().and_then(|x| x.to_str()) { hint.with_extension(x); }
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut fmt = symphonia::default::get_probe().probe(&hint, mss, Default::default(), Default::default()).map_err(|e| err(&e))?;
    let track = fmt.default_track(TrackType::Audio).ok_or_else(|| err(&"no sound in this file"))?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| err(&"no sound in this file"))?;
    let mut dec = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|e| err(&e))?;
    let (mut l, mut r, mut tmp, mut sr, mut stereo) = (vec![], vec![], Vec::<f32>::new(), 44100.0, false);
    loop {
        let packet = match fmt.next_packet() { Ok(Some(p)) => p, Ok(None) => break, Err(_) if !l.is_empty() => break, Err(e) => return Err(err(&e)) };
        if packet.track_id != id { continue; }
        match dec.decode(&packet) {
            Ok(b) => {
                let nc = b.spec().channels().count().max(1);
                sr = b.spec().rate() as f32;
                tmp.resize(b.samples_interleaved(), 0.0);
                b.copy_to_slice_interleaved(&mut tmp);
                stereo |= nc > 1;
                for f in tmp.chunks_exact(nc) { l.push(f[0]); r.push(f[nc.min(2) - 1]); }
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if l.is_empty() { return Err(err(&"no sound in this file")); }
    Ok(Sample { l, r: stereo.then_some(r), sr })
}

enum State { Loading, Ready(Arc<Sample>), Failed(String) }

/// Brings a file from the internet: from this address, to this place.
pub type Fetch = Arc<dyn Fn(&str, &Path) -> Result<(), String> + Send + Sync>;
struct Inner { map: Mutex<HashMap<String, State>>, done: Condvar, rev: AtomicU64, roots: Mutex<Roots>, fetch: Mutex<Option<Fetch>> }

/// Where sounds live.
#[derive(Clone, Default, Debug)]
pub struct Roots {
    /// The open song's folder ("media:" sounds).
    pub song: PathBuf,
    /// Folders that may hold the packs ("pack:") and the downloaded instruments ("sound:"), first match wins.
    pub data: Vec<PathBuf>,
}

/// Sounds are decoded in the background and kept until Musi-Co closes: the audio thread can hold on to them safely.
#[derive(Clone)]
pub struct Bank { inner: Arc<Inner>, jobs: mpsc::Sender<(String, String)>, /** sounds that may come from the internet: they must not hold up the others */ far: mpsc::Sender<(String, String)> }

impl Default for Bank { fn default() -> Self { Self::new() } }

impl Bank {
    pub fn new() -> Bank {
        let inner = Arc::new(Inner { map: Mutex::default(), done: Condvar::new(), rev: AtomicU64::new(0), roots: Mutex::default(), fetch: Mutex::default() });
        let crew = |n: usize| {
            let (tx, rx) = mpsc::channel::<(String, String)>();
            let rx = Arc::new(Mutex::new(rx));
            for _ in 0..n {
                let (rx, inner) = (rx.clone(), inner.clone());
                std::thread::spawn(move || loop {
                    let Ok((key, src)) = rx.lock().unwrap().recv() else { break };
                    let (roots, fetch) = (inner.roots.lock().unwrap().clone(), inner.fetch.lock().unwrap().clone());
                    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(&src, &roots, fetch.as_ref()))).unwrap_or_else(|_| Err("this file could not be read".into()));
                    inner.map.lock().unwrap().insert(key, match got { Ok(s) => State::Ready(Arc::new(s)), Err(e) => State::Failed(e) });
                    inner.rev.fetch_add(1, Ordering::Release);
                    inner.done.notify_all();
                });
            }
            tx
        };
        let (jobs, far) = (crew(3), crew(6));
        Bank { inner, jobs, far }
    }
    pub fn set_fetch(&self, f: Fetch) { *self.inner.fetch.lock().unwrap() = Some(f); }
    /// Sounds that could not be had are asked for again.
    pub fn retry(&self) { let mut m = self.inner.map.lock().unwrap(); let n = m.len(); m.retain(|_, s| !matches!(s, State::Failed(_))); if m.len() != n { self.inner.rev.fetch_add(1, Ordering::Release); } }
    pub fn set_roots(&self, r: Roots) { *self.inner.roots.lock().unwrap() = r; }
    pub fn roots(&self) -> Roots { self.inner.roots.lock().unwrap().clone() }
    /// Goes up each time a sound finishes loading.
    pub fn rev(&self) -> u64 { self.inner.rev.load(Ordering::Acquire) }
    fn key(&self, src: &str) -> String {
        if src.starts_with("media:") { format!("{}|{src}", self.inner.roots.lock().unwrap().song.display()) } else { src.to_string() }
    }
    /// The sound if it is ready; asks for it otherwise.
    pub fn get(&self, src: &str) -> Option<Arc<Sample>> {
        if src.is_empty() { return None; }
        let key = self.key(src);
        let mut m = self.inner.map.lock().unwrap();
        match m.get(&key) {
            Some(State::Ready(s)) => Some(s.clone()),
            Some(_) => None,
            None => { m.insert(key.clone(), State::Loading); let _ = if src.starts_with("real:") { &self.far } else { &self.jobs }.send((key, src.to_string())); None }
        }
    }
    pub fn error(&self, src: &str) -> Option<String> {
        match self.inner.map.lock().unwrap().get(&self.key(src)) { Some(State::Failed(e)) => Some(e.clone()), _ => None }
    }
    /// Waits for the sound.
    pub fn wait(&self, src: &str) -> Result<Arc<Sample>, String> {
        if src.is_empty() { return Err("no sound chosen".into()); }
        if let Some(s) = self.get(src) { return Ok(s); }
        let key = self.key(src);
        let mut m = self.inner.map.lock().unwrap();
        loop {
            match m.get(&key) {
                Some(State::Ready(s)) => return Ok(s.clone()),
                Some(State::Failed(e)) => return Err(e.clone()),
                _ => m = self.inner.done.wait(m).unwrap(),
            }
        }
    }
}

/// The file behind a sound name, if it is one.
pub fn file_of(src: &str, roots: &Roots) -> Option<PathBuf> {
    let safe = |s: &str| !s.split(['/', '\\']).any(|p| p == "..") && !Path::new(s).is_absolute() && !s.contains(':');
    if let Some(p) = src.strip_prefix("user:") { return Some(PathBuf::from(p)); }
    if let Some(p) = src.strip_prefix("media:") { return safe(p).then(|| roots.song.join("media").join(p)); }
    if let Some((i, k)) = crate::real::named(src) { return roots.data.iter().map(|d| d.join(i.file(k))).find(|p| p.is_file()); }
    for (pre, dir) in [("pack:", "packs"), ("sound:", "sounds")] {
        if let Some(p) = src.strip_prefix(pre) { return safe(p).then(|| roots.data.iter().map(|d| d.join(dir).join(p)).find(|p| p.is_file())).flatten(); }
    }
    None
}

fn load(src: &str, roots: &Roots, fetch: Option<&Fetch>) -> Result<Sample, String> {
    if let Some((i, k)) = crate::real::named(src) && file_of(src, roots).is_none() {
        let (Some(f), Some(d)) = (fetch, roots.data.first()) else { return Err(format!("{} is not on this computer", i.label)) };
        f(&i.url(k), &d.join(i.file(k)))?;
    }
    if let Some(f) = file_of(src, roots) { return decode(&f); }
    if let Some((pack, name)) = src.strip_prefix("pack:").and_then(|p| p.split_once('/')) {
        if let Some(s) = crate::packs::make(pack, name.strip_suffix(".wav").unwrap_or(name)) { return Ok(s); }
    }
    Err(format!("{src} was not found"))
}

/// 24-bit WAV.
pub fn write_wav(path: &Path, l: &[f32], r: Option<&[f32]>, sr: u32) -> Result<(), String> {
    let e = |e: hound::Error| e.to_string();
    let spec = hound::WavSpec { channels: 1 + r.is_some() as u16, sample_rate: sr, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).map_err(e)?;
    let q = |x: f32| (x.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
    for i in 0..l.len() { w.write_sample(q(l[i])).map_err(e)?; if let Some(r) = r { w.write_sample(q(r[i])).map_err(e)?; } }
    w.finalize().map_err(e)
}

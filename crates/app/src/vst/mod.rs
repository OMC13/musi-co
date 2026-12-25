//! VST3 plugins. Each one runs in a process of its own (this same program, started with `--plugin`), so a plugin that
//! crashes or hangs goes silent and Musi-Co plays on.
pub mod child;
mod shm;
mod state;

use musico_core::model::Song;
use musico_core::plug::{Note, Plug, Plugs, When};
use musico_core::voice::BLOCK;
use serde_json::{Value, json};
use shm::{Bell, NOTES, RawNote, Shm};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

type Wake = Arc<dyn Fn() + Send + Sync>;
fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }

// ---- sound ----
struct Link { shm: Shm, dead: AtomicBool }
struct Live { link: Arc<Link>, pend: Vec<RawNote>, down: u128, quiet: u32, asked: bool, limit: Duration }
/// About two seconds without sound: long enough for echoes with gaps.
const REST: u32 = 100_000;

impl Plug for Live {
    fn begin(&mut self, notes: &[Note], input: Option<(&[f32], &[f32])>, when: &When) {
        self.asked = false;
        for n in notes {
            if self.pend.len() == self.pend.capacity() { break; }
            self.pend.push(RawNote { at: n.at, on: u32::from(n.on), pitch: u32::from(n.pitch), vel: n.vel });
            let bit = 1u128 << (n.pitch & 127);
            if n.on { self.down |= bit } else { self.down &= !bit }
        }
        if self.link.dead.load(Relaxed) { self.pend.clear(); return; }
        let h = self.link.shm.head();
        if input.is_some_and(|(l, r)| l.iter().chain(r).any(|x| x.abs() > 1e-6)) || self.down != 0 || !self.pend.is_empty() { self.quiet = 0; }
        if self.quiet > REST && h.awake.load(Relaxed) == 0 { return; }
        let req = h.req.load(Relaxed);
        if h.done.load(Acquire) != req {
            // still busy with an earlier block: this one is skipped, but no note is lost
            for n in &mut self.pend { n.at = 0; }
            return;
        }
        // SAFETY: `done` has caught up with `req`: it is this side's turn.
        let b = unsafe { self.link.shm.body() };
        let n = self.pend.len().min(NOTES);
        b.notes[..n].copy_from_slice(&self.pend[..n]);
        self.pend.drain(..n);
        (b.n, b.playing, b.bpm, b.beat, b.has_in) = (n as u32, u32::from(when.playing), when.bpm, when.beat, u32::from(input.is_some()));
        if let Some((l, r)) = input { b.input[0].copy_from_slice(&l[..BLOCK]); b.input[1].copy_from_slice(&r[..BLOCK]); }
        self.link.shm.ring(Bell::Request, req.wrapping_add(1));
        self.asked = true;
    }
    fn end(&mut self, l: &mut [f32], r: &mut [f32]) -> bool {
        if !std::mem::take(&mut self.asked) { return false; }
        let h = self.link.shm.head();
        let req = h.req.load(Relaxed);
        let end = Instant::now() + self.limit;
        while h.done.load(Acquire) != req {
            if self.link.dead.load(Relaxed) || Instant::now() >= end { return false; }
            self.link.shm.wait(Bell::Done, req.wrapping_sub(1), self.limit.min(Duration::from_millis(100)));
        }
        if h.ok.load(Relaxed) == 0 { return false; }
        // SAFETY: as in begin.
        let b = unsafe { self.link.shm.body() };
        l[..BLOCK].copy_from_slice(&b.output[0]); r[..BLOCK].copy_from_slice(&b.output[1]);
        if l.iter().chain(r.iter()).any(|x| x.abs() > 1e-6) { self.quiet = 0; } else { self.quiet = self.quiet.saturating_add(BLOCK as u32); }
        true
    }
}

/// The plugins that are ready to play, by the id of their channel or effect.
pub struct Table { on: Mutex<HashMap<String, (u64, Arc<Link>)>>, rev: AtomicU64, limit: Duration }
impl Table {
    fn new(limit: Duration) -> Arc<Table> { Arc::new(Table { on: Default::default(), rev: AtomicU64::new(0), limit }) }
    pub fn rev(&self) -> u64 { self.rev.load(Acquire) }
    fn put(&self, id: &str, l: Option<Arc<Link>>) {
        let mut m = hold(&self.on);
        let n = self.rev.fetch_add(1, AcqRel) + 1;
        match l { Some(l) => { m.insert(id.into(), (n, l)); } None => { m.remove(id); } }
    }
    /// Takes `id` away, if it is still this one.
    fn drop_link(&self, id: &str, l: &Arc<Link>) { let same = hold(&self.on).get(id).is_some_and(|x| Arc::ptr_eq(&x.1, l)); if same { self.put(id, None); } }
}
impl Plugs for Table {
    fn rev(&self, id: &str) -> u64 { hold(&self.on).get(id).map_or(0, |x| x.0) }
    fn late(&self, id: &str) -> usize { hold(&self.on).get(id).map_or(0, |x| x.1.shm.head().late.load(Relaxed) as usize) }
    fn open(&self, id: &str) -> Option<Box<dyn Plug>> {
        let link = hold(&self.on).get(id)?.1.clone();
        Some(Box::new(Live { link, pend: Vec::with_capacity(1024), down: 0, quiet: 0, asked: false, limit: self.limit }))
    }
}

// ---- the processes ----
pub struct Param { pub id: u32, pub name: String, pub v: f64, pub def: f64, pub text: String, pub steps: i64 }
#[derive(Default)]
pub struct Status { pub ready: bool, pub error: Option<String>, pub note: Option<String>, pub window: bool, pub editor: bool, pub params: Vec<Param>, kept: bool, saves: u32 }
struct Slot { state: PathBuf, name: String, tx: mpsc::Sender<String>, st: Arc<Mutex<Status>>, gone: Arc<AtomicBool>, link: Arc<Link>, pid: Arc<AtomicU32>, sr: f32 }
impl Slot { fn tell(&self, v: Value) { let _ = self.tx.send(v.to_string()); } }

struct Job { id: String, found: Found, state: PathBuf, keep: bool, offline: bool, sr: f32, after: Option<Arc<AtomicBool>> }

fn me() -> Command {
    let exe = std::env::current_exe().unwrap_or_else(|_| "musico".into());
    // a test runs from somewhere below the program's folder: how far below differs between versions of cargo
    #[cfg(test)]
    let exe = exe.ancestors().skip(1).map(|d| d.join(format!("musico{}", std::env::consts::EXE_SUFFIX))).find(|p| p.is_file()).expect("build the program first");
    let mut c = Command::new(exe);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    c
}
fn heard(line: &str) -> Option<Value> { serde_json::from_str::<Value>(line).ok().filter(|_| line.starts_with(child::MARK)).map(|mut v| v["musico"].take()) }
fn wait_or_kill(c: &mut Child, t: Duration) {
    let end = Instant::now() + t;
    while Instant::now() < end { if !matches!(c.try_wait(), Ok(None)) { return; } std::thread::sleep(Duration::from_millis(10)); }
    let _ = c.kill();
    let _ = c.wait();
}

fn start(job: Job, table: Arc<Table>, wake: Wake) -> Result<Slot, String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let mem = format!("musico-{}-{}-{}", std::process::id(), N.fetch_add(1, Relaxed), musico_core::model::uid());
    let link = Arc::new(Link { shm: Shm::create(&mem).map_err(|e| format!("No memory to share with the plugin: {e}"))?, dead: AtomicBool::new(false) });
    let (tx, rx) = mpsc::channel::<String>();
    let st = Arc::new(Mutex::new(Status::default()));
    let (gone, pid) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
    let slot = Slot { state: job.state.clone(), name: job.found.name.clone(), tx, st: st.clone(), gone: gone.clone(), link: link.clone(), pid: pid.clone(), sr: job.sr };
    std::thread::spawn(move || {
        // the one before it, on the same settings, finishes first
        if let Some(a) = &job.after { let t = Instant::now(); while !a.load(Acquire) && t.elapsed() < Duration::from_secs(6) { std::thread::sleep(Duration::from_millis(10)); } }
        let fail = |e: String| { hold(&st).error = Some(e); wake(); };
        let mut c = match me().arg("--plugin").arg(&mem).spawn() { Ok(c) => c, Err(e) => { gone.store(true, Release); return fail(format!("The plugin's process did not start: {e}")); } };
        pid.store(c.id(), Relaxed);
        let (Some(mut to), Some(from)) = (c.stdin.take(), c.stdout.take()) else { return };
        let cfg = json!({"path": job.found.path, "uid": job.found.uid, "name": job.found.name, "state": job.state, "keep": job.keep, "offline": job.offline, "sr": job.sr, "parent": std::process::id()});
        let _ = writeln!(to, "{cfg}");
        let leaving = Arc::new(AtomicBool::new(false));
        let ear = {
            let (st, link, table, wake, id, leaving) = (st.clone(), link.clone(), table.clone(), wake.clone(), job.id.clone(), leaving.clone());
            std::thread::spawn(move || {
                for raw in BufReader::new(from).split(b'\n') {
                    let Ok(raw) = raw else { break };
                    let Some(v) = heard(String::from_utf8_lossy(&raw).trim()) else { continue };
                    let text = || v["text"].as_str().map(String::from);
                    let mut s = hold(&st);
                    match v["ev"].as_str().unwrap_or("") {
                        "ready" => { s.ready = true; s.editor = v["editor"] == true; table.put(&id, Some(link.clone())); }
                        // the plugin stays, but the plan has to wait for it longer, or less
                        "late" => { table.rev.fetch_add(1, AcqRel); }
                        "error" => s.error = text(),
                        "note" => s.note = text(),
                        "window" => s.window = v["open"] == true,
                        "state" => s.kept = true,
                        "saved" => { s.saves += 1; s.kept = true; if text().is_some() { s.note = text(); } }
                        "params" => s.params = v["list"].as_array().into_iter().flatten().map(|p| Param { id: p[0].as_u64().unwrap_or(0) as u32, name: p[1].as_str().unwrap_or("").into(), v: p[2].as_f64().unwrap_or(0.0), def: p[3].as_f64().unwrap_or(0.0), text: p[4].as_str().unwrap_or("").into(), steps: p[5].as_i64().unwrap_or(0) }).collect(),
                        _ => {}
                    }
                    drop(s);
                    wake();
                }
                link.dead.store(true, Relaxed);
                table.drop_link(&id, &link);
                let mut s = hold(&st);
                (s.ready, s.window) = (false, false);
                if s.error.is_none() && !leaving.load(Acquire) { s.error = Some("The plugin stopped working. The rest of the song plays on.".into()); }
                drop(s);
                wake();
            })
        };
        while let Ok(l) = rx.recv() { if writeln!(to, "{l}").is_err() { break; } }
        // the plugin saves its settings when its input ends
        leaving.store(true, Release);
        drop(to);
        wait_or_kill(&mut c, Duration::from_secs(5));
        let _ = ear.join();
        gone.store(true, Release);
    });
    Ok(slot)
}

// ---- which plugins there are ----
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Found { pub path: PathBuf, pub name: String, pub vendor: String, pub uid: String, pub inst: bool, pub kind: String }
#[derive(Default)]
pub struct Scan { pub list: Vec<Found>, pub bad: Vec<(PathBuf, String)>, pub running: bool, pub now: String, pub rev: u64 }

pub fn folders(extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    let var = |k: &str| std::env::var_os(k).filter(|s| !s.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        v.extend(["CommonProgramFiles", "CommonProgramW6432"].iter().filter_map(|k| var(k)).map(|p| p.join("VST3")));
        v.extend(var("LOCALAPPDATA").map(|p| p.join("Programs").join("Common").join("VST3")));
    } else {
        v.extend(var("HOME").map(|p| p.join(".vst3")));
        v.extend(["/usr/lib/vst3", "/usr/local/lib/vst3"].map(PathBuf::from));
    }
    v.extend(extra.iter().cloned());
    let mut seen = HashSet::new();
    v.retain(|p| seen.insert(p.to_string_lossy().to_lowercase()));
    v
}
fn bundles(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let is = |p: &Path| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vst3"));
    if is(dir) { out.push(dir.into()); return; }
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        // a bundle is taken whole; vendors also keep theirs in folders of their own
        if is(&p) { out.push(p); } else if p.is_dir() && depth < 5 { bundles(&p, depth + 1, out); }
    }
}
fn probe(path: &Path) -> Result<Vec<Found>, String> {
    let mut c = me().arg("--probe").arg(path).spawn().map_err(|e| e.to_string())?;
    let Some(o) = c.stdout.take() else { return Err("no output".into()) };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || for raw in BufReader::new(o).split(b'\n').map_while(Result::ok) { if let Some(v) = heard(String::from_utf8_lossy(&raw).trim()) { let _ = tx.send(v); } });
    let r = rx.recv_timeout(Duration::from_secs(60));
    let _ = c.kill();
    let _ = c.wait();
    match r {
        Ok(v) if v["ev"] == "found" => {
            let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
            let l: Vec<Found> = v["plugins"].as_array().into_iter().flatten().map(|x| Found { path: path.into(), name: s(x, "name"), vendor: s(x, "vendor"), uid: s(x, "uid"), inst: x["inst"] == true, kind: s(x, "kind") }).collect();
            if l.is_empty() { Err("There is no plugin inside.".into()) } else { Ok(l) }
        }
        Ok(v) => Err(v["text"].as_str().unwrap_or("The plugin did not answer.").into()),
        Err(mpsc::RecvTimeoutError::Timeout) => Err("The plugin took more than a minute to open.".into()),
        Err(_) => Err("The plugin crashed while it was being checked.".into()),
    }
}
fn stamp(p: &Path) -> u64 { std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()) }

/// Checks new and changed plugins, each in its own process. What was found before comes from the file at once.
fn scan(cache: &Path, extra: &[PathBuf], again: bool, to: &Mutex<Scan>, wake: &Wake) {
    let old: Value = std::fs::read(cache).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
    let mut all = vec![];
    for f in folders(extra) { bundles(&f, 0, &mut all); }
    all.sort(); all.dedup();
    let (mut list, mut bad, mut keep, mut todo) = (vec![], vec![], serde_json::Map::new(), vec![]);
    for p in all {
        let k = p.to_string_lossy().into_owned();
        let e = &old[&k];
        if e["t"].as_u64() == Some(stamp(&p)) && !(again && e["bad"].is_string()) {
            if let Some(b) = e["bad"].as_str() { bad.push((p, b.to_string())); }
            for x in e["ok"].as_array().into_iter().flatten() {
                let s = |k: &str| x[k].as_str().unwrap_or("").to_string();
                list.push(Found { path: k.clone().into(), name: s("name"), vendor: s("vendor"), uid: s("uid"), inst: x["inst"] == true, kind: s("kind") });
            }
            keep.insert(k, e.clone());
        } else { todo.push(p); }
    }
    let show = |list: &mut Vec<Found>, bad: &[(PathBuf, String)], now: String, running: bool| {
        list.sort_by_key(|f| f.name.to_lowercase());
        let mut s = hold(to);
        (s.list, s.bad, s.now, s.running) = (list.clone(), bad.to_vec(), now, running);
        s.rev += 1;
        drop(s);
        wake();
    };
    let n = todo.len();
    for (i, p) in todo.into_iter().enumerate() {
        show(&mut list, &bad, format!("Checking {} ({} of {n})", p.file_stem().unwrap_or_default().to_string_lossy(), i + 1), true);
        let e = match probe(&p) {
            Ok(l) => { let v: Vec<Value> = l.iter().map(|f| json!({"name": f.name, "vendor": f.vendor, "uid": f.uid, "inst": f.inst, "kind": f.kind})).collect(); list.extend(l); json!({"t": stamp(&p), "ok": v}) }
            Err(b) => { let v = json!({"t": stamp(&p), "bad": b}); bad.push((p.clone(), b)); v }
        };
        keep.insert(p.to_string_lossy().into_owned(), e);
        let _ = std::fs::write(cache, serde_json::to_vec(&keep).unwrap_or_default());
    }
    show(&mut list, &bad, String::new(), false);
}

impl Found {
    /// One text for the browser's drags and the menus.
    pub fn key(&self) -> String { format!("vst3:{}|{}", self.name, self.path.display()) }
}
/// Name and path out of `key`.
pub fn unkey(k: &str) -> Option<(&str, &str)> { k.strip_prefix("vst3:")?.split_once('|') }

// ---- for the window ----
pub struct Host { slots: HashMap<String, Slot>, leaving: HashMap<String, Arc<AtomicBool>>, pub table: Arc<Table>, pub scan: Arc<Mutex<Scan>>, cache: PathBuf, wake: Wake, missing: HashMap<String, u64> }

/// What a channel or effect of a song needs.
struct Need { id: String, path: String, name: String, state: PathBuf }
fn needs(s: &Song, folder: &Path) -> Vec<Need> {
    let one = |id: &str, x: &serde_json::Map<String, Value>, label: &str| {
        let t = |k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        // only a file of the song's own folder, whatever the song says
        let f = Path::new(&t("state")).file_name().map_or_else(|| format!("{id}.bin"), |f| f.to_string_lossy().into_owned());
        let n = t("plugin_name");
        Need { id: id.into(), path: t("path"), name: if n.is_empty() || n == "-" { label.into() } else { n }, state: folder.join("states").join(f) }
    };
    s.channels.iter().filter(|c| c.kind == "vst").map(|c| one(&c.id, &c.extra, "")).chain(s.mixer.iter().flat_map(|m| &m.fx).filter(|f| f.kind == "vst").map(|f| one(&f.id, &f.extra, f.extra.get("name").and_then(Value::as_str).unwrap_or("")))).collect()
}
/// The installed plugin a song means. Only plugins found on this computer are ever opened, never a path out of a song file.
fn pick(list: &[Found], path: &str, name: &str) -> Option<Found> {
    let file = |p: &str| p.replace('\\', "/").rsplit('/').next().unwrap_or("").to_lowercase();
    let same = |f: &&Found| f.path.to_string_lossy() == path;
    let named = |f: &&Found| f.name.eq_ignore_ascii_case(name);
    list.iter().find(|f| same(f) && named(f)).or_else(|| list.iter().find(same))
        .or_else(|| list.iter().find(|f| file(&f.path.to_string_lossy()) == file(path) && (name.is_empty() || named(f))))
        .or_else(|| list.iter().find(|f| !name.is_empty() && named(f))).cloned()
}

impl Host {
    pub fn new(cache: PathBuf, extra: Vec<PathBuf>, wake: impl Fn() + Send + Sync + 'static) -> Host {
        let h = Host { slots: HashMap::new(), leaving: HashMap::new(), table: Table::new(Duration::from_millis(4)), scan: Default::default(), cache, wake: Arc::new(wake), missing: HashMap::new() };
        h.rescan(extra, false);
        h
    }
    pub fn rescan(&self, extra: Vec<PathBuf>, again: bool) {
        { let mut s = hold(&self.scan); if s.running { return; } s.running = true; }
        let (c, s, w) = (self.cache.clone(), self.scan.clone(), self.wake.clone());
        std::thread::spawn(move || scan(&c, &extra, again, &s, &w));
    }
    /// Starts what the song needs and lets go of the rest. Returns the ids whose settings were just saved for the first time.
    pub fn follow(&mut self, s: &Song, folder: &Path, sr: f32) -> Vec<String> {
        let need = needs(s, folder);
        self.leaving.retain(|_, g| !g.load(Acquire));
        let out: Vec<String> = self.slots.iter().filter(|(k, x)| !need.iter().any(|n| n.id == **k && n.state == x.state)).map(|(k, _)| k.clone()).collect();
        for k in out { self.stop(&k); }
        self.missing.retain(|k, _| need.iter().any(|n| n.id == *k));
        let (rev, running) = { let s = hold(&self.scan); (s.rev, s.running) };
        for n in need {
            if let Some(x) = self.slots.get_mut(&n.id) {
                if x.sr != sr { x.sr = sr; x.tell(json!({"do": "rate", "sr": sr})); }
                continue;
            }
            if self.missing.get(&n.id) == Some(&rev) && rev > 0 { continue; }
            let f = pick(&hold(&self.scan).list, &n.path, &n.name);
            match f {
                Some(found) => { self.missing.remove(&n.id); let after = self.leaving.remove(&n.id); self.launch(Job { after, id: n.id, found, state: n.state, keep: true, offline: false, sr }); }
                None => if !running { self.missing.insert(n.id, rev); },
            }
        }
        self.slots.iter().filter(|(_, x)| std::mem::take(&mut hold(&x.st).kept)).map(|(k, _)| k.clone()).collect()
    }
    fn launch(&mut self, j: Job) { let id = j.id.clone(); if let Ok(s) = start(j, self.table.clone(), self.wake.clone()) { self.slots.insert(id, s); } }
    fn stop(&mut self, id: &str) {
        let Some(s) = self.slots.remove(id) else { return };
        self.table.put(id, None);
        s.link.dead.store(true, Relaxed);
        self.leaving.insert(id.into(), s.gone);
    }
    /// Once more, after it stopped or was missing.
    pub fn again(&mut self, id: &str) { self.stop(id); self.missing.remove(id); }
    pub fn open(&self, id: &str) {
        let Some(s) = self.slots.get(id) else { return };
        #[cfg(windows)]
        // SAFETY: lets that process bring its window to the front, once.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(s.pid.load(Relaxed)); }
        #[cfg(not(windows))]
        let _ = &s.pid;
        s.tell(json!({"do": "open"}));
    }
    pub fn close(&self, id: &str) { if let Some(s) = self.slots.get(id) { s.tell(json!({"do": "close"})); } }
    pub fn ask_params(&self, id: &str) { if let Some(s) = self.slots.get(id) { s.tell(json!({"do": "params"})); } }
    pub fn set_param(&self, id: &str, p: u32, v: f64) { if let Some(s) = self.slots.get(id) { s.tell(json!({"do": "set", "id": p, "v": v})); } }
    /// Saves and waits for it: before the song's files are copied somewhere.
    pub fn save_now(&self) {
        let l: Vec<_> = self.slots.values().filter(|x| hold(&x.st).ready).map(|x| { let n = hold(&x.st).saves; x.tell(json!({"do": "save"})); (x.st.clone(), n) }).collect();
        saved(&l, Duration::from_secs(3));
    }
    pub fn is_missing(&self, id: &str) -> bool { self.missing.contains_key(id) }
    pub fn status<R>(&self, id: &str, f: impl FnOnce(&Status, &str) -> R) -> Option<R> { let s = self.slots.get(id)?; Some(f(&hold(&s.st), &s.name)) }

    /// Copies of the song's plugins that wait for nobody, to write the song to a file.
    pub fn for_export(&self, s: &Song, folder: &Path, sr: f32) -> Export {
        let live: Vec<_> = self.slots.values().filter(|x| hold(&x.st).ready).map(|x| { let n = hold(&x.st).saves; x.tell(json!({"do": "save"})); (x.st.clone(), n) }).collect();
        let list = hold(&self.scan).list.clone();
        Export { live, jobs: needs(s, folder).into_iter().map(|n| (pick(&list, &n.path, &n.name), n)).map(|(f, n)| { let name = n.name.clone(); (name, f.map(|found| Job { id: n.id, found, state: n.state, keep: false, offline: true, sr, after: None })) }).collect(), slots: vec![] }
    }
    /// At the end of the program: every plugin saves its settings and goes.
    pub fn finish(&mut self) {
        let ids: Vec<String> = self.slots.keys().cloned().collect();
        for i in ids { self.stop(&i); }
        let end = Instant::now() + Duration::from_secs(5);
        while self.leaving.values().any(|g| !g.load(Acquire)) && Instant::now() < end { std::thread::sleep(Duration::from_millis(10)); }
    }
}

fn saved(l: &[(Arc<Mutex<Status>>, u32)], most: Duration) {
    let end = Instant::now() + most;
    while l.iter().any(|(s, n)| { let s = hold(s); s.ready && s.saves == *n }) && Instant::now() < end { std::thread::sleep(Duration::from_millis(2)); }
}

pub struct Export { live: Vec<(Arc<Mutex<Status>>, u32)>, jobs: Vec<(String, Option<Job>)>, slots: Vec<Slot> }
impl Export {
    /// Waits until they are ready. Also returns the names of those that are not: the song is written without them.
    pub fn ready(&mut self) -> (Option<Arc<dyn Plugs>>, Vec<String>) {
        if self.jobs.is_empty() { return (None, vec![]); }
        saved(&self.live, Duration::from_secs(5));
        let table = Table::new(Duration::from_secs(30));
        let mut without = vec![];
        for (name, j) in self.jobs.drain(..) {
            match j.map(|j| start(j, table.clone(), Arc::new(|| {}))) { Some(Ok(s)) => self.slots.push(s), _ => without.push(name) }
        }
        let end = Instant::now() + Duration::from_secs(60);
        for s in &self.slots {
            loop {
                { let t = hold(&s.st); if t.ready { break; } if t.error.is_some() || Instant::now() > end { without.push(s.name.clone()); break; } }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        (Some(table), without)
    }
}

#[cfg(test)]
mod tests {
    //! With real plugins: MUSICO_TEST_VST3 is a folder that holds the instrument Kars and the effect 3BandEQ (both of DPF-Plugins).
    use super::*;
    use musico_core::engine::{Cmd, Engine, render};
    use musico_core::model::{Fx, NewChannel, Note as SongNote};
    use musico_core::plan::Planner;
    use musico_core::sample::Bank;

    fn until(t: u64, what: &str, mut f: impl FnMut() -> bool) { let end = Instant::now() + Duration::from_secs(t); while !f() { assert!(Instant::now() < end, "{what}: took too long"); std::thread::sleep(Duration::from_millis(5)); } }
    fn peak(v: &[f32]) -> f32 { v.iter().fold(0f32, |a, x| a.max(x.abs())) }

    #[test]
    #[ignore = "needs plugins"]
    fn plugins_play() {
        let at = PathBuf::from(std::env::var_os("MUSICO_TEST_VST3").expect("MUSICO_TEST_VST3"));
        let dir = std::env::temp_dir().join(format!("musico-vst-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("states")).unwrap();
        let mut h = Host::new(dir.join("plugins.json"), vec![at.clone()], || {});
        until(90, "looking for plugins", || !hold(&h.scan).running);
        let (kars, eq) = { let s = hold(&h.scan); println!("found {:?}, bad {:?}", s.list.iter().map(|f| (&f.name, f.inst)).collect::<Vec<_>>(), s.bad); let f = |n: &str| s.list.iter().find(|f| f.name == n).unwrap_or_else(|| panic!("{n} is not there")).clone(); (f("Kars"), f("3 Band EQ")) };
        assert!(kars.inst && !eq.inst);

        let mut d = Song::starter("plugins", 120.0);
        d.channels.clear();
        for p in &mut d.patterns { p.data.clear(); }
        let id = d.add_channel("Kars", NewChannel::Plugin(&kars.path.to_string_lossy(), &kars.name));
        d.cur_mut().data.entry(id.clone()).or_default().notes.push(SongNote { s: 0.5, d: 1.0, p: 57, v: 100.0, ..Default::default() });
        let ins = d.channels[0].insert.unwrap();
        d.mixer[ins].fx.push(Fx::plugin(&eq.path.to_string_lossy(), &eq.name));
        let fx = d.mixer[ins].fx[0].id.clone();

        // live, a buffer at a time, as fast as a sound card asks for it
        h.follow(&d, &dir, 48000.0);
        until(30, "starting", || [&id, &fx].iter().all(|i| h.status(i, |s, _| { assert!(s.error.is_none(), "{:?}", s.error); s.ready }) == Some(true)));
        let mut pl = Planner::new(48000.0);
        pl.plugs = Some(h.table.clone());
        let bank = Bank::new();
        let (mut e, mut r) = Engine::new(48000.0, pl.plan(&d, &bank));
        r.send(Cmd::Play(0.0));
        let mut out = vec![0f32; 96000];
        let mut worst = Duration::ZERO;
        for b in out.chunks_mut(512) { let t = Instant::now(); e.fill(b, 2); worst = worst.max(t.elapsed()); std::thread::sleep(Duration::from_millis(5).saturating_sub(t.elapsed())); }
        // the note starts a quarter of a second in: nothing before it, sound after it
        println!("live: peak {:.3}, slowest buffer {worst:?}", peak(&out));
        assert!(peak(&out[..23900]) < 1e-3 && peak(&out[24000..36000]) > 0.02, "{} {}", peak(&out[..23900]), peak(&out[24000..36000]));

        // a file: the same every time, and as loud
        let go = |h: &Host, d: &Song| { let mut x = h.for_export(d, &dir, 48000.0); let (t, without) = x.ready(); assert!(without.is_empty(), "{without:?}"); let t0 = Instant::now(); let v = render(d, &bank, t, 48000.0, 1.0, |_| true).unwrap().0; println!("export: {:.1} s of sound in {:?}", v.len() as f32 / 48000.0, t0.elapsed()); v };
        let a = go(&h, &d);
        assert!(peak(&a) > 0.02);

        // a setting changes the sound, is saved, and comes back in another process
        h.ask_params(&fx);
        until(5, "settings", || h.status(&fx, |s, _| !s.params.is_empty()).unwrap());
        let (p, was) = h.status(&fx, |s, _| s.params.iter().find(|p| p.name == "Master").map(|p| (p.id, p.v))).unwrap().expect("Master");
        h.set_param(&fx, p, 0.0);
        until(5, "a new value", || h.status(&fx, |s, _| s.params.iter().any(|x| x.id == p && x.v != was)).unwrap());
        h.save_now();
        assert_eq!(std::fs::read(dir.join("states").join(format!("{fx}.bin"))).unwrap()[..4], [0x56, 0x43, 0x32, 0x21]);
        let b = go(&h, &d);
        assert!(peak(&b) < peak(&a) * 0.3, "{} {}", peak(&a), peak(&b));

        // one that dies goes silent, says so, and starts again
        let pid = h.slots[&id].pid.load(Relaxed);
        let _ = if cfg!(windows) { Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).status() } else { Command::new("kill").args(["-9", &pid.to_string()]).status() };
        until(5, "noticing", || h.status(&id, |s, _| s.error.is_some()) == Some(true));
        let t = Instant::now();
        r.send(Cmd::Plan(Box::new(pl.plan(&d, &bank))));
        let mut out = vec![0f32; 48000];
        e.fill(&mut out, 2);
        assert!(t.elapsed() < Duration::from_millis(400));
        h.again(&id);
        h.follow(&d, &dir, 48000.0);
        until(30, "starting again", || h.status(&id, |s, _| s.ready) == Some(true));
        // another rate
        h.follow(&d, &dir, 44100.0);
        h.save_now();
        h.status(&id, |s, _| assert!(s.error.is_none(), "{:?} {:?}", s.error, s.note));
        // a song that names a plugin by a path of its own does not get to open it
        assert!(pick(&hold(&h.scan).list, "\\\\server\\bad.vst3", "Bad").is_none());
        drop(e);
        h.finish();
        assert!(h.leaving.values().all(|g| g.load(Acquire)));
        let _ = std::fs::remove_dir_all(dir);
    }
}

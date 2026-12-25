//! The other side: one plugin in a process of its own. If the plugin crashes, only this process goes.
use super::shm::{Bell, NOTES, Shm};
use super::state::State;
use musico_core::engine::QuickMath;
use musico_core::voice::BLOCK;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use vst3_host::audio::BusAudioBuffers;
use vst3_host::midi::{MidiChannel, MidiEvent};
use vst3_host::plugin::{ControlLink, ProcessMode, TransportPosition};
use vst3_host::window::PluginWindow;
use vst3_host::{Plugin, Vst3Host};

pub const MARK: &str = "{\"musico\":";
fn say(v: Value) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "\n{MARK}{v}}}"); let _ = o.flush(); }
fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|p| p.into_inner()) }

/// `musico --probe <file>`: which plugins are in there.
pub fn probe(path: &str) -> i32 {
    sys::quiet_errors();
    let r = sys::preload(Path::new(path)).and_then(|()| vst3_host::discovery::list_plugin_classes(Path::new(path)).map_err(|e| e.to_string()));
    match r {
        Ok(f) => {
            let v: Vec<Value> = f.classes.iter().filter(|c| c.category == "Audio Module Class").map(|c| {
                json!({"name": c.name, "uid": c.class_id, "vendor": if c.vendor.is_empty() { &f.factory.vendor } else { &c.vendor }, "inst": c.sub_categories.iter().any(|s| s == "Instrument"), "kind": c.sub_categories.join(" · ")})
            }).collect();
            say(json!({"ev": "found", "plugins": v}));
        }
        Err(e) => say(json!({"ev": "error", "text": e})),
    }
    // plugins that crash while they are put away have already answered
    sys::leave(0)
}

struct Cfg { path: PathBuf, uid: String, name: String, state: PathBuf, keep: bool, sr: f64, offline: bool, parent: u32 }

/// `musico --plugin <memory>`: the first line of input says which plugin, the next ones what to do.
pub fn run(mem: &str) -> i32 {
    sys::quiet_errors();
    let (tx, rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; if let Ok(v) = serde_json::from_str(&l) && tx.send(v).is_err() { break; } });
    let (Ok(shm), Ok(c)) = (Shm::open(mem), rx.recv()) else { return 2 };
    let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
    let cfg = Cfg { path: s("path").into(), uid: s("uid"), name: s("name"), state: s("state").into(), keep: c["keep"] != false, sr: c["sr"].as_f64().unwrap_or(48000.0), offline: c["offline"] == true, parent: c["parent"].as_u64().unwrap_or(0) as u32 };
    match serve(&cfg, Arc::new(shm), &rx) { Ok(()) => sys::leave(0), Err(e) => { say(json!({"ev": "error", "text": e})); sys::leave(1) } }
}

fn load(cfg: &Cfg) -> Result<Plugin, String> {
    sys::preload(&cfg.path)?;
    let mut host = Vst3Host::builder().sample_rate(cfg.sr).block_size(BLOCK).with_process_isolation(false).build().map_err(|e| e.to_string())?;
    let mut uid = cfg.uid.clone();
    if uid.is_empty() && !cfg.name.is_empty() && let Ok(f) = vst3_host::discovery::list_plugin_classes(&cfg.path) {
        uid = f.classes.iter().find(|c| c.name == cfg.name && c.category == "Audio Module Class").map(|c| c.class_id.clone()).unwrap_or_default();
    }
    if uid.is_empty() { host.load_plugin(&cfg.path) } else { host.load_plugin_class(&cfg.path, &uid) }.map_err(|e| format!("The plugin did not start: {e}"))
}

struct Kept { file: PathBuf, tmp: PathBuf, last: Vec<u8>, keep: bool }
impl Kept {
    /// Writes the plugin's settings when they changed.
    fn save(&mut self, link: &ControlLink) -> Result<bool, String> {
        if !self.keep { return Ok(false); }
        link.save_vstpreset(&self.tmp).map_err(|e| e.to_string())?;
        let d = std::fs::read(&self.tmp);
        let _ = std::fs::remove_file(&self.tmp);
        let v = State::from_preset(&d.map_err(|e| e.to_string())?).ok_or("The plugin's settings could not be read.")?.to_file();
        if v == self.last { return Ok(false); }
        if let Some(d) = self.file.parent() { let _ = std::fs::create_dir_all(d); }
        std::fs::write(&self.tmp, &v).and_then(|()| std::fs::rename(&self.tmp, &self.file)).map_err(|e| e.to_string())?;
        self.last = v;
        Ok(true)
    }
}

fn serve(cfg: &Cfg, shm: Arc<Shm>, rx: &mpsc::Receiver<Value>) -> Result<(), String> {
    let mut p = load(cfg)?;
    let mut kept = Kept { file: cfg.state.clone(), tmp: cfg.state.with_extension(format!("{}.tmp", std::process::id())), last: vec![], keep: cfg.keep };
    if let Ok(d) = std::fs::read(&cfg.state) {
        let raw = State::from_file(&d).map_or_else(|| d.clone(), |s| s.to_host());
        match p.load_state(&raw) { Ok(()) => kept.last = d, Err(e) => say(json!({"ev": "note", "text": format!("Its saved settings could not be loaded: {e}")})) }
    }
    if cfg.offline { let _ = p.set_process_mode(ProcessMode::Offline); }
    p.start_processing().map_err(|e| format!("The plugin did not start: {e}"))?;
    let bufs = p.create_bus_audio_buffers(BLOCK).map_err(|e| e.to_string())?;
    if bufs.outputs.first().is_none_or(|b| b.channels.is_empty()) { return Err("This plugin makes no sound (it has no audio output).".into()); }
    shm.head().late.store(p.latency_samples(), Relaxed);
    let link = p.control_link().ok_or("The plugin can't be controlled.")?;
    let (name, has_editor) = (p.info().name.clone(), link.has_editor());
    let plug = Arc::new(Mutex::new(p));
    let bufs = Arc::new(Mutex::new(bufs));
    let quit = Arc::new(AtomicBool::new(false));
    let flush = Arc::new(AtomicBool::new(false));
    let sound = { let (shm, plug, bufs, quit, flush) = (shm.clone(), plug.clone(), bufs.clone(), quit.clone(), flush.clone()); std::thread::spawn(move || blocks(&shm, &plug, &bufs, &quit, &flush)) };
    say(json!({"ev": "ready", "name": name, "editor": has_editor}));

    // a new setting reaches the part that makes the sound, and is saved, only with the next block
    let settle = || { flush.store(true, Release); let t = Instant::now(); while flush.load(Acquire) && t.elapsed() < Duration::from_millis(300) { std::thread::sleep(Duration::from_millis(1)); } };

    let mut win: Option<PluginWindow> = None;
    let (mut look, mut serviced) = (Instant::now(), Instant::now());
    let mut every = Duration::from_secs(2);
    let mut changed = false;
    'main: loop {
        sys::pump(Duration::from_millis(if win.is_some() { 8 } else { 25 }));
        loop {
            let c = match rx.try_recv() { Ok(c) => c, Err(mpsc::TryRecvError::Empty) => break, Err(_) => break 'main };
            match c["do"].as_str().unwrap_or("") {
                "open" => if win.is_none() {
                    let mut w = PluginWindow::with_link(plug.clone(), Some((link.clone(), name.clone())));
                    match w.open() { Ok(()) => { win = Some(w); shm.head().awake.store(1, Relaxed); sys::front(cfg.parent, true); say(json!({"ev": "window", "open": true})); } Err(e) => say(json!({"ev": "note", "text": format!("Its window did not open: {e}")})) }
                } else { sys::front(cfg.parent, true); },
                "close" => if let Some(mut w) = win.take() { w.close(); settle(); closed(&shm, &mut kept, &link); },
                "save" => { settle(); let e = kept.save(&link).err(); say(json!({"ev": "saved", "text": e})); }
                "rate" => if let Some(sr) = c["sr"].as_f64() {
                    let mut p = hold(&plug);
                    let r = p.stop_processing().and_then(|()| p.reconfigure(sr, BLOCK)).and_then(|()| p.start_processing()).and_then(|()| p.create_bus_audio_buffers(BLOCK));
                    match r { Ok(b) => *hold(&bufs) = b, Err(e) => return Err(format!("The plugin can't work at {sr} Hz: {e}")) }
                },
                "set" => if let (Some(id), Some(v)) = (c["id"].as_u64(), c["v"].as_f64()) { let _ = hold(&plug).set_parameter(id as u32, v); changed = true; params(&plug); },
                "params" => params(&plug),
                _ => {}
            }
        }
        link.service();
        link.service_run_loop();
        if serviced.elapsed() > Duration::from_millis(100) {
            serviced = Instant::now();
            // only when the sound thread is not in there
            if let Ok(mut p) = plug.try_lock() { let _ = p.service_host_requests(); let _ = p.take_host_notifications(); let _ = p.take_output_midi(); let _ = p.take_parameter_edits(); let n = p.latency_samples(); if shm.head().late.swap(n, Relaxed) != n { say(json!({"ev": "late"})); } }
            if win.is_some() { sys::front(cfg.parent, false); }
        }
        if let Some(w) = &mut win {
            let _ = w.service_platform_events();
            if w.closed_by_user() { w.close(); win = None; settle(); closed(&shm, &mut kept, &link); }
        }
        if (win.is_some() || changed) && look.elapsed() > every {
            settle();
            let t = Instant::now();
            if kept.save(&link) == Ok(true) { say(json!({"ev": "state"})); }
            changed = false;
            // a plugin with a lot to save is asked less often
            every = Duration::from_secs(2).max(t.elapsed() * 50);
            look = Instant::now();
        }
    }
    if let Some(mut w) = win.take() { w.close(); }
    settle();
    let _ = kept.save(&link);
    quit.store(true, Relaxed);
    let _ = sound.join();
    Ok(())
}
fn closed(shm: &Shm, kept: &mut Kept, link: &ControlLink) {
    shm.head().awake.store(0, Relaxed);
    if kept.save(link) == Ok(true) { say(json!({"ev": "state"})); }
    say(json!({"ev": "window", "open": false}));
}
const HIDDEN: u32 = 1 << 4;
/// The plugin's own knobs, for plugins that have no window.
fn params(plug: &Mutex<Plugin>) {
    let p = hold(plug);
    let v: Vec<Value> = p.get_parameters().unwrap_or_default().iter().filter(|x| !x.is_read_only && x.flags & HIDDEN == 0 && !x.name.is_empty() && !(x.name.starts_with("MIDI ") && x.name.contains("CC "))).take(200).map(|x| {
        let now = p.get_parameter(x.id).unwrap_or(x.value);
        json!([x.id, x.name, now, x.default, format!("{} {}", p.format_parameter(x.id, now).unwrap_or_default(), x.unit).trim(), x.step_count])
    }).collect();
    drop(p);
    say(json!({"ev": "params", "list": v}));
}

/// The sound thread: waits for a block, plays it, says so.
fn blocks(shm: &Shm, plug: &Mutex<Plugin>, bufs: &Mutex<BusAudioBuffers>, quit: &AtomicBool, flush: &AtomicBool) {
    sys::fast_thread();
    let _quick = QuickMath::on();
    let mut seen = shm.head().done.load(Acquire);
    while !quit.load(Relaxed) {
        if !shm.wait(Bell::Request, seen, Duration::from_millis(20)) {
            // nobody plays: a silent block of its own, so that settings still arrive
            if flush.load(Acquire) {
                let (mut p, mut a) = (hold(plug), hold(bufs));
                for c in a.inputs.iter_mut().flat_map(|b| &mut b.channels) { c.fill(0.0); }
                let _ = p.process_bus_audio(&mut a);
                flush.store(false, Release);
            }
            continue;
        }
        let asked = flush.load(Acquire);
        let req = shm.head().req.load(Acquire);
        // SAFETY: `req` moved on and `done` has not followed: it is this side's turn.
        let b = unsafe { shm.body() };
        let ok = {
            let mut p = hold(plug);
            let mut a = hold(bufs);
            for n in &b.notes[..(b.n as usize).min(NOTES)] {
                let (note, velocity) = (n.pitch.min(127) as u8, (n.vel * 127.0).round().clamp(0.0, 127.0) as u8);
                let e = if n.on != 0 { MidiEvent::NoteOn { channel: MidiChannel::Ch1, note, velocity: velocity.max(1) } } else { MidiEvent::NoteOff { channel: MidiChannel::Ch1, note, velocity: 0 } };
                let _ = p.send_midi_event_at(e, (n.at as usize).min(BLOCK - 1) as i32);
            }
            if b.bpm > 0.0 { let _ = p.set_tempo(b.bpm); let _ = p.set_transport_position(TransportPosition { samples: (b.beat * 60.0 / b.bpm * a.sample_rate) as i64, quarter_notes: b.beat }); }
            let _ = p.set_playing(b.playing != 0);
            for (k, bus) in a.inputs.iter_mut().enumerate() {
                let n = bus.channels.len();
                for (i, c) in bus.channels.iter_mut().enumerate() {
                    if k > 0 || b.has_in == 0 || i > 1 { c.fill(0.0); }
                    else if n == 1 { for j in 0..BLOCK { c[j] = (b.input[0][j] + b.input[1][j]) * 0.5; } }
                    else { c[..BLOCK].copy_from_slice(&b.input[i]); }
                }
            }
            let r = p.process_bus_audio(&mut a);
            let o = &a.outputs[0].channels;
            for i in 0..2 { for (x, y) in b.output[i].iter_mut().zip(&o[i.min(o.len() - 1)]) { *x = if y.is_finite() { y.clamp(-16.0, 16.0) } else { 0.0 }; } }
            r.is_ok()
        };
        shm.head().ok.store(u32::from(ok), Relaxed);
        shm.ring(Bell::Done, req);
        if asked { flush.store(false, Release); }
        seen = req;
    }
}

#[cfg(windows)]
mod sys {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::Diagnostics::Debug::*;
    use windows_sys::Win32::System::LibraryLoader::*;
    use windows_sys::Win32::System::Ole::OleInitialize;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::HiDpi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub fn quiet_errors() {
        // SAFETY: process-wide settings, made before anything else runs.
        unsafe {
            SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            OleInitialize(std::ptr::null());
        }
    }
    /// Ends at once, without running the plugin's own goodbye code, which is where many crash.
    pub fn leave(code: i32) -> i32 {
        // SAFETY: ends this process; everything that matters is written.
        unsafe { TerminateProcess(GetCurrentProcess(), code as u32); }
        code
    }
    pub fn fast_thread() {
        // SAFETY: raises the priority of this thread only.
        unsafe { let mut i = 0; let n: Vec<u16> = "Pro Audio\0".encode_utf16().collect(); if AvSetMmThreadCharacteristicsW(n.as_ptr(), &mut i).is_null() { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL); } }
    }
    pub fn pump(t: Duration) {
        // SAFETY: the usual message loop of the thread that made the windows.
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, t.as_millis() as u32, QS_ALLINPUT);
            let mut m: MSG = std::mem::zeroed();
            for _ in 0..200 { if PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) == 0 { break; } TranslateMessage(&m); DispatchMessageW(&m); }
        }
    }
    /// Loads the program inside the plugin with its own folder searched first, and says in plain words why it can't be.
    pub fn preload(path: &Path) -> Result<(), String> {
        let bin = vst3_host::discovery::get_vst3_binary_path(path).map_err(|e| e.to_string())?;
        let w: Vec<u16> = bin.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: loads the library the person installed; it stays loaded until the process ends.
        if !unsafe { LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) }.is_null() { return Ok(()); }
        // SAFETY: reads this thread's last error.
        let why = match unsafe { GetLastError() } {
            2 | 3 => "its program file is missing. Install the plugin again".into(),
            5 => "Windows blocked it. Your antivirus may have moved it away, or its folder needs permission".into(),
            126 => "a file it needs is missing, usually the Microsoft Visual C++ Redistributable (x64). Install it from Microsoft, then try again".into(),
            127 => "it needs a newer Windows file. Update Windows and the Microsoft Visual C++ Redistributable".into(),
            193 | 216 => "it is not a 64-bit Windows plugin".into(),
            1114 => "its own start failed".into(),
            1455 => "Windows ran out of memory".into(),
            n => format!("Windows error {n}"),
        };
        Err(format!("Windows could not load the plugin: {why}."))
    }
    unsafe extern "system" fn ours(h: HWND, out: LPARAM) -> i32 {
        let mut n = [0u16; 32];
        // SAFETY: called by EnumThreadWindows below with a pointer to an HWND that is alive for the whole call.
        unsafe {
            let k = GetClassNameW(h, n.as_mut_ptr(), 32) as usize;
            if String::from_utf16_lossy(&n[..k]) == "VST3PluginWindow" { *(out as *mut HWND) = h; return 0; }
        }
        1
    }
    /// Keeps the plugin's window above Musi-Co's, but not above other programs. It is not made a child of Musi-Co's
    /// window: that would tie the two together, and a plugin that hangs would hang Musi-Co.
    pub fn front(parent: u32, show: bool) {
        // SAFETY: plain window calls on this thread's own window.
        unsafe {
            let mut h: HWND = std::ptr::null_mut();
            EnumThreadWindows(GetCurrentThreadId(), Some(ours), &raw mut h as LPARAM);
            if h.is_null() { return; }
            if show { ShowWindow(h, SW_SHOWNORMAL); SetForegroundWindow(h); }
            let f = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(f, &mut pid);
            let mine = show || pid == parent || pid == GetCurrentProcessId();
            let top = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            const STILL: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            if mine && !top { SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, STILL); }
            if !mine && top { SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, STILL); if !f.is_null() { SetWindowPos(h, f, 0, 0, 0, 0, STILL); } }
        }
    }
}
#[cfg(not(windows))]
mod sys {
    use super::*;
    pub fn quiet_errors() {}
    pub fn leave(code: i32) -> i32 {
        // SAFETY: ends this process without the plugin's goodbye code; everything that matters is written.
        unsafe { libc::_exit(code) }
    }
    pub fn fast_thread() {}
    pub fn pump(t: Duration) { std::thread::sleep(t); }
    pub fn preload(_: &Path) -> Result<(), String> { Ok(()) }
    pub fn front(_: u32, _: bool) {}
}

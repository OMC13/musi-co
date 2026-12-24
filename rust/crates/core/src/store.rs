//! Songs on disk: the project folder, the working copy, .musico files, undo, and the small settings file.
use crate::model::{FORMAT, Song, uid};
use crate::sample::{Roots, file_of};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const WORK: &str = "project.work.json";
const UNDO: usize = 200;

/// Where things are kept. `own` is this version's folder; `old` is the installed Python version's, which is only read.
#[derive(Clone, Debug)]
pub struct Dirs { pub own: PathBuf, pub old: PathBuf }
impl Dirs {
    pub fn find() -> Dirs {
        if let Some(h) = std::env::var_os("MUSICO_HOME") { let h = PathBuf::from(h); return Dirs { old: h.join("old"), own: h }; }
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).unwrap_or_else(|| ".".into());
        Dirs { own: base.join("Musi-Co Rust"), old: base.join("Musi-Co") }
    }
    pub fn projects(&self) -> PathBuf { self.own.join("projects") }
    pub fn roots(&self, song: &Path) -> Roots { Roots { song: song.to_path_buf(), data: vec![self.own.clone(), self.old.clone()] } }
}

pub fn write_safely(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let go = || { let mut f = fs::File::create(&tmp)?; f.write_all(data)?; f.sync_all()?; drop(f); fs::rename(&tmp, path) };
    go().map_err(|e: std::io::Error| format!("{}: {e}", path.display()))
}
fn slug(n: &str) -> String {
    let s: String = n.chars().filter(|c| c.is_alphanumeric() || " _-".contains(*c)).take(60).collect::<String>().trim().replace(' ', "_");
    if s.is_empty() { "untitled".into() } else { s }
}
fn parse(raw: &[u8]) -> Result<Song, String> {
    let v: Value = serde_json::from_slice(raw).map_err(|e| format!("This song is damaged ({e})."))?;
    if v.get("format").and_then(Value::as_u64) != Some(u64::from(FORMAT)) { return Err("This song was made with a version of Musi-Co that can't be read here.".into()); }
    let mut s: Song = serde_json::from_value(v).map_err(|e| format!("This song is damaged ({e})."))?;
    s.normalize();
    Ok(s)
}

#[derive(Clone, Debug)]
pub struct Listed { pub folder: PathBuf, pub name: String, pub bpm: f64, pub channels: usize, pub modified: SystemTime, pub old: bool }

/// Songs of this version and of the installed one, newest first.
pub fn list(dirs: &Dirs) -> Vec<Listed> {
    let mut out = vec![];
    for (dir, old) in [(dirs.projects(), false), (dirs.old.join("projects"), true)] {
        for f in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = f.path().join("project.json");
            let (Ok(raw), Ok(m)) = (fs::read(&p), fs::metadata(&p)) else { continue };
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else { continue };
            if v["format"].as_u64() != Some(u64::from(FORMAT)) { continue; }
            out.push(Listed { folder: f.path(), name: v["name"].as_str().unwrap_or("Untitled").into(), bpm: v["bpm"].as_f64().unwrap_or(0.0), channels: v["channels"].as_array().map_or(0, Vec::len), modified: m.modified().unwrap_or(SystemTime::UNIX_EPOCH), old });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

/// The open song. Changes go to a working copy on disk; project.json changes only when you save.
pub struct Doc { pub folder: PathBuf, song: Arc<Song>, undo: Vec<Arc<Song>>, redo: Vec<Arc<Song>>, pub rev: u64, saved: u64, worked: u64, pub recovery: bool, gesture: bool }

impl Doc {
    fn with(folder: PathBuf, song: Song) -> Result<Doc, String> {
        for s in ["media", "states", "exports"] { fs::create_dir_all(folder.join(s)).map_err(|e| format!("{}: {e}", folder.display()))?; }
        Ok(Doc { folder, song: Arc::new(song), undo: vec![], redo: vec![], rev: 1, saved: 1, worked: 1, recovery: false, gesture: false })
    }
    pub fn create(dirs: &Dirs, mut song: Song) -> Result<Doc, String> {
        let id = format!("{}_{}", slug(&song.name), uid());
        song.id = id.clone();
        let mut d = Doc::with(dirs.projects().join(id), song)?;
        d.save()?;
        Ok(d)
    }
    pub fn open(folder: &Path) -> Result<Doc, String> {
        let p = folder.join("project.json");
        let song = parse(&fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?)?;
        let mut d = Doc::with(folder.into(), song)?;
        d.recovery = folder.join(WORK).exists();
        Ok(d)
    }
    /// Copies a song of the installed Musi-Co into this version's folder and opens the copy. The original is not touched.
    pub fn import_old(dirs: &Dirs, folder: &Path) -> Result<Doc, String> {
        let song = parse(&fs::read(folder.join("project.json")).map_err(|e| e.to_string())?)?;
        let d = Doc::create(dirs, song)?;
        for s in ["media", "states"] { copy_dir(&folder.join(s), &d.folder.join(s)).map_err(|e| e.to_string())?; }
        Ok(d)
    }

    pub fn song(&self) -> &Arc<Song> { &self.song }
    pub fn dirty(&self) -> bool { self.rev != self.saved }

    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Song) -> R) -> R {
        if !self.gesture { self.remember(); }
        self.rev += 1;
        f(Arc::make_mut(&mut self.song))
    }
    /// A change the person did not make and does not undo.
    pub fn note(&mut self, f: impl FnOnce(&mut Song)) { self.rev += 1; f(Arc::make_mut(&mut self.song)); }
    /// Everything until `end` is one step to undo: dragging a knob, painting notes.
    pub fn begin(&mut self) { if !self.gesture { self.remember(); self.gesture = true; } }
    pub fn end(&mut self) { self.gesture = false; }
    pub fn in_gesture(&self) -> bool { self.gesture }
    fn remember(&mut self) { self.undo.push(self.song.clone()); if self.undo.len() > UNDO { self.undo.remove(0); } self.redo.clear(); }
    pub fn undo(&mut self) -> bool { self.gesture = false; let Some(s) = self.undo.pop() else { return false }; self.redo.push(std::mem::replace(&mut self.song, s)); self.rev += 1; true }
    pub fn redo(&mut self) -> bool { self.gesture = false; let Some(s) = self.redo.pop() else { return false }; self.undo.push(std::mem::replace(&mut self.song, s)); self.rev += 1; true }

    pub fn save(&mut self) -> Result<(), String> {
        Arc::make_mut(&mut self.song).version += 1;
        write_safely(&self.folder.join("project.json"), &serde_json::to_vec(&*self.song).map_err(|e| e.to_string())?)?;
        let _ = fs::remove_file(self.folder.join(WORK));
        (self.saved, self.worked, self.recovery) = (self.rev, self.rev, false);
        Ok(())
    }
    /// Keeps unsaved changes safe from a crash. Call it now and then; it writes only when something changed.
    pub fn keep(&mut self) -> Result<(), String> {
        if self.worked == self.rev || self.gesture || self.recovery { return Ok(()); }
        write_safely(&self.folder.join(WORK), &serde_json::to_vec(&*self.song).map_err(|e| e.to_string())?)?;
        self.worked = self.rev;
        Ok(())
    }
    pub fn recover(&mut self) -> Result<(), String> {
        let s = parse(&fs::read(self.folder.join(WORK)).map_err(|e| e.to_string())?)?;
        self.edit(|d| *d = s);
        self.recovery = false;
        Ok(())
    }
    pub fn discard(&mut self) { let _ = fs::remove_file(self.folder.join(WORK)); self.recovery = false; }

    /// Copies a sound into the song and returns the name to use for it.
    pub fn import_media(&self, file: &Path) -> Result<String, String> {
        let name: String = file.file_name().unwrap_or_default().to_string_lossy().chars().map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let name = format!("{}_{name}", uid());
        fs::copy(file, self.folder.join("media").join(&name)).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(format!("media:{name}"))
    }

    /// One file that holds the whole song, the same .musico the earlier versions read.
    pub fn export_file(&self, dest: &Path, dirs: &Dirs) -> Result<(), String> {
        let roots = dirs.roots(&self.folder);
        let mut extra: HashMap<PathBuf, String> = HashMap::new();
        let mut v = serde_json::to_value(&*self.song).map_err(|e| e.to_string())?;
        walk(&mut v, &mut |s| {
            if s.starts_with("media:") { return None; }
            let f = file_of(s, &roots).filter(|f| f.is_file())?;
            let base = f.file_name()?.to_string_lossy().into_owned();
            Some(format!("media:{}", extra.entry(f).or_insert_with(|| format!("ext_{}_{base}", uid()))))
        });
        let e = |e: &dyn std::fmt::Display| format!("{}: {e}", dest.display());
        let tmp = dest.with_extension("musico.tmp");
        let mut z = zip::ZipWriter::new(fs::File::create(&tmp).map_err(|x| e(&x))?);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |name: String, data: &[u8]| -> Result<(), String> { z.start_file(name, opt).map_err(|x| e(&x))?; z.write_all(data).map_err(|x| e(&x)) };
        put("musico.json".into(), json!({"app": "Musi-Co", "file_version": 1, "app_version": crate::VERSION, "name": self.song.name}).to_string().as_bytes())?;
        put("project.json".into(), &serde_json::to_vec(&v).map_err(|x| e(&x))?)?;
        for sub in ["media", "states"] {
            for f in fs::read_dir(self.folder.join(sub)).into_iter().flatten().flatten().filter(|f| f.path().is_file()) { put(format!("{sub}/{}", f.file_name().to_string_lossy()), &fs::read(f.path()).map_err(|x| e(&x))?)?; }
        }
        for (f, name) in &extra { put(format!("media/{name}"), &fs::read(f).map_err(|x| e(&x))?)?; }
        z.finish().map_err(|x| e(&x))?;
        fs::rename(&tmp, dest).map_err(|x| e(&x))
    }
    pub fn import_file(dirs: &Dirs, src: &Path) -> Result<Doc, String> {
        let bad = |e: &dyn std::fmt::Display| format!("This isn't a Musi-Co song file, or it is damaged ({e}).");
        let mut z = zip::ZipArchive::new(fs::File::open(src).map_err(|e| bad(&e))?).map_err(|e| bad(&e))?;
        let mut raw = vec![];
        z.by_name("project.json").map_err(|e| bad(&e))?.read_to_end(&mut raw).map_err(|e| bad(&e))?;
        let d = Doc::create(dirs, parse(&raw)?)?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| bad(&e))?;
            let name = f.name().map_err(|e| bad(&e))?.replace('\\', "/");
            // only the parts a song may hold, and never a path that leads out of its folder
            let Some((sub @ ("media" | "states"), rest)) = name.split_once('/') else { continue };
            if rest.is_empty() || rest.contains([':', '/']) || rest == ".." || f.is_dir() { continue; }
            let mut out = fs::File::create(d.folder.join(sub).join(rest)).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut out).map_err(|e| bad(&e))?;
        }
        Ok(d)
    }
}

fn walk(v: &mut Value, f: &mut impl FnMut(&str) -> Option<String>) {
    match v {
        Value::String(s) => if let Some(n) = f(s) { *s = n; },
        Value::Array(a) => a.iter_mut().for_each(|x| walk(x, f)),
        Value::Object(o) => o.values_mut().for_each(|x| walk(x, f)),
        _ => {}
    }
}
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() { return Ok(()); }
    fs::create_dir_all(to)?;
    for f in fs::read_dir(from)? { let f = f?; let t = to.join(f.file_name()); if f.path().is_dir() { copy_dir(&f.path(), &t)?; } else { fs::copy(f.path(), t)?; } }
    Ok(())
}

pub struct Settings { path: PathBuf, pub v: Map<String, Value> }
impl Settings {
    pub fn load(dirs: &Dirs) -> Settings {
        let path = dirs.own.join("settings.json");
        let _ = fs::create_dir_all(&dirs.own);
        let v = fs::read(&path).ok().and_then(|r| serde_json::from_slice(&r).ok()).unwrap_or_default();
        Settings { path, v }
    }
    pub fn get(&self, k: &str) -> &str { self.v.get(k).and_then(Value::as_str).unwrap_or("") }
    pub fn num(&self, k: &str) -> Option<f64> { self.v.get(k).and_then(Value::as_f64) }
    pub fn flag(&self, k: &str) -> bool { self.v.get(k).and_then(Value::as_bool).unwrap_or(false) }
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        let v = v.into();
        if self.v.get(k) == Some(&v) { return; }
        self.v.insert(k.into(), v);
        if let Ok(b) = serde_json::to_vec_pretty(&self.v) { let _ = write_safely(&self.path, &b); }
    }
}

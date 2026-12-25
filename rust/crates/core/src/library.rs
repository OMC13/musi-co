//! Every song in one place, with its name, a cover picture, or an icon and a colour. The look is kept beside the
//! song (library.json and cover.<ext>, as in the installed Musi-Co), so changing it never touches the song itself.
use crate::model::FORMAT;
use crate::store::{Dirs, WORK, write_safely};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const META: &str = "library.json";
const COVERS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
const MAX_COVER: u64 = 12 * 1024 * 1024;
pub const ICONS: [&str; 16] = ["note", "notes", "mic", "drum", "keys", "wave", "headphones", "guitar", "vinyl", "bolt", "fire", "star", "heart", "moon", "sun", "rocket"];
pub const COLOURS: [&str; 10] = ["#FF5A3C", "#2FD3B5", "#E8B04B", "#8C9BFF", "#C98BFF", "#5BC0F8", "#F27BB0", "#9BD36A", "#F2994A", "#56CCF2"];

#[derive(Clone, Debug, PartialEq)]
pub struct Listed { pub folder: PathBuf, pub name: String, pub bpm: f64, pub channels: usize, pub modified: SystemTime, pub created: f64, pub unsaved: bool, pub old: bool, pub colour: String, pub icon: String, pub cover: Option<(PathBuf, SystemTime)> }

fn is_colour(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }
fn meta(folder: &Path) -> Value { fs::read(folder.join(META)).ok().and_then(|r| serde_json::from_slice(&r).ok()).filter(Value::is_object).unwrap_or_else(|| json!({})) }
fn covers(folder: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_stem().is_some_and(|s| s == "cover") && p.extension().and_then(|x| x.to_str()).is_some_and(|x| COVERS.contains(&x.to_lowercase().as_str()))).collect();
    v.sort();
    v
}

/// Songs of this version and of the installed one, the last changed first.
pub fn list(dirs: &Dirs) -> Vec<Listed> {
    let mut out = vec![];
    for (dir, old) in [(dirs.projects(), false), (dirs.old.join("projects"), true)] {
        for f in fs::read_dir(dir).into_iter().flatten().flatten() {
            let folder = f.path();
            let p = folder.join("project.json");
            let (Ok(raw), Ok(m)) = (fs::read(&p), fs::metadata(&p)) else { continue };
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else { continue };
            if v["format"].as_u64() != Some(u64::from(FORMAT)) { continue; }
            let when = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
            let (saved, work, look) = (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), when(&folder.join(WORK)), meta(&folder));
            let secs = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
            let sum: usize = v["id"].as_str().unwrap_or("").chars().map(|c| c as usize).sum();
            out.push(Listed {
                name: v["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Untitled").into(), bpm: v["bpm"].as_f64().unwrap_or(0.0), channels: v["channels"].as_array().map_or(0, Vec::len),
                modified: work.map_or(saved, |w| w.max(saved)), created: v["created"].as_f64().unwrap_or_else(|| secs(m.created().unwrap_or(saved))), unsaved: work.is_some(), old,
                colour: look["color"].as_str().filter(|c| is_colour(c)).unwrap_or(COLOURS[sum % COLOURS.len()]).into(), icon: look["icon"].as_str().filter(|i| ICONS.contains(i)).unwrap_or("note").into(),
                cover: covers(&folder).into_iter().next().map(|p| { let t = when(&p).unwrap_or(saved); (p, t) }), folder,
            });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn set_look(folder: &Path, colour: Option<&str>, icon: Option<&str>) -> Result<(), String> {
    let mut m = meta(folder);
    if let Some(c) = colour { if !is_colour(c) { return Err("A colour looks like #FF5A3C.".into()); } m["color"] = json!(c.to_uppercase()); }
    if let Some(i) = icon { if !ICONS.contains(&i) { return Err(format!("There is no icon called {i}.")); } m["icon"] = json!(i); }
    write_safely(&folder.join(META), &serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?)
}

/// A copied song keeps its look.
pub(crate) fn copy_look(from: &Path, to: &Path) { for f in covers(from).into_iter().take(1).chain([from.join(META)]) { if let Some(n) = f.file_name() { let _ = fs::copy(&f, to.join(n)); } } }

/// Copies a picture in as the cover, in place of the one before.
pub fn set_cover(folder: &Path, picture: &Path) -> Result<(), String> {
    let ext = picture.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    if !COVERS.contains(&ext.as_str()) { return Err("A cover can be a PNG, JPG, WebP or GIF picture.".into()); }
    let e = |e: std::io::Error| format!("{}: {e}", picture.display());
    if fs::metadata(picture).map_err(e)?.len() > MAX_COVER { return Err("That picture is too big for a cover (12 MB at most).".into()); }
    let b = fs::read(picture).map_err(e)?;
    let known = b.starts_with(b"\x89PNG\r\n\x1a\n") || b.starts_with(b"\xff\xd8\xff") || b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"));
    if !known { return Err("That file isn't a picture Musi-Co can show.".into()); }
    remove_cover(folder)?;
    write_safely(&folder.join(format!("cover.{}", if ext == "jpeg" { "jpg" } else { &ext })), &b)
}
pub fn remove_cover(folder: &Path) -> Result<(), String> {
    for p in covers(folder) { fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?; }
    Ok(())
}

/// Renames a song that is not open: what is saved, and changes that are not saved yet.
pub fn rename(folder: &Path, name: &str) -> Result<(), String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    if name.is_empty() { return Err("A song needs a name.".into()); }
    for f in ["project.json", WORK] {
        let p = folder.join(f);
        if !p.is_file() { continue; }
        let mut v: Value = fs::read(&p).map_err(|e| e.to_string()).and_then(|r| serde_json::from_slice(&r).map_err(|e| e.to_string()))?;
        v["name"] = json!(name);
        write_safely(&p, &serde_json::to_vec(&v).map_err(|e| e.to_string())?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Song;
    use crate::store::Doc;

    #[test]
    fn looks_covers_and_names() {
        let own = std::env::temp_dir().join(format!("musico-library-{}", std::process::id()));
        let dirs = Dirs { own: own.clone(), old: own.join("old") };
        let d = Doc::create(&dirs, Song::starter("First", 90.0)).unwrap();
        let one = || list(&dirs).remove(0);
        assert_eq!((one().icon.as_str(), one().cover.is_none(), one().unsaved), ("note", true, false));
        set_look(&d.folder, Some("#ff00aa"), Some("moon")).unwrap();
        assert_eq!((one().colour.as_str(), one().icon.as_str()), ("#FF00AA", "moon"));
        assert!(set_look(&d.folder, Some("red"), None).is_err() && set_look(&d.folder, None, Some("x")).is_err());
        let pic = own.join("a.png");
        fs::write(&pic, b"not a picture").unwrap();
        assert!(set_cover(&d.folder, &pic).is_err());
        fs::write(&pic, b"\x89PNG\r\n\x1a\n....").unwrap();
        set_cover(&d.folder, &pic).unwrap();
        assert!(one().cover.is_some());
        remove_cover(&d.folder).unwrap();
        assert!(one().cover.is_none());
        rename(&d.folder, "  Second   one ").unwrap();
        assert_eq!(one().name, "Second one");
        assert!(rename(&d.folder, "  ").is_err());
        fs::remove_dir_all(own).unwrap();
    }
}

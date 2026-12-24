//! Updates from GitHub releases. A new version is one file: it is downloaded next to the program, checked, and put in
//! its place when Musi-Co closes. The old file is kept until the new one has started.
use crate::app::App;
use crate::look::*;
use crate::net;
use eframe::egui::*;
use musico_core::VERSION;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

const LIST: &str = "https://api.github.com/repos/omarchereef/musi-co/releases?per_page=30";
const ASSET: &str = "Musi-Co-Rust-x64.exe";
/// Set when the new version is whole and checked, and when Musi-Co should open again after closing.
static READY: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub struct New { version: String, notes: String, page: String, url: String, size: u64, sha: String }
#[derive(Default)]
enum Is { #[default] Unknown, Looking, Latest, Out(New), Coming(New, f32), Ready(New), Failed(String) }
enum Msg { Found(Result<Option<New>, String>), Part(f32), Here(Result<(), String>) }
#[derive(Default)]
pub struct Update { is: Is, asked: bool, started: bool, rx: Option<mpsc::Receiver<Msg>> }

/// Numbers, then what comes after a dash: 0.8.0-alpha.2 < 0.8.0-alpha.10 < 0.8.0-beta.1 < 0.8.0.
fn order(v: &str) -> (Vec<u64>, bool, Vec<(u64, String)>) {
    let v = v.trim_start_matches(['v', 'V']).split('+').next().unwrap_or("");
    let (n, pre) = v.split_once('-').map_or((v, None), |(a, b)| (a, Some(b)));
    let mut n: Vec<u64> = n.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    n.resize(3, 0);
    (n, pre.is_none(), pre.into_iter().flat_map(|p| p.split('.')).map(|x| x.parse().map_or((u64::MAX, x.to_string()), |k| (k, String::new()))).collect())
}
/// The newest release that has this program and is newer than `now`. Test versions are offered only to test versions.
fn pick(list: &Value, now: &str) -> Option<New> {
    list.as_array()?.iter().filter(|r| r["draft"] != true && (now.contains('-') || r["prerelease"] != true)).filter_map(|r| {
        let a = r["assets"].as_array()?.iter().find(|a| a["name"] == ASSET)?;
        let sha = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
        let page = r["html_url"].as_str().filter(|u| u.starts_with("https://github.com/"))?;
        Some(New { version: r["tag_name"].as_str()?.trim_start_matches(['v', 'V']).into(), notes: r["body"].as_str().unwrap_or("").chars().take(3000).collect(), page: page.into(), url: a["browser_download_url"].as_str()?.into(), size: a["size"].as_u64()?, sha })
    }).filter(|n| order(&n.version) > order(now)).max_by_key(|n| order(&n.version))
}
fn beside(exe: &Path, end: &str) -> PathBuf { let mut n = exe.as_os_str().to_owned(); n.push(end); n.into() }
fn whole(f: &Path, sha: &str) -> bool { std::fs::read(f).is_ok_and(|b| Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect::<String>() == sha) }
/// Puts the checked file in the program's place. Windows lets a running program be renamed, but not replaced.
fn swap(exe: &Path) -> std::io::Result<()> {
    let old = beside(exe, &format!(".old-{}", std::process::id()));
    std::fs::rename(exe, &old)?;
    std::fs::rename(beside(exe, ".new"), exe).inspect_err(|_| { let _ = std::fs::rename(&old, exe); })
}
/// Removes what earlier updates left; a file that is still running stays until next time.
fn tidy(exe: &Path) {
    let (Some(dir), Some(name)) = (exe.parent(), exe.file_name()) else { return };
    let start = format!("{}.old-", name.to_string_lossy());
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() { if f.file_name().to_string_lossy().starts_with(&start) { let _ = std::fs::remove_file(f.path()); } }
}
/// After the window has closed and the sound card is free.
pub fn finish() {
    let Ok(exe) = std::env::current_exe() else { return };
    if READY.load(Ordering::Relaxed) && let Err(e) = swap(&exe) { eprintln!("the update could not be put in place: {e}"); }
    if AGAIN.load(Ordering::Relaxed) { let _ = std::process::Command::new(&exe).spawn(); }
}

impl App {
    fn update_job(&mut self, f: impl FnOnce(&dyn Fn(Msg)) + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let ctx = self.ctx.clone();
        self.update.rx = Some(rx);
        std::thread::spawn(move || f(&|m| { let _ = tx.send(m); ctx.request_repaint(); }));
    }
    /// Asks GitHub for a newer version. `asked`: the user wants to hear the answer, whatever it is.
    pub fn look_for_update(&mut self, asked: bool) {
        if matches!(self.update.is, Is::Looking | Is::Coming(..) | Is::Ready(_)) { return; }
        (self.update.is, self.update.asked) = (Is::Looking, asked);
        self.update_job(|tell| tell(Msg::Found(net::json(LIST, "").map(|v| pick(&v, VERSION)))));
    }
    fn get_update(&mut self, n: New) {
        let Ok(exe) = std::env::current_exe() else { return };
        self.update.is = Is::Coming(n.clone(), 0.0);
        self.update_job(move |tell| {
            let at = beside(&exe, ".new");
            let mut last = 0;
            let r = if whole(&at, &n.sha) { Ok(()) } else {
                net::file(&n.url, &at, |a, _| { if a * 100 / n.size.max(1) != last { last = a * 100 / n.size.max(1); tell(Msg::Part(last as f32 / 100.0)); } })
                    .and_then(|()| if whole(&at, &n.sha) { Ok(()) } else { let _ = std::fs::remove_file(&at); Err("The download is not the file that was released. Nothing was changed.".into()) })
            };
            tell(Msg::Here(r));
        });
    }
    pub fn update_frame(&mut self) {
        if !std::mem::replace(&mut self.update.started, true) && self.shot.is_none() {
            if let Ok(e) = std::env::current_exe() { tidy(&e); }
            if !self.set.flag("no_update_check") { self.look_for_update(false); }
        }
        while let Some(m) = self.update.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            let is = std::mem::take(&mut self.update.is);
            self.update.is = match (m, is) {
                (Msg::Found(Ok(Some(n))), _) => { self.say(format!("Musi-Co {} is out. Update it from the HELP menu.", n.version)); Is::Out(n) }
                (Msg::Found(Ok(None)), _) => Is::Latest,
                (Msg::Found(Err(e)), _) => if self.update.asked { Is::Failed(e) } else { Is::Unknown },
                (Msg::Part(x), Is::Coming(n, _)) => Is::Coming(n, x),
                (Msg::Here(Ok(())), Is::Coming(n, _)) => { READY.store(true, Ordering::Relaxed); self.say(format!("Musi-Co {} is ready. It opens the next time Musi-Co starts.", n.version)); Is::Ready(n) }
                (Msg::Here(Err(e)), _) => { self.fail(e.clone()); Is::Failed(e) }
                (_, is) => is,
            };
        }
    }
    /// The version that waits for the user, for the HELP menu.
    pub fn update_waits(&self) -> Option<&str> { match &self.update.is { Is::Out(n) | Is::Ready(n) => Some(&n.version), _ => None } }
    /// The part of the settings window about updates.
    pub fn update_ui(&mut self, ui: &mut Ui) {
        let t = th();
        let small = |s: String, c: Color32| RichText::new(s).size(12.0).color(c);
        let (mut look, mut get, mut again) = (false, None, false);
        ui.label(small(format!("This is Musi-Co {VERSION}."), t.muted));
        match &self.update.is {
            Is::Looking => { ui.label(small("Looking for a newer version…".into(), t.pulse)); }
            Is::Out(n) => {
                ui.label(RichText::new(format!("Musi-Co {} is out", n.version)).font(bold(13.0)).color(t.accent2));
                if !n.notes.trim().is_empty() { ui.label(small(n.notes.trim().into(), t.text)); }
                ui.horizontal(|ui| {
                    if ui.button(format!("Download it ({:.0} MB)", n.size as f64 / 1e6)).clicked() { get = Some(n.clone()); }
                    ui.hyperlink_to("What is new", &n.page);
                });
            }
            Is::Coming(n, x) => { ui.add(ProgressBar::new(*x).desired_width(ui.available_width() - 14.0).text(format!("Musi-Co {}: {:.0}%", n.version, x * 100.0))); }
            Is::Ready(n) => { ui.label(small(format!("Musi-Co {} is downloaded and checked. It takes its place when you close Musi-Co.", n.version), t.pulse)); again = ui.button("Restart now").clicked(); }
            is => {
                if let Is::Latest = is { ui.label(small("You have the newest version.".into(), t.pulse)); }
                if let Is::Failed(e) = is { ui.label(small(e.clone(), t.amber)); }
                look = ui.button("Look for a newer version").clicked();
            }
        }
        let mut auto = !self.set.flag("no_update_check");
        if ui.checkbox(&mut auto, "Look for a newer version each time Musi-Co starts").changed() { self.set.set("no_update_check", !auto); }
        if look { self.look_for_update(true); }
        if let Some(n) = get { self.get_update(n); }
        if again { self.leave(|a| { AGAIN.store(true, Ordering::Relaxed); a.quitting = true; a.ctx.send_viewport_cmd(ViewportCommand::Close); }); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_newest_fitting_release_is_offered() {
        let r = |tag: &str, pre: bool, asset: &str, digest: Value| json!({"tag_name": tag, "prerelease": pre, "draft": false, "html_url": "https://github.com/x", "body": "n", "assets": [{"name": asset, "size": 5, "digest": digest, "browser_download_url": "https://github.com/f"}]});
        let ok = || json!("sha256:AB");
        let l = json!([r("v0.9.9", false, "Musi-Co.exe", ok()), r("v0.8.0-alpha.2", true, ASSET, ok()), r("v0.8.0-alpha.10", true, ASSET, ok()), r("v0.8.1-alpha.1", true, ASSET, Value::Null)]);
        let n = pick(&l, "0.8.0-alpha.1").unwrap();
        assert_eq!((n.version.as_str(), n.sha.as_str()), ("0.8.0-alpha.10", "ab"));
        assert!(pick(&l, "0.8.0-alpha.10").is_none() && pick(&l, "0.7.0").is_none() && pick(&l, "0.8.0").is_none());
        assert!(order("0.8.0-beta.1") > order("0.8.0-alpha.10") && order("v0.8.0") > order("0.8.0-beta.1") && order("0.8.1") > order("0.8.0"));
    }
    /// The program that runs is replaced, as it is on Windows: this test starts a copy of itself and swaps it.
    #[test]
    fn a_running_program_is_replaced() {
        if std::env::var_os("MUSICO_SLEEP").is_some() { std::thread::sleep(std::time::Duration::from_secs(20)); return; }
        let dir = std::env::temp_dir().join(format!("musico-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("Musi-Co.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let mut runs = std::process::Command::new(&exe).args(["--exact", "update::tests::a_running_program_is_replaced"]).env("MUSICO_SLEEP", "1").stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(swap(&exe).is_err() && exe.is_file(), "with nothing to put in place, the old one stays");
        std::fs::write(beside(&exe, ".new"), b"new").unwrap();
        assert!(whole(&beside(&exe, ".new"), "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437"));
        swap(&exe).unwrap();
        assert!(runs.try_wait().unwrap().is_none(), "the old one still runs");
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        runs.kill().unwrap(); runs.wait().unwrap();
        tidy(&exe);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

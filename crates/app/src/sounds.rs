//! The sound library: recorded instruments, Freesound, and free plugins, each a click away.
use crate::app::App;
use crate::look::*;
use crate::net;
use crate::widgets::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::model::NewChannel;
use musico_core::real::{self, Inst};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Instant;

#[derive(Deserialize)]
pub struct Plugin { key: String, name: String, kind: String, license: String, about: String, repo: Option<String>, page: String, patterns: Vec<String> }
fn plugins() -> &'static [Plugin] { static P: OnceLock<Vec<Plugin>> = OnceLock::new(); P.get_or_init(|| serde_json::from_str(include_str!("../data/plugins.json")).expect("plugins.json")) }

/// A sound that Freesound found.
#[derive(Clone)]
struct Found { id: u64, name: String, by: String, license: String, secs: f64, url: String }
enum Msg {
    /// The library changed on disk; a line for the user, or what went wrong.
    Real(Result<(), String>),
    Search(Result<(Vec<Found>, bool), String>, bool),
    Heard(Result<String, String>),
    Added(Result<(String, String), String>),
    Plugin(String, Result<Got, String>),
}
enum Got { Installed(Vec<String>), Page(String), Installer(PathBuf) }

pub struct Sounds {
    tab: usize, have: HashMap<&'static str, usize>, looked: Option<Instant>, jobs: Arc<Mutex<HashMap<String, f32>>>, tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>,
    q: String, key: String, by: bool, page: u32, more: bool, busy: bool, found: Option<Vec<Found>>, trouble: String, hearing: Option<u64>, installed: HashSet<String>,
}
impl Sounds {
    pub fn new() -> Sounds {
        let (tx, rx) = mpsc::channel();
        Sounds { tab: 0, have: HashMap::new(), looked: None, jobs: Default::default(), tx, rx, q: String::new(), key: String::new(), by: false, page: 1, more: false, busy: false, found: None, trouble: String::new(), hearing: None, installed: HashSet::new() }
    }
    fn job(&self, k: &str) -> Option<f32> { self.jobs.lock().unwrap_or_else(|p| p.into_inner()).get(k).copied() }
}
/// Matches the simple patterns of plugins.json: pieces in order, joined by ".*", the last one at the end.
fn fits(pat: &str, name: &str) -> bool {
    let name = name.to_lowercase().replace("darwin", "");
    let (pat, end) = pat.strip_suffix('$').map_or((pat, false), |p| (p, true));
    let parts: Vec<String> = pat.split(".*").map(|p| p.replace('\\', "")).collect();
    let mut at = 0;
    for (i, p) in parts.iter().enumerate() {
        if end && i + 1 == parts.len() { return name.len() >= at + p.len() && name.ends_with(p.as_str()); }
        match name[at..].find(p.as_str()) { Some(k) => at += k + p.len(), None => return false }
    }
    true
}
fn other_computer(n: &str) -> bool { let n = n.to_lowercase(); ["arm64", "aarch64", "win32", "x86-32", "i686", "32bit", "linux", "macos"].iter().any(|x| n.contains(x)) }

/// Puts the plugins of a zip into a folder. A path that would leave the folder is refused by `enclosed_name`.
pub fn unpack(zip: &Path, to: &Path) -> Result<Vec<String>, String> {
    let e = |e: std::io::Error| e.to_string();
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).map_err(e)?).map_err(|e| e.to_string())?;
    let new = to.join(".new");
    let _ = std::fs::remove_dir_all(&new);
    let mut names: Vec<String> = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(p) = f.enclosed_name() else { continue };
        let parts: Vec<_> = p.components().collect();
        let Some(k) = parts.iter().position(|c| Path::new(c).extension().is_some_and(|x| x.eq_ignore_ascii_case("vst3"))) else { continue };
        let n = parts[k].as_os_str().to_string_lossy().into_owned();
        if n.starts_with("._") || f.is_dir() { continue; }
        let at = new.join(parts[k..].iter().collect::<PathBuf>());
        if let Some(d) = at.parent() { std::fs::create_dir_all(d).map_err(e)?; }
        std::io::copy(&mut f, &mut std::fs::File::create(&at).map_err(e)?).map_err(e)?;
        if !names.contains(&n) { names.push(n); }
    }
    for n in &names {
        let at = to.join(n);
        let gone = if at.is_dir() { std::fs::remove_dir_all(&at) } else if at.exists() { std::fs::remove_file(&at) } else { Ok(()) };
        gone.and_then(|()| std::fs::rename(new.join(n), &at)).map_err(|e| format!("{n} could not be put in its place. Close it in your songs and try again. ({e})"))?;
    }
    let _ = std::fs::remove_dir_all(&new);
    Ok(names)
}
fn install(p: &Plugin, dir: &Path, on: impl Fn(f32)) -> Result<Got, String> {
    let Some(repo) = &p.repo else { return Ok(Got::Page(p.page.clone())) };
    let v = net::json(&format!("https://api.github.com/repos/{repo}/releases/latest"), "")?;
    let files: Vec<(&str, &str)> = v["assets"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str()?, a["browser_download_url"].as_str()?))).filter(|a| !other_computer(a.0)).collect();
    let Some((name, url)) = p.patterns.iter().find_map(|pat| files.iter().find(|a| fits(pat, a.0))) else { return Ok(Got::Page(v["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or(&p.page).into())) };
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || "-_. ".contains(c) { c } else { '_' }).collect();
    let at = std::env::temp_dir().join("Musi-Co downloads").join(&name);
    net::file(url, &at, |a, b| on(if b > 0 { a as f32 / b as f32 } else { 0.0 }))?;
    if !name.to_lowercase().ends_with(".zip") { return Ok(Got::Installer(at)); }
    let got = unpack(&at, dir);
    let _ = std::fs::remove_file(&at);
    let got = got?;
    Ok(if got.is_empty() { Got::Page(p.page.clone()) } else { Got::Installed(got) })
}

impl App {
    pub fn open_sounds(&mut self) { self.sounds.looked = None; if self.sounds.key.is_empty() { self.sounds.key = self.set.get("freesound_key").into(); } self.wins.open(&self.ctx.clone(), Win::Sounds); }
    /// Where the plugins that Musi-Co fetches are kept.
    pub fn plugin_dir(&self) -> PathBuf { self.dirs.own.join("plugins") }
    pub fn scan_plugins(&self) { let mut d = crate::app::folders(&self.set); d.push(self.plugin_dir()); self.vst.rescan(d, true); }
    fn work(&self, key: String, f: impl FnOnce(&dyn Fn(f32)) -> Msg + Send + 'static) {
        let (tx, jobs, ctx) = (self.sounds.tx.clone(), self.sounds.jobs.clone(), self.ctx.clone());
        jobs.lock().unwrap_or_else(|p| p.into_inner()).insert(key.clone(), 0.0);
        std::thread::spawn(move || {
            let on = |x: f32| { if let Some(j) = jobs.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&key) { *j = x; } ctx.request_repaint(); };
            let m = f(&on);
            jobs.lock().unwrap_or_else(|p| p.into_inner()).remove(&key);
            let _ = tx.send(m);
            ctx.request_repaint();
        });
    }
    /// Each frame: what the downloads brought.
    pub fn sounds_frame(&mut self) {
        while let Ok(m) = self.sounds.rx.try_recv() {
            match m {
                Msg::Real(r) => { self.sounds.looked = None; if let Err(e) = r { self.fail(e); } self.bank.retry(); }
                Msg::Search(r, add) => {
                    self.sounds.busy = false;
                    match r {
                        Ok((v, more)) => { self.sounds.more = more; self.sounds.trouble.clear(); if add { self.sounds.found.get_or_insert_default().extend(v); } else { self.sounds.found = Some(v); } }
                        Err(e) => { if !add { self.sounds.found = None; } self.sounds.trouble = e; }
                    }
                }
                Msg::Heard(r) => { self.sounds.hearing = None; match r { Ok(s) => self.preview(&s), Err(e) => self.fail(e) } }
                Msg::Added(r) => match r {
                    Ok((src, name)) => { self.ch = self.edit(|d| d.add_channel(&name, NewChannel::Sampler(&src))); self.wins.open(&self.ctx.clone(), Win::Rack); self.browser_look(); self.say(format!("“{name}” is in the channel rack")); }
                    Err(e) => self.fail(e),
                },
                Msg::Plugin(k, r) => {
                    let name = plugins().iter().find(|p| p.key == k).map_or("", |p| &p.name);
                    match r {
                        Ok(Got::Installed(v)) => { self.sounds.installed.insert(k); self.say(format!("{name} is installed ({} plugin{})", v.len(), if v.len() == 1 { "" } else { "s" })); self.scan_plugins(); }
                        Ok(Got::Page(u)) => { self.ctx.open_url(OpenUrl::new_tab(u)); self.say(format!("{name} is downloaded from its own page. Install it, then press “Look again”.")); }
                        Ok(Got::Installer(p)) => {
                            // through Windows' shell, which asks for permission when the installer needs it
                            let go = if cfg!(windows) { std::process::Command::new("explorer.exe").arg(&p).spawn().map(|_| ()) } else { Err(std::io::Error::other("this installer is for Windows")) };
                            match go { Ok(()) => self.say(format!("The installer of {name} is open. When it is done, press “Look again”.")), Err(e) => self.fail(format!("{}: {e}", p.display())) }
                        }
                        Err(e) => self.fail(format!("{name}: {e}")),
                    }
                }
            }
        }
    }
    fn fetch_real(&mut self, i: &'static Inst) {
        let roots = self.bank.roots();
        self.work(format!("real {}", i.id), move |on| {
            let Some(own) = roots.data.first() else { return Msg::Real(Ok(())) };
            let mut bad = None;
            for k in 0..i.zones.len() {
                if musico_core::sample::file_of(&i.sound(k), &roots).is_none() && let Err(e) = net::file(&i.url(k), &own.join(i.file(k)), |_, _| {}) { bad = Some(format!("{}: {e}", i.label)); break; }
                on((k + 1) as f32 / i.zones.len() as f32);
            }
            Msg::Real(bad.map_or(Ok(()), Err))
        });
    }
    fn look_sounds(&mut self) {
        if self.sounds.looked.is_some_and(|t| t.elapsed().as_millis() < 1500) { return; }
        self.sounds.looked = Some(Instant::now());
        let roots = self.bank.roots();
        self.sounds.have = real::list().iter().map(|i| (i.id.as_str(), (0..i.zones.len()).filter(|k| roots.data.iter().any(|d| d.join(i.file(*k)).is_file())).count())).collect();
    }

    pub fn sounds_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let b = body.shrink2(vec2(14.0, 10.0));
        for (i, n) in ["Recorded instruments", "Freesound", "Free plugins"].into_iter().enumerate() {
            if btn(ui, Rect::from_min_size(b.min + vec2(158.0 * i as f32, 0.0), vec2(152.0, 28.0)), ("tab", i), n, self.sounds.tab == i).clicked() { self.sounds.tab = i; }
        }
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(b.min + vec2(0.0, 38.0), b.max)));
        let note = |ui: &mut Ui, s: &str| { ui.label(RichText::new(s).size(12.0).color(t.muted)); };
        match self.sounds.tab {
            0 => {
                self.look_sounds();
                ScrollArea::vertical().id_salt("real").auto_shrink(false).show(&mut c, |ui| {
                    note(ui, "Real instruments, recorded note by note and free to use in any song. Each is downloaded once, the first time it plays, and then works without the internet.");
                    let mut fam = "";
                    let w = ui.available_width() - 12.0;
                    let cols = ((w + 8.0) / 300.0).floor().max(1.0) as usize;
                    let cw = (w + 8.0) / cols as f32 - 8.0;
                    let all = real::list();
                    let mut k = 0;
                    while k < all.len() {
                        if all[k].family != fam { fam = &all[k].family; ui.add_space(8.0); ui.label(RichText::new(fam).font(bold(13.0))); }
                        let n = all[k..].iter().take(cols).take_while(|i| i.family == fam).count();
                        let (r, _) = ui.allocate_exact_size(vec2(w, 50.0), Sense::hover());
                        for j in 0..n { self.real_card(ui, Rect::from_min_size(r.min + vec2((cw + 8.0) * j as f32, 0.0), vec2(cw, 50.0)), &all[k + j]); }
                        k += n;
                    }
                    ui.add_space(10.0);
                    note(ui, &real::credits().join("\n"));
                });
            }
            1 => self.freesound_ui(&mut c),
            _ => {
                let busy = self.vst.scan.lock().unwrap_or_else(|p| p.into_inner()).running;
                c.horizontal(|ui| {
                    note(ui, "Free VST3 plugins from their makers.");
                    if ui.add_enabled(!busy, Button::new(if busy { "Looking…" } else { "Look again" })).on_hover_text("After installing a plugin yourself").clicked() { self.scan_plugins(); }
                });
                ScrollArea::vertical().id_salt("plug").auto_shrink(false).show(&mut c, |ui| self.free_list(ui));
            }
        }
    }
    /// The free plugins, each with its button.
    pub fn free_list(&mut self, ui: &mut Ui) {
        let t = th();
        for p in plugins() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 48.0), Sense::hover());
            ui.painter().rect_filled(r, 7, t.panel);
            ui.painter().rect_stroke(r, 7, Stroke::new(1.0, t.line), StrokeKind::Inside);
            put(ui.painter(), r.min + vec2(12.0, 16.0), Align2::LEFT_CENTER, &p.name, bold(13.0), t.text);
            put_in(ui.painter(), Rect::from_min_size(r.min + vec2(12.0, 25.0), vec2(r.width() - 130.0, 17.0)), Align::Min, &format!("{} · {} · {}", p.kind, p.license, p.about), ui_font(11.5), t.muted);
            let q = Rect::from_min_size(pos2(r.right() - 100.0, r.top() + 11.0), vec2(90.0, 26.0));
            let job = self.sounds.job(&format!("plugin {}", p.key));
            if let Some(x) = job { bar(ui.painter(), q, x); }
            else if self.sounds.installed.contains(&p.key) { put(ui.painter(), q.center(), Align2::CENTER_CENTER, "Installed", ui_font(12.0), t.pulse); }
            else if btn(ui, q, ("get", &p.key), if p.repo.is_some() { "Install" } else { "Its page" }, false).clicked() {
                let dir = self.plugin_dir();
                self.work(format!("plugin {}", p.key), move |on| Msg::Plugin(p.key.clone(), install(p, &dir, on)));
            }
        }
    }
    fn real_card(&mut self, ui: &mut Ui, r: Rect, i: &'static Inst) {
        let t = th();
        let (have, all) = (self.sounds.have.get(i.id.as_str()).copied().unwrap_or(0), i.zones.len());
        let p = ui.painter();
        p.rect_filled(r, 7, t.panel);
        p.rect_stroke(r, 7, Stroke::new(1.0, t.line), StrokeKind::Inside);
        let c = hex(i.color());
        let g = Rect::from_min_size(r.min + vec2(8.0, 9.0), Vec2::splat(32.0));
        p.rect_filled(g, 7, alpha(c, 0.18));
        icon(p, g.center(), 19.0, &i.glyph, c);
        put_in(p, Rect::from_min_size(r.min + vec2(48.0, 7.0), vec2(r.width() - 158.0, 18.0)), Align::Min, &i.label, bold(12.5), t.text);
        let job = self.sounds.job(&format!("real {}", i.id));
        put_in(p, Rect::from_min_size(r.min + vec2(48.0, 26.0), vec2(r.width() - 158.0, 16.0)), Align::Min, &if have == all { "Ready, on this computer".into() } else if have > 0 { format!("{have} of {all} sounds here") } else { format!("{all} sounds") }, ui_font(11.0), if have == all { t.pulse } else { t.muted });
        let q = Rect::from_min_size(pos2(r.right() - 102.0, r.top() + 12.0), vec2(54.0, 26.0));
        if btn(ui, q, ("add", &i.id), "Add", false).on_hover_text("A new channel in the rack").clicked() { self.add_inst("real", &i.label); }
        let q = Rect::from_min_size(pos2(r.right() - 42.0, r.top() + 12.0), vec2(32.0, 26.0));
        if let Some(x) = job { bar(ui.painter(), q, x); }
        else if have < all { if icon_btn(ui, q, ("dl", &i.id), "down", false, "Download it now").clicked() { self.fetch_real(i); } }
        else {
            let own = self.dirs.own.join("sounds/real").join(&i.id);
            if own.is_dir() && icon_btn(ui, q, ("rm", &i.id), "trash", false, "Free its space. It downloads again when it is used.").clicked() {
                if let Err(e) = std::fs::remove_dir_all(&own) { self.fail(e.to_string()); }
                self.sounds.looked = None;
            }
        }
    }
    /// On an instrument's own window: whose recording it is, and how far its download is. Returns what is left of the space.
    pub fn real_line(&mut self, ui: &mut Ui, r: Rect, id: &str) -> Rect {
        let t = th();
        let Some(i) = real::find(id) else {
            put_in(ui.painter(), Rect::from_min_size(r.min, vec2(r.width(), 22.0)), Align::Min, "Choose an instrument from the list above.", ui_font(12.0), t.amber);
            return Rect::from_min_max(r.min + vec2(0.0, 28.0), r.max);
        };
        let n = i.zones.len();
        let (ready, bad) = (0..n).fold((0, None), |(a, b), k| if self.bank.get(&i.sound(k)).is_some() { (a + 1, b) } else { (a, b.or_else(|| self.bank.error(&i.sound(k)))) });
        let (s, c) = match &bad { _ if ready == n => (format!("Ready, on this computer · {}", i.credit()), t.muted), Some(e) => (format!("{} of {n} sounds could not be had: {e}", n - ready), t.amber), None => (format!("Downloading its sounds: {ready} of {n}"), t.pulse) };
        put_in(ui.painter(), Rect::from_min_size(r.min, vec2(r.width() - 90.0, 24.0)), Align::Min, &s, ui_font(12.0), c);
        if bad.is_some() && btn(ui, Rect::from_min_size(pos2(r.right() - 84.0, r.top()), vec2(80.0, 24.0)), "again", "Try again", false).clicked() { self.bank.retry(); }
        Rect::from_min_max(r.min + vec2(0.0, 30.0), r.max)
    }
    fn search(&mut self, more: bool) {
        let q = self.sounds.q.trim().to_string();
        if q.is_empty() || self.sounds.key.trim().is_empty() || self.sounds.busy { return; }
        self.sounds.busy = true;
        self.sounds.page = if more { self.sounds.page + 1 } else { 1 };
        let (key, by, page) = (self.sounds.key.trim().to_string(), self.sounds.by, self.sounds.page);
        self.work("search".into(), move |_| {
            let lic = if by { r#"license:("Creative Commons 0" OR "Attribution")"# } else { r#"license:"Creative Commons 0""# };
            let u = format!("https://freesound.org/apiv2/search/?query={}&filter={}&page={page}&page_size=30&fields=id,name,username,license,duration,previews", net::quote(&q), net::quote(lic));
            Msg::Search(net::json(&u, &format!("Token {key}")).map_err(|e| if e.contains("refused") { "Freesound did not accept this key.".into() } else { e }).map(|v| (v["results"].as_array().into_iter().flatten().filter_map(|r| {
                let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
                let url = r["previews"]["preview-hq-mp3"].as_str().filter(|u| u.starts_with("https://cdn.freesound.org/") || u.starts_with("https://freesound.org/"))?;
                Some(Found { id: r["id"].as_u64()?, name: s("name"), by: s("username"), license: s("license"), secs: r["duration"].as_f64().unwrap_or(0.0), url: url.into() })
            }).collect(), v["next"].is_string())), more)
        });
    }
    fn freesound_ui(&mut self, ui: &mut Ui) {
        let t = th();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Freesound key").color(t.muted));
            if ui.add(TextEdit::singleline(&mut self.sounds.key).password(true).desired_width(260.0)).lost_focus() { let k = self.sounds.key.trim().to_string(); self.set.set("freesound_key", k); }
            if ui.button("Get a free key").clicked() { ui.ctx().open_url(OpenUrl::new_tab("https://freesound.org/apiv2/apply/")); }
        });
        ui.horizontal(|ui| {
            let e = ui.add(TextEdit::singleline(&mut self.sounds.q).hint_text("mezwed, zokra, darbuka, oud, rain…").desired_width((ui.available_width() - 330.0).max(120.0)));
            let go = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let hit = ui.add_enabled(!self.sounds.busy, Button::new(if self.sounds.busy { "Searching…" } else { "Search" })).clicked();
            if hit || go { if self.sounds.key.trim().is_empty() { self.sounds.trouble = "Searching needs a free key from Freesound. Paste it above.".into(); } else { self.search(false); } }
            ui.checkbox(&mut self.sounds.by, "Also sounds that need credit");
        });
        if !self.sounds.trouble.is_empty() { ui.label(RichText::new(&self.sounds.trouble).color(t.amber)); }
        let list = self.sounds.found.clone().unwrap_or_default();
        if self.sounds.found.is_some() && list.is_empty() { ui.label(RichText::new("Nothing was found.").color(t.muted)); }
        ScrollArea::vertical().id_salt("fs").auto_shrink(false).show(ui, |ui| {
            for f in &list {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 42.0), Sense::hover());
                ui.painter().rect_filled(r, 7, t.panel);
                let free = f.license.contains("zero") || f.license.contains("Creative Commons 0");
                if icon_btn(ui, Rect::from_min_size(r.min + vec2(7.0, 7.0), vec2(30.0, 28.0)), ("hear", f.id), if self.sounds.hearing == Some(f.id) { "down" } else { "play" }, false, "Listen").clicked() && self.sounds.hearing.is_none() {
                    self.sounds.hearing = Some(f.id);
                    let f = f.clone();
                    self.work("hear".into(), move |_| Msg::Heard(preview(&f).map(|p| format!("user:{}", p.display()))));
                }
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(46.0, 4.0), vec2(r.width() - 160.0, 18.0)), Align::Min, &f.name, bold(12.5), t.text);
                put_in(ui.painter(), Rect::from_min_size(r.min + vec2(46.0, 22.0), vec2(r.width() - 160.0, 16.0)), Align::Min, &format!("{} · {:.1} s · {}", f.by, f.secs, if free { "free, no credit needed".into() } else { format!("free, credit {}", f.by) }), ui_font(11.0), t.muted);
                let q = Rect::from_min_size(pos2(r.right() - 98.0, r.top() + 8.0), vec2(90.0, 26.0));
                if self.sounds.job(&format!("add {}", f.id)).is_some() { bar(ui.painter(), q, 0.5); }
                else if btn(ui, q, ("fadd", f.id), "Add to rack", false).clicked() { let (f, dir) = (f.clone(), self.dirs.own.join("sounds/freesound")); self.work(format!("add {}", f.id), move |_| Msg::Added(keep(&f, &dir))); }
            }
            if self.sounds.more && !list.is_empty() && ui.add_enabled(!self.sounds.busy, Button::new("More")).clicked() { self.search(true); }
        });
    }
}
/// Listening keeps the sound in the temporary folder only.
fn preview(f: &Found) -> Result<PathBuf, String> {
    let p = std::env::temp_dir().join("Musi-Co downloads").join(format!("freesound-{}.mp3", f.id));
    if !p.is_file() { net::file(&f.url, &p, |_, _| {})?; }
    Ok(p)
}
/// Keeps a sound, with the name of whoever made it in CREDITS.txt.
fn keep(f: &Found, dir: &Path) -> Result<(String, String), String> {
    let e = |e: std::io::Error| e.to_string();
    let safe: String = f.name.chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).take(60).collect();
    let file = format!("{}_{}.mp3", f.id, safe.trim().trim_end_matches('.'));
    std::fs::create_dir_all(dir).map_err(e)?;
    if !dir.join(&file).is_file() {
        std::fs::copy(preview(f)?, dir.join(&file)).map_err(e)?;
        use std::io::Write;
        writeln!(std::fs::OpenOptions::new().create(true).append(true).open(dir.join("CREDITS.txt")).map_err(e)?, "{file}\t{} by {} · {} · https://freesound.org/s/{}/", f.name, f.by, f.license, f.id).map_err(e)?;
    }
    let name: String = f.name.rsplit_once('.').map_or(f.name.as_str(), |x| x.0).chars().take(24).collect();
    Ok((format!("sound:freesound/{file}"), name))
}
fn bar(p: &Painter, r: Rect, x: f32) {
    let t = th();
    let r = Rect::from_center_size(r.center(), vec2(r.width(), 6.0));
    p.rect_filled(r, 3, t.sink1);
    p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * x.clamp(0.0, 1.0)).max(6.0), 6.0)), 3, t.accent);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_right_file_is_chosen() {
        assert!(fits(r"win64.*pluginsonly.*\.zip$", "surge-xt-win64-1.3.4-pluginsonly.zip") && !fits(r"win64.*\.zip$", "surge-xt-win64-setup.exe") && !fits(r"win.*\.zip$", "Thing-Darwin.zip") && fits(r"\.zip$", "a.zip"));
        assert!(other_computer("x-Win32.zip") && other_computer("x-windows-arm64.zip") && !other_computer("x-win64.zip"));
        assert_eq!(plugins().len(), 27);
    }
    #[test]
    fn plugins_come_out_of_a_zip_and_stay_in_their_folder() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("musico-unpack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(dir.join("a.zip")).unwrap());
        for n in ["pack/A.vst3/Contents/x86_64-win/A.vst3", "pack/B.vst3", "../../evil.vst3", "readme.txt"] { z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(n.as_bytes()).unwrap(); }
        z.finish().unwrap();
        let to = dir.join("plugins");
        std::fs::create_dir_all(&to).unwrap();
        // twice: the second takes the place of the first
        for _ in 0..2 { assert_eq!(unpack(&dir.join("a.zip"), &to).unwrap(), ["A.vst3", "B.vst3"]); }
        assert!(to.join("A.vst3/Contents/x86_64-win/A.vst3").is_file() && to.join("B.vst3").is_file());
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 2);
        assert!(!dir.parent().unwrap().join("evil.vst3").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

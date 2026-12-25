//! AI agents in the open song. The agent starts this program with `--mcp`: that one speaks MCP over its input and output,
//! and passes each request to the open Musi-Co through a connection inside this computer, with a key only this user's files hold.
use crate::app::App;
use crate::look::*;
use crate::windows::Win;
use eframe::egui::*;
use musico_core::engine::Cmd;
use musico_core::ops;
use musico_core::store::Dirs;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LINE: u64 = 8 << 20;
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const ABOUT: &str = "Musi-Co is a music studio open on this computer, organised like FL Studio. Call get_song first to see what is there. Beats are quarter notes, steps are 1/16 notes, pitches are MIDI numbers (60 is middle C, which Musi-Co calls C5). Channels play patterns; patterns placed on the playlist make the song; channels feed mixer tracks, which hold effects. list_sounds shows the instruments, presets, effects and samples. The user sees and hears every change at once and can undo it.";
fn door(dirs: &Dirs) -> PathBuf { dirs.own.join("agents.json") }

// ---- the side the agent talks to ----
fn pass(dirs: &Dirs, who: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let shut = "Musi-Co is not open. Ask the user to start it, then try again.";
    let v: Value = std::fs::read(door(dirs)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(shut)?;
    let port = v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).ok_or(shut)?;
    let mut s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(3)).map_err(|_| shut)?;
    writeln!(s, "{}", json!({"key": v["key"], "who": who, "tool": tool, "args": args})).map_err(|_| shut)?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|_| "Musi-Co was closed.")?;
    let v: Value = serde_json::from_str(&line).map_err(|_| "Musi-Co was closed.")?;
    match v["error"].as_str() { Some(e) => Err(e.into()), None => Ok(v["ok"].clone()) }
}
fn answer(m: &Value, who: &mut String, call: &dyn Fn(&str, &str, &Value) -> Result<Value, String>) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null())?.clone(); // without one it is a notification: nothing to answer
    let ok = |v: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": v}));
    let no = |c: i32, s: &str| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": s}}));
    match m["method"].as_str() {
        Some("initialize") => {
            let i = &m["params"]["clientInfo"];
            *who = i["title"].as_str().or(i["name"].as_str()).unwrap_or("An agent").chars().take(40).collect();
            let v = m["params"]["protocolVersion"].as_str().filter(|v| VERSIONS.contains(v)).unwrap_or(VERSIONS[0]);
            ok(json!({"protocolVersion": v, "capabilities": {"tools": {}}, "serverInfo": {"name": "musico", "title": "Musi-Co", "version": musico_core::VERSION}, "instructions": ABOUT}))
        }
        Some("ping") => ok(json!({})),
        Some("tools/list") => ok(json!({"tools": ops::tools()})),
        Some("tools/call") => {
            let Some(t) = m["params"]["name"].as_str() else { return no(-32602, "name is missing") };
            let args = m["params"].get("arguments").filter(|a| a.is_object()).cloned().unwrap_or_else(|| json!({}));
            let r = call(who, t, &args);
            ok(json!({"content": [{"type": "text", "text": match &r { Ok(Value::String(s)) | Err(s) => s.clone(), Ok(v) => v.to_string() }}], "isError": r.is_err()}))
        }
        Some(_) => no(-32601, "Musi-Co does not know this method"),
        None => None,
    }
}
pub fn run(dirs: &Dirs) -> i32 {
    let (mut who, mut out) = ("An agent".to_string(), std::io::stdout());
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue; }
        let r = match serde_json::from_str::<Value>(&line) { Ok(m) => answer(&m, &mut who, &|w, t, a| pass(dirs, w, t, a)), Err(_) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "This is not JSON"}})) };
        if let Some(r) = r && (writeln!(out, "{r}").is_err() || out.flush().is_err()) { break; }
    }
    0
}

// ---- the side of the open window ----
pub type Reply = mpsc::Sender<Result<Value, String>>;
struct Ask { who: String, tool: String, args: Value, to: Reply }
pub struct Agents { rx: mpsc::Receiver<Ask>, file: PathBuf, port: u16, trouble: String, log: Vec<(Instant, String, String, bool)> }
impl Agents {
    /// An agent asked for something in the last minutes.
    pub fn busy(&self) -> bool { self.log.last().is_some_and(|x| x.0.elapsed().as_secs() < 300) }
    pub fn start(dirs: &Dirs, wake: impl Fn() + Clone + Send + 'static) -> Agents {
        let (tx, rx) = mpsc::channel();
        let mut a = Agents { rx, file: door(dirs), port: 0, trouble: String::new(), log: vec![] };
        let go = || -> std::io::Result<(TcpListener, u16)> { let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?; let p = l.local_addr()?.port(); Ok((l, p)) };
        match go() {
            Ok((l, p)) => {
                let key = format!("{}{}", secret(), secret());
                if let Err(e) = musico_core::store::write_safely(&a.file, json!({"port": p, "key": key}).to_string().as_bytes()) { a.trouble = e; return a; }
                a.port = p;
                std::thread::spawn(move || for s in l.incoming().map_while(Result::ok) { let (tx, wake, key) = (tx.clone(), wake.clone(), key.clone()); std::thread::spawn(move || serve(s, &key, &tx, &wake)); });
            }
            Err(e) => a.trouble = e.to_string(),
        }
        a
    }
    pub fn stop(&self) {
        // another Musi-Co may have opened since: its door stays
        let mine = std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| v["port"] == self.port);
        if mine { let _ = std::fs::remove_file(&self.file); }
    }
}
fn secret() -> String { let mut b = [0u8; 16]; getrandom::fill(&mut b).expect("random numbers"); b.iter().map(|b| format!("{b:02x}")).collect() }
fn serve(s: TcpStream, key: &str, tx: &mpsc::Sender<Ask>, wake: &impl Fn()) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = vec![];
    if BufReader::new((&s).take(LINE)).read_until(b'\n', &mut line).is_err() { return; }
    let Ok(v) = serde_json::from_slice::<Value>(&line) else { return };
    if v["key"].as_str() != Some(key) { return; }
    let (to, back) = mpsc::channel();
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    if tx.send(Ask { who: t("who"), tool: t("tool"), args: v["args"].clone(), to }).is_err() { return; }
    wake();
    let r = back.recv().unwrap_or_else(|_| Err("Musi-Co was closed.".into()));
    let _ = writeln!(&s, "{}", match r { Ok(v) => json!({"ok": v}), Err(e) => json!({"error": e}) });
}

impl App {
    /// What agents asked for. Also while the window is hidden.
    pub fn agents_frame(&mut self) {
        while let Ok(q) = self.agents.rx.try_recv() {
            let to = q.to.clone();
            let r = self.agent(&q.tool, &q.args, q.to);
            self.agents.log.push((Instant::now(), q.who, q.tool.replace('_', " "), !matches!(r, Some(Err(_)))));
            if self.agents.log.len() > 200 { self.agents.log.remove(0); }
            if let Some(r) = r { let _ = to.send(r); }
        }
    }
    /// None: the answer comes later, through `to`.
    fn agent(&mut self, tool: &str, a: &Value, to: Reply) -> Option<Result<Value, String>> {
        let bar = |d: f64| a["start_bar"].as_f64().filter(|b| b.is_finite()).map_or(d, |b| (b - 1.0).clamp(0.0, 5000.0));
        Some(match tool {
            "get_song" => Ok(ops::show(&self.song())),
            "list_sounds" => { let p: Vec<_> = [true, false].into_iter().flat_map(|i| self.plugins(i)).map(|f| (f.name, f.vendor, f.inst)).collect(); ops::sounds(a, &self.browser.packs(), &p) }
            "undo" => if self.doc.undo() { Ok(json!("undone")) } else { Err("There is nothing to undo.".into()) },
            "play" => {
                if a["on"].as_bool() == Some(false) { self.send(Cmd::Stop); return Some(Ok(json!("stopped"))); }
                self.sync();
                let at = bar(0.0) * self.song().sig;
                self.send(Cmd::Stop); self.send(Cmd::Play(at));
                Ok(json!("playing"))
            }
            "import_audio" => {
                let at = bar(0.0) * self.song().sig;
                a["file_path"].as_str().ok_or("file_path is missing".to_string()).and_then(|f| {
                    let f = Path::new(f);
                    let s = musico_core::sample::decode(f)?;
                    let src = self.doc.import_media(f)?;
                    let n = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    let id = self.edit(|d| { d.mode = "song".into(); d.add_audio(&src, &n, at, s.secs(), None, None) });
                    Ok(json!({"channel": id, "name": n, "seconds": s.secs()}))
                })
            }
            "export_song" => {
                let s = self.song();
                let mastered = a["master"].as_bool() == Some(true);
                let name: String = s.name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
                let dir = self.doc.folder.join("exports");
                if self.export.is_some() { return Some(Err("Another export is running.".into())); }
                if let Err(e) = std::fs::create_dir_all(&dir) { return Some(Err(e.to_string())); }
                self.export_to(dir.join(format!("{}{}.wav", if name.trim().is_empty() { "song" } else { name.trim() }, if mastered { " (master)" } else { "" })), Some(to), mastered.then(|| crate::assist::Finish { lufs: a["target_lufs"].as_f64().filter(|x| x.is_finite()).unwrap_or(-14.0).clamp(-24.0, -6.0), like: None }));
                return None;
            }
            "analyze_mix" => { self.analyze(Some(to)); return None; }
            "apply_mix_suggestions" => {
                if self.assist.report.is_none() { return Some(Err("Run analyze_mix first.".into())); }
                let ids: Option<Vec<String>> = a["suggestion_ids"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect());
                let done = self.follow_advice(ids.as_deref());
                if done.is_empty() { Err("There is no such suggestion. Run analyze_mix again.".into()) } else { Ok(json!({"applied": done})) }
            }
            _ => {
                // on a copy first: a request that fails changes nothing
                let mut d = (*self.song()).clone();
                let list: Vec<_> = [true, false].into_iter().flat_map(|i| self.plugins(i)).collect();
                let find = |n: &str, inst: bool| {
                    let l = n.to_lowercase();
                    let of = || list.iter().filter(|f| f.inst == inst);
                    of().find(|f| f.name.to_lowercase() == l).or_else(|| of().find(|f| f.name.to_lowercase().contains(&l))).map(|f| (f.path.to_string_lossy().into_owned(), f.name.clone())).ok_or_else(|| format!("No installed {} is called {n}. See list_sounds.", if inst { "instrument plugin" } else { "effect plugin" }))
                };
                let r = ops::apply(&mut d, tool, a, &find);
                if r.is_ok() && tool != "get_notes" { self.edit(|s| *s = d); }
                r
            }
        })
    }
    pub fn agents_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 14.0))));
        let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label("Claude, or any program that speaks MCP, can work in the song that is open here: write beats and melodies, choose sounds, arrange, mix and export. You see each change at once, and Ctrl+Z takes it back.");
            if !self.agents.trouble.is_empty() { ui.label(RichText::new(format!("Agents cannot connect: {}", self.agents.trouble)).color(t.amber)); }
            let mut copy = |ui: &mut Ui, title: &str, how: &str, s: String| {
                ui.add_space(4.0);
                ui.label(RichText::new(title).font(bold(13.5)));
                ui.label(RichText::new(how).size(12.0).color(t.muted));
                Frame::new().fill(t.sink1).corner_radius(6).inner_margin(9.0).show(ui, |ui| { ui.set_width(ui.available_width() - 14.0); ui.add(Label::new(RichText::new(&s).font(mono(11.0))).selectable(true).wrap()); });
                if ui.button("Copy").clicked() { ui.ctx().copy_text(s); self.toasts.push(("Copied".into(), false, Instant::now())); }
            };
            ui.push_id("desk", |ui| copy(ui, "Claude Desktop", "Settings, Developer, Edit Config: put this in the file, then start Claude again.", serde_json::to_string_pretty(&json!({"mcpServers": {"musico": {"command": exe, "args": ["--mcp"]}}})).unwrap_or_default()));
            ui.push_id("code", |ui| copy(ui, "Claude Code", "Run this once in a terminal.", format!("claude mcp add musico -- \"{exe}\" --mcp")));
            ui.add_space(4.0);
            ui.label(RichText::new("What agents did").font(bold(13.5)));
            if self.agents.log.is_empty() { ui.label(RichText::new("Nothing yet.").color(t.muted)); }
            for (at, who, what, ok) in self.agents.log.iter().rev().take(60) {
                let s = at.elapsed().as_secs();
                ui.label(RichText::new(format!("{who} · {what}{} · {}", if *ok { "" } else { " (refused)" }, if s < 60 { format!("{s} s ago") } else { format!("{} min ago", s / 60) })).size(12.0).color(if *ok { t.text } else { t.amber }));
            }
        });
    }
    pub fn open_agents(&mut self) { self.wins.open(&self.ctx.clone(), Win::Agents); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_speaks_mcp() {
        let mut who = String::new();
        let call = |_: &str, t: &str, _: &Value| if t == "get_song" { Ok(json!({"bpm": 90})) } else { Err("no".to_string()) };
        let mut ask = |v: Value| answer(&v, &mut who, &call);
        let r = ask(json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "clientInfo": {"name": "Claude"}}})).unwrap();
        assert_eq!((r["id"].as_i64(), r["result"]["protocolVersion"].as_str()), (Some(0), Some("2025-06-18")));
        assert_eq!(ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "1999"}})).unwrap()["result"]["protocolVersion"], VERSIONS[0]);
        assert!(ask(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        assert!(ask(json!({"jsonrpc": "2.0", "id": "a", "method": "tools/list"})).unwrap()["result"]["tools"].as_array().unwrap().len() > 15);
        let r = ask(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "get_song"}})).unwrap();
        assert_eq!((r["result"]["isError"].as_bool(), r["result"]["content"][0]["text"].as_str()), (Some(false), Some("{\"bpm\":90}")));
        assert_eq!(ask(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "x"}})).unwrap()["result"]["isError"], true);
        assert_eq!(ask(json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap()["error"]["code"], -32601);
    }
    #[test]
    fn the_door_opens_only_with_the_key() {
        let own = std::env::temp_dir().join(format!("musico-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&own).unwrap();
        let dirs = Dirs { old: own.join("old"), own: own.clone() };
        assert!(pass(&dirs, "t", "undo", &json!({})).unwrap_err().contains("not open"));
        let a = Agents::start(&dirs, || {});
        let d2 = dirs.clone();
        let h = std::thread::spawn(move || pass(&d2, "t", "undo", &json!({"x": 1})));
        let q = a.rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((q.who.as_str(), q.tool.as_str(), q.args["x"].as_i64()), ("t", "undo", Some(1)));
        q.to.send(Ok(json!("fine"))).unwrap();
        assert_eq!(h.join().unwrap().unwrap(), "fine");
        std::fs::write(door(&dirs), json!({"port": a.port, "key": "guess"}).to_string()).unwrap();
        assert!(pass(&dirs, "t", "undo", &json!({})).is_err() && a.rx.try_recv().is_err());
        a.stop();
        assert!(!door(&dirs).exists());
        std::fs::remove_dir_all(own).unwrap();
    }
}

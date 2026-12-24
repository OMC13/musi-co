//! Music and voices made by online services, with the user's own key. A key stays in this computer's settings and goes
//! only to its service. What the services give for free changes; the notes say what they listed in December 2026.
use crate::app::App;
use crate::look::*;
use crate::net::{Answer, quote, talk};
use base64::Engine;
use eframe::egui::*;
use serde_json::{Value, json};
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

type Models = &'static [(&'static str, &'static str)];
struct Service { id: &'static str, name: &'static str, music: Models, voice: Models, voices: &'static [&'static str], note: [&'static str; 2], free: &'static str, page: &'static str }
const SERVICES: [Service; 5] = [
    Service { id: "openrouter", name: "OpenRouter", page: "https://openrouter.ai/settings/keys", voice: &[], voices: &[], note: ["free model, no card", ""],
        music: &[("google/lyria-3-pro-preview:free", "Lyria 3 Pro (free)"), ("google/lyria-3-pro-preview", "Lyria 3 Pro (paid, about $0.08 a song)"), ("google/lyria-3-clip-preview", "Lyria 3 Clip, 30 s (paid)")],
        free: "Google's Lyria 3 Pro through OpenRouter's free model. A free account without a card works: 20 songs a minute and 50 a day. Free models can be busy, or be withdrawn." },
    Service { id: "deapi", name: "deAPI", page: "https://app.deapi.ai", note: ["", ""],
        music: &[("AceStep_1_5_XL_Turbo_INT8", "ACE-Step 1.5 XL Turbo"), ("AceStep_1_5_Turbo", "ACE-Step 1.5 Turbo"), ("AceStep_1_5_XL_Base_INT8", "ACE-Step 1.5 XL Base")],
        voice: &[("Kokoro", "Kokoro")], voices: &["af_sky", "af_bella", "am_adam", "bf_emma", "bm_george"],
        free: "ACE-Step 1.5 on their computers. $5 of free credit once you verify a card on deAPI's Billing page, then about $0.002 a song." },
    Service { id: "elevenlabs", name: "ElevenLabs", page: "https://elevenlabs.io/app/settings/api-keys", note: ["paid plan", ""],
        music: &[("music_v1", "Eleven Music")], voice: &[("eleven_multilingual_v2", "Multilingual v2"), ("eleven_flash_v2_5", "Flash v2.5")], voices: &["George", "Rachel", "Adam", "Aria", "Charlotte", "Daniel", "Lily", "Sarah"],
        free: "The free plan speaks about 10,000 characters a month. Music needs a paid plan." },
    Service { id: "gemini", name: "Google Gemini", page: "https://aistudio.google.com/apikey", music: &[], note: ["", ""],
        voice: &[("gemini-3.8-flash-tts", "Gemini 3.8 Flash"), ("gemini-3.1-flash-tts-preview", "Gemini 3.1 Flash")], voices: &["Kore", "Puck", "Charon", "Fenrir", "Aoede", "Leda", "Orus", "Zephyr"],
        free: "Speech is in Gemini's free tier, with daily limits." },
    Service { id: "flora", name: "FLORA", page: "https://app.flora.ai", note: ["paid per use", "paid per use"],
        music: &[("t2a-lyria-3-5-t2a", "Lyria 3.5 (about $0.11)"), ("t2a-stable-audio-3-t2a", "Stable Audio 3 (about $0.04)"), ("t2a-elevenlabs-music-v2-5-t2a", "ElevenLabs Music v2.5 (about $0.19)"), ("t2a-elevenlabs-music-t2a", "ElevenLabs Music v1 (about $0.36)")],
        voice: &[("t2a-elevenlabs-v4-turbo-t2a", "Eleven v4 Turbo (about $0.02)"), ("t2a-gemini-3-1-flash-tts", "Gemini 3.1 Flash (about $0.01)"), ("t2a-elevenlabs-v4-t2a", "Eleven v4 (about $0.05)"), ("t2a-elevenlabs-tts", "ElevenLabs Multilingual v2 (about $0.12)")],
        voices: &["Rachel", "Adam", "Aria", "Charlotte", "Daniel", "George", "Lily", "Sarah", "Zephyr", "Kore", "Puck", "Charon", "Aoede", "Fenrir"],
        free: "Paid from your FLORA balance: there is no free tier. The key is made in FLORA under Settings, API Keys. What you make is also kept there, in a project called Musi-Co." },
];
const LANGS: [(&str, &str); 7] = [("en", "English"), ("ar", "Arabic"), ("fr", "French"), ("es", "Spanish"), ("ja", "Japanese"), ("ko", "Korean"), ("zh", "Chinese")];
/// The names of voices, as ElevenLabs numbers them.
const ELEVEN: [(&str, &str); 8] = [("rachel", "21m00Tcm4TlvDq8ikWAM"), ("adam", "pNInz6obpgDQGcFmaJgB"), ("aria", "9BWtsMINqrJLrRacOk9x"), ("charlotte", "XB0fDUnXU5powFXDhCwa"), ("daniel", "onwK4e9ZLuTAKqWW03F9"), ("george", "JBFqnCBsd6RMkjVDRZzb"), ("lily", "pFZP5JQG7iQjIQuC4Bku"), ("sarah", "EXAVITQu4vr4xnSDxMaL")];
const LIMIT: Duration = Duration::from_secs(900);

#[derive(Clone, Default)]
struct Ask { voice: bool, model: String, about: String, lyrics: String, sung: bool, secs: f64, bpm: f64, key: String, lang: String, who: String, style: String }
enum Msg { Done(Result<(PathBuf, f64), String>), Flora(String) }
struct Job { rx: mpsc::Receiver<Msg>, now: Arc<Mutex<String>>, stop: Arc<AtomicBool>, since: Instant, folder: PathBuf, title: String }
pub struct Cloud { ask: Ask, at: [usize; 2], models: [usize; 2], key: String, job: Option<Job>, trouble: String }
impl Default for Cloud {
    fn default() -> Cloud { Cloud { ask: Ask { about: "Dark trap beat, oud melody, heavy 808, room for vocals".into(), secs: 60.0, lang: "en".into(), ..Default::default() }, at: [0, 2], models: [0; 2], key: String::new(), job: None, trouble: String::new() } }
}

/// The thread that talks to a service.
struct Work { name: &'static str, key: String, ask: Ask, flora: String, now: Arc<Mutex<String>>, stop: Arc<AtomicBool>, tx: mpsc::Sender<Msg>, ctx: Context }
type R<T> = Result<T, String>;

/// A service's refusal in one plain sentence. Its own links are never shown.
fn refusal(name: &str, status: u16, retry: &str, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    let e = if v["error"].is_object() { &v["error"] } else if v["detail"].is_object() { &v["detail"] } else { &v };
    let word = |k: &str| match &e[k] { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() };
    let msg = [word("message"), v["message"].as_str().unwrap_or("").into(), v["detail"].as_str().unwrap_or("").into()].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    let all = format!("{} {} {msg} {}", word("code"), word("status"), if msg.is_empty() { body.chars().take(500).collect() } else { String::new() }).to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| all.contains(w));
    const OTHER: &str = " You can pick another service above.";
    if has(&["paid_plan_required", "not available for free users"]) { return format!("{name} needs a paid plan for this.{OTHER}"); }
    if has(&["missing_permissions", "missing the permission"]) { return format!("Your {name} key does not allow this. Turn the permission on for it on {name}'s website, or make a new key."); }
    if has(&["location is not supported", "user location"]) { return format!("{name} does not offer this in your country.{OTHER}"); }
    if status == 429 || has(&["resource_exhausted", "rate limit", "too many requests"]) { return format!("{name}'s limit is reached for now. Try again {}.{OTHER}", if retry.parse::<u32>().is_ok() { format!("in {retry} s") } else { "later".into() }); }
    if status == 402 || has(&["balance", "credit", "quota_exceeded", "payment", "billing", "verify your card", "subscription", "upgrade your plan", "out of tokens"]) { return format!("Your {name} account has no credit for this, so nothing was made. Look at the billing page on its website.{OTHER}"); }
    if status == 401 || status == 403 || has(&["api key not valid", "invalid_api_key", "invalid api key", "unauthorized", "permission_denied"]) { return format!("{name} refused the key. Check that it was copied whole, or make a new one on its website."); }
    if status >= 500 { return format!("{name} has a problem on its side right now ({status}). Try again in a few minutes.{OTHER}"); }
    let said: String = msg.split_whitespace().filter(|w| !w.contains("://") && !w.starts_with("www.")).collect::<Vec<_>>().join(" ").chars().take(160).collect();
    format!("{name} did not accept the request ({status}){}{}", if said.is_empty() { "." } else { ": " }, said)
}
/// What a music model is told.
fn words(a: &Ask) -> String {
    let mut s = if a.about.trim().is_empty() { "An instrumental track".to_string() } else { a.about.trim().to_string() };
    s += &format!("\nThe track is about {:.0} seconds long, {:.0} BPM{}.\n", a.secs, a.bpm, if a.key.trim().is_empty() { String::new() } else { format!(", in {}", a.key.trim()) });
    if a.sung && !a.lyrics.trim().is_empty() { s + &format!("Sung in {}. Lyrics:\n{}", LANGS.iter().find(|l| l.0 == a.lang).map_or("English", |l| l.1), a.lyrics.trim()) } else { s + "Instrumental only, no vocals." }
}
fn decode(s: &str) -> Vec<u8> { base64::engine::general_purpose::STANDARD.decode(s).unwrap_or_default() }
/// Bare samples get a WAV file around them.
fn wrap(pcm: &[u8], rate: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    if let Ok(mut w) = hound::WavWriter::new(&mut out, hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }) {
        for b in pcm.chunks_exact(2) { let _ = w.write_sample(i16::from_le_bytes([b[0], b[1]])); }
        let _ = w.finalize();
    }
    out.into_inner()
}
/// One line of an answer that comes in pieces: the sound in it, and what kind of sound that is.
fn piece(line: &str, to: &mut Vec<u8>, kind: &mut String) -> R<bool> {
    let Some(d) = line.strip_prefix("data:").map(str::trim) else { return Ok(false) };
    if d == "[DONE]" { return Ok(true); }
    let Ok(v) = serde_json::from_str::<Value>(d) else { return Ok(false) };
    let bad = |e: &Value| { let n = e["code"].as_u64().filter(|n| (400..600).contains(n)).unwrap_or(400) as u16; refusal("OpenRouter", n, "", &json!({"error": e}).to_string()) };
    if !v["error"].is_null() { return Err(bad(&v["error"])); }
    for c in v["choices"].as_array().into_iter().flatten() {
        if c["finish_reason"] == "error" { return Err(bad(&c["error"])); }
        let a = &c["delta"]["audio"];
        if let Some(x) = a["data"].as_str() { to.extend(decode(x)); }
        if let Some(f) = a["format"].as_str() { *kind = f.into(); }
    }
    Ok(false)
}

impl Work {
    fn say(&self, s: impl Into<String>) -> R<()> {
        *self.now.lock().unwrap_or_else(|p| p.into_inner()) = s.into();
        self.ctx.request_repaint();
        if self.stop.load(Ordering::Relaxed) { Err("Stopped".into()) } else { Ok(()) }
    }
    fn fine(&self, mut a: Answer) -> R<Answer> { if a.status < 400 { return Ok(a); } let b = a.bytes().unwrap_or_default(); Err(refusal(self.name, a.status, &a.retry, &String::from_utf8_lossy(&b))) }
    fn ask(&self, url: &str, heads: &[(&str, &str)], body: Option<(&str, &str)>) -> R<Answer> { self.say(format!("Waiting for {}", self.name))?; self.fine(talk(url, heads, body)?) }
    fn json(&self, url: &str, heads: &[(&str, &str)], body: Option<(&str, &str)>) -> R<Value> { serde_json::from_slice(&self.ask(url, heads, body)?.bytes()?).map_err(|_| format!("{}'s answer could not be read.", self.name)) }
    /// The finished file is anywhere on the internet: the key does not go there.
    fn fetch(&self, url: &str) -> R<Vec<u8>> {
        self.say("Downloading the sound")?;
        let mut a = talk(url, &[], None)?;
        if a.status >= 400 { return Err(format!("The finished file could not be downloaded ({}).", a.status)); }
        a.bytes()
    }
    fn rest(&self, since: Instant, secs: u64) -> R<()> {
        if since.elapsed() > LIMIT { return Err(format!("{} took more than 15 minutes, so Musi-Co stopped waiting.", self.name)); }
        for _ in 0..secs * 10 { if self.stop.load(Ordering::Relaxed) { return Err("Stopped".into()); } std::thread::sleep(Duration::from_millis(100)); }
        Ok(())
    }
    fn make(&self, id: &str) -> R<Vec<u8>> {
        let a = &self.ask;
        let bearer = format!("Bearer {}", self.key);
        const JSON: &str = "application/json";
        match id {
            "openrouter" => {
                let body = json!({"model": a.model, "modalities": ["audio", "text"], "stream": true, "messages": [{"role": "user", "content": words(a)}]}).to_string();
                let r = self.ask("https://openrouter.ai/api/v1/chat/completions", &[("Authorization", &bearer)], Some((JSON, &body)))?;
                let (mut out, mut kind) = (vec![], String::new());
                for l in std::io::BufReader::new(r.body.into_reader()).lines() {
                    if piece(&l.map_err(|_| "The connection broke before the music was whole.")?, &mut out, &mut kind)? { break; }
                    self.say(if out.is_empty() { "Making the music".into() } else { format!("Making the music: {:.1} MB", out.len() as f64 / 1e6) })?;
                }
                if out.is_empty() { return Err("OpenRouter answered without music. The free model may be busy: try again in a minute.".into()); }
                Ok(if kind.starts_with("pcm") && !out.starts_with(b"RIFF") { wrap(&out, 24000) } else { out })
            }
            "elevenlabs" => {
                let heads = [("xi-api-key", self.key.as_str())];
                let (url, body) = if a.voice {
                    let v = ELEVEN.iter().find(|v| v.0 == a.who.to_lowercase()).map_or(if a.who.len() >= 15 { a.who.as_str() } else { ELEVEN[5].1 }, |v| v.1);
                    (format!("https://api.elevenlabs.io/v1/text-to-speech/{}?output_format=mp3_44100_128", quote(v)), json!({"text": a.about, "model_id": a.model}))
                } else {
                    let t = if a.sung && !a.lyrics.trim().is_empty() { format!("{}\nLyrics:\n{}", a.about, a.lyrics.trim()) } else { a.about.clone() };
                    ("https://api.elevenlabs.io/v1/music?output_format=mp3_44100_128".into(), json!({"prompt": t.chars().take(4000).collect::<String>(), "music_length_ms": (a.secs.clamp(3.0, 600.0) * 1000.0) as u32, "model_id": a.model, "force_instrumental": !a.sung}))
                };
                self.ask(&url, &heads, Some((JSON, &body.to_string())))?.bytes()
            }
            "gemini" => {
                let say = if a.style.trim().is_empty() { a.about.clone() } else { format!("{}: {}", a.style.trim(), a.about) };
                let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", a.model);
                let ask = |voice: Value| { let b = json!({"contents": [{"parts": [{"text": say}]}], "generationConfig": {"responseModalities": ["AUDIO"], "speechConfig": {"voiceConfig": voice}}}); talk(&url, &[("x-goog-api-key", &self.key)], Some((JSON, &b.to_string()))) };
                self.say("Making the voice")?;
                // the newer form first, then the one that some models still expect
                let mut r = ask(json!({"voice": a.who}))?;
                if r.status == 400 { r = ask(json!({"prebuiltVoiceConfig": {"voiceName": a.who}}))?; }
                let v: Value = serde_json::from_slice(&self.fine(r)?.bytes()?).unwrap_or_default();
                let d = &v["candidates"][0]["content"]["parts"][0]["inlineData"];
                let b = decode(d["data"].as_str().unwrap_or(""));
                if b.is_empty() { return Err("Gemini answered without sound. Try again, or say it in other words.".into()); }
                let rate = d["mimeType"].as_str().and_then(|m| m.split("rate=").nth(1)?.split(';').next()?.parse().ok()).unwrap_or(24000);
                Ok(if b.starts_with(b"RIFF") { b } else { wrap(&b, rate) })
            }
            "deapi" => {
                let heads = [("Authorization", bearer.as_str()), ("Accept", JSON)];
                let base = a.model.contains("Base");
                let n = |x: f64| format!("{x:.0}");
                let (end, mut f): (&str, Vec<(&str, String)>) = if a.voice {
                    let lang = match a.lang.as_str() { "fr" => "fr-fr", "es" => "es", "ja" => "ja", "zh" => "zh", _ => "en-us" };
                    ("speech", vec![("text", a.about.clone()), ("model", a.model.clone()), ("lang", lang.into()), ("speed", "1".into()), ("format", "mp3".into()), ("sample_rate", "24000".into()), ("voice", a.who.clone())])
                } else {
                    let sung = a.sung && !a.lyrics.trim().is_empty();
                    let mut f = vec![("caption", a.about.clone()), ("model", a.model.clone()), ("lyrics", if sung { a.lyrics.clone() } else { "[Instrumental]".into() }), ("duration", n(a.secs.clamp(if base { 30.0 } else { 10.0 }, 300.0))),
                        ("inference_steps", if base { "30" } else { "8" }.into()), ("guidance_scale", if base { "7" } else { "1" }.into()), ("seed", "-1".into()), ("format", "mp3".into())];
                    if (50.0..=200.0).contains(&a.bpm) { f.push(("bpm", n(a.bpm))); }
                    if sung { f.push(("vocal_language", a.lang.clone())); }
                    ("music", f)
                };
                if !a.voice && !a.key.trim().is_empty() { f.push(("keyscale", a.key.trim().into())); }
                let body = f.iter().map(|(k, v)| format!("{k}={}", quote(v))).collect::<Vec<_>>().join("&");
                let v = self.json(&format!("https://api.deapi.ai/api/v2/audio/{end}"), &heads, Some(("application/x-www-form-urlencoded", &body)))?;
                let id = v["data"]["request_id"].as_str().ok_or("deAPI did not start the work.")?;
                let t = Instant::now();
                loop {
                    let v = self.json(&format!("https://api.deapi.ai/api/v2/jobs/{}", quote(id)), &heads, None)?;
                    let d = &v["data"];
                    match d["status"].as_str() {
                        Some("done") => return self.fetch(d["result_url"].as_str().ok_or("deAPI finished but gave no file.")?),
                        Some("error") => return Err(format!("deAPI could not make it: {}.", d["error_reason"].as_str().unwrap_or("no reason given"))),
                        s => self.say(format!("deAPI: {} {:.0}%", s.unwrap_or("queued"), d["progress"].as_f64().unwrap_or(0.0)))?,
                    }
                    self.rest(t, 3)?;
                }
            }
            _ => {
                let heads = [("Authorization", bearer.as_str())];
                const AT: &str = "https://app.flora.ai/api/v1";
                // the workspace that pays, and a project called Musi-Co, found once and remembered
                let ids = if let Some((w, p)) = self.flora.split_once(' ') { (w.to_string(), p.to_string()) } else {
                    let v = self.json(&format!("{AT}/workspaces"), &heads, None)?;
                    let w = v["workspaces"][0]["workspace_id"].as_str().ok_or("FLORA shows no workspace for this key.")?.to_string();
                    let v = self.json(&format!("{AT}/projects?workspace_id={}", quote(&w)), &heads, None)?;
                    let old = v["projects"].as_array().into_iter().flatten().find(|p| p["name"] == "Musi-Co").and_then(|p| p["project_id"].as_str()).map(String::from);
                    let p = match old { Some(p) => p, None => self.json(&format!("{AT}/projects"), &heads, Some((JSON, &json!({"workspace_id": w, "name": "Musi-Co"}).to_string())))?["project_id"].as_str().ok_or("FLORA made no project.")?.to_string() };
                    let _ = self.tx.send(Msg::Flora(format!("{w} {p}")));
                    (w, p)
                };
                let secs = a.secs.clamp(10.0, 300.0) as i64;
                let params = if a.voice {
                    if a.model.contains("gemini") { json!({"voice_name": if ELEVEN.iter().any(|v| v.0 == a.who.to_lowercase()) { "Zephyr" } else { &a.who }, "language_code": match a.lang.as_str() { "ar" => "ar-001", "fr" => "fr-FR", "es" => "es-ES", "ja" => "ja-JP", "ko" => "ko-KR", "zh" => "cmn-CN", _ => "en-US" }}) }
                    else { json!({"voice_id": ELEVEN.iter().find(|v| v.0 == a.who.to_lowercase()).unwrap_or(&ELEVEN[0]).1}) }
                } else if a.model.contains("stable-audio") { if a.sung { json!({"duration": secs}) } else { json!({"duration": secs, "negative_prompt": "vocals, singing"}) } }
                else if a.model.contains("music-v2-5") { let near = [10, 15, 30, 60, 90, 120, 180, 240, 300].into_iter().min_by_key(|x: &i64| (x - secs).abs()).unwrap_or(60); json!({"duration": near.to_string(), "instrumental": !a.sung}) }
                else { json!({}) };
                let text: String = if a.voice { a.about.clone() } else { words(a) }.chars().take(4000).collect();
                let body = json!({"type": "audio", "prompt": text, "model": a.model, "params": params, "workspace_id": ids.0, "project_id": ids.1, "add_to_canvas": false}).to_string();
                self.say("Waiting for FLORA")?;
                let r = talk(&format!("{AT}/generate"), &heads, Some((JSON, &body)))?;
                // the project was deleted there: next time it is looked for again
                if r.status == 404 { let _ = self.tx.send(Msg::Flora(String::new())); }
                let mut v: Value = serde_json::from_slice(&self.fine(r)?.bytes()?).unwrap_or_default();
                let url = format!("{AT}/runs/{}", quote(v["run_id"].as_str().ok_or("FLORA did not start the work.")?));
                let t = Instant::now();
                loop {
                    match v["status"].as_str() {
                        Some("completed") => break,
                        Some("failed") => return Err(format!("FLORA could not make it: {}", v["error_message"].as_str().unwrap_or("no reason given."))),
                        s => self.say(format!("FLORA: {}{}", s.unwrap_or("queued"), v["charged_cost"].as_f64().map_or(String::new(), |c| format!(" (about ${c:.3})"))))?,
                    }
                    self.rest(t, if t.elapsed().as_secs() < 60 { 4 } else { 10 })?;
                    v = self.json(&url, &heads, None)?;
                }
                let u = v["outputs"].as_array().into_iter().flatten().find(|o| o["type"] == "audioUrl").and_then(|o| o["url"].as_str()).ok_or("FLORA finished but gave no sound.")?;
                self.fetch(u)
            }
        }
    }
}

impl App {
    pub fn open_cloud(&mut self) { self.wins.open(&self.ctx.clone(), crate::windows::Win::Cloud); }
    fn cloud_go(&mut self, s: &'static Service) {
        let mut ask = self.cloud.ask.clone();
        let list = if ask.voice { s.voice } else { s.music };
        ask.model = list[self.cloud.models[usize::from(ask.voice)].min(list.len() - 1)].0.into();
        ask.bpm = self.doc.song().bpm;
        if ask.voice && ask.about.trim().is_empty() { self.cloud.trouble = "Type the words to speak first.".into(); return; }
        if ask.voice && ask.who.trim().is_empty() { ask.who = s.voices[0].into(); }
        self.cloud.trouble.clear();
        let (tx, rx) = mpsc::channel();
        let (now, stop) = (Arc::new(Mutex::new(format!("Waiting for {}", s.name))), Arc::new(AtomicBool::new(false)));
        let folder = self.doc.folder.clone();
        let title = format!("{} {}", if ask.voice { "Voice" } else { "AI" }, ask.about.trim().chars().take(20).collect::<String>().trim());
        self.cloud.job = Some(Job { rx, now: now.clone(), stop: stop.clone(), since: Instant::now(), folder: folder.clone(), title });
        let w = Work { name: s.name, key: self.set.get(&format!("key_{}", s.id)).into(), ask, flora: self.set.get("flora_ids").into(), now, stop, tx: tx.clone(), ctx: self.ctx.clone() };
        std::thread::spawn(move || {
            let r = w.make(s.id).and_then(|b| {
                w.say("Adding it to the song")?;
                if b.len() < 200 { return Err(format!("{} sent an empty file.", s.name)); }
                let f = folder.join("media").join(format!("{}_{}_{}.{}", musico_core::model::uid(), if w.ask.voice { "voice" } else { "music" }, s.id, if b.starts_with(b"RIFF") { "wav" } else { "mp3" }));
                std::fs::create_dir_all(folder.join("media")).and_then(|()| std::fs::write(&f, &b)).map_err(|e| e.to_string())?;
                match musico_core::sample::decode(&f) { Ok(x) => Ok((f, f64::from(x.secs()))), Err(e) => { let _ = std::fs::remove_file(&f); Err(format!("{} sent something that is not sound. {e}", s.name)) } }
            });
            let _ = tx.send(Msg::Done(r));
            w.ctx.request_repaint();
        });
    }
    pub fn cloud_frame(&mut self) {
        let Some(m) = self.cloud.job.as_ref().and_then(|j| j.rx.try_recv().ok()) else { return };
        match m {
            Msg::Flora(ids) => self.set.set("flora_ids", ids),
            Msg::Done(r) => {
                let Some(j) = self.cloud.job.take() else { return };
                match r {
                    Err(e) => if !j.stop.load(Ordering::Relaxed) { self.fail(e.clone()); self.cloud.trouble = e; },
                    Ok((f, _)) if j.folder != self.doc.folder => self.say(format!("What you made is ready, but another song is open now. It is in {}", f.display())),
                    Ok((f, secs)) => {
                        let src = format!("media:{}", f.file_name().unwrap_or_default().to_string_lossy());
                        self.edit(|d| { d.add_audio(&src, &j.title, 0.0, secs, None, None); d.mode = "song".into(); });
                        self.wins.open(&self.ctx.clone(), crate::windows::Win::Playlist);
                        self.say(format!("“{}” is on the playlist: {secs:.0} s", j.title));
                    }
                }
            }
        }
    }
    pub fn cloud_ui(&mut self, ui: &mut Ui, body: Rect) {
        let t = th();
        let mut c = ui.new_child(UiBuilder::new().max_rect(body.shrink2(vec2(18.0, 12.0))));
        ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let small = |s: &str, c: Color32| RichText::new(s).size(12.0).color(c);
            let wide = ui.available_width() - 14.0;
            let k = &mut self.cloud;
            ui.horizontal(|ui| for (v, n) in [(false, "Music"), (true, "Voice")] { if ui.selectable_label(k.ask.voice == v, n).clicked() && k.ask.voice != v { k.ask.voice = v; k.key.clear(); k.trouble.clear(); (k.ask.about, k.ask.lyrics) = if v { (String::new(), std::mem::take(&mut k.ask.about)) } else { (std::mem::take(&mut k.ask.lyrics), String::new()) }; } });
            let kind = usize::from(k.ask.voice);
            let list: Vec<&'static Service> = SERVICES.iter().filter(|s| !(if kind == 1 { s.voice } else { s.music }).is_empty()).collect();
            let s = list[k.at[kind].min(list.len() - 1)];
            let name = |s: &Service| if s.note[kind].is_empty() { s.name.to_string() } else { format!("{} ({})", s.name, s.note[kind]) };
            ui.horizontal(|ui| {
                ui.label("Made by");
                ComboBox::from_id_salt("service").selected_text(name(s)).width(240.0).show_ui(ui, |ui| for (i, x) in list.iter().enumerate() { if ui.selectable_label(x.id == s.id, name(x)).clicked() { k.at[kind] = i; k.models[kind] = 0; k.key.clear(); k.trouble.clear(); k.ask.who.clear(); } });
            });
            ui.label(small(s.free, t.muted));
            let slot = format!("key_{}", s.id);
            let has = !self.set.get(&slot).is_empty();
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut k.key).password(true).desired_width(230.0).hint_text(if has { "Your key is saved" } else { "Paste your key" }));
                if ui.add_enabled(!k.key.trim().is_empty(), Button::new("Save")).clicked() { self.set.set(&slot, k.key.trim()); k.key.clear(); if s.id == "flora" { self.set.set("flora_ids", ""); } }
                if has && ui.button("Remove").clicked() { self.set.set(&slot, ""); }
                ui.hyperlink_to("Get a key", s.page);
            });
            ui.label(small(&format!("The key stays on this computer and goes only to {}.", s.name), t.dim));
            if !has { return; }
            ui.separator();
            let a = &mut k.ask;
            let models = if kind == 1 { s.voice } else { s.music };
            ui.label(if a.voice { "The words to speak" } else { "Describe the music" });
            ui.add(TextEdit::multiline(&mut a.about).desired_rows(4).desired_width(wide));
            if !a.voice {
                ui.checkbox(&mut a.sung, "With singing");
                if a.sung { ui.add(TextEdit::multiline(&mut a.lyrics).desired_rows(5).desired_width(wide).hint_text("[Verse]\n…\n[Chorus]\n…")); }
            }
            Grid::new("ask").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                let i = &mut k.models[kind];
                *i = (*i).min(models.len() - 1);
                ui.label("Model");
                ComboBox::from_id_salt("model").selected_text(models[*i].1).width(260.0).show_ui(ui, |ui| for (n, m) in models.iter().enumerate() { ui.selectable_value(i, n, m.1); });
                ui.end_row();
                if a.voice {
                    if a.who.is_empty() { a.who = s.voices[0].into(); }
                    ui.label("Voice");
                    ComboBox::from_id_salt("who").selected_text(&a.who).width(260.0).show_ui(ui, |ui| for v in s.voices { ui.selectable_value(&mut a.who, v.to_string(), *v); });
                    ui.end_row();
                    if s.id == "gemini" { ui.label("How to say it"); ui.add(TextEdit::singleline(&mut a.style).desired_width(260.0).hint_text("cheerfully, like a radio host")); ui.end_row(); }
                } else {
                    ui.label("Length"); ui.add(DragValue::new(&mut a.secs).range(10.0..=300.0).suffix(" s")); ui.end_row();
                    ui.label("Key"); ui.add(TextEdit::singleline(&mut a.key).desired_width(120.0).hint_text("A minor")); ui.end_row();
                }
                if a.voice || a.sung {
                    ui.label("Language");
                    ComboBox::from_id_salt("lang").selected_text(LANGS.iter().find(|l| l.0 == a.lang).map_or("", |l| l.1)).show_ui(ui, |ui| for l in LANGS { ui.selectable_value(&mut a.lang, l.0.to_string(), l.1); });
                    ui.end_row();
                }
            });
            if !a.voice { ui.label(small(&format!("The tempo is the song's: {:.0} BPM.", self.doc.song().bpm), t.muted)); }
            if !k.trouble.is_empty() { ui.label(RichText::new(&k.trouble).color(t.amber)); }
            let mut go = false;
            if let Some(j) = &k.job {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{} · {} s", j.now.lock().unwrap_or_else(|p| p.into_inner()), j.since.elapsed().as_secs()));
                    if ui.add_enabled(!j.stop.load(Ordering::Relaxed), Button::new("Stop")).on_hover_text("The service may still finish it, and charge for it, on its side.").clicked() { j.stop.store(true, Ordering::Relaxed); }
                });
                if j.stop.load(Ordering::Relaxed) { k.job = None; }
            } else {
                let (r, _) = ui.allocate_exact_size(vec2(150.0, 30.0), Sense::hover());
                go = crate::widgets::btn(ui, r, "make", if k.ask.voice { "Make the voice" } else { "Make the music" }, true).clicked();
                ui.label(small("It lands on a new playlist track.", t.muted));
            }
            if go { self.cloud_go(s); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusals_are_plain_and_music_comes_in_pieces() {
        assert!(refusal("deAPI", 402, "", "{}").contains("no credit"));
        assert!(refusal("Gemini", 400, "", r#"{"error":{"code":400,"message":"API key not valid. See https://x.y","status":"INVALID_ARGUMENT"}}"#).contains("refused the key"));
        assert!(refusal("OpenRouter", 429, "12", "busy").contains("in 12 s"));
        let r = refusal("FLORA", 422, "", r#"{"message":"Prompt is too long, see https://flora.ai/help now"}"#);
        assert!(r.contains("Prompt is too long, see now") && !r.contains("http"));
        let (mut b, mut k) = (vec![], String::new());
        assert_eq!(piece(": ping", &mut b, &mut k), Ok(false));
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"audio":{"data":"AQACAA==","format":"pcm16"}}}]}"#, &mut b, &mut k), Ok(false));
        assert_eq!((b.as_slice(), k.as_str(), piece("data: [DONE]", &mut vec![], &mut String::new())), (&[1u8, 0, 2, 0][..], "pcm16", Ok(true)));
        assert!(piece(r#"data: {"error":{"code":429,"message":"rate limit"}}"#, &mut b, &mut k).unwrap_err().contains("limit is reached"));
        let w = hound::WavReader::new(std::io::Cursor::new(wrap(&b, 24000))).unwrap();
        assert_eq!((w.spec().sample_rate, w.into_samples::<i16>().map(Result::unwrap).collect::<Vec<_>>()), (24000, vec![1, 2]));
        let a = Ask { about: "Oud".into(), secs: 60.0, bpm: 92.0, ..Default::default() };
        assert_eq!(words(&a), "Oud\nThe track is about 60 seconds long, 92 BPM.\nInstrumental only, no vocals.");
        assert!(words(&Ask { sung: true, lyrics: "la".into(), lang: "ar".into(), ..a }).ends_with("Sung in Arabic. Lyrics:\nla"));
    }
}

//! Files from the internet: recordings, sounds and free plugins. Only when something is asked for, and once at the start to see if there is a newer version; nothing is sent but the request.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Body, http::Response};

fn agent() -> &'static Agent {
    static A: OnceLock<Agent> = OnceLock::new();
    A.get_or_init(|| Agent::config_builder().user_agent("Musi-Co").https_only(true)
        .timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(40))).timeout_recv_body(None)
        // Windows' own TLS, with the certificates that Windows trusts
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()).build().new_agent())
}
fn ask(url: &str, auth: &str) -> Result<Response<Body>, String> {
    let go = || { let r = agent().get(url); if auth.is_empty() { r } else { r.header("Authorization", auth) }.call() };
    let mut r = go();
    // a busy site often answers a moment later
    for wait in [1, 3, 8] {
        if !matches!(r, Err(ureq::Error::StatusCode(429 | 500 | 502..=504))) { break; }
        std::thread::sleep(Duration::from_secs(wait));
        r = go();
    }
    r.map_err(|e| match e {
        ureq::Error::StatusCode(401 | 403) => "The site refused the request.".into(),
        ureq::Error::StatusCode(404) => "The file is no longer there.".into(),
        ureq::Error::StatusCode(n) => format!("The site answered with an error ({n})."),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(_) | ureq::Error::Io(_) => "The internet could not be reached.".into(),
        e => e.to_string(),
    })
}
pub fn json(url: &str, auth: &str) -> Result<serde_json::Value, String> {
    let b = ask(url, auth)?.body_mut().with_config().limit(16 << 20).read_to_vec().map_err(|e| e.to_string())?;
    serde_json::from_slice(&b).map_err(|_| "The site's answer could not be read.".into())
}
/// What a service said, whether it agreed or not.
pub struct Answer { pub status: u16, pub retry: String, pub body: Body }
impl Answer {
    pub fn bytes(&mut self) -> Result<Vec<u8>, String> { self.body.with_config().limit(256 << 20).read_to_vec().map_err(|_| "The download stopped before its end.".into()) }
}
/// Asks a service, with `body` as (its type, itself) to send something. Waits up to 15 minutes for the first word.
pub fn talk(url: &str, heads: &[(&str, &str)], body: Option<(&str, &str)>) -> Result<Answer, String> {
    fn set<B>(mut r: ureq::RequestBuilder<B>, heads: &[(&str, &str)]) -> ureq::RequestBuilder<B> {
        for (k, v) in heads { r = r.header(*k, *v); }
        r.config().http_status_as_error(false).timeout_recv_response(Some(Duration::from_secs(900))).build()
    }
    let r = match body { Some((kind, b)) => set(agent().post(url), heads).header("Content-Type", kind).send(b), None => set(agent().get(url), heads).call() };
    let r = r.map_err(|e| match e { ureq::Error::Http(_) => "The key has characters that cannot be in one. Copy it again.".to_string(), _ => "The service could not be reached. Check your internet.".to_string() })?;
    Ok(Answer { status: r.status().as_u16(), retry: r.headers().get("retry-after").and_then(|v| v.to_str().ok()).unwrap_or("").into(), body: r.into_body() })
}
/// Saves a file. It takes its name only when it is whole, so a broken download never looks like a good one.
pub fn file(url: &str, to: &Path, mut on: impl FnMut(u64, u64)) -> Result<(), String> {
    static N: AtomicU32 = AtomicU32::new(0);
    let r = ask(url, "")?;
    let total = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse::<u64>().ok()).filter(|_| !r.headers().contains_key("content-encoding"));
    let e = |e: std::io::Error| e.to_string();
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(e)?; }
    let part = PathBuf::from(format!("{}.{}-{}.part", to.display(), std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let go = || -> Result<(), String> {
        let mut f = std::fs::File::create(&part).map_err(e)?;
        let (mut from, mut buf, mut got) = (r.into_body().into_reader(), vec![0u8; 1 << 16], 0u64);
        loop {
            let n = from.read(&mut buf).map_err(|_| "The download stopped before its end.")?;
            if n == 0 { break; }
            f.write_all(&buf[..n]).map_err(e)?;
            got += n as u64;
            on(got, total.unwrap_or(0));
        }
        if got == 0 || total.is_some_and(|t| t != got) { return Err("The download stopped before its end.".into()); }
        f.sync_all().map_err(e)?;
        drop(f);
        std::fs::rename(&part, to).map_err(e)
    };
    let done = go();
    if done.is_err() { let _ = std::fs::remove_file(&part); }
    done
}
/// Text inside an address.
pub fn quote(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[cfg(test)]
mod tests {
    /// Needs the internet: run with `--ignored`.
    #[test]
    #[ignore]
    fn a_real_recording_arrives_and_plays() {
        let dir = std::env::temp_dir().join(format!("musico-net-{}", std::process::id()));
        let i = musico_core::real::find("violin").unwrap();
        let b = musico_core::sample::Bank::new();
        b.set_roots(musico_core::sample::Roots { song: dir.clone(), data: vec![dir.clone()] });
        b.set_fetch(std::sync::Arc::new(|u: &str, p: &std::path::Path| super::file(u, p, |_, _| {})));
        let s = b.wait(&i.sound(0)).unwrap();
        assert!(s.secs() > 0.5 && dir.join(i.file(0)).is_file());
        assert!(super::file("https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/nothing.wav", &dir.join("x.wav"), |_, _| {}).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

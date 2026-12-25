//! Recorded instruments: free (CC0) recordings of real ones, note by note. Each is fetched once, the first time it plays.
use crate::defs::{Def, Unit};
use crate::model::Params;
use crate::sample::Sample;
use serde::Deserialize;
use serde_json::{Map, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Deserialize)]
pub struct Zone { /** the key it was recorded at */ pub n: i32, /** its file in the library */ pub f: String }
#[derive(Deserialize)]
pub struct Inst { pub id: String, pub label: String, pub family: String, pub glyph: String, src: String, base: String, /** "kit": every key another hit */ kind: String, release: f64, pub zones: Vec<Zone> }
#[derive(Deserialize)]
struct Raw { sources: HashMap<String, String>, instruments: Vec<Inst> }
fn raw() -> &'static Raw { static R: OnceLock<Raw> = OnceLock::new(); R.get_or_init(|| serde_json::from_str(include_str!("../data/realinst.json")).expect("realinst.json")) }
pub fn list() -> &'static [Inst] { &raw().instruments }
pub fn find(id: &str) -> Option<&'static Inst> { list().iter().find(|i| i.id == id) }
/// The recorded instrument that a channel plays.
pub fn of(c: &crate::model::Channel) -> Option<&'static Inst> { let u = crate::defs::instrument("real")?; find(crate::defs::text(&crate::defs::resolve(u, c.preset.as_deref(), &c.params), "lib")) }
/// Whose recordings these are.
pub fn credits() -> Vec<&'static str> { let mut v: Vec<&str> = raw().sources.values().map(String::as_str).collect(); v.sort_unstable(); v.dedup(); v }

impl Inst {
    pub fn kit(&self) -> bool { self.kind == "kit" }
    pub fn credit(&self) -> &str { raw().sources.get(&self.src).map_or("", String::as_str) }
    pub fn color(&self) -> &'static str { match self.family.as_str() { "Strings" => "#D9824A", "Winds" => "#79B26A", "Brass" => "#E3AE45", "Guitars" => "#E0533D", "Keys" => "#8C9BFF", "Mallets" => "#2FC3A8", "Plucked" => "#C98BFF", _ => "#FF8A3D" } }
    /// The name of a recording in the sound bank.
    pub fn sound(&self, k: usize) -> String { format!("real:{}/{k}", self.id) }
    /// Where a recording is kept, under a data folder: the same place as in Musi-Co 0.7.6, so what it fetched is used.
    pub fn file(&self, k: usize) -> PathBuf { let ext = self.zones[k].f.rsplit('.').next().unwrap_or("wav").to_lowercase(); PathBuf::from("sounds/real").join(&self.id).join(format!("{k:03}.{ext}")) }
    pub fn url(&self, k: usize) -> String {
        let mut u = self.base.clone();
        for b in self.zones[k].f.bytes() { if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { u.push(b as char); } else { u.push_str(&format!("%{b:02X}")); } }
        u
    }
}
/// The instrument and the recording that a bank name asks for.
pub fn named(src: &str) -> Option<(&'static Inst, usize)> { let (id, k) = src.strip_prefix("real:")?.split_once('/')?; let (i, k) = (find(id)?, k.parse().ok()?); (k < i.zones.len()).then_some((i, k)) }

/// The recordings of one instrument, as the audio thread needs them.
pub struct Keys { pub kit: bool, pub zones: Vec<(i32, Option<Arc<Sample>>)> }
impl Keys {
    pub fn get(id: &str, get: &dyn Fn(&str) -> Option<Arc<Sample>>) -> Option<Keys> { let i = find(id)?; Some(Keys { kit: i.kit(), zones: i.zones.iter().enumerate().map(|(k, z)| (z.n, get(&i.sound(k)))).collect() }) }
    /// The recording for a key: the nearest one that is here, better from above than from below.
    pub fn pick(&self, pitch: i32) -> Option<(i32, &Arc<Sample>)> {
        if self.kit { let k = (pitch - self.zones.first()?.0).rem_euclid(self.zones.len() as i32) as usize; return self.zones[k].1.as_ref().map(|s| (self.zones[k].0, s)); }
        self.zones.iter().filter_map(|(n, s)| Some((*n, s.as_ref()?))).min_by_key(|(n, _)| (n - pitch).abs() * 2 + i32::from(*n < pitch))
    }
}

pub fn unit() -> Unit {
    let defs: Vec<Def> = serde_json::from_value(json!([
        {"k": "volume", "label": "Volume", "min": 0, "max": 2, "def": 1, "group": "Sound"},
        {"k": "tone", "label": "Tone", "min": 0, "max": 1, "def": 1, "group": "Sound"},
        {"k": "velsens", "label": "Velocity", "min": 0, "max": 1, "def": 0.5, "group": "Sound"},
        {"k": "pitch", "label": "Pitch", "min": -24, "max": 24, "def": 0, "step": 1, "unit": "st", "group": "Sound", "bipolar": true},
        {"k": "fine", "label": "Fine", "min": -100, "max": 100, "def": 0, "step": 1, "unit": "ct", "group": "Sound", "bipolar": true},
        {"k": "attack", "label": "Attack", "min": 0.002, "max": 1.5, "def": 0.004, "unit": "s", "group": "Envelope"},
        {"k": "release", "label": "Release", "min": 0.02, "max": 4, "def": 0.35, "unit": "s", "group": "Envelope"},
        {"k": "start", "label": "Start", "min": 0, "max": 0.3, "def": 0, "unit": "s", "group": "Envelope"},
        {"k": "hold", "label": "Note length", "kind": "toggle", "def": 1, "group": "Envelope"}
    ])).expect("defs");
    let presets: Map<_, _> = list().iter().map(|i| (i.label.clone(), json!({"lib": i.id, "release": i.release}))).collect();
    let defaults: Params = defs.iter().map(|d| (d.k.clone(), d.def.clone())).collect();
    Unit { label: "Real Instruments".into(), color: "#D9A066".into(), about: "Recorded instruments: strings, winds, brass, sax, guitars, pianos, percussion".into(), family: "Real instruments".into(), group: String::new(), glyph: "violin".into(), defs, presets, defaults }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_list_is_whole_and_the_nearest_recording_plays() {
        assert_eq!(list().len(), 32);
        assert!(list().iter().all(|i| !i.zones.is_empty() && !i.credit().is_empty() && find(&i.id).is_some()));
        assert_eq!(find("violin").unwrap().url(0), "https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/Strings/Solo%20Violin/Arco%20Vib/LLVln_ArcoVib_G3_f.wav");
        assert!(named("real:violin/999").is_none() && named("real:../x/1").is_none() && named("real:violin/2").is_some());
        let s = |v: f32| Some(Arc::new(Sample { l: vec![v; 4], r: None, sr: 1.0 }));
        let k = Keys { kit: false, zones: vec![(60, s(0.1)), (64, s(0.2)), (67, None)] };
        assert_eq!((k.pick(62).unwrap().0, k.pick(61).unwrap().0, k.pick(90).unwrap().0), (64, 60, 64));
        let k = Keys { kit: true, zones: vec![(60, s(0.1)), (61, None), (62, s(0.3))] };
        assert_eq!((k.pick(65).map(|x| x.0), k.pick(61).map(|x| x.0), k.pick(59).map(|x| x.0)), (Some(62), None, Some(62)));
    }
}

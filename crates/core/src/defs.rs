//! Instruments, effects, presets, beat templates and themes, as data (data/defs.json, taken from Musi-Co 0.7.6 so every
//! knob, range and preset is the same).
use crate::model::Params;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Debug, Clone)]
pub struct Def {
    pub k: String,
    pub label: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub def: Value,
    #[serde(default)]
    pub step: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub log: bool,
    #[serde(default)]
    pub bipolar: bool,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub opts: Vec<Value>,
    #[serde(default)]
    pub labels: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Unit {
    pub label: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub glyph: String,
    pub defs: Vec<Def>,
    #[serde(default)]
    pub presets: Map<String, Value>,
    #[serde(skip)]
    pub defaults: Params,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Glyph {
    pub d: String,
    #[serde(default)]
    pub s: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Template {
    pub genre: String,
    pub name: String,
    pub bpm: f64,
    pub rows: Map<String, Value>,
}

#[derive(Deserialize)]
struct Raw {
    instruments: Map<String, Value>,
    effects: Map<String, Value>,
    chains: Map<String, Value>,
    themes: Map<String, Value>,
    glyphs: HashMap<String, Glyph>,
    pack_icons: Map<String, Value>,
    templates: Vec<Template>,
}

pub struct Defs {
    pub instruments: Vec<(String, Unit)>,
    pub effects: Vec<(String, Unit)>,
    pub chains: Map<String, Value>,
    pub themes: Map<String, Value>,
    pub glyphs: HashMap<String, Glyph>,
    pub pack_icons: Map<String, Value>,
    pub templates: Vec<Template>,
}

fn units(m: Map<String, Value>) -> Vec<(String, Unit)> {
    m.into_iter()
        .map(|(k, v)| {
            let mut u: Unit = serde_json::from_value(v).expect("defs.json");
            u.defaults = u.defs.iter().map(|d| (d.k.clone(), d.def.clone())).collect();
            (k, u)
        })
        .collect()
}

pub fn defs() -> &'static Defs {
    static D: OnceLock<Defs> = OnceLock::new();
    D.get_or_init(|| {
        let r: Raw = serde_json::from_str(include_str!("../data/defs.json")).expect("defs.json");
        let mut instruments = units(r.instruments);
        instruments.push(("real".into(), crate::real::unit()));
        Defs { instruments, effects: units(r.effects), chains: r.chains, themes: r.themes, glyphs: r.glyphs, pack_icons: r.pack_icons, templates: r.templates }
    })
}

pub fn instrument(k: &str) -> Option<&'static Unit> { defs().instruments.iter().find(|x| x.0 == k).map(|x| &x.1) }
pub fn effect(k: &str) -> Option<&'static Unit> { defs().effects.iter().find(|x| x.0 == k).map(|x| &x.1) }

/// Defaults, then the preset, then what the song itself changed.
pub fn resolve(u: &Unit, preset: Option<&str>, own: &Params) -> Params {
    let mut p = u.defaults.clone();
    if let Some(Value::Object(m)) = preset.and_then(|n| u.presets.get(n)) {
        for (k, v) in m { p.insert(k.clone(), v.clone()); }
    }
    for (k, v) in own { p.insert(k.clone(), v.clone()); }
    p
}

/// A parameter as a number: toggles are 0 or 1, numbers may be written as text.
pub fn num(p: &Params, k: &str) -> f32 {
    match p.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) as f32,
        Some(Value::Bool(b)) => *b as u8 as f32,
        Some(Value::String(s)) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
pub fn text<'a>(p: &'a Params, k: &str) -> &'a str { p.get(k).and_then(Value::as_str).unwrap_or("") }

//! Musi-Co without its window: song model and files, instruments, effects, mixer, sequencer, sample packs and export.
pub mod defs;
pub mod dsp;
pub mod engine;
pub mod fx;
pub mod library;
pub mod live;
pub mod looper;
pub mod loopfx;
pub mod mix;
pub mod model;
pub mod packs;
pub mod ops;
pub mod plan;
pub mod plug;
pub mod real;
pub mod sample;
pub mod store;
pub mod swift;
pub mod voice;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

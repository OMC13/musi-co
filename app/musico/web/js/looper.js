/* Musi-Co Looper: a five-track live looper for voice and beatbox, laid out like a hardware loop station.
   - 5 stereo tracks, each with REC/PLAY, STOP (hold to clear), a level fader and a TRACK FX switch.
   - The first loop sets the tempo; the others lock to it, a whole number of measures long, started on the bar.
   - Overdub or replace, one level of undo and redo per track, reverse, one shot, half and double speed, fades.
   - INPUT FX and TRACK FX: 4 at once, 4 banks of 4, each on a toggle or held (momentary); about 60 effects, each with its own settings.
   - BOUNCE mixes any tracks into one, CLEAR on every track (UNDO brings it back), every button on your own key or MIDI pad.
   - Rhythm machine with count-in, tap tempo, 99 memories saved to disk, keys and MIDI for hands-free playing.
   The sample-accurate work happens in the audio thread (looperproc.js); this file is the panel and the sound routing.
   The look is our own: it follows the layout of a loop station, with no other maker's names or artwork. */
"use strict";

/* ================================================================== EFFECTS */
const LFX = {
  lpf: { label: "Low-pass filter", lcd: "LPF", base: "filter", preset: { type: "lowpass", freq: 700, q: 5 }, hide: ["type"] },
  hpf: { label: "High-pass filter", lcd: "HPF", base: "filter", preset: { type: "highpass", freq: 900, q: 4 }, hide: ["type"] },
  bpf: { label: "Band-pass filter", lcd: "BPF", base: "filter", preset: { type: "bandpass", freq: 1200, q: 3 }, hide: ["type"] },
  sweep: { label: "Filter sweep (tempo)", lcd: "SWEEP", lfx: "sweep", defs: [
    { k: "type", label: "Type", kind: "select", opts: ["lowpass", "highpass", "bandpass"], labels: ["LPF", "HPF", "BPF"], def: "lowpass" },
    { k: "rate", label: "Rate", kind: "select", opts: [0.5, 1, 2, 4, 8, 16], labels: ["1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars"], def: 4 },
    { k: "min", label: "Low", min: 60, max: 4000, def: 250, unit: "Hz", log: true },
    { k: "max", label: "High", min: 500, max: 16000, def: 6000, unit: "Hz", log: true },
    { k: "q", label: "Reso", min: 0.5, max: 12, def: 3 }] },
  isolator: { label: "Isolator", lcd: "ISOLATOR", lfx: "isolator", defs: [
    { k: "low", label: "Low", min: -40, max: 6, def: -40, unit: "dB" }, { k: "mid", label: "Mid", min: -40, max: 6, def: 0, unit: "dB" }, { k: "high", label: "High", min: -40, max: 6, def: 0, unit: "dB" }] },
  slicer: { label: "Slicer", lcd: "SLICER", lfx: "slicer", defs: [
    { k: "pattern", label: "Pattern", kind: "select", opts: [0, 1, 2, 3, 4, 5, 6, 7], labels: ["P1", "P2", "P3", "P4", "P5", "P6", "P7", "P8"], def: 1 },
    { k: "step", label: "Step", kind: "select", opts: [0.125, 0.25, 0.5], labels: ["1/32", "1/16", "1/8"], def: 0.25 },
    { k: "duty", label: "Length", min: 0.1, max: 1, def: 0.55 }, { k: "depth", label: "Depth", min: 0, max: 1, def: 1 }] },
  roll: { label: "Roll (beat repeat)", lcd: "ROLL", lfx: "roll", mode: "moment", defs: [
    { k: "len", label: "Length", kind: "select", opts: [1, 0.5, 0.25, 0.125, 0.0625], labels: ["1/4", "1/8", "1/16", "1/32", "1/64"], def: 0.25 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  delay: { label: "Delay", lcd: "DELAY", base: "delay" },
  tape: { label: "Tape echo", lcd: "TAPE ECHO", base: "delay", preset: { time: 0.75, feedback: 0.55, lowpass: 2600, pingpong: 0, mix: 0.35 } },
  reverb: { label: "Reverb", lcd: "REVERB", base: "reverb", preset: { mix: 0.3 } },
  chorus: { label: "Chorus", lcd: "CHORUS", base: "chorus" },
  flanger: { label: "Flanger", lcd: "FLANGER", base: "flanger" },
  phaser: { label: "Phaser", lcd: "PHASER", base: "phaser" },
  tremolo: { label: "Tremolo", lcd: "TREMOLO", base: "tremolo", preset: { depth: 0.8 } },
  autopan: { label: "Auto pan", lcd: "AUTO PAN", base: "tremolo", preset: { depth: 0, pan: 1, sync: 1 } },
  dist: { label: "Distortion", lcd: "DIST", base: "dist", preset: { drive: 22 } },
  lofi: { label: "Lo-fi", lcd: "LO-FI", base: "lofi" },
  radio: { label: "Radio", lcd: "RADIO", lfx: "radio", defs: [
    { k: "tone", label: "Tone", min: 400, max: 4000, def: 1500, unit: "Hz", log: true }, { k: "drive", label: "Drive", min: 0, max: 30, def: 12, unit: "dB" }, { k: "noise", label: "Noise", min: 0, max: 0.1, def: 0.02 }] },
  ring: { label: "Ring modulator", lcd: "RING MOD", lfx: "ring", defs: [{ k: "freq", label: "Freq", min: 20, max: 2000, def: 440, unit: "Hz", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  robot: { label: "Robot", lcd: "ROBOT", lfx: "ring", defs: [{ k: "freq", label: "Freq", min: 20, max: 400, def: 70, unit: "Hz", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 0.85 }] },
  octave: { label: "Octave", lcd: "OCTAVE", base: "pitch", preset: { semis: -12, mix: 0.5 } },
  harmony: { label: "Harmony", lcd: "HARMONY", base: "pitch", preset: { semis: 7, mix: 0.45 } },
  pitch: { label: "Pitch shift", lcd: "PITCH", base: "pitch", preset: { semis: 5 } },
  tune: { label: "Hard tune", lcd: "HARD TUNE", base: "autotune", preset: { speed: 0, humanize: 0 } },
  comp: { label: "Compressor", lcd: "COMP", base: "comp" },
  eq: { label: "EQ", lcd: "EQ", base: "eq" },
  gate: { label: "Noise gate", lcd: "GATE", base: "gate" },
  deesser: { label: "De-esser", lcd: "DE-ESS", base: "deesser" },
  limiter: { label: "Limiter", lcd: "LIMITER", base: "limiter" },
  widener: { label: "Stereo width", lcd: "WIDE", base: "widener" },
  /* ----- added in 0.7.1 ----- */
  pandelay: { label: "Pan delay", lcd: "PAN DELAY", base: "delay", preset: { time: 0.75, feedback: 0.45, pingpong: 1, mix: 0.35 } },
  revdelay: { label: "Reverse delay", lcd: "REV DELAY", lfx: "revdelay", defs: [
    { k: "time", label: "Time", kind: "select", opts: [0.5, 1, 2, 4], labels: ["1/8", "1/4", "1/2", "1 bar"], def: 1 },
    { k: "feedback", label: "Feedback", min: 0, max: 0.9, def: 0.3 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 0.5 }] },
  moddelay: { label: "Mod delay", lcd: "MOD DELAY", lfx: "moddelay", defs: [
    { k: "time", label: "Time", kind: "select", opts: [0.25, 0.5, 0.75, 1, 1.5, 2], labels: ["1/16", "1/8", "1/8 dot", "1/4", "1/4 dot", "1/2"], def: 0.75 },
    { k: "feedback", label: "Feedback", min: 0, max: 0.9, def: 0.45 }, { k: "rate", label: "Rate", min: 0.05, max: 5, def: 0.6, unit: "Hz", log: true },
    { k: "depth", label: "Depth", min: 0, max: 1, def: 0.4 }, { k: "tone", label: "Tone", min: 500, max: 12000, def: 4000, unit: "Hz", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 0.35 }] },
  gatereverb: { label: "Gate reverb", lcd: "GATE REV", base: "reverb", preset: { decay: 0.45, size: 0.9, predelay: 0, damp: 9000, mix: 0.45 } },
  hall: { label: "Big hall", lcd: "HALL", base: "reverb", preset: { decay: 6, size: 1, predelay: 0.05, damp: 6000, mix: 0.4 } },
  doubler: { label: "Doubler", lcd: "DOUBLER", base: "chorus", preset: { rate: 0.2, depth: 0.006, mix: 0.5 } },
  vibrato: { label: "Vibrato", lcd: "VIBRATO", lfx: "vibrato", defs: [
    { k: "rate", label: "Rate", min: 0.5, max: 12, def: 5.5, unit: "Hz" }, { k: "depth", label: "Depth", min: 0, max: 1, def: 0.5 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  octdown: { label: "Octave down", lcd: "OCT DOWN", base: "pitch", preset: { semis: -12, mix: 1 } },
  octup: { label: "Octave up", lcd: "OCT UP", base: "pitch", preset: { semis: 12, mix: 0.5 } },
  pbend: { label: "Pitch bend", lcd: "PITCH BEND", lfx: "pbend", mode: "moment", defs: [
    { k: "bend", label: "Bend", min: -24, max: 24, def: -12, step: 1, unit: "st", bipolar: true },
    { k: "time", label: "Time", kind: "select", opts: [0.25, 0.5, 1, 2, 4], labels: ["1/16", "1/8", "1/4", "1/2", "1 bar"], def: 1 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  vocoder: { label: "Vocoder", lcd: "VOCODER", lfx: "vocoder", defs: [
    { k: "note", label: "Note", min: 24, max: 72, def: 48, step: 1, fmt: (v) => ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][v % 12] + (Math.floor(v / 12) - 1) },
    { k: "chord", label: "Chord", kind: "select", opts: [0, 1, 2, 3, 4, 5], labels: ["Single", "Octave", "Fifth", "Major", "Minor", "Power"], def: 3 },
    { k: "wave", label: "Wave", kind: "select", opts: ["saw", "square"], labels: ["Saw", "Square"], def: "saw" },
    { k: "level", label: "Level", min: 0, max: 2, def: 1 }, { k: "sib", label: "Air", min: 0, max: 1, def: 0.3 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  oscbot: { label: "Osc bot (synth voice)", lcd: "OSC BOT", lfx: "oscbot", defs: [
    { k: "note", label: "Note", min: 24, max: 72, def: 36, step: 1, fmt: (v) => ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][v % 12] + (Math.floor(v / 12) - 1) },
    { k: "chord", label: "Chord", kind: "select", opts: [0, 1, 2, 3, 4, 5], labels: ["Single", "Octave", "Fifth", "Major", "Minor", "Power"], def: 0 },
    { k: "wave", label: "Wave", kind: "select", opts: ["saw", "square"], labels: ["Saw", "Square"], def: "square" },
    { k: "tone", label: "Tone", min: 300, max: 8000, def: 2500, unit: "Hz", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 0.8 }] },
  bass: { label: "Bass voice", lcd: "BASS", base: "pitch", preset: { semis: -12, mix: 0.7 } },
  preamp: { label: "Preamp", lcd: "PREAMP", base: "dist", preset: { drive: 6, tone: 9000, mix: 1 } },
  fuzz: { label: "Fuzz", lcd: "FUZZ", base: "dist", preset: { drive: 38, tone: 3500, mix: 1 } },
  dynamics: { label: "Dynamics", lcd: "DYNAMICS", base: "comp", preset: { threshold: -24, ratio: 3, attack: 0.01, release: 0.15, makeup: 6 } },
  sustainer: { label: "Sustainer", lcd: "SUSTAINER", base: "comp", preset: { threshold: -40, ratio: 12, attack: 0.002, release: 0.4, makeup: 18 } },
  slowgear: { label: "Slow gear (swell)", lcd: "SLOW GEAR", lfx: "slowgear", defs: [
    { k: "sens", label: "Sens", min: -60, max: 0, def: -30, unit: "dB" }, { k: "rise", label: "Rise", min: 0.05, max: 2, def: 0.5, unit: "s", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  touchwah: { label: "Touch wah", lcd: "TOUCH WAH", lfx: "touchwah", defs: [
    { k: "sens", label: "Sens", min: 1, max: 30, def: 8 }, { k: "low", label: "Low", min: 100, max: 1500, def: 300, unit: "Hz", log: true },
    { k: "high", label: "High", min: 800, max: 8000, def: 3000, unit: "Hz", log: true }, { k: "q", label: "Peak", min: 1, max: 15, def: 5 },
    { k: "down", label: "Down", kind: "toggle", def: 0 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  stepfilter: { label: "Step filter", lcd: "STEP FLTR", lfx: "stepfilter", defs: [
    { k: "step", label: "Step", kind: "select", opts: [0.125, 0.25, 0.5, 1], labels: ["1/32", "1/16", "1/8", "1/4"], def: 0.25 },
    { k: "low", label: "Low", min: 60, max: 2000, def: 200, unit: "Hz", log: true }, { k: "high", label: "High", min: 500, max: 14000, def: 6000, unit: "Hz", log: true },
    { k: "q", label: "Reso", min: 0.5, max: 12, def: 4 }, { k: "smooth", label: "Glide", min: 0.001, max: 0.1, def: 0.004, unit: "s", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  pump: { label: "Pump (beat duck)", lcd: "PUMP", lfx: "pump", defs: [
    { k: "rate", label: "Rate", kind: "select", opts: [0.5, 1, 2], labels: ["1/8", "1/4", "1/2"], def: 1 },
    { k: "depth", label: "Depth", min: 0, max: 1, def: 0.7 }, { k: "release", label: "Release", min: 1, max: 20, def: 6 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  mpan: { label: "Manual pan", lcd: "PAN", lfx: "mpan", defs: [{ k: "pos", label: "Position", min: -1, max: 1, def: 0, bipolar: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  beatscatter: { label: "Beat scatter", lcd: "SCATTER", lfx: "scatter", defs: [
    { k: "type", label: "Pattern", kind: "select", opts: [0, 1, 2, 3], labels: ["P1", "P2", "P3", "P4"], def: 0 },
    { k: "step", label: "Step", kind: "select", opts: [0.125, 0.25, 0.5], labels: ["1/32", "1/16", "1/8"], def: 0.25 },
    { k: "depth", label: "Depth", min: 0, max: 1, def: 0.8 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  beatshift: { label: "Beat shift", lcd: "BEAT SHIFT", lfx: "beatshift", defs: [
    { k: "shift", label: "Shift", kind: "select", opts: [0.25, 0.5, 1, 2, 3], labels: ["1/16", "1/8", "1/4", "1/2", "3/4"], def: 0.5 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  freeze: { label: "Freeze", lcd: "FREEZE", lfx: "freeze", mode: "moment", defs: [
    { k: "len", label: "Grab", min: 0.05, max: 1, def: 0.25, unit: "s" }, { k: "attack", label: "Attack", min: 0.005, max: 1, def: 0.05, unit: "s", log: true },
    { k: "level", label: "Level", min: 0, max: 1.5, def: 1 }, { k: "through", label: "Through", min: 0, max: 1, def: 0 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  granular: { label: "Granular", lcd: "GRANULAR", lfx: "granular", defs: [
    { k: "size", label: "Grain", min: 0.02, max: 0.3, def: 0.08, unit: "s", log: true }, { k: "density", label: "Density", min: 2, max: 60, def: 20 },
    { k: "pitch", label: "Pitch", min: -12, max: 12, def: 0, step: 1, unit: "st", bipolar: true }, { k: "octaves", label: "Oct up", min: 0, max: 1, def: 0 },
    { k: "spray", label: "Spray", min: 0, max: 2, def: 0.5, unit: "s" }, { k: "feedback", label: "Feedback", min: 0, max: 0.8, def: 0.2 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 0.6 }] },
  tapestop: { label: "Tape stop", lcd: "TAPE STOP", lfx: "warp", mode: "moment", defs: [
    { k: "time", label: "Time", kind: "select", opts: [1, 2, 4, 8], labels: ["1/4", "1/2", "1 bar", "2 bars"], def: 2 }, { k: "curve", label: "Curve", min: 0.5, max: 3, def: 1.5 }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  twist: { label: "Twist (spin up)", lcd: "TWIST", lfx: "twist", mode: "moment", defs: [
    { k: "len", label: "Loop", kind: "select", opts: [0.25, 0.5, 1], labels: ["1/16", "1/8", "1/4"], def: 0.5 },
    { k: "time", label: "Time", kind: "select", opts: [1, 2, 4, 8], labels: ["1/4", "1/2", "1 bar", "2 bars"], def: 4 },
    { k: "rise", label: "Rise", min: 0, max: 36, def: 24, step: 1, unit: "st" }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  vinyl: { label: "Vinyl", lcd: "VINYL", lfx: "vinyl", defs: [
    { k: "wow", label: "Wow", min: 0, max: 1, def: 0.4 }, { k: "noise", label: "Crackle", min: 0, max: 1, def: 0.4 }, { k: "tone", label: "Tone", min: 1000, max: 12000, def: 5000, unit: "Hz", log: true }, { k: "mix", label: "Mix", min: 0, max: 1, def: 1 }] },
  bit8: { label: "8-bit", lcd: "8BIT", base: "lofi", preset: { bits: 4, rate: 6000, mix: 1 } },
  telephone: { label: "Telephone", lcd: "PHONE", base: "filter", preset: { type: "bandpass", freq: 1600, q: 2.2 }, hide: ["type"] },
  wah: { label: "Auto wah", lcd: "AUTO WAH", lfx: "sweep", defs: [
    { k: "type", label: "Type", kind: "select", opts: ["bandpass", "lowpass"], labels: ["BPF", "LPF"], def: "bandpass" },
    { k: "rate", label: "Rate", kind: "select", opts: [0.5, 1, 2, 4], labels: ["1/8", "1/4", "1/2", "1 bar"], def: 1 },
    { k: "min", label: "Low", min: 150, max: 1500, def: 400, unit: "Hz", log: true }, { k: "max", label: "High", min: 800, max: 6000, def: 2500, unit: "Hz", log: true }, { k: "q", label: "Peak", min: 1, max: 12, def: 6 }] },
};
/* groups for the effect editor's list */
const LFX_CATS = [
  ["Filter", ["lpf", "hpf", "bpf", "sweep", "wah", "touchwah", "stepfilter", "isolator", "telephone"]],
  ["Rhythm", ["slicer", "roll", "beatscatter", "beatshift", "pump", "tremolo", "autopan", "mpan"]],
  ["Delay & space", ["delay", "tape", "pandelay", "revdelay", "moddelay", "reverb", "hall", "gatereverb"]],
  ["Modulation", ["chorus", "doubler", "flanger", "phaser", "vibrato", "ring", "robot"]],
  ["Pitch & voice", ["octave", "octdown", "octup", "bass", "harmony", "pitch", "pbend", "tune", "vocoder", "oscbot"]],
  ["Drive & lo-fi", ["preamp", "dist", "fuzz", "lofi", "bit8", "radio", "vinyl"]],
  ["Dynamics", ["comp", "dynamics", "sustainer", "slowgear", "limiter", "gate", "deesser", "eq", "widener"]],
  ["Performance", ["freeze", "granular", "tapestop", "twist"]],
];
const LFX_KEYS = Object.keys(LFX);
function lfxDefs(type) {
  const d = LFX[type]; if (!d) return [];
  const defs = d.base ? EFFECTS[d.base].cls.DEFS : d.defs;
  return defs.filter((x) => !(d.hide || []).includes(x.k)).map((x) => (d.preset && x.k in d.preset ? { ...x, def: d.preset[x.k] } : x));
}
function lfxDefaults(type) {
  const d = LFX[type]; if (!d) return {};
  const o = d.base ? { ...fxDefaults(d.base) } : Object.fromEntries(d.defs.map((x) => [x.k, x.def]));
  return { ...o, ...(d.preset || {}) };
}
class LoopFx extends Effect {
  constructor(ctx, mode, p) {
    super(ctx, p, null);
    this.node = new AudioWorkletNode(ctx, "loopfx", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2], processorOptions: { mode } });
    this.input.connect(this.node); this.node.connect(this.output);
    this.set(p);
  }
  set(p) { this.p = p; this.node.port.postMessage({ p }); }
  trigger() { this.node.port.postMessage({ trigger: true }); }
  dispose() { super.dispose(); try { this.node.disconnect(); } catch (e) {} this.node.port.postMessage({ bye: true }); }
}
function lfxMake(type, p) {
  const d = LFX[type], params = { ...lfxDefaults(type), ...(p || {}) };
  if (d.base) return new EFFECTS[d.base].cls(E.ctx, params, LP.env);
  return new LoopFx(E.ctx, d.lfx, params);
}
/* one effect slot: always connected, switched by crossfading dry and wet so it never clicks */
class LoopSlot {
  constructor(ctx) {
    this.in = ctx.createGain(); this.out = ctx.createGain(); this.dry = ctx.createGain(); this.wet = ctx.createGain();
    this.wet.gain.value = 0; this.in.connect(this.dry); this.dry.connect(this.out); this.wet.connect(this.out);
    this.fx = null; this.on = false; this.type = null;
  }
  setFx(type, p) {
    if (this.fx) { try { this.in.disconnect(this.fx.input); } catch (e) {} this.fx.dispose(); }
    this.fx = null; this.type = type || null;
    if (type && LFX[type]) { try { this.fx = lfxMake(type, p); this.in.connect(this.fx.input); this.fx.output.connect(this.wet); } catch (e) { console.warn("looper effect", type, e); this.fx = null; } }
    this.setOn(this.on);
  }
  setOn(on) {
    const was = this.on; this.on = !!on;
    const t = E.ctx.currentTime, live = this.on && !!this.fx;
    this.wet.gain.setTargetAtTime(live ? 1 : 0, t, 0.006); this.dry.gain.setTargetAtTime(live ? 0 : 1, t, 0.006);
    if (live && !was && this.fx.trigger) this.fx.trigger();
  }
}

/* ================================================================== SETTINGS */
const LP_BANKS = {
  in: [["octave", "robot", "delay", "reverb"], ["lpf", "hpf", "lofi", "dist"], ["harmony", "tune", "flanger", "chorus"], ["comp", "eq", "gate", "deesser"]],
  tr: [["lpf", "slicer", "roll", "delay"], ["isolator", "sweep", "phaser", "reverb"], ["tremolo", "autopan", "tape", "lofi"], ["ring", "radio", "dist", "limiter"]],
};
const LP_TRACK_DEF = { level: 0, pan: 0, fx: true, sync: true, reverse: false, oneShot: false, speed: 1, dubMode: "over", fb: 1, startMode: "imm", stopMode: "imm", fadeIn: 1, fadeOut: 1, measures: 0, bounce: false, input: true };
const LP_DEF = { bpm: 100, beats: 4, quant: "measure", recAction: "dub", firstSetsTempo: true, countIn: false, latMode: "auto", latMs: 0, monitor: true, inLevel: 0, out: 0, source: "mic",
  rhythm: { pat: 0, kit: 0, level: -6 }, mem: 1, inBank: 0, trBank: 0,
  bnc: { src: [true, true, true, true, false], dst: 4, clear: true } };
const LP_TRACK_KEYS = ["sync", "reverse", "oneShot", "speed", "dubMode", "fb", "startMode", "stopMode", "fadeIn", "fadeOut", "measures", "bounce", "input"];
const dbLin = (db) => (db <= -60 ? 0 : Math.pow(10, db / 20));
const lpStore = {
  get(k, def) { try { const v = JSON.parse(localStorage.getItem("looper:" + k)); return v == null ? def : v; } catch (e) { return def; } },
  set(k, v) { try { localStorage.setItem("looper:" + k, JSON.stringify(v)); } catch (e) {} },
};
function lpLoadCfg() {
  const c = { ...LP_DEF, ...lpStore.get("cfg", {}) };
  c.rhythm = { ...LP_DEF.rhythm, ...(c.rhythm || {}) };
  c.bnc = { ...LP_DEF.bnc, ...(c.bnc || {}) };
  c.tracks = Array.from({ length: 5 }, (_, i) => ({ ...LP_TRACK_DEF, ...((c.tracks || [])[i] || {}) }));
  return c;
}
function lpLoadFx() {
  const f = lpStore.get("fx", null), mk = (side) => LP_BANKS[side].map((b, bi) => b.map((type, si) => {
    const old = f && f[side] && f[side][bi] && f[side][bi][si];
    const ty = old && LFX[old.type] ? old.type : type;
    return { type: ty, p: (old && old.type === ty && old.p) || {}, mode: (old && old.mode) || LFX[ty].mode || "toggle" };
  }));
  return { in: mk("in"), tr: mk("tr") };
}

/* ================================================================== KEYS AND MIDI */
const LP_FN = [];
for (let i = 0; i < 5; i++) LP_FN.push({ id: "rp" + (i + 1), label: `TRK${i + 1} REC/PLAY`, key: "Digit" + (i + 1), down: () => LP.recPlay(i) });
for (let i = 0; i < 5; i++) LP_FN.push({ id: "stop" + (i + 1), label: `TRK${i + 1} STOP`, key: ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT"][i], down: () => LP.stopDown(i), up: () => LP.stopUp(i) });
for (let i = 0; i < 5; i++) LP_FN.push({ id: "clear" + (i + 1), label: `TRK${i + 1} CLEAR`, key: "", down: () => LP.clear(i) });
for (let s = 0; s < 4; s++) LP_FN.push({ id: "ifx" + "ABCD"[s], label: `INPUT FX ${"ABCD"[s]}`, key: ["KeyA", "KeyS", "KeyD", "KeyF"][s], down: () => LP.fxDown("in", s), up: () => LP.fxUp("in", s) });
for (let s = 0; s < 4; s++) LP_FN.push({ id: "tfx" + "ABCD"[s], label: `TRACK FX ${"ABCD"[s]}`, key: ["KeyZ", "KeyX", "KeyC", "KeyV"][s], down: () => LP.fxDown("tr", s), up: () => LP.fxUp("tr", s) });
LP_FN.push({ id: "all", label: "ALL START/STOP", key: "Space", down: () => LP.all() });
LP_FN.push({ id: "undo", label: "UNDO/REDO", key: "KeyU", down: () => LP.undo() });
LP_FN.push({ id: "rhythm", label: "RHYTHM START/STOP", key: "KeyB", down: () => LP.rhythmToggle() });
LP_FN.push({ id: "tap", label: "TAP TEMPO", key: "KeyG", down: () => LP.tap() });
LP_FN.push({ id: "inbank", label: "INPUT FX BANK", key: "", down: () => LP.bank("in", 1) });
LP_FN.push({ id: "trbank", label: "TRACK FX BANK", key: "", down: () => LP.bank("tr", 1) });
for (let b = 0; b < 4; b++) LP_FN.push({ id: "inbank" + (b + 1), label: `INPUT FX BANK ${b + 1}`, key: "", down: () => LP.bankSet("in", b) });
for (let b = 0; b < 4; b++) LP_FN.push({ id: "trbank" + (b + 1), label: `TRACK FX BANK ${b + 1}`, key: "", down: () => LP.bankSet("tr", b) });
for (let i = 0; i < 5; i++) LP_FN.push({ id: "trfx" + (i + 1), label: `TRK${i + 1} FX ON/OFF`, key: "", down: () => LP.trackFx(i) });
LP_FN.push({ id: "bounce", label: "BOUNCE", key: "KeyN", down: () => LP.bounce() });
LP_FN.push({ id: "memnext", label: "MEMORY +", key: "", down: () => LP.memStep(1) });
LP_FN.push({ id: "memprev", label: "MEMORY -", key: "", down: () => LP.memStep(-1) });
/* the key and the MIDI pad a function is on now, for the hints and the assign window */
function lpKeyOf(id) { const f = LP_FN.find((x) => x.id === id), a = LP.assign[id] || {}; return f ? ("key" in a ? a.key : f.key) : ""; }
function lpHint(id) { const k = lpKeyOf(id), m = (LP.assign[id] || {}).midi; return [k ? keyName(k) : "", m ? m.toUpperCase() : ""].filter(Boolean).join(" · ") || "no key"; }
const keyName = (code) => !code ? "—" : code.replace(/^Key|^Digit/, "").replace("Space", "SPACE").replace("Arrow", "").replace("Numpad", "NUM").toUpperCase();


/* ================================================================== BOUNCE MIX
   Mixes loops as they are heard: each one at its level and pan, reversed or at half or double speed,
   lined up on the bar. The result is as many measures as the longest one; shorter loops repeat. */
function lpBounceMix(list, bpm, beats, sr) {
  const spm = (sr * 60 * beats) / bpm, synced = list.filter((x) => !x.free && x.n > 0);
  let N = 0, anchor = 0, len;
  if (synced.length) {
    let best = synced[0];
    for (const x of synced) { const m = x.n / x.speed; if (m > N + 1e-9) { N = m; best = x; } }
    N = Math.max(1, Math.ceil(N - 1e-6)); anchor = best.anchor || 0; len = Math.round(N * spm);
  } else len = Math.max(...list.map((x) => Math.round(x.L.length / x.speed)));
  const L = new Float32Array(len), R = new Float32Array(len);
  for (const x of list) {
    const n = x.L.length; if (!n) continue;
    const per = x.free || !x.n ? n / x.speed : (x.n / x.speed) * spm; // samples of mix per pass of this loop
    const off = x.free || !x.n ? 0 : (((anchor - (x.anchor || 0)) * x.speed) / x.n % 1 + 1) % 1; // where it is at the bar the mix starts on
    for (let k = 0; k < len; k++) {
      const ph = off + k / per;
      if (x.oneShot && ph - off >= 1) break;
      let pos = (ph % 1) * n;
      if (x.reverse) pos = n - 1 - pos;
      const i0 = Math.max(0, Math.min(n - 1, Math.floor(pos))), i1 = Math.min(n - 1, i0 + 1), f = pos - Math.floor(pos);
      L[k] += (x.L[i0] + (x.L[i1] - x.L[i0]) * f) * x.gl;
      R[k] += (x.R[i0] + (x.R[i1] - x.R[i0]) * f) * x.gr;
    }
  }
  let peak = 0; for (let k = 0; k < len; k++) peak = Math.max(peak, Math.abs(L[k]), Math.abs(R[k]));
  if (peak > 0.98) { const g = 0.98 / peak; for (let k = 0; k < len; k++) { L[k] *= g; R[k] *= g; } }
  return { L, R, n: synced.length ? N : 0, anchor };
}

/* ================================================================== THE LOOPER */
const LP = {
  cfg: lpLoadCfg(), fx: lpLoadFx(), assign: lpStore.get("assign", {}),
  node: null, st: null, last: 0, sel: 0, page: { kind: "home", sub: 0 }, fxSel: { in: 0, tr: 0 }, flash: null, taps: [], held: {}, learn: null, waiters: {}, memList: null,
  env: { bpm: () => LP.cfg.bpm },
  save() { clearTimeout(this._sv); this._sv = setTimeout(() => { lpStore.set("cfg", this.cfg); lpStore.set("fx", this.fx); }, 300); },
  say(text, ms = 1600) { this.flash = { text, until: performance.now() + ms }; },
  usingMic() { return !!(this.node && this.awake); },

  /* ---------- sound ---------- */
  async start() {
    const ctx = E.ctx; E.resume();
    if (!this.node) {
      if (!this.modLoaded) { await ctx.audioWorklet.addModule("js/looperproc.js"); this.modLoaded = true; }
      const node = this.node = new AudioWorkletNode(ctx, "looper", { numberOfInputs: 1, numberOfOutputs: 6, outputChannelCount: [2, 2, 2, 2, 2, 2], channelCount: 2, channelCountMode: "explicit", channelInterpretation: "speakers" });
      const g = () => ctx.createGain();
      this.mix = g(); this.outG = g(); this.mix.connect(this.outG); this.outG.connect(E.G.out);
      this.inG = g(); this.monG = g(); this.inG.connect(node); this.monG.connect(this.mix);
      this.songTap = g(); this.songTap.gain.value = 0; this.songTap.connect(node);
      this.banks = {};
      for (const side of ["in", "tr"]) {
        const slots = [0, 1, 2, 3].map(() => new LoopSlot(ctx));
        for (let i = 0; i < 3; i++) slots[i].out.connect(slots[i + 1].in);
        this.banks[side] = { slots, in: slots[0].in, out: slots[3].out };
      }
      this.banks.in.out.connect(this.inG); this.banks.in.out.connect(this.monG);
      this.banks.tr.out.connect(this.mix);
      this.trk = [];
      for (let i = 0; i < 5; i++) {
        const lev = g(), pan = ctx.createStereoPanner(), dry = g(), send = g();
        node.connect(lev, i); lev.connect(pan); pan.connect(dry); pan.connect(send); dry.connect(this.mix); send.connect(this.banks.tr.in);
        this.trk.push({ lev, pan, dry, send });
      }
      this.rhG = g(); node.connect(this.rhG, 5); this.rhG.connect(this.mix);
      node.port.onmessage = (e) => this.onMsg(e.data);
      this.loadBank("in"); this.loadBank("tr");
      this.sendCfg();
      for (let i = 0; i < 5; i++) { this.sendTrack(i); this.applyMix(i); }
      node.port.postMessage({ t: "rhythm", pat: this.cfg.rhythm.pat, kit: this.cfg.rhythm.kit });
    }
    this.applyIO();
    await this.wake();
  },
  async wake() {
    this.awake = true;
    if (this.cfg.source !== "song") {
      try { await Mic.open(); } catch (e) { this.micErr = e.message; this.say("NO MICROPHONE", 3000); toast("The microphone could not be opened: " + e.message, true); }
    }
    this.linkMic();
    this.sendCfg();
  },
  linkMic() {
    if (this.micLinked && this.micLinked !== Mic.gain) { try { this.micLinked.disconnect(this.banks.in.in); } catch (e) {} this.micLinked = null; }
    const want = this.awake && this.cfg.source !== "song" && Mic.gain;
    if (want && this.micLinked !== Mic.gain) { Mic.gain.connect(this.banks.in.in); this.micLinked = Mic.gain; this.micErr = null; }
    if (!want && this.micLinked) { try { this.micLinked.disconnect(this.banks.in.in); } catch (e) {} this.micLinked = null; }
    // the looper has its own monitor (after the input effects): mute the plain one while it listens
    if (Mic.mon) { const c = Mic.cfg(); Mic.mon.gain.setTargetAtTime(this.awake ? 0 : c.monitor ? c.monVol : 0, E.ctx.currentTime, 0.02); }
  },
  sleep() {
    if (!this.node) return;
    this.node.port.postMessage({ t: "all", b: "stop" });
    for (const side of ["in", "tr"]) this.banks[side].slots.forEach((s) => s.setOn(false));
    this.awake = false; this.linkMic();
    if (!Mic.recording && !AudioCfg.get().monitor && !WM.isOpen("voicelive") && !WM.isOpen("recorder")) Mic.close();
  },
  latency() {
    const ctx = E.ctx;
    let s = (ctx.baseLatency || 0) + (ctx.outputLatency || 0);
    if (Mic.asioIn && E.asio) s = (E.asio.info.total_ms || 10) / 1000 + (E.asio.info.in_ms || 3) / 1000 + Math.max(256, (E.asio.info.block || 256) * 2) / ctx.sampleRate;
    else try { s += (Mic.stream && Mic.stream.getAudioTracks()[0].getSettings().latency) || 0.01; } catch (e) { s += 0.01; }
    if (this.cfg.latMode !== "auto") s = 0;
    return Math.max(0, s + (this.cfg.latMs || 0) / 1000);
  },
  sendCfg() {
    if (!this.node) return;
    const c = this.cfg;
    this.node.port.postMessage({ t: "cfg", bpm: c.bpm, beats: c.beats, quant: c.quant, recAction: c.recAction, firstSetsTempo: c.firstSetsTempo, countIn: c.countIn, lat: Math.round(this.latency() * E.ctx.sampleRate) });
  },
  sendTrack(i) { if (!this.node) return; const t = this.cfg.tracks[i], set = {}; for (const k of LP_TRACK_KEYS) set[k] = t[k]; this.node.port.postMessage({ t: "trk", i, set }); },
  applyMix(i) {
    if (!this.trk) return;
    const t = this.cfg.tracks[i], n = this.trk[i], now = E.ctx.currentTime;
    n.lev.gain.setTargetAtTime(dbLin(t.level), now, 0.015); n.pan.pan.setTargetAtTime(t.pan, now, 0.015);
    n.dry.gain.setTargetAtTime(t.fx ? 0 : 1, now, 0.006); n.send.gain.setTargetAtTime(t.fx ? 1 : 0, now, 0.006);
  },
  tapSong() {
    // the song's master bus is rebuilt when a song loads, so follow it
    const src = E.G && E.G.ins && E.G.ins[0] && E.G.ins[0].output;
    if (src === this.tapSrc) return;
    if (this.tapSrc) { try { this.tapSrc.disconnect(this.songTap); } catch (e) {} }
    this.tapSrc = src || null;
    if (src) { try { src.connect(this.songTap); } catch (e) { this.tapSrc = null; } }
  },
  applyIO() {
    if (!this.node) return;
    this.tapSong();
    const c = this.cfg, now = E.ctx.currentTime;
    this.inG.gain.setTargetAtTime(dbLin(c.inLevel), now, 0.015);
    this.monG.gain.setTargetAtTime(c.monitor ? dbLin(c.inLevel) : 0, now, 0.015);
    this.outG.gain.setTargetAtTime(dbLin(c.out), now, 0.015);
    this.rhG.gain.setTargetAtTime(dbLin(c.rhythm.level), now, 0.015);
    this.songTap.gain.setTargetAtTime(c.source === "mic" ? 0 : 1, now, 0.015);
    this.linkMic();
  },
  loadBank(side) {
    if (!this.banks) return;
    const b = this.fx[side][this.cfg[side === "in" ? "inBank" : "trBank"]];
    this.banks[side].slots.forEach((s, i) => { s.on = false; s.setFx(b[i].type, b[i].p); });
  },
  slotCfg(side, s) { return this.fx[side][this.cfg[side === "in" ? "inBank" : "trBank"]][s]; },

  /* ---------- messages from the audio thread ---------- */
  onMsg(m) {
    if (m.t === "st") {
      this.st = m;
      if (this.cfg.source !== "mic") this.tapSong();
      // the looper's own monitor carries the voice through the input effects; keep the plain one quiet so it isn't heard twice
      if (this.awake && Mic.mon && Mic.mon.gain.value > 0.001) Mic.mon.gain.setTargetAtTime(0, E.ctx.currentTime, 0.02);
      if (this.awake && this.micLinked !== Mic.gain) this.linkMic();
      if (this.awake && !Mic.gain && this.cfg.source !== "song" && !this._reopen) { this._reopen = true; Mic.open().catch(() => {}).finally(() => { this._reopen = false; this.linkMic(); }); }
    } else if (m.t === "tempo") {
      this.cfg.bpm = Math.round(m.bpm * 100) / 100; this.save(); this.say(`TEMPO ${this.cfg.bpm.toFixed(1)}`);
      this.retempoFx();
    } else if (m.t === "data") { const w = this.waiters[m.id]; if (w) { delete this.waiters[m.id]; w(m); } }
  },
  retempoFx() { if (this.banks) for (const side of ["in", "tr"]) for (const s of this.banks[side].slots) if (s.fx) s.fx.set(s.fx.p); },
  get(i) { return new Promise((res) => { const id = uid(); this.waiters[id] = res; this.node.port.postMessage({ t: "get", i, id }); }); },
  tstate(i) { return (this.st && this.st.tracks[i]) || { st: "empty", pos: 0, wait: "" }; },

  /* ---------- buttons ---------- */
  async ready() { if (!this.node || !this.awake) await this.start(); return !!this.node; },
  async recPlay(i) {
    if (!(await this.ready())) return;
    this.last = i; this.sel = i;
    if (this.tstate(i).st === "empty" && this.cfg.source !== "song" && !Mic.gain) { this.say("NO MICROPHONE"); return; }
    this.node.port.postMessage({ t: "btn", i, b: "rp" });
  },
  stopDown(i) {
    if (!this.node) return;
    this.last = i;
    this.node.port.postMessage({ t: "btn", i, b: "stop" });
    clearTimeout(this.held["s" + i]);
    this.held["s" + i] = setTimeout(() => { this.clear(i); }, 1500);
  },
  stopUp(i) { clearTimeout(this.held["s" + i]); },
  clear(i) {
    if (!this.node) return;
    if (this.tstate(i).st === "empty") { this.say(`TRACK ${i + 1} IS EMPTY`); return; }
    this.last = i; this.node.port.postMessage({ t: "btn", i, b: "clear" }); this.say(`TRACK ${i + 1} CLEARED · UNDO BRINGS IT BACK`, 2200);
  },
  /* mix the chosen tracks into one, as they sound now (level, pan, reverse, speed), and empty the others */
  async bounce(opts) {
    if (!(await this.ready())) return false;
    const b = { ...this.cfg.bnc, ...(opts || {}) }, dst = b.dst, src = [0, 1, 2, 3, 4].filter((i) => b.src[i] && i !== dst);
    const states = [0, 1, 2, 3, 4].map((i) => this.tstate(i));
    if ([...src, dst].some((i) => states[i].st === "rec" || states[i].st === "dub")) { this.say("STOP RECORDING FIRST"); return false; }
    const list = [];
    for (const i of [...src, dst]) {
      const d = await this.get(i);
      if (d.empty) continue;
      const T = this.cfg.tracks[i], g = dbLin(T.level), pan = T.pan || 0;
      list.push({ i, L: d.L, R: d.R, n: d.n, anchor: d.anchor, free: d.free, reverse: !!T.reverse, speed: T.speed || 1, oneShot: !!T.oneShot, gl: g * (pan > 0 ? 1 - pan : 1), gr: g * (pan < 0 ? 1 + pan : 1) });
    }
    if (!list.some((x) => x.i !== dst)) { this.say("NOTHING TO BOUNCE"); return false; }
    const mix = lpBounceMix(list, this.cfg.bpm, this.cfg.beats, E.ctx.sampleRate);
    const clearSrc = b.clear ? src.filter((i) => states[i].st !== "empty") : [];
    this.node.port.postMessage({ t: "bounceSet", dst, src: clearSrc, L: mix.L, R: mix.R, n: mix.n, anchor: mix.anchor }, [mix.L.buffer, mix.R.buffer]);
    Object.assign(this.cfg.tracks[dst], { level: 0, pan: 0, reverse: false, speed: 1, oneShot: false });
    this.sendTrack(dst); this.applyMix(dst); this.save();
    this.last = dst;
    this.say(`BOUNCED TO TRACK ${dst + 1}`, 2200);
    return true;
  },
  undo() { if (!this.node) return; const s = this.tstate(this.last); this.node.port.postMessage({ t: "btn", i: this.last, b: "undo" }); this.say(`TRACK ${this.last + 1} ${s.redo ? "REDO" : "UNDO"}`); },
  async all() { if (!(await this.ready())) return; this.node.port.postMessage({ t: "all" }); },
  async rhythmToggle() { if (!(await this.ready())) return; this.node.port.postMessage({ t: "rhythm", toggle: true }); },
  tap() {
    const now = performance.now();
    this.taps = this.taps.filter((t) => now - t < 2500); this.taps.push(now);
    if (this.taps.length >= 2) {
      const d = (this.taps[this.taps.length - 1] - this.taps[0]) / (this.taps.length - 1);
      this.setTempo(60000 / d);
    } else this.say("TAP…");
  },
  setTempo(bpm) {
    this.cfg.bpm = Math.round(clamp(bpm, 40, 250) * 10) / 10; this.save();
    if (this.node) this.node.port.postMessage({ t: "tempo", bpm: this.cfg.bpm });
    this.say(`TEMPO ${this.cfg.bpm.toFixed(1)}`); this.retempoFx();
  },
  async fxDown(side, s) {
    if (!(await this.ready())) return;
    this.fxSel[side] = s;
    const sl = this.banks[side].slots[s], c = this.slotCfg(side, s);
    if (c.mode === "moment") sl.setOn(true); else sl.setOn(!sl.on);
    if (this.page.kind === "fx" && this.page.side === side) { this.page.slot = s; }
  },
  fxUp(side, s) { if (!this.banks) return; if (this.slotCfg(side, s).mode === "moment") this.banks[side].slots[s].setOn(false); },
  bank(side, d) {
    const k = side === "in" ? "inBank" : "trBank";
    this.cfg[k] = (this.cfg[k] + d + 4) % 4; this.save(); this.loadBank(side);
    this.say(`${side === "in" ? "INPUT" : "TRACK"} FX BANK ${this.cfg[k] + 1}`);
  },
  bankSet(side, b) {
    const k = side === "in" ? "inBank" : "trBank";
    if (this.cfg[k] === b) return;
    this.cfg[k] = b; this.save(); this.loadBank(side);
    this.say(`${side === "in" ? "INPUT" : "TRACK"} FX BANK ${b + 1}`);
  },
  trackFx(i) { const t = this.cfg.tracks[i]; t.fx = !t.fx; this.applyMix(i); this.save(); },
  memStep(d) { this.cfg.mem = ((this.cfg.mem - 1 + d + 99) % 99) + 1; this.save(); this.say(`MEMORY ${String(this.cfg.mem).padStart(2, "0")}`); },

  /* ---------- keys and MIDI ---------- */
  fnFor(kind, code) {
    if (!code) return null; // a function with no key must never answer a key without a code (a volume wheel or a media key)
    for (const f of LP_FN) { const a = this.assign[f.id] || {}; const key = "key" in a ? a.key : f.key; if (kind === "key" ? key === code : a.midi === code) return f; }
    return null;
  },
  keyDown(e) {
    if (e.ctrlKey || e.metaKey || e.altKey || e.target.closest?.("input,textarea,select") || isSystemKey(e)) return false;
    if (this.learn) { if (e.code === "Escape") { this.learn = null; lpRefresh(); return true; } if (this.learnKind === "midi") return true; this.setAssign(this.learn, { key: e.code }); return true; }
    if (e.shiftKey && /^Digit[1-5]$/.test(e.code)) { if (!e.repeat) this.clear(+e.code.slice(5) - 1); return true; }
    const f = this.fnFor("key", e.code);
    if (!f) return false;
    if (!e.repeat) f.down();
    return true;
  },
  keyUp(e) { if (isSystemKey(e)) return false; const f = this.fnFor("key", e.code); if (f) { f.up && f.up(); return true; } return false; },
  midi([st, a, b]) {
    const c = st & 0xf0, ch = st & 0x0f;
    let code = null, on = false;
    if (c === 0x90 || c === 0x80) { code = `note:${ch}:${a}`; on = c === 0x90 && b > 0; }
    else if (c === 0xb0) { if (a === 1 || a === 7) return false; code = `cc:${ch}:${a}`; on = b >= 64; } // the mod wheel and volume knob turn, they are never pads or pedals
    else return false;
    if (this.learn && on && this.learnKind !== "key") { this.setAssign(this.learn, { midi: code }); return true; }
    if (!WM.isOpen("looper")) return false;
    const f = this.fnFor("midi", code);
    if (!f) return false;
    const k = "m" + code;
    if (on && !this.held[k]) { this.held[k] = true; f.down(); }
    else if (!on && this.held[k]) { this.held[k] = false; f.up && f.up(); }
    return true;
  },
  setAssign(id, v) {
    const f = LP_FN.find((x) => x.id === id), a = { ...(this.assign[id] || {}) };
    if ("key" in v) { for (const g of LP_FN) if (g.id !== id && this.fnFor("key", v.key) === g) this.assign[g.id] = { ...(this.assign[g.id] || {}), key: "" }; a.key = v.key; }
    if ("midi" in v) { for (const g of LP_FN) if ((this.assign[g.id] || {}).midi === v.midi) delete this.assign[g.id].midi; a.midi = v.midi; }
    this.assign[id] = a; this.learn = null; lpStore.set("assign", this.assign);
    this.say(`${f.label}: ${v.key ? keyName(v.key) : v.midi.toUpperCase()}`);
    lpRefresh();
  },
  unassign(id, what) {
    const a = { ...(this.assign[id] || {}) };
    if (what === "key") a.key = ""; else delete a.midi;
    this.assign[id] = a; lpStore.set("assign", this.assign); lpRefresh();
  },
  resetAssign() { this.assign = {}; this.learn = null; lpStore.set("assign", this.assign); lpRefresh(); this.say("KEYS & MIDI RESET"); },

  /* ---------- memories ---------- */
  async memories() { try { this.memList = (await api("GET", "/api/looper/memories")).memories; } catch (e) { this.memList = []; } return this.memList; },
  memInfo(n) { return (this.memList || []).find((m) => m.n === n); },
  async memSave(n) {
    if (!(await this.ready())) return;
    const fd = new FormData(), sr = E.ctx.sampleRate, tracks = [];
    for (let i = 0; i < 5; i++) {
      const d = await this.get(i);
      tracks.push(d.empty ? null : { n: d.n, anchor: d.anchor, recBpm: d.recBpm, free: d.free });
      if (!d.empty) fd.append(`track${i + 1}`, encodeWav([d.L, d.R], sr, 32), `track${i + 1}.wav`);
    }
    const old = this.memInfo(n);
    const meta = { name: (old && old.name) || `MEMORY ${String(n).padStart(2, "0")}`, bpm: this.cfg.bpm, beats: this.cfg.beats, sr, tracks, settings: this.cfg.tracks, fx: this.fx, inBank: this.cfg.inBank, trBank: this.cfg.trBank, rhythm: this.cfg.rhythm };
    fd.append("meta", JSON.stringify(meta));
    const r = await fetch(`/api/looper/memory/${n}`, { method: "PUT", body: fd });
    if (!r.ok) { toast("The memory could not be saved.", true); return; }
    await this.memories(); this.say(`SAVED TO M${String(n).padStart(2, "0")}`);
  },
  async memLoad(n) {
    if (!(await this.ready())) return;
    let meta;
    try { meta = await api("GET", `/api/looper/memory/${n}`); } catch (e) { this.say("EMPTY MEMORY"); return; }
    this.node.port.postMessage({ t: "all", b: "stop" });
    this.node.port.postMessage({ t: "clearAll" });
    Object.assign(this.cfg, { bpm: meta.bpm || this.cfg.bpm, beats: meta.beats || this.cfg.beats, mem: n });
    if (meta.settings) this.cfg.tracks = meta.settings.map((t) => ({ ...LP_TRACK_DEF, ...t }));
    if (meta.rhythm) this.cfg.rhythm = { ...LP_DEF.rhythm, ...meta.rhythm };
    if (meta.fx && meta.fx.in && meta.fx.tr) { this.fx = meta.fx; this.cfg.inBank = meta.inBank || 0; this.cfg.trBank = meta.trBank || 0; this.loadBank("in"); this.loadBank("tr"); }
    this.sendCfg(); this.node.port.postMessage({ t: "tempo", bpm: this.cfg.bpm });
    this.node.port.postMessage({ t: "rhythm", pat: this.cfg.rhythm.pat, kit: this.cfg.rhythm.kit, on: false });
    for (let i = 0; i < 5; i++) {
      this.sendTrack(i); this.applyMix(i);
      const tk = (meta.tracks || [])[i];
      if (!tk) continue;
      try {
        const ab = await (await fetch(`/api/looper/memory/${n}/track/${i + 1}`)).arrayBuffer();
        const buf = await E.ctx.decodeAudioData(ab);
        const L = buf.getChannelData(0).slice(), R = (buf.numberOfChannels > 1 ? buf.getChannelData(1) : buf.getChannelData(0)).slice();
        const set = {}; for (const k of LP_TRACK_KEYS) set[k] = this.cfg.tracks[i][k];
        this.node.port.postMessage({ t: "load", i, L, R, n: tk.n, anchor: tk.anchor, recBpm: tk.recBpm, free: tk.free, set }, [L.buffer, R.buffer]);
      } catch (e) { toast(`Track ${i + 1} of this memory could not be read.`, true); }
    }
    this.applyIO(); this.save();
    this.say(`LOADED M${String(n).padStart(2, "0")}`);
  },
  async memClear(n) {
    if ((await choose("Clear memory", `Clear memory ${n}? Its loops are deleted from your computer.`, [{ label: "Cancel", value: null }, { label: "Clear", value: "y", cls: "danger" }])) !== "y") return;
    await api("DELETE", `/api/looper/memory/${n}`); await this.memories(); this.say(`M${String(n).padStart(2, "0")} CLEARED`);
  },
  async memRename(n) {
    const info = this.memInfo(n);
    if (!info) { this.say("SAVE IT FIRST"); return; }
    const name = await ask("Memory name", info.name || "", "Up to 16 letters");
    if (name == null) return;
    await api("PUT", `/api/looper/memory/${n}/name`, { name: String(name).slice(0, 16).toUpperCase() }); await this.memories();
  },
  async toPlaylist() {
    if (!(await this.ready())) return;
    if (!S.d) { toast("Open a song first.", true); return; }
    let n = 0;
    for (let i = 0; i < 5; i++) {
      const d = await this.get(i);
      if (d.empty) continue;
      const fd = new FormData(); fd.append("file", encodeWav([d.L, d.R], E.ctx.sampleRate, 24), `Loop ${i + 1}.wav`);
      try { const r = await api("POST", "/api/media/upload", null, fd); await addAudioClip(r.src, `Loop ${i + 1}`, 0, firstFreeTrack()); n++; }
      catch (e) { toast(`Loop ${i + 1} could not be added: ${e.message}`, true); }
    }
    this.say(n ? `${n} LOOP${n > 1 ? "S" : ""} SENT` : "NO LOOPS");
    if (n && Math.abs(Number(S.d.bpm) - this.cfg.bpm) > 0.05) toast(`The loops are at ${this.cfg.bpm.toFixed(1)} BPM and the song at ${S.d.bpm}. Set the song to ${this.cfg.bpm.toFixed(1)} to line them up.`);
  },
};
window.Looper = LP;
function looperKeyDown(e) { return WM.focused === "looper" || LP.learn ? LP.keyDown(e) : false; }
function looperKeyUp(e) { return WM.focused === "looper" || Object.values(LP.held).some(Boolean) ? LP.keyUp(e) : false; }

/* ================================================================== THE SCREEN (pages for the 4 knobs under it) */
const lpOpt = (label, get, set, opts, labels) => ({ label, val: () => { const i = opts.indexOf(get()); return labels ? labels[Math.max(0, i)] : String(get()); }, step: (d) => { const i = Math.max(0, opts.indexOf(get())); set(opts[clamp(i + d, 0, opts.length - 1)]); } });
const lpNum = (label, get, set, min, max, st, fmt) => ({ label, val: () => (fmt ? fmt(get()) : String(get())), step: (d, fine) => set(clamp(Math.round((get() + d * st * (fine ? 0.1 : 1)) / (st * 0.1)) * st * 0.1, min, max)) });
const ONOFF = [false, true], ONOFFL = ["OFF", "ON"];
function lpFxParam(side, slot, def) {
  const c = () => LP.slotCfg(side, slot), get = () => (c().p[def.k] ?? lfxDefaults(c().type)[def.k]);
  const set = (v) => { c().p[def.k] = v; const sl = LP.banks && LP.banks[side].slots[slot]; if (sl && sl.fx) sl.fx.set({ ...lfxDefaults(c().type), ...c().p }); LP.save(); };
  const short = def.label.toUpperCase().slice(0, 9);
  if (def.kind === "select") return lpOpt(short, get, set, def.opts, def.labels ? def.labels.map((x) => String(x).toUpperCase()) : def.opts.map((x) => String(x).toUpperCase()));
  if (def.kind === "toggle") return lpOpt(short, () => (get() ? 1 : 0), set, [0, 1], ONOFFL);
  const fmt = def.fmt || ((v) => (Math.abs(v) >= 100 ? Math.round(v) : Math.abs(v) >= 10 ? v.toFixed(1) : v.toFixed(2)) + (def.unit ? " " + def.unit : ""));
  if (def.log) return { label: short, val: () => fmt(get()), step: (d, fine) => set(clamp(get() * Math.pow(fine ? 1.005 : 1.04, d), def.min, def.max)) };
  return lpNum(short, get, set, def.min, def.max, def.step || (def.max - def.min) / 50, fmt);
}
const LP_MENU = [["MEMORY", "mem"], ["REC / PLAY SETUP", "sys"], ["INPUT / OUTPUT", "io"], ["RHYTHM", "rhythm"], ["KEYS & MIDI", "ctl"], ["BOUNCE TRACKS", "bounce"], ["SEND LOOPS TO PLAYLIST", "export"], ["CLEAR ALL TRACKS", "clearall"]];
function lpPage() {
  const P = LP.page, c = LP.cfg, T = c.tracks[LP.sel], i = LP.sel;
  const tset = (k) => (v) => { T[k] = v; LP.sendTrack(i); LP.applyMix(i); LP.save(); };
  const cset = (k, then) => (v) => { c[k] = v; LP.save(); (then || (() => LP.sendCfg()))(); };
  switch (P.kind) {
    case "track": {
      const pages = [
        ["PLAY", [lpOpt("REVERSE", () => T.reverse, tset("reverse"), ONOFF, ONOFFL), lpOpt("1 SHOT", () => T.oneShot, tset("oneShot"), ONOFF, ONOFFL), lpOpt("SPEED", () => T.speed, tset("speed"), [0.5, 1, 2], ["HALF", "NORMAL", "DOUBLE"]), lpOpt("LOOP SYNC", () => T.sync, tset("sync"), ONOFF, ONOFFL)]],
        ["REC", [lpOpt("DUB MODE", () => T.dubMode, tset("dubMode"), ["over", "replace"], ["OVERDUB", "REPLACE"]), lpOpt("MEASURE", () => T.measures, tset("measures"), [0, 1, 2, 3, 4, 6, 8, 12, 16], ["AUTO", "1", "2", "3", "4", "6", "8", "12", "16"]), lpOpt("BOUNCE IN", () => T.bounce, tset("bounce"), ONOFF, ONOFFL), lpNum("DUB KEEP", () => T.fb, tset("fb"), 0, 1, 0.05, (v) => Math.round(v * 100) + "%")]],
        ["START / STOP", [lpOpt("START", () => T.startMode, tset("startMode"), ["imm", "fade"], ["IMMEDIATE", "FADE IN"]), lpOpt("STOP", () => T.stopMode, tset("stopMode"), ["imm", "fade", "loop"], ["IMMEDIATE", "FADE OUT", "LOOP END"]), lpNum("FADE IN", () => T.fadeIn, tset("fadeIn"), 0.1, 16, 0.1, (v) => v.toFixed(1) + " s"), lpNum("FADE OUT", () => T.fadeOut, tset("fadeOut"), 0.1, 16, 0.1, (v) => v.toFixed(1) + " s")]],
        ["MIX", [lpNum("LEVEL", () => T.level, tset("level"), -60, 6, 0.5, (v) => (v <= -60 ? "-INF" : v.toFixed(1) + " dB")), lpNum("PAN", () => T.pan, tset("pan"), -1, 1, 0.05, (v) => (Math.abs(v) < 0.01 ? "C" : (v < 0 ? "L" : "R") + Math.round(Math.abs(v) * 50))), lpOpt("TRACK FX", () => T.fx, tset("fx"), ONOFF, ONOFFL), lpOpt("INPUT", () => T.input, tset("input"), ONOFF, ["MUTE", "ON"])]],
      ];
      const pg = pages[P.sub % pages.length];
      return { title: `TRACK ${i + 1} · ${pg[0]}`, pages: pages.length, items: pg[1] };
    }
    case "fx": {
      const side = P.side, slot = P.slot ?? LP.fxSel[side], sc = LP.slotCfg(side, slot);
      const typeItem = { label: "TYPE", val: () => LFX[sc.type].lcd, step: (d) => { const k = LFX_KEYS[(LFX_KEYS.indexOf(sc.type) + d + LFX_KEYS.length) % LFX_KEYS.length]; sc.type = k; sc.p = {}; sc.mode = LFX[k].mode || sc.mode; const sl = LP.banks && LP.banks[side].slots[slot]; if (sl) sl.setFx(k, {}); LP.save(); } };
      const bankK = side === "in" ? "inBank" : "trBank";
      const first = [typeItem, lpOpt("SW MODE", () => sc.mode, (v) => { sc.mode = v; LP.save(); }, ["toggle", "moment"], ["TOGGLE", "MOMENT"]), { label: "BANK", val: () => String(c[bankK] + 1), step: (d) => LP.bank(side, d) }, { label: "SLOT", val: () => "ABCD"[slot], step: (d) => { P.slot = (slot + d + 4) % 4; LP.fxSel[side] = P.slot; } }];
      const defs = lfxDefs(sc.type).map((d) => lpFxParam(side, slot, d));
      const pages = [first]; for (let k = 0; k < defs.length; k += 4) pages.push(defs.slice(k, k + 4));
      return { title: `${side === "in" ? "INPUT" : "TRACK"} FX ${"ABCD"[slot]} · ${LFX[sc.type].lcd}`, pages: pages.length, items: pages[P.sub % pages.length] };
    }
    case "rhythm": {
      const r = c.rhythm, setR = (k) => (v) => { r[k] = v; LP.save(); if (LP.node) LP.node.port.postMessage({ t: "rhythm", [k]: v }); LP.applyIO(); };
      const pages = [[lpOpt("PATTERN", () => r.pat, setR("pat"), LP_PATTERN_NAMES.map((_, k) => k), LP_PATTERN_NAMES.map((x) => x.toUpperCase())), lpOpt("KIT", () => r.kit, setR("kit"), [0, 1, 2], ["STUDIO", "808", "TIGHT"]), lpNum("LEVEL", () => r.level, setR("level"), -60, 6, 0.5, (v) => (v <= -60 ? "-INF" : v.toFixed(1) + " dB")), lpOpt("COUNT-IN", () => c.countIn, cset("countIn"), ONOFF, ONOFFL)],
        [lpNum("TEMPO", () => c.bpm, (v) => LP.setTempo(v), 40, 250, 1, (v) => v.toFixed(1)), lpOpt("BEAT", () => c.beats, cset("beats"), [2, 3, 4, 5, 6, 7], ["2/4", "3/4", "4/4", "5/4", "6/4", "7/4"])]];
      return { title: "RHYTHM", pages: 2, items: pages[P.sub % 2] };
    }
    case "sys": return { title: "REC / PLAY SETUP", pages: 1, items: [lpOpt("QUANTIZE", () => c.quant, cset("quant"), ["off", "measure", "loop"], ["OFF", "MEASURE", "LOOP"]), lpOpt("AFTER REC", () => c.recAction, cset("recAction"), ["dub", "play"], ["OVERDUB", "PLAY"]), lpOpt("1ST LOOP", () => c.firstSetsTempo, cset("firstSetsTempo"), ONOFF, ["KEEP TEMPO", "SETS TEMPO"]), lpOpt("BEAT", () => c.beats, cset("beats"), [2, 3, 4, 5, 6, 7], ["2/4", "3/4", "4/4", "5/4", "6/4", "7/4"])] };
    case "io": {
      const io = (k) => cset(k, () => { LP.applyIO(); LP.sendCfg(); });
      const pages = [[lpOpt("SOURCE", () => c.source, io("source"), ["mic", "mix", "song"], ["MIC", "MIC + SONG", "SONG"]), lpOpt("MONITOR", () => c.monitor, io("monitor"), ONOFF, ONOFFL), lpOpt("LATENCY", () => c.latMode, io("latMode"), ["auto", "manual"], ["AUTO", "MANUAL"]), lpNum("OFFSET", () => c.latMs, io("latMs"), -50, 300, 1, (v) => `${Math.round(v)} ms`)],
        [lpNum("INPUT LVL", () => c.inLevel, io("inLevel"), -60, 12, 0.5, (v) => (v <= -60 ? "-INF" : v.toFixed(1) + " dB")), lpNum("OUTPUT LVL", () => c.out, io("out"), -60, 6, 0.5, (v) => (v <= -60 ? "-INF" : v.toFixed(1) + " dB")), { label: "LOOP DELAY", val: () => `${Math.round(LP.latency() * 1000)} ms`, step: () => {} }]];
      return { title: "INPUT / OUTPUT", pages: 2, items: pages[P.sub % 2] };
    }
    case "mem": {
      const n = c.mem, info = LP.memInfo(n);
      P.act = P.act || "load";
      return { title: "MEMORY", pages: 1, enter: () => ({ load: () => LP.memLoad(n), save: async () => { if (info && (await choose("Save memory", `Memory ${n} already holds loops. Replace them?`, [{ label: "Cancel", value: null }, { label: "Replace", value: "y", cls: "primary" }])) !== "y") return; LP.memSave(n); }, clear: () => LP.memClear(n), name: () => LP.memRename(n) })[P.act](),
        items: [{ label: "MEMORY", val: () => `M${String(n).padStart(2, "0")} ${info ? "●" : "○"}`, step: (d) => LP.memStep(d) }, lpOpt("ACTION", () => P.act, (v) => (P.act = v), ["load", "save", "name", "clear"], ["LOAD", "SAVE", "NAME", "CLEAR"]), { label: "NAME", val: () => (info ? info.name : "(EMPTY)"), step: () => {} }, { label: "LOOPS", val: () => (info ? (info.tracks || []).map((x) => x + 1).join(" ") || "-" : "-"), step: () => {} }] };
    }
    case "ctl": {
      P.fi = P.fi || 0; const f = LP_FN[P.fi], a = LP.assign[f.id] || {};
      return { title: "KEYS & MIDI", pages: 1, enter: () => { LP.learn = f.id; LP.learnKind = null; LP.say("PRESS A KEY OR MIDI PAD", 4000); },
        items: [{ label: "FUNCTION", val: () => f.label, step: (d) => (P.fi = (P.fi + d + LP_FN.length) % LP_FN.length) }, { label: "KEY", val: () => keyName("key" in a ? a.key : f.key), step: () => {} }, { label: "MIDI", val: () => (a.midi || "—").toUpperCase(), step: () => {} }, { label: "CLEAR", val: () => "TURN", step: () => { LP.assign[f.id] = { key: "" }; lpStore.set("assign", LP.assign); LP.say("CLEARED"); } }] };
    }
    case "menu": return { title: "MENU", pages: 1, list: LP_MENU.map((m) => m[0]), enter: () => { const k = LP_MENU[P.cur || 0][1]; if (k === "export") LP.toPlaylist(); else if (k === "clearall") lpClearAll(); else if (k === "ctl") lpAssignPop(); else if (k === "bounce") lpBouncePop(); else { if (k === "mem") LP.memories(); LP.page = { kind: k, sub: 0, back: "menu" }; } lpEncLabels(); },
      items: [{ label: "SELECT", val: () => "", step: (d) => (P.cur = clamp((P.cur || 0) + d, 0, LP_MENU.length - 1)) }] };
    default: return { title: "", pages: 1, items: [lpNum("TEMPO", () => c.bpm, (v) => LP.setTempo(v), 40, 250, 1, (v) => v.toFixed(1)), { label: "MEMORY", val: () => `M${String(c.mem).padStart(2, "0")}`, step: (d) => LP.memStep(d) }, lpOpt("RHYTHM", () => c.rhythm.pat, (v) => { c.rhythm.pat = v; LP.save(); if (LP.node) LP.node.port.postMessage({ t: "rhythm", pat: v }); }, LP_PATTERN_NAMES.map((_, k) => k), LP_PATTERN_NAMES.map((x) => x.toUpperCase())), lpNum("RHY LEVEL", () => c.rhythm.level, (v) => { c.rhythm.level = v; LP.save(); LP.applyIO(); }, -60, 6, 0.5, (v) => (v <= -60 ? "-INF" : v.toFixed(1) + " dB"))] };
  }
}
const LP_PATTERN_NAMES = ["Rock", "Pop", "Hip-hop", "Boom bap", "Trap", "House", "Funk", "Dembow", "Drum & bass", "Maqsoum", "Saidi", "Malfuf", "Ayoub", "Shuffle", "Metronome"];
async function lpClearAll() {
  if ((await choose("Clear all tracks", "Clear the loops on all five tracks? Saved memories stay as they are.", [{ label: "Cancel", value: null }, { label: "Clear all", value: "y", cls: "danger" }])) !== "y") return;
  if (LP.node) LP.node.port.postMessage({ t: "clearAll" }); LP.say("ALL CLEARED");
}
function lpGo(kind, extra) {
  const P = LP.page;
  if (P.kind === kind && (!extra || Object.entries(extra).every(([k, v]) => P[k] === v))) LP.page = { kind: "home", sub: 0 };
  else LP.page = { kind, sub: 0, ...(extra || {}) };
  if (kind === "mem") LP.memories();
  lpEncLabels();
}
function lpExit() { const b = LP.page.back; LP.learn = null; LP.page = { kind: b || "home", sub: 0 }; lpEncLabels(); }
function lpEncLabels() { const w = WM.wins.looper; if (!w) return; const pg = lpPage(); $$(".lp-enc", w.body).forEach((e, k) => { const it = pg.items[k]; e.querySelector("span").textContent = it ? it.label : ""; e.classList.toggle("off", !it); }); }

/* encoder: drag up and down or turn the wheel; each notch is one step (Shift for fine steps) */
function lpEncoder(k) {
  const el = h("div", { class: "lp-enc", tabindex: 0, "data-hint": "Drag or scroll to change the value on the screen above" }, h("i"), h("span", {}, ""));
  let acc = 0, y0 = 0;
  const turn = (d, fine) => { const it = lpPage().items[k]; if (it) { it.step(d, fine); el.style.setProperty("--rot", ((parseFloat(el.style.getPropertyValue("--rot")) || 0) + d * 15) + "deg"); } };
  el.addEventListener("pointerdown", (e) => { e.preventDefault(); el.setPointerCapture(e.pointerId); y0 = e.clientY; acc = 0; });
  el.addEventListener("pointermove", (e) => { if (!el.hasPointerCapture(e.pointerId)) return; acc += y0 - e.clientY; y0 = e.clientY; while (Math.abs(acc) >= 7) { const d = Math.sign(acc); acc -= d * 7; turn(d, e.shiftKey); } });
  el.addEventListener("wheel", (e) => { e.preventDefault(); turn(-Math.sign(e.deltaY), e.shiftKey); }, { passive: false });
  el.addEventListener("keydown", (e) => { if (e.key === "ArrowUp" || e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); turn(1, e.shiftKey); } if (e.key === "ArrowDown" || e.key === "ArrowLeft") { e.preventDefault(); e.stopPropagation(); turn(-1, e.shiftKey); } });
  return el;
}

/* ================================================================== THE PANEL */
const LP_COL = { rec: "#FF3B30", dub: "#FFB020", play: "#35D46A", stop: "#2F7A4A", empty: "#3A3E47" };
function lpPad(label, cls, down, up, hint, fn) {
  const b = h("button", { class: "lp-btn " + (cls || ""), "data-hint": hint || "" }, h("i", { class: "lp-led" }), h("b", {}, label));
  if (fn) { b.dataset.fn = fn; b.dataset.base = hint || label; b.dataset.hint = `${b.dataset.base} (${lpHint(fn)})`; }
  b.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; e.preventDefault(); b.setPointerCapture(e.pointerId); b.classList.add("down"); down && down(e); });
  const rel = () => { if (!b.classList.contains("down")) return; b.classList.remove("down"); up && up(); };
  b.addEventListener("pointerup", rel); b.addEventListener("pointercancel", rel);
  return b;
}
function renderLooper(body) {
  // built once: the panel updates itself every frame, so a redraw of all windows leaves it alone
  if (body.querySelector(".lp")) { lpEncLabels(); if (!LP.raf) LP.raf = requestAnimationFrame(lpPaint); return; }
  body.innerHTML = "";
  const c = LP.cfg;
  const fxCol = (side) => h("div", { class: "lp-fxcol" },
    h("div", { class: "lp-cap" }, side === "in" ? "INPUT FX" : "TRACK FX"),
    h("div", { class: "lp-fxrow" }, ...[0, 1, 2, 3].map((s) => {
      const b = lpPad("ABCD"[s], "lp-fx", () => LP.fxDown(side, s), () => LP.fxUp(side, s), `${side === "in" ? "Input" : "Track"} effect ${"ABCD"[s]} on and off. Right-click to edit it`, (side === "in" ? "ifx" : "tfx") + "ABCD"[s]);
      b.dataset.side = side; b.dataset.slot = s; b.append(h("small", { class: "lp-fxname" }, ""));
      b.addEventListener("contextmenu", (e) => { e.preventDefault(); LP.fxSel[side] = s; lpFxEdit(side, s); });
      return b;
    })),
    h("div", { class: "lp-fxrow lp-banks" }, ...[0, 1, 2, 3].map((k) => { const b = lpPad(String(k + 1), "lp-sm lp-bk", () => LP.bankSet(side, k), null, `${side === "in" ? "Input" : "Track"} effect bank ${k + 1}`, (side === "in" ? "inbank" : "trbank") + (k + 1)); b.dataset.side = side; b.dataset.bank = k; return b; })),
    h("div", { class: "lp-fxrow sm" }, lpPad("EDIT", "lp-sm lp-edit-" + side, () => lpFxEdit(side, LP.fxSel[side]), null, "Change the effect and its settings"), lpPad("SCREEN", "lp-sm", () => lpGo("fx", { side, slot: LP.fxSel[side] }), null, "Show the last effect pressed on the screen, to turn its settings with the four knobs")));
  const cv = h("canvas", { class: "lp-lcd", width: 640, height: 220 });
  const encs = [0, 1, 2, 3].map(lpEncoder);
  const nav = h("div", { class: "lp-nav" },
    lpPad("MENU", "lp-sm", () => lpGo("menu")), lpPad("◀", "lp-sm", () => { LP.page.sub = Math.max(0, (LP.page.sub || 0) - 1); lpEncLabels(); }, null, "Page back"), lpPad("▶", "lp-sm", () => { const pg = lpPage(); LP.page.sub = Math.min(pg.pages - 1, (LP.page.sub || 0) + 1); lpEncLabels(); }, null, "Next page"),
    lpPad("EXIT", "lp-sm", lpExit), lpPad("ENTER", "lp-sm lp-enter", () => { const pg = lpPage(); pg.enter && pg.enter(); }));
  const top = h("div", { class: "lp-top" },
    h("div", { class: "lp-sec lp-in" },
      h("div", { class: "lp-brand" }, h("b", {}, "MUSI-CO"), h("span", {}, "LOOPER 5")),
      h("div", { class: "lp-inrow" },
        knob({ label: "INPUT", min: -30, max: 12, value: c.inLevel, def: 0, unit: "dB", size: 44, onInput: (v) => { c.inLevel = v; LP.applyIO(); LP.save(); } }),
        h("div", { class: "lp-meter" }, h("i")),
        h("div", { class: "lp-col" }, lpPad("MON", "lp-sm lp-mon", () => { c.monitor = !c.monitor; LP.applyIO(); LP.save(); }, null, "Hear yourself through the input effects"), lpPad("MIC", "lp-sm lp-mic", () => LP.start(), null, "Open the microphone"))),
      fxCol("in")),
    h("div", { class: "lp-sec lp-mid" }, h("div", { class: "lp-bezel" }, cv), h("div", { class: "lp-encs" }, ...encs), nav),
    h("div", { class: "lp-sec lp-right" }, fxCol("tr"),
      h("div", { class: "lp-ctl" },
        h("div", { class: "lp-ctlcol" }, h("div", { class: "lp-cap" }, "RHYTHM"), lpPad("START/STOP", "lp-sm lp-rhy", () => LP.rhythmToggle(), null, "Rhythm start and stop", "rhythm"), lpPad("EDIT", "lp-sm", () => lpGo("rhythm"))),
        h("div", { class: "lp-ctlcol" }, h("div", { class: "lp-cap" }, "TEMPO"), lpPad("TAP", "lp-sm lp-tap", () => LP.tap(), null, "Tap the tempo", "tap"), lpPad("UNDO/REDO", "lp-sm lp-undo", () => LP.undo(), null, "Undo or redo the last recording, overdub, clear or bounce", "undo")),
        h("div", { class: "lp-ctlcol" }, h("div", { class: "lp-cap" }, "LOOPS"), lpPad("BOUNCE", "lp-sm lp-bnc", () => lpBouncePop(), null, "Mix tracks into one track and empty the others (the key plays the last bounce setup)", "bounce"), lpPad("KEYS & MIDI", "lp-sm lp-assign", () => lpAssignPop(), null, "Put every button on your own key or MIDI pad")),
        h("div", { class: "lp-ctlcol" }, h("div", { class: "lp-cap" }, "OUTPUT"), knob({ label: "LEVEL", min: -30, max: 6, value: c.out, def: 0, unit: "dB", size: 44, onInput: (v) => { c.out = v; LP.applyIO(); LP.save(); } }))),
      lpPad("ALL START / STOP", "lp-all", () => LP.all(), null, "Start or stop every track together", "all")));
  const strips = h("div", { class: "lp-tracks" }, ...[0, 1, 2, 3, 4].map((i) => {
    const T = c.tracks[i];
    const ring = h("canvas", { class: "lp-ring", width: 220, height: 220 });
    const rp = lpPad("", "lp-rp", () => LP.recPlay(i), null, `Record, overdub and play track ${i + 1}`, "rp" + (i + 1)); rp.append(h("em", {}, "REC/PLAY"));
    const st = lpPad("STOP", "lp-stop", () => LP.stopDown(i), () => LP.stopUp(i), `Stop track ${i + 1}. Hold to clear it`, "stop" + (i + 1));
    const clr = lpPad("CLEAR", "lp-sm lp-clr", () => LP.clear(i), null, `Clear track ${i + 1}. UNDO brings it back`, "clear" + (i + 1));
    const fx = lpPad("FX", "lp-sm lp-tfx", () => LP.trackFx(i), null, "Send this track through the track effects", "trfx" + (i + 1));
    const sel = lpPad(String(i + 1), "lp-sm lp-sel", () => { LP.sel = i; lpGo("track"); }, null, "Track settings on the screen");
    const fd = fader({ label: `Track ${i + 1}`, min: -60, max: 6, value: T.level, def: 0, height: 150, onInput: (v) => { T.level = v; LP.applyMix(i); LP.save(); } });
    return h("div", { class: "lp-strip", "data-i": i }, h("div", { class: "lp-shead" }, sel, h("span", { class: "lp-tinfo" }, ""), fx), h("div", { class: "lp-sbody" }, h("div", { class: "lp-padwrap" }, ring, rp), fd), h("div", { class: "lp-sfoot" }, st, clr));
  }));
  body.append(h("div", { class: "lp" }, top, strips));
  lpEncLabels();
  if (!LP.raf) LP.raf = requestAnimationFrame(lpPaint);
}

/* the panel follows the engine: rings, lights, screen */
function lpPaint() {
  const w = WM.wins.looper;
  if (!w || w.el.hidden) { LP.raf = 0; return; }
  LP.raf = requestAnimationFrame(lpPaint);
  const now = performance.now(), blink = Math.floor(now / 180) % 2 === 0, st = LP.st, c = LP.cfg;
  $$(".lp-strip", w.body).forEach((el) => {
    const i = +el.dataset.i, s = LP.tstate(i), T = c.tracks[i];
    const col = LP_COL[s.st] || LP_COL.empty, cv = $(".lp-ring", el), g = cv.getContext("2d"), W = cv.width, R = W / 2 - 12;
    g.clearRect(0, 0, W, W);
    g.lineWidth = 14; g.lineCap = "round";
    // a ring of 16 lit segments, like the light around a loop station's pad
    const segs = 16, on = s.st === "empty" ? 0 : Math.max(1, Math.round(s.pos * segs));
    for (let k = 0; k < segs; k++) {
      const a0 = -Math.PI / 2 + (k / segs) * Math.PI * 2 + 0.06, a1 = a0 + (Math.PI * 2) / segs - 0.12;
      let lit = s.st === "rec" || s.st === "dub" || s.st === "play" ? k < on : s.st === "stop";
      if (s.wait) lit = blink;
      g.strokeStyle = lit ? (s.wait === "rec" || s.wait === "end" ? LP_COL.rec : s.wait ? LP_COL.play : col) : "#23262d";
      g.globalAlpha = lit ? (s.st === "stop" && !s.wait ? 0.45 : 1) : 1;
      g.beginPath(); g.arc(W / 2, W / 2, R, a0, a1); g.stroke();
    }
    g.globalAlpha = 1;
    const rp = $(".lp-rp", el);
    rp.style.setProperty("--pad", s.st === "empty" ? "#2A2D34" : col);
    rp.style.setProperty("--glow", s.st === "empty" ? "transparent" : col + Math.round(40 + 140 * Math.min(1, s.peak || 0)).toString(16).padStart(2, "0"));
    rp.classList.toggle("lit", s.st !== "empty");
    $(".lp-tfx", el).classList.toggle("on", !!T.fx);
    $(".lp-sel", el).classList.toggle("on", LP.page.kind === "track" && LP.sel === i);
    const info = s.st === "empty" ? (s.wait ? "WAIT" : "EMPTY") : s.st === "rec" ? `REC ${s.rec.toFixed(1)}s` : (s.free ? "FREE" : `${s.n} MEAS`) + (T.reverse ? " ◀" : "") + (T.speed !== 1 ? (T.speed > 1 ? " ×2" : " ½") : "");
    $(".lp-tinfo", el).textContent = info;
    $(".lp-stop", el).classList.toggle("on", s.st === "stop");
  });
  for (const b of $$(".lp-fx", w.body)) {
    const side = b.dataset.side, s = +b.dataset.slot, sc = LP.slotCfg(side, s), sl = LP.banks && LP.banks[side].slots[s];
    b.classList.toggle("on", !!(sl && sl.on));
    b.classList.toggle("sel", LP.fxSel[side] === s);
    b.querySelector(".lp-fxname").textContent = LFX[sc.type].lcd;
  }
  for (const b of $$(".lp-bk", w.body)) b.classList.toggle("on", c[b.dataset.side === "in" ? "inBank" : "trBank"] === +b.dataset.bank);
  $(".lp-mon", w.body)?.classList.toggle("on", !!c.monitor);
  $(".lp-mic", w.body)?.classList.toggle("on", !!LP.micLinked);
  $(".lp-rhy", w.body)?.classList.toggle("on", !!(st && st.rhythm && st.running));
  $(".lp-all", w.body)?.classList.toggle("on", !!(st && st.running));
  const u = LP.tstate(LP.last); $(".lp-undo", w.body)?.classList.toggle("on", !!(u.undo || u.redo));
  if (st && st.running) { const beat = Math.floor((((st.gm % 1) + 1) % 1) * st.beats); $(".lp-tap", w.body)?.classList.toggle("on", beat === 0 ? blink || true : false); }
  else $(".lp-tap", w.body)?.classList.remove("on");
  const lv = Mic.gain && LP.micLinked ? Mic.level() : { peak: 0 }, mt = $(".lp-meter i", w.body);
  if (mt) { mt.style.height = Math.min(100, Math.max(0, (20 * Math.log10(Math.max(lv.peak, 1e-4)) + 60) / 60 * 100)) + "%"; mt.classList.toggle("clip", lv.peak > 0.98); }
  lpDrawLcd($(".lp-lcd", w.body));
}
function lpDrawLcd(cv) {
  if (!cv) return;
  const g = cv.getContext("2d"), W = cv.width, H = cv.height, c = LP.cfg, st = LP.st;
  const bg = "#0C1714", fg = "#8DF5CF", dim = "#2C5A4C";
  g.fillStyle = bg; g.fillRect(0, 0, W, H);
  g.textBaseline = "top"; g.fillStyle = fg;
  const font = (px, bold) => (g.font = `${bold ? 700 : 500} ${px}px ui-monospace, "Cascadia Mono", Consolas, monospace`);
  // top line: memory, tempo, position
  font(22, true);
  const memName = (LP.memInfo(c.mem) || {}).name;
  g.fillText(`M${String(c.mem).padStart(2, "0")}${memName ? " " + memName.slice(0, 12) : ""}`, 14, 10);
  const bpm = st ? st.bpm : c.bpm, pos = st && st.running && st.gm >= 0 ? `${Math.floor(st.gm) + 1}.${Math.floor(((st.gm % 1) + 1) % 1 * st.beats) + 1}` : st && st.gm < 0 ? "COUNT" : "STOP";
  const tx = `♩${bpm.toFixed(1)} ${c.beats}/4 ${pos}`;
  g.fillText(tx, W - 14 - g.measureText(tx).width, 10);
  g.fillStyle = dim; g.fillRect(14, 40, W - 28, 2); g.fillStyle = fg;
  if (LP.flash && performance.now() < LP.flash.until) {
    font(34, true); const t = LP.flash.text, tw = g.measureText(t).width;
    g.fillText(t, (W - tw) / 2, 92); return;
  }
  const pg = lpPage();
  if (LP.page.kind === "home") {
    // the four input effects and the four track effects, lit when on
    font(17, true);
    for (const [row, side] of [[0, "in"], [1, "tr"]]) {
      g.fillStyle = dim; g.fillText(side === "in" ? "IN" : "TR", 14, 54 + row * 34); g.fillStyle = fg;
      for (let s = 0; s < 4; s++) {
        const sl = LP.banks && LP.banks[side].slots[s], x = 50 + s * 146, y = 50 + row * 34, name = LFX[LP.slotCfg(side, s).type].lcd;
        if (sl && sl.on) { g.fillRect(x - 4, y - 2, 140, 26); g.fillStyle = bg; g.fillText(name.slice(0, 11), x, y + 2); g.fillStyle = fg; }
        else { g.strokeStyle = dim; g.lineWidth = 2; g.strokeRect(x - 4, y - 2, 140, 26); g.fillText(name.slice(0, 11), x, y + 2); }
      }
    }
    font(15); g.fillStyle = dim;
    g.fillText(`QUANT ${c.quant.toUpperCase()}  ·  RHYTHM ${LP_PATTERN_NAMES[c.rhythm.pat].toUpperCase()}${st && st.rhythm ? " ▶" : ""}  ·  ${c.recAction === "dub" ? "REC→DUB" : "REC→PLAY"}`, 14, 122);
    g.fillStyle = fg;
  } else {
    font(19, true); g.fillText(pg.title, 14, 52);
    if (pg.pages > 1) { const t = `${(LP.page.sub % pg.pages) + 1}/${pg.pages}`; g.fillText(t, W - 14 - g.measureText(t).width, 52); }
    if (pg.list) {
      font(17, true);
      const cur = LP.page.cur || 0, first = clamp(cur - 1, 0, Math.max(0, pg.list.length - 3));
      pg.list.slice(first, first + 3).forEach((t, k) => { const y = 80 + k * 26, isC = first + k === cur; if (isC) { g.fillRect(10, y - 2, W - 20, 24); g.fillStyle = bg; } g.fillText((isC ? "▶ " : "  ") + t, 14, y + 2); g.fillStyle = fg; });
    }
  }
  // the four knobs' values along the bottom
  if (!pg.list) {
    const cw = (W - 20) / 4;
    for (let k = 0; k < 4; k++) {
      const it = pg.items[k], x = 10 + k * cw;
      g.fillStyle = dim; g.fillRect(x + 2, 150, cw - 4, 2);
      if (!it) continue;
      font(14, true); g.fillStyle = dim; g.fillText(it.label.slice(0, 12), x + 6, 158);
      font(18, true); g.fillStyle = fg; g.fillText(String(it.val()).slice(0, 12), x + 6, 180);
    }
  }
  if (LP.learn) { font(15, true); g.fillStyle = fg; g.fillText("LEARNING… EXIT TO CANCEL", 14, 128); }
}

/* ================================================================== POP-UP PANELS (effect editor, bounce, keys and MIDI) */
function lpPop(kind, title, build) {
  const w = WM.wins.looper, root = w && $(".lp", w.body);
  if (!root) return null;
  lpPopClose();
  const body = h("div", { class: "lp-pop-body" });
  const pop = h("div", { class: "lp-pop lp-pop-" + kind, role: "dialog", "aria-label": title },
    h("div", { class: "lp-pop-head" }, h("b", { class: "lp-pop-title" }, title), h("button", { class: "lp-pop-x", "aria-label": "Close", onclick: lpPopClose }, "×")), body);
  const veil = h("div", { class: "lp-veil" }, pop);
  veil.addEventListener("pointerdown", (e) => { if (e.target === veil) lpPopClose(); });
  root.append(veil);
  LP.pop = { kind, body, build, pop };
  build(body);
  return pop;
}
function lpPopClose() { if (LP.pop) { LP.pop.pop.parentNode.remove(); LP.pop = null; } if (LP.learn) { LP.learn = null; } }
/* redraw what shows a key: the open panel and the button hints */
function lpRefresh() {
  const w = WM.wins.looper; if (!w) return;
  for (const b of $$("[data-fn]", w.body)) b.dataset.hint = `${b.dataset.base} (${lpHint(b.dataset.fn)})`;
  if (LP.pop && LP.pop.kind === "assign") { const st = LP.pop.body.scrollTop; LP.pop.body.innerHTML = ""; LP.pop.build(LP.pop.body); LP.pop.body.scrollTop = st; }
}

/* the effect editor: the slot, the bank, the effect and every setting it has */
function lpFxEdit(side, slot) {
  const name = side === "in" ? "INPUT FX" : "TRACK FX";
  const kBank = side === "in" ? "inBank" : "trBank";
  let bank = LP.cfg[kBank];
  const build = (body) => {
    body.innerHTML = "";
    const sc = LP.fx[side][bank][slot], live = bank === LP.cfg[kBank];
    const sl = () => (live && LP.banks ? LP.banks[side].slots[slot] : null);
    const tabs = (label, n, cur, pick, names) => h("div", { class: "lp-tabs" }, h("span", {}, label), ...Array.from({ length: n }, (_, k) => h("button", { class: "lp-tab" + (k === cur ? " on" : ""), onclick: () => pick(k) }, names ? names[k] : String(k + 1))));
    const typeSel = h("select", { class: "psel lp-type", "aria-label": "Effect" });
    const seen = new Set();
    for (const [cat, keys] of LFX_CATS) { const og = h("optgroup", { label: cat }); for (const k of keys) if (LFX[k]) { seen.add(k); og.append(h("option", { value: k, selected: k === sc.type }, LFX[k].label)); } typeSel.append(og); }
    const rest = LFX_KEYS.filter((k) => !seen.has(k));
    if (rest.length) { const og = h("optgroup", { label: "Other" }); for (const k of rest) og.append(h("option", { value: k, selected: k === sc.type }, LFX[k].label)); typeSel.append(og); }
    typeSel.addEventListener("change", () => {
      const k = typeSel.value; sc.type = k; sc.p = {}; sc.mode = LFX[k].mode || "toggle";
      const s = sl(); if (s) s.setFx(k, {});
      LP.save(); build(body);
    });
    const modeSel = h("select", { class: "psel lp-mode", "aria-label": "Switch" }, h("option", { value: "toggle", selected: sc.mode !== "moment" }, "Toggle (press on, press off)"), h("option", { value: "moment", selected: sc.mode === "moment" }, "Momentary (on while held)"));
    modeSel.addEventListener("change", () => { sc.mode = modeSel.value; LP.save(); });
    const vals = { ...lfxDefaults(sc.type), ...sc.p };
    const panel = paramPanel(lfxDefs(sc.type), vals, (k, v) => {
      sc.p[k] = v; vals[k] = v;
      const s = sl(); if (s && s.fx) s.fx.set({ ...lfxDefaults(sc.type), ...sc.p });
      LP.save();
      if (typeof v !== "number") build(body);
    }, { size: 46 });
    const onBtn = h("button", { class: "btn lp-try" + (sl() && sl().on ? " on" : "") }, sl() && sl().on ? "Turn off" : "Turn on");
    onBtn.addEventListener("click", async () => { if (!live) return; if (!(await LP.ready())) return; const s = sl(); s.setOn(!s.on); LP.fxSel[side] = slot; build(body); });
    if (!live) { onBtn.disabled = true; onBtn.dataset.hint = "Turn this bank on to hear it"; }
    body.append(
      h("div", { class: "lp-edrow" }, tabs("BANK", 4, bank, (k) => { bank = k; build(body); }), tabs("SLOT", 4, slot, (k) => { slot = k; LP.fxSel[side] = k; build(body); }, ["A", "B", "C", "D"])),
      h("div", { class: "lp-edrow" }, h("label", { class: "pfield" }, h("span", { class: "k-label" }, "Effect"), typeSel), h("label", { class: "pfield" }, h("span", { class: "k-label" }, "Switch"), modeSel)),
      panel,
      h("div", { class: "lp-edrow lp-edfoot" },
        h("span", { class: "lp-note" }, live ? `Bank ${bank + 1} is playing: changes are heard at once.` : `Bank ${bank + 1} is not the one playing. Press bank ${bank + 1} on the panel to hear it.`),
        onBtn,
        h("button", { class: "btn", onclick: () => { sc.p = {}; const s = sl(); if (s) s.setFx(sc.type, {}); LP.save(); build(body); } }, "Reset settings")));
    const t = LP.pop && LP.pop.pop.querySelector(".lp-pop-title"); if (t) t.textContent = `${name} ${"ABCD"[slot]} · BANK ${bank + 1}`;
  };
  lpPop("fx", `${name} ${"ABCD"[slot]} · BANK ${bank + 1}`, build);
}

/* bounce: pick the tracks to mix and the track to put them on */
function lpBouncePop() {
  const b = LP.cfg.bnc;
  lpPop("bounce", "BOUNCE TRACKS", (body) => {
    body.innerHTML = "";
    const row = (label, cur, on, cls) => h("div", { class: "lp-tabs " + (cls || "") }, h("span", {}, label), ...[0, 1, 2, 3, 4].map((i) => h("button", { class: "lp-tab" + (cur(i) ? " on" : ""), "data-i": i, onclick: () => { on(i); LP.save(); lpBouncePop(); } }, String(i + 1))));
    const states = [0, 1, 2, 3, 4].map((i) => LP.tstate(i).st);
    const srcs = [0, 1, 2, 3, 4].filter((i) => b.src[i] && i !== b.dst);
    const clr = h("input", { type: "checkbox", class: "lp-bclear", checked: !!b.clear });
    clr.addEventListener("change", () => { b.clear = clr.checked; LP.save(); });
    const go = h("button", { class: "btn primary lp-bgo" }, `Bounce to track ${b.dst + 1}`);
    go.addEventListener("click", async () => { go.disabled = true; const ok = await LP.bounce(); go.disabled = false; if (ok) lpPopClose(); });
    body.append(
      h("p", { class: "lp-note" }, "The tracks you pick are mixed into one track as you hear them now (level, pan, reverse and speed). UNDO/REDO on that track takes the bounce back."),
      row("FROM", (i) => b.src[i] && i !== b.dst, (i) => { if (i !== b.dst) b.src[i] = !b.src[i]; }, "lp-bsrc"),
      row("TO", (i) => i === b.dst, (i) => { b.dst = i; }, "lp-bdst"),
      h("label", { class: "lp-check" }, clr, h("span", {}, "Empty the tracks I bounced from")),
      h("p", { class: "lp-note" }, srcs.length ? `Tracks ${srcs.map((i) => i + 1 + (states[i] === "empty" ? " (empty)" : "")).join(", ")} go to track ${b.dst + 1}${states[b.dst] !== "empty" ? ", mixed with what it already holds" : ""}.` : "Pick at least one track to bounce from."),
      h("div", { class: "lp-edrow lp-edfoot" }, go));
    if (!srcs.length) go.disabled = true;
  });
}

/* keys and MIDI: every function, its key and its MIDI pad; click a cell and press the key or the pad */
function lpAssignPop() {
  lpPop("assign", "KEYS & MIDI", (body) => {
    const learnCell = (f, kind) => {
      const learning = LP.learn === f.id && LP.learnKind === kind;
      const val = kind === "key" ? (lpKeyOf(f.id) ? keyName(lpKeyOf(f.id)) : "—") : ((LP.assign[f.id] || {}).midi || "—").toUpperCase();
      const b = h("button", { class: "lp-learn" + (learning ? " on" : ""), "data-cell": f.id + ":" + kind }, learning ? (kind === "key" ? "PRESS A KEY…" : "PRESS A PAD…") : val);
      b.addEventListener("click", () => { if (learning) LP.learn = null; else { LP.learn = f.id; LP.learnKind = kind; } lpRefresh(); });
      b.addEventListener("keydown", (e) => { if (LP.learn) { e.preventDefault(); e.stopPropagation(); LP.keyDown(e); } });
      const x = h("button", { class: "lp-unset", "aria-label": `Remove the ${kind === "key" ? "key" : "MIDI pad"} of ${f.label}`, onclick: () => LP.unassign(f.id, kind) }, "×");
      return h("td", {}, h("div", { class: "lp-cell" }, b, x));
    };
    const tbl = h("table", { class: "lp-assign" }, h("thead", {}, h("tr", {}, h("th", {}, "Function"), h("th", {}, "Key"), h("th", {}, "MIDI"))),
      h("tbody", {}, ...LP_FN.map((f) => h("tr", {}, h("td", {}, f.label), learnCell(f, "key"), learnCell(f, "midi")))));
    const reset = h("button", { class: "btn" }, "Reset all to default");
    reset.addEventListener("click", async () => { if ((await choose("Keys & MIDI", "Put every key back as it came and remove all MIDI pads?", [{ label: "Cancel", value: null }, { label: "Reset", value: "y", cls: "danger" }])) === "y") LP.resetAssign(); });
    body.append(h("p", { class: "lp-note" }, "Click a cell, then press the key or hit the MIDI pad, knob or footswitch. Esc stops listening. A key or pad moves from any function that had it."), tbl, h("div", { class: "lp-edrow lp-edfoot" }, reset));
  });
}

var openLooper = function () {
  WM.open("looper", { icon: "looper", title: "Looper", keep: true, x: Math.max(20, innerWidth / 2 - 560), y: 30, w: 1120, h: 640, color: "#35D46A", render: renderLooper, onClose: () => LP.sleep() });
  LP.memories();
  LP.start().catch((e) => toast("The looper could not start: " + e.message, true));
};
window.openLooper = openLooper;

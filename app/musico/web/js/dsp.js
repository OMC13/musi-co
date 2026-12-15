/* Musi-Co built-in instruments and effects (Web Audio). Each works in a live AudioContext and in an OfflineAudioContext. */
"use strict";
const MTOF = (p) => 440 * Math.pow(2, (p - 69) / 12);

/* ------------------------------------------------------------------ samples */
const SAMPLE_CACHE = new Map();
let decodeCtx = null;
function srcUrl(src) {
  if (!src) return null;
  if (src.startsWith("pack:")) return "/packs/" + src.slice(5).split("/").map(encodeURIComponent).join("/");
  if (src.startsWith("media:")) return "/files/media/" + encodeURIComponent(src.slice(6));
  if (src.startsWith("sound:")) return "/sounds/" + src.slice(6).split("/").map(encodeURIComponent).join("/");
  if (src.startsWith("user:")) return "/api/userfile?path=" + encodeURIComponent(src.slice(5));
  return src;
}
function loadSample(src) {
  const url = srcUrl(src);
  if (!url) return Promise.resolve(null);
  if (!SAMPLE_CACHE.has(url)) {
    decodeCtx = decodeCtx || new OfflineAudioContext(2, 1, 44100);
    SAMPLE_CACHE.set(url, fetch(url).then((r) => { if (!r.ok) throw new Error("missing sample"); return r.arrayBuffer(); })
      .then((ab) => decodeCtx.decodeAudioData(ab)).catch(() => { SAMPLE_CACHE.delete(url); return null; }));
  }
  return SAMPLE_CACHE.get(url);
}
const REVERSED = new WeakMap();
function reversed(buf) {
  if (!REVERSED.has(buf)) {
    const r = new AudioBuffer({ length: buf.length, numberOfChannels: buf.numberOfChannels, sampleRate: buf.sampleRate });
    for (let c = 0; c < buf.numberOfChannels; c++) { const d = buf.getChannelData(c).slice().reverse(); r.copyToChannel(d, c); }
    REVERSED.set(buf, r);
  }
  return REVERSED.get(buf);
}

/* ------------------------------------------------------------------ helpers */
function adsr(param, t, a, d, s, peak = 1) {
  param.cancelScheduledValues(t);
  param.setValueAtTime(0.0001, t);
  param.linearRampToValueAtTime(peak, t + Math.max(0.001, a));
  param.setTargetAtTime(Math.max(0.0001, peak * s), t + Math.max(0.001, a), Math.max(0.005, d) / 3);
}
function release(param, t, r) {
  if (param.cancelAndHoldAtTime) param.cancelAndHoldAtTime(t); else param.cancelScheduledValues(t);
  param.setTargetAtTime(0.0001, t, Math.max(0.005, r) / 4);
}
function shaperCurve(k) {
  const n = 1024, c = new Float32Array(n);
  for (let i = 0; i < n; i++) { const x = (i / (n - 1)) * 2 - 1; c[i] = Math.tanh(k * x) / Math.tanh(k || 1e-6); }
  return c;
}

class Instrument {
  constructor(ctx, out, p) { this.ctx = ctx; this.out = out; this.p = p; this.voices = new Map(); this.all = new Set(); }
  update(p) { this.p = p; }
  track(pitch, v) {
    if (!this.voices.has(pitch)) this.voices.set(pitch, []); this.voices.get(pitch).push(v); this.all.add(v);
    const hs = this.hits || (this.hits = []); hs.push({ p: pitch, t: this.ctx.currentTime }); if (hs.length > 40) hs.shift();
  }
  noteOff(t, pitch) { for (const v of this.voices.get(pitch) || []) v.stop(t); this.voices.delete(pitch); }
  allOff(t) { for (const v of this.all) v.stop(t, true); this.all.clear(); this.voices.clear(); }
  ready() { return Promise.resolve(); }
  dispose() { this.allOff(this.ctx.currentTime); }
}

/* ------------------------------------------------------------------ Sampler */
class Sampler extends Instrument {
  constructor(ctx, out, p, ch) { super(ctx, out, p); this.ch = ch; this.buf = null; this.last = null; this.load(ch.sample); }
  load(src) { this.src = src; this.loading = loadSample(src).then((b) => { if (this.src === src) this.buf = b; }); }
  ready() { return this.loading; }
  setChannel(ch) { if (ch.sample !== this.src) this.load(ch.sample); this.ch = ch; }
  noteOn(t, pitch, vel = 100, dur = null) {
    if (!this.buf) return;
    const p = this.p, ctx = this.ctx;
    if (p.cut && this.last) this.last.stop(t, true);
    const s = ctx.createBufferSource();
    s.buffer = p.reverse ? reversed(this.buf) : this.buf;
    // the sample plays at its own pitch on its root note and is re-pitched for every other key
    const semis = (p.track ? pitch - (this.ch.root || 60) : 0) + p.pitch + p.fine / 100;
    s.playbackRate.value = Math.pow(2, semis / 12);
    const off = Math.min(this.buf.duration * 0.98, p.start * this.buf.duration);
    if (p.loop) {
      // sustain loop: holds the sound for as long as the key is down
      s.loop = true;
      s.loopStart = Math.min(this.buf.duration * 0.98, Math.max(off, p.loop_start * this.buf.duration));
      s.loopEnd = this.buf.duration;
    }
    const g = ctx.createGain();
    const peak = (Math.pow(vel / 127, p.vel_sens ?? 1)) * p.gain;
    adsr(g.gain, t, Math.max(0.0015, p.attack), p.decay ?? 0.3, p.sustain ?? 1, peak);
    let tail = g;
    if ((p.cutoff ?? 20000) < 19500) {
      const f = ctx.createBiquadFilter(); f.type = "lowpass"; f.frequency.value = p.cutoff; f.Q.value = p.reso ?? 0.7;
      s.connect(f).connect(g);
    } else s.connect(g);
    tail.connect(this.out);
    s.start(t, off);
    let stopped = false;
    const voice = { stop: (when, fast) => { if (stopped) return; stopped = true; release(g.gain, when, fast ? 0.01 : p.release); try { s.stop(when + (fast ? 0.05 : p.release * 2 + 0.05)); } catch (e) {} } };
    s.onended = () => { try { g.disconnect(); } catch (e) {} this.all.delete(voice); };
    if (dur && (p.hold || p.loop)) voice.stop(t + dur);
    this.last = voice;
    this.track(pitch, voice);
  }
}
Sampler.DEFS = [
  { k: "gain", label: "Volume", min: 0, max: 2, def: 1, group: "Sample" },
  { k: "pitch", label: "Pitch", min: -24, max: 24, def: 0, step: 1, unit: "st", group: "Sample", bipolar: true },
  { k: "fine", label: "Fine", min: -100, max: 100, def: 0, step: 1, unit: "ct", group: "Sample", bipolar: true },
  { k: "start", label: "Start", min: 0, max: 0.95, def: 0, group: "Sample" },
  { k: "attack", label: "Attack", min: 0.001, max: 1, def: 0.001, unit: "s", group: "Envelope" },
  { k: "decay", label: "Decay", min: 0.01, max: 3, def: 0.3, unit: "s", group: "Envelope" },
  { k: "sustain", label: "Sustain", min: 0, max: 1, def: 1, group: "Envelope" },
  { k: "release", label: "Release", min: 0.01, max: 3, def: 0.08, unit: "s", group: "Envelope" },
  { k: "cutoff", label: "Cutoff", min: 60, max: 20000, def: 20000, unit: "Hz", log: true, group: "Filter" },
  { k: "reso", label: "Reso", min: 0.1, max: 15, def: 0.7, group: "Filter" },
  { k: "vel_sens", label: "Velocity", min: 0, max: 2, def: 1, group: "Filter" },
  { k: "track", label: "Play across keys", kind: "toggle", def: 0, group: "Options" },
  { k: "hold", label: "Note length", kind: "toggle", def: 0, group: "Options" },
  { k: "cut", label: "Cut itself", kind: "toggle", def: 1, group: "Options" },
  { k: "loop", label: "Loop while held", kind: "toggle", def: 0, group: "Options" },
  { k: "loop_start", label: "Loop start", min: 0, max: 0.95, def: 0.3, group: "Options" },
  { k: "reverse", label: "Reverse", kind: "toggle", def: 0, group: "Options" },
];
Sampler.PRESETS = { "One shot": { track: 0 }, "Melodic sample": { track: 1, hold: 1, cut: 0, release: 0.3 }, "Sustained (loops)": { track: 1, hold: 1, cut: 0, loop: 1, loop_start: 0.3, attack: 0.01, release: 0.4 },
  "Vocal chop": { track: 1, hold: 1, cut: 1, release: 0.12 }, "Reverse swell": { reverse: 1, attack: 0.2 } };

/* the main pitch of a sample, as a MIDI note (null when it has no clear pitch, like most drums) */
function detectRoot(buf) {
  if (!buf) return null;
  const sr = buf.sampleRate, d = buf.getChannelData(0), N = 2048;
  // the loudest stretch after the attack
  let best = 0, at = 0;
  for (let i = 0; i + N < d.length && i < sr * 4; i += 512) { let e = 0; for (let j = 0; j < N; j += 4) e += d[i + j] * d[i + j]; if (e > best) { best = e; at = i; } }
  const results = [];
  for (const shift of [0, N, 2 * N, 3 * N]) {
    const o = at + shift; if (o + N * 2 > d.length) break;
    const f = yinFreq(d, o, N, sr); if (f) results.push(69 + 12 * Math.log2(f / 440));
  }
  if (results.length < 2) return null;
  results.sort((a, b) => a - b);
  const med = results[results.length >> 1];
  if (results.filter((m) => Math.abs(m - med) < 0.6).length < Math.ceil(results.length / 2)) return null;
  return Math.max(24, Math.min(96, Math.round(med)));
}
function yinFreq(d, o, N, sr) {
  const W = N, maxLag = Math.min(N - 1, Math.floor(sr / 50)), minLag = Math.floor(sr / 1500);
  const diff = new Float32Array(maxLag + 1);
  for (let lag = 1; lag <= maxLag; lag++) { let s = 0; for (let i = 0; i < W; i++) { const x = d[o + i] - d[o + i + lag]; s += x * x; } diff[lag] = s; }
  let run = 0; const cm = new Float32Array(maxLag + 1); cm[0] = 1;
  for (let lag = 1; lag <= maxLag; lag++) { run += diff[lag]; cm[lag] = run ? (diff[lag] * lag) / run : 1; }
  for (let lag = minLag; lag <= maxLag; lag++) {
    if (cm[lag] < 0.15) {
      while (lag + 1 <= maxLag && cm[lag + 1] < cm[lag]) lag++;
      const a = cm[lag - 1], b = cm[lag], c = cm[lag + 1] ?? b, den = a + c - 2 * b, sh = den ? (a - c) / (2 * den) : 0;
      return sr / (lag + sh);
    }
  }
  return null;
}

/* ------------------------------------------------------------------ Musi 3xOsc */
class Osc3 extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx;
    if (p.mono && this.lastV) this.lastV.stop(t, true);
    const f = MTOF(pitch + 12 * p.octave);
    const fromF = p.mono && p.glide > 0 && this.lastF ? this.lastF : null;
    this.lastF = f;
    const filt = ctx.createBiquadFilter();
    filt.type = p.f_type;
    filt.Q.value = p.reso;
    const cutoff = Math.min(19000, p.cutoff);
    if (p.f_env > 0) {
      const top = Math.min(19000, cutoff * Math.pow(2, p.f_env));
      filt.frequency.setValueAtTime(cutoff, t);
      filt.frequency.linearRampToValueAtTime(top, t + Math.max(0.001, p.f_attack));
      filt.frequency.setTargetAtTime(Math.min(19000, cutoff * Math.pow(2, p.f_env * p.f_sustain)), t + p.f_attack, Math.max(0.01, p.f_decay) / 3);
    } else filt.frequency.value = cutoff;
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.a_attack, p.a_decay, p.a_sustain, (vel / 127) * p.volume);
    filt.connect(amp).connect(this.out);
    const oscs = [];
    const uni = Math.max(1, Math.round(p.unison));
    let lfo = null, lfoG = null;
    if (p.lfo_depth > 0) {
      lfo = ctx.createOscillator(); lfo.frequency.value = p.lfo_rate; lfoG = ctx.createGain();
      lfoG.gain.value = p.lfo_target === "cutoff" ? p.lfo_depth * cutoff : p.lfo_depth * 100;
      lfo.connect(lfoG);
      if (p.lfo_target === "cutoff") lfoG.connect(filt.frequency);
      lfo.start(t); oscs.push(lfo);
    }
    for (const o of [1, 2, 3]) {
      const lvl = p[`o${o}_level`];
      if (lvl <= 0) continue;
      const g = ctx.createGain(); g.gain.value = lvl / Math.sqrt(uni);
      g.connect(filt);
      for (let u = 0; u < uni; u++) {
        const osc = ctx.createOscillator();
        osc.type = p[`o${o}_wave`];
        const ff = f * Math.pow(2, p[`o${o}_coarse`] / 12);
        if (fromF) { osc.frequency.setValueAtTime(fromF * Math.pow(2, p[`o${o}_coarse`] / 12), t); osc.frequency.exponentialRampToValueAtTime(ff, t + p.glide); }
        else osc.frequency.value = ff;
        const spread = uni > 1 ? p.spread * ((u / (uni - 1)) * 2 - 1) : 0;
        osc.detune.value = p[`o${o}_fine`] + spread;
        if (lfoG && p.lfo_target === "pitch") lfoG.connect(osc.detune);
        osc.connect(g); osc.start(t); oscs.push(osc);
      }
    }
    let stopped = false;
    const voice = {
      stop: (when, fast) => {
        if (stopped) return; stopped = true;
        const r = fast ? 0.015 : p.a_release;
        release(amp.gain, when, r);
        for (const o of oscs) { try { o.stop(when + r * 1.5 + 0.05); } catch (e) {} }
        setTimeout(() => { try { amp.disconnect(); } catch (e) {} }, Math.max(0, (when - ctx.currentTime + r * 1.5 + 0.2) * 1000));
        this.all.delete(voice);
      },
    };
    if (dur) voice.stop(t + dur);
    this.lastV = voice;
    this.track(pitch, voice);
  }
}
const WAVES = ["sine", "triangle", "sawtooth", "square"];
Osc3.DEFS = [
  ...[1, 2, 3].flatMap((o) => [
    { k: `o${o}_wave`, label: "Shape", kind: "select", opts: WAVES, def: ["sawtooth", "square", "sine"][o - 1], group: `Osc ${o}` },
    { k: `o${o}_coarse`, label: "Coarse", min: -36, max: 36, step: 1, def: [0, -12, -24][o - 1], unit: "st", group: `Osc ${o}`, bipolar: true },
    { k: `o${o}_fine`, label: "Fine", min: -100, max: 100, step: 1, def: [0, 6, 0][o - 1], unit: "ct", group: `Osc ${o}`, bipolar: true },
    { k: `o${o}_level`, label: "Level", min: 0, max: 1, def: [1, 0.5, 0.3][o - 1], group: `Osc ${o}` },
  ]),
  { k: "unison", label: "Unison", min: 1, max: 7, step: 1, def: 1, group: "Voice" },
  { k: "spread", label: "Spread", min: 0, max: 60, def: 12, unit: "ct", group: "Voice" },
  { k: "octave", label: "Octave", min: -3, max: 3, step: 1, def: 0, group: "Voice", bipolar: true },
  { k: "mono", label: "Mono", kind: "toggle", def: 0, group: "Voice" },
  { k: "glide", label: "Glide", min: 0, max: 0.5, def: 0.05, unit: "s", group: "Voice" },
  { k: "f_type", label: "Type", kind: "select", opts: ["lowpass", "highpass", "bandpass"], def: "lowpass", group: "Filter" },
  { k: "cutoff", label: "Cutoff", min: 40, max: 18000, def: 6000, unit: "Hz", log: true, group: "Filter" },
  { k: "reso", label: "Reso", min: 0.1, max: 20, def: 1, group: "Filter" },
  { k: "f_env", label: "Env amt", min: 0, max: 6, def: 0, unit: "oct", group: "Filter" },
  { k: "f_attack", label: "F attack", min: 0.001, max: 2, def: 0.01, unit: "s", group: "Filter" },
  { k: "f_decay", label: "F decay", min: 0.01, max: 3, def: 0.3, unit: "s", group: "Filter" },
  { k: "f_sustain", label: "F sustain", min: 0, max: 1, def: 0.3, group: "Filter" },
  { k: "a_attack", label: "Attack", min: 0.001, max: 3, def: 0.005, unit: "s", group: "Amp" },
  { k: "a_decay", label: "Decay", min: 0.01, max: 3, def: 0.25, unit: "s", group: "Amp" },
  { k: "a_sustain", label: "Sustain", min: 0, max: 1, def: 0.8, group: "Amp" },
  { k: "a_release", label: "Release", min: 0.01, max: 5, def: 0.25, unit: "s", group: "Amp" },
  { k: "lfo_rate", label: "LFO rate", min: 0.1, max: 20, def: 5, unit: "Hz", group: "LFO" },
  { k: "lfo_depth", label: "LFO depth", min: 0, max: 1, def: 0, group: "LFO" },
  { k: "lfo_target", label: "Target", kind: "select", opts: ["pitch", "cutoff"], def: "pitch", group: "LFO" },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.5, group: "Amp" },
];
Osc3.PRESETS = {
  "Saw Lead": { o2_level: 0.4, o3_level: 0, unison: 3, spread: 14, cutoff: 7000, a_release: 0.2 },
  "Square Bass": { o1_wave: "square", o2_wave: "sawtooth", o2_coarse: -12, o3_level: 0.5, cutoff: 900, reso: 4, f_env: 2.5, f_decay: 0.2, f_sustain: 0.1, octave: -1, mono: 1 },
  "Sub Bass": { o1_wave: "sine", o2_level: 0, o3_wave: "triangle", o3_coarse: -12, o3_level: 0.4, cutoff: 1200, octave: -1, mono: 1, glide: 0.06 },
  "Soft Pad": { o1_wave: "sawtooth", o2_wave: "triangle", o2_coarse: 12, unison: 5, spread: 20, cutoff: 2200, a_attack: 0.8, a_release: 1.6, a_sustain: 0.9, lfo_depth: 0.15, lfo_rate: 0.3, lfo_target: "cutoff" },
  "Brass": { o2_wave: "sawtooth", o2_coarse: 0, o2_fine: -8, o3_level: 0, cutoff: 1100, f_env: 2.2, f_attack: 0.06, f_decay: 0.4, f_sustain: 0.5, a_attack: 0.04 },
  "Pluck Lead": { o2_level: 0.3, o3_level: 0, cutoff: 700, f_env: 4, f_decay: 0.18, f_sustain: 0, a_decay: 0.3, a_sustain: 0, a_release: 0.2 },
  "Chip Lead": { o1_wave: "square", o2_level: 0, o3_level: 0, cutoff: 18000, lfo_depth: 0.25, lfo_rate: 6, a_release: 0.05 },
  "Arp Stab": { unison: 3, spread: 18, cutoff: 1500, f_env: 3, f_decay: 0.12, f_sustain: 0.1, a_decay: 0.18, a_sustain: 0.1, a_release: 0.12 },
};

/* ------------------------------------------------------------------ Musi 808 */
class Bass808 extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx;
    const f = MTOF(pitch + p.tune);
    const prev = this.lastV && this.lastV.alive(t) ? this.lastV : null;
    if (this.lastV) this.lastV.stop(t, true);
    const osc = ctx.createOscillator();
    if (prev && p.glide > 0) { osc.frequency.setValueAtTime(this.lastF, t); osc.frequency.exponentialRampToValueAtTime(f, t + p.glide); }
    else { osc.frequency.setValueAtTime(f * Math.pow(2, p.punch / 12), t); osc.frequency.exponentialRampToValueAtTime(f, t + Math.max(0.005, p.punch_time)); }
    this.lastF = f;
    const sh = ctx.createWaveShaper(); sh.curve = shaperCurve(1 + p.drive * 8); sh.oversample = "2x";
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = p.tone;
    const amp = ctx.createGain();
    const peak = (vel / 127) * p.volume;
    amp.gain.setValueAtTime(0.0001, t);
    amp.gain.linearRampToValueAtTime(peak, t + 0.003);
    amp.gain.setTargetAtTime(0.0001, t + 0.003, Math.max(0.05, p.decay) / 4);
    osc.connect(sh).connect(lp).connect(amp).connect(this.out);
    let click = null;
    if (p.click > 0 && !prev) {
      click = ctx.createOscillator(); click.type = "square"; click.frequency.value = 1500;
      const cg = ctx.createGain(); cg.gain.setValueAtTime(p.click * 0.3 * (vel / 127), t); cg.gain.exponentialRampToValueAtTime(0.0001, t + 0.012);
      click.connect(cg).connect(this.out); click.start(t); click.stop(t + 0.02);
    }
    osc.start(t);
    const end = t + p.decay * 2.5 + 0.1;
    osc.stop(end);
    let stopAt = end;
    const voice = {
      alive: (when) => when < stopAt - 0.02,
      stop: (when, fast) => { stopAt = Math.min(stopAt, when + 0.05); release(amp.gain, when, fast ? 0.02 : 0.06); try { osc.stop(when + 0.12); } catch (e) {} this.all.delete(voice); },
    };
    if (dur && p.note_len) voice.stop(t + dur);
    this.lastV = voice;
    this.track(pitch, voice);
  }
}
Bass808.DEFS = [
  { k: "tune", label: "Tune", min: -12, max: 12, step: 1, def: 0, unit: "st", group: "Tone", bipolar: true },
  { k: "decay", label: "Decay", min: 0.1, max: 4, def: 1.4, unit: "s", group: "Tone" },
  { k: "punch", label: "Punch", min: 0, max: 24, def: 12, unit: "st", group: "Tone" },
  { k: "punch_time", label: "Punch time", min: 0.005, max: 0.2, def: 0.04, unit: "s", group: "Tone" },
  { k: "drive", label: "Drive", min: 0, max: 1, def: 0.3, group: "Color" },
  { k: "tone", label: "Tone", min: 100, max: 12000, def: 3500, unit: "Hz", log: true, group: "Color" },
  { k: "click", label: "Click", min: 0, max: 1, def: 0.2, group: "Color" },
  { k: "glide", label: "Glide", min: 0, max: 0.4, def: 0.07, unit: "s", group: "Play" },
  { k: "note_len", label: "Note length", kind: "toggle", def: 1, group: "Play" },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.8, group: "Play" },
];
Bass808.PRESETS = {
  "Trap 808": {}, "Long 808": { decay: 3, note_len: 0 }, "Distorted 808": { drive: 0.85, tone: 6000, click: 0.4 },
  "Short Boom": { decay: 0.5, punch: 18, glide: 0 }, "Sliding 808": { glide: 0.15, decay: 2.2 }, "Deep Sub": { drive: 0, tone: 900, punch: 5, click: 0 },
};

/* ------------------------------------------------------------------ Musi Keys (FM) */
class Keys extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch), v = vel / 127;
    const car = ctx.createOscillator(); car.frequency.value = f;
    const mod = ctx.createOscillator(); mod.frequency.value = f * p.ratio;
    const mg = ctx.createGain();
    mg.gain.setValueAtTime(p.index * f * (0.5 + v), t);
    mg.gain.setTargetAtTime(p.index * f * 0.15, t, Math.max(0.02, p.index_decay) / 3);
    mod.connect(mg).connect(car.frequency);
    const tine = ctx.createOscillator(); tine.frequency.value = f * 14;
    const tg = ctx.createGain(); tg.gain.setValueAtTime(p.tine * f * 2 * v, t); tg.gain.exponentialRampToValueAtTime(0.001, t + 0.05);
    tine.connect(tg).connect(car.frequency);
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = p.bright;
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.attack, p.decay, p.sustain, v * p.volume);
    let trem = null;
    if (p.trem_depth > 0) {
      const tr = ctx.createGain(); tr.gain.value = 1 - p.trem_depth / 2;
      trem = ctx.createOscillator(); trem.frequency.value = p.trem_rate;
      const td = ctx.createGain(); td.gain.value = p.trem_depth / 2;
      trem.connect(td).connect(tr.gain); trem.start(t);
      car.connect(lp).connect(amp).connect(tr).connect(this.out);
    } else car.connect(lp).connect(amp).connect(this.out);
    for (const o of [car, mod, tine]) o.start(t);
    const oscs = [car, mod, tine, trem].filter(Boolean);
    let done = false;
    const voice = { stop: (when, fast) => { if (done) return; done = true; const r = fast ? 0.02 : p.release; release(amp.gain, when, r); for (const o of oscs) { try { o.stop(when + r * 1.5 + 0.05); } catch (e) {} } this.all.delete(voice); } };
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Keys.DEFS = [
  { k: "ratio", label: "Ratio", min: 0.5, max: 8, step: 0.5, def: 1, group: "FM" },
  { k: "index", label: "Depth", min: 0, max: 10, def: 2.5, group: "FM" },
  { k: "index_decay", label: "Depth decay", min: 0.02, max: 4, def: 1.2, unit: "s", group: "FM" },
  { k: "tine", label: "Tine", min: 0, max: 1, def: 0.35, group: "FM" },
  { k: "bright", label: "Brightness", min: 300, max: 18000, def: 7000, unit: "Hz", log: true, group: "Tone" },
  { k: "trem_rate", label: "Trem rate", min: 0.5, max: 10, def: 4.5, unit: "Hz", group: "Tone" },
  { k: "trem_depth", label: "Trem depth", min: 0, max: 1, def: 0.15, group: "Tone" },
  { k: "attack", label: "Attack", min: 0.001, max: 1, def: 0.002, unit: "s", group: "Amp" },
  { k: "decay", label: "Decay", min: 0.05, max: 6, def: 1.8, unit: "s", group: "Amp" },
  { k: "sustain", label: "Sustain", min: 0, max: 1, def: 0.25, group: "Amp" },
  { k: "release", label: "Release", min: 0.02, max: 3, def: 0.35, unit: "s", group: "Amp" },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.5, group: "Amp" },
];
Keys.PRESETS = {
  "Electric Piano": {}, "Bell": { ratio: 3.5, index: 4, index_decay: 2.5, tine: 0.1, decay: 3, sustain: 0.1 },
  "Glass Keys": { ratio: 5, index: 1.6, tine: 0.6, bright: 12000, decay: 2.2 }, "Mellow Rhodes": { index: 1.4, bright: 3000, trem_depth: 0.3 },
  "Marimba": { ratio: 4, index: 3, index_decay: 0.08, decay: 0.5, sustain: 0, tine: 0 }, "Kalimba": { ratio: 6, index: 2.4, index_decay: 0.15, decay: 0.9, sustain: 0, tine: 0.5 },
};

/* ------------------------------------------------------------------ Musi Supersaw */
class Supersaw extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave);
    const n = Math.max(1, Math.round(p.voices));
    const filt = ctx.createBiquadFilter(); filt.type = "lowpass"; filt.frequency.value = p.cutoff; filt.Q.value = p.reso;
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.attack, p.decay, p.sustain, (vel / 127) * p.volume);
    filt.connect(amp).connect(this.out);
    const oscs = [];
    for (let i = 0; i < n; i++) {
      const o = ctx.createOscillator(); o.type = "sawtooth"; o.frequency.value = f;
      const x = n > 1 ? (i / (n - 1)) * 2 - 1 : 0;
      o.detune.value = x * p.detune + (Math.random() - 0.5) * 3;
      const g = ctx.createGain(); g.gain.value = (i === Math.floor(n / 2) ? p.center : 1 - p.center) / Math.sqrt(n);
      const pan = ctx.createStereoPanner(); pan.pan.value = x * p.stereo;
      o.connect(g).connect(pan).connect(filt); o.start(t, Math.random() * 0.01); oscs.push(o);
    }
    if (p.sub > 0) { const s = ctx.createOscillator(); s.frequency.value = f / 2; const g = ctx.createGain(); g.gain.value = p.sub * 0.5; s.connect(g).connect(filt); s.start(t); oscs.push(s); }
    let done = false;
    const voice = { stop: (when, fast) => { if (done) return; done = true; const r = fast ? 0.02 : p.release; release(amp.gain, when, r); for (const o of oscs) { try { o.stop(when + r * 1.5 + 0.05); } catch (e) {} } this.all.delete(voice); } };
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Supersaw.DEFS = [
  { k: "voices", label: "Voices", min: 1, max: 9, step: 1, def: 7, group: "Saws" },
  { k: "detune", label: "Detune", min: 0, max: 80, def: 22, unit: "ct", group: "Saws" },
  { k: "center", label: "Center", min: 0, max: 1, def: 0.35, group: "Saws" },
  { k: "stereo", label: "Stereo", min: 0, max: 1, def: 0.9, group: "Saws" },
  { k: "sub", label: "Sub", min: 0, max: 1, def: 0, group: "Saws" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Saws", bipolar: true },
  { k: "cutoff", label: "Cutoff", min: 100, max: 18000, def: 9000, unit: "Hz", log: true, group: "Filter" },
  { k: "reso", label: "Reso", min: 0.1, max: 12, def: 0.7, group: "Filter" },
  { k: "attack", label: "Attack", min: 0.001, max: 4, def: 0.02, unit: "s", group: "Amp" },
  { k: "decay", label: "Decay", min: 0.01, max: 4, def: 0.4, unit: "s", group: "Amp" },
  { k: "sustain", label: "Sustain", min: 0, max: 1, def: 0.8, group: "Amp" },
  { k: "release", label: "Release", min: 0.01, max: 6, def: 0.5, unit: "s", group: "Amp" },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.4, group: "Amp" },
];
Supersaw.PRESETS = {
  "Trance Lead": {}, "Wide Pad": { attack: 1.2, release: 2.5, cutoff: 3000, detune: 30 }, "Dark Pad": { attack: 1.5, release: 3, cutoff: 900, sub: 0.4 },
  "Strings": { voices: 5, detune: 12, attack: 0.5, release: 1.2, cutoff: 4500, center: 0.5 }, "Hoover-ish": { detune: 60, cutoff: 5000, sub: 0.6, octave: -1 },
  "Chord Stab": { attack: 0.005, decay: 0.25, sustain: 0.15, release: 0.2, cutoff: 6000 },
};

/* ------------------------------------------------------------------ Musi Pluck (Karplus-Strong worklet) */
class Pluck extends Instrument {
  constructor(ctx, out, p, ch, opts = {}) {
    super(ctx, out, p);
    this.offline = !!opts.offline;
    this.notes = [];
    this.body = ctx.createBiquadFilter(); this.body.type = "lowpass"; this.body.frequency.value = p.body;
    this.peak = ctx.createBiquadFilter(); this.peak.type = "peaking"; this.peak.frequency.value = p.body_freq; this.peak.gain.value = p.body_gain; this.peak.Q.value = 1.4;
    this.vol = ctx.createGain(); this.vol.gain.value = p.volume;
    this.body.connect(this.peak).connect(this.vol).connect(out);
    if (!this.offline) this.makeNode([]);
  }
  makeNode(notes) {
    this.node = new AudioWorkletNode(this.ctx, "karplus", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { notes } });
    this.node.connect(this.body);
  }
  finalize() { if (this.offline) this.makeNode(this.notes); }
  update(p) { this.p = p; this.body.frequency.value = p.body; this.peak.frequency.value = p.body_freq; this.peak.gain.value = p.body_gain; this.vol.gain.value = p.volume; }
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p;
    const m = { type: "note", freq: MTOF(pitch), vel: vel / 127, when: t, dur: dur && p.note_len ? dur : 0, p: pitch,
                bright: p.bright, decay: 0.97 + 0.0299 * p.sustain, pan: (Math.random() - 0.5) * p.width };
    if (this.offline) this.notes.push(m); else this.node.port.postMessage(m);
    this.track(pitch, { stop: (when) => this.node && this.node.port.postMessage({ type: "off", p: pitch, when }) });
  }
  allOff() { if (this.node) this.node.port.postMessage({ type: "alloff" }); this.voices.clear(); this.all.clear(); }
}
Pluck.DEFS = [
  { k: "sustain", label: "Sustain", min: 0, max: 1, def: 0.85, group: "String" },
  { k: "bright", label: "Pick", min: 0.05, max: 0.99, def: 0.55, group: "String" },
  { k: "width", label: "Width", min: 0, max: 1, def: 0.3, group: "String" },
  { k: "note_len", label: "Note length", kind: "toggle", def: 0, group: "String" },
  { k: "body", label: "Body", min: 400, max: 18000, def: 7000, unit: "Hz", log: true, group: "Body" },
  { k: "body_freq", label: "Res freq", min: 100, max: 4000, def: 300, unit: "Hz", log: true, group: "Body" },
  { k: "body_gain", label: "Res gain", min: -12, max: 12, def: 3, unit: "dB", group: "Body", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 2, def: 0.9, group: "Body" },
];
Pluck.PRESETS = {
  "Guitar": {}, "Oud": { sustain: 0.7, bright: 0.7, body_freq: 220, body_gain: 7, body: 5000 }, "Harp": { sustain: 0.95, bright: 0.35, body: 9000, width: 0.6 },
  "Koto": { sustain: 0.8, bright: 0.85, body_freq: 900, body_gain: 5 }, "Muted": { sustain: 0.2, bright: 0.3, body: 2500 }, "Bright Pluck": { bright: 0.95, sustain: 0.6, body: 16000 },
};

/* ------------------------------------------------------------------ Musi Organ */
const DRAWBARS = [0.5, 1.5, 1, 2, 3, 4, 5, 6, 8];
class Organ extends Instrument {
  constructor(ctx, out, p) {
    super(ctx, out, p);
    this.pre = ctx.createGain();
    this.drive = ctx.createWaveShaper(); this.drive.oversample = "2x";
    this.trem = ctx.createGain();
    this.lfo = ctx.createOscillator(); this.lfoG = ctx.createGain();
    this.lfo.connect(this.lfoG).connect(this.trem.gain);
    this.pre.connect(this.drive).connect(this.trem).connect(out);
    this.lfo.start();
    this.update(p);
  }
  update(p) {
    this.p = p;
    const real = new Float32Array(18), imag = new Float32Array(18);
    DRAWBARS.forEach((h, i) => { imag[Math.round(h * 2)] += p[`d${i + 1}`] / 8; });
    this.wave = this.ctx.createPeriodicWave(real, imag);
    this.drive.curve = shaperCurve(1 + p.drive * 6);
    this.lfo.frequency.value = p.leslie;
    this.lfoG.gain.value = p.leslie_depth * 0.3;
    this.trem.gain.value = 1 - p.leslie_depth * 0.3;
  }
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx;
    const o = ctx.createOscillator(); o.setPeriodicWave(this.wave); o.frequency.value = MTOF(pitch) / 2;
    const amp = ctx.createGain();
    adsr(amp.gain, t, 0.006, 0.1, 1, p.volume * 0.35);
    o.connect(amp).connect(this.pre);
    const oscs = [o];
    if (p.perc > 0) {
      const pc = ctx.createOscillator(); pc.frequency.value = MTOF(pitch) * 3;
      const pg = ctx.createGain(); pg.gain.setValueAtTime(p.perc * 0.25, t); pg.gain.setTargetAtTime(0.0001, t, 0.08);
      pc.connect(pg).connect(this.pre); pc.start(t); pc.stop(t + 0.6); oscs.push(pc);
    }
    o.start(t);
    let done = false;
    const voice = { stop: (when, fast) => { if (done) return; done = true; release(amp.gain, when, fast ? 0.01 : 0.06); for (const x of oscs) { try { x.stop(when + 0.2); } catch (e) {} } this.all.delete(voice); } };
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
  dispose() { super.dispose(); try { this.lfo.stop(); } catch (e) {} }
}
Organ.DEFS = [
  ...["16'", "5⅓'", "8'", "4'", "2⅔'", "2'", "1⅗'", "1⅓'", "1'"].map((l, i) => ({ k: `d${i + 1}`, label: l, min: 0, max: 8, step: 1, def: [8, 8, 8, 0, 0, 0, 0, 0, 0][i], group: "Drawbars" })),
  { k: "perc", label: "Percussion", min: 0, max: 1, def: 0.3, group: "Tone" },
  { k: "drive", label: "Drive", min: 0, max: 1, def: 0.2, group: "Tone" },
  { k: "leslie", label: "Leslie", min: 0.5, max: 8, def: 5.5, unit: "Hz", group: "Tone" },
  { k: "leslie_depth", label: "Depth", min: 0, max: 1, def: 0.3, group: "Tone" },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.6, group: "Tone" },
];
Organ.PRESETS = {
  "Jazz Organ": {}, "Gospel": { d4: 8, d5: 4, d6: 6, perc: 0.5, drive: 0.4 }, "Church": { d1: 8, d2: 6, d3: 8, d4: 8, d5: 6, d6: 8, d7: 4, d8: 4, d9: 6, perc: 0, leslie_depth: 0.05 },
  "Rock Organ": { d4: 8, d6: 8, d9: 8, drive: 0.7 }, "Soft Flute": { d1: 0, d2: 0, d3: 8, d4: 4, perc: 0, drive: 0 },
};

const INSTRUMENTS = {
  sampler: { label: "Sampler", cls: Sampler, color: "#9BD36A", about: "Plays any audio sample" },
  osc3: { label: "Musi 3xOsc", cls: Osc3, color: "#FF5A3C", about: "3-oscillator subtractive synth" },
  bass808: { label: "Musi 808", cls: Bass808, color: "#E8B04B", about: "808 bass with glide and drive" },
  keys: { label: "Musi Keys", cls: Keys, color: "#5BC0F8", about: "FM electric piano, bells, mallets" },
  supersaw: { label: "Musi Supersaw", cls: Supersaw, color: "#C98BFF", about: "Detuned saw leads, pads, strings" },
  pluck: { label: "Musi Pluck", cls: Pluck, color: "#2FD3B5", about: "Plucked strings: guitar, oud, harp" },
  organ: { label: "Musi Organ", cls: Organ, color: "#F2994A", about: "Drawbar organ with leslie" },
};
function instDefaults(type) { const o = {}; for (const d of INSTRUMENTS[type].cls.DEFS) o[d.k] = d.def; return o; }
function resolveParams(type, preset, params) { return { ...instDefaults(type), ...((preset && INSTRUMENTS[type].cls.PRESETS[preset]) || {}), ...(params || {}) }; }

/* ================================================================== EFFECTS */
class Effect {
  constructor(ctx, p, env) { this.ctx = ctx; this.p = p; this.env = env; this.input = ctx.createGain(); this.output = ctx.createGain(); }
  set(p) { this.p = p; }
  dispose() { try { this.input.disconnect(); this.output.disconnect(); } catch (e) {} }
}

class EQ extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    const mk = (type) => { const f = ctx.createBiquadFilter(); f.type = type; return f; };
    this.f = [mk("highpass"), mk("lowshelf"), mk("peaking"), mk("highshelf"), mk("lowpass")];
    this.input.connect(this.f[0]); for (let i = 0; i < 4; i++) this.f[i].connect(this.f[i + 1]); this.f[4].connect(this.output);
    this.set(p);
  }
  set(p) {
    this.p = p; const [hp, ls, pk, hs, lp] = this.f;
    hp.frequency.value = p.hp <= 21 ? 5 : p.hp; hp.Q.value = 0.707;
    ls.frequency.value = p.low_freq; ls.gain.value = p.low_gain;
    pk.frequency.value = p.mid_freq; pk.gain.value = p.mid_gain; pk.Q.value = p.mid_q;
    hs.frequency.value = p.high_freq; hs.gain.value = p.high_gain;
    lp.frequency.value = p.lp >= 19999 ? 22000 : p.lp; lp.Q.value = 0.707;
  }
  response(freqs) {
    const mag = new Float32Array(freqs.length).fill(1), tmp = new Float32Array(freqs.length), ph = new Float32Array(freqs.length);
    for (const f of this.f) { f.getFrequencyResponse(freqs, tmp, ph); for (let i = 0; i < mag.length; i++) mag[i] *= tmp[i]; }
    return mag;
  }
}
EQ.DEFS = [
  { k: "hp", label: "Low cut", min: 20, max: 1000, def: 20, unit: "Hz", log: true },
  { k: "low_freq", label: "Low freq", min: 30, max: 500, def: 100, unit: "Hz", log: true },
  { k: "low_gain", label: "Low", min: -18, max: 18, def: 0, unit: "dB", bipolar: true },
  { k: "mid_freq", label: "Mid freq", min: 150, max: 8000, def: 1000, unit: "Hz", log: true },
  { k: "mid_gain", label: "Mid", min: -18, max: 18, def: 0, unit: "dB", bipolar: true },
  { k: "mid_q", label: "Mid Q", min: 0.2, max: 8, def: 1 },
  { k: "high_freq", label: "High freq", min: 1500, max: 16000, def: 8000, unit: "Hz", log: true },
  { k: "high_gain", label: "High", min: -18, max: 18, def: 0, unit: "dB", bipolar: true },
  { k: "lp", label: "High cut", min: 1000, max: 20000, def: 20000, unit: "Hz", log: true },
];

class Comp extends Effect {
  constructor(ctx, p, env) { super(ctx, p, env); this.c = ctx.createDynamicsCompressor(); this.g = ctx.createGain(); this.input.connect(this.c).connect(this.g).connect(this.output); this.set(p); }
  set(p) { this.p = p; this.c.threshold.value = p.threshold; this.c.ratio.value = p.ratio; this.c.attack.value = p.attack; this.c.release.value = p.release; this.c.knee.value = p.knee; this.g.gain.value = Math.pow(10, p.makeup / 20); }
  reduction() { return this.c.reduction; }
}
Comp.DEFS = [
  { k: "threshold", label: "Threshold", min: -60, max: 0, def: -18, unit: "dB" },
  { k: "ratio", label: "Ratio", min: 1, max: 20, def: 4, unit: ":1" },
  { k: "attack", label: "Attack", min: 0.001, max: 0.3, def: 0.005, unit: "s" },
  { k: "release", label: "Release", min: 0.02, max: 1, def: 0.12, unit: "s" },
  { k: "knee", label: "Knee", min: 0, max: 30, def: 6, unit: "dB" },
  { k: "makeup", label: "Makeup", min: 0, max: 24, def: 0, unit: "dB" },
];

class Reverb extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    this.dry = ctx.createGain(); this.wet = ctx.createGain();
    this.pre = ctx.createDelay(1); this.conv = ctx.createConvolver(); this.damp = ctx.createBiquadFilter(); this.damp.type = "lowpass";
    this.input.connect(this.dry).connect(this.output);
    this.input.connect(this.pre).connect(this.conv).connect(this.damp).connect(this.wet).connect(this.output);
    this.set(p);
  }
  set(p) {
    const old = this.p; this.p = p;
    this.dry.gain.value = 1 - p.mix * 0.5; this.wet.gain.value = p.mix * 1.4;
    this.pre.delayTime.value = p.predelay; this.damp.frequency.value = p.damp;
    if (!this.conv.buffer || !old || old.decay !== p.decay || old.size !== p.size) this.conv.buffer = Reverb.ir(this.ctx, p.decay, p.size);
  }
  static ir(ctx, decay, size) {
    const sr = ctx.sampleRate, len = Math.floor(sr * Math.max(0.2, decay));
    const b = ctx.createBuffer(2, len, sr);
    for (let c = 0; c < 2; c++) {
      const d = b.getChannelData(c);
      let seed = 12345 + c * 777;
      for (let i = 0; i < len; i++) {
        seed = (seed * 1103515245 + 12345) & 0x7fffffff;
        const n = (seed / 0x7fffffff) * 2 - 1;
        const tt = i / sr;
        const early = tt < 0.08 * size ? 1.2 : 1;
        d[i] = n * Math.exp((-6.9 * tt) / decay) * early;
      }
    }
    return b;
  }
}
Reverb.DEFS = [
  { k: "decay", label: "Decay", min: 0.2, max: 10, def: 2.2, unit: "s" },
  { k: "size", label: "Size", min: 0.1, max: 1, def: 0.6 },
  { k: "predelay", label: "Pre-delay", min: 0, max: 0.2, def: 0.02, unit: "s" },
  { k: "damp", label: "Damping", min: 1000, max: 18000, def: 7000, unit: "Hz", log: true },
  { k: "mix", label: "Mix", min: 0, max: 1, def: 0.25 },
];

class Delay extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    this.dry = ctx.createGain(); this.wet = ctx.createGain();
    this.dl = ctx.createDelay(4); this.dr = ctx.createDelay(4); this.fb = ctx.createGain(); this.fbR = ctx.createGain();
    this.lp = ctx.createBiquadFilter(); this.lp.type = "lowpass";
    const merger = ctx.createChannelMerger(2);
    this.input.connect(this.dry).connect(this.output);
    this.input.connect(this.lp).connect(this.dl);
    this.dl.connect(merger, 0, 0); this.dr.connect(merger, 0, 1);
    this.dl.connect(this.dr); this.dr.connect(this.fb).connect(this.dl);
    merger.connect(this.wet).connect(this.output);
    this.set(p);
  }
  set(p) {
    this.p = p;
    const sec = Math.min(2, (p.time * 60) / (this.env.bpm ? this.env.bpm() : 120));
    this.dl.delayTime.value = sec; this.dr.delayTime.value = p.pingpong ? sec : 0.0001;
    this.fb.gain.value = p.feedback; this.lp.frequency.value = p.lowpass;
    this.dry.gain.value = 1; this.wet.gain.value = p.mix;
  }
}
Delay.DEFS = [
  { k: "time", label: "Time", kind: "select", opts: [0.125, 0.25, 0.375, 0.5, 0.75, 1, 1.5, 2], labels: ["1/32", "1/16", "1/16 dot", "1/8", "1/8 dot", "1/4", "1/4 dot", "1/2"], def: 0.5 },
  { k: "feedback", label: "Feedback", min: 0, max: 0.95, def: 0.35 },
  { k: "lowpass", label: "Tone", min: 500, max: 18000, def: 7000, unit: "Hz", log: true },
  { k: "pingpong", label: "Ping-pong", kind: "toggle", def: 1 },
  { k: "mix", label: "Mix", min: 0, max: 1, def: 0.25 },
];

class Chorus extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    this.dry = ctx.createGain(); this.wet = ctx.createGain();
    const merger = ctx.createChannelMerger(2);
    this.lines = [0, 1].map((i) => {
      const d = ctx.createDelay(0.1); d.delayTime.value = 0.012 + i * 0.006;
      const l = ctx.createOscillator(); const g = ctx.createGain();
      l.connect(g).connect(d.delayTime); l.start();
      this.input.connect(d); d.connect(merger, 0, i);
      return { d, l, g, i };
    });
    this.input.connect(this.dry).connect(this.output);
    merger.connect(this.wet).connect(this.output);
    this.set(p);
  }
  set(p) { this.p = p; for (const x of this.lines) { x.l.frequency.value = p.rate * (1 + x.i * 0.13); x.g.gain.value = p.depth; } this.dry.gain.value = 1 - p.mix * 0.4; this.wet.gain.value = p.mix; }
  dispose() { super.dispose(); for (const x of this.lines) try { x.l.stop(); } catch (e) {} }
}
Chorus.DEFS = [
  { k: "rate", label: "Rate", min: 0.05, max: 6, def: 0.8, unit: "Hz" },
  { k: "depth", label: "Depth", min: 0, max: 0.01, def: 0.003 },
  { k: "mix", label: "Mix", min: 0, max: 1, def: 0.45 },
];

class Drive extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    this.sh = ctx.createWaveShaper(); this.sh.oversample = "4x"; this.tone = ctx.createBiquadFilter(); this.tone.type = "lowpass";
    this.dry = ctx.createGain(); this.wet = ctx.createGain();
    this.input.connect(this.dry).connect(this.output);
    this.input.connect(this.sh).connect(this.tone).connect(this.wet).connect(this.output);
    this.set(p);
  }
  set(p) { const old = this.p; this.p = p; if (!this.sh.curve || !old || old.drive !== p.drive) this.sh.curve = shaperCurve(Math.pow(10, p.drive / 20)); this.tone.frequency.value = p.tone; this.dry.gain.value = 1 - p.mix; this.wet.gain.value = p.mix * Math.pow(10, -p.drive / 60); }
}
Drive.DEFS = [
  { k: "drive", label: "Drive", min: 0, max: 40, def: 12, unit: "dB" },
  { k: "tone", label: "Tone", min: 500, max: 18000, def: 8000, unit: "Hz", log: true },
  { k: "mix", label: "Mix", min: 0, max: 1, def: 1 },
];

class Filter extends Effect {
  constructor(ctx, p, env) { super(ctx, p, env); this.f = ctx.createBiquadFilter(); this.input.connect(this.f).connect(this.output); this.set(p); }
  set(p) { this.p = p; this.f.type = p.type; this.f.frequency.value = p.freq; this.f.Q.value = p.q; }
  response(freqs) { const m = new Float32Array(freqs.length), ph = new Float32Array(freqs.length); this.f.getFrequencyResponse(freqs, m, ph); return m; }
}
Filter.DEFS = [
  { k: "type", label: "Type", kind: "select", opts: ["lowpass", "highpass", "bandpass", "notch"], def: "lowpass" },
  { k: "freq", label: "Cutoff", min: 30, max: 18000, def: 2000, unit: "Hz", log: true },
  { k: "q", label: "Reso", min: 0.1, max: 20, def: 0.7 },
];

class Limiter extends Effect {
  constructor(ctx, p, env) { super(ctx, p, env); this.pre = ctx.createGain(); this.c = ctx.createDynamicsCompressor(); this.c.knee.value = 0; this.c.ratio.value = 20; this.c.attack.value = 0.001; this.input.connect(this.pre).connect(this.c).connect(this.output); this.set(p); }
  set(p) { this.p = p; this.pre.gain.value = Math.pow(10, p.gain / 20); this.c.threshold.value = p.threshold; this.c.release.value = p.release; }
  reduction() { return this.c.reduction; }
}
Limiter.DEFS = [
  { k: "gain", label: "Gain", min: 0, max: 18, def: 0, unit: "dB" },
  { k: "threshold", label: "Ceiling", min: -12, max: 0, def: -1, unit: "dB" },
  { k: "release", label: "Release", min: 0.01, max: 0.5, def: 0.05, unit: "s" },
];

class Ducker extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    this.node = new AudioWorkletNode(ctx, "ducker", { numberOfInputs: 2, numberOfOutputs: 1, outputChannelCount: [2] });
    this.input.connect(this.node, 0, 0); this.node.connect(this.output);
    this.set(p);
  }
  set(p) { this.p = p; this.node.parameters.get("amount").value = p.amount; this.node.parameters.get("attack").value = p.attack; this.node.parameters.get("release").value = p.release; }
}
Ducker.DEFS = [
  { k: "source", label: "Duck under", kind: "insert", def: 1 },
  { k: "amount", label: "Amount", min: 0, max: 24, def: 6, unit: "dB" },
  { k: "attack", label: "Attack", min: 0.001, max: 0.2, def: 0.01, unit: "s" },
  { k: "release", label: "Release", min: 0.02, max: 1.5, def: 0.25, unit: "s" },
];

class Widener extends Effect {
  constructor(ctx, p, env) {
    super(ctx, p, env);
    const sp = ctx.createChannelSplitter(2), mg = ctx.createChannelMerger(2);
    this.ll = ctx.createGain(); this.rl = ctx.createGain(); this.rr = ctx.createGain(); this.lr = ctx.createGain();
    this.input.connect(sp);
    sp.connect(this.ll, 0); sp.connect(this.lr, 0); sp.connect(this.rr, 1); sp.connect(this.rl, 1);
    this.ll.connect(mg, 0, 0); this.rl.connect(mg, 0, 0); this.rr.connect(mg, 0, 1); this.lr.connect(mg, 0, 1);
    mg.connect(this.output);
    this.set(p);
  }
  set(p) { this.p = p; const a = (1 + p.width) / 2, b = (1 - p.width) / 2; this.ll.gain.value = a; this.rr.gain.value = a; this.rl.gain.value = b; this.lr.gain.value = b; }
}
Widener.DEFS = [{ k: "width", label: "Width", min: 0, max: 2, def: 1.4 }];

const EFFECTS = {
  eq: { label: "Musi EQ", cls: EQ, about: "5-band EQ with low and high cut" },
  comp: { label: "Musi Comp", cls: Comp, about: "Compressor" },
  reverb: { label: "Musi Reverb", cls: Reverb, about: "Algorithmic reverb" },
  delay: { label: "Musi Delay", cls: Delay, about: "Tempo-synced ping-pong delay" },
  chorus: { label: "Musi Chorus", cls: Chorus, about: "Stereo chorus" },
  dist: { label: "Musi Drive", cls: Drive, about: "Saturation and distortion" },
  filter: { label: "Musi Filter", cls: Filter, about: "Resonant filter" },
  limiter: { label: "Musi Limiter", cls: Limiter, about: "Peak limiter" },
  ducker: { label: "Musi Ducker", cls: Ducker, about: "Sidechain ducking from another insert" },
  widener: { label: "Musi Stereo", cls: Widener, about: "Stereo width" },
};
function fxDefaults(type) { const o = {}; for (const d of EFFECTS[type].cls.DEFS) o[d.k] = d.def; return o; }

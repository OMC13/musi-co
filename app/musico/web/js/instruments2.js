/* Musi-Co orchestral, world and layer instruments (Web Audio). Each family has its own look (css/skins.css) and visual. */
"use strict";

/* ------------------------------------------------------------------ shared helpers */
const NOISE = new WeakMap();
function noiseBuf(ctx) {
  if (!NOISE.has(ctx)) {
    const len = ctx.sampleRate * 2, b = ctx.createBuffer(1, len, ctx.sampleRate), d = b.getChannelData(0);
    let seed = 22222;
    for (let i = 0; i < len; i++) { seed = (seed * 1103515245 + 12345) & 0x7fffffff; d[i] = (seed / 0x7fffffff) * 2 - 1; }
    NOISE.set(ctx, b);
  }
  return NOISE.get(ctx);
}
function noiseSrc(ctx, t) { const s = ctx.createBufferSource(); s.buffer = noiseBuf(ctx); s.loop = true; s.start(t, Math.random() * 1.5); return s; }
const WAVES2 = new WeakMap();
function harmWave(ctx, key, amps) {
  let m = WAVES2.get(ctx); if (!m) WAVES2.set(ctx, (m = new Map()));
  if (!m.has(key)) { const re = new Float32Array(amps.length + 1), im = new Float32Array(amps.length + 1); amps.forEach((a, i) => (im[i + 1] = a)); m.set(key, ctx.createPeriodicWave(re, im)); }
  return m.get(key);
}
function windWave(ctx, tone, reed) {
  const k = `w${tone.toFixed(2)}_${reed.toFixed(2)}`;
  const roll = 2.4 - 1.9 * tone, a = [];
  for (let n = 1; n <= 28; n++) a.push((n % 2 === 0 ? 1 - reed * 0.92 : 1) / Math.pow(n, roll));
  return harmWave(ctx, k, a);
}
function vibrato(ctx, t, osc, rate, cents, delay) {
  if (cents <= 0) return null;
  const l = ctx.createOscillator(); l.frequency.value = rate;
  const g = ctx.createGain(); g.gain.setValueAtTime(0, t); g.gain.setValueAtTime(0, t + delay); g.gain.linearRampToValueAtTime(cents, t + delay + 0.35);
  l.connect(g); (Array.isArray(osc) ? osc : [osc]).forEach((o) => g.connect(o.detune)); l.start(t);
  return l;
}
/* a voice: stops every source after the release and cleans up */
function makeVoice(inst, amp, srcs, relTime, extra) {
  let done = false;
  const ctx = inst.ctx;
  const v = {
    stop: (when, fast) => {
      if (done) return; done = true;
      const r = fast ? 0.02 : relTime;
      release(amp.gain, when, r);
      if (extra) extra(when, r);
      for (const s of srcs) { try { s.stop(when + r * 1.6 + 0.05); } catch (e) {} }
      setTimeout(() => { try { amp.disconnect(); } catch (e) {} }, Math.max(0, (when - ctx.currentTime + r * 1.6 + 0.3) * 1000));
      inst.all.delete(v);
    },
  };
  return v;
}

/* ================================================================== WINDS (flute, clarinet, sax, ney…) */
class Winds extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave), v = vel / 127;
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.attack, 0.3, 0.85 + 0.15 * v, v * p.volume);
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = Math.min(18000, f * (2.5 + p.tone * 14) * (0.7 + 0.5 * v)); lp.Q.value = 0.5;
    lp.connect(amp).connect(this.out);
    const o = ctx.createOscillator(); o.setPeriodicWave(windWave(ctx, p.tone, p.reed));
    if (p.scoop > 0) { o.frequency.setValueAtTime(f * Math.pow(2, -p.scoop / 12), t); o.frequency.exponentialRampToValueAtTime(f, t + 0.09); } else o.frequency.value = f;
    const og = ctx.createGain(); og.gain.value = 1 - p.breath * 0.45;
    o.connect(og).connect(lp); o.start(t);
    const srcs = [o];
    const vib = vibrato(ctx, t, o, p.vib_rate, p.vib_depth, p.vib_delay); if (vib) srcs.push(vib);
    if (p.breath > 0) {
      const n = noiseSrc(ctx, t), bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = Math.min(16000, f * 2); bp.Q.value = 1.2;
      const ng = ctx.createGain(); ng.gain.value = p.breath * 0.55;
      n.connect(bp).connect(ng).connect(amp); srcs.push(n);
    }
    if (p.chiff > 0) {
      const n = noiseSrc(ctx, t), bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = Math.min(16000, f * 5); bp.Q.value = 2;
      const cg = ctx.createGain(); cg.gain.setValueAtTime(p.chiff * 0.6 * v, t); cg.gain.setTargetAtTime(0.0001, t + 0.01, 0.02);
      n.connect(bp).connect(cg).connect(this.out); n.stop(t + 0.25);
    }
    const voice = makeVoice(this, amp, srcs, p.release);
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Winds.DEFS = [
  { k: "tone", label: "Tone", min: 0, max: 1, def: 0.4, group: "Breath" },
  { k: "reed", label: "Reed", min: 0, max: 1, def: 0.2, group: "Breath" },
  { k: "breath", label: "Breath", min: 0, max: 1, def: 0.3, group: "Breath" },
  { k: "chiff", label: "Chiff", min: 0, max: 1, def: 0.3, group: "Breath" },
  { k: "scoop", label: "Scoop", min: 0, max: 3, def: 0.3, unit: "st", group: "Breath" },
  { k: "vib_rate", label: "Vib rate", min: 1, max: 9, def: 5.2, unit: "Hz", group: "Vibrato" },
  { k: "vib_depth", label: "Vib depth", min: 0, max: 60, def: 16, unit: "ct", group: "Vibrato" },
  { k: "vib_delay", label: "Vib delay", min: 0, max: 1.5, def: 0.3, unit: "s", group: "Vibrato" },
  { k: "attack", label: "Attack", min: 0.005, max: 1, def: 0.06, unit: "s", group: "Shape" },
  { k: "release", label: "Release", min: 0.02, max: 2, def: 0.18, unit: "s", group: "Shape" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Shape", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.55, group: "Shape" },
];
Winds.PRESETS = {
  "Flute": {}, "Alto Flute": { octave: -1, tone: 0.28, breath: 0.4 }, "Piccolo": { octave: 1, tone: 0.5, breath: 0.2, vib_depth: 12 },
  "Clarinet": { reed: 0.95, tone: 0.45, breath: 0.12, chiff: 0.12, vib_depth: 4, scoop: 0 }, "Oboe": { reed: 0.35, tone: 0.85, breath: 0.08, chiff: 0.1, vib_depth: 12 },
  "Soprano Sax": { tone: 0.75, reed: 0.3, breath: 0.22, vib_depth: 22, scoop: 0.9, chiff: 0.05 }, "Tenor Sax": { octave: -1, tone: 0.7, reed: 0.25, breath: 0.3, vib_depth: 18, scoop: 1.2 },
  "Ney": { tone: 0.15, reed: 0.1, breath: 0.72, chiff: 0.2, vib_depth: 26, vib_rate: 5, scoop: 1.2, attack: 0.12 },
  "Recorder": { tone: 0.3, reed: 0.2, breath: 0.15, chiff: 0.6, vib_depth: 0 }, "Pan Flute": { tone: 0.2, breath: 0.6, chiff: 0.85, vib_depth: 8 },
  "Shakuhachi": { tone: 0.25, breath: 0.85, chiff: 0.4, vib_depth: 30, vib_rate: 4.5, scoop: 2 },
};

/* ================================================================== BRASS */
class Brass extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave), v = vel / 127;
    const n = Math.max(1, Math.round(p.section));
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.attack, 0.25, 0.8, v * p.volume / Math.sqrt(n) * 1.3);
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.Q.value = 1.1;
    const base = f * (1.2 + p.bright * 5), top = Math.min(18000, f * (2 + p.bright * 12) * (0.5 + v) * (1 + p.blare));
    lp.frequency.setValueAtTime(base, t); lp.frequency.linearRampToValueAtTime(top, t + Math.max(0.01, p.attack * 1.4)); lp.frequency.setTargetAtTime(Math.min(18000, base * (1 + p.bright * 2)), t + p.attack * 1.4, 0.25);
    let head = lp;
    if (p.mute) { const bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = 1600; bp.Q.value = 1.6; lp.connect(bp); head = bp; }
    let trem = null;
    if (p.growl > 0) { const g2 = ctx.createGain(); g2.gain.value = 1 - p.growl * 0.4; trem = ctx.createOscillator(); trem.frequency.value = 27; const tg = ctx.createGain(); tg.gain.value = p.growl * 0.4; trem.connect(tg).connect(g2.gain); trem.start(t); head.connect(g2); head = g2; }
    head.connect(amp).connect(this.out);
    const srcs = trem ? [trem] : [], oscs = [];
    for (let i = 0; i < n; i++) {
      const x = n > 1 ? (i / (n - 1)) * 2 - 1 : 0;
      const pan = ctx.createStereoPanner(); pan.pan.value = x * 0.6; pan.connect(lp);
      for (const [type, lvl] of [["sawtooth", 1], ["square", 0.25]]) {
        const o = ctx.createOscillator(); o.type = type; o.frequency.value = f;
        const det = x * p.spread + (Math.random() - 0.5) * 4;
        o.detune.setValueAtTime(det - p.lip, t); o.detune.linearRampToValueAtTime(det, t + 0.07);
        const g = ctx.createGain(); g.gain.value = lvl; o.connect(g).connect(pan); o.start(t + i * 0.004); srcs.push(o); oscs.push(o);
      }
    }
    const vib = vibrato(ctx, t, oscs, 5.5, p.vibrato, 0.35); if (vib) srcs.push(vib);
    const voice = makeVoice(this, amp, srcs, p.release);
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Brass.DEFS = [
  { k: "bright", label: "Bright", min: 0, max: 1, def: 0.6, group: "Bell" },
  { k: "blare", label: "Blare", min: 0, max: 1, def: 0.5, group: "Bell" },
  { k: "lip", label: "Lip", min: 0, max: 200, def: 60, unit: "ct", group: "Bell" },
  { k: "growl", label: "Growl", min: 0, max: 1, def: 0, group: "Bell" },
  { k: "mute", label: "Mute", kind: "toggle", def: 0, group: "Bell" },
  { k: "section", label: "Players", min: 1, max: 6, step: 1, def: 1, group: "Section" },
  { k: "spread", label: "Spread", min: 0, max: 30, def: 8, unit: "ct", group: "Section" },
  { k: "vibrato", label: "Vibrato", min: 0, max: 40, def: 6, unit: "ct", group: "Section" },
  { k: "attack", label: "Attack", min: 0.005, max: 0.6, def: 0.04, unit: "s", group: "Shape" },
  { k: "release", label: "Release", min: 0.02, max: 2, def: 0.2, unit: "s", group: "Shape" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Shape", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.45, group: "Shape" },
];
Brass.PRESETS = {
  "Trumpet": {}, "Muted Trumpet": { mute: 1, bright: 0.65 }, "Trombone": { octave: -1, bright: 0.45, blare: 0.5, lip: 90 },
  "French Horn": { octave: -1, bright: 0.22, blare: 0.2, attack: 0.08, vibrato: 4, lip: 30 }, "Tuba": { octave: -2, bright: 0.2, blare: 0.3, attack: 0.06 },
  "Brass Section": { section: 4, spread: 10, bright: 0.55 }, "Brass Stab": { section: 4, attack: 0.008, release: 0.15, blare: 0.9 },
  "Synth Brass": { section: 3, spread: 18, bright: 0.8, blare: 0.7, lip: 0 }, "Jazz Growl": { growl: 0.7, bright: 0.7, lip: 120 },
};

/* ================================================================== STRINGS (bowed) */
const BODIES = { violin: [[480, 6], [1550, 4], [3200, 3]], viola: [[360, 6], [1250, 4], [2600, 3]], cello: [[210, 7], [820, 4], [2000, 3]], bass: [[100, 7], [450, 4], [1200, 2]] };
class Strings extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave), v = vel / 127;
    const n = Math.max(1, Math.round(p.ensemble));
    const amp = ctx.createGain();
    adsr(amp.gain, t, p.attack, 0.4, 0.9, v * p.volume / Math.sqrt(n) * 1.4);
    let node = amp;
    let trem = null;
    if (p.tremolo > 0) { const tg = ctx.createGain(); tg.gain.value = 1 - p.tremolo * 0.5; trem = ctx.createOscillator(); trem.frequency.value = 11; const d = ctx.createGain(); d.gain.value = p.tremolo * 0.5; trem.connect(d).connect(tg.gain); trem.start(t); amp.connect(tg); node = tg; }
    node.connect(this.out);
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = Math.min(18000, 1500 + p.bow * 9000 * (0.6 + 0.4 * v)); lp.Q.value = 0.6;
    let chain = lp;
    for (const [bf, bg] of BODIES[p.size] || BODIES.violin) { const pk = ctx.createBiquadFilter(); pk.type = "peaking"; pk.frequency.value = bf; pk.gain.value = bg * p.body; pk.Q.value = 1.8; chain.connect(pk); chain = pk; }
    chain.connect(amp);
    const srcs = trem ? [trem] : [], oscs = [];
    for (let i = 0; i < n; i++) {
      const x = n > 1 ? (i / (n - 1)) * 2 - 1 : 0;
      const o = ctx.createOscillator(); o.type = "sawtooth"; o.frequency.value = f;
      o.detune.value = x * p.spread + (Math.random() - 0.5) * 6;
      const pan = ctx.createStereoPanner(); pan.pan.value = x * 0.7;
      o.connect(pan).connect(lp); o.start(t + Math.random() * 0.015 * (n > 1)); srcs.push(o); oscs.push(o);
    }
    const vib = vibrato(ctx, t, oscs, p.vib_rate, p.vib_depth, p.vib_delay); if (vib) srcs.push(vib);
    if (p.pressure > 0) {
      const ns = noiseSrc(ctx, t), bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = Math.min(15000, f * 3); bp.Q.value = 0.8;
      const ng = ctx.createGain(); ng.gain.value = p.pressure * 0.12; ns.connect(bp).connect(ng).connect(amp); srcs.push(ns);
    }
    const voice = makeVoice(this, amp, srcs, p.release);
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Strings.DEFS = [
  { k: "size", label: "Body", kind: "select", opts: ["violin", "viola", "cello", "bass"], labels: ["Violin", "Viola", "Cello", "Contrabass"], def: "violin", group: "Bow" },
  { k: "bow", label: "Bow", min: 0, max: 1, def: 0.55, group: "Bow" },
  { k: "pressure", label: "Pressure", min: 0, max: 1, def: 0.35, group: "Bow" },
  { k: "body", label: "Resonance", min: 0, max: 1.5, def: 1, group: "Bow" },
  { k: "ensemble", label: "Players", min: 1, max: 8, step: 1, def: 1, group: "Section" },
  { k: "spread", label: "Spread", min: 0, max: 30, def: 10, unit: "ct", group: "Section" },
  { k: "tremolo", label: "Tremolo", min: 0, max: 1, def: 0, group: "Section" },
  { k: "vib_rate", label: "Vib rate", min: 2, max: 9, def: 5.6, unit: "Hz", group: "Vibrato" },
  { k: "vib_depth", label: "Vib depth", min: 0, max: 60, def: 14, unit: "ct", group: "Vibrato" },
  { k: "vib_delay", label: "Vib delay", min: 0, max: 1.5, def: 0.25, unit: "s", group: "Vibrato" },
  { k: "attack", label: "Attack", min: 0.01, max: 2, def: 0.12, unit: "s", group: "Shape" },
  { k: "release", label: "Release", min: 0.05, max: 4, def: 0.4, unit: "s", group: "Shape" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Shape", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.45, group: "Shape" },
];
Strings.PRESETS = {
  "Violin": {}, "Viola": { size: "viola" }, "Cello": { size: "cello", octave: -1, bow: 0.45 }, "Contrabass": { size: "bass", octave: -2, bow: 0.35, vib_depth: 8 },
  "String Ensemble": { ensemble: 6, spread: 12, attack: 0.35, release: 0.8, vib_depth: 10 }, "Cinematic Strings": { ensemble: 8, spread: 14, attack: 0.7, release: 1.8, bow: 0.4, pressure: 0.2 },
  "Tremolo Strings": { ensemble: 6, tremolo: 0.9, attack: 0.15 }, "Arabic Violin": { vib_depth: 30, vib_rate: 6.2, vib_delay: 0.12, bow: 0.65, pressure: 0.45 },
  "Staccato Strings": { ensemble: 5, attack: 0.01, release: 0.12, vib_depth: 0 },
};

/* ================================================================== MALLETS (modal synthesis) */
const MATERIALS = {
  marimba: { r: [1, 3.99, 10.65], a: [1, 0.35, 0.12], d: [1, 0.35, 0.15] },
  xylophone: { r: [1, 3.0, 6.0], a: [1, 0.5, 0.2], d: [1, 0.5, 0.25] },
  vibraphone: { r: [1, 4.0, 10.0], a: [1, 0.25, 0.1], d: [1, 0.5, 0.25] },
  glockenspiel: { r: [1, 2.71, 5.15], a: [1, 0.45, 0.25], d: [1, 0.7, 0.5] },
  kalimba: { r: [1, 5.4, 13.1], a: [1, 0.25, 0.08], d: [1, 0.3, 0.15] },
  steel: { r: [1, 2.0, 3.0, 4.1], a: [1, 0.5, 0.35, 0.15], d: [1, 0.8, 0.6, 0.4] },
  bell: { r: [0.5, 1, 1.19, 1.5, 2.0, 2.74], a: [0.6, 1, 0.5, 0.4, 0.35, 0.2], d: [1.6, 1, 0.8, 0.7, 0.5, 0.4] },
  handpan: { r: [1, 2.0, 2.98, 4.2], a: [1, 0.55, 0.3, 0.1], d: [1, 0.75, 0.5, 0.3] },
};
class Mallets extends Instrument {
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave), v = vel / 127;
    const M = MATERIALS[p.material] || MATERIALS.marimba;
    const amp = ctx.createGain(); amp.gain.value = v * p.volume;
    let node = amp, motor = null;
    if (p.motor > 0) { const tg = ctx.createGain(); tg.gain.value = 0.7; motor = ctx.createOscillator(); motor.frequency.value = p.motor; const d = ctx.createGain(); d.gain.value = 0.3; motor.connect(d).connect(tg.gain); motor.start(t); amp.connect(tg); node = tg; }
    node.connect(this.out);
    const srcs = motor ? [motor] : [];
    let longest = 0;
    M.r.forEach((ratio, i) => {
      const fr = f * ratio; if (fr > 19000) return;
      const o = ctx.createOscillator(); o.frequency.value = fr;
      const lvl = M.a[i] * (i === 0 ? 1 : Math.pow(p.hard, 0.6) * (0.4 + v)) * (i === 0 ? 1 + p.resonator : 1);
      const dec = Math.max(0.05, p.decay * M.d[i] * (i === 0 ? 1 + p.resonator : 1));
      const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(lvl, t + 0.002); g.gain.setTargetAtTime(0.0001, t + 0.002, dec / 4);
      o.connect(g).connect(amp); o.start(t); o.stop(t + dec * 1.6 + 0.1); srcs.push(o); longest = Math.max(longest, dec);
    });
    if (p.hard > 0.05) {
      const ns = noiseSrc(ctx, t), lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = 800 + p.hard * 9000;
      const cg = ctx.createGain(); cg.gain.setValueAtTime(p.hard * 0.25 * v, t); cg.gain.setTargetAtTime(0.0001, t, 0.006);
      ns.connect(lp).connect(cg).connect(amp); ns.stop(t + 0.08);
    }
    const voice = makeVoice(this, amp, srcs, p.damp ? 0.08 : longest * 0.4);
    if (dur && p.damp) voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
Mallets.DEFS = [
  { k: "material", label: "Material", kind: "select", opts: Object.keys(MATERIALS), labels: ["Rosewood", "Hard wood", "Aluminium", "Steel bars", "Tines", "Steel pan", "Bell", "Handpan"], def: "marimba", group: "Bar" },
  { k: "hard", label: "Mallet", min: 0, max: 1, def: 0.45, group: "Bar" },
  { k: "decay", label: "Decay", min: 0.1, max: 8, def: 1.2, unit: "s", group: "Bar" },
  { k: "resonator", label: "Resonator", min: 0, max: 1.5, def: 0.4, group: "Bar" },
  { k: "motor", label: "Motor", min: 0, max: 9, def: 0, unit: "Hz", group: "Bar" },
  { k: "damp", label: "Damp on release", kind: "toggle", def: 0, group: "Play" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Play", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.5, group: "Play" },
];
Mallets.PRESETS = {
  "Marimba": {}, "Xylophone": { material: "xylophone", hard: 0.8, decay: 0.5, resonator: 0.1, octave: 1 }, "Vibraphone": { material: "vibraphone", hard: 0.35, decay: 3.5, motor: 5, resonator: 0.6 },
  "Glockenspiel": { material: "glockenspiel", hard: 0.8, decay: 2.5, octave: 1, resonator: 0 }, "Kalimba": { material: "kalimba", hard: 0.3, decay: 1.6, resonator: 0.3 },
  "Steel Drum": { material: "steel", hard: 0.5, decay: 1.4, resonator: 0.2 }, "Tubular Bells": { material: "bell", hard: 0.6, decay: 6, resonator: 0 },
  "Music Box": { material: "glockenspiel", hard: 0.6, decay: 1.2, octave: 1, volume: 0.4 }, "Handpan": { material: "handpan", hard: 0.2, decay: 2.8, resonator: 0.5 },
  "Celesta": { material: "vibraphone", hard: 0.55, decay: 1.4, octave: 1, resonator: 0.2 },
};

/* ================================================================== PERCUSSION (tuned membranes: darbuka, bendir, taiko, timpani…) */
const MEMBRANE = [1, 1.59, 2.14, 2.3, 2.65, 2.92];
class Membrane extends Instrument {
  noteOn(t, pitch, vel = 100) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + p.tune), v = vel / 127;
    const amp = ctx.createGain(); amp.gain.value = v * p.volume;
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = p.body; lp.connect(amp).connect(this.out);
    const srcs = [];
    MEMBRANE.forEach((ratio, i) => {
      const lvl = i === 0 ? 1 : p.ring * (0.6 / i); if (lvl <= 0.001) return;
      const o = ctx.createOscillator(); const fr = f * ratio;
      o.frequency.setValueAtTime(Math.min(18000, fr * Math.pow(2, p.drop / 12)), t); o.frequency.exponentialRampToValueAtTime(fr, t + Math.max(0.005, p.drop_time));
      const dec = p.decay * (i === 0 ? 1 : 0.45 / Math.sqrt(i));
      const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(lvl, t + 0.002); g.gain.setTargetAtTime(0.0001, t + 0.002, Math.max(0.01, dec) / 4);
      o.connect(g).connect(lp); o.start(t); o.stop(t + dec * 1.5 + 0.1); srcs.push(o);
    });
    if (p.slap > 0) {
      const ns = noiseSrc(ctx, t), bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = p.slap_tone; bp.Q.value = 0.9;
      const g = ctx.createGain(); g.gain.setValueAtTime(p.slap * v, t); g.gain.setTargetAtTime(0.0001, t, 0.012 + p.slap_len * 0.05);
      ns.connect(bp).connect(g).connect(amp); ns.stop(t + 0.5);
    }
    if (p.jingle > 0) {
      const ns = noiseSrc(ctx, t), hp = ctx.createBiquadFilter(); hp.type = "highpass"; hp.frequency.value = 5500;
      const pk = ctx.createBiquadFilter(); pk.type = "peaking"; pk.frequency.value = 8000; pk.gain.value = 8; pk.Q.value = 2;
      const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(p.jingle * 0.5 * v, t + 0.004); g.gain.setTargetAtTime(0.0001, t + 0.004, 0.08);
      ns.connect(hp).connect(pk).connect(g).connect(amp); ns.stop(t + 0.8);
    }
    const voice = makeVoice(this, amp, srcs, 0.05);
    this.track(pitch, voice);
  }
  noteOff() {}
}
Membrane.DEFS = [
  { k: "tune", label: "Tune", min: -24, max: 24, step: 1, def: 0, unit: "st", group: "Head", bipolar: true },
  { k: "decay", label: "Decay", min: 0.03, max: 4, def: 0.45, unit: "s", group: "Head" },
  { k: "drop", label: "Pitch drop", min: -12, max: 24, def: 2, unit: "st", group: "Head", bipolar: true },
  { k: "drop_time", label: "Drop time", min: 0.005, max: 0.4, def: 0.05, unit: "s", group: "Head" },
  { k: "ring", label: "Ring", min: 0, max: 1, def: 0.25, group: "Head" },
  { k: "slap", label: "Slap", min: 0, max: 1.5, def: 0.35, group: "Hand" },
  { k: "slap_tone", label: "Slap tone", min: 200, max: 8000, def: 1800, unit: "Hz", log: true, group: "Hand" },
  { k: "slap_len", label: "Slap length", min: 0, max: 1, def: 0.2, group: "Hand" },
  { k: "jingle", label: "Jingles", min: 0, max: 1, def: 0, group: "Hand" },
  { k: "body", label: "Body", min: 300, max: 18000, def: 9000, unit: "Hz", log: true, group: "Hand" },
  { k: "volume", label: "Volume", min: 0, max: 1.5, def: 0.8, group: "Hand" },
];
Membrane.PRESETS = {
  "Darbuka Doum": { tune: -12, decay: 0.55, drop: 2, ring: 0.2, slap: 0.25, slap_tone: 700 },
  "Darbuka Tak": { tune: 12, decay: 0.08, drop: 0, ring: 0.35, slap: 1.1, slap_tone: 3200, slap_len: 0.1 },
  "Tunisian Darbouka": { tune: -10, decay: 0.42, drop: 3, ring: 0.3, slap: 0.6, slap_tone: 2600, body: 12000 },
  "Bendir": { tune: -17, decay: 0.7, drop: 1, ring: 0.1, slap: 0.3, slap_tone: 500, jingle: 0.65 },
  "Riq": { tune: 7, decay: 0.12, ring: 0.2, slap: 0.4, slap_tone: 2400, jingle: 0.95, volume: 0.55 },
  "Tabla": { tune: 5, decay: 0.7, drop: -2, drop_time: 0.12, ring: 0.6, slap: 0.3, slap_tone: 3000 },
  "Taiko": { tune: -26, decay: 1.2, drop: 3, ring: 0.3, slap: 0.45, slap_tone: 600, body: 4000 },
  "Timpani": { tune: -24, decay: 2.6, drop: 0.5, ring: 0.45, slap: 0.12, slap_tone: 900 },
  "Conga": { tune: -5, decay: 0.35, drop: 1, ring: 0.3, slap: 0.4, slap_tone: 1800 },
  "Bongo": { tune: 7, decay: 0.2, drop: 1, ring: 0.3, slap: 0.45, slap_tone: 2600 },
  "Floor Tom": { tune: -20, decay: 0.6, drop: 4, ring: 0.2, slap: 0.3, slap_tone: 1200 },
};

/* ================================================================== TUNISIAN REEDS (mezwed, zokra, gasba) */
class Mezwed extends Instrument {
  constructor(ctx, out, p, ch, opts) { super(ctx, out, p); this.drones = null; this.held = 0; }
  startDrone(t) {
    const p = this.p, ctx = this.ctx;
    if (this.drones || !p.drone) return;
    const g = ctx.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(p.drone_level * p.volume * 0.5, t + 0.25);
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = 1800;
    lp.connect(g).connect(this.out);
    const os = [0, 7].map((iv) => { const o = ctx.createOscillator(); o.type = "sawtooth"; o.frequency.value = MTOF(p.drone_pitch + iv); o.detune.value = (Math.random() - 0.5) * 6; o.connect(lp); o.start(t); return o; });
    this.drones = { g, os };
  }
  stopDrone(t) { if (!this.drones) return; const d = this.drones; this.drones = null; release(d.g.gain, t, 0.3); for (const o of d.os) try { o.stop(t + 0.6); } catch (e) {} }
  noteOn(t, pitch, vel = 100, dur = null) {
    const p = this.p, ctx = this.ctx, f = MTOF(pitch + 12 * p.octave), v = vel / 127;
    this.held++; this.startDrone(t);
    const amp = ctx.createGain(); adsr(amp.gain, t, p.attack, 0.2, 0.9, v * p.volume);
    const sh = ctx.createWaveShaper(); sh.curve = shaperCurve(1 + p.drive * 7); sh.oversample = "2x";
    const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = Math.min(16000, f * 9); lp.Q.value = 0.4;
    const fm = ctx.createBiquadFilter(); fm.type = "peaking"; fm.frequency.value = p.formant; fm.Q.value = 2.6; fm.gain.value = p.nasal * 16;
    const fm2 = ctx.createBiquadFilter(); fm2.type = "peaking"; fm2.frequency.value = p.formant * 2.1; fm2.Q.value = 3; fm2.gain.value = p.nasal * 9;
    sh.connect(fm).connect(fm2).connect(lp).connect(amp).connect(this.out);
    const srcs = [], oscs = [];
    for (const det of [-p.chanters, p.chanters]) {
      const o = ctx.createOscillator(); o.type = p.source; o.detune.value = det;
      // ornament: a fast grace note from above, then a lower mordent
      o.frequency.setValueAtTime(p.ornament > 0.05 ? f * Math.pow(2, 2 / 12) : f, t);
      if (p.ornament > 0.05) { o.frequency.setValueAtTime(f, t + 0.02 + p.ornament * 0.04); if (p.ornament > 0.5) { o.frequency.setValueAtTime(f * Math.pow(2, -1 / 12), t + 0.07 + p.ornament * 0.04); o.frequency.setValueAtTime(f, t + 0.1 + p.ornament * 0.05); } }
      const g = ctx.createGain(); g.gain.value = 0.5; o.connect(g).connect(sh); o.start(t); srcs.push(o); oscs.push(o);
    }
    const vib = vibrato(ctx, t, oscs, p.vib_rate, p.vib_depth, 0.2); if (vib) srcs.push(vib);
    if (p.breath > 0) { const ns = noiseSrc(ctx, t), bp = ctx.createBiquadFilter(); bp.type = "bandpass"; bp.frequency.value = Math.min(15000, f * 2.5); bp.Q.value = 1; const g = ctx.createGain(); g.gain.value = p.breath * 0.4; ns.connect(bp).connect(g).connect(amp); srcs.push(ns); }
    const voice = makeVoice(this, amp, srcs, p.release, (when) => { this.held = Math.max(0, this.held - 1); if (!this.held) this.stopDrone(when + p.release); });
    if (dur) voice.stop(t + dur);
    this.track(pitch, voice);
  }
  allOff(t) { super.allOff(t); this.held = 0; this.stopDrone(t); }
}
Mezwed.DEFS = [
  { k: "source", label: "Reed", kind: "select", opts: ["sawtooth", "square", "triangle"], labels: ["Double reed", "Shawm", "Cane flute"], def: "sawtooth", group: "Chanter" },
  { k: "chanters", label: "Chanters", min: 0, max: 25, def: 7, unit: "ct", group: "Chanter" },
  { k: "nasal", label: "Nasal", min: 0, max: 1, def: 0.65, group: "Chanter" },
  { k: "formant", label: "Formant", min: 500, max: 3500, def: 1300, unit: "Hz", log: true, group: "Chanter" },
  { k: "drive", label: "Drive", min: 0, max: 1, def: 0.35, group: "Chanter" },
  { k: "breath", label: "Breath", min: 0, max: 1, def: 0.15, group: "Chanter" },
  { k: "ornament", label: "Ornament", min: 0, max: 1, def: 0.55, group: "Style" },
  { k: "vib_rate", label: "Vib rate", min: 1, max: 9, def: 6, unit: "Hz", group: "Style" },
  { k: "vib_depth", label: "Vib depth", min: 0, max: 60, def: 14, unit: "ct", group: "Style" },
  { k: "drone", label: "Drone", kind: "toggle", def: 0, group: "Drone" },
  { k: "drone_pitch", label: "Drone note", min: 36, max: 72, step: 1, def: 50, group: "Drone", fmt: (v) => noteName(Math.round(v)) },
  { k: "drone_level", label: "Drone level", min: 0, max: 1, def: 0.4, group: "Drone" },
  { k: "attack", label: "Attack", min: 0.005, max: 0.6, def: 0.03, unit: "s", group: "Shape" },
  { k: "release", label: "Release", min: 0.02, max: 1.5, def: 0.12, unit: "s", group: "Shape" },
  { k: "octave", label: "Octave", min: -2, max: 2, step: 1, def: 0, group: "Shape", bipolar: true },
  { k: "volume", label: "Volume", min: 0, max: 1, def: 0.42, group: "Shape" },
];
Mezwed.PRESETS = {
  "Mezwed": {}, "Mezwed + Drone": { drone: 1 }, "Mezwed Wedding": { drive: 0.75, ornament: 0.95, nasal: 0.8, vib_depth: 20, volume: 0.33 },
  "Zokra": { source: "square", nasal: 0.9, formant: 2200, drive: 0.5, ornament: 0.7, octave: 1 },
  "Gasba": { source: "triangle", nasal: 0.2, formant: 1100, drive: 0, breath: 0.75, ornament: 0.5, vib_depth: 28, vib_rate: 5.2, attack: 0.09 },
  "Gasba (low)": { source: "triangle", nasal: 0.15, formant: 900, drive: 0, breath: 0.85, vib_depth: 22, octave: -1, attack: 0.12 },
};

/* ================================================================== CITRA: layer up to four instruments in one channel */
const CITRA_ENGINES = () => Object.keys(INSTRUMENTS).filter((k) => k !== "sampler" && k !== "citra");
class Citra extends Instrument {
  constructor(ctx, out, p, ch, opts = {}) {
    super(ctx, out, p); this.ch = ch; this.opts = opts; this.layers = [null, null, null, null];
    this.master = ctx.createGain(); this.master.connect(out);
    this.update(p);
  }
  update(p) {
    this.p = p; this.master.gain.value = p.volume;
    for (let i = 0; i < 4; i++) {
      const k = `l${i + 1}_`, on = !!p[k + "on"] && INSTRUMENTS[p[k + "engine"]], sig = on ? `${p[k + "engine"]}|${p[k + "preset"]}` : "";
      let L = this.layers[i];
      if (L && L.sig !== sig) { L.inst.dispose(); try { L.gain.disconnect(); } catch (e) {} this.layers[i] = L = null; }
      if (on && !L) {
        const gain = this.ctx.createGain(), pan = this.ctx.createStereoPanner(); gain.connect(pan).connect(this.master);
        const eng = p[k + "engine"], cls = INSTRUMENTS[eng].cls;
        const preset = cls.PRESETS[p[k + "preset"]] ? p[k + "preset"] : Object.keys(cls.PRESETS)[0];
        L = this.layers[i] = { sig, gain, pan, eng, inst: new cls(this.ctx, gain, resolveParams(eng, preset, {}), this.ch, this.opts) };
      }
      if (L) { L.gain.gain.value = p[k + "vol"]; L.pan.pan.value = p[k + "pan"]; L.oct = p[k + "oct"]; }
    }
  }
  noteOn(t, pitch, vel = 100, dur = null) { for (const L of this.layers) if (L) L.inst.noteOn(t, pitch + 12 * L.oct, vel, dur); this.track(pitch, { stop: () => {} }); }
  noteOff(t, pitch) { for (const L of this.layers) if (L) L.inst.noteOff(t, pitch + 12 * L.oct); this.voices.delete(pitch); }
  allOff(t) { for (const L of this.layers) if (L) L.inst.allOff(t); this.voices.clear(); this.all.clear(); }
  ready() { return Promise.all(this.layers.filter(Boolean).map((L) => L.inst.ready())); }
  finalize() { for (const L of this.layers) if (L && L.inst.finalize) L.inst.finalize(); }
  dispose() { for (const L of this.layers) if (L) L.inst.dispose(); }
  levels() { return this.layers.map((L) => (L ? L.inst.all.size + L.inst.voices.size : -1)); }
}
Citra.DEFS = [1, 2, 3, 4].flatMap((i) => [
  { k: `l${i}_on`, label: "On", kind: "toggle", def: i === 1 ? 1 : 0, group: `Layer ${i}` },
  { k: `l${i}_engine`, label: "Instrument", kind: "engine", def: ["keys", "supersaw", "strings", "osc3"][i - 1], group: `Layer ${i}` },
  { k: `l${i}_preset`, label: "Preset", kind: "preset", def: ["Electric Piano", "Wide Pad", "String Ensemble", "Sub Bass"][i - 1], group: `Layer ${i}` },
  { k: `l${i}_vol`, label: "Level", min: 0, max: 1.5, def: 0.8, group: `Layer ${i}` },
  { k: `l${i}_pan`, label: "Pan", min: -1, max: 1, def: 0, bipolar: true, group: `Layer ${i}` },
  { k: `l${i}_oct`, label: "Octave", min: -2, max: 2, step: 1, def: 0, bipolar: true, group: `Layer ${i}` },
]).concat([{ k: "volume", label: "Volume", min: 0, max: 1.5, def: 0.9, group: "Master" }]);
const L4 = (a, b, c, d) => { const o = {}; [a, b, c, d].forEach((x, i) => { const k = `l${i + 1}_`; if (!x) { o[k + "on"] = 0; return; } o[k + "on"] = 1; o[k + "engine"] = x[0]; o[k + "preset"] = x[1]; o[k + "vol"] = x[2] ?? 0.8; o[k + "oct"] = x[3] ?? 0; o[k + "pan"] = x[4] ?? 0; }); return o; };
Citra.PRESETS = {
  "Piano + Pad": L4(["keys", "Electric Piano", 0.9], ["supersaw", "Wide Pad", 0.35]),
  "Cinematic Ensemble": L4(["strings", "Cinematic Strings", 0.9], ["brass", "French Horn", 0.45], ["mallets", "Celesta", 0.3, 1], ["membrane", "Timpani", 0.5, -1]),
  "Orchestra Hit": L4(["strings", "Staccato Strings", 1], ["brass", "Brass Stab", 0.8], ["membrane", "Taiko", 0.6, -1]),
  "Oriental Ensemble": L4(["pluck", "Oud", 0.9], ["winds", "Ney", 0.5, 0, -0.3], ["strings", "Arabic Violin", 0.45, 0, 0.3]),
  "Tunisian Wedding": L4(["mezwed", "Mezwed Wedding", 0.9], ["membrane", "Tunisian Darbouka", 0.6, -1], ["membrane", "Bendir", 0.5, -2]),
  "Lush Stack": L4(["supersaw", "Wide Pad", 0.6], ["strings", "String Ensemble", 0.6], ["keys", "Glass Keys", 0.4, 1]),
  "Big Lead": L4(["osc3", "Saw Lead", 0.8], ["supersaw", "Trance Lead", 0.5], ["brass", "Synth Brass", 0.4, -1]),
  "Bell Pad": L4(["mallets", "Tubular Bells", 0.5], ["supersaw", "Dark Pad", 0.6], ["keys", "Bell", 0.4, 1]),
  "Bass Stack": L4(["bass808", "Trap 808", 0.9], ["osc3", "Square Bass", 0.4]),
  "Jazz Combo": L4(["keys", "Mellow Rhodes", 0.8], ["mallets", "Vibraphone", 0.5], ["brass", "Muted Trumpet", 0.4, 1]),
};

/* ------------------------------------------------------------------ register */
Object.assign(INSTRUMENTS, {
  winds: { label: "Musi Winds", cls: Winds, color: "#D9A066", about: "Flute, clarinet, oboe, sax, ney", family: "Orchestra", glyph: "flute", skin: "winds" },
  brass: { label: "Musi Brass", cls: Brass, color: "#F2C14E", about: "Trumpet, trombone, horn, sections", family: "Orchestra", glyph: "horn", skin: "brass" },
  strings: { label: "Musi Strings", cls: Strings, color: "#B5653A", about: "Bowed violin, viola, cello, ensembles", family: "Orchestra", glyph: "violin", skin: "strings" },
  mallets: { label: "Musi Mallets", cls: Mallets, color: "#C0874A", about: "Marimba, vibes, bells, kalimba, steel drum", family: "Percussion", glyph: "mallet", skin: "mallets" },
  membrane: { label: "Musi Percussion", cls: Membrane, color: "#D7B98E", about: "Darbuka, bendir, riq, tabla, taiko, timpani", family: "Percussion", glyph: "drum", skin: "perc" },
  mezwed: { label: "Musi Mezwed", cls: Mezwed, color: "#E70013", about: "Tunisian mezwed, zokra and gasba", family: "Tunisian", glyph: "crescent", skin: "tunis" },
  citra: { label: "Musi Citra", cls: Citra, color: "#FFB627", about: "Layer up to 4 instruments in one channel", family: "Layers", glyph: "citrus", skin: "citra" },
});
Object.assign(INSTRUMENTS.sampler, { family: "Samples", glyph: "wave" });
Object.assign(INSTRUMENTS.osc3, { family: "Synths", glyph: "wave" });
Object.assign(INSTRUMENTS.bass808, { family: "Synths", glyph: "bolt" });
Object.assign(INSTRUMENTS.keys, { family: "Keys", glyph: "piano", skin: "keys" });
Object.assign(INSTRUMENTS.supersaw, { family: "Synths", glyph: "waves" });
Object.assign(INSTRUMENTS.pluck, { family: "Plucked", glyph: "oud", skin: "pluck" });
Object.assign(INSTRUMENTS.organ, { family: "Keys", glyph: "bars", skin: "keys" });

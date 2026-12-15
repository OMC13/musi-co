/* Musi-Co Voice Live: your voice plays the instruments as you make the sound.
   - Melody: hum, sing or whistle and the selected instrument follows your pitch, locked to a key and scale if you like.
   - Chords: each sung note plays a chord that fits the key.
   - Beatbox: kick, snare, hat and open hat sounds from your mouth fire drum sounds the moment you make them.
     Train it on your own sounds (a few of each) and it learns your voice.
   The listening runs in the audio thread (worklets.js, "voicelive"); here it is decided what to play. Nothing to download. */
"use strict";

/* ================================================================== THE CORE (no page needed: tests run it in Node) */
const VL = {
  CLASSES: ["kick", "snare", "hat", "ohat"],
  LABEL: { kick: "Kick", snare: "Snare", hat: "Hat", ohat: "Open hat" },
  HINT: { kick: "“b”, “bm”, “dum”", snare: "“pf”, “k”, “psh”", hat: "“ts”, “t”", ohat: "“tssss”" },
  COLOR: { kick: "#FF5A3C", snare: "#2FD3B5", hat: "#E8B04B", ohat: "#C98BFF" },
  NAMES: ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"],
  SCALES: { chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10], hijaz: [0, 1, 4, 5, 7, 8, 10],
    mpent: [0, 3, 5, 7, 10], Mpent: [0, 2, 4, 7, 9], blues: [0, 3, 5, 6, 7, 10], dorian: [0, 2, 3, 5, 7, 9, 10] },
  SCALE_LABEL: { chromatic: "Every note", major: "Major", minor: "Minor", hijaz: "Hijaz", mpent: "Minor pentatonic", Mpent: "Major pentatonic", blues: "Blues", dorian: "Dorian", custom: "My notes" },
  KEY_PROFILE: { major: [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88], minor: [6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17] },

  midi: (f) => 69 + 12 * Math.log2(f / 440),
  name: (p) => VL.NAMES[((Math.round(p) % 12) + 12) % 12] + (Math.floor(Math.round(p) / 12) - 1),

  /* ---- beatbox: what kind of hit */
  vec: (f) => [f.low, f.lmid, f.mid, f.high, Math.log2(Math.max(50, f.cen)) / 14, f.zcr],
  rule(f) {
    if (f.low + f.lmid > 0.5 && f.cen < 2500) return "kick";
    if (f.high > 0.6 || f.cen > 9000) return "hat";
    return "snare";
  },
  /* training: a few examples of each sound; the nearest sound wins, each measure scaled by how much it varies */
  classify(f, train) {
    const v = VL.vec(f), have = VL.CLASSES.filter((c) => (train?.[c] || []).length);
    if (have.length < 2) { const c = VL.rule(f); return { cls: have.length === 1 && c === "hat" && have[0] === "ohat" ? "hat" : c, conf: 0.5, how: "rule" }; }
    const all = have.flatMap((c) => train[c]), D = v.length, mean = Array(D).fill(0), sd = Array(D).fill(0);
    for (const x of all) for (let i = 0; i < D; i++) mean[i] += x[i] / all.length;
    for (const x of all) for (let i = 0; i < D; i++) sd[i] += (x[i] - mean[i]) ** 2 / all.length;
    for (let i = 0; i < D; i++) sd[i] = Math.max(0.03, Math.sqrt(sd[i]));
    const dist = (a, b) => { let s = 0; for (let i = 0; i < D; i++) s += ((a[i] - b[i]) / sd[i]) ** 2; return Math.sqrt(s); };
    // average of the 2 closest examples of each sound (robust to one odd take)
    const score = have.map((c) => { const ds = train[c].map((x) => dist(v, x)).sort((a, b) => a - b); return [c, (ds[0] + (ds[1] ?? ds[0])) / 2]; }).sort((a, b) => a[1] - b[1]);
    const [b1, b2] = score;
    return { cls: b1[0], conf: b2 ? b2[1] / (b1[1] + b2[1] + 1e-9) : 1, how: "trained" };
  },
  velocity(peak) { const db = 20 * Math.log10(Math.max(peak, 1e-5)); return Math.max(20, Math.min(127, Math.round(20 + ((db + 46) / 44) * 107))); },
  melodyVelocity(rms) { const db = 20 * Math.log10(Math.max(rms, 1e-5)); return Math.max(30, Math.min(127, Math.round(35 + ((db + 48) / 40) * 92))); },

  /* ---- melody: which notes are allowed */
  allowed(root, scale, custom) {
    if (scale === "custom") return custom && custom.some(Boolean) ? custom.slice() : Array(12).fill(true);
    const a = Array(12).fill(false); for (const s of VL.SCALES[scale] || VL.SCALES.chromatic) a[(root + s) % 12] = true; return a;
  },
  snap(m, allowed) {
    const r = Math.round(m);
    if (!allowed || allowed[((r % 12) + 12) % 12]) return r;
    for (let k = 1; k < 12; k++) {
      const dn = r - k, up = r + k, okD = allowed[((dn % 12) + 12) % 12], okU = allowed[((up % 12) + 12) % 12];
      if (okD && okU) return m - dn <= up - m ? dn : up;
      if (okD) return dn; if (okU) return up;
    }
    return r;
  },
  detectKey(hist) { // hist: time spent on each of the 12 notes
    let best = null;
    const mean = (a) => a.reduce((s, v) => s + v, 0) / a.length, hm = mean(hist);
    for (const mode of ["major", "minor"]) {
      const P = VL.KEY_PROFILE[mode], pm = mean(P);
      for (let r = 0; r < 12; r++) {
        let num = 0, a = 0, b = 0;
        for (let i = 0; i < 12; i++) { const x = hist[(i + r) % 12] - hm, y = P[i] - pm; num += x * y; a += x * x; b += y * y; }
        const c = num / Math.sqrt(a * b || 1);
        if (!best || c > best.r) best = { root: r, mode, r: c };
      }
    }
    return best;
  },
  /* a chord on a sung note, built from the allowed notes (so it fits the key) */
  chord(p, allowed, type) {
    if (type === "power") return [p, p + 7, p + 12];
    if (type === "octave") return [p, p + 12];
    const n = type === "seventh" ? 4 : 3;
    if (!allowed || allowed.every(Boolean)) return [0, 4, 7, 10].slice(0, n).map((i) => p + i);
    const out = [p]; let q = p;
    while (out.length < n) { let steps = 0; while (steps < 2) { q++; if (allowed[((q % 12) + 12) % 12]) steps++; } out.push(q); }
    return out;
  },

  /* ---- melody: from 5 ms pitch readings to notes on and off */
  Tracker: class {
    constructor(o = {}) { this.o = Object.assign({ minConf: 0.72, onFrames: 2, offFrames: 4, changeFrames: 3, hyst: 0.6, octave: 0, allowed: null }, o); this.reset(); }
    reset() { this.note = null; this.raw = null; this.cand = null; this.unv = 0; this.chg = 0; this.hist = []; this.peak = 0; }
    feed(fr) {
      const o = this.o, ev = [];
      const voiced = fr.f > 55 && fr.f < 1400 && fr.conf >= o.minConf;
      if (!voiced) {
        this.cand = null; this.hist = []; this.chg = 0;
        if (this.note !== null && ++this.unv >= o.offFrames) { ev.push({ type: "off", p: this.note, t: fr.t }); this.note = null; this.raw = null; }
        return ev;
      }
      this.unv = 0;
      const m = VL.midi(fr.f);
      this.hist.push(m); if (this.hist.length > 3) this.hist.shift();
      const med = [...this.hist].sort((a, b) => a - b)[this.hist.length >> 1];
      this.raw = med;
      const target = VL.snap(med, o.allowed) + 12 * o.octave;
      if (this.note === null) {
        if (this.cand && Math.abs(med - this.cand.m) < 0.5) { this.cand.n++; this.cand.rms = Math.max(this.cand.rms, fr.rms); }
        else this.cand = { m: med, n: 1, rms: fr.rms, t: fr.t };
        if (this.cand.n >= o.onFrames) { this.note = target; this.center = Math.round(med); ev.push({ type: "on", p: target, v: VL.melodyVelocity(this.cand.rms), t: this.cand.t }); this.cand = null; }
      } else {
        // stay on a note until the voice clearly moves away from it (bends and vibrato don't retrigger)
        if (Math.abs(med - this.center) > o.hyst && target !== this.note) this.chg++; else this.chg = 0;
        if (this.chg >= o.changeFrames) {
          ev.push({ type: "off", p: this.note, t: fr.t }, { type: "on", p: target, v: VL.melodyVelocity(fr.rms), t: fr.t, legato: true });
          this.note = target; this.center = Math.round(med); this.chg = 0;
        }
      }
      return ev;
    }
  },
};
if (typeof module !== "undefined") module.exports = { VL };

/* ================================================================== THE WINDOW */
if (typeof window !== "undefined") {
  var VLS = Object.assign({ mode: "melody", key: "auto", scale: "chromatic", custom: Array(12).fill(true), octave: 0, chord: "triad", sens: 0.5, gate: 0.5, monitor: false, q: 0.25 },
    (() => { try { return JSON.parse(localStorage.getItem("voicelive")) || {}; } catch (e) { return {}; } })());
  const vlSave = () => { try { localStorage.setItem("voicelive", JSON.stringify(VLS)); } catch (e) {} };
  /* your trained sounds belong to your voice, not to a song */
  const VLT = (() => { try { return JSON.parse(localStorage.getItem("voicelive:train")) || {}; } catch (e) { return {}; } })();
  const vlTrainSave = () => { try { localStorage.setItem("voicelive:train", JSON.stringify(VLT)); } catch (e) {} };
  const TRAIN_N = 6;

  const vl = { node: null, sink: null, on: false, trk: null, trail: [], last: null, held: new Map(), playing: [], keyHist: Array(12).fill(0), learnHist: Array(12).fill(0),
    training: null, flash: {}, lastHit: null, err: "" };

  /* which channel each drum sound plays, kept with the song */
  function vlCfg(d = S.d) { return d.voicelive || {}; }
  function autoPad(cls, d = S.d) {
    // best name first: a "Snare" beats a "Clap" for the snare sound
    const res = { kick: [/kick/i, /\bbd\b|doum|808/i], snare: [/snare|\bsd\b/i, /clap|tek|rim/i], hat: [/^(?!.*open).*(hat|\bhh\b)/i, /sak|shaker/i], ohat: [/open/i, /ohh|\boh\b|crash|ride/i] }[cls];
    for (const re of res) { const ch = d.channels.find((c) => c.type === "sampler" && re.test(c.name || "")); if (ch) return ch.id; }
    return null;
  }
  function padCh(cls) { const id = vlCfg().pads?.[cls]; return id && Song.channel(S.d, id) ? id : autoPad(cls); }
  function melodyCh() { const id = vlCfg().ch; return id && Song.channel(S.d, id) ? id : S.selCh; }
  function setCfg(fn) { edit((d) => { const c = JSON.parse(JSON.stringify(d.voicelive || {})); fn(c); d.voicelive = c; }); }

  function curAllowed() {
    if (VLS.scale === "chromatic") return null;
    if (VLS.scale === "custom") return VL.allowed(0, "custom", VLS.custom);
    const k = vlKey(); return k == null ? null : VL.allowed(k, VLS.scale, null);
  }
  function vlKey() {
    if (VLS.key !== "auto") return +VLS.key;
    const tot = vl.keyHist.reduce((a, b) => a + b, 0);
    return tot > 1.5 ? VL.detectKey(vl.keyHist).root : null; // listen a little before locking to a key
  }
  function detectedKey() { const tot = vl.keyHist.reduce((a, b) => a + b, 0); return tot > 1.5 ? VL.detectKey(vl.keyHist) : null; }

  /* ---- the microphone and the listener */
  async function vlStart() {
    vl.err = "";
    try { await Mic.open(); } catch (e) { vl.err = "The microphone could not be opened: " + e.message; WM.render("voicelive"); return; }
    E.resume();
    if (!vl.node) {
      vl.node = new AudioWorkletNode(E.ctx, "voicelive", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1] });
      vl.sink = E.ctx.createGain(); vl.sink.gain.value = 0;
      vl.node.connect(vl.sink).connect(E.ctx.destination);
      vl.node.port.onmessage = (e) => vlMsg(e.data);
    }
    try { Mic.gain.connect(vl.node); } catch (e) {}
    vl.on = true; vl.trk = new VL.Tracker({ octave: VLS.octave, allowed: curAllowed() });
    vlMode(); if (VLS.monitor) Mic.setMonitor(true, Mic.cfg().monVol);
    WM.render("voicelive");
  }
  function vlStop() {
    allOff();
    vl.on = false; vl.training = null;
    if (VLS.monitor) Mic.setMonitor(false, Mic.cfg().monVol);
    if (vl.node) { vl.node.port.postMessage({ mode: "off" }); try { Mic.gain && Mic.gain.disconnect(vl.node); } catch (e) {} }
    if (!Mic.recording && !AudioCfg.get().monitor) Mic.close();
    if (WM.isOpen("voicelive")) WM.render("voicelive");
  }
  function vlMode() {
    if (!vl.node) return;
    vl.node.port.postMessage({ mode: !vl.on ? "off" : VLS.mode === "beat" ? "beat" : "pitch", sens: VLS.sens, gate: VLS.gate });
    if (vl.trk) { vl.trk.o.octave = VLS.octave; vl.trk.o.allowed = curAllowed(); }
  }
  function vlMsg(m) {
    if (m.type === "hit") onHit(m);
    else if (m.type === "pitch") onPitch(m);
  }

  /* ---- beatbox */
  function onHit(m) {
    const f = m.f;
    if (vl.training) {
      const c = vl.training; (VLT[c] = VLT[c] || []).push(VL.vec(f)); if (VLT[c].length > 12) VLT[c].shift();
      vl.flash[c] = performance.now(); vl.lastHit = { cls: c, how: "training", v: VL.velocity(f.peak) };
      if (++vl.trainCount >= TRAIN_N) { vl.training = null; toast(`${VL.LABEL[c]} learned. Beatbox away.`); }
      vlTrainSave(); WM.render("voicelive");
      return;
    }
    const r = VL.classify(f, VLT), v = VL.velocity(f.peak), ch = padCh(r.cls);
    vl.flash[r.cls] = performance.now(); vl.lastHit = { cls: r.cls, how: r.how, v, conf: r.conf };
    if (!ch) return;
    const c = Song.channel(S.d, ch), note = c?.root || 60;
    E.keyOn(ch, note, v);
    setTimeout(() => E.keyOff(ch, note), 250);
    if (S.recArmed && E.playing && S.d.mode !== "song") padRecord({ ch, note }, v, beatOf(m.t));
  }
  /* the song position when the sound started (the hit is known about 12 ms later) */
  function beatOf(t) { const L = Song.loopBeats(S.d), b = E.beatAt(Math.min(t, E.ctx.currentTime)); return ((b % L) + L) % L; }

  /* ---- melody and chords */
  function onPitch(fr) {
    const now = performance.now();
    vl.trail.push({ at: now, m: fr.f > 0 && fr.conf > 0.6 ? VL.midi(fr.f) : null, rms: fr.rms });
    while (vl.trail.length && now - vl.trail[0].at > 4000) vl.trail.shift();
    if (!vl.trk) return;
    for (const ev of vl.trk.feed(fr)) {
      if (ev.type === "on") noteOn(ev); else noteOff(ev);
    }
    if (vl.trk.note !== null) {
      const pc = ((Math.round(vl.trk.raw) % 12) + 12) % 12;
      vl.keyHist[pc] += 0.005; vl.learnHist[pc] += 0.005;
      // keep the key detection about the last minute or so
      if (vl.keyHist.reduce((a, b) => a + b, 0) > 40) for (let i = 0; i < 12; i++) vl.keyHist[i] *= 0.5;
    }
  }
  function noteOn(ev) {
    const ch = melodyCh(); if (!ch) { vl.err = "Pick a sound for your voice: select a channel in the channel rack."; return; }
    let al = curAllowed();
    if (!al && VLS.mode === "chords") { const k = detectedKey(); al = k ? VL.allowed(k.root, k.mode, null) : VL.allowed(((ev.p % 12) + 12) % 12, "major", null); }
    const ps = VLS.mode === "chords" ? VL.chord(ev.p, al, VLS.chord) : [ev.p];
    for (const p of ps) E.keyOn(ch, p, ev.v);
    const start = E.playing && S.recArmed && S.d.mode !== "song" ? beatOf(ev.t) : null;
    vl.playing = ps.map((p) => ({ ch, p, v: ev.v, start }));
  }
  function noteOff() {
    for (const n of vl.playing) {
      E.keyOff(n.ch, n.p);
      if (n.start !== null && E.playing) writeNote(n, E.position());
    }
    vl.playing = [];
  }
  function allOff() { noteOff(); if (vl.trk) vl.trk.reset(); }
  function writeNote(n, end) {
    const q = VLS.q || 0;
    const L = Song.loopBeats(S.d); if (end < n.start) end += L;
    const s = q ? Math.round(n.start / q) * q : +n.start.toFixed(3), e = q ? Math.round(end / q) * q : +end.toFixed(3);
    const note = { id: uid(), p: n.p, s: Math.max(0, s % L), d: Math.max(q || 0.0625, e - s), v: n.v };
    editQuiet((d) => { const pt = Song.pattern(d); const c = pt.data[n.ch] || (pt.data[n.ch] = { steps: [], notes: [] }); c.notes = [...(c.notes || []), note]; });
    clearTimeout(S.recT); S.recT = setTimeout(commit, 400);
  }

  /* ---- record what you play into the current pattern */
  function vlRecord() {
    if (S.recArmed && E.playing) { S.recArmed = false; E.stop(); allOff(); UI.renderTop(); WM.render("voicelive"); return; }
    if (S.d.mode === "song") edit((d) => (d.mode = "pat"));
    S.recArmed = true; if (!vl.on) vlStart();
    if (!E.playing) E.play(0);
    UI.renderTop(); WM.render("voicelive");
  }

  var openVoiceLive = function (mode) {
    if (mode) { VLS.mode = mode; vlSave(); }
    WM.open("voicelive", { icon: "voicelive", title: "Voice Live", keep: true, x: Math.max(30, innerWidth / 2 - 430), y: 40, w: 860, h: 600, color: "#FF8A3D", render: renderVoiceLive,
      onClose: () => vlStop() });
    if (!vl.on) vlStart();
  };
  window.openVoiceLive = openVoiceLive;

  /* ---- drawing */
  function sel(label, value, opts, on, cls = "") {
    const s = h("select", { "aria-label": label }, ...opts.map(([v, t]) => h("option", { value: v, selected: String(v) === String(value) }, t)));
    s.addEventListener("change", () => on(s.value));
    return h("label", { class: "vl-field " + cls }, h("span", {}, label), s);
  }
  function chOptions(filter) { return S.d.channels.filter(filter).map((c) => [c.id, c.name]); }

  /* any sound as a Voice Live sound: a file from the computer, a sound or instrument from the Browser, or a new instrument */
  const MELODIC = { track: 1, hold: 1, cut: 0, release: 0.3 }, ONESHOT = { track: 0 };
  const MORE = [["__file", "＋ A sound from my computer…"], ["__inst", "＋ A new instrument…"]];
  async function tuneRoot(id) {
    const ch = Song.channel(S.d, id); if (!ch || ch.type !== "sampler") return;
    const r = detectRoot(await loadSample(ch.sample));
    if (r != null) edit((d) => { const c = Song.channel(d, id); if (c) c.root = Math.max(36, Math.min(84, r)); });
  }
  async function uploadSound(file, melodic) {
    const fd = new FormData(); fd.append("file", file);
    try {
      const r = await api("POST", "/api/media/upload", null, fd);
      const id = addChannel({ type: "sampler", sample: r.src, name: r.name, params: melodic ? MELODIC : ONESHOT });
      if (melodic) await tuneRoot(id);
      return id;
    } catch (e) { toast(e.message, true); return null; }
  }
  async function pickSound(melodic, assign, anchor) {
    const v = await new Promise((res) => {
      if (anchor === "__file") return res("__file");
      const before = new Set(S.d.channels.map((c) => c.id));
      const wrap = (items) => items.map((it) => (it && typeof it === "object" && !it.header ? { ...it, sub: it.sub ? wrap(it.sub) : undefined, on: it.on ? () => { it.on(); const n = S.d.channels.find((c) => !before.has(c.id)); res(n ? n.id : null); } : undefined } : it));
      const skip = new Set(["Plugin library…", "Sampler (empty)", "Sampler from file…", "Get free plugins…"]);
      Menu.at(anchor, wrap(addChannelMenu().filter((it) => !(it && skip.has(it.label)))));
    });
    let id = v;
    if (v === "__file") { const [f] = await pickFile("audio/*,.wav,.mp3,.ogg,.flac,.aif,.aiff"); if (!f) return; id = await uploadSound(f, melodic); }
    if (!id) return;
    if (melodic) { const c = Song.channel(S.d, id); if (c?.type === "sampler" && !c.params?.track) edit((d) => { const cc = Song.channel(d, id); cc.params = { ...(cc.params || {}), ...MELODIC }; }); }
    setCfg(assign.bind(null, id));
    toast(`${Song.channel(S.d, id)?.name || "Sound"} is ready in Voice Live.`);
  }
  /* drop a sound from the Browser or a file from the computer onto a pad or the Sound field */
  function soundDrop(el, melodic, assign) {
    el.addEventListener("dragover", (e) => { e.preventDefault(); el.classList.add("vl-drop"); });
    el.addEventListener("dragleave", () => el.classList.remove("vl-drop"));
    el.addEventListener("drop", async (e) => {
      e.preventDefault(); e.stopPropagation(); el.classList.remove("vl-drop");
      const m = dragData(e); let id = null;
      if (m) { id = dropIntoRack(m, melodic ? MELODIC : ONESHOT); if (id && melodic && m.kind === "sample") await tuneRoot(id); }
      else if (e.dataTransfer.files?.length) id = await uploadSound(e.dataTransfer.files[0], melodic);
      if (id) { setCfg(assign.bind(null, id)); toast(`${Song.channel(S.d, id)?.name || "Sound"} is ready in Voice Live.`); }
    });
    return el;
  }

  function renderVoiceLive(b) {
    b.innerHTML = ""; b.classList.add("vl");
    const tools = WM.wins.voicelive.tools; tools.innerHTML = "";
    const tab = (k, label) => h("button", { class: "vl-tab" + (VLS.mode === k ? " on" : ""), onclick: () => { allOff(); VLS.mode = k; vlSave(); vlMode(); WM.render("voicelive"); } }, label);
    const recOn = S.recArmed && E.playing;
    b.append(h("div", { class: "vl-top" },
      h("button", { class: "vl-power" + (vl.on ? " on" : ""), "data-tip": vl.on ? "Stop listening" : "Start listening", onclick: () => (vl.on ? vlStop() : vlStart()) }, glyphSvg("mic", "currentColor", 18), vl.on ? "Listening" : "Off"),
      levelMeter(() => Mic.level(), "lmeter vl-meter"),
      h("div", { class: "vl-tabs" }, tab("melody", "Melody"), tab("chords", "Chords"), tab("beat", "Beatbox")),
      h("span", { class: "spacer" }),
      h("label", { class: "vl-check", "data-tip": "Hear your own voice too. Use headphones." }, h("input", { type: "checkbox", checked: !!VLS.monitor, onchange: (e) => { VLS.monitor = e.target.checked; vlSave(); if (vl.on) Mic.setMonitor(VLS.monitor, Mic.cfg().monVol); } }), "Hear my mic"),
      h("button", { class: "vl-rec" + (recOn ? " on" : ""), "data-tip": "Plays the pattern and writes what you perform into it", onclick: vlRecord }, h("i", { class: "recdot" }), recOn ? "Stop recording" : "Record into pattern")));
    if (vl.err) b.append(h("div", { class: "vl-err" }, vl.err));
    if (VLS.mode === "beat") renderBeat(b); else renderMelody(b);
  }

  function renderMelody(b) {
    const chords = VLS.mode === "chords";
    const stage = h("div", { class: "vl-stage" });
    const big = h("canvas", { class: "vl-dial" }), trail = h("canvas", { class: "vl-trail" });
    stage.append(big, trail);
    b.append(stage);
    S.scopes = S.scopes || {};
    S.scopes["vl:dial"] = { cv: big, draw: drawDial };
    S.scopes["vl:trail"] = { cv: trail, draw: drawTrail };

    // the notes you can land on
    const al = curAllowed() || Array(12).fill(true), dk = detectedKey();
    const keys = h("div", { class: "vl-keys" }, ...VL.NAMES.map((n, i) => h("button", { class: "vl-key" + (al[i] ? " on" : "") + (n.includes("#") ? " sharp" : ""), "data-pc": i,
      "data-tip": "Turn this note on or off (makes your own scale)", onclick: () => { const c = curAllowed() || Array(12).fill(true); c[i] = !c[i]; VLS.custom = c; VLS.scale = "custom"; vlSave(); vlMode(); WM.render("voicelive"); } }, n)));
    const learn = h("button", { class: "btn sm", "data-tip": "Keeps only the notes you sang in the last while", onclick: () => {
      const tot = vl.learnHist.reduce((a, c) => a + c, 0); if (tot < 0.5) return toast("Sing or hum your melody first, then press this.");
      VLS.custom = vl.learnHist.map((v) => v / tot > 0.04); VLS.scale = "custom"; vl.learnHist = Array(12).fill(0); vlSave(); vlMode(); WM.render("voicelive"); } }, "Use the notes I sang");
    b.append(h("div", { class: "vl-row" }, keys, learn));

    const keyLabel = VLS.key === "auto" ? (dk ? `Auto · ${VL.NAMES[dk.root]} ${dk.mode}` : "Auto · listening…") : VL.NAMES[+VLS.key];
    const chList = chOptions((c) => c.type !== "audio");
    b.append(h("div", { class: "vl-row vl-ctrls" },
      (() => { const asg = (id, c) => { c.ch = id; }, cur = vlCfg().ch && Song.channel(S.d, vlCfg().ch) ? vlCfg().ch : "";
        const f = sel("Sound", cur, [["", `Selected channel${S.selCh && Song.channel(S.d, S.selCh) ? " · " + Song.channel(S.d, S.selCh).name : ""}`], ...chList, ...MORE],
          (v) => { if (v.startsWith("__")) { $("select", f).value = cur; pickSound(true, asg, v === "__file" ? "__file" : f); } else setCfg((c) => { c.ch = v || null; }); });
        f.dataset.tip = "Pick the sound your voice plays. You can also drop a sound from the Browser or a file from your computer here.";
        return soundDrop(f, true, asg); })(),
      VLS.scale === "custom" ? null : sel("Key", VLS.key, [["auto", keyLabel], ...VL.NAMES.map((n, i) => [i, n])], (v) => { VLS.key = v; vlSave(); vlMode(); WM.render("voicelive"); }),
      sel("Scale", VLS.scale, Object.keys(VL.SCALE_LABEL).filter((k) => k !== "custom" || VLS.scale === "custom").map((k) => [k, VL.SCALE_LABEL[k]]), (v) => { VLS.scale = v; vlSave(); vlMode(); WM.render("voicelive"); }),
      sel("Octave", VLS.octave, [[-2, "−2"], [-1, "−1"], [0, "As sung"], [1, "+1"], [2, "+2"]], (v) => { VLS.octave = +v; vlSave(); allOff(); vlMode(); }),
      chords ? sel("Chord", VLS.chord, [["triad", "Triad"], ["seventh", "Seventh"], ["power", "Power (5th)"], ["octave", "Octaves"]], (v) => { VLS.chord = v; vlSave(); }) : null,
      sel("Record timing", VLS.q, [[0.25, "Snap to 1/16"], [0.5, "Snap to 1/8"], [0, "Keep my feel"]], (v) => { VLS.q = +v; vlSave(); }),
      slider("Noise gate", VLS.gate, (v) => { VLS.gate = v; vlSave(); vlMode(); }, "Higher hears quieter humming; lower ignores room noise")));
    b.append(h("small", { class: "muted vl-foot" }, chords ? "Each note you sing plays a chord that fits the key. Hold notes; slide between them." : "Hum, sing or whistle. The sound follows you and stays on a note until you clearly move to the next one. Use headphones so the instrument doesn't get back into the mic."));
  }

  function slider(label, value, on, tip) {
    const sl = h("input", { type: "range", min: 0, max: 1, step: 0.05, value, "aria-label": label });
    sl.addEventListener("input", () => on(+sl.value));
    return h("label", { class: "vl-field", "data-tip": tip }, h("span", {}, label), sl);
  }

  function renderBeat(b) {
    const grid = h("div", { class: "vl-pads" });
    const drums = chOptions((c) => c.type === "sampler" || c.type === "synth" || c.type === "vst");
    for (const c of VL.CLASSES) {
      const n = (VLT[c] || []).length, tr = vl.training === c, id = padCh(c);
      const pad = h("div", { class: "vl-pad" + (tr ? " training" : ""), "data-cls": c, style: { "--c": VL.COLOR[c] } },
        h("div", { class: "vl-pad-name" }, VL.LABEL[c]), h("div", { class: "vl-pad-hint" }, VL.HINT[c]),
        h("div", { class: "vl-dots" }, ...Array.from({ length: TRAIN_N }, (_, i) => h("i", { class: i < Math.min(n, TRAIN_N) ? "on" : "" }))),
        (() => { const asg = (nid, cf) => { (cf.pads = cf.pads || {})[c] = nid; };
          const f = sel("Plays", id || "", [["", "Nothing"], ...drums, ...MORE], (v) => { if (v.startsWith("__")) { $("select", f).value = id || ""; pickSound(false, asg, v === "__file" ? "__file" : f); } else setCfg((cf) => { (cf.pads = cf.pads || {})[c] = v || null; }); }, "vl-plays");
          return f; })(),
        h("div", { class: "vl-pad-btns" },
          h("button", { class: "btn sm" + (tr ? " primary" : ""), onclick: () => { if (tr) vl.training = null; else { if (!vl.on) vlStart(); vl.training = c; vl.trainCount = 0; } WM.render("voicelive"); } }, tr ? `Listening… ${vl.trainCount}/${TRAIN_N}` : n ? "Train again" : "Train"),
          n ? h("button", { class: "btn sm", "data-tip": "Forget this sound", onclick: () => { delete VLT[c]; vlTrainSave(); WM.render("voicelive"); } }, "✕") : null));
      soundDrop(pad, false, (nid, cf) => { (cf.pads = cf.pads || {})[c] = nid; });
      pad.addEventListener("pointerdown", (e) => { if (e.target.closest("button,select")) return; vl.flash[c] = performance.now(); if (id) { const ch = Song.channel(S.d, id); E.keyOn(id, ch?.root || 60, 110); setTimeout(() => E.keyOff(id, ch?.root || 60), 250); } });
      grid.append(pad);
    }
    b.append(grid);
    const glow = h("canvas", { class: "vl-glow" });
    S.scopes = S.scopes || {}; S.scopes["vl:pads"] = { cv: glow, draw: drawPads };
    b.append(glow);
    const trained = VL.CLASSES.filter((c) => (VLT[c] || []).length).length;
    b.append(h("div", { class: "vl-row vl-ctrls" },
      slider("Sensitivity", VLS.sens, (v) => { VLS.sens = v; vlSave(); vlMode(); }, "Higher catches softer hits; lower ignores breaths and room noise"),
      h("span", { class: "muted" }, trained >= 2 ? `Using your trained sounds (${trained} of 4).` : "Works right away for kick, snare and hat. Train your own sounds for better results, and to use the open hat.")));
    b.append(h("small", { class: "muted vl-foot" }, "To train: press Train on a pad, then make that sound 6 times with short pauses. Each hit plays the pad's sound the moment you make it. Drop any sound from the Browser or your computer on a pad to use it."));
  }

  /* the big note and how in tune you are */
  function drawDial(g, w, hh) {
    g.clearRect(0, 0, w, hh);
    const cx = w / 2, cy = hh / 2, r = Math.min(w, hh) / 2 - 10;
    const t = vl.trail[vl.trail.length - 1], m = t && performance.now() - t.at < 120 ? t.m : null;
    const al = curAllowed();
    // ring of the 12 notes, allowed ones lit
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2 - Math.PI / 2, x = cx + Math.cos(a) * r * 0.86, y = cy + Math.sin(a) * r * 0.86;
      const on = !al || al[i], cur = vl.trk && vl.trk.note !== null && ((vl.trk.note % 12) + 12) % 12 === i;
      g.fillStyle = cur ? "#FF8A3D" : on ? "#ffffff30" : "#ffffff08";
      g.beginPath(); g.arc(x, y, cur ? 13 : 10, 0, Math.PI * 2); g.fill();
      g.fillStyle = cur ? "#14161B" : on ? "#ffffffcc" : "#ffffff40"; g.font = `${cur ? "bold " : ""}10px system-ui`; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(VL.NAMES[i], x, y);
    }
    // tuning arc: where you are between notes
    g.lineWidth = 6; g.lineCap = "round"; g.strokeStyle = "#ffffff14"; g.beginPath(); g.arc(cx, cy, r * 0.62, Math.PI * 1.15, Math.PI * 1.85); g.stroke();
    if (m !== null) {
      const cents = (m - Math.round(m)) * 100, a = Math.PI * 1.5 + (cents / 50) * Math.PI * 0.35;
      g.strokeStyle = Math.abs(cents) < 15 ? "#9BD04A" : "#E8B04B"; g.beginPath(); g.arc(cx, cy, r * 0.62, Math.min(a, Math.PI * 1.5), Math.max(a, Math.PI * 1.5)); g.stroke();
    }
    const playing = vl.trk && vl.trk.note !== null ? vl.trk.note : null;
    g.textAlign = "center"; g.textBaseline = "middle";
    g.fillStyle = playing !== null ? "#fff" : "#ffffff40"; g.font = `600 ${Math.round(r * 0.42)}px system-ui`;
    g.fillText(playing !== null ? VL.name(playing) : vl.on ? "—" : "Off", cx, cy - 4);
    g.font = "12px system-ui"; g.fillStyle = "#ffffff80";
    g.fillText(m !== null ? `you: ${VL.name(m)} ${((m - Math.round(m)) * 100 >= 0 ? "+" : "")}${Math.round((m - Math.round(m)) * 100)}¢` : vl.on ? "hum or sing" : "press Listening", cx, cy + r * 0.32);
  }
  /* the last 4 seconds of your pitch, with the notes you can land on as lanes */
  function drawTrail(g, w, hh) {
    g.fillStyle = "#0B0D11"; g.fillRect(0, 0, w, hh);
    const now = performance.now(), pts = vl.trail.filter((p) => p.m !== null);
    const center = pts.length ? pts.reduce((s, p) => s + p.m, 0) / pts.length : 60;
    const lo = Math.round(center) - 9, hi = lo + 18, Y = (m) => hh - ((m - lo) / (hi - lo)) * hh, X = (at) => w - ((now - at) / 4000) * w;
    const al = curAllowed();
    for (let p = lo; p <= hi; p++) {
      const pc = ((p % 12) + 12) % 12, on = !al || al[pc];
      g.fillStyle = on ? (VL.NAMES[pc].includes("#") ? "#ffffff06" : "#ffffff0c") : "#00000000";
      g.fillRect(28, Y(p + 0.5), w, Y(p - 0.5) - Y(p + 0.5) - 1);
      if (on) { g.fillStyle = "#ffffff55"; g.font = "10px system-ui"; g.textAlign = "left"; g.textBaseline = "middle"; g.fillText(VL.name(p), 2, Y(p)); }
    }
    // played notes as bars, your voice as a line
    g.lineWidth = 2; g.strokeStyle = "#FF8A3D"; g.beginPath(); let pen = false;
    for (const p of vl.trail) { if (p.m === null) { pen = false; continue; } const x = X(p.at), y = Y(p.m - 12 * 0); if (!pen) { g.moveTo(x, y); pen = true; } else g.lineTo(x, y); }
    g.stroke();
    if (vl.trk && vl.trk.note !== null) { const y = Y(vl.trk.note - 12 * VLS.octave); g.fillStyle = "#FF8A3D55"; g.fillRect(w - 60, y - 5, 60, 10); }
    if (!pts.length) { g.fillStyle = "#ffffff40"; g.font = "13px system-ui"; g.textAlign = "center"; g.fillText(vl.on ? "Your voice shows here as you sing" : "Press Listening to start", w / 2, hh / 2); }
  }
  /* pads light up on each hit */
  function drawPads(g, w, hh) {
    g.clearRect(0, 0, w, hh);
    const now = performance.now();
    for (const el of $$(".vl-pad")) { const c = el.dataset.cls, a = Math.max(0, 1 - (now - (vl.flash[c] || 0)) / 260); el.style.setProperty("--glow", a.toFixed(3)); }
    const lh = vl.lastHit;
    g.fillStyle = "#ffffff70"; g.font = "12px system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
    g.fillText(lh ? `Last: ${VL.LABEL[lh.cls]} · velocity ${lh.v}${lh.how === "trained" ? " · from your training" : lh.how === "training" ? " · learning" : ""}` : vl.on ? "Beatbox into the mic" : "Press Listening to start", w / 2, hh / 2);
  }
}

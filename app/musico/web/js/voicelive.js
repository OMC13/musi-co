/* Musi-Co Voice Live: your voice plays the instruments as you make the sound, like a vocal controller.
   - Pitch: hum, sing or whistle and the chosen instrument follows your pitch, locked to a key and scale if you like,
     or plays a chord on every note.
   - Triggers: your beatbox sounds (kick, snare, hats, bass, any sound you add) fire drum sounds the moment you make them.
     Train each on your own sound (a few takes) and it learns your voice.
   Both work at once (the Play page). The listening and deciding run in the audio thread (worklets.js with vlcore.js),
   which also plays the drum samples itself; here it is drawn, recorded, and anything that isn't a sample is played. */
"use strict";

if (typeof window !== "undefined") {
  const VLS = Object.assign({ tab: "play", trig: true, pitch: true, chordsOn: false, chord: "triad", key: "auto", scale: "chromatic", custom: Array(12).fill(true),
    octave: 0, sens: 0.4, gate: 0.5, monitor: false, q: 0.25, steady: 0.5, resp: "bal", both: true, instant: true, trigs: null, ai: true, cal: null },
    (() => { try { return JSON.parse(localStorage.getItem("voicelive")) || {}; } catch (e) { return {}; } })());
  if (VLS.v !== 2 && VLS.v !== 3) { VLS.sens = 0.4; VLS.gate = 0.5; }
  if (VLS.v !== 3) { // 0.7.2: one Play page with triggers and pitch together, your own list of triggers
    VLS.trig = true; VLS.pitch = true; VLS.chordsOn = VLS.mode === "chords"; VLS.resp = VLS.fast ? "fast" : "bal";
    VLS.tab = VLS.mode === "beat" ? "triggers" : "play"; delete VLS.mode; delete VLS.fast; VLS.v = 3;
  }
  if (!Array.isArray(VLS.trigs) || !VLS.trigs.length) VLS.trigs = VL.DEF_TRIGS.map((t) => ({ ...t, kind: t.id }));
  const vlSave = () => { try { localStorage.setItem("voicelive", JSON.stringify(VLS)); } catch (e) {} };
  /* your trained sounds belong to your voice, not to a song. Each take keeps its measures at every response time */
  const VLT = (() => { try { return JSON.parse(localStorage.getItem("voicelive:train2")) || {}; } catch (e) { return {}; } })();
  const vlTrainSave = () => { vl.model = null; try { localStorage.setItem("voicelive:train2", JSON.stringify(VLT)); } catch (e) { toast("Your takes could not all be kept: remove a few old ones.", true); } };
  const TRAIN_N = 10, TRAIN_MAX = 40;
  const r4 = (o) => JSON.parse(JSON.stringify(o, (k, v) => (typeof v === "number" ? +v.toFixed(4) : v)));

  const vl = { node: null, sink: null, on: false, trk: null, trail: [], playing: [], keyHist: Array(12).fill(0), learnHist: Array(12).fill(0),
    training: null, trainCount: 0, flash: {}, lastHit: null, err: "", model: null, padSig: [], padTimer: null, env: 0, hitConf: 0, outs: [] };

  const trigIds = () => VLS.trigs.map((t) => t.id);
  const trigOf = (id) => VLS.trigs.find((t) => t.id === id);
  const trigName = (id) => trigOf(id)?.name || VL.KINDS[id]?.name || id;
  const trigColor = (id) => { const t = trigOf(id); return t?.color || VL.kind(t || { kind: id }).color || VL.COLORS[Math.max(0, VLS.trigs.indexOf(t)) % VL.COLORS.length]; };
  const respMs = () => VL.RESP[VLS.resp] || 12;

  /* everything the listener needs from your training, worked out once */
  function model() {
    const ms = respMs(), key = trigIds().join();
    if (vl.model && vl.model.wantMs === ms && vl.model.key === key) return vl.model;
    let M = VL.buildModel(VLT, trigIds(), ms);
    // takes from before 0.7.2 have no Precise measures: use Balanced until they are retrained
    if (ms === 20 && M.missing.length) M = VL.buildModel(VLT, trigIds(), 12);
    // the shorter looks tried first, so clear sounds play sooner (only with enough takes measured at that time)
    M.early = [6, 12].filter((e) => e < M.ms).map((e) => ({ ms: e, M: VL.buildModel(VLT, trigIds(), e) })).filter((x) => x.M.sd && !x.M.missing.length && x.M.okConf <= 0.9);
    M.key = key; M.wantMs = ms;
    vl.model = M;
    return M;
  }

  /* which channel each sound plays, kept with the song */
  function vlCfg(d = S.d) { return d.voicelive || {}; }
  function autoPad(id, d = S.d) {
    const t = trigOf(id);
    if (t && t.kind === "custom") {
      const nm = t.name.replace(/[^\w ]/g, "").trim(); if (!nm) return null;
      const ch = d.channels.find((c) => c.type === "sampler" && (c.name || "").toLowerCase().includes(nm.toLowerCase())); return ch ? ch.id : null;
    }
    for (const re of VL.kind(t || { kind: id }).find || []) { const ch = d.channels.find((c) => c.type === "sampler" && re.test(c.name || "")); if (ch) return ch.id; }
    return null;
  }
  function padCh(id) { if (VL.ignored(id)) return null; const c = vlCfg().pads?.[id]; return c && Song.channel(S.d, c) ? c : autoPad(id); }
  function melodyCh() { const id = vlCfg().ch; return id && Song.channel(S.d, id) ? id : S.selCh; }
  function setCfg(fn) { edit((d) => { const c = JSON.parse(JSON.stringify(d.voicelive || {})); fn(c); d.voicelive = c; }); syncPads(); }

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
      vl.node = new AudioWorkletNode(E.ctx, "voicelive", { numberOfInputs: 1, numberOfOutputs: 8, outputChannelCount: Array(8).fill(2) });
      vl.sink = E.ctx.createGain(); vl.sink.gain.value = 0; // keeps the listener running even when no pad plays a sample
      vl.node.connect(vl.sink, 0); vl.sink.connect(E.ctx.destination);
      vl.node.port.onmessage = (e) => vlMsg(e.data);
      vl.padSig = []; vl.outs = [];
    }
    try { Mic.gain.connect(vl.node); } catch (e) {}
    // the notes are worked out in the audio thread; this is what it last said (the note playing, the pitch heard)
    vl.on = true; vl.trk = { note: null, raw: null }; vl.node.port.postMessage({ trk: VL.trackerOpts(VLS.steady, VLS.octave, curAllowed()), trkReset: true });
    vlMode(); syncPads(); aiStart();
    clearInterval(vl.padTimer); vl.padTimer = setInterval(syncPads, 1500); // samples that were still loading, sounds changed elsewhere
    if (VLS.monitor) Mic.setMonitor(true, Mic.cfg().monVol);
    WM.render("voicelive");
  }
  function vlStop() {
    allOff();
    vl.on = false; vl.training = null; clearInterval(vl.padTimer); aiStop();
    if (VLS.monitor) Mic.setMonitor(false, Mic.cfg().monVol);
    if (vl.node) { vl.node.port.postMessage({ mode: "off" }); try { Mic.gain && Mic.gain.disconnect(vl.node); } catch (e) {} }
    if (!Mic.recording && !AudioCfg.get().monitor && !(window.Looper && Looper.usingMic())) Mic.close();
    if (WM.isOpen("voicelive")) WM.render("voicelive");
  }
  function listenMode() {
    if (!vl.on) return "off";
    const tr = VLS.trig || vl.training, pi = VLS.pitch && !vl.training;
    return tr && pi ? "both" : tr ? "beat" : pi ? "pitch" : "off";
  }
  function vlMode() {
    if (!vl.node) return;
    const M = model();
    vl.node.port.postMessage({ mode: listenMode(), sens: VLS.sens, gate: VLS.gate, ms: M.ms, training: !!vl.training, minPeak: M.minPeak,
      model: M, pitchOn: !!VLS.pitch, both: !!VLS.both, instant: !!VLS.instant });
    vl.node.port.postMessage({ trk: VL.trackerOpts(VLS.steady, VLS.octave, curAllowed()) });
  }
  /* the drum samples go to the listener, which plays them the moment it hears your sound, into the pad's own channel
     (its volume, effects and mixer track still apply). Instruments and plugins are played from here instead. */
  function syncPads() {
    if (!vl.node) return;
    const ids = trigIds();
    for (let i = 0; i < 8; i++) {
      const id = ids[i], chId = id ? padCh(id) : null, ch = chId && Song.channel(S.d, chId), C = chId && E.G.chans[chId], inst = C?.inst;
      const ok = !!(VLS.instant && ch && ch.type === "sampler" && inst && inst.buf && C.gain);
      const p = ok ? inst.p || {} : null, sig = ok ? [id, chId, ch.sample, JSON.stringify(p), inst.buf.length].join("|") : "";
      // the output follows the pad's channel
      if (vl.outs[i] !== (ok ? C.gain : null)) {
        try { if (vl.outs[i]) vl.node.disconnect(vl.outs[i], i); } catch (e) {}
        vl.outs[i] = ok ? C.gain : null;
        if (ok) vl.node.connect(C.gain, i);
      }
      if (vl.padSig[i] === sig) continue;
      vl.padSig[i] = sig;
      if (!ok) { vl.node.port.postMessage({ pad: { i } }); continue; }
      let buf = inst.buf; if (p.reverse && typeof reversed === "function") buf = reversed(buf);
      const max = Math.min(buf.length, Math.round(buf.sampleRate * 6));
      const L = buf.getChannelData(0).slice(0, max), R = buf.numberOfChannels > 1 ? buf.getChannelData(1).slice(0, max) : null;
      const rate = (buf.sampleRate / E.ctx.sampleRate) * Math.pow(2, ((p.pitch || 0) + (p.fine || 0) / 100) / 12);
      vl.node.port.postMessage({ pad: { i, id, L, R, rate, gain: p.gain ?? 1, sens: p.vel_sens ?? 1, cut: !!p.cut, off: Math.round((p.start || 0) * max) } });
    }
  }
  function vlMsg(m) {
    if (m.type === "hit") onHit(m);
    else if (m.type === "note") onNotes(m);
    else if (m.type === "calib") { if (vl.calHits) vl.calHits.push(m.t); }
    else if (m.type === "pitch") for (const fr of m.frames || [m]) onPitch(fr);
  }

  /* ---- triggers */
  function onHit(m) {
    const f = m.f || {};
    if (vl.training) {
      const c = vl.training; (VLT[c] = VLT[c] || []).push(r4(m.train || { f12: f })); while (VLT[c].length > TRAIN_MAX) VLT[c].shift();
      vl.flash[c] = performance.now(); vl.lastHit = { cls: c, how: "training", v: VL.velocity(f.peak) };
      if (++vl.trainCount >= TRAIN_N) { vl.training = null; toast(`${trigName(c)} learned (${VLT[c].length} takes).`); }
      vlTrainSave(); vlMode(); WM.render("voicelive");
      return;
    }
    const r = m.r, v = VL.velocity(f.peak);
    if (!r) return;
    vl.hitConf = r.conf ?? 0.5;
    if (!r.hits.length) { vl.lastHit = { cls: r.cls, how: r.how, v }; return; } // a breath, a noise, or a hummed note for the melody
    vl.lastHit = { cls: r.hits.join("+"), how: r.how, v, conf: r.conf };
    const played = m.played || [], when = playAt(m.at);
    for (const id of r.hits) {
      vl.flash[id] = performance.now();
      const ch = padCh(id); if (!ch) continue;
      const c = Song.channel(S.d, ch), note = c?.root || 60;
      if (!played.includes(id)) { E.keyOn(ch, note, v, when); setTimeout(() => E.keyOff(ch, note), 250 + Math.max(0, when - E.ctx.currentTime) * 1000); }
      if (S.recArmed && E.playing && S.d.mode !== "song") padRecord({ ch, note }, v, beatOf(m.t - rtl()));
    }
  }
  /* the song position at audio-clock time t. For recording, pass the time your sound reached the listener minus the
     round trip (rtl): you sang in time with what you heard, which left the speakers that long before. */
  function beatOf(t) { const L = Song.loopBeats(S.d), b = E.beatAt(Math.min(t, E.ctx.currentTime)); return ((b % L) + L) % L; }

  /* ---- steady timing. The audio thread decides each note at a known moment (`at`); the page hears of it a little later,
     and that "later" jumps around (from under 1 ms to 15 ms and more while the screen is busy). Each note now plays a fixed
     short time after it was decided, not the moment the news lands, so fast runs and drum rolls keep their rhythm. The
     wait follows how late news usually is here (3 to 20 ms). Samples set to Instant play never wait: they play in the
     audio thread itself. */
  function playAt(at) {
    const now = E.ctx.currentTime;
    if (!(at > 0)) return now;
    const L = vl.lags || (vl.lags = []);
    L.push(Math.max(0, now - at)); if (L.length > 48) L.shift();
    const s = [...L].sort((a, b) => a - b), p90 = s[Math.min(s.length - 1, Math.floor(s.length * 0.9))];
    return Math.max(now, at + Math.min(0.02, Math.max(0.003, p90 + 0.0015)));
  }
  /* the round trip: from a click leaving the speakers to your answer reaching the listener. Measured when you have
     measured it with these devices, otherwise what the drivers report (they can under-report). */
  function vlCalKey() { const c = AudioCfg.get(); return [Mic.cfg().inDevice || "default", c.driver, c.out || "", E.asio ? "asio" : ""].join("|"); }
  function vlCal() { const c = VLS.cal; return c && c.key === vlCalKey() ? c : null; }
  function rtl() { const c = vlCal(); if (c) return c.ms / 1000; const d = vlDelay(); return d.input + d.output; }

  /* ---- pitch and chords */
  function onPitch(fr) {
    const now = performance.now();
    vl.env = Math.max(fr.rms || 0, vl.env);
    if (!vl.trail.length || now - vl.trail[vl.trail.length - 1].at > 8) vl.trail.push({ at: now, m: fr.f > 0 && fr.conf > 0.6 ? VL.midi(fr.f) : null, rms: fr.rms });
    while (vl.trail.length && now - vl.trail[0].at > 4000) vl.trail.shift();
    if (!vl.trk) return;
    if (fr.note !== undefined) { vl.trk.note = fr.note; vl.trk.raw = fr.raw; }
    if (fr.note != null && fr.raw != null) {
      const pc = ((Math.round(fr.raw) % 12) + 12) % 12, dt = (fr.dt || 2.5) / 1000;
      vl.keyHist[pc] += dt; vl.learnHist[pc] += dt;
      // keep the key detection about the last minute or so
      if (vl.keyHist.reduce((a, b) => a + b, 0) > 40) for (let i = 0; i < 12; i++) vl.keyHist[i] *= 0.5;
    }
  }
  /* notes from the audio thread, played at steady times (playAt) */
  function onNotes(m) {
    if (!vl.on || !VLS.pitch) return;
    const when = playAt(m.at);
    for (const ev of m.ev) {
      if (ev.type === "on") {
        noteOff(ev.t, when); noteOn(ev, when); if (vl.trk) vl.trk.note = ev.p;
        if (ev.fix) { vl.aiFix = performance.now(); vl.aiFixes = (vl.aiFixes || 0) + 1; const el = document.querySelector(".vl-aib"); if (el) { el.classList.remove("flash"); void el.offsetWidth; el.classList.add("flash"); } }
      }
      else { noteOff(ev.t, when); if (vl.trk && vl.trk.note === ev.p) vl.trk.note = null; }
    }
  }
  function noteOn(ev, when = 0) {
    const ch = melodyCh(); if (!ch) { vl.err = "Pick a sound for your voice in Assign, or select a channel in the channel rack."; return; }
    let al = curAllowed();
    if (!al && VLS.chordsOn) { const k = detectedKey(); al = k ? VL.allowed(k.root, k.mode, null) : VL.allowed(((ev.p % 12) + 12) % 12, "major", null); }
    const ps = VLS.chordsOn ? VL.chord(ev.p, al, VLS.chord) : [ev.p];
    for (const p of ps) E.keyOn(ch, p, ev.v, when);
    const start = E.playing && S.recArmed && S.d.mode !== "song" ? beatOf(ev.t - rtl()) : null;
    vl.playing = ps.map((p) => ({ ch, p, v: ev.v, start }));
  }
  /* t: when your note ended, by the audio clock (left out: now) */
  function noteOff(t = null, when = 0) {
    for (const n of vl.playing) {
      E.keyOff(n.ch, n.p, when);
      if (n.start !== null && E.playing) writeNote(n, t != null ? beatOf(t - rtl()) : E.position());
    }
    vl.playing = [];
  }
  function allOff() {
    noteOff();
    if (vl.trk) { vl.trk.note = null; vl.trk.raw = null; }
    if (vl.node) vl.node.port.postMessage({ trkReset: true });
  }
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

  var openVoiceLive = function (tab) {
    if (tab) { VLS.tab = { beat: "triggers", melody: "play", chords: "chords" }[tab] || tab; vlSave(); }
    WM.open("voicelive", { icon: "voicelive", title: "Voice Live", keep: true, x: Math.max(30, innerWidth / 2 - 470), y: 40, w: 940, h: 640, color: "#FF8A3D", render: renderVoiceLive,
      onClose: () => vlStop() });
    if (!vl.on) vlStart();
  };
  window.openVoiceLive = openVoiceLive;

  /* ---- small pieces */
  function sel(label, value, opts, on, cls = "") {
    const s = h("select", { "aria-label": label || "Choose" }, ...opts.map(([v, t]) => h("option", { value: v, selected: String(v) === String(value) }, t)));
    s.addEventListener("change", () => on(s.value));
    return h("label", { class: "vl-field " + cls }, label ? h("span", {}, label) : null, s);
  }
  function slider(label, value, on, tip, cls = "") {
    const sl = h("input", { type: "range", min: 0, max: 1, step: 0.05, value, "aria-label": label });
    sl.addEventListener("input", () => on(+sl.value));
    return h("label", { class: "vl-field vl-slide " + cls, "data-tip": tip }, h("span", {}, label), sl);
  }
  /* the round on/off light next to a section name */
  function dot(on, label, flip, tip) {
    return h("button", { class: "vl-dot" + (on ? " on" : ""), "data-tip": tip, "aria-pressed": on ? "true" : "false", onclick: flip }, h("i"), label);
  }
  function chOptions(filter) { return S.d.channels.filter(filter).map((c) => [c.id, c.name]); }
  function rerender() { vlSave(); vlMode(); WM.render("voicelive"); }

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
  /* drop a sound from the Browser or a file from the computer onto a pad or a sound field */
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
  /* the sound a trigger plays, or the sound the melody plays */
  function padSoundField(id, label = "Plays") {
    const cur = padCh(id) || "", drums = chOptions((c) => c.type === "sampler" || c.type === "synth" || c.type === "vst");
    const asg = (nid, cf) => { (cf.pads = cf.pads || {})[id] = nid; };
    const f = sel(label, cur, [["", "Nothing"], ...drums, ...MORE], (v) => { if (v.startsWith("__")) { $("select", f).value = cur; pickSound(false, asg, v === "__file" ? "__file" : f); } else setCfg((cf) => { (cf.pads = cf.pads || {})[id] = v || null; }); }, "vl-plays");
    return soundDrop(f, false, asg);
  }
  function melodySoundField() {
    const asg = (id, c) => { c.ch = id; }, cur = vlCfg().ch && Song.channel(S.d, vlCfg().ch) ? vlCfg().ch : "";
    const chList = chOptions((c) => c.type !== "audio");
    const f = sel("Your voice plays", cur, [["", `Selected channel${S.selCh && Song.channel(S.d, S.selCh) ? " · " + Song.channel(S.d, S.selCh).name : ""}`], ...chList, ...MORE],
      (v) => { if (v.startsWith("__")) { $("select", f).value = cur; pickSound(true, asg, v === "__file" ? "__file" : f); } else setCfg((c) => { c.ch = v || null; }); });
    f.dataset.tip = "Pick the sound your voice plays. You can also drop a sound from the Browser or a file from your computer here.";
    return soundDrop(f, true, asg);
  }

  /* ---- triggers: add, train, rename, remove */
  function addTrigger(kind) {
    if (VLS.trigs.length >= VL.MAX_TRIGS) { toast(`Up to ${VL.MAX_TRIGS} sounds.`); return null; }
    const id = kind !== "custom" && !trigOf(kind) ? kind : `${kind}${Date.now().toString(36).slice(-4)}`;
    const used = new Set(VLS.trigs.map((t) => trigColor(t.id))), own = VL.KINDS[kind].color;
    const color = own && !used.has(own) ? undefined : VL.COLORS.find((c) => !used.has(c)) || VL.COLORS[0];
    VLS.trigs.push({ id, kind, name: VL.KINDS[kind].name + (id !== kind && kind !== "custom" ? " 2" : ""), color });
    vl.model = null; syncPads();
    return id;
  }
  function addMenu(anchor) {
    Menu.at(anchor, [{ header: "Add a sound to train" }, ...Object.entries(VL.KINDS).map(([k, K]) => ({ label: K.name, color: K.color, on: () => { if (addTrigger(k)) { VLS.tab = "triggers"; rerender(); } } }))]);
  }
  function removeTrigger(id) {
    VLS.trigs = VLS.trigs.filter((t) => t.id !== id); delete VLT[id]; vlTrainSave();
    if (vl.training === id) vl.training = null;
    vl.model = null; rerender(); syncPads();
  }
  async function train(id) {
    if (vl.training === id) { vl.training = null; return rerender(); }
    if (!vl.on) await vlStart();
    vl.training = id; vl.trainCount = 0; rerender();
  }
  function padMenu(id, x, y) {
    const n = (VLT[id] || []).length;
    Menu.open([{ header: trigName(id) },
      { label: vl.training === id ? "Stop training" : n ? `Add ${TRAIN_N} more takes` : "Train", on: () => train(id) },
      { label: "Forget my takes", disabled: !n, on: () => { delete VLT[id]; vlTrainSave(); rerender(); } },
      { label: "Settings and sound…", on: () => { VLS.tab = "triggers"; rerender(); } },
      "-", { label: "Remove", on: () => removeTrigger(id) }], x, y);
  }
  function previewPad(id) {
    vl.flash[id] = performance.now();
    const k = trigIds().indexOf(id), ch = padCh(id);
    if (vl.node && vl.outs[k]) vl.node.port.postMessage({ play: { i: k, v: 110 } });
    else if (ch) { const c = Song.channel(S.d, ch); E.keyOn(ch, c?.root || 60, 110); setTimeout(() => E.keyOff(ch, c?.root || 60), 250); }
  }

  /* ================================================================== THE WINDOW */
  function renderVoiceLive(b) {
    b.innerHTML = ""; b.classList.add("vl");
    const tools = WM.wins.voicelive.tools; if (tools) tools.innerHTML = "";
    const recOn = S.recArmed && E.playing;
    const d = vlDelay();
    b.append(h("div", { class: "vl-top" },
      h("button", { class: "vl-power" + (vl.on ? " on" : ""), "data-tip": vl.on ? "Stop listening" : "Start listening", onclick: () => (vl.on ? vlStop() : vlStart()) }, glyphSvg("mic", "currentColor", 16), vl.on ? "Listening" : "Off"),
      levelMeter(() => Mic.level(), "lmeter vl-meter"),
      h("button", { class: "vl-lat" + (d.ms > 60 ? " slow" : ""), "data-tip": "About how long from your voice to the sound in your ears. Press to see how to lower it.", onclick: delayHelp }, `Delay ≈ ${d.ms} ms`),
      aiBadge(),
      h("span", { class: "spacer" }),
      h("label", { class: "vl-check", "data-tip": "Hear your own voice too. Use headphones." }, h("input", { type: "checkbox", checked: !!VLS.monitor, onchange: (e) => { VLS.monitor = e.target.checked; vlSave(); if (vl.on) Mic.setMonitor(VLS.monitor, Mic.cfg().monVol); } }), "Hear my mic"),
      h("button", { class: "vl-rec" + (recOn ? " on" : ""), "data-tip": "Plays the pattern and writes what you perform into it", onclick: vlRecord }, h("i", { class: "recdot" }), recOn ? "Stop recording" : "Record into pattern")));
    const tab = (k, label) => h("button", { class: "vl-tab" + (VLS.tab === k ? " on" : ""), role: "tab", "aria-selected": VLS.tab === k ? "true" : "false", onclick: () => { VLS.tab = k; vlSave(); WM.render("voicelive"); } }, label);
    b.append(h("div", { class: "vl-tabs", role: "tablist" }, tab("play", "Play"), tab("triggers", "Triggers"), tab("key", "Key"), tab("chords", "Chords"), tab("assign", "Assign")));
    if (vl.err) b.append(h("div", { class: "vl-err" }, vl.err));
    const page = h("div", { class: "vl-page vl-p-" + VLS.tab });
    b.append(page);
    ({ play: renderPlay, triggers: renderTriggers, key: renderKey, chords: renderChords, assign: renderAssign }[VLS.tab] || renderPlay)(page);
    b.append(renderBottom());
  }

  /* ---- Play: triggers, the pitch wheel and your voice, all at once */
  function renderPlay(p) {
    S.scopes = S.scopes || {};
    // triggers
    const grid = h("div", { class: "vl-tpads" });
    for (const t of VLS.trigs) {
      const n = (VLT[t.id] || []).length, tr = vl.training === t.id, has = padCh(t.id);
      const pad = h("div", { class: "vl-tpad" + (tr ? " training" : "") + (has ? "" : " empty"), "data-cls": t.id, style: { "--c": trigColor(t.id) }, tabindex: 0, role: "button",
        "data-tip": has ? "Click to hear it. Right-click to train or change it." : "Plays nothing yet: drop a sound here, or pick one in Triggers." },
        h("span", { class: "vl-tpad-name" }, t.name),
        tr ? h("span", { class: "vl-dots" }, ...Array.from({ length: TRAIN_N }, (_, i) => h("i", { class: i < vl.trainCount ? "on" : "" })))
          : h("span", { class: "vl-tpad-n" }, n ? `${n} takes` : "untrained"));
      pad.addEventListener("pointerdown", (e) => { if (e.button === 0) previewPad(t.id); });
      pad.addEventListener("contextmenu", (e) => { e.preventDefault(); padMenu(t.id, e.clientX, e.clientY); });
      soundDrop(pad, false, (nid, cf) => { (cf.pads = cf.pads || {})[t.id] = nid; });
      grid.append(pad);
    }
    if (VLS.trigs.length < VL.MAX_TRIGS) grid.append(h("button", { class: "vl-tpad add", "data-tip": "Add a sound: bass, clap, rim, tom, crash or your own", onclick: (e) => addMenu(e.currentTarget) }, "+"));
    const left = h("div", { class: "vl-card vl-trig" + (VLS.trig ? "" : " off") },
      h("div", { class: "vl-card-head" }, dot(VLS.trig, "Triggers", () => { VLS.trig = !VLS.trig; rerender(); }, "Your beatbox sounds play drums")),
      slider("Sensitivity", VLS.sens, (v) => { VLS.sens = v; vlSave(); vlMode(); }, "Higher catches softer hits; lower ignores breaths and room noise.", "mini"),
      grid);
    // pitch wheel
    const wheel = h("canvas", { class: "vl-wheel", "data-tip": "Click a note on the ring to take it out of (or back into) your scale" });
    S.scopes["vl:wheel"] = { cv: wheel, draw: drawWheel };
    wheel.addEventListener("click", (e) => { // a note on the ring turns it on or off in your scale
      const r = wheel.getBoundingClientRect(), x = e.clientX - r.left - r.width / 2, y = e.clientY - r.top - r.height / 2, R = Math.min(r.width, r.height) / 2 - 6;
      if (Math.hypot(x, y) < R * 0.56 || Math.hypot(x, y) > R) return;
      const i = ((Math.round((Math.atan2(y, x) + Math.PI / 2) / (Math.PI / 6)) % 12) + 12) % 12;
      toggleNote(i);
    });
    const mid = h("div", { class: "vl-card vl-pitch" + (VLS.pitch ? "" : " off") },
      h("div", { class: "vl-card-head" }, dot(VLS.pitch, "Pitch", () => { VLS.pitch = !VLS.pitch; allOff(); rerender(); }, "Your humming and singing play notes"),
        h("span", { class: "muted vl-plays-name" }, (Song.channel(S.d, melodyCh())?.name) || "No sound")), wheel);
    // your voice: input level, stickiness, and three live rings
    const rings = h("canvas", { class: "vl-rings" });
    S.scopes["vl:rings"] = { cv: rings, draw: drawRings };
    const right = h("div", { class: "vl-card vl-expr" },
      h("div", { class: "vl-card-head" }, h("b", {}, "Voice")),
      slider("Input level", VLS.gate, (v) => { VLS.gate = v; vlSave(); vlMode(); }, "Higher hears quieter humming; lower ignores room noise. It also follows your room's own noise by itself."),
      slider("Stickiness", VLS.steady, (v) => { VLS.steady = v; vlSave(); vlMode(); }, "Higher stays on one note through wobble, vibrato and room echo; lower follows very fast runs more closely. The middle suits most singing."),
      h("div", { class: "vl-ai" }, dot(VLS.ai && vl.aiState !== "failed", "AI note check", () => { VLS.ai = !VLS.ai; vlSave(); if (VLS.ai) { vl.aiState = "off"; if (vl.on) aiStart(); } else aiStop(); WM.render("voicelive"); },
        "A small pitch model (SwiftF0) listens along and keeps notes in the right octave. It runs on this computer, with no internet. Off: the usual note finder alone."),
        h("span", { class: "muted" }, !VLS.ai ? "" : vl.aiState === "on" ? "On" : vl.aiState === "loading" ? "Starting…" : vl.aiState === "failed" ? "Could not start: notes work as before" : "")),
      rings);
    const status = h("canvas", { class: "vl-status" });
    S.scopes["vl:status"] = { cv: status, draw: drawStatus };
    p.append(left, mid, right, status);
  }

  /* ---- Triggers: train, name and assign each sound */
  function renderTriggers(p) {
    const M = model();
    const list = h("div", { class: "vl-tlist" });
    for (const t of VLS.trigs) {
      const n = (VLT[t.id] || []).length, tr = vl.training === t.id, K = VL.kind(t);
      const name = h("input", { class: "vl-tname", value: t.name, "aria-label": "Name", maxlength: 18 });
      name.addEventListener("change", () => { t.name = name.value.trim() || K.name; vlSave(); WM.render("voicelive"); });
      const row = h("div", { class: "vl-trow" + (tr ? " training" : ""), "data-cls": t.id, style: { "--c": trigColor(t.id) } },
        h("span", { class: "vl-swatch", onclick: () => previewPad(t.id), "data-tip": "Hear it" }),
        h("div", { class: "vl-tinfo" }, name, h("small", { class: "muted" }, K.hint)),
        h("div", { class: "vl-ttakes" }, tr ? h("span", { class: "vl-dots" }, ...Array.from({ length: TRAIN_N }, (_, i) => h("i", { class: i < vl.trainCount ? "on" : "" })))
          : h("span", { class: "muted" }, n ? `${n} take${n > 1 ? "s" : ""}` : "Not trained"),
          M.missing.includes(t.id) && !tr ? h("small", { class: "vl-warn", "data-tip": "These takes are from an older version and can't be measured the new way. Retrain for the best results." }, "Retrain") : null),
        K.ignore ? h("small", { class: "muted vl-tignore" }, "Never plays: train it with your hums and words that set off drums by mistake") : padSoundField(t.id),
        h("div", { class: "vl-tbtns" },
          h("button", { class: "btn sm" + (tr ? " primary" : ""), "data-tip": n ? `Make the sound ${TRAIN_N} more times. More takes, in different ways and loudness, make it more accurate (up to ${TRAIN_MAX}).` : `Make the sound ${TRAIN_N} times with short pauses`,
            onclick: () => train(t.id) }, tr ? `Listening… ${vl.trainCount}/${TRAIN_N}` : n ? `Add ${TRAIN_N}` : "Train"),
          n ? h("button", { class: "btn sm", "data-tip": "Forget the takes of this sound", onclick: () => { delete VLT[t.id]; vlTrainSave(); rerender(); } }, "Clear") : null,
          h("button", { class: "btn sm", "data-tip": "Remove this sound", "aria-label": "Remove", onclick: () => removeTrigger(t.id) }, "✕")));
      list.append(row);
    }
    if (VLS.trigs.length < VL.MAX_TRIGS) list.append(h("button", { class: "btn vl-addrow", onclick: (e) => addMenu(e.currentTarget) }, "＋ Add a sound (bass, clap, rim, tom, crash, your own, Not a drum)"));
    p.append(list);
    const trained = M.have.length, t = M.test;
    const howWell = trained < 2 ? "Kick, snare and hat work right away. Train your own takes for better results; a bass, an open hat or your own sounds need training."
      : !t ? `Using your trained sounds (${trained} of ${VLS.trigs.length}). Train at least 3 takes of each to see how well they're told apart.`
      : `Your sounds are told apart ${Math.round(t.acc * 100)}% of the time.` + (t.worst ? ` ${trigName(t.worst[0])} and ${trigName(t.worst[1])} get mixed up: make them sound more different, add takes of both, or set Response to Precise.` : "");
    p.append(h("div", { class: "vl-ctrls" },
      slider("Sensitivity", VLS.sens, (v) => { VLS.sens = v; vlSave(); vlMode(); }, "Higher catches softer hits; lower ignores breaths and room noise. Hits much quieter than your trained ones are ignored."),
      sel("Response", VLS.resp, [["fast", "Fast (6 ms)"], ["bal", "Balanced (12 ms)"], ["precise", "Precise (20 ms)"]], (v) => { VLS.resp = v; vl.model = null; rerender(); }),
      h("label", { class: "vl-check", "data-tip": "Make two sounds together (like a kick and a hat) and both play. Works once both sounds have 3 takes or more." },
        h("input", { type: "checkbox", checked: !!VLS.both, onchange: (e) => { VLS.both = e.target.checked; rerender(); } }), "Two sounds at once"),
      h("label", { class: "vl-check", "data-tip": "Samples play straight from the listener, the moment the sound is recognised. Turn off to play them through the full sampler (envelope and filter)." },
        h("input", { type: "checkbox", checked: !!VLS.instant, onchange: (e) => { VLS.instant = e.target.checked; vlSave(); vlMode(); syncPads(); } }), "Instant play")));
    p.append(h("div", { class: "vl-acc" }, howWell));
    p.append(h("small", { class: "muted vl-foot" }, `To train: press Train, then make that sound ${TRAIN_N} times with short pauses, a little differently each time. A hummed bass you want as a drum: add Bass and train it, so it is never taken for a kick. With Pitch on, hummed notes that none of your sounds match play the melody instead.`));
  }

  /* ---- Key: the key and scale your notes snap to */
  function toggleNote(i) { const c = curAllowed() || Array(12).fill(true); c[i] = !c[i]; VLS.custom = c; VLS.scale = "custom"; allOff(); rerender(); }
  function renderKey(p) {
    const dk = detectedKey();
    const roots = h("div", { class: "vl-btngrid" }, h("button", { class: "vl-chip" + (VLS.key === "auto" ? " on" : ""), onclick: () => { VLS.key = "auto"; rerender(); } }, dk ? `Auto · ${VL.NAMES[dk.root]} ${dk.mode}` : "Auto"),
      ...VL.NAMES.map((n, i) => h("button", { class: "vl-chip" + (String(VLS.key) === String(i) ? " on" : ""), onclick: () => { VLS.key = String(i); if (VLS.scale === "custom" || VLS.scale === "chromatic") VLS.scale = "major"; rerender(); } }, n)));
    const scales = h("div", { class: "vl-btngrid" }, ...Object.keys(VL.SCALE_LABEL).filter((k) => k !== "custom" || VLS.scale === "custom").map((k) =>
      h("button", { class: "vl-chip" + (VLS.scale === k ? " on" : ""), onclick: () => { VLS.scale = k; allOff(); rerender(); } }, VL.SCALE_LABEL[k])));
    const al = curAllowed() || Array(12).fill(true);
    const notes = h("div", { class: "vl-keys" }, ...VL.NAMES.map((n, i) => h("button", { class: "vl-key" + (al[i] ? " on" : "") + (n.includes("#") ? " sharp" : ""), onclick: () => toggleNote(i) }, n)));
    const learn = h("button", { class: "btn sm", "data-tip": "Keeps only the notes you sang in the last while", onclick: () => {
      const tot = vl.learnHist.reduce((a, c) => a + c, 0); if (tot < 0.5) return toast("Sing or hum your melody first, then press this.");
      VLS.custom = vl.learnHist.map((v) => v / tot > 0.04); VLS.scale = "custom"; vl.learnHist = Array(12).fill(0); rerender(); } }, "Use the notes I sang");
    p.append(h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Key")), roots),
      h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Scale")), scales),
      h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Notes you can land on"), learn), notes,
        h("small", { class: "muted" }, "Your voice snaps to the nearest lit note. Every note: nothing is corrected. Auto finds the key from what you sing.")));
  }

  /* ---- Chords: every sung note plays a chord that fits the key */
  function renderChords(p) {
    const types = [["triad", "Triads"], ["seventh", "Sevenths"], ["power", "Power (5th)"], ["octave", "Octaves"]];
    const chordNow = h("div", { class: "vl-chordnow" });
    const upd = () => { const cur = vl.trk?.note; chordNow.textContent = cur != null ? VL.chord(cur, curAllowed(), VLS.chord).map((q) => VL.name(q)).join(" · ") : "Sing a note to see its chord"; };
    upd(); const cv = h("canvas", { class: "vl-hidden" }); S.scopes = S.scopes || {}; S.scopes["vl:chord"] = { cv, draw: upd };
    p.append(h("div", { class: "vl-card" },
      h("div", { class: "vl-card-head" }, dot(VLS.chordsOn, "Chords", () => { VLS.chordsOn = !VLS.chordsOn; allOff(); rerender(); }, "Each sung note plays a chord")),
      h("div", { class: "vl-btngrid" }, ...types.map(([k, l]) => h("button", { class: "vl-chip" + (VLS.chord === k ? " on" : ""), onclick: () => { VLS.chord = k; VLS.chordsOn = true; allOff(); rerender(); } }, l))),
      chordNow, cv,
      h("small", { class: "muted" }, "Chords are built from the notes of your key (Key page), so they always fit. With Every note, chords follow the key heard so far.")));
  }

  /* ---- Assign: which sound each part plays, and how it is recorded */
  function renderAssign(p) {
    p.append(h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Pitch")),
      h("div", { class: "vl-row" }, melodySoundField(),
        sel("Octave", VLS.octave, [[-2, "−2"], [-1, "−1"], [0, "As sung"], [1, "+1"], [2, "+2"]], (v) => { VLS.octave = +v; allOff(); rerender(); }))));
    const pads = h("div", { class: "vl-assign" });
    for (const t of VLS.trigs) if (!VL.kind(t).ignore) pads.append(h("div", { class: "vl-arow", style: { "--c": trigColor(t.id) } }, h("span", { class: "vl-swatch" }), h("b", {}, t.name), padSoundField(t.id, "")));
    p.append(h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Triggers")), pads));
    p.append(h("div", { class: "vl-card" }, h("div", { class: "vl-card-head" }, h("b", {}, "Recording")),
      h("div", { class: "vl-row" }, sel("Record timing", VLS.q, [[0.25, "Snap to 1/16"], [0.5, "Snap to 1/8"], [0, "Keep my feel"]], (v) => { VLS.q = +v; vlSave(); }),
        sel("Response", VLS.resp, [["fast", "Fast (6 ms)"], ["bal", "Balanced (12 ms)"], ["precise", "Precise (20 ms)"]], (v) => { VLS.resp = v; vl.model = null; rerender(); }))));
  }

  /* ---- the strip under every page: octave, key, scale, chords and a keyboard showing what plays */
  function renderBottom() {
    const kb = h("canvas", { class: "vl-kb", "data-tip": "Lit keys are in your scale. Click a key to take it out or put it back." });
    S.scopes = S.scopes || {}; S.scopes["vl:kb"] = { cv: kb, draw: drawKeyboard };
    kb.addEventListener("click", (e) => { const r = kb.getBoundingClientRect(); const k = kbKeyAt(e.clientX - r.left, e.clientY - r.top, r.width, r.height); if (k != null) toggleNote(((k % 12) + 12) % 12); });
    const dk = detectedKey();
    const keyLabel = dk ? `Auto · ${VL.NAMES[dk.root]}` : "Auto";
    return h("div", { class: "vl-bottom" },
      h("div", { class: "vl-oct" }, h("span", {}, "Oct"), h("button", { class: "tbtn sm", "aria-label": "Octave down", onclick: () => { VLS.octave = Math.max(-2, VLS.octave - 1); allOff(); rerender(); } }, "−"),
        h("b", {}, VLS.octave > 0 ? "+" + VLS.octave : String(VLS.octave)), h("button", { class: "tbtn sm", "aria-label": "Octave up", onclick: () => { VLS.octave = Math.min(2, VLS.octave + 1); allOff(); rerender(); } }, "+")),
      VLS.scale === "custom" ? h("span", { class: "vl-mini muted" }, "My notes") : sel("Key", VLS.key, [["auto", keyLabel], ...VL.NAMES.map((n, i) => [String(i), n])], (v) => { VLS.key = v; rerender(); }, "inline"),
      sel("Scale", VLS.scale, Object.keys(VL.SCALE_LABEL).filter((k) => k !== "custom" || VLS.scale === "custom").map((k) => [k, VL.SCALE_LABEL[k]]), (v) => { VLS.scale = v; allOff(); rerender(); }, "inline"),
      dot(VLS.chordsOn, "Chords", () => { VLS.chordsOn = !VLS.chordsOn; allOff(); rerender(); }, "Each sung note plays a chord"),
      sel("", VLS.chord, [["triad", "Triads"], ["seventh", "Sevenths"], ["power", "Power"], ["octave", "Octaves"]], (v) => { VLS.chord = v; allOff(); rerender(); }, "inline"),
      kb);
  }

  /* the AI light in the top bar: lit while the AI note check is listening, it flashes each time it corrects a note */
  function aiBadge() {
    const st = !VLS.ai ? "off" : vl.aiState === "on" && vl.on ? "on" : vl.aiState === "loading" ? "loading" : vl.aiState === "failed" ? "failed" : "ready";
    const label = { off: "AI off", on: "AI on", loading: "AI starting…", failed: "AI unavailable", ready: "AI" }[st];
    const tip = { off: "The AI note check is off. Press to turn it on.", on: `The AI note check is listening. It flashes when it corrects a note's octave${vl.aiFixes ? ` (${vl.aiFixes} so far)` : ""}. Press to turn it off.`,
      loading: "The AI note check is starting.", failed: "The AI note check could not start on this computer; notes work as before.", ready: "The AI note check starts when you start listening. Press to turn it off." }[st];
    return h("button", { class: "vl-aib " + st, "data-tip": tip, onclick: () => { VLS.ai = !VLS.ai; vlSave(); if (VLS.ai) { vl.aiState = "off"; if (vl.on) aiStart(); } else aiStop(); WM.render("voicelive"); } }, h("i"), label);
  }
  /* ---- the AI note check: SwiftF0 in a worker, talking straight to the audio thread. If it can't start, or stops, the
     usual note finder simply goes on alone. */
  function aiStart() {
    if (!VLS.ai || vl.ai || !vl.node || typeof Worker === "undefined") return;
    let w;
    try { w = new Worker("js/vlai-worker.mjs", { type: "module" }); } catch (e) { vl.aiState = "failed"; return; }
    const ch = new MessageChannel();
    vl.ai = w; vl.aiState = "loading";
    const fail = (why) => { if (vl.ai !== w) return; aiStop(); vl.aiState = "failed"; console.warn("Voice Live AI note check:", why); if (WM.isOpen("voicelive")) WM.render("voicelive"); };
    w.onmessage = (e) => {
      const d = e.data || {};
      if (vl.ai !== w) return;
      if (d.ready) { vl.aiState = "on"; vl.node.port.postMessage({ aiPort: ch.port1 }, [ch.port1]); if (WM.isOpen("voicelive")) WM.render("voicelive"); }
      else if (d.error) fail(d.error);
      else if (d.stats) vl.aiMs = d.stats.ms;
    };
    w.onerror = (e) => fail(e.message || "the worker stopped");
    w.postMessage({ port: ch.port2 }, [ch.port2]);
  }
  function aiStop() {
    if (vl.node) vl.node.port.postMessage({ aiOff: true });
    if (vl.ai) { try { vl.ai.terminate(); } catch (e) {} }
    vl.ai = null; if (vl.aiState !== "failed") vl.aiState = "off";
  }

  /* ---- measure the round trip: 8 clicks, you clap (or say "ta") on each. Your sound reaches the listener late by the
     speaker, ear, mic and driver delays together, which is exactly how far recordings need moving back. */
  async function vlCalibrate() {
    if (!vl.on) await vlStart();
    if (!vl.on || !vl.node) return;
    const ctx = E.ctx, N = 8, gap = 0.6, t0 = ctx.currentTime + 1, clicks = [], hits = [];
    for (let i = 0; i < N; i++) {
      const t = t0 + i * gap, o = ctx.createOscillator(), g = ctx.createGain();
      o.frequency.value = i % 4 ? 1500 : 2200;
      g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.5, t + 0.001); g.gain.exponentialRampToValueAtTime(0.001, t + 0.05);
      o.connect(g).connect(E.G.out); o.start(t); o.stop(t + 0.06);
      clicks.push(t);
    }
    vl.calHits = hits; vl.node.port.postMessage({ calib: true });
    toast("Clap (or say “ta”) right on each of the 8 clicks.");
    await new Promise((r) => setTimeout(r, (t0 + N * gap + 0.5 - ctx.currentTime) * 1000));
    vl.node.port.postMessage({ calib: false }); vl.calHits = null;
    // for each click, the first sound after it (a clap can come a little early)
    const offs = [];
    clicks.forEach((c, i) => { const t = hits.find((x) => x > c - 0.04 && x < c + gap * 0.75); if (t !== undefined && i >= 1) offs.push(t - c); });
    const est = vlDelay(), estMs = Math.round((est.input + est.output) * 1000);
    if (offs.length < 4) { choose("Delay not measured", `Only ${offs.length} of the claps were heard. Check the mic level (Input level) and try again a little louder.`, [{ label: "OK", value: 1, cls: "primary" }]); return; }
    offs.sort((a, b) => a - b);
    const med = offs[offs.length >> 1], spread = offs[offs.length - 1] - offs[0], ms = Math.max(0, Math.round(med * 1000));
    if (spread > 0.12) { choose("Delay not measured", "The claps were too uneven to tell. Try again, as steadily as you can.", [{ label: "OK", value: 1, cls: "primary" }]); return; }
    VLS.cal = { ms, key: vlCalKey(), est: estMs }; vlSave();
    const extra = ms - estMs;
    choose(`Round trip: ${ms} ms`, h("div", { class: "vl-help" },
      h("p", {}, `What you record from now on is lined up by ${ms} ms, with these devices. The drivers report about ${estMs} ms.`),
      extra > 40 ? h("p", { class: "muted" }, `About ${extra} ms more than the drivers report: the sound card, its driver or Bluetooth adds hidden delay. A wired USB interface with its own driver, a smaller buffer size in its control panel, or ASIO in Settings › Audio will feel much tighter.`) : h("p", { class: "muted" }, "Close to what the drivers report: the drivers are not adding hidden delay.")),
      [{ label: "OK", value: 1, cls: "primary" }]);
    WM.render("voicelive");
  }

  /* ---- how long from your voice to your ears, part by part */
  function vlDelay() {
    const tr = Mic.stream?.getAudioTracks?.()[0], set = tr?.getSettings?.() || {};
    const input = typeof set.latency === "number" && set.latency > 0 ? set.latency : 0.01;
    // with ASIO the sound leaves through the ASIO driver, after the audio kept waiting for it
    const asio = E.asio?.info, output = asio ? (E.ctx?.baseLatency || 0) + (asio.total_ms ?? asio.latency_ms ?? 10) / 1000 : (E.ctx?.baseLatency || 0) + (E.ctx?.outputLatency || 0.01);
    // a drum: measured for the response time (a clear kick or snare can play sooner), then played right there.
    // A note: a short pitch window, then a few steady readings (more with higher Stickiness).
    const listenTrig = respMs() / 1000 + 0.0015 + (VLS.instant ? 0 : 0.004), listenPitch = 0.006 + 0.0075 * (1 + VLS.steady);
    const listen = VLS.pitch && !VLS.trig ? listenPitch : VLS.trig && !VLS.pitch ? listenTrig : Math.max(listenTrig, listenPitch);
    const chId = VLS.pitch ? melodyCh() : null, vst = chId && Song.channel(S.d, chId)?.type === "vst" ? 0.02 : 0;
    return { input, output, listen, vst, ms: Math.round((input + output + listen + vst) * 1000) };
  }
  async function delayHelp() {
    const d = vlDelay(), ms = (x) => `${Math.round(x * 1000)} ms`, cal = vlCal();
    const body = h("div", { class: "vl-help" },
      h("p", { class: "muted" }, `Right now: microphone in ${ms(d.input)}, sound out ${ms(d.output)}, listening ${ms(d.listen)}${d.vst ? `, plugin engine ${ms(d.vst)}` : ""}. Under about 30 ms feels instant; most of the rest comes from the sound card and its driver.`),
      h("ul", {},
        h("li", {}, "Use wired headphones. Bluetooth headphones alone add 150 ms or more."),
        h("li", {}, "Plug the mic and the headphones into the same audio interface, with its newest driver. A USB interface is usually much faster than the computer's built-in sound."),
        h("li", {}, "In Settings › Audio, keep Latency on Lowest. In Windows sound settings, turn off audio enhancements for the mic and the speakers, and set both to 48 kHz."),
        h("li", {}, "For drums, keep Instant play on (Triggers page) and use samples: they play straight from the listener. A clear kick or snare plays before the response time is up; Response Fast (6 ms) is quickest, so train a few more takes with it."),
        h("li", {}, "Notes start as soon as your pitch is clear. Built-in instruments and samples answer fastest; VST plugins go through a separate engine that adds a little delay."),
        h("li", {}, "Turn off Hear my mic if you hear yourself twice."),
        h("li", {}, "If notes land late in what you record, or the delay comes and goes, press Measure my delay. It finds the real round trip, and recordings line up by it.")),
      h("p", { class: "muted" }, cal ? `Recording lines up by ${cal.ms} ms (measured with these devices).` : `Recording lines up by about ${Math.round((d.input + d.output) * 1000)} ms (what the drivers report; not measured yet).`));
    const btns = [{ label: "Measure my delay", value: "cal" }, { label: "OK", value: 1, cls: "primary" }];
    if (cal) btns.unshift({ label: "Forget measurement", value: "forget" });
    const r = await choose(`Delay ≈ ${d.ms} ms`, body, btns);
    if (r === "cal") vlCalibrate();
    else if (r === "forget") { VLS.cal = null; vlSave(); }
  }

  /* ================================================================== DRAWING (each frame) */
  function glowPads() {
    const now = performance.now();
    for (const el of $$(".vl-tpad[data-cls], .vl-trow[data-cls]")) { const c = el.dataset.cls, a = Math.max(0, 1 - (now - (vl.flash[c] || 0)) / 260); el.style.setProperty("--glow", a.toFixed(3)); }
  }
  const lastPitch = () => { const t = vl.trail[vl.trail.length - 1]; return t && performance.now() - t.at < 120 ? t.m : null; };
  /* the ring of 12 notes: the lit ones are in your scale, the playing one glows, the inner arc shows how in tune you are */
  function drawWheel(g, w, hh) {
    g.clearRect(0, 0, w, hh);
    const cx = w / 2, cy = hh / 2, R = Math.min(w, hh) / 2 - 6, r0 = R * 0.56;
    const m = lastPitch(), al = curAllowed(), cur = vl.trk && vl.trk.note !== null ? ((vl.trk.note % 12) + 12) % 12 : null;
    const playing = new Set(vl.playing.map((n) => ((n.p % 12) + 12) % 12));
    for (let i = 0; i < 12; i++) {
      const a0 = ((i - 0.5) / 12) * Math.PI * 2 - Math.PI / 2 + 0.025, a1 = ((i + 0.5) / 12) * Math.PI * 2 - Math.PI / 2 - 0.025;
      const on = !al || al[i], isCur = cur === i, inChord = playing.has(i);
      g.beginPath(); g.arc(cx, cy, R, a0, a1); g.arc(cx, cy, r0, a1, a0, true); g.closePath();
      g.fillStyle = isCur ? "#FF6B5E" : inChord ? "#FF6B5E66" : on ? "#2A2D35" : "#16181D"; g.fill();
      const am = (a0 + a1) / 2, lr = (R + r0) / 2;
      g.fillStyle = isCur ? "#fff" : on ? "#E6E4DE" : "#ffffff30"; g.font = `${isCur ? 700 : 600} ${Math.max(9, Math.round(R * 0.11))}px system-ui`; g.textAlign = "center"; g.textBaseline = "middle";
      g.fillText(VL.NAMES[i], cx + Math.cos(am) * lr, cy + Math.sin(am) * lr);
    }
    // the center: your note now and how far from it you are
    const cg = g.createRadialGradient(cx, cy, 0, cx, cy, Math.max(1, r0 - 6)); cg.addColorStop(0, "#23252C"); cg.addColorStop(1, "#121318");
    g.fillStyle = cg; g.beginPath(); g.arc(cx, cy, Math.max(1, r0 - 6), 0, Math.PI * 2); g.fill();
    if (m !== null) {
      const cents = (m - Math.round(m)) * 100, a = -Math.PI / 2 + (cents / 50) * Math.PI * 0.4;
      g.lineWidth = 5; g.lineCap = "round"; g.strokeStyle = Math.abs(cents) < 15 ? "#9BD04A" : "#E8B04B";
      g.beginPath(); g.arc(cx, cy, Math.max(1, r0 - 14), Math.min(a, -Math.PI / 2), Math.max(a, -Math.PI / 2) + 0.001); g.stroke();
    }
    g.fillStyle = cur !== null ? "#fff" : "#ffffff40"; g.font = `600 ${Math.max(10, Math.round(r0 * 0.42))}px system-ui`; g.textAlign = "center"; g.textBaseline = "middle";
    g.fillText(cur !== null ? VL.name(vl.trk.note) : !vl.on ? "Off" : VLS.pitch ? "—" : "off", cx, cy - 2);
    g.font = "11px system-ui"; g.fillStyle = "#ffffff80";
    g.fillText(m !== null ? `${m - Math.round(m) >= 0 ? "+" : ""}${Math.round((m - Math.round(m)) * 100)}¢` : VLS.pitch ? "hum or sing" : "Pitch is off", cx, cy + r0 * 0.38);
  }
  /* three live rings: how loud your voice is, how in tune, how sure the last drum was */
  function drawRings(g, w, hh) {
    g.clearRect(0, 0, w, hh);
    const m = lastPitch();
    vl.env *= 0.94;
    const env = Math.max(0, Math.min(1, (20 * Math.log10(Math.max(vl.env, 1e-5)) + 60) / 54));
    const tune = m === null ? 0 : 1 - Math.min(1, Math.abs(m - Math.round(m)) * 2);
    const lh = vl.lastHit, first = (lh?.cls || "").split("+")[0], hitA = lh ? Math.max(0, 1 - (performance.now() - (vl.flash[first] || 0)) / 600) : 0;
    const items = [["level", env, "#FF6B5E"], ["tune", tune, "#9BD04A"], ["hit", hitA * (0.5 + (vl.hitConf || 0.5) / 2), lh ? trigColor(first) : "#2FD3B5"]];
    const r = Math.max(6, Math.min(w / 3.4, hh / 1.3) / 2);
    items.forEach(([label, v, col], i) => {
      const cx = (w / 3) * (i + 0.5), cy = hh / 2;
      g.lineWidth = Math.max(4, r * 0.22); g.lineCap = "round";
      g.strokeStyle = "#ffffff14"; g.beginPath(); g.arc(cx, cy, r, Math.PI * 0.75, Math.PI * 2.25); g.stroke();
      if (v > 0.01) { g.strokeStyle = col; g.beginPath(); g.arc(cx, cy, r, Math.PI * 0.75, Math.PI * 0.75 + Math.PI * 1.5 * v); g.stroke(); }
      g.fillStyle = "#ECEAE4"; g.font = `600 ${Math.max(9, Math.round(r * 0.36))}px system-ui`; g.textAlign = "center"; g.textBaseline = "middle"; g.fillText(label, cx, cy);
    });
  }
  /* the line under the Play page: what was just heard */
  function drawStatus(g, w, hh) {
    g.clearRect(0, 0, w, hh);
    const lh = vl.lastHit;
    g.fillStyle = "#ffffff99"; g.font = "12px system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
    const nm = lh ? String(lh.cls).split("+").map(trigName).join(" + ") : "";
    const txt = !vl.on ? "Press Off to start listening" : vl.training ? `Make the ${trigName(vl.training)} sound: ${vl.trainCount} of ${TRAIN_N}` : !lh ? (VLS.trig && VLS.pitch ? "Beatbox, hum or sing" : VLS.trig ? "Beatbox into the mic" : "Hum or sing") :
      lh.how === "ignored" ? "Last: ignored, it didn't sound like any of your trained sounds" :
      lh.how === "tonal" ? (VLS.pitch ? "Last: a hummed note, played as melody" : "Last: a hummed note, not a drum (ignored)") :
      lh.how === "voice" ? `Last: ${trigName(lh.cls)}, ignored` :
      `Last: ${nm} · velocity ${lh.v}${lh.how === "trained" ? " · from your training" : lh.how === "training" ? " · learning" : ""}`;
    g.fillText(txt, w / 2, hh / 2);
  }
  /* two octaves around your voice; lit keys are in your scale, red keys are playing */
  function kbRange() { const c = vl.trk?.note ?? 60; return Math.max(24, Math.min(84, Math.floor((c - 6) / 12) * 12)); }
  function kbWhites(lo) { const ws = []; for (let p = lo; p < lo + 25; p++) if (!VL.NAMES[p % 12].includes("#")) ws.push(p); return ws; }
  function kbKeyAt(x, y, w, hh) {
    const lo = kbRange(), whites = kbWhites(lo), ww = w / whites.length;
    if (y < hh * 0.6) for (let p = lo; p < lo + 25; p++) if (VL.NAMES[p % 12].includes("#")) { const i = whites.indexOf(p - 1), x0 = (i + 1) * ww - ww * 0.3; if (i >= 0 && x >= x0 && x <= x0 + ww * 0.6) return p; }
    return whites[Math.max(0, Math.min(whites.length - 1, Math.floor(x / ww)))];
  }
  function drawKeyboard(g, w, hh) {
    glowPads();
    g.clearRect(0, 0, w, hh);
    const lo = kbRange(), al = curAllowed(), on = new Set(vl.playing.map((n) => n.p));
    const whites = kbWhites(lo), ww = w / whites.length;
    whites.forEach((p, i) => {
      const ok = !al || al[p % 12];
      g.fillStyle = on.has(p) ? "#FF6B5E" : ok ? "#E9E7E1" : "#8E9099"; g.fillRect(i * ww + 0.5, 0, ww - 1, hh);
      if (p % 12 === 0) { g.fillStyle = "#00000088"; g.font = "9px system-ui"; g.textAlign = "center"; g.textBaseline = "bottom"; g.fillText(VL.name(p), i * ww + ww / 2, hh - 2); }
    });
    for (let p = lo; p < lo + 25; p++) if (VL.NAMES[p % 12].includes("#")) {
      const i = whites.indexOf(p - 1); if (i < 0) continue;
      const ok = !al || al[p % 12];
      g.fillStyle = on.has(p) ? "#FF6B5E" : ok ? "#1B1D22" : "#4A4C54"; g.fillRect((i + 1) * ww - ww * 0.3, 0, ww * 0.6, hh * 0.6);
    }
  }
}

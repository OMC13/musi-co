/* Musi-Co 0.4: saving and closing, recorder and audio check, drum pad, pattern templates, sound preview, FL-style plugin picker (F8). */
"use strict";

/* ================================================================== SAVE, CLOSE, RECOVER */
function choose(title, text, buttons) {
  return new Promise((res) => {
    const done = (v) => { bg.remove(); document.removeEventListener("keydown", key, true); res(v); };
    const key = (e) => { if (e.key === "Escape") { e.stopPropagation(); done(null); } };
    const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, title), text ? h("p", { class: "muted" }, text) : null,
      h("div", { class: "row end" }, ...buttons.map((b) => h("button", { class: "btn " + (b.cls || ""), onclick: () => done(b.value) }, b.label)))));
    document.body.append(bg);
    document.addEventListener("keydown", key, true);
    setTimeout(() => $(".btn.primary", bg)?.focus(), 30);
  });
}
async function saveProject(silent) {
  await flush();
  await api("POST", "/api/project/save");
  S.unsaved = false; UI.renderTitle();
  if (!silent) toast("Saved.");
}
async function songIsDirty() { await flush(); const st = await api("GET", `/api/state?since=${S.ver}`); S.unsaved = !!st.dirty; return S.unsaved; }
/* before opening another song: ask about unsaved changes. Returns false when the person cancels. */
async function confirmUnsaved() {
  if (!(await songIsDirty())) return true;
  const r = await choose(`Save changes to “${S.d.name}”?`, "If you don't save, everything since the last save is lost.",
    [{ label: "Cancel", value: null }, { label: "Don't save", value: "discard", cls: "danger" }, { label: "Save", value: "save", cls: "primary" }]);
  if (!r) return false;
  if (r === "save") await saveProject(true); else await api("POST", "/api/project/discard");
  return true;
}
/* called by the desktop window when you close Musi-Co with unsaved changes */
window.musicoAskClose = async () => {
  api("POST", "/api/app/close", { action: "asking" }).catch(() => {});
  if (!(await songIsDirty())) return api("POST", "/api/app/close", { action: "none" });
  const r = await choose(`Save changes to “${S.d.name}” before closing?`, "If you don't save, everything you did since the last save will be lost.",
    [{ label: "Cancel", value: "cancel" }, { label: "Don't save", value: "discard", cls: "danger" }, { label: "Save", value: "save", cls: "primary" }]);
  if (r === "save") await flush();
  E.asioStop && E.asioStop();
  await api("POST", "/api/app/close", { action: r || "cancel" });
};
if (!window.pywebview) window.addEventListener("beforeunload", (e) => { if (S.unsaved && !S.reloading) { e.preventDefault(); e.returnValue = ""; } });
async function offerRecovery(st) {
  if (!st.recovery) return;
  const r = await choose("Recover your unsaved work?", `Musi-Co closed without saving “${S.d.name}”. You can get back the changes you made after the last save.`,
    [{ label: "Discard them", value: "discard", cls: "danger" }, { label: "Recover", value: "recover", cls: "primary" }]);
  if (r === "recover") { await api("POST", "/api/project/recover"); await pull(true); toast("Recovered. Press Ctrl+S to keep it."); }
  else await api("POST", "/api/project/discard");
}

/* ================================================================== MICROPHONE: level, monitoring, recording (inside the window) */
const Mic = {
  stream: null, src: null, gain: null, an: null, mon: null, tap: null, silent: null, chunks: null, deviceId: null, peak: 0, hold: 0,
  cfg() { const c = AudioCfg.get(); return { inGain: c.inGain ?? 1, monitor: !!c.monitor, monVol: c.monVol ?? 0.8, inDevice: c.inDevice || "" }; },
  async open(deviceId) {
    const cfg = this.cfg();
    deviceId = deviceId ?? cfg.inDevice;
    if (this.stream && this.deviceId === deviceId) return;
    this.close();
    const ctx = E.ctx; E.resume();
    this.stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: deviceId ? { exact: deviceId } : undefined, echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 2 } });
    this.deviceId = deviceId;
    this.src = ctx.createMediaStreamSource(this.stream);
    this.gain = ctx.createGain(); this.gain.gain.value = cfg.inGain;
    this.an = ctx.createAnalyser(); this.an.fftSize = 2048;
    this.mon = ctx.createGain(); this.mon.gain.value = cfg.monitor ? cfg.monVol : 0;
    this.src.connect(this.gain); this.gain.connect(this.an); this.gain.connect(this.mon); this.mon.connect(E.G.out);
  },
  close() {
    if (this.recording) this.stopRec();
    if (this.stream) this.stream.getTracks().forEach((t) => t.stop());
    for (const n of [this.src, this.gain, this.mon, this.an]) try { n && n.disconnect(); } catch (e) {}
    this.stream = this.src = this.gain = this.mon = this.an = null;
  },
  setGain(v) { AudioCfg.set({ inGain: v }); if (this.gain) this.gain.gain.setTargetAtTime(v, E.ctx.currentTime, 0.02); },
  setMonitor(on, vol) { AudioCfg.set({ monitor: on, monVol: vol }); if (this.mon) this.mon.gain.setTargetAtTime(on ? vol : 0, E.ctx.currentTime, 0.02); },
  level() {
    if (!this.an) return { peak: 0, db: -Infinity, hold: 0 };
    const a = new Float32Array(this.an.fftSize); this.an.getFloatTimeDomainData(a);
    let p = 0; for (const v of a) p = Math.max(p, Math.abs(v));
    this.peak = Math.max(p, this.peak * 0.9);
    if (p >= this.hold || performance.now() - (this.holdAt || 0) > 1500) { this.hold = p; this.holdAt = performance.now(); }
    return { peak: this.peak, db: 20 * Math.log10(Math.max(this.peak, 1e-5)), hold: this.hold, clip: p >= 0.99 };
  },
  startRec() {
    const ctx = E.ctx;
    this.tap = new AudioWorkletNode(ctx, "tap", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2] });
    this.silent = ctx.createGain(); this.silent.gain.value = 0;
    this.chunks = [];
    this.tap.port.postMessage({ size: 2048 });
    this.tap.port.onmessage = (e) => this.chunks.push(e.data);
    this.gain.connect(this.tap); this.tap.connect(this.silent).connect(ctx.destination);
    this.recording = true;
  },
  stopRec() {
    this.recording = false;
    try { this.gain.disconnect(this.tap); this.tap.disconnect(); this.silent.disconnect(); } catch (e) {}
    const n = this.chunks.reduce((a, c) => a + c.length / 2, 0), L = new Float32Array(n), R = new Float32Array(n);
    let o = 0; for (const c of this.chunks) { for (let i = 0; i < c.length / 2; i++) { L[o + i] = c[i * 2]; R[o + i] = c[i * 2 + 1]; } o += c.length / 2; }
    this.chunks = null;
    return [L, R];
  },
};
/* Recording a take: called by startPlay / stopPlay when a mixer track is armed */
const Take = {
  async start(insert) {
    await Mic.open();
    Mic.startRec();
    this.state = { insert, beat: E.position(), lat: (E.ctx.outputLatency || E.ctx.baseLatency || 0) + 0.012 };
    S.micRec = true; UI.renderTop();
  },
  async stop() {
    if (!this.state) return;
    const st = this.state; this.state = null; S.micRec = false;
    let [L, R] = Mic.stopRec();
    const cut = Math.round(st.lat * E.ctx.sampleRate);
    if (L.length - cut < E.ctx.sampleRate * 0.2) { toast("The take was too short."); return; }
    L = L.subarray(cut); R = R.subarray(cut);
    const blob = new Blob([encodeWav([L, R], E.ctx.sampleRate, 24)], { type: "audio/wav" });
    const fd = new FormData(); fd.append("file", blob, `Take ${new Date().toTimeString().slice(0, 8).replace(/:/g, "")}.wav`);
    const r = await api("POST", "/api/media/upload", null, fd);
    const track = firstFreeTrack();
    await addAudioClip(r.src, S.d.mixer[st.insert]?.name || "Take", st.beat, track);
    edit((d) => { const ch = d.channels[d.channels.length - 1]; if (ch && ch.type === "audio") ch.insert = st.insert; });
    toast(`Take added to ${S.d.playlist.tracks[track]?.name || "the playlist"}, bar ${Math.floor(st.beat / sig(S.d)) + 1}.`);
    if (WM.isOpen("recorder")) WM.render("recorder");
  },
};
function dbText(db) { return isFinite(db) ? `${db.toFixed(1)} dB` : "−∞ dB"; }
/* a horizontal level meter canvas, updated from the frame loop */
function levelMeter(getLevel, cls = "lmeter") {
  const cv = h("canvas", { class: cls });
  (S.scopes = S.scopes || {})["lm:" + Math.random().toString(36).slice(2)] = { cv, draw: (g, w, hh) => {
    const l = getLevel() || { peak: 0, hold: 0 };
    g.fillStyle = "#0B0D11"; g.fillRect(0, 0, w, hh);
    const x = (v) => Math.max(0, Math.min(1, (20 * Math.log10(Math.max(v, 1e-5)) + 60) / 60)) * w;
    const gr = g.createLinearGradient(0, 0, w, 0); gr.addColorStop(0, "#2FD3B5"); gr.addColorStop(0.7, "#9BD04A"); gr.addColorStop(0.88, "#E8B04B"); gr.addColorStop(1, "#FF3B30");
    g.fillStyle = gr; g.fillRect(0, 2, x(l.peak), hh - 4);
    g.fillStyle = "#fff"; g.fillRect(x(l.hold) - 1, 0, 2, hh);
    g.fillStyle = "#ffffff22"; for (const db of [-48, -36, -24, -12, -6, 0]) g.fillRect(((db + 60) / 60) * w, 0, 1, hh);
  } };
  return cv;
}
function outputLevel() {
  if (!E.G) return null;
  if (!E.outAn) { E.outAn = E.ctx.createAnalyser(); E.outAn.fftSize = 2048; E.G.out.connect(E.outAn); }
  const a = new Float32Array(2048); E.outAn.getFloatTimeDomainData(a);
  let p = 0; for (const v of a) p = Math.max(p, Math.abs(v));
  E.outPeak = Math.max(p, (E.outPeak || 0) * 0.9);
  if (p >= (E.outHold || 0) || performance.now() - (E.outHoldAt || 0) > 1500) { E.outHold = p; E.outHoldAt = performance.now(); }
  return { peak: E.outPeak, hold: E.outHold };
}
function testTone(side) {
  E.resume();
  const ctx = E.ctx, t = ctx.currentTime;
  const pan = ctx.createStereoPanner(); pan.pan.value = side === "L" ? -1 : side === "R" ? 1 : 0;
  const g = ctx.createGain(); pan.connect(E.G.out);
  [0, 0.25, 0.5].forEach((d, i) => { const o = ctx.createOscillator(); o.frequency.value = [523.25, 659.25, 783.99][i]; const e = ctx.createGain(); e.gain.setValueAtTime(0, t + d); e.gain.linearRampToValueAtTime(0.25, t + d + 0.01); e.gain.exponentialRampToValueAtTime(0.001, t + d + 0.5); o.connect(e).connect(g); o.start(t + d); o.stop(t + d + 0.6); });
  g.connect(pan);
}
async function micCheck(btn) {
  try { await Mic.open(); } catch (e) { return toast("The microphone could not be opened: " + e.message, true); }
  const old = btn.textContent; btn.disabled = true;
  Mic.startRec();
  for (let i = 3; i > 0; i--) { btn.textContent = `Say something… ${i}`; await new Promise((r) => setTimeout(r, 1000)); }
  const [L, R] = Mic.stopRec();
  btn.textContent = "Playing it back…";
  const buf = E.ctx.createBuffer(2, L.length, E.ctx.sampleRate); buf.copyToChannel(L, 0); buf.copyToChannel(R, 1);
  const s = E.ctx.createBufferSource(); s.buffer = buf; s.connect(E.G.out); s.start();
  let p = 0; for (const v of L) p = Math.max(p, Math.abs(v));
  setTimeout(() => { btn.textContent = old; btn.disabled = false; toast(p < 0.01 ? "Nothing was heard. Check the microphone, its cable and Windows privacy settings." : p > 0.98 ? "It works, but it clips. Lower the input gain." : "Your microphone works."); }, buf.duration * 1000 + 200);
}
async function webDevices() {
  let list = [];
  try { list = await navigator.mediaDevices.enumerateDevices(); } catch (e) {}
  if (list.length && !list.some((d) => d.label)) {
    try { const s = await navigator.mediaDevices.getUserMedia({ audio: true }); s.getTracks().forEach((t) => t.stop()); list = await navigator.mediaDevices.enumerateDevices(); } catch (e) {}
  }
  return { ins: list.filter((d) => d.kind === "audioinput"), outs: list.filter((d) => d.kind === "audiooutput") };
}
function devName(d) { return (d.label || "Device").replace(/^Default - /, "Default · "); }

/* ---- the Recorder window: everything needed to record a voice, in order */
function openRecorder() {
  WM.open("recorder", { icon: "mic", title: "Record audio", x: Math.max(30, innerWidth / 2 - 330), y: 40, w: 640, h: 600, color: "#FF3B30", keep: true, render: renderRecorder, onClose: () => { if (!Mic.recording && !AudioCfg.get().monitor) Mic.close(); } });
}
async function renderRecorder(b) {
  b.innerHTML = ""; b.classList.add("col", "pad", "recorder");
  const cfg = Mic.cfg();
  const { ins } = await webDevices();
  const devSel = h("select", { "aria-label": "Microphone" }, ...ins.map((d) => h("option", { value: d.deviceId === "default" ? "" : d.deviceId, selected: (cfg.inDevice || "") === (d.deviceId === "default" ? "" : d.deviceId) }, devName(d))));
  devSel.addEventListener("change", async () => { AudioCfg.set({ inDevice: devSel.value }); try { await Mic.open(devSel.value); } catch (e) { toast(e.message, true); } });
  let err = null;
  try { await Mic.open(); } catch (e) { err = e.message; }
  const lvl = h("b", { class: "dbval" }, "−∞ dB");
  const meter = levelMeter(() => { const l = Mic.level(); lvl.textContent = dbText(l.db); lvl.classList.toggle("clip", !!l.clip); return l; }, "lmeter big");
  const gain = h("input", { type: "range", min: 0, max: 3, step: 0.01, value: cfg.inGain, "aria-label": "Input gain" });
  const gainTxt = h("span", { class: "mono" }, Math.round(cfg.inGain * 100) + "%");
  gain.addEventListener("input", () => { Mic.setGain(+gain.value); gainTxt.textContent = Math.round(gain.value * 100) + "%"; });
  const monOn = h("input", { type: "checkbox", checked: cfg.monitor });
  const monVol = h("input", { type: "range", min: 0, max: 1.5, step: 0.01, value: cfg.monVol, "aria-label": "Monitor volume" });
  const applyMon = () => Mic.setMonitor(monOn.checked, +monVol.value);
  monOn.addEventListener("change", applyMon); monVol.addEventListener("input", applyMon);
  const d = S.d;
  let armed = d.mixer.findIndex((m, i) => i > 0 && m.armed);
  const trackSel = h("select", { "aria-label": "Mixer track" }, h("option", { value: "new" }, "+ New track “Vocals”"), ...d.mixer.map((m, i) => i && h("option", { value: i, selected: i === armed }, `${i} · ${m.name}`)));
  const recBtn = h("button", { class: "bigrec" + (S.micRec ? " on" : ""), onclick: async () => {
    if (S.micRec) { stopPlay(); return; }
    let ins = trackSel.value === "new" ? null : +trackSel.value;
    if (ins === null) edit((dd) => { const used = new Set(dd.channels.map((c) => c.insert)); let i = 1; while (i < dd.mixer.length && (used.has(i) || dd.mixer[i].fx.length)) i++; if (i >= dd.mixer.length) dd.mixer.push(newInsert(dd.mixer.length)); dd.mixer[i].name = "Vocals"; ins = i; });
    edit((dd) => { dd.mixer.forEach((m, i) => (m.armed = i === ins)); dd.mode = "song"; });
    S.recArmed = true; UI.renderTop();
    if (E.playing) E.stop(false);
    startPlay();
    setTimeout(() => WM.render("recorder"), 200);
  } }, h("i"), S.micRec ? "Stop" : "Record");
  b.append(
    h("div", { class: "rstep" }, h("span", { class: "rnum" }, "1"), h("div", { class: "grow col" }, h("b", {}, "Microphone"), devSel, err ? h("small", { class: "warn" }, "Musi-Co can't open the microphone: " + err + ". Allow microphone access in Windows Settings › Privacy › Microphone.") : null)),
    h("div", { class: "rstep" }, h("span", { class: "rnum" }, "2"), h("div", { class: "grow col" }, h("b", {}, "Check your level"), h("small", { class: "muted" }, "Sing or speak at full voice: the bar should stay in the green and yellow, never red."),
      h("div", { class: "row nowrap" }, meter, lvl), h("div", { class: "row nowrap" }, h("span", { class: "muted" }, "Input gain"), gain, gainTxt, h("button", { class: "btn sm", onclick: (e) => micCheck(e.currentTarget) }, "Mic check (3 s)")),
      h("label", { class: "row nowrap" }, monOn, h("span", {}, "Hear myself (monitor)"), monVol, h("small", { class: "muted" }, "Use headphones")))),
    h("div", { class: "rstep" }, h("span", { class: "rnum" }, "3"), h("div", { class: "grow col" }, h("b", {}, "Where it goes"), trackSel, h("small", { class: "muted" }, "The take lands in the playlist on the first free track, at the playhead, and plays through this mixer track."))),
    h("div", { class: "rstep" }, h("span", { class: "rnum" }, "4"), h("div", { class: "grow col" }, h("b", {}, "Record"), h("small", { class: "muted" }, "The song plays from the playhead while you record. Press again (or Space) to stop."), recBtn)));
}

/* ================================================================== DRUM PAD */
const PAD_KEYS = ["Digit1", "Digit2", "Digit3", "Digit4", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyA", "KeyS", "KeyD", "KeyF", "KeyZ", "KeyX", "KeyC", "KeyV"];
const keyLabel = (code) => (code || "").replace(/^Key|^Digit|^Numpad/, "").replace("Comma", ",").replace("Period", ".").replace("Semicolon", ";").replace("Slash", "/") || "—";
const PAD = { edit: false, sel: 0, waitKey: false };
function padConfig(d = S.d) {
  if (d.drumpad && d.drumpad.pads) return d.drumpad;
  const drums = d.channels.filter((c) => c.type === "sampler");
  return { pads: PAD_KEYS.map((k, i) => ({ ch: drums[i]?.id || null, note: drums[i]?.root || 60, key: k, name: drums[i]?.name || "", color: drums[i]?.color || COLORS[i % COLORS.length], vel: 110 })) };
}
function setPads(fn) { edit((d) => { const c = JSON.parse(JSON.stringify(padConfig(d))); fn(c, d); d.drumpad = c; }); }
function openDrumPad() { WM.open("drumpad", { icon: "drumpad", title: "Drum pad", keep: true, x: 240, y: 40, w: 760, h: 560, color: "#FF8A3D", render: renderDrumPad }); }
function hitPad(i, vel) {
  const cfg = padConfig(), p = cfg.pads[i];
  const el = $(`.pad[data-i="${i}"]`);
  if (el) { el.classList.remove("hit"); void el.offsetWidth; el.classList.add("hit"); }
  if (PAD.edit) { PAD.sel = i; WM.render("drumpad"); }
  if (!p || !p.ch || !Song.channel(S.d, p.ch)) return;
  const v = vel ?? p.vel ?? 110;
  E.keyOn(p.ch, p.note ?? 60, v);
  setTimeout(() => E.keyOff(p.ch, p.note ?? 60), 250);
  if (S.recArmed && E.playing && S.d.mode !== "song") padRecord(p, v);
}
function padRecord(p, v) {
  const d = S.d, pat = Song.pattern(d), L = Song.patternBeats(d, pat);
  const pos = ((E.position() % L) + L) % L, step = Math.round(pos * 4) % Math.round(L * 4);
  const ch = Song.channel(d, p.ch);
  editQuiet((dd) => {
    const pc = Song.pattern(dd), cd = pc.data[p.ch] || (pc.data[p.ch] = { steps: [], notes: [] });
    if (ch.type === "sampler" && !(cd.notes || []).length && (p.note ?? 60) === (ch.root || 60)) { while (cd.steps.length <= step) cd.steps.push(false); cd.steps[step] = true; }
    else (cd.notes = cd.notes || []).push({ id: uid(), p: p.note ?? 60, s: step / 4, d: 0.25, v });
  });
  commit();
}
function padKeyDown(e) {
  if (WM.focused !== "drumpad" || e.ctrlKey || e.metaKey || e.altKey) return false;
  if (PAD.waitKey) { e.preventDefault(); const code = e.code; PAD.waitKey = false; if (code !== "Escape") setPads((c) => { c.pads.forEach((p) => { if (p.key === code) p.key = ""; }); c.pads[PAD.sel].key = code; }); else WM.render("drumpad"); return true; }
  const i = padConfig().pads.findIndex((p) => p.key === e.code);
  if (i < 0) return false;
  e.preventDefault(); if (!e.repeat) hitPad(i);
  return true;
}
function padAssignSample(i, src, name) {
  const id = addChannel({ type: "sampler", sample: src, name });
  setPads((c, d) => { const ch = Song.channel(d, id); Object.assign(c.pads[i], { ch: id, note: 60, name, color: ch?.color || c.pads[i].color }); });
}
function packKitMenu() {
  return Browser.packs.filter((p) => p.kind === "pack").map((pk) => ({ label: pk.name, on: () => {
    const files = pk.files.filter((f) => !/loop|riff/i.test(f)).slice(0, 16);
    const ids = files.map((f) => addChannel({ type: "sampler", sample: f, name: f.split("/").pop().replace(/\.\w+$/, "") }));
    setPads((c, d) => { ids.forEach((id, k) => { const ch = Song.channel(d, id); Object.assign(c.pads[k], { ch: id, note: 60, name: ch?.name || "", color: ch?.color }); }); });
    toast(`${pk.name} loaded on the pads.`);
  } }));
}
function renderDrumPad(body) {
  body.innerHTML = ""; body.classList.add("drumpad");
  const cfg = padConfig(), d = S.d;
  const tools = WM.wins.drumpad.tools; tools.innerHTML = "";
  tools.append(h("button", { class: "tbtn sm" + (PAD.edit ? " on" : ""), "data-tip": "Set up the pads: sound, note, key and color", onclick: () => { PAD.edit = !PAD.edit; WM.render("drumpad"); } }, "⚙ Configure"),
    h("button", { class: "tbtn sm", onclick: (e) => Menu.at(e.currentTarget, [{ header: "Load a kit" }, ...packKitMenu(), "-", { label: "Use the channel rack's drums", on: () => { edit((dd) => { delete dd.drumpad; }); } }, { label: "Clear every pad", on: () => setPads((c) => c.pads.forEach((p) => Object.assign(p, { ch: null, name: "" }))) }]) }, "Kits ▾"),
    h("span", { class: "muted" }, S.recArmed ? "● Recording into the pattern while playing" : "Arm Record and press Play to record the pads into the pattern"));
  const grid = h("div", { class: "padgrid" });
  cfg.pads.forEach((p, i) => {
    const ch = p.ch && Song.channel(d, p.ch);
    const pad = h("button", { class: "pad" + (PAD.edit && PAD.sel === i ? " sel" : "") + (ch ? "" : " empty"), "data-i": i, style: { "--c": p.color || "#555" } },
      h("span", { class: "pname" }, ch ? p.name || ch.name : "Empty"), h("span", { class: "pnote" }, ch && ch.type !== "sampler" ? noteName(p.note ?? 60) : ""), h("kbd", {}, keyLabel(p.key)));
    pad.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; e.preventDefault(); const r = pad.getBoundingClientRect(); const vel = Math.round(60 + 67 * (1 - (e.clientY - r.top) / r.height)); hitPad(i, PAD.edit ? undefined : vel); });
    pad.addEventListener("contextmenu", (e) => { e.preventDefault(); PAD.sel = i; Menu.open([{ header: `Pad ${i + 1}` }, { label: "Configure this pad", on: () => { PAD.edit = true; PAD.sel = i; WM.render("drumpad"); } },
      { label: "Sound", sub: d.channels.filter((c) => c.type !== "audio").map((c) => ({ label: c.name, color: c.color, checked: c.id === p.ch, on: () => setPads((cc) => Object.assign(cc.pads[i], { ch: c.id, name: c.name, color: c.color, note: c.root || 60 })) })) },
      { label: "Clear", on: () => setPads((cc) => Object.assign(cc.pads[i], { ch: null, name: "" })) }], e.clientX, e.clientY); });
    pad.addEventListener("dragover", (e) => { e.preventDefault(); pad.classList.add("drop"); });
    pad.addEventListener("dragleave", () => pad.classList.remove("drop"));
    pad.addEventListener("drop", (e) => { e.preventDefault(); pad.classList.remove("drop"); const m = dragData(e); if (m?.kind === "sample") padAssignSample(i, m.src, m.src.split("/").pop().replace(/\.\w+$/, "")); else if (m?.kind === "inst") { const id = addChannel({ type: "synth", synth: m.synth, preset: m.preset, name: m.preset }); setPads((c) => Object.assign(c.pads[i], { ch: id, name: m.preset, note: 60 })); } });
    grid.append(pad);
  });
  body.append(grid);
  if (PAD.edit) {
    const p = cfg.pads[PAD.sel];
    const set = (k, v) => setPads((c) => (c.pads[PAD.sel][k] = v));
    const chSel = h("select", { "aria-label": "Sound" }, h("option", { value: "" }, "— none —"), ...d.channels.filter((c) => c.type !== "audio").map((c) => h("option", { value: c.id, selected: c.id === p.ch }, c.name)));
    chSel.addEventListener("change", () => { const c = Song.channel(d, chSel.value); setPads((cc) => Object.assign(cc.pads[PAD.sel], { ch: chSel.value || null, name: c?.name || "", color: c?.color || p.color, note: c?.root || 60 })); });
    const note = h("select", { "aria-label": "Note" }, ...Array.from({ length: 88 }, (_, k) => k + 21).map((n) => h("option", { value: n, selected: n === (p.note ?? 60) }, noteName(n))));
    note.addEventListener("change", () => set("note", +note.value));
    const nm = h("input", { value: p.name || "", "aria-label": "Pad name" }); nm.addEventListener("change", () => set("name", nm.value)); nm.addEventListener("keydown", (e) => e.stopPropagation());
    const vel = h("input", { type: "range", min: 1, max: 127, value: p.vel ?? 110, "aria-label": "Velocity" }); vel.addEventListener("change", () => set("vel", +vel.value));
    const keyBtn = h("button", { class: "btn" + (PAD.waitKey ? " primary" : ""), onclick: () => { PAD.waitKey = true; WM.render("drumpad"); } }, PAD.waitKey ? "Press a key… (Esc cancels)" : `Key: ${keyLabel(p.key)}`);
    const sw = h("div", { class: "swatches" }, ...COLORS.map((c) => h("button", { class: "swatch" + (c === p.color ? " on" : ""), style: { background: c }, "aria-label": c, onclick: () => set("color", c) })));
    body.append(h("div", { class: "padedit" }, h("h4", {}, `Pad ${PAD.sel + 1}`),
      setRow("Sound", "A channel from the rack, or drop a sample on the pad.", h("div", { class: "row nowrap" }, chSel, h("button", { class: "btn sm", onclick: (e) => Menu.at(e.currentTarget, Browser.packs.map((pk) => ({ label: pk.name, sub: pk.files.slice(0, 60).map((f) => ({ label: f.split("/").pop().replace(/\.\w+$/, ""), on: () => padAssignSample(PAD.sel, f, f.split("/").pop().replace(/\.\w+$/, "")) })) }))) }, "From a pack ▾"))),
      setRow("Note", "Which note the pad plays (for melodic instruments).", note), setRow("Name", "", nm), setRow("Keyboard key", "Plays the pad while this window is focused.", keyBtn),
      setRow("Velocity", "How hard the keyboard key hits.", vel), setRow("Color", "", sw)));
  }
}

/* ================================================================== PATTERN TEMPLATES */
const ROLE = { kick: ["Kick", /kick/i], snare: ["Snare", /^snare$|snare(?! roll)/i], clap: ["Clap", /clap/i], hat: ["Hat", /^hat$|hat(?! open)(?!.*open)/i], ohat: ["Open Hat", /hat open|open hat/i],
  rim: ["Rim", /rim/i], perc: ["Perc", /perc|shaker|cowbell|conga/i], shaker: ["Shaker", /shaker/i], tom: ["Tom", /tom/i], crash: ["Crash", /crash/i], ride: ["Ride", /ride/i],
  doum: ["Doum", /doum/i], tek: ["Tek", /tek$|tek\b|tak/i], sak: ["Sak", /sak|\bka\b/i], chk: ["Chkachek", /chkachek(?! clack)/i], bendir: ["Bendir", /bendir/i], tbal: ["Tbal", /^tbal$/i] };
const GENRE_PACK = { Trap: "Musi Trap", Drill: "Musi Drill", "Boom Bap": "Musi Boom Bap", "Lo-fi": "Musi Lo-fi", House: "Musi House", Techno: "Musi House", Disco: "Musi House", "UK Garage": "Musi House",
  Rock: "Musi Rock", Funk: "Musi Rock", Pop: "Musi Rock", Metal: "Musi Metal", Jazz: "Musi Jazz", Reggaeton: "Musi Trap", Afrobeat: "Musi Trap", Dancehall: "Musi Trap", "Drum & Bass": "Musi Boom Bap", Dubstep: "Musi Drill", Tunisian: "Musi Tunisia", Arabic: "Musi Arabic Perc" };
const x16 = (s) => [...s.replace(/\s/g, "")].map((c) => c !== ".");
const TEMPLATES = [
  { genre: "Trap", name: "Trap 1", bpm: 140, rows: { kick: "x......x..x.....", clap: "....x.......x...", hat: "xxxxxxxxxxxxxxxx", ohat: "..............x." } },
  { genre: "Trap", name: "Trap 2 (rolls)", bpm: 145, rows: { kick: "x.....x...x..x..", snare: "....x.......x...", hat: "x.x.x.xxx.x.x.xx", perc: "...x......x....." } },
  { genre: "Trap", name: "Trap half-time", bpm: 70, rows: { kick: "x.........x.....", clap: "........x.......", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Drill", name: "UK Drill", bpm: 142, rows: { kick: "x.........x.....", snare: "......x.......x.", hat: "x..x..x.x..x..x.", perc: "...x.......x...." } },
  { genre: "Drill", name: "NY Drill", bpm: 140, rows: { kick: "x.....x...x.....", snare: "....x.........x.", hat: "x.xx.x.x.xx.x.x." } },
  { genre: "Boom Bap", name: "Boom Bap 1", bpm: 90, rows: { kick: "x......x.x......", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x.", ohat: "...............x" } },
  { genre: "Boom Bap", name: "Boom Bap 2", bpm: 92, rows: { kick: "x.....x...x..x..", snare: "....x.......x...", hat: "x.xxx.x.x.xxx.x." } },
  { genre: "Lo-fi", name: "Lo-fi chill", bpm: 82, rows: { kick: "x......x..x.....", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x.", rim: "..........x....." } },
  { genre: "House", name: "House 1", bpm: 124, rows: { kick: "x...x...x...x...", clap: "....x.......x...", hat: "..x...x...x...x.", ohat: "..x...x...x...x." } },
  { genre: "House", name: "Deep house", bpm: 120, rows: { kick: "x...x...x...x...", clap: "....x.......x...", hat: "x.xxx.xxx.xxx.xx", perc: "...x..x....x..x." } },
  { genre: "Techno", name: "Techno", bpm: 130, rows: { kick: "x...x...x...x...", hat: "..x...x...x...x.", rim: "....x..x...x..x.", clap: "........x......." } },
  { genre: "Disco", name: "Disco", bpm: 118, rows: { kick: "x...x...x...x...", snare: "....x.......x...", ohat: "..x...x...x...x.", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "UK Garage", name: "2-step garage", bpm: 132, rows: { kick: "x.......x..x....", snare: "....x.......x...", hat: "..x.x.x...x.x.x." } },
  { genre: "Rock", name: "Rock beat", bpm: 120, rows: { kick: "x.....x.x.......", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x.", crash: "x..............." } },
  { genre: "Rock", name: "Rock driving", bpm: 140, rows: { kick: "x.x...x.x.x...x.", snare: "....x.......x...", ride: "x.x.x.x.x.x.x.x." } },
  { genre: "Funk", name: "Funk", bpm: 100, rows: { kick: "x..x..x...x..x..", snare: "....x..x.x..x...", hat: "xxxxxxxxxxxxxxxx" } },
  { genre: "Pop", name: "Pop", bpm: 110, rows: { kick: "x.......x.x.....", snare: "....x.......x...", clap: "....x.......x...", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Metal", name: "Metal double kick", bpm: 180, rows: { kick: "xxxxxxxxxxxxxxxx", snare: "....x.......x...", crash: "x.......x......." } },
  { genre: "Jazz", name: "Jazz swing", bpm: 120, rows: { ride: "x..x.xx..x.xx..x", hat: "....x.......x...", kick: "x.........x....." } },
  { genre: "Reggaeton", name: "Dembow", bpm: 95, rows: { kick: "x...x...x...x...", snare: "...x..x....x..x.", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Afrobeat", name: "Afrobeats", bpm: 105, rows: { kick: "x.....x...x.....", snare: "...x......x..x..", rim: "..x..x..x...x...", hat: "x.xxx.xxx.xxx.xx" } },
  { genre: "Dancehall", name: "Dancehall", bpm: 100, rows: { kick: "x..x..x.x..x..x.", snare: "....x.......x..." , hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Drum & Bass", name: "Drum & bass", bpm: 174, rows: { kick: "x.........x.....", snare: "....x.......x...", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Dubstep", name: "Dubstep", bpm: 140, rows: { kick: "x.........x.....", snare: "........x.......", hat: "x.x.x.x.x.x.x.x." } },
  { genre: "Tunisian", name: "Fazzani", bpm: 100, rows: { doum: "x.....x.....x...", tek: "...x....x.x...x.", sak: "..x..x.....x..x." } },
  { genre: "Tunisian", name: "Stambeli (12/8 feel)", bpm: 120, rows: { chk: "x.xx.xx.xx.xx.x.", tbal: "x.....x...x....." } },
  { genre: "Tunisian", name: "Mezoued groove", bpm: 110, rows: { doum: "x.....x.x.......", tek: "...x.x....x.x.x.", bendir: "x.......x......." } },
  { genre: "Arabic", name: "Maqsum", bpm: 100, rows: { doum: "x.....x.........", tek: "...x....x...x...", sak: "..x.......x...x." } },
  { genre: "Arabic", name: "Baladi", bpm: 100, rows: { doum: "x..x....x.......", tek: "......x.....x.x.", sak: "..x.x.......x..." } },
  { genre: "Arabic", name: "Saidi", bpm: 105, rows: { doum: "x.....x.x.......", tek: "...x........x...", sak: "....x.x......x.x" } },
  { genre: "Arabic", name: "Malfuf", bpm: 120, rows: { doum: "x.......", tek: "...x..x.", sak: "......x." } },
];
function findPackSample(role, genre) {
  const [, re] = ROLE[role];
  const order = [GENRE_PACK[genre], "Musi Tunisia", "Musi Arabic Perc", "Musi Trap", "Musi House", "Musi Boom Bap", "Musi Rock", "Musi Jazz"].filter(Boolean);
  for (const pn of order) { const pk = Browser.packs.find((p) => p.name === pn); const f = pk?.files.find((f) => re.test(f.split("/").pop().replace(/\.\w+$/, ""))); if (f) return f; }
  for (const pk of Browser.packs) { const f = pk.files.find((f) => re.test(f.split("/").pop().replace(/\.\w+$/, ""))); if (f) return f; }
  return null;
}
async function applyTemplate(t, setTempo) {
  if (!Browser.packs.length) await Browser.load();
  const ids = {};
  for (const role of Object.keys(t.rows)) {
    const label = ROLE[role][0];
    const ex = S.d.channels.find((c) => c.type === "sampler" && c.name.toLowerCase() === label.toLowerCase());
    if (ex) { ids[role] = ex.id; continue; }
    const f = findPackSample(role, t.genre);
    ids[role] = addChannel({ type: "sampler", sample: f || "", name: label });
  }
  edit((d) => {
    const p = { id: uid(), name: t.name, color: COLORS[d.patterns.length % COLORS.length], data: {} };
    for (const [role, row] of Object.entries(t.rows)) { let st = x16(row); while (st.length < 16) st = st.concat(st); p.data[ids[role]] = { steps: st.slice(0, Math.max(16, st.length)), notes: [] }; }
    d.patterns.push(p); d.current_pattern = p.id;
    if (setTempo) d.bpm = t.bpm;
  });
  toast(`“${t.name}” added as a new pattern${setTempo ? ` at ${t.bpm} BPM` : ""}.`);
}
function templateMenu() {
  const g = {}; for (const t of TEMPLATES) (g[t.genre] = g[t.genre] || []).push(t);
  return [{ label: "Template library…", on: openTemplates }, "-", ...Object.entries(g).map(([genre, list]) => ({ label: genre, sub: list.map((t) => ({ label: `${t.name} · ${t.bpm} BPM`, on: () => applyTemplate(t, false) })) }))];
}
const TPL = { genre: "All", tempo: true };
function openTemplates() { WM.open("templates", { icon: "patterns", title: "Pattern templates", x: 120, y: 40, w: 880, h: 600, color: "#FF8A3D", render: renderTemplates }); }
function renderTemplates(b) {
  b.innerHTML = ""; b.classList.add("tplwin");
  const genres = ["All", ...new Set(TEMPLATES.map((t) => t.genre))];
  const tempo = h("input", { type: "checkbox", checked: TPL.tempo }); tempo.addEventListener("change", () => (TPL.tempo = tempo.checked));
  b.append(h("div", { class: "row" }, ...genres.map((g) => h("button", { class: "tbtn sm" + (TPL.genre === g ? " on" : ""), onclick: () => { TPL.genre = g; WM.render("templates"); } }, g)), h("span", { class: "spacer" }), h("label", { class: "row nowrap" }, tempo, "Also set the song tempo")));
  const grid = h("div", { class: "tplgrid" });
  for (const t of TEMPLATES.filter((x) => TPL.genre === "All" || x.genre === TPL.genre)) {
    const cv = h("canvas");
    grid.append(h("div", { class: "tplcard", role: "button", tabindex: 0, "data-hint": "Click to add this beat as a new pattern", onclick: () => applyTemplate(t, TPL.tempo) },
      h("div", { class: "row nowrap" }, h("b", { class: "grow" }, t.name), h("span", { class: "badge" }, t.bpm + " BPM")), h("small", { class: "muted" }, t.genre + " · " + Object.keys(t.rows).map((r) => ROLE[r][0]).join(", ")), cv));
    requestAnimationFrame(() => { const rows = Object.values(t.rows), w = cv.clientWidth, hh = cv.clientHeight, g = fitCanvas(cv, w, hh); g.clearRect(0, 0, w, hh); rows.forEach((row, i) => { const st = x16(row), rh = hh / rows.length; st.forEach((on, k) => { g.fillStyle = on ? COLORS[i % COLORS.length] : "#ffffff10"; g.fillRect((k / st.length) * w + 1, i * rh + 1, w / st.length - 2, rh - 2); }); }); });
  }
  b.append(grid);
}

/* ================================================================== SOUND PREVIEW (try an instrument or effect before adding it) */
const PV = { inst: null, gain: null, synth: null, preset: null };
function pvStop() { if (PV.inst) { PV.inst.allOff(E.ctx.currentTime); const i = PV.inst; setTimeout(() => { i.dispose(); }, 1500); } PV.inst = null; }
function pvLoad(synth, preset) {
  pvStop();
  E.resume();
  if (!PV.gain) { PV.gain = E.ctx.createGain(); PV.gain.gain.value = 0.9; PV.gain.connect(E.G.out); }
  const I = INSTRUMENTS[synth]; if (!I) return;
  PV.synth = synth; PV.preset = preset;
  PV.inst = new I.cls(E.ctx, PV.gain, resolveParams(synth, preset, {}), { id: "preview", root: 60, sample: "" }, {});
}
function pvOn(p, v = 100) { if (PV.inst) PV.inst.noteOn(E.ctx.currentTime + 0.005, p, v); }
function pvOff(p) { if (PV.inst) PV.inst.noteOff(E.ctx.currentTime, p); }
function openPreview(item) {
  S.pvItem = item;
  if (item.kind === "inst" && item.synth && item.synth !== "vst") pvLoad(item.synth, item.preset);
  WM.open("preview", { icon: item.glyph || (item.kind === "fx" ? "knob" : "note"), title: () => `Preview · ${S.pvItem.name}`, x: Math.max(40, innerWidth / 2 - 380), y: 60, w: 740, h: 460, color: item.color, render: renderPreview, onClose: pvStop });
}
function renderPreview(b) {
  const it = S.pvItem; b.innerHTML = ""; b.className = "wbody chwin" + (INSTRUMENTS[it.synth]?.skin ? " skin skin-" + INSTRUMENTS[it.synth].skin : "");
  b.append(h("div", { class: "nameplate", style: INSTRUMENTS[it.synth]?.skin ? null : { background: `linear-gradient(135deg, ${it.color}, ${shade(it.color, -70)})` } }, glyphSvg(it.glyph || "note", "currentColor", 26),
    h("div", { class: "col", style: { gap: "1px" } }, h("b", {}, it.name), h("small", {}, it.about || "")), h("span", { class: "spacer" }), h("span", { class: "fam" }, it.kind === "fx" ? "Effect" : "Preview")));
  if (it.kind === "inst" && INSTRUMENTS[it.synth]) {
    const I = INSTRUMENTS[it.synth];
    const sel = h("select", { class: "psel wide", "aria-label": "Preset" }, ...Object.keys(I.cls.PRESETS).map((p) => h("option", { value: p, selected: p === PV.preset }, p)));
    sel.addEventListener("change", () => { pvLoad(it.synth, sel.value); it.preset = sel.value; });
    const step = (k) => { const l = Object.keys(I.cls.PRESETS); const i = (l.indexOf(sel.value) + k + l.length) % l.length; sel.value = l[i]; sel.dispatchEvent(new Event("change")); };
    b.append(h("div", { class: "presetbar" }, h("span", { class: "muted" }, "Preset"), h("button", { class: "tbtn sm", onclick: () => step(-1) }, "◀"), sel, h("button", { class: "tbtn sm", onclick: () => step(1) }, "▶"),
      h("span", { class: "spacer" }), h("small", { class: "muted" }, "Play the keys below or your computer keyboard")));
    const viz = instViz(it.synth, "preview");
    if (viz) { S.scopes["viz:preview"].draw = ((d0) => (g, w, hh) => VIZ[I.skin](g, w, hh, PV.inst, E.ctx.currentTime, d0))({}); b.append(viz); }
    b.append(pianoKeys(null, 48, 84, { on: pvOn, off: pvOff }));
    b.append(h("div", { class: "row" }, h("button", { class: "btn primary", onclick: () => { addChannel({ type: it.synth === "sampler" ? "sampler" : "synth", synth: it.synth, preset: sel.value, name: sel.value }); toast(`${sel.value} added to the channel rack.`); } }, "+ Add as a new channel"),
      h("button", { class: "btn", disabled: Song.channel(S.d, S.selCh)?.synth !== it.synth, onclick: () => edit((dd) => { const c = Song.channel(dd, S.selCh); c.preset = sel.value; c.params = {}; c.name = sel.value; }) }, "Load into the selected channel"),
      h("small", { class: "muted" }, "Or drag it from the library onto the channel rack.")));
  } else if (it.kind === "inst") {
    b.append(h("p", { class: "muted" }, "VST3 instruments play after you add them."), h("button", { class: "btn primary", onclick: it.add }, "+ Add as a new channel"));
  } else {
    const cv = h("canvas", { class: "pvthumb" });
    b.append(cv, h("div", { class: "row" }, h("button", { class: "btn primary", onclick: () => { it.add(); if (!WM.isOpen("mixer")) openMixer(); } }, `+ Add to mixer track ${S.selInsert || 1}`), h("button", { class: "btn", onclick: () => { it.addTo(0); openMixer(); } }, "Add to the master")));
    requestAnimationFrame(() => { const g = fitCanvas(cv, cv.clientWidth, cv.clientHeight); drawThumb(g, cv.clientWidth, cv.clientHeight, it); });
  }
}

/* ================================================================== PLUGIN PICKER (F8), FL Studio style */
const PICK = { cat: "All" };
function pickerItems() {
  const gens = [], fxs = [];
  for (const [k, v] of Object.entries(INSTRUMENTS)) gens.push({ kind: "inst", synth: k, preset: Object.keys(v.cls.PRESETS)[0], name: v.label, about: v.about, color: v.color, glyph: v.glyph || "note", cat: v.family || "Synths", n: v.cls.DEFS.length, skin: v.skin,
    drag: { kind: "inst", synth: k, preset: Object.keys(v.cls.PRESETS)[0] }, add: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: Object.keys(v.cls.PRESETS)[0], name: k === "sampler" ? "Sampler" : Object.keys(v.cls.PRESETS)[0] }) });
  for (const p of S.plugins.filter((x) => x.is_instrument)) gens.push({ kind: "inst", synth: "vst", name: p.name, about: p.vendor || "VST3 instrument", color: "#7E57C2", glyph: "plug", cat: "VST3", n: 8, drag: { kind: "vst", p }, add: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }) });
  for (const [k, v] of Object.entries(EFFECTS)) { const [cat, g, c] = FX_INFO[k] || ["Effects", "knob", "#8C9BFF"]; fxs.push({ kind: "fx", type: k, name: v.label, about: v.about, color: c, glyph: g, cat, n: (v.cls.DEFS || []).length || 6, drag: { kind: "fx", type: k }, add: () => addFx(S.selInsert || 1, { type: k }), addTo: (i) => addFx(i, { type: k }) }); }
  for (const p of S.plugins.filter((x) => !x.is_instrument)) fxs.push({ kind: "fx", type: "vst", name: p.name, about: p.vendor || "VST3 effect", color: "#5E35B1", glyph: "plug", cat: "VST3", n: 8, drag: { kind: "vstfx", p }, add: () => addFx(S.selInsert || 1, { type: "vst", p }), addTo: (i) => addFx(i, { type: "vst", p }) });
  return { gens, fxs };
}
function openLibrary(cat) {
  if ($("#picker")) { closePicker(); return; }
  if (cat === "effects") PICK.cat = "All";
  const { gens, fxs } = pickerItems();
  const col = (title, list) => {
    const wrap = h("div", { class: "pk-col" }, h("h2", {}, title));
    const tiles = h("div", { class: "pk-tiles" });
    for (const it of list) {
      const w = Math.round(Math.min(190, 92 + it.n * 5.5)), hh = it.kind === "inst" ? (it.synth === "membrane" || it.synth === "mallets" ? 74 : 82) : 66;
      const cv = h("canvas", { width: w * 2, height: hh * 2, style: { width: w + "px", height: hh + "px" } });
      const t = h("button", { class: "pk-tile" + (PICK.cat !== "All" && PICK.cat !== it.cat ? " dim" : ""), draggable: "true", "data-name": it.name, "aria-label": it.name }, cv, h("span", { class: "pk-label" }, it.name));
      t.addEventListener("click", () => { closePicker(); openPreview(it); });
      t.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open([{ header: it.name }, { label: "Preview", on: () => { closePicker(); openPreview(it); } }, { label: it.kind === "fx" ? `Add to mixer track ${S.selInsert || 1}` : "Add as a new channel", on: () => { it.add(); closePicker(); } }], e.clientX, e.clientY); });
      t.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/musico", JSON.stringify(it.drag)); e.dataTransfer.effectAllowed = "copy"; setTimeout(() => $("#picker")?.classList.add("dragging"), 0); });
      t.addEventListener("dragend", () => closePicker());
      tiles.append(t);
      const g = cv.getContext("2d"); g.scale(2, 2); drawThumb(g, w, hh, it);
    }
    wrap.append(tiles);
    return wrap;
  };
  const gc = [...new Set(gens.map((x) => x.cat))], ec = [...new Set(fxs.map((x) => x.cat))];
  const catBtn = (c) => h("button", { class: PICK.cat === c ? "on" : "", onclick: () => { PICK.cat = c; closePicker(); openLibrary(); } }, c);
  const el = h("div", { id: "picker", role: "dialog", "aria-label": "Plugin picker" }, h("div", { class: "pk-cols" }, col("Generators", gens), col("Effects", fxs)),
    h("div", { class: "pk-cats" }, ...gc.map(catBtn), h("button", { class: "all" + (PICK.cat === "All" ? " on" : ""), onclick: () => { PICK.cat = "All"; closePicker(); openLibrary(); } }, "All"), ...ec.map(catBtn)),
    h("div", { class: "pk-hint" }, "Click to preview · right-click to add · drag onto the channel rack or a mixer slot · Esc or F8 closes"));
  el.addEventListener("pointerdown", (e) => { if (e.target === el || e.target.classList.contains("pk-cols") || e.target.classList.contains("pk-col")) closePicker(); });
  document.body.append(el);
  UI.updateWinButtons();
}
function closePicker() { $("#picker")?.remove(); UI.updateWinButtons(); }

/* tiny faceplates that look like each plugin's own window */
function drawThumb(g, w, hh, it) {
  const c = it.color || "#888", r = 6;
  const bg = g.createLinearGradient(0, 0, 0, hh);
  const skins = { winds: ["#6B4422", "#3A2410"], brass: ["#6E5410", "#2E2206"], strings: ["#6A2A12", "#2E1006"], mallets: ["#5A3A22", "#2A1A0E"], perc: ["#5E4A30", "#2A2014"], tunis: ["#123F6B", "#081C33"], citra: ["#5A3E08", "#251902"], keys: ["#30343D", "#14161B"], pluck: ["#5A3A1E", "#24160A"] };
  const [a, b] = skins[it.skin] || [shade(c, -40), shade(c, -95)];
  bg.addColorStop(0, a); bg.addColorStop(1, b);
  g.fillStyle = bg; g.beginPath(); g.roundRect(0, 0, w, hh, r); g.fill();
  g.strokeStyle = "#ffffff22"; g.lineWidth = 1; g.beginPath(); g.roundRect(0.5, 0.5, w - 1, hh - 1, r); g.stroke();
  g.fillStyle = c; g.fillRect(0, 0, w, 3);
  g.fillStyle = "#ffffffcc"; g.font = "600 8px Inter, sans-serif"; g.fillText(it.name.replace(/^Musi /, "").toUpperCase().slice(0, 18), 6, 13);
  const knob = (x, y, rr, val) => { g.fillStyle = "#15171C"; g.beginPath(); g.arc(x, y, rr, 0, 7); g.fill(); g.strokeStyle = c; g.lineWidth = 1.6; g.beginPath(); g.arc(x, y, rr - 0.5, Math.PI * 0.75, Math.PI * (0.75 + 1.5 * val)); g.stroke(); g.strokeStyle = "#fff"; g.lineWidth = 1; g.beginPath(); const an = Math.PI * (0.75 + 1.5 * val); g.moveTo(x, y); g.lineTo(x + Math.cos(an) * (rr - 1.5), y + Math.sin(an) * (rr - 1.5)); g.stroke(); };
  const seed = [...it.name].reduce((s, ch) => (s * 31 + ch.charCodeAt(0)) % 997, 7);
  const rnd = (i) => ((seed * (i + 3) * 37) % 100) / 100;
  if (it.kind === "inst") {
    const dispW = Math.min(w * 0.45, 70), dy = 18, dh = hh - 42;
    g.fillStyle = "#0B0D11"; g.beginPath(); g.roundRect(6, dy, dispW, dh, 3); g.fill();
    if (it.skin === "citra") { ["#FFB627", "#9BD04A", "#FF7A3D", "#F2D94E"].forEach((cc, i) => { g.fillStyle = cc; g.fillRect(10 + i * (dispW - 8) / 4, dy + dh - 6 - (dh - 12) * (0.4 + 0.15 * i), (dispW - 8) / 4 - 3, (dh - 12) * (0.4 + 0.15 * i)); }); }
    else if (it.skin && VIZ[it.skin]) { g.save(); g.beginPath(); g.roundRect(6, dy, dispW, dh, 3); g.clip(); g.translate(6, dy); try { VIZ[it.skin](g, dispW, dh, null, 0, {}); } catch (e) {} g.restore(); }
    else { g.strokeStyle = c; g.lineWidth = 1.2; g.beginPath(); for (let x = 0; x < dispW; x++) { const y = dy + dh / 2 + Math.sin(x * 0.25 + seed) * dh * 0.3 * Math.sin(x * 0.04 + 1); x ? g.lineTo(6 + x, y) : g.moveTo(6 + x, y); } g.stroke(); }
    const kx0 = 12 + dispW, cols = Math.max(2, Math.floor((w - kx0 - 4) / 13)), rows = 2;
    for (let i = 0; i < cols * rows; i++) knob(kx0 + 6 + (i % cols) * 13, dy + 7 + Math.floor(i / cols) * 15, 5, rnd(i));
    const ky = hh - 20, nk = Math.floor((w - 8) / 6);
    for (let i = 0; i < nk; i++) { g.fillStyle = "#EDEBE4"; g.fillRect(4 + i * 6, ky, 5.2, 16); }
    for (let i = 0; i < nk; i++) if ([0, 1, 3, 4, 5].includes(i % 7) && i < nk - 1) { g.fillStyle = "#15171C"; g.fillRect(4 + i * 6 + 3.8, ky, 3.4, 9.5); }
  } else {
    const dx = 6, dy = 17, dw = w - 12, dh = hh - 23;
    g.fillStyle = "#0B0D11"; g.beginPath(); g.roundRect(dx, dy, dw * 0.62, dh, 3); g.fill();
    g.strokeStyle = c; g.fillStyle = c + "55"; g.lineWidth = 1.3; g.beginPath();
    const W = dw * 0.62, X = (t) => dx + t * W, Y = (v) => dy + dh - 3 - v * (dh - 6);
    const curve = { eq: (t) => 0.5 + 0.25 * Math.sin(t * 6) * Math.exp(-t), filter: (t) => (t < 0.6 ? 0.7 : 0.7 - (t - 0.6) * 1.7), comp: (t) => (t < 0.55 ? t : 0.55 + (t - 0.55) * 0.25), limiter: (t) => Math.min(t, 0.72), dist: (t) => 0.5 + 0.45 * Math.tanh((t - 0.5) * 6),
      reverb: (t) => Math.exp(-t * 3.2) * (0.6 + 0.4 * Math.sin(t * 60)) * 0.9, delay: (t) => { const k = Math.floor(t * 5); return (t * 5 - k < 0.12 ? 0.85 * Math.pow(0.6, k) : 0.02); }, chorus: (t) => 0.5 + 0.3 * Math.sin(t * 14) * Math.sin(t * 3), widener: (t) => 0.5 + 0.4 * Math.sin(t * 9) * t, ducker: (t) => { const f = (t * 4) % 1; return 0.2 + 0.6 * Math.min(1, f * 3); } }[it.type] || ((t) => 0.5 + 0.3 * Math.sin(t * 8 + seed));
    for (let i = 0; i <= 60; i++) { const t = i / 60; const y = Y(Math.max(0, Math.min(1, curve(t)))); i ? g.lineTo(X(t), y) : g.moveTo(X(t), y); }
    g.stroke(); g.lineTo(X(1), dy + dh); g.lineTo(X(0), dy + dh); g.closePath(); g.fill();
    const kx = dx + W + 8, cols = Math.max(1, Math.floor((w - kx - 2) / 14));
    for (let i = 0; i < cols * 2; i++) knob(kx + 6 + (i % cols) * 14, dy + 7 + Math.floor(i / cols) * 17, 5.5, rnd(i));
  }
}

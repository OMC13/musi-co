/* Musi-Co 0.4: saving and closing, recorder and audio check, drum pad, pattern templates, sound preview, FL-style plugin picker (F8). */
"use strict";

/* ================================================================== SAVE, CLOSE, RECOVER */
function choose(title, text, buttons) {
  return new Promise((res) => {
    const done = (v) => { bg.remove(); document.removeEventListener("keydown", key, true); res(v); };
    const key = (e) => { if (e.key === "Escape") { e.stopPropagation(); done(null); } };
    const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, title), text ? (text instanceof Node ? text : h("p", { class: "muted" }, text)) : null,
      h("div", { class: "row end" }, ...buttons.map((b) => h("button", { class: "btn " + (b.cls || ""), onclick: () => done(b.value) }, b.label)))));
    document.body.append(bg);
    document.addEventListener("keydown", key, true);
    setTimeout(() => $(".btn.primary", bg)?.focus(), 30);
  });
}
async function saveProject(silent) {
  await flush();
  const r = await api("POST", "/api/project/save");
  S.unsaved = false; S.songFile = r.file || S.songFile; UI.renderTitle();
  if (!silent) toast(r.file ? `Saved to ${r.file.split(/[\\/]/).pop()}.` : "Saved.");
}
/* .musico song files: one file with the song and every sound it uses, to keep, move or share */
async function saveSongFile() {
  await flush();
  let r;
  try { r = await api("POST", "/api/project/save-as"); } catch (e) { return toast(e.message, true); }
  if (r.cancelled) return;
  S.unsaved = false; S.songFile = r.path; UI.renderTitle();
  toast(`Saved as ${r.name}. Ctrl+S now updates this file too.`);
}
async function openSongFile(path) {
  if (!path) {
    try { path = (await api("POST", "/api/project/pick-file")).path; } catch (e) { return toast(e.message, true); }
    if (!path) return;
  }
  if (!(await confirmUnsaved())) return;
  E.stop(); await flush();
  let r;
  try { r = await api("POST", "/api/project/open-file", { path }); } catch (e) { return toast(e.message, true); }
  WM.close("songs"); WM.closeTransient(); await pull(true); ProjLib.close();
  S.songFile = r.path; UI.renderTitle();
  toast(`Opened ${String(r.path).split(/[\\/]/).pop()}.`);
}
/* the desktop window calls this when a .musico file is opened while Musi-Co is already running */
window.musicoOpenFile = (path) => openSongFile(path);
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
    const viaAsio = !!(E.asio && E.asio.inNode);
    if (this.src && (viaAsio ? this.asioIn : !this.asioIn && this.deviceId === deviceId)) return;
    this.close();
    const ctx = E.ctx; E.resume();
    if (viaAsio) {
      // the interface's inputs come through the ASIO stream itself (the fastest way in)
      this.asioIn = true; this.deviceId = "asio"; this.src = E.asio.inNode;
      this.gain = ctx.createGain(); this.gain.gain.value = cfg.inGain;
      this.an = ctx.createAnalyser(); this.an.fftSize = 2048;
      this.mon = ctx.createGain(); this.mon.gain.value = cfg.monitor ? cfg.monVol : 0;
      this.src.connect(this.gain); this.gain.connect(this.an); this.gain.connect(this.mon); this.mon.connect(E.G.out);
      return;
    }
    this.asioIn = false;
    // ask for the shortest input buffer and the engine's own rate, so the sound isn't converted on the way in
    this.stream = await navigator.mediaDevices.getUserMedia({ audio: { deviceId: deviceId ? { exact: deviceId } : undefined, echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: 2,
      latency: { ideal: 0 }, sampleRate: { ideal: ctx.sampleRate } } });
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
    this.stream = this.src = this.gain = this.mon = this.an = null; this.asioIn = false;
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
  WM.open("recorder", { icon: "mic", title: "Record audio", x: Math.max(30, innerWidth / 2 - 330), y: 40, w: 640, h: 600, color: "#FF3B30", keep: true, render: renderRecorder, onClose: () => { if (!Mic.recording && !AudioCfg.get().monitor && !(window.Looper && Looper.usingMic())) Mic.close(); } });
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
/* keeps a grid of square cells: cell size follows the space, the shape never changes */
function fitSquares(stage, grid, cols, rows, gap) {
  const fit = () => {
    if (!stage.isConnected) { ro.disconnect(); return; }
    const r = stage.getBoundingClientRect(); if (!r.width) return;
    const size = Math.max(36, Math.floor(Math.min((r.width - gap * (cols - 1) - 4) / cols, (r.height - gap * (rows - 1) - 4) / rows)));
    grid.style.setProperty("--pad", size + "px"); grid.style.setProperty("--gap", gap + "px");
  };
  const ro = new ResizeObserver(fit); ro.observe(stage);
  requestAnimationFrame(fit);
}
function openDrumPad() { WM.open("drumpad", { icon: "drumpad", title: "Drum pad", keep: true, x: 240, y: 40, w: 760, h: 560, color: "#FF8A3D", render: renderDrumPad }); }
function hitPad(i, vel) {
  const cfg = padConfig(), p = cfg.pads[i];
  const el = $(`.pad[data-i="${i}"]`);
  if (el) { el.classList.remove("hit"); void el.offsetWidth; el.classList.add("hit"); }
  if (PAD.edit) { PAD.sel = i; WM.render("drumpad"); }
  if (!p || !p.ch || !Song.channel(S.d, p.ch)) return;
  const v = vel ?? p.vel ?? 110;
  const lb = PAD.edit ? null : loopRecPress("drum");
  E.keyOn(p.ch, p.note ?? 60, v);
  setTimeout(() => E.keyOff(p.ch, p.note ?? 60), 250);
  if (lb !== null) padRecord(p, v, lb);
  else if (S.recArmed && E.playing && S.d.mode !== "song") padRecord(p, v);
}
function padRecord(p, v, at) {
  const d = S.d, pat = Song.pattern(d), L = Song.patternBeats(d, pat);
  const pos = at ?? ((E.position() % L) + L) % L, step = Math.round(pos * 4) % Math.round(L * 4);
  const ch = Song.channel(d, p.ch);
  editQuiet((dd) => {
    const pc = Song.pattern(dd), cd = pc.data[p.ch] || (pc.data[p.ch] = { steps: [], notes: [] });
    if (ch.type === "sampler" && !(cd.notes || []).length && (p.note ?? 60) === (ch.root || 60)) { while (cd.steps.length <= step) cd.steps.push(false); cd.steps[step] = true; }
    else (cd.notes = cd.notes || []).push({ id: uid(), p: p.note ?? 60, s: step / 4, d: 0.25, v });
  });
  commit();
}
function padKeyDown(e) {
  if (WM.focused !== "drumpad" || e.ctrlKey || e.metaKey || e.altKey || !e.code || isSystemKey(e)) return false;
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
  if (!body._ro) { body._ro = new ResizeObserver(() => body.classList.toggle("narrow", body.clientWidth < 680)); body._ro.observe(body); }
  const cfg = padConfig(), d = S.d;
  const tools = WM.wins.drumpad.tools; tools.innerHTML = "";
  tools.append(h("button", { class: "tbtn sm" + (PAD.edit ? " on" : ""), "data-tip": "Set up the pads: sound, note, key and color", onclick: () => { PAD.edit = !PAD.edit; WM.render("drumpad"); } }, "⚙ Configure"),
    h("button", { class: "tbtn sm", onclick: (e) => Menu.at(e.currentTarget, [{ header: "Load a kit" }, ...packKitMenu(), "-", { label: "Use the channel rack's drums", on: () => { edit((dd) => { delete dd.drumpad; }); } }, { label: "Clear every pad", on: () => setPads((c) => c.pads.forEach((p) => Object.assign(p, { ch: null, name: "" }))) }]) }, "Kits ▾"),
    ...loopRecButtons("drum"),
    h("span", { class: "muted" }, LR.armed === "drum" ? (LR.running ? "Recording a new pattern…" : "Hit a pad to start recording") : S.recArmed ? "● Recording into the pattern while playing" : ""));
  const grid = h("div", { class: "padgrid" }), stage = h("div", { class: "padstage" }, grid);
  fitSquares(stage, grid, 4, 4, 10);
  cfg.pads.forEach((p, i) => {
    const ch = p.ch && Song.channel(d, p.ch);
    const pad = h("button", { class: "pad" + (PAD.edit && PAD.sel === i ? " sel" : "") + (ch ? "" : " empty"), "data-i": i, style: { "--c": p.color || "#555" }, "aria-label": ch ? p.name || ch.name : `Pad ${i + 1} (empty)` },
      h("span", { class: "pled" }), h("kbd", {}, keyLabel(p.key)),
      h("span", { class: "pname" }, ch ? p.name || ch.name : "Empty"), h("span", { class: "pnote" }, ch && ch.type !== "sampler" ? noteName(p.note ?? 60) : ""));
    pad.addEventListener("pointerdown", (e) => { if (e.button !== 0) return; e.preventDefault(); const r = pad.getBoundingClientRect(); const vel = Math.round(60 + 67 * (1 - (e.clientY - r.top) / r.height)); hitPad(i, PAD.edit ? undefined : vel); });
    pad.addEventListener("contextmenu", (e) => { e.preventDefault(); PAD.sel = i; Menu.open([{ header: `Pad ${i + 1}` }, { label: "Configure this pad", on: () => { PAD.edit = true; PAD.sel = i; WM.render("drumpad"); } },
      { label: "Sound", sub: d.channels.filter((c) => c.type !== "audio").map((c) => ({ label: c.name, color: c.color, checked: c.id === p.ch, on: () => setPads((cc) => Object.assign(cc.pads[i], { ch: c.id, name: c.name, color: c.color, note: c.root || 60 })) })) },
      { label: "Clear", on: () => setPads((cc) => Object.assign(cc.pads[i], { ch: null, name: "" })) }], e.clientX, e.clientY); });
    pad.addEventListener("dragover", (e) => { e.preventDefault(); pad.classList.add("drop"); });
    pad.addEventListener("dragleave", () => pad.classList.remove("drop"));
    pad.addEventListener("drop", (e) => { e.preventDefault(); pad.classList.remove("drop"); const m = dragData(e); if (m?.kind === "sample") padAssignSample(i, m.src, m.src.split("/").pop().replace(/\.\w+$/, "")); else if (m?.kind === "inst") { const id = addChannel({ type: "synth", synth: m.synth, preset: m.preset, name: m.preset }); setPads((c) => Object.assign(c.pads[i], { ch: id, name: m.preset, note: 60 })); } });
    grid.append(pad);
  });
  body.append(stage);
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
  for (const [k, v] of Object.entries(INSTRUMENTS)) if (k !== "real") gens.push({ kind: "inst", synth: k, preset: Object.keys(v.cls.PRESETS)[0], name: v.label, about: v.about, color: v.color, glyph: v.glyph || "note", cat: v.family || "Synths", n: v.cls.DEFS.length, skin: v.skin,
    drag: { kind: "inst", synth: k, preset: Object.keys(v.cls.PRESETS)[0] }, add: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: Object.keys(v.cls.PRESETS)[0], name: k === "sampler" ? "Sampler" : Object.keys(v.cls.PRESETS)[0] }) });
  for (const r of REAL_DATA) gens.push({ kind: "inst", synth: "real", preset: r.label, name: r.label, about: `${r.family} · recorded`, color: REAL_COLORS[r.family] || INSTRUMENTS.real.color, sub: `${r.family} · recorded`, glyph: r.glyph, cat: "Real instruments", n: 9, real: r.id,
    drag: { kind: "inst", synth: "real", preset: r.label }, add: () => addChannel({ type: "synth", synth: "real", preset: r.label, name: r.label }) });
  for (const p of S.plugins.filter((x) => x.is_instrument)) gens.push({ kind: "inst", synth: "vst", name: p.name, about: p.vendor || "VST3 instrument", color: "#7E57C2", glyph: "plug", cat: "VST3", n: 8, drag: { kind: "vst", p }, add: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }) });
  for (const [k, v] of Object.entries(EFFECTS)) { const [cat, g, c] = FX_INFO[k] || ["Effects", "knob", "#8C9BFF"]; fxs.push({ kind: "fx", type: k, name: v.label, about: v.about, color: c, glyph: g, cat, n: (v.cls.DEFS || []).length || 6, drag: { kind: "fx", type: k }, add: () => addFx(S.selInsert || 1, { type: k }), addTo: (i) => addFx(i, { type: k }) }); }
  for (const p of S.plugins.filter((x) => !x.is_instrument)) fxs.push({ kind: "fx", type: "vst", name: p.name, about: p.vendor || "VST3 effect", color: "#5E35B1", glyph: "plug", cat: "VST3", n: 8, drag: { kind: "vstfx", p }, add: () => addFx(S.selInsert || 1, { type: "vst", p }), addTo: (i) => addFx(i, { type: "vst", p }) });
  return { gens, fxs };
}
function openLibrary(cat) {
  if ($("#picker")) { closePicker(); return; }
  if (cat === "effects") PICK.cat = "All";
  const { gens, fxs } = pickerItems();
  const TW = 156, TH = 100;
  const tile = (it) => {
    const cv = h("canvas", { width: TW * 2, height: TH * 2, style: { width: TW + "px", height: TH + "px" } });
    const t = h("button", { class: "pk-tile", draggable: "true", "data-name": it.name.toLowerCase(), "data-cat": it.cat, "aria-label": it.name, title: `${it.name} — ${it.about || ""}` }, cv);
    t.addEventListener("click", () => { closePicker(); openPreview(it); });
    t.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open([{ header: it.name }, { label: "Preview", on: () => { closePicker(); openPreview(it); } }, { label: it.kind === "fx" ? `Add to mixer track ${S.selInsert || 1}` : "Add as a new channel", on: () => { it.add(); closePicker(); } }], e.clientX, e.clientY); });
    t.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/musico", JSON.stringify(it.drag)); e.dataTransfer.effectAllowed = "copy"; setTimeout(() => $("#picker")?.classList.add("dragging"), 0); });
    t.addEventListener("dragend", () => closePicker());
    const g = cv.getContext("2d"); g.scale(2, 2); drawThumb(g, TW, TH, it);
    return t;
  };
  const col = (title, list) => {
    const wrap = h("div", { class: "pk-col" }, h("h2", {}, title, h("small", {}, `${list.length}`)));
    for (const c of [...new Set(list.map((x) => x.cat))]) {
      const items = list.filter((x) => x.cat === c);
      wrap.append(h("section", { class: "pk-sec" + (items.length > 4 ? " big" : ""), "data-cat": c }, h("h3", {}, h("span", {}, c), h("i", {}, String(items.length))), h("div", { class: "pk-tiles" }, ...items.map(tile))));
    }
    return wrap;
  };
  const gc = [...new Set(gens.map((x) => x.cat))], ec = [...new Set(fxs.map((x) => x.cat))];
  const search = h("input", { class: "pk-search", placeholder: "Search instruments and effects…", "aria-label": "Search the plugin library" });
  const apply = () => {
    const q = search.value.trim().toLowerCase();
    for (const t of el.querySelectorAll(".pk-tile")) t.hidden = !!q && !t.dataset.name.includes(q) && !t.dataset.cat.toLowerCase().includes(q);
    for (const sec of el.querySelectorAll(".pk-sec")) sec.hidden = (PICK.cat !== "All" && sec.dataset.cat !== PICK.cat) || ![...sec.querySelectorAll(".pk-tile")].some((t) => !t.hidden);
    for (const b of el.querySelectorAll(".pk-cats button")) b.classList.toggle("on", b.dataset.cat === PICK.cat);
  };
  const catBtn = (c, all) => h("button", { class: all ? "all" : "", "data-cat": c, onclick: () => { PICK.cat = PICK.cat === c ? "All" : c; apply(); } }, c);
  const el = h("div", { id: "picker", role: "dialog", "aria-label": "Plugin library" },
    h("div", { class: "pk-head" }, h("div", { class: "pk-title" }, glyphSvg("grid", "currentColor", 22), h("b", {}, "Plugin library"), h("small", {}, "F8")), search, h("button", { class: "btn sm pk-sl", onclick: () => { closePicker(); openSoundLib(); } }, glyphSvg("violin", "currentColor", 14), " Sound library"), h("span", { class: "spacer" }),
      h("button", { class: "pk-x", "aria-label": "Close the plugin library", "data-tip": "Close|Esc", onclick: closePicker }, "✕")),
    h("div", { class: "pk-cats" }, ...gc.map((c) => catBtn(c)), catBtn("All", true), ...ec.map((c) => catBtn(c))),
    h("div", { class: "pk-cols" }, col("Generators", gens), col("Effects", fxs)),
    h("div", { class: "pk-hint" }, "Click to preview · right-click to add · drag onto the channel rack or a mixer slot · Esc or F8 closes"));
  search.addEventListener("input", apply);
  search.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Escape") closePicker(); });
  document.body.append(el);
  apply();
  setTimeout(() => search.focus(), 30);
  UI.updateWinButtons();
}
function closePicker() { $("#picker")?.remove(); UI.updateWinButtons(); }

/* faceplate thumbnails: one clean card per plugin, its instrument drawn large */
const THUMB_SKIN = { winds: ["#7A4E26", "#2E1C0C"], brass: ["#7C6214", "#2B2006"], strings: ["#7A3216", "#2C0F05"], mallets: ["#6A4426", "#26170B"], perc: ["#6E5634", "#271D10"], tunis: ["#14467A", "#071A30"],
  citra: ["#6E4C0A", "#231802"], keys: ["#3A3F4A", "#121418"], pluck: ["#6A4422", "#231508"], real: ["#5B3B22", "#1C120A"] };
const GLYPH_PATHS = {};
function glyphPath2D(name) { const G = GLYPHS[name] || GLYPHS.note; return GLYPH_PATHS[name] || (GLYPH_PATHS[name] = { p: new Path2D(G.d), eo: !!G.eo, s: !!G.s }); }
function drawThumb(g, w, hh, it) {
  const c = it.color || "#888", r = Math.max(6, w * 0.05), k = w / 156;
  const [a, b] = THUMB_SKIN[it.skin] || [shade(c, -45), shade(c, -100)];
  // body
  const bg = g.createLinearGradient(0, 0, w * 0.4, hh); bg.addColorStop(0, a); bg.addColorStop(1, b);
  g.fillStyle = bg; g.beginPath(); g.roundRect(0, 0, w, hh, r); g.fill();
  g.save(); g.beginPath(); g.roundRect(0, 0, w, hh, r); g.clip();
  // soft light and fine brushed lines
  const lt = g.createRadialGradient(w * 0.2, hh * 0.1, 0, w * 0.2, hh * 0.1, w * 0.9); lt.addColorStop(0, "#ffffff22"); lt.addColorStop(1, "#ffffff00");
  g.fillStyle = lt; g.fillRect(0, 0, w, hh);
  g.globalAlpha = 0.05; g.fillStyle = "#fff"; for (let y = 0; y < hh; y += 3 * k) g.fillRect(0, y, w, 0.6 * k); g.globalAlpha = 1;
  // icon disc
  const R = hh * 0.27, cx = R + 12 * k, cy = hh * 0.42;
  const halo = g.createRadialGradient(cx, cy, R * 0.4, cx, cy, R * 1.8); halo.addColorStop(0, c + "66"); halo.addColorStop(1, c + "00");
  g.fillStyle = halo; g.beginPath(); g.arc(cx, cy, R * 1.8, 0, 7); g.fill();
  const disc = g.createLinearGradient(0, cy - R, 0, cy + R); disc.addColorStop(0, "#2A2D34"); disc.addColorStop(1, "#0D0E11");
  g.fillStyle = disc; g.beginPath(); g.arc(cx, cy, R, 0, 7); g.fill();
  g.strokeStyle = c; g.lineWidth = 1.6 * k; g.beginPath(); g.arc(cx, cy, R - 0.8 * k, 0, 7); g.stroke();
  const gp = glyphPath2D(it.glyph || "note"), sc = (R * 1.25) / 24;
  g.save(); g.translate(cx - 12 * sc, cy - 12 * sc); g.scale(sc, sc);
  if (gp.s) { g.strokeStyle = "#fff"; g.lineWidth = 2.2; g.lineCap = g.lineJoin = "round"; g.stroke(gp.p); } else { g.fillStyle = "#fff"; g.fill(gp.p, gp.eo ? "evenodd" : "nonzero"); }
  g.restore();
  // text
  const tx = cx + R + 10 * k, tw = w - tx - 8 * k;
  g.fillStyle = "#ffffffa8"; g.font = `700 ${7 * k}px Inter, sans-serif`; g.fillText((it.sub || it.cat || "").toUpperCase().slice(0, 24), tx, hh * 0.24, tw);
  g.fillStyle = "#fff"; g.font = `700 ${11.5 * k}px Inter, sans-serif`;
  const words = it.name.replace(/^Musi /, "").split(" "), lines = [""];
  for (const wd of words) { const tryL = (lines[lines.length - 1] + " " + wd).trim(); if (g.measureText(tryL).width > tw && lines[lines.length - 1]) lines.push(wd); else lines[lines.length - 1] = tryL; }
  lines.slice(0, 3).forEach((ln, i) => g.fillText(ln, tx, hh * 0.24 + (14 + i * 13) * k, tw));
  // foot: keys for instruments, a response curve for effects
  const fy = hh - 17 * k;
  g.fillStyle = "#0006"; g.fillRect(0, fy - 3 * k, w, hh);
  if (it.kind === "inst") {
    const n = 21, kw = (w - 12 * k) / n;
    for (let i = 0; i < n; i++) { g.fillStyle = "#ECEAE3"; g.fillRect(6 * k + i * kw, fy, kw - 0.8 * k, 13 * k); }
    for (let i = 0; i < n - 1; i++) if ([0, 1, 3, 4, 5].includes(i % 7)) { g.fillStyle = "#121317"; g.fillRect(6 * k + i * kw + kw * 0.62, fy, kw * 0.62, 8 * k); }
  } else {
    const curve = { eq: (t) => 0.5 + 0.3 * Math.sin(t * 6) * Math.exp(-t), filter: (t) => (t < 0.6 ? 0.75 : 0.75 - (t - 0.6) * 1.8), comp: (t) => (t < 0.55 ? t : 0.55 + (t - 0.55) * 0.25), limiter: (t) => Math.min(t, 0.72), dist: (t) => 0.5 + 0.45 * Math.tanh((t - 0.5) * 6),
      reverb: (t) => Math.exp(-t * 3.2) * 0.9, delay: (t) => { const q = Math.floor(t * 5); return t * 5 - q < 0.14 ? 0.85 * Math.pow(0.6, q) : 0.05; }, chorus: (t) => 0.5 + 0.3 * Math.sin(t * 14) * Math.sin(t * 3), widener: (t) => 0.5 + 0.4 * Math.sin(t * 9) * t, ducker: (t) => { const f = (t * 4) % 1; return 0.2 + 0.6 * Math.min(1, f * 3); } }[it.type] || ((t) => 0.5 + 0.3 * Math.sin(t * 8));
    g.strokeStyle = c; g.lineWidth = 1.5 * k; g.beginPath();
    for (let i = 0; i <= 50; i++) { const t = i / 50, x = 6 * k + t * (w - 12 * k), y = fy + 12 * k - Math.max(0, Math.min(1, curve(t))) * 11 * k; i ? g.lineTo(x, y) : g.moveTo(x, y); }
    g.stroke();
  }
  g.restore();
  g.strokeStyle = "#ffffff26"; g.lineWidth = 1; g.beginPath(); g.roundRect(0.5, 0.5, w - 1, hh - 1, r); g.stroke();
  g.fillStyle = c; g.beginPath(); g.roundRect(r, 0, w - r * 2, 2.5 * k, 2); g.fill();
}

/* ================================================================== LOOP RECORD (piano roll & drum pad) */
/* Arm, then the first key or pad you hit starts a fresh pattern at beat 1; the take ends by itself when the loop
   reaches its end, and stays as its own pattern. */
const LR = { armed: null, bars: +(localStorage.getItem("loopBars") || 2), running: false, t0: 0, last: 0, held: new Map(), pat: null, raf: 0 };
function loopRecArm(target, on) {
  if (LR.running) { loopRecFinish(); return; }
  LR.armed = (on ?? LR.armed !== target) ? target : null;
  if (LR.armed && E.playing) stopPlay();
  WM.render("piano"); WM.render("drumpad"); UI.renderTop();
  if (LR.armed) toast(`Loop record armed (${LR.bars} bar${LR.bars > 1 ? "s" : ""}): ${target === "drum" ? "hit a pad" : "play a note"} to start.`);
}
function loopRecButtons(target) {
  const on = LR.armed === target;
  const bars = h("select", { class: "tsel", "aria-label": "Loop length", "data-hint": "How long the loop take is" }, ...[1, 2, 4, 8].map((b) => h("option", { value: b, selected: b === LR.bars }, `${b} bar${b > 1 ? "s" : ""}`)));
  bars.addEventListener("change", () => { LR.bars = +bars.value; localStorage.setItem("loopBars", LR.bars); });
  return [h("button", { class: "tbtn sm recbtn" + (on ? " on" : "") + (on && LR.running ? " live" : ""), "data-hint": "Loop record: starts on your first note, stops at the end of the loop, and saves a new pattern",
    onclick: () => loopRecArm(target) }, h("i", { class: "recdot" }), on ? (LR.running ? "Recording…" : "Armed") : "Loop rec"), bars];
}
/* called on every key/pad press; returns the beat to stamp the note at, or null when not loop recording */
function loopRecPress(target) {
  if (LR.armed !== target) return null;
  if (!LR.running) loopRecStart();
  return performance.now() - LR.t0 < 120 ? 0 : E.position();
}
function loopRecStart() {
  const d = S.d, n = d.patterns.filter((p) => /^Take \d+/.test(p.name)).length + 1;
  const src = LR.armed === "piano" ? Song.channel(d, S.selCh) : null;
  edit((dd) => {
    const p = { id: uid(), name: `Take ${n}${src ? " · " + src.name : " · Drums"}`, color: src?.color || "#FF8A3D", bars: LR.bars, data: {} };
    dd.patterns.push(p); dd.current_pattern = p.id; dd.mode = "pat";
    LR.pat = p.id;
  });
  LR.running = true; LR.t0 = performance.now(); LR.last = 0;
  E.play(0); UI.renderTop();
  WM.render("piano"); WM.render("drumpad");
  const L = LR.bars * sig(d);
  const watch = () => {
    if (!LR.running) return;
    if (!E.playing) { loopRecFinish(); return; }
    const pos = E.position();
    if (performance.now() - LR.t0 > 300 && (pos + 0.25 < LR.last || pos >= L - 0.01)) { loopRecFinish(); return; }
    LR.last = pos; LR.raf = requestAnimationFrame(watch);
  };
  LR.raf = requestAnimationFrame(watch);
}
function loopRecNote(ch, p, v, beat) { LR.held.set(ch + ":" + p, { ch, p, v, s: beat }); }
function loopRecNoteUp(ch, p) {
  const r = LR.held.get(ch + ":" + p); if (!r) return false;
  LR.held.delete(ch + ":" + p);
  let end = E.position(); if (end < r.s) end = LR.bars * sig(S.d);
  loopRecWrite(r, end);
  return true;
}
function loopRecWrite(r, end) {
  const q = S.snap || 0.25, L = LR.bars * sig(S.d);
  const s = Math.min(L - q, Math.max(0, Math.round(r.s / q) * q)), dur = Math.max(q, Math.min(L - s, Math.round((end - r.s) / q) * q));
  editQuiet((d) => { const pt = d.patterns.find((x) => x.id === LR.pat); if (!pt) return; const c = pt.data[r.ch] || (pt.data[r.ch] = { steps: [], notes: [] }); c.notes = [...(c.notes || []), { id: uid(), p: r.p, s, d: dur, v: r.v }]; });
}
function loopRecFinish() {
  if (!LR.running) return;
  cancelAnimationFrame(LR.raf);
  const L = LR.bars * sig(S.d);
  for (const r of LR.held.values()) loopRecWrite(r, L);
  LR.held.clear(); LR.running = false; LR.armed = null;
  if (E.playing) stopPlay();
  E.pos = 0;
  edit((d) => { const p = d.patterns.find((x) => x.id === LR.pat); if (p) p.bars = LR.bars; });
  const p = S.d.patterns.find((x) => x.id === LR.pat);
  const has = p && Object.values(p.data).some((c) => (c.notes || []).length || (c.steps || []).some(Boolean));
  toast(has ? `Saved as a new pattern: ${p.name}` : "Nothing was recorded.");
  WM.render("piano"); WM.render("drumpad"); UI.renderTop();
}

/* ================================================================== RECORD: what do you want to record? */
const REC_CHOICES = [
  { k: "audio", g: "mic", t: "Audio into the playlist", s: "Your voice or an instrument through the microphone. The take lands on a playlist track at the playhead." },
  { k: "notes", g: "piano", t: "Notes: loop record in the piano roll", s: "Arm, play your first note, and a new pattern records until the loop ends." },
  { k: "drums", g: "drum", t: "Drums: loop record from the drum pad", s: "Hit the pads (or keys 1-4, Q-R, A-F, Z-V); the beat is saved as its own pattern." },
  { k: "pattern", g: "grid", t: "Notes into the current pattern", s: "Overdub while the pattern plays: every note you play is added to it." },
  { k: "voice", g: "mic", t: "Voice Live: beatbox and hum into instruments", s: "As you beatbox, drums play; as you hum, an instrument follows you. Live, with no wait, and it can write what you do into the pattern." },
];
function recordChoice(force) {
  const saved = localStorage.getItem("recChoice");
  if (saved && !force) return doRecord(saved);
  let keep = false;
  const close = () => { bg.remove(); document.removeEventListener("keydown", key, true); };
  const key = (e) => { if (e.key === "Escape") { e.stopPropagation(); close(); } };
  const pick = (k) => { close(); if (keep) localStorage.setItem("recChoice", k); doRecord(k); };
  const bars = h("select", { "aria-label": "Loop length" }, ...[1, 2, 4, 8].map((b) => h("option", { value: b, selected: b === LR.bars }, `${b} bar${b > 1 ? "s" : ""}`)));
  bars.addEventListener("change", () => { LR.bars = +bars.value; localStorage.setItem("loopBars", LR.bars); });
  const chk = h("input", { type: "checkbox" }); chk.addEventListener("change", () => (keep = chk.checked));
  const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg recdlg", role: "dialog", "aria-label": "What do you want to record?" },
    h("div", { class: "recdlg-h" }, h("i", { class: "recdot big" }), h("h3", {}, "What do you want to record?")),
    h("div", { class: "recopts" }, ...REC_CHOICES.map((c, i) => h("button", { class: "recopt", onclick: () => pick(c.k) }, h("span", { class: "ro-ic" }, glyphSvg(c.g, "currentColor", 26)),
      h("span", { class: "col", style: { gap: "3px" } }, h("b", {}, c.t), h("small", {}, c.s)), h("kbd", {}, String(i + 1))))),
    h("div", { class: "row nowrap recdlg-f" }, h("span", { class: "muted" }, "Loop length"), bars, h("span", { class: "spacer" }), h("label", { class: "row nowrap" }, chk, h("span", {}, "Don't ask again (right-click Record to change)")),
      h("button", { class: "btn", onclick: close }, "Cancel"))));
  const numKey = (e) => { const i = +e.key - 1; if (REC_CHOICES[i]) { e.preventDefault(); document.removeEventListener("keydown", numKey, true); pick(REC_CHOICES[i].k); } };
  document.addEventListener("keydown", numKey, true);
  bg.addEventListener("remove", () => document.removeEventListener("keydown", numKey, true));
  document.body.append(bg); document.addEventListener("keydown", key, true);
  const obs = new MutationObserver(() => { if (!bg.isConnected) { document.removeEventListener("keydown", numKey, true); obs.disconnect(); } }); obs.observe(document.body, { childList: true });
}
function doRecord(k) {
  if (k === "audio") { if (!WM.isOpen("recorder")) openRecorder(); toast("Choose the microphone and press Record in the recorder."); }
  else if (k === "notes") { openPiano(); loopRecArm("piano", true); }
  else if (k === "drums") { openDrumPad(); loopRecArm("drum", true); }
  else if (k === "voice") openVoiceLive();
  else { S.recArmed = true; UI.renderTop(); toast("Recording armed: press Play and play notes; they are added to the current pattern."); }
}

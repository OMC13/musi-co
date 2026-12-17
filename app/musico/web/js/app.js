/* Musi-Co app: song state, sync with the engine process, toolbar, shortcuts, typing keyboard, MIDI. */
"use strict";

const S = { d: null, ver: -1, dirty: false, seq: 0, pushing: false, pushAgain: false, selCh: null, selInsert: 1, snap: 0.25,
            typing: true, octave: 4, agents: [], plugins: [], pressed: new Set(), recArmed: false, handled: new Set(), brush: null };

/* ------------------------------------------------------------------ editing & sync */
let pushTimer = null, renderQueued = null;
function edit(fn, opts = {}) { fn(S.d); afterEdit(opts.skip); }
function editQuiet(fn) { fn(S.d); S.dirty = true; S.seq++; E.sync(S.d); schedulePush(); }
function commit() { afterEdit(); }
function afterEdit(skip) { S.dirty = true; S.seq++; E.sync(S.d); schedulePush(); queueRender(skip); }
function queueRender(skip) {
  if (renderQueued !== null) { if (renderQueued !== skip) renderQueued = undefined; return; }
  renderQueued = skip;
  requestAnimationFrame(() => {
    const sk = renderQueued; renderQueued = null;
    for (const id of Object.keys(WM.wins)) if (id !== sk && WM.isOpen(id) && !["settings", "songs", "export", "copilot"].includes(id)) WM.render(id);
    UI.renderTop(); Browser.render();
  });
}
function schedulePush() { clearTimeout(pushTimer); pushTimer = setTimeout(push, 250); }
async function push() {
  if (S.pushing) { S.pushAgain = true; return; }
  const seq = S.seq;
  S.pushing = true;
  try {
    const r = await api("PUT", "/api/project", { data: S.d, base_version: S.ver });
    S.ver = r.version;
    if (S.seq === seq) S.dirty = false;
  } catch (e) {
    if (e.status === 409) { toast("The song was changed by an AI agent; reloaded the latest version."); S.dirty = false; await pull(true); }
    else toast("Could not save: " + e.message, true);
  }
  S.pushing = false;
  if (S.pushAgain || (S.dirty && S.seq !== seq)) { S.pushAgain = false; push(); }
}
async function flush() {
  clearTimeout(pushTimer);
  if (S.dirty) await push();
  while (S.pushing) await new Promise((r) => setTimeout(r, 30));
}
function adopt(project, version) {
  S.d = project; S.ver = version; S.dirty = false;
  if (!S.d.channels.find((c) => c.id === S.selCh)) S.selCh = S.d.channels.find((c) => c.type !== "audio")?.id || null;
  E.sync(S.d);
  WM.renderAll(); UI.renderTop(); Browser.render();
}
async function pull(force) {
  const st = await api("GET", "/api/state");
  if (force || (!S.dirty && st.version !== S.ver)) adopt(st.project, st.version);
  if (force) api("GET", "/api/project/file").then((f) => { S.songFile = f.path; UI.renderTitle(); }).catch(() => {});
  return st;
}
async function poll() {
  try {
    const st = await api("GET", `/api/state?since=${S.ver}`);
    S.agents = st.agents;
    if (S.unsaved !== !!st.dirty) { S.unsaved = !!st.dirty; UI.renderTitle(); }
    if (st.project && !S.dirty && !S.pushing && !S.dragging) adopt(st.project, st.version);
    for (const r of st.renders || []) if (!S.handled.has(r.id)) { S.handled.add(r.id); handleRender(r); }
    UI.renderMcp();
  } catch (e) {}
  setTimeout(poll, 1000);
}
async function handleRender(r) {
  try {
    await api("POST", `/api/render-request/${r.id}/taken`, {});
    await flush();
    if (r.kind === "export") await exportSong({ master: !!r.opts.master, target: r.opts.target_lufs ?? -14, requestId: r.id });
    else if (r.kind === "analyze") { S.mixResult = await analyzeMix(r.id); if (WM.isOpen("copilot")) WM.render("copilot"); }
  } catch (e) { api("POST", `/api/render-request/${r.id}/taken`, { error: e.message }); }
}

/* ------------------------------------------------------------------ transport */
function togglePlay() { if (E.playing) stopPlay(); else startPlay(); }
async function startPlay() {
  E.play();
  UI.renderTop();
  if (S.recArmed) {
    const armed = S.d.mixer.findIndex((m) => m.armed);
    if (armed > 0) {
      await flush();
      if (AudioCfg.get().recEngine === "driver") {
        try { await api("POST", "/api/record/start", { start_beat: E.position(), insert: armed }); S.micRec = "driver"; UI.renderTop(); }
        catch (e) { toast(e.message, true); }
      } else {
        try { await Take.start(armed); } catch (e) { toast("The microphone could not be opened: " + e.message, true); }
      }
    }
  }
}
async function stopPlay() {
  E.stop(true);
  if (LR.running) { loopRecFinish(); return; }
  if (Take.state) { try { await Take.stop(); } catch (e) { toast(e.message, true); } }
  else if (S.micRec) {
    S.micRec = false;
    try { const r = await api("POST", "/api/record/stop"); if (r.channel) { toast("Recording added to the playlist."); await pull(true); } } catch (e) { toast(e.message, true); }
  }
  UI.renderTop();
  drawPlaylist(); drawPiano();
}
function toggleMode() {
  const toSong = S.d.mode !== "song", was = E.playing;
  if (!toSong) S.songPos = E.position();
  edit((d) => (d.mode = toSong ? "song" : "pat"));
  E.pos = toSong ? S.songPos || 0 : 0;
  if (was) E.play(E.pos);
  drawPlaylist();
}

/* ------------------------------------------------------------------ toolbar */
const UI = {
  renderTitle() { const el = $("#songName"); if (el && S.d) { el.textContent = S.d.name + (S.unsaved ? " •" : ""); el.title = (S.unsaved ? "Not saved yet (Ctrl+S)" : "Saved") + (S.songFile ? `\nFile: ${S.songFile}` : ""); } },
  hint(t) { const el = $("#hint"); if (el) el.textContent = t || ""; },
  status(t) { const el = $("#status"); if (el) { el.textContent = t || ""; el.classList.toggle("busy", !!t); } },
  renderMcp() { const n = S.agents.length; $("#mcpPill").classList.toggle("live", n > 0); $("#mcpText").textContent = n ? `MCP · ${n}` : "MCP"; },
  updateWinButtons() { for (const b of $$("[data-win]")) b.classList.toggle("on", b.dataset.win === "browser" ? !$("#browser").hidden : b.dataset.win === "library" ? !!$("#picker") : WM.isOpen(b.dataset.win)); $("#btnSettings")?.classList.toggle("on", WM.isOpen("settings")); },
  renderTop() {
    const d = S.d; if (!d) return;
    $("#btnPat").classList.toggle("on", d.mode !== "song"); $("#btnSong").classList.toggle("on", d.mode === "song");
    $("#btnPlay").classList.toggle("on", E.playing);
    $("#btnRec").classList.toggle("on", S.recArmed || !!LR.armed); $("#btnRec").classList.toggle("live", !!S.micRec);
    $("#btnMetro").classList.toggle("on", E.metronome);
    $("#btnTyping").classList.toggle("on", S.typing);
    $("#octave").textContent = "C" + (S.octave + 1);
    if (document.activeElement !== $("#tempo")) $("#tempo").textContent = Number(d.bpm).toFixed(3);
    $("#patName span").textContent = Song.pattern(d).name;
    $("#patName").style.setProperty("--c", Song.pattern(d).color);
    const ch = Song.channel(d, S.selCh);
    $("#selCh").textContent = ch ? ch.name : "—";
    UI.renderTitle();
    if (UI.masterKnob) UI.masterKnob.setValue(d.mixer[0].vol_db || 0);
    this.updateWinButtons();
  },
};

function buildToolbar() {
  const tb = $("#mainbar");
  const menus = {
    FILE: () => [{ label: "Project library", on: () => ProjLib.open() }, { label: "New song…", key: "Ctrl+N", on: () => ProjLib.open({ create: true }) }, { label: "Open song…", key: "Ctrl+O", on: openSongs }, { label: "Open song file (.musico)…", key: "Ctrl+Shift+O", on: () => openSongFile() }, { label: "Save", key: "Ctrl+S", on: save }, { label: "Save as .musico file…", key: "Ctrl+Shift+S", on: saveSongFile }, { label: "Auto-save", sub: [[0, "Off"], [1, "Every minute"], [2, "Every 2 minutes"], [5, "Every 5 minutes"], [10, "Every 10 minutes"]].map(([m, l]) => ({ label: l, checked: (S.autosave || 0) === m, on: () => setAutosave(m) })) },
      { label: "Rename song…", on: async () => { const n = await ask("Song name", S.d.name); if (n) edit((d) => (d.name = n)); } }, "-",
      { label: "Import audio file…", on: async () => { const fs = await pickFile("audio/*", true); for (const f of fs) { const fd = new FormData(); fd.append("file", f); const r = await api("POST", "/api/media/upload", null, fd); await addAudioClip(r.src, r.name, 0, firstFreeTrack()); } openPlaylist(); } },
      { label: "Export WAV…", key: "Ctrl+R", on: openExport }, { label: "Master and export", key: "Ctrl+Shift+R", on: () => exportSong({ master: true }) }, "-",
      { label: "Open song folder", on: () => api("POST", "/api/open-folder", { path: "" }) }],
    EDIT: () => [{ label: "Undo", key: "Ctrl+Z", on: undo }, { label: "Redo", key: "Ctrl+Y", on: redo }],
    ADD: () => [{ label: "Channel", sub: addChannelMenu() }, { label: "Mixer track", on: () => edit((d) => d.mixer.push(newInsert(d.mixer.length))) }, { label: "Pattern", key: "F4", on: newPattern }],
    PATTERNS: () => [{ label: "New pattern", key: "F4", on: newPattern }, { label: "From a template", sub: templateMenu() }, { label: "Rename…", key: "F2", on: renamePattern }, { label: "Clone", on: () => edit((d) => { const p = JSON.parse(JSON.stringify(Song.pattern(d))); p.id = uid(); p.name += " (2)"; d.patterns.push(p); d.current_pattern = p.id; }) }, "-",
      ...S.d.patterns.map((p) => ({ label: p.name, checked: p.id === S.d.current_pattern, on: () => selectPattern(p.id) }))],
    VIEW: () => [{ label: "Playlist", key: "F5", on: openPlaylist }, { label: "Channel rack", key: "F6", on: openRack }, { label: "Piano roll", key: "F7", on: openPiano }, { label: "Drum pad", key: "F3", on: openDrumPad }, { label: "Voice Live", key: "Shift+F3", on: () => WM.toggle("voicelive", () => openVoiceLive()) }, { label: "Looper", key: "Shift+F2", on: () => WM.toggle("looper", openLooper) }, { label: "Mixer", key: "F9", on: openMixer },
      { label: "Patterns", key: "Shift+F4", on: openPatterns }, { label: "Browser", key: "Alt+F8", on: toggleBrowser }, { label: "Plugin library", key: "F8", on: () => openLibrary() }, { label: "AI Co-pilot", key: "F11", on: () => openCopilot() },
      "-", { label: "Theme", sub: Object.entries(THEMES).map(([k, t]) => ({ label: t.label, checked: Theme.name === k, on: () => Theme.set(k) })) }, { label: "Window edge snapping", checked: WM.snapOn !== false, on: () => { WM.snapOn = WM.snapOn === false; try { localStorage.setItem("wm:snap", WM.snapOn ? "1" : "0"); } catch (e) {} } },
      { label: "Reset window layout", on: resetLayout }],
    OPTIONS: () => [{ label: "Settings…", key: "F10", on: () => openSettings("general") }, { label: "Audio settings", on: () => openSettings("audio") }, { label: "MIDI & keyboard", on: () => openSettings("midi") }, { label: "Appearance & themes", on: () => openSettings("appearance") },
      { label: "Plugins (VST3)", on: () => openSettings("plugins") }, { label: "Components…", on: openComponents }, { label: "MCP for AI agents", on: openMcp }, "-",
      { label: "Metronome", checked: E.metronome, on: () => { E.metronome = !E.metronome; UI.renderTop(); } }, { label: "Typing keyboard to piano", key: "Ctrl+T", checked: S.typing, on: toggleTyping }],
    TOOLS: () => [{ label: "Plugin library", key: "F8", on: () => openLibrary() }, { label: "Sound library (real instruments, Freesound)", on: () => openSoundLib() }, { label: "Record audio…", on: openRecorder }, { label: "Voice Live (beatbox and hum into instruments)", key: "Shift+F3", on: () => openVoiceLive() }, { label: "Looper (five-track loop station)", key: "Shift+F2", on: openLooper }, { label: "Drum pad", key: "F3", on: openDrumPad }, { label: "Pattern templates", on: openTemplates }, { label: "Generate music (AI)", on: () => openCopilot("gen") }, { label: "Mix assistant", on: () => openCopilot("mix") }, { label: "Master", on: () => openCopilot("master") }, "-",
      { label: "Get free plugins", on: () => openSettings("plugins") }, { label: "Model hub", on: () => openSettings("models") }, { label: "Icon library", on: () => openIconLibrary() }, { label: "MCP for AI agents", on: openMcp }],
    HELP: () => [{ label: "Keyboard shortcuts", key: "F1", on: openHelp }, { label: "Check for updates", on: () => checkUpdates(false) }, { label: "Musi-Co on GitHub", on: () => api("POST", "/api/open-url", { url: "https://github.com/OMC13/musi-co" }) },
      { label: "Report a problem", on: () => api("POST", "/api/open-url", { url: "https://github.com/OMC13/musi-co/issues" }) }, "-", { label: "Support Musi-Co ♥", on: openSupport }, { label: "About Musi-Co", on: () => openSettings("about") }],
  };
  const mb = $("#menus");
  for (const [k, fn] of Object.entries(menus)) mb.append(h("button", { class: "menubtn", onclick: (e) => Menu.at(e.currentTarget, fn()) }, k));
  $("#btnPat").addEventListener("click", () => S.d.mode === "song" && toggleMode());
  $("#btnSong").addEventListener("click", () => S.d.mode !== "song" && toggleMode());
  $("#btnPlay").addEventListener("click", togglePlay);
  $("#btnStop").addEventListener("click", () => { if (!E.playing) { E.pos = 0; } stopPlay(); });
  $("#btnRec").addEventListener("click", () => {
    if (S.recArmed || LR.armed) { S.recArmed = false; if (LR.running) loopRecFinish(); else if (LR.armed) loopRecArm(LR.armed, false); UI.renderTop(); return; }
    recordChoice();
  });
  $("#btnMetro").addEventListener("click", () => { E.metronome = !E.metronome; UI.renderTop(); });
  $("#btnTyping").addEventListener("click", toggleTyping);
  $("#octDown").addEventListener("click", () => { S.octave = Math.max(0, S.octave - 1); UI.renderTop(); });
  $("#octUp").addEventListener("click", () => { S.octave = Math.min(8, S.octave + 1); UI.renderTop(); });
  const tempo = $("#tempo");
  tempo.addEventListener("pointerdown", (e) => {
    e.preventDefault(); tempo.setPointerCapture(e.pointerId);
    const b0 = Number(S.d.bpm), y0 = e.clientY;
    const mv = (ev) => { const v = clamp(Math.round((b0 + (y0 - ev.clientY) / (ev.shiftKey ? 20 : 2)) * (ev.shiftKey ? 100 : 1)) / (ev.shiftKey ? 100 : 1), 20, 999); editQuiet((d) => (d.bpm = v)); tempo.textContent = v.toFixed(3); };
    const up = () => { tempo.removeEventListener("pointermove", mv); tempo.removeEventListener("pointerup", up); commit(); };
    tempo.addEventListener("pointermove", mv); tempo.addEventListener("pointerup", up);
  });
  tempo.addEventListener("dblclick", async () => { const v = parseFloat(await ask("Tempo (BPM)", String(S.d.bpm))); if (v >= 20 && v <= 999) edit((d) => (d.bpm = v)); });
  tempo.addEventListener("wheel", (e) => { e.preventDefault(); editQuiet((d) => (d.bpm = clamp(Number(d.bpm) - Math.sign(e.deltaY), 20, 999))); tempo.textContent = Number(S.d.bpm).toFixed(3); clearTimeout(tempo._t); tempo._t = setTimeout(commit, 300); }, { passive: false });
  $("#patPrev").addEventListener("click", () => stepPattern(-1));
  $("#patNext").addEventListener("click", () => stepPattern(1));
  $("#patName").addEventListener("click", (e) => patternMenu(e.currentTarget));
  $("#patNew").addEventListener("click", newPattern);
  const snap = $("#snap");
  for (const [v, l] of SNAPS) snap.append(h("option", { value: v, selected: v === S.snap }, l));
  snap.addEventListener("change", () => { S.snap = +snap.value; drawPlaylist(); drawPiano(); });
  UI.masterKnob = knob({ size: 30, small: true, label: "Master volume", min: -40, max: 6, def: 0, value: 0, unit: "dB", onInput: (v) => editQuiet((d) => (d.mixer[0].vol_db = v)), onChange: commit });
  $("#masterKnob").append(UI.masterKnob);
  for (const b of $$("[data-win]")) b.addEventListener("click", () => {
    const k = b.dataset.win;
    if (k === "browser") return toggleBrowser();
    const open = { playlist: openPlaylist, rack: openRack, piano: openPiano, mixer: openMixer, copilot: () => openCopilot(), patterns: openPatterns, library: () => openLibrary(), drumpad: openDrumPad, voicelive: () => openVoiceLive(), looper: openLooper }[k];
    WM.toggle(k, open);
  });
  $("#mcpPill").addEventListener("click", () => WM.toggle("mcp", openMcp));
  $("#btnSettings").addEventListener("click", () => WM.toggle("settings", () => openSettings(S.setPane || "general")));
  $("#btnSupport").addEventListener("click", () => WM.toggle("support", openSupport));
  $("#btnRecorder").addEventListener("click", () => WM.toggle("recorder", openRecorder));
  $("#btnRec").addEventListener("contextmenu", (e) => { e.preventDefault(); recordChoice(true); });
  $("#patName").addEventListener("contextmenu", (e) => { e.preventDefault(); patternMenu(e.currentTarget); });
  $("#browserSearch").addEventListener("input", () => Browser.render());
  document.addEventListener("mouseover", (e) => { const t = e.target.closest("[data-hint]"); if (t && t.dataset.hint) UI.hint(t.dataset.hint); });
}
function firstFreeTrack() { const used = new Set(S.d.playlist.clips.map((c) => c.track)); let i = 0; while (used.has(i)) i++; return i; }
function toggleBrowser() { $("#browser").hidden = !$("#browser").hidden; UI.updateWinButtons(); WM.renderAll(); }
function toggleTyping() { S.typing = !S.typing; UI.renderTop(); toast(S.typing ? "Typing keyboard to piano: ON" : "Typing keyboard to piano: OFF (letters are shortcuts)"); }
function resetLayout() { for (const k of Object.keys(localStorage)) if (k.startsWith("win:")) localStorage.removeItem(k); location.reload(); }
async function save() { await saveProject(); }
async function undo() { await flush(); const r = await api("POST", "/api/undo"); if (r.changed) await pull(true); else toast("Nothing to undo."); }
async function redo() { await flush(); const r = await api("POST", "/api/redo"); if (r.changed) await pull(true); else toast("Nothing to redo."); }

/* ------------------------------------------------------------------ typing keyboard & shortcuts */
const KEYMAP = { KeyZ: 0, KeyS: 1, KeyX: 2, KeyD: 3, KeyC: 4, KeyV: 5, KeyG: 6, KeyB: 7, KeyH: 8, KeyN: 9, KeyJ: 10, KeyM: 11, Comma: 12, Period: 14, Slash: 16,
  KeyQ: 12, Digit2: 13, KeyW: 14, Digit3: 15, KeyE: 16, KeyR: 17, Digit5: 18, KeyT: 19, Digit6: 20, KeyY: 21, Digit7: 22, KeyU: 23, KeyI: 24, Digit9: 25, KeyO: 26, Digit0: 27, KeyP: 28, BracketLeft: 29, Equal: 30, BracketRight: 31 };
const held = new Map();
function noteDown(p, v = 100) {
  if (WM.focused === "preview" && PV.inst) { pvOn(p, v); S.pressed.add(p); markKeys(); return; }
  const ch = S.selCh;
  if (!ch) return toast("Select a channel in the channel rack first.");
  const lb = loopRecPress("piano");
  E.keyOn(ch, p, v);
  S.pressed.add(p); markKeys();
  if (WM.isOpen("piano")) drawPiano();
  if (lb !== null) loopRecNote(ch, p, v, lb);
  else if (S.recArmed && E.playing && S.d.mode !== "song") held.set(p, { ch, start: E.position(), v });
}
function noteUp(p) {
  if (PV.inst && WM.focused === "preview") { pvOff(p); S.pressed.delete(p); markKeys(); return; }
  E.keyOff(S.selCh, p);
  S.pressed.delete(p); markKeys();
  if (WM.isOpen("piano")) drawPiano();
  if (LR.running && loopRecNoteUp(S.selCh, p)) return;
  const r = held.get(p);
  if (r) {
    held.delete(p);
    const q = S.snap || 0.25;
    let end = E.position(); if (end < r.start) end += Song.loopBeats(S.d);
    const n = { id: uid(), p, s: Math.max(0, Math.round(r.start / q) * q), d: Math.max(q, Math.round((end - r.start) / q) * q), v: r.v };
    editQuiet((d) => { const pt = Song.pattern(d); const c = pt.data[r.ch] || (pt.data[r.ch] = { steps: [], notes: [] }); c.notes = [...(c.notes || []), n]; });
    clearTimeout(S.recT); S.recT = setTimeout(commit, 400);
  }
}
/* keys a keyboard sends for its volume wheel and media buttons: never shortcuts, the system handles them */
function isSystemKey(e) { return !e.code || e.code === "Unidentified" || /^(Audio|Media|Launch|Browser)/.test(e.key || "") || /^(Audio|Media|Launch|Browser)/.test(e.code); }
/* windows with keys of their own: while one is in front, letters and digits act only there */
const OWN_KEYS = new Set(["drumpad", "looper", "voicelive"]);
const typed = new Map(); // key code -> the note it started, so a note always stops on key up
function onKeyDown(e) {
  if (isSystemKey(e)) return;
  if (ProjLib.keyDown(e)) return; // the project library keeps the song's shortcuts while it is open
  if (e.key === "Escape" && $("#picker")) { closePicker(); return; }
  if (looperKeyDown(e)) { e.preventDefault(); return; }
  if (!e.target.closest?.("input,textarea,select") && padKeyDown(e)) return;
  const t = e.target;
  if (t.matches && t.matches("input, textarea, select, [contenteditable]")) { if (e.key === "Escape") t.blur(); return; }
  const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  if (ctrl) {
    if (k === "s") { e.preventDefault(); e.shiftKey ? saveSongFile() : save(); }
    else if (k === "z" && !e.shiftKey) { e.preventDefault(); undo(); }
    else if (k === "y" || (k === "z" && e.shiftKey)) { e.preventDefault(); redo(); }
    else if (k === "r") { e.preventDefault(); e.shiftKey ? exportSong({ master: true }) : openExport(); }
    else if (k === "o" && e.shiftKey) { e.preventDefault(); openSongFile(); }
    else if (k === "o" || k === "n") { e.preventDefault(); ProjLib.open({ create: k === "n" }); }
    else if (k === "t") { e.preventDefault(); toggleTyping(); }
    else if (k === "a" && WM.focused === "rack") { e.preventDefault(); S.selChs = new Set(S.d.channels.filter((c) => c.type !== "audio").map((c) => c.id)); WM.render("rack"); }
    else if (k === "b" && WM.focused === "playlist" && PL.sel) { e.preventDefault(); edit((dd) => { const x = dd.playlist.clips.find((y) => y.id === PL.sel); if (x) { const c = { ...x, id: uid(), start: x.start + x.len }; dd.playlist.clips.push(c); PL.sel = c.id; } }); }
    else if (prKey(e)) e.preventDefault();
    return;
  }
  if (e.altKey && e.key === "F8") { e.preventDefault(); toggleBrowser(); return; }
  if (e.shiftKey && e.key === "F2") { e.preventDefault(); WM.toggle("looper", openLooper); return; }
  if (e.shiftKey && e.key === "F3") { e.preventDefault(); WM.toggle("voicelive", () => openVoiceLive()); return; }
  if (e.shiftKey && e.key === "F4") { e.preventDefault(); WM.toggle("patterns", openPatterns); return; }
  if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown") && S.selCh) { e.preventDefault(); moveChannel(S.selCh, e.key === "ArrowUp" ? -1 : 1); return; }
  const fk = { F1: openHelp, F2: renamePattern, F4: newPattern, F5: () => WM.toggle("playlist", openPlaylist), F6: () => WM.toggle("rack", openRack), F7: () => WM.toggle("piano", openPiano), F8: () => openLibrary(), F3: () => WM.toggle("drumpad", openDrumPad), F9: () => WM.toggle("mixer", openMixer), F10: () => WM.toggle("settings", () => openSettings("general")), F11: () => WM.toggle("copilot", () => openCopilot()) }[e.key];
  if (fk) { e.preventDefault(); fk(); return; }
  if (e.code === "Space") { e.preventDefault(); if (!e.repeat) togglePlay(); return; }
  if (e.key === "Escape") { if (Menu.el) Menu.close(); else if (WM.focused === "rack" && S.selChs?.size) { S.selChs.clear(); WM.render("rack"); } else if (WM.focused) WM.close(WM.focused); return; }
  if (WM.focused === "rack" && (e.key === "Delete" || (e.key === "Backspace" && e.ctrlKey))) { e.preventDefault(); deleteChannels(S.selChs?.size ? [...S.selChs] : S.selCh ? [S.selCh] : []); return; }
  if (e.code === "NumpadAdd") { stepPattern(1); return; }
  if (e.code === "NumpadSubtract") { stepPattern(-1); return; }
  if (prKey(e)) { e.preventDefault(); return; }
  if ((e.key === "Delete" || e.key === "Backspace") && WM.focused === "playlist" && PL.sel) { const id = PL.sel; PL.sel = null; edit((d) => (d.playlist.clips = d.playlist.clips.filter((c) => c.id !== id))); return; }
  if (OWN_KEYS.has(WM.focused)) return; // the drum pad, looper or Voice Live is in front: its keys never reach the piano roll or the playlist
  if (e.code === "KeyL" && !e.repeat) { toggleMode(); return; }
  if (S.typing && e.code in KEYMAP) { e.preventDefault(); if (!e.repeat && !typed.has(e.code)) { const p = 12 * S.octave + KEYMAP[e.code]; typed.set(e.code, p); noteDown(p); } return; }
  if (!S.typing) {
    const tl = { KeyP: "draw", KeyD: "del", KeyB: "paint", KeyT: "mute" }[e.code];
    if (tl) { if (WM.focused === "piano") { PR.tool = tl === "paint" ? "draw" : tl === "mute" ? PR.tool : tl; WM.render("piano"); } else if (WM.focused === "playlist") { PL.tool = tl; WM.render("playlist"); } }
  }
}
function onKeyUp(e) {
  if (isSystemKey(e)) return;
  if (typed.has(e.code)) { const p = typed.get(e.code); typed.delete(e.code); noteUp(p); return; }
  if (looperKeyUp(e)) return;
}

/* ------------------------------------------------------------------ MIDI keyboards */
const MIDI = {
  status: "",
  async init() {
    if (!navigator.requestMIDIAccess) { this.status = "This window has no MIDI support."; return; }
    try {
      const acc = await navigator.requestMIDIAccess();
      const bind = () => { const names = []; for (const inp of acc.inputs.values()) { inp.onmidimessage = (m) => this.msg(m.data); names.push(inp.name); } this.status = names.length ? "Connected: " + names.join(", ") : "No MIDI keyboard found."; };
      bind(); acc.onstatechange = bind;
    } catch (e) { this.status = "MIDI access was refused."; }
  },
  msg([st, a, b]) {
    if (Looper.midi([st, a, b])) return; // pads and pedals assigned to the looper drive it instead of playing notes
    const c = st & 0xf0;
    if (c === 0x90 && b > 0) noteDown(a, b);
    else if (c === 0x80 || (c === 0x90 && b === 0)) noteUp(a);
  },
};

/* ------------------------------------------------------------------ frame loop: clock, playheads, meters, scopes */
const mbuf = new Float32Array(1024);
const peakHold = {};
function lvl(an) { an.getFloatTimeDomainData(mbuf); let m = 0; for (let i = 0; i < mbuf.length; i += 2) { const v = Math.abs(mbuf[i]); if (v > m) m = v; } return m; }
function frame() {
  if (S.d) {
    const b = E.position(), sg = sig(S.d);
    const bar = Math.floor(b / sg) + 1, step = Math.floor((b % sg) * 4) + 1, tick = Math.floor(((b * 4) % 1) * 24);
    $("#clock").textContent = `${bar}:${String(step).padStart(2, "0")}:${String(tick).padStart(2, "0")}`;
    if (E.playing) {
      if (WM.isOpen("playlist") && S.d.mode === "song") { S.songPos = b; plFollow(b); drawPlaylist(); }
      if (WM.isOpen("piano") && S.d.mode !== "song") drawPiano();
      if (WM.isOpen("rack") && S.d.mode !== "song") {
        const st = Math.floor(b * 4);
        if (st !== S.lastStep) { S.lastStep = st; for (const x of $$(".step.play")) x.classList.remove("play"); for (const x of $$(`.step[data-i="${st}"]`)) x.classList.add("play"); }
      }
    } else if (S.lastStep !== undefined) { S.lastStep = undefined; for (const x of $$(".step.play")) x.classList.remove("play"); }
    for (const cv of $$("canvas.meter")) {
      const I = E.G.ins[+cv.dataset.ins]; if (!I) continue;
      const v = lvl(I.an), db = v > 0 ? 20 * Math.log10(v) : -90, n = clamp((db + 60) / 66, 0, 1);
      const key = cv.dataset.ins; peakHold[key] = Math.max((peakHold[key] || 0) - 0.006, n);
      const g = cv.getContext("2d"), W = cv.width, H = cv.height;
      g.fillStyle = "#0B0C10"; g.fillRect(0, 0, W, H);
      const grd = g.createLinearGradient(0, H, 0, 0); grd.addColorStop(0, "#2FD3B5"); grd.addColorStop(0.75, "#E8B04B"); grd.addColorStop(1, "#FF5A3C");
      g.fillStyle = grd; g.fillRect(2, H * (1 - n), W - 4, H * n);
      g.fillStyle = "#F3F1EC"; g.fillRect(2, H * (1 - peakHold[key]), W - 4, 2);
    }
    const sc = $("#outScope");
    if (sc && E.G.ins[0]) {
      const g = fitCanvas(sc, sc.clientWidth, sc.clientHeight), W = sc.clientWidth, H = sc.clientHeight;
      E.G.ins[0].an.getFloatTimeDomainData(mbuf);
      g.fillStyle = "#0B0C10"; g.fillRect(0, 0, W, H);
      g.beginPath(); for (let x = 0; x < W; x++) { const v = mbuf[Math.floor((x / W) * 1024)]; const y = H / 2 - v * H * 0.48; x ? g.lineTo(x, y) : g.moveTo(x, y); }
      g.strokeStyle = TH.accent; g.lineWidth = 1.2; g.stroke();
    }
    drawScopes();
  }
  requestAnimationFrame(frame);
}

/* ------------------------------------------------------------------ boot */
async function loadPlugins(watch) {
  const before = new Set((S.plugins || []).map((p) => p.path + "|" + p.name));
  let r = null;
  try { r = await api("GET", "/api/plugins"); S.plugins = r.plugins; S.pluginsFailed = r.failed || []; } catch (e) { S.plugins = S.plugins || []; }
  Browser.render();
  if (WM.isOpen("rack")) WM.render("rack");
  // Musi-Co looks for newly installed plugins when it starts; show them as soon as that check finishes
  if (r && r.scanning) { clearTimeout(S.plugWatch); S.plugWatch = setTimeout(() => loadPlugins(true), 2500); }
  else if (r && watch) {
    const added = S.plugins.filter((p) => !before.has(p.path + "|" + p.name));
    if (added.length && before.size) toast(`New plugin${added.length > 1 ? "s" : ""} found: ${added.map((p) => p.name).join(", ")}`);
  }
}
function sendCatalog() {
  const inst = {}, fx = {};
  for (const [k, v] of Object.entries(INSTRUMENTS)) inst[k] = { label: v.label, about: v.about, presets: Object.keys(v.cls.PRESETS), params: v.cls.DEFS.map((d) => ({ k: d.k, label: d.label, min: d.min, max: d.max, def: d.def, opts: d.opts })) };
  for (const [k, v] of Object.entries(EFFECTS)) fx[k] = { label: v.label, about: v.about, params: v.cls.DEFS.map((d) => ({ k: d.k, label: d.label, min: d.min, max: d.max, def: d.def, opts: d.opts })) };
  api("PUT", "/api/catalog", { instruments: inst, effects: fx, packs: Browser.packs.map((p) => ({ name: p.name, files: p.files })) }).catch(() => {});
}
async function boot() {
  Theme.load();
  Tip.init();
  buildToolbar();
  await E.init();
  const st = await api("GET", "/api/state");
  adopt(st.project, st.version);
  api("GET", "/api/project/file").then((f) => { S.songFile = f.path; UI.renderTitle(); }).catch(() => {});
  try { S.components = await api("GET", "/api/components"); } catch (e) { S.components = { full: true }; }
  await loadPlugins();
  await Browser.load();
  sendCatalog();
  const fresh = !localStorage.getItem("win:playlist");
  openPlaylist();
  openRack();
  if (fresh) { const ws = $("#workspace"); const pw = WM.wins.playlist; pw.x = 0; pw.y = 0; pw.w = ws.clientWidth; pw.h = ws.clientHeight; WM.place(pw); const rk = WM.wins.rack; rk.x = 24; rk.y = 34; WM.place(rk); WM.focus("rack"); }
  await ProjLib.boot();
  document.addEventListener("keydown", onKeyDown);
  document.addEventListener("keyup", onKeyUp);
  window.addEventListener("wheel", onNavWheel, { capture: true, passive: false });
  window.addEventListener("pointerdown", onNavPan, true);
  window.addEventListener("keyup", onNavAltUp, true);
  window.addEventListener("mousedown", (e) => { if (e.button === 1 && e.target.closest?.(".win")) e.preventDefault(); }, true); // no autoscroll circle
  window.addEventListener("blur", () => { typed.clear(); for (const p of [...S.pressed]) noteUp(p); });
  window.addEventListener("resize", () => { drawPlaylist(); drawPiano(); });
  document.addEventListener("pointerdown", () => E.resume(), { once: true });
  MIDI.init();
  try { S.autosave = (await api("GET", "/api/autosave")).minutes; const st0 = await api("GET", "/api/state"); S.unsaved = !!st0.dirty; UI.renderTitle(); await offerRecovery(st0); } catch (e) {}
  if (!S.components.full) openComponents();
  else if (AudioCfg.get().driver === "asio") E.asioStart().catch((er) => toast("ASIO: " + er.message, true));
  requestAnimationFrame(frame);
  try { const last = +localStorage.getItem("update:last") || 0; if (localStorage.getItem("update:auto") !== "0" && Date.now() - last > 20 * 3600e3) { localStorage.setItem("update:last", String(Date.now())); setTimeout(() => checkUpdates(true), 6000); } } catch (e) {}
  setTimeout(poll, 1000);
  UI.hint("Welcome to Musi-Co. Space plays · F5 playlist · F6 channel rack · F7 piano roll · F8 plugin library · F9 mixer · F10 settings.");
}
window.addEventListener("DOMContentLoaded", () => boot().catch((e) => { console.error(e); document.body.append(h("pre", { class: "fatal" }, "Musi-Co failed to start: " + e.message)); }));

async function setAutosave(m) { await api("POST", "/api/autosave", { minutes: m }); S.autosave = m; toast(m ? `Auto-save every ${m} minute${m > 1 ? "s" : ""}.` : "Auto-save is off. Save with Ctrl+S."); if (WM.isOpen("settings")) WM.render("settings"); }

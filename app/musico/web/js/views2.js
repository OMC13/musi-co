/* Musi-Co windows: Co-pilot, export, songs, settings, help. */
"use strict";

/* ================================================================== COMPONENTS (installed from inside the app) */
async function openComponents() {
  WM.open("components", { title: "Musi-Co components", x: Math.max(20, innerWidth / 2 - 300), y: 70, w: 600, h: 430, color: "#2FD3B5", render: async (b) => { b.innerHTML = ""; b.classList.add("col", "pad"); b.append(await componentsPane()); } });
}
async function componentsPane() {
  const c = S.components = await api("GET", "/api/components");
  const wrap = h("div", { class: "col" });
  if (c.full && !c.restart) {
    wrap.append(h("div", { class: "card" }, h("b", { class: "ok" }, "All audio components are installed."), h("p", { class: "muted" }, "Sample packs, VST3 hosting, recording, export, mastering, AI tools and MCP are ready.")));
    return wrap;
  }
  if (c.restart) {
    wrap.append(h("div", { class: "card" }, h("b", { class: "ok" }, "Components installed."), h("p", { class: "muted" }, "Restart Musi-Co to start using them. Your song is saved."),
      h("button", { class: "btn primary", onclick: async () => { await flush(); await api("POST", "/api/app/restart"); document.body.append(h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, "Restarting Musi-Co…")))); } }, "Restart Musi-Co")));
    return wrap;
  }
  const log = h("pre", { class: "log", hidden: true });
  wrap.append(h("div", { class: "card" },
    h("b", {}, "Install the audio components"),
    h("p", { class: "muted" }, "Musi-Co opens without them, and the built-in instruments, effects, channel rack, playlist and piano roll already work. These components add the sample packs, VST3 plugins, microphone recording, WAV export and mastering, the mix assistant, AI music generation, the model hub and MCP for AI agents."),
    h("small", { class: "muted" }, "About 150 MB from the Python package index. Missing now: " + c.missing.join(", ")),
    h("button", { class: "btn primary", onclick: (e) => {
      e.target.disabled = true; e.target.textContent = "Installing…"; log.hidden = false;
      trackJob(api("POST", "/api/components/install"), "Installing audio components", () => { WM.isOpen("components") && WM.render("components"); WM.isOpen("settings") && WM.render("settings"); })
        .then((r) => { if (!r) { e.target.disabled = false; e.target.textContent = "Try again"; } });
    } }, "Install components"), log));
  return wrap;
}
function needsComponents(err) { if (String(err).includes("audio components")) { openComponents(); return true; } return false; }

/* ================================================================== CO-PILOT */
function openCopilot(tab) {
  if (tab) S.cp = tab;
  WM.open("copilot", { title: "AI Co-pilot", keep: true, x: Math.max(40, innerWidth - 640), y: 60, w: 380, h: 560, color: "#FF5A3C", render: renderCopilot });
}
async function renderCopilot(body) {
  body.innerHTML = "";
  body.classList.add("cp");
  S.cp = S.cp || "gen";
  const tabs = h("div", { class: "seg" }, ...[["gen", "Generate"], ["mix", "Mix"], ["master", "Master"]].map(([k, l]) => h("button", { class: S.cp === k ? "on" : "", onclick: () => { S.cp = k; WM.render("copilot"); } }, l)));
  const inner = h("div", { class: "cp-inner" });
  body.append(tabs, inner);
  if (S.cp === "gen") inner.append(await genView());
  else if (S.cp === "mix") inner.append(mixView());
  else inner.append(masterView());
}
async function genView() {
  const wrap = h("div", { class: "col" });
  if (S.components && !S.components.full) { wrap.append(h("div", { class: "card" }, h("b", {}, "AI needs the audio components"), h("button", { class: "btn primary", onclick: openComponents }, "Install components"))); return wrap; }
  let st;
  try { st = await api("GET", "/api/ai/engine"); } catch (e) { st = { installed: false }; }
  if (!st.installed) {
    wrap.append(h("div", { class: "card" }, h("b", {}, "Install the AI music engine"),
      h("p", { class: "muted" }, "Musi-Co uses ACE-Step 1.5 (MIT) to make music on your own GPU. The first install downloads PyTorch and the engine (several GB); models download on first start."),
      h("button", { class: "btn primary", onclick: () => trackJob(api("POST", "/api/ai/engine/install"), "Installing AI engine", () => WM.render("copilot")) }, "Install AI engine")));
    return wrap;
  }
  if (!st.running) {
    wrap.append(h("div", { class: "card" }, h("b", {}, st.starting ? "Starting the engine…" : "AI engine installed"),
      h("p", { class: "muted" }, st.starting ? "The first start downloads the ACE-Step models (a few GB)." : "Start it when you want to generate. It uses GPU memory while running."),
      st.starting ? null : h("button", { class: "btn primary", onclick: async () => { try { await api("POST", "/api/ai/engine/start"); } catch (e) { toast(e.message, true); } WM.render("copilot"); } }, "Start engine"),
      st.log ? h("pre", { class: "log" }, st.log.split("\n").slice(-8).join("\n")) : null));
    if (st.starting) setTimeout(() => WM.isOpen("copilot") && S.cp === "gen" && WM.render("copilot"), 3000);
    return wrap;
  }
  const g = S.gen = S.gen || { prompt: "Dark trap beat, oud melody, heavy 808, room for vocals", inst: true, lyrics: "", dur: 60, key: "", lang: "en" };
  const prompt = h("textarea", { rows: 4, "aria-label": "Describe the music" }, g.prompt);
  const inst = h("input", { type: "checkbox", checked: g.inst });
  const lyr = h("textarea", { rows: 5, placeholder: "[Verse]\n…\n[Chorus]\n…", "aria-label": "Lyrics" }, g.lyrics);
  const lyrBox = h("label", { class: "field", hidden: g.inst }, h("span", {}, "Lyrics"), lyr);
  const lang = h("select", { "aria-label": "Vocal language" }, ...[["en", "English"], ["ar", "Arabic"], ["fr", "French"], ["es", "Spanish"], ["ja", "Japanese"], ["ko", "Korean"], ["zh", "Chinese"]].map(([v, l]) => h("option", { value: v, selected: g.lang === v }, l)));
  inst.addEventListener("change", () => { lyrBox.hidden = inst.checked; });
  const dur = h("input", { type: "number", min: 10, max: 600, value: g.dur, "aria-label": "Length in seconds" });
  const key = h("input", { value: g.key, placeholder: "e.g. A minor", "aria-label": "Key" });
  wrap.append(h("label", { class: "field" }, h("span", {}, "Describe the music"), prompt),
    h("div", { class: "row" }, h("label", { class: "field grow" }, h("span", {}, "Length (s)"), dur), h("label", { class: "field grow" }, h("span", {}, "Key"), key)),
    h("label", { class: "row" }, inst, "Instrumental"), lyrBox, h("label", { class: "field" }, h("span", {}, "Vocal language"), lang),
    h("small", { class: "muted" }, `Tempo follows the song (${S.d.bpm} BPM). The result lands on a new playlist track.`),
    h("button", { class: "btn primary", onclick: async () => {
      Object.assign(g, { prompt: prompt.value, inst: inst.checked, lyrics: lyr.value, dur: +dur.value, key: key.value, lang: lang.value });
      await flush();
      trackJob(api("POST", "/api/ai/generate", { prompt: g.prompt, lyrics: g.lyrics, instrumental: g.inst, duration: g.dur, key: g.key, language: g.lang, start_beat: 0 }), "Generating music", () => pull(true));
    } }, "Generate"),
    h("button", { class: "btn", onclick: async () => { await api("POST", "/api/ai/engine/stop"); WM.render("copilot"); } }, "Stop engine (free GPU memory)"));
  return wrap;
}
function mixView() {
  const wrap = h("div", { class: "col" });
  const r = S.mixResult;
  wrap.append(h("p", { class: "muted" }, "Musi-Co renders every mixer track, measures loudness, dynamics and frequency clashes between your voice and the music, and suggests fixes. Name your vocal mixer track \"Vocal\" so it's recognized."),
    h("button", { class: "btn primary", onclick: async (e) => { e.target.disabled = true; e.target.textContent = "Listening…"; try { S.mixResult = await analyzeMix(); } catch (er) { toast(er.message, true); } WM.render("copilot"); } }, r ? "Analyze again" : "Analyze my mix"));
  if (!r) return wrap;
  wrap.append(h("div", { class: "stat" }, h("div", {}, h("small", {}, "LOUDNESS"), h("b", {}, `${r.stats.mix_lufs ?? "–"} LUFS`)), h("div", {}, h("small", {}, "PEAK"), h("b", {}, `${r.stats.mix_peak_db ?? "–"} dB`))), h("span", { class: "muted" }, r.summary));
  for (const s of r.suggestions) wrap.append(h("div", { class: "sug" }, h("div", {}, h("b", {}, s.title), h("small", {}, s.why)),
    h("button", { class: "btn sm", onclick: () => { applyMixActions(s.actions); r.suggestions = r.suggestions.filter((x) => x !== s); WM.render("copilot"); } }, "Apply")));
  if (r.suggestions.length) wrap.append(h("button", { class: "btn", onclick: () => { applyMixActions(r.suggestions.flatMap((s) => s.actions)); r.suggestions = []; WM.render("copilot"); toast("Applied. Press Play to listen."); } }, "Apply all"));
  return wrap;
}
function applyMixActions(actions) {
  edit((d) => {
    for (const a of actions) {
      const ins = d.mixer[a.insert];
      if (!ins) continue;
      if (a.op === "add_fx") ins.fx.push({ id: uid(), type: a.fx.type, params: { ...fxDefaults(a.fx.type), ...(a.fx.params || {}) }, enabled: true });
      else if (a.op === "insert_gain") ins.vol_db = Math.round(((ins.vol_db || 0) + a.db) * 10) / 10;
    }
  });
}
async function analyzeMix(requestId) {
  await E.ensureRendered();
  const buf = await E.renderOffline({ stems: true });
  const fd = new FormData();
  const meta = {};
  buf.stemInserts.forEach((ins, j) => {
    const m = S.d.mixer[ins];
    meta[ins] = { name: m.name, role: /vocal|vox|voice|rap|sing|rec/i.test(m.name) ? "vocal" : "", fx: m.fx.map((f) => f.type) };
    fd.append("stems", encodeWav([buf.getChannelData(2 * j), buf.getChannelData(2 * j + 1)], SR, 16), `stem_${ins}.wav`);
  });
  fd.append("meta", JSON.stringify(meta));
  if (requestId) fd.append("request_id", requestId);
  return api("POST", "/api/ai/mix/analyze", null, fd);
}
function masterView() {
  const wrap = h("div", { class: "col" });
  const ref = h("input", { type: "file", accept: "audio/*", "aria-label": "Reference song" });
  const target = h("input", { type: "range", min: -20, max: -6, step: 0.5, value: S.masterTarget || -14, "aria-label": "Target loudness" });
  const tl = h("span", {}, `Target loudness · ${target.value} LUFS`);
  target.addEventListener("input", () => (tl.textContent = `Target loudness · ${target.value} LUFS`));
  wrap.append(h("label", { class: "field" }, h("span", {}, "Reference song (optional): your master will match its sound"), ref),
    h("label", { class: "field" }, tl, target), h("small", { class: "muted" }, "-14 LUFS suits YouTube, Spotify and TikTok."),
    h("button", { class: "btn primary", onclick: () => { S.masterTarget = +target.value; exportSong({ master: true, target: +target.value, reference: ref.files[0] }).then((r) => { if (r) { S.masterResult = r; WM.render("copilot"); } }); } }, "Master and export"));
  const r = S.masterResult;
  if (r) wrap.append(resultCard(r));
  return wrap;
}
function resultCard(r) {
  return h("div", { class: "card" }, h("div", { class: "stat" }, h("div", {}, h("small", {}, "BEFORE"), h("b", {}, r.before_lufs)), h("div", {}, h("small", {}, "AFTER"), h("b", { class: "ok" }, r.after_lufs))),
    h("audio", { controls: true, src: `/files/${r.rel}`, style: { width: "100%" } }),
    h("button", { class: "btn", onclick: () => api("POST", "/api/open-folder", { path: r.file.replace(/[\\/][^\\/]+$/, "") }) }, "Open folder"),
    h("small", { class: "muted sel" }, r.file));
}

/* ================================================================== EXPORT */
async function exportSong({ master = false, target = -14, reference = null, requestId = "" } = {}) {
  try {
    UI.status("Rendering the song…");
    await E.ensureRendered();
    const buf = await E.renderOffline();
    const fd = new FormData();
    fd.append("file", encodeWav([buf.getChannelData(0), buf.getChannelData(1)], SR, 32), "mix.wav");
    fd.append("master", master ? "true" : "false");
    fd.append("target_lufs", String(target));
    if (reference) fd.append("reference", reference);
    if (requestId) fd.append("request_id", requestId);
    UI.status("");
    return await trackJob(api("POST", "/api/export/upload", null, fd), master ? "Mastering and exporting" : "Exporting", () => Browser.load());
  } catch (e) { UI.status(""); toast("Export failed: " + e.message, true); return null; }
}
function openExport() {
  const body = (b) => {
    b.innerHTML = "";
    b.classList.add("col", "pad");
    b.append(h("p", { class: "muted" }, S.d.mode === "song" ? "Exports the whole song (SONG mode)." : "You're in PAT mode: this exports the current pattern. Switch to SONG mode (L) to export the arrangement."),
      h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, "WAV mix"), h("small", {}, "24-bit, exactly as you hear it.")), h("button", { class: "btn", onclick: async () => { const r = await exportSong({}); if (r) showResult(r); } }, "Export")),
      h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, "Mastered WAV (-14 LUFS)"), h("small", {}, "Loud and ready for streaming. Use Co-pilot › Master for a reference song.")), h("button", { class: "btn primary", onclick: async () => { const r = await exportSong({ master: true }); if (r) showResult(r); } }, "Master and export")));
  };
  const showResult = (r) => WM.open("export", { title: "Exported", render: (b) => { b.innerHTML = ""; b.append(resultCard(r)); } });
  WM.open("export", { title: "Export", x: 300, y: 120, w: 520, h: 300, render: body });
}

/* ================================================================== SONGS */
async function openSongs() {
  const list = await api("GET", "/api/projects");
  WM.open("songs", { title: "Songs", x: 260, y: 80, w: 620, h: 480, render: (b) => {
    b.innerHTML = ""; b.classList.add("col", "pad");
    const name = h("input", { value: "New song", "aria-label": "Song name" });
    const tempo = h("input", { type: "number", value: 130, min: 20, max: 999, style: { width: "80px" }, "aria-label": "Tempo" });
    b.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, "New song")), name, tempo, h("button", { class: "btn primary", onclick: async () => { E.stop(); await flush(); await api("POST", "/api/project/new", { name: name.value, bpm: +tempo.value }); WM.close("songs"); await pull(true); WM.closeTransient(); } }, "Create")));
    for (const p of list) b.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, p.name), h("small", {}, `${p.bpm} BPM · ${p.channels} channels · ${new Date(p.modified * 1000).toLocaleString()}`)),
      p.id === S.d.id ? h("span", { class: "badge" }, "Open") : h("button", { class: "btn", onclick: async () => { E.stop(); await flush(); await api("POST", "/api/project/open", { id: p.id }); WM.close("songs"); WM.closeTransient(); await pull(true); } }, "Open")));
  } });
}

/* ================================================================== SETTINGS */
const SET_ICONS = {
  general: "M4 6h16M4 12h16M4 18h10", appearance: "M12 3a9 9 0 1 0 0 18c1 0 1.5-.8 1.5-1.6 0-.9-.7-1.4-.7-2.2 0-.9.7-1.6 1.6-1.6H17a4 4 0 0 0 4-4C21 6.5 17 3 12 3zM7.5 11.5h.01M10 7.5h.01M15 7.5h.01",
  audio: "M3 10v4M7 7v10M11 4v16M15 8v8M19 11v2", midi: "M2 6h20v12H2zM6 6v7M10 6v7M14 6v7M18 6v7", plugins: "M8 2v5M16 2v5M6 7h12v4a6 6 0 0 1-12 0zM12 17v5",
  models: "M12 2l2.2 6.3 6.3 2.2-6.3 2.2L12 19l-2.2-6.3L3.5 10.5l6.3-2.2z", components: "M3 7l9-4 9 4v10l-9 4-9-4zM3 7l9 4 9-4M12 11v10", updates: "M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5",
  keys: "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10", about: "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20zM12 16v-4M12 8h.01",
};
async function openSettings(pane = "general") {
  if (pane === "mcp") return openMcp();
  S.setPane = pane;
  WM.open("settings", { title: "Settings", x: 180, y: 40, w: 900, h: 620, color: "#8C9BFF", render: async (b) => {
    b.innerHTML = ""; b.classList.add("settings");
    const groups = [[["general", "General"], ["appearance", "Appearance"], ["audio", "Audio"], ["midi", "MIDI & keyboard"]], [["plugins", "Plugins (VST3)"], ["models", "AI models"], ["components", "Components"]], [["updates", "Updates"], ["keys", "Shortcuts"], ["about", "About"]]];
    const navBtn = ([k, l]) => { const ic = svg("svg", { viewBox: "0 0 24 24" }); ic.append(svg("path", { d: SET_ICONS[k] })); return h("button", { class: S.setPane === k ? "on" : "", onclick: () => { S.setPane = k; WM.render("settings"); } }, ic, l); };
    const nav = h("nav", {}, ...groups.flatMap((g, i) => [i ? h("div", { class: "navsep" }) : null, ...g.map(navBtn)]), h("div", { class: "navsep" }),
      h("button", { onclick: openMcp }, glyphSvg("plug", "currentColor", 16), "MCP for AI agents"), h("button", { onclick: openSupport }, glyphSvg("heart", "#FF4D6D", 16), "Support Musi-Co"));
    const pane = h("div", { class: "pane" }, h("p", { class: "muted" }, "Loading…"));
    b.append(nav, pane);
    const fns = { general: generalPane, appearance: appearancePane, components: componentsPane, plugins: pluginsPane, models: modelsPane, audio: audioPane, midi: midiPane, updates: updatesPane, keys: keysPane, about: aboutPane };
    try { const c = await (fns[S.setPane] || generalPane)(); pane.innerHTML = ""; pane.append(c); }
    catch (e) { pane.innerHTML = ""; pane.append(h("p", { class: "muted" }, e.message)); }
  } });
}
function setRow(title, sub, control) { return h("div", { class: "setrow" }, h("span", {}, h("b", {}, title), sub ? h("small", {}, sub) : null), control); }
function toggleCtl(on, fn) { const c = h("input", { type: "checkbox", checked: on }); c.addEventListener("change", () => fn(c.checked)); return h("label", { class: "row" }, c, on ? "On" : "Off"); }
function pref(k, def) { try { const v = localStorage.getItem("pref:" + k); return v === null ? def : JSON.parse(v); } catch (e) { return def; } }
function setPref(k, v) { try { localStorage.setItem("pref:" + k, JSON.stringify(v)); } catch (e) {} }
async function generalPane() {
  const snap = h("select", {}, ...SNAPS.map(([v, l]) => h("option", { value: v, selected: v === S.snap }, l)));
  snap.addEventListener("change", () => { S.snap = +snap.value; $("#snap").value = snap.value; drawPlaylist(); drawPiano(); });
  const oct = h("select", {}, ...Array.from({ length: 9 }, (_, i) => h("option", { value: i, selected: S.octave === i }, "C" + (i + 1))));
  oct.addEventListener("change", () => { S.octave = +oct.value; UI.renderTop(); });
  return h("div", { class: "col" }, h("h3", {}, "General"),
    setRow("Typing keyboard to piano", "Letters play notes. Turn off to use letters as shortcuts (Ctrl+T).", toggleCtl(S.typing, () => toggleTyping())),
    setRow("Keyboard octave", "The octave of the bottom row (Z…M).", oct),
    setRow("Default snap", "Playlist and piano roll grid.", snap),
    setRow("Metronome", "Click on every beat while playing.", toggleCtl(E.metronome, (v) => { E.metronome = v; UI.renderTop(); })),
    setRow("Window edge snapping", "Windows stick to each other and to the edges. Hold Alt while dragging to place freely.", toggleCtl(WM.snapOn !== false, (v) => { WM.snapOn = v; try { localStorage.setItem("wm:snap", v ? "1" : "0"); } catch (e) {} })),
    setRow("Check for updates at start", "Looks for a new release on GitHub once a day.", toggleCtl(localStorage.getItem("update:auto") !== "0", (v) => localStorage.setItem("update:auto", v ? "1" : "0"))),
    setRow("Window layout", "Put every window back where it started.", h("button", { class: "btn", onclick: resetLayout }, "Reset layout")),
    setRow("Song folder", "Your songs, recordings and exports.", h("button", { class: "btn", onclick: () => api("POST", "/api/open-folder", { path: "" }) }, "Open folder")));
}
async function appearancePane() {
  const themes = h("div", { class: "themes" }, ...Object.entries(THEMES).map(([k, t]) => h("button", { class: "theme" + (Theme.name === k ? " on" : ""), onclick: () => { Theme.set(k); WM.render("settings"); } },
    h("div", { class: "tprev", style: { background: t.bg } }, h("div", { class: "tb", style: { background: `linear-gradient(180deg,${t.top1},${t.top2})` } }, h("b", { style: { background: t.accent } }), h("b", { style: { background: t.pulse } }), h("b", { style: { background: t.muted, width: "26px" } })),
      h("div", { class: "tw" }, h("i", { style: { background: `linear-gradient(180deg,${t.panel2},${t.panel})` } }), h("i", { style: { background: `linear-gradient(180deg,${t.step1},${t.step2})` } }), h("i", { style: { background: `linear-gradient(180deg,${t.stepOn1},${t.stepOn2})` } }))),
    h("b", { style: { color: "var(--text)" } }, t.label))));
  const sw = h("div", { class: "swatches" }, ...ACCENTS.map((c) => h("button", { class: "swatch" + (c ? "" : " auto") + (Theme.accent === c ? " on" : ""), style: c ? { background: c } : null, "data-tip": c ? c : "Theme's own accent", onclick: () => { Theme.set(Theme.name, c); WM.render("settings"); } })));
  const custom = h("input", { type: "color", value: Theme.accent || TH.accent, "aria-label": "Custom accent" });
  custom.addEventListener("change", () => { Theme.set(Theme.name, custom.value); WM.render("settings"); });
  return h("div", { class: "col" }, h("h3", {}, "Theme"), themes, h("h3", {}, "Accent color"), h("div", { class: "row" }, sw, custom),
    h("h3", {}, "Browser icons"), h("p", { class: "muted" }, "Every browser folder has its own folder icon, color and symbol. Pick new ones from the icon library."),
    h("div", { class: "row" }, h("button", { class: "btn", onclick: () => openIconLibrary() }, "Open the icon library"), h("button", { class: "btn", onclick: () => { Icons.map = {}; Icons.set("x", null); toast("Icons reset."); } }, "Reset all icons")));
}
async function audioPane() {
  const cfg = AudioCfg.get();
  let d = { available: false, inputs: [], outputs: [], error: "" };
  try { d = await api("GET", "/api/audio/devices"); } catch (e) { d.error = e.message; }
  let outs = [];
  try { outs = (await navigator.mediaDevices.enumerateDevices()).filter((x) => x.kind === "audiooutput"); } catch (e) {}
  const named = outs.some((o) => o.label);
  const wrap = h("div", { class: "col" });
  // ---- output
  const driver = h("select", {}, h("option", { value: "wasapi", selected: cfg.driver !== "asio" }, "Windows audio (WASAPI, shared)"), h("option", { value: "asio", selected: cfg.driver === "asio", disabled: !d.asio }, "ASIO (low latency)" + (d.asio ? "" : " · not available")));
  const outSel = h("select", {}, h("option", { value: "" }, "Windows default"), ...outs.filter((o) => o.deviceId !== "default").map((o) => h("option", { value: o.deviceId, selected: cfg.out === o.deviceId }, o.label || "Output " + o.deviceId.slice(0, 6))));
  outSel.addEventListener("change", async () => { AudioCfg.set({ out: outSel.value }); try { await E.setOutput(outSel.value); toast("Output device changed."); } catch (e) { toast(e.message, true); } });
  const asioOuts = d.outputs.filter((o) => /asio/i.test(o.hostapi));
  const asioSel = h("select", {}, h("option", { value: "" }, asioOuts.length ? "Choose an ASIO driver…" : "No ASIO driver found"), ...asioOuts.map((o) => h("option", { value: o.id, selected: d.asio_output === o.id }, o.name)));
  const blockSel = h("select", {}, ...[64, 128, 256, 512, 1024, 2048].map((n) => h("option", { value: n, selected: (d.asio_block || 256) === n }, `${n} samples (${((n / (E.ctx.sampleRate || 44100)) * 1000).toFixed(1)} ms)`)));
  const asioBox = h("div", { class: "col", hidden: cfg.driver !== "asio" },
    setRow("ASIO driver", "ASIO4ALL, FL Studio ASIO, or your audio interface's own driver.", asioSel),
    setRow("Buffer size", "Smaller is faster but can crackle.", blockSel),
    h("div", { class: "row" }, h("button", { class: "btn primary", onclick: async () => { await api("POST", "/api/audio/asio", { device: asioSel.value === "" ? null : +asioSel.value, block: +blockSel.value }); AudioCfg.set({ driver: "asio" }); try { const i = await E.asioStart(); toast(`ASIO on: ${i.device}, ${i.latency_ms} ms.`); } catch (e) { toast("ASIO: " + e.message, true); } WM.render("settings"); } }, E.asio ? "Restart ASIO" : "Start ASIO"),
      E.asio ? h("span", { class: "ok" }, `Running · ${E.asio.info.device} · ${E.asio.info.latency_ms} ms`) : h("span", { class: "muted" }, "Not running")),
    h("small", { class: "muted" }, "With ASIO, the mix goes from Musi-Co to the driver through the engine. It adds a little delay, so use the smallest buffer that plays cleanly. VST plugin windows and recording use the same audio system."));
  driver.addEventListener("change", () => { AudioCfg.set({ driver: driver.value }); if (driver.value !== "asio") { E.asioStop(); toast("Playing through Windows audio."); } asioBox.hidden = driver.value !== "asio"; wasBox.hidden = driver.value === "asio"; });
  const wasBox = h("div", { class: "col", hidden: cfg.driver === "asio" }, setRow("Output device", named ? "Speakers or headphones for Musi-Co." : "Device names appear after you allow access below.", outSel));
  const rate = h("select", {}, ...[[0, "Automatic (44.1 kHz)"], [44100, "44.1 kHz"], [48000, "48 kHz"], [88200, "88.2 kHz"], [96000, "96 kHz"]].map(([v, l]) => h("option", { value: v, selected: (cfg.rate || 0) === v }, l)));
  const lat = h("select", {}, ...[["interactive", "Lowest (interactive)"], ["balanced", "Balanced"], ["playback", "Safe (playback)"]].map(([v, l]) => h("option", { value: v, selected: cfg.latency === v }, l)));
  rate.addEventListener("change", () => AudioCfg.set({ rate: +rate.value }));
  lat.addEventListener("change", () => AudioCfg.set({ latency: lat.value }));
  wrap.append(h("h3", {}, "Output"), setRow("Driver", "How Musi-Co plays sound.", driver), wasBox, asioBox,
    setRow("Sample rate", "Applies after restarting the audio engine.", rate), setRow("Latency", "Raise it if you hear crackles.", lat),
    h("div", { class: "row" }, h("button", { class: "btn", onclick: async () => { await flush(); location.reload(); } }, "Restart the audio engine"),
      !named ? h("button", { class: "btn", onclick: async () => { try { const s = await navigator.mediaDevices.getUserMedia({ audio: true }); s.getTracks().forEach((t) => t.stop()); WM.render("settings"); } catch (e) { toast("Access was refused: " + e.message, true); } } }, "Show device names") : null,
      h("small", { class: "muted" }, `Now: ${E.ctx.sampleRate} Hz · ${Math.round((E.ctx.baseLatency || 0) * 1000)} ms buffer${E.ctx.outputLatency ? " · " + Math.round(E.ctx.outputLatency * 1000) + " ms output" : ""}`)));
  // ---- input
  wrap.append(h("h3", {}, "Recording input"));
  if (!d.available) wrap.append(h("p", { class: "muted" }, "Recording needs the audio components. " + (d.error || "")));
  else {
    const apis = [...new Set(d.inputs.map((i) => i.hostapi))];
    const apiSel = h("select", {}, h("option", { value: "" }, "All drivers"), ...apis.map((a) => h("option", { value: a }, a)));
    const inSel = h("select", {});
    const fillIn = () => { inSel.innerHTML = ""; inSel.append(h("option", { value: "" }, "Windows default"), ...d.inputs.filter((i) => !apiSel.value || i.hostapi === apiSel.value).map((i) => h("option", { value: i.id, selected: d.selected == i.id }, `${i.name} · ${i.hostapi} · ${i.channels} ch`))); };
    apiSel.addEventListener("change", fillIn); fillIn();
    inSel.addEventListener("change", () => api("POST", "/api/audio/input", { device: inSel.value === "" ? null : +inSel.value }).then(() => toast("Input saved.")));
    const bar = h("i"), meter = h("div", { class: "meterbar grow" }, bar);
    const test = h("button", { class: "btn", onclick: async () => {
      try { await api("POST", "/api/audio/monitor", { device: inSel.value === "" ? null : +inSel.value, seconds: 6 }); } catch (e) { return toast(e.message, true); }
      const t0 = Date.now(); const tick = async () => { if (!meter.isConnected || Date.now() - t0 > 6500) { bar.style.width = "0"; return; } try { const r = await api("GET", "/api/audio/monitor"); bar.style.width = Math.min(100, Math.sqrt(r.level) * 100) + "%"; } catch (e) {} setTimeout(tick, 120); }; tick();
    } }, "Test (6 s)");
    wrap.append(setRow("Driver", "Filter the list by driver type.", apiSel), setRow("Microphone or interface", "Used when a mixer track is armed.", inSel), setRow("Input level", "Speak or play to see the level.", h("div", { class: "row nowrap" }, test, meter)),
      h("small", { class: "muted" }, "To record: Mixer › select a track › Arm, then press Record and Play. Use headphones so the speakers don't leak into the mic."));
  }
  return wrap;
}
async function midiPane() {
  return h("div", { class: "col" }, h("h3", {}, "MIDI keyboards"), h("p", { class: "muted" }, MIDI.status || "Plug in a USB MIDI keyboard; it plays the selected channel."),
    h("button", { class: "btn", onclick: () => { MIDI.init().then(() => WM.render("settings")); } }, "Scan again"),
    h("h3", {}, "Computer keyboard"), h("p", { class: "muted" }, "Ctrl+T turns the typing keyboard on or off. Bottom row Z–M and top row Q–P play two octaves. The − and + buttons in the toolbar change the octave."),
    h("table", { class: "keys" }, ...[["Z S X D C V G B H N J M", "C to B (lower octave)"], ["Q 2 W 3 E R 5 T 6 Y 7 U", "C to B (upper octave)"], ["I 9 O 0 P", "Next notes"]].map(([k, v]) => h("tr", {}, h("td", {}, h("kbd", {}, k)), h("td", {}, v)))));
}
async function updatesPane() {
  const wrap = h("div", { class: "col" }, h("h3", {}, "Updates"), h("p", { class: "muted" }, `You have Musi-Co ${S.components?.version || ""}. New versions come from the Musi-Co releases on GitHub.`));
  const box = h("div", { class: "card" }, h("p", { class: "muted" }, "Checking…"));
  wrap.append(box, setRow("Check at start", "Once a day.", toggleCtl(localStorage.getItem("update:auto") !== "0", (v) => localStorage.setItem("update:auto", v ? "1" : "0"))));
  let r;
  try { r = await api("GET", "/api/update/check"); } catch (e) { r = { error: e.message }; }
  box.innerHTML = "";
  if (r.error) box.append(h("b", {}, "Could not check"), h("small", { class: "muted" }, r.error));
  else if (r.newer) box.append(h("b", { class: "ok" }, `Musi-Co ${r.latest} is available`), h("small", { class: "muted" }, `You have ${r.current}.`), r.notes ? h("pre", { class: "sel", style: { whiteSpace: "pre-wrap", maxHeight: "220px" } }, r.notes) : null,
    h("div", { class: "row" }, h("button", { class: "btn primary", onclick: installUpdate }, "Download and install"), h("button", { class: "btn", onclick: () => api("POST", "/api/open-url", { url: r.url }) }, "Release page")));
  else box.append(h("b", { class: "ok" }, `You have the latest version (${r.current}).`), h("div", { class: "row" }, h("button", { class: "btn", onclick: () => WM.render("settings") }, "Check again"), h("button", { class: "btn", onclick: () => api("POST", "/api/open-url", { url: r.url }) }, "All releases")));
  return wrap;
}
async function pluginsPane() {
  const [pl, lib] = await Promise.all([api("GET", "/api/plugins"), api("GET", "/api/plugins/library")]);
  const wrap = h("div", { class: "col" });
  const rescan = () => trackJob(api("POST", "/api/plugins/scan"), "Scanning plugins", async () => { await loadPlugins(); WM.render("settings"); });
  wrap.append(h("div", { class: "row" }, h("h3", { class: "grow" }, "Free plugin library"), h("button", { class: "btn", onclick: rescan }, "Rescan")),
    h("p", { class: "muted" }, "One click downloads the latest Windows release from the plugin's official page and adds it to Musi-Co. Paid or other free plugins: install them with their own installer, then press Rescan."));
  wrap.append(h("h4", {}, "Open source · one-click install"));
  const fl = lib.filter((x) => x.repo), web = lib.filter((x) => !x.repo);
  for (const it of [...fl, null, ...web]) if (!it) wrap.append(h("h4", {}, "Free · from the official websites"), h("p", { class: "muted" }, "Install these with their own installer, then press Rescan.")); else wrap.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("div", { class: "row" }, h("b", {}, it.name), h("span", { class: "badge" }, it.kind), h("span", { class: "badge" }, it.license)), h("small", {}, it.about)),
    it.installed ? h("span", { class: "ok" }, "Installed") : it.repo ? h("button", { class: "btn primary", onclick: () => trackJob(api("POST", `/api/plugins/library/${it.key}/install`), `Installing ${it.name}`, async (r) => {
      if (r.action === "open_page") { api("POST", "/api/open-url", { url: r.url }); toast(r.message || "Opened the download page.", true); } else if (r.action === "installer_started") toast(r.message); else toast(`${it.name} installed.`);
      await loadPlugins(); WM.render("settings");
    }) }, "Install") : h("button", { class: "btn", onclick: () => api("POST", "/api/open-url", { url: it.page }) }, "Website")));
  wrap.append(h("h3", {}, "Your plugins"), h("div", { class: "row" },
    h("button", { class: "btn", onclick: async () => { const [f] = await pickFile(".zip,.vst3"); if (!f) return; const fd = new FormData(); fd.append("file", f); trackJob(api("POST", "/api/plugins/install-file", null, fd), "Installing plugin", async () => { await loadPlugins(); WM.render("settings"); }); } }, "Install from a .zip"),
    h("button", { class: "btn", onclick: async () => { const r = await api("POST", "/api/dialog/folder"); const p = r.path || (await ask("Add a plugin folder", "", "Full folder path")); if (p) trackJob(api("POST", "/api/plugins/folders", { folders: [...pl.user_folders, p] }), "Scanning", async () => { await loadPlugins(); WM.render("settings"); }); } }, "Add a plugin folder"),
    h("button", { class: "btn", onclick: () => api("POST", "/api/open-folder", { path: pl.musico_folder }) }, "Open Musi-Co plugins folder")),
    h("small", { class: "muted sel" }, "Scanned: " + pl.folders.join(" · ")));
  if (!pl.plugins.length) wrap.append(h("p", { class: "muted" }, "No VST3 plugins found yet. Install one above, then they appear in the browser under Plugin database."));
  for (const p of pl.plugins) wrap.append(h("div", { class: "item slim" }, h("div", { class: "grow" }, h("b", {}, p.name), h("small", {}, `${p.vendor || ""} ${p.bundled ? "· installed by Musi-Co" : ""}`)), h("span", { class: "badge" }, p.is_instrument ? "Instrument" : "Effect")));
  for (const f of pl.user_folders) wrap.append(h("div", { class: "row" }, h("code", { class: "grow" }, f), h("button", { class: "btn sm", onclick: () => trackJob(api("POST", "/api/plugins/folders", { folders: pl.user_folders.filter((x) => x !== f) }), "Scanning", () => WM.render("settings")) }, "Remove")));
  return wrap;
}
async function modelsPane() {
  const models = await api("GET", "/api/models");
  const wrap = h("div", { class: "col" });
  const q = h("input", { type: "search", class: "grow", placeholder: "Search Hugging Face, or paste a repo id", "aria-label": "Search Hugging Face" });
  const results = h("div", { class: "col" });
  const fmt = (b) => (b > 1e9 ? (b / 1e9).toFixed(1) + " GB" : (b / 1e6).toFixed(0) + " MB");
  const item = (m) => h("div", { class: "item" }, h("div", { class: "grow" }, h("div", { class: "row" }, h("b", {}, m.name), m.role ? h("span", { class: "badge" }, m.role) : null), h("small", {}, `${m.repo}${m.vram ? " · VRAM " + m.vram : ""}${m.license ? " · " + m.license : ""}`), m.note ? h("small", {}, m.note) : null),
    m.installed ? h("div", { class: "row" }, h("span", { class: "ok" }, "Installed · " + fmt(m.size_bytes || 0)), h("button", { class: "btn sm", onclick: async () => { await api("POST", "/api/models/delete", { repo: m.repo }); WM.render("settings"); } }, "Delete"))
      : h("button", { class: "btn primary", onclick: () => trackJob(api("POST", "/api/models/download", { repo: m.repo, allow: m.allow }), `Downloading ${m.name}`, () => WM.render("settings")) }, "Download"));
  const search = async () => {
    results.innerHTML = "";
    if (!q.value.trim()) return;
    if (q.value.includes("/") && !q.value.includes(" ")) results.append(item({ repo: q.value.trim(), name: q.value.trim() }));
    try { for (const m of await api("GET", `/api/models/search?q=${encodeURIComponent(q.value)}`)) results.append(item({ repo: m.repo, name: m.repo, role: m.pipeline || "", note: `${m.downloads ?? 0} downloads` })); } catch (e) { results.append(h("p", { class: "muted" }, "Search failed: " + e.message)); }
  };
  q.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Enter") search(); });
  wrap.append(h("p", { class: "muted" }, "Download open models from Hugging Face; everything runs on this computer. ACE-Step is used by the Co-pilot; other models are stored for upcoming features."),
    h("div", { class: "row" }, q, h("button", { class: "btn", onclick: search }, "Search")), results, h("h3", {}, "Recommended"), ...models.map(item));
  return wrap;
}
async function audioPane() {
  const d = await api("GET", "/api/audio/devices");
  const wrap = h("div", { class: "col" });
  wrap.append(h("h3", {}, "Microphone"));
  if (!d.available) wrap.append(h("p", { class: "muted" }, "Recording is not available: " + d.error));
  else {
    const sel = h("select", { "aria-label": "Microphone" }, h("option", { value: "" }, "System default"), ...d.inputs.map((i) => h("option", { value: i.id, selected: d.selected == i.id }, `${i.name} (${i.hostapi})`)));
    sel.addEventListener("change", () => api("POST", "/api/audio/input", { device: sel.value === "" ? null : +sel.value }).then(() => toast("Microphone saved.")));
    wrap.append(sel, h("small", { class: "muted" }, "To record: Mixer › select a track › Arm, then press Record and Play. Use headphones."));
  }
  wrap.append(h("h3", {}, "MIDI keyboards"), h("p", { class: "muted" }, MIDI.status || "Plug in a USB MIDI keyboard; it plays the selected channel."),
    h("h3", {}, "Computer keyboard"), h("p", { class: "muted" }, "Ctrl+T turns the typing keyboard on or off. Bottom row Z–M and top row Q–P play two octaves. Octave: the − and + buttons in the toolbar."));
  return wrap;
}
async function mcpPaneOld() {
  const cfg = await api("GET", "/api/mcp/config");
  const txt = JSON.stringify(cfg, null, 2);
  return h("div", { class: "col" },
    h("p", {}, "Musi-Co has a built-in MCP server. Claude Desktop, Claude Code, Cursor and other MCP clients can read your song, add channels, write notes and drum patterns, arrange the playlist, add effects, mix, master and generate music while Musi-Co is open."),
    h("h3", {}, "Claude Desktop"), h("p", { class: "muted" }, "Settings › Developer › Edit Config, paste this into claude_desktop_config.json and restart Claude Desktop:"),
    h("pre", { class: "sel" }, txt), h("button", { class: "btn", onclick: () => navigator.clipboard.writeText(txt).then(() => toast("Copied.")) }, "Copy"),
    h("p", { class: "muted" }, S.agents.length ? `Connected now: ${S.agents.join(", ")}` : "No agent connected in the last 2 minutes."));
}
const SHORTCUTS = [
  ["Space", "Play / stop"], ["L", "Switch PAT / SONG mode"], ["Ctrl+T", "Typing keyboard to piano on/off"], ["F4", "New pattern"], ["F2", "Rename pattern"],
  ["F5", "Playlist"], ["F6", "Channel rack"], ["F7", "Piano roll"], ["F8", "Plugin library"], ["F9", "Mixer"], ["Alt+F8", "Browser"], ["Shift+F4", "Patterns"], ["F10", "Settings"], ["F11", "AI Co-pilot"], ["F1", "Shortcuts"],
  ["Channel rack: Del", "Delete the selected channels"], ["Channel rack: Ctrl+A", "Select every channel"], ["Channel rack: drag on empty space", "Select several channels"], ["Alt+↑ / Alt+↓", "Move the selected channel"],
  ["Playlist: Ctrl+B", "Duplicate the selected clip"], ["Right-click", "Options everywhere · right-drag deletes clips and notes"], ["Window title: right-click", "Snap the window to half the screen"], ["Alt+drag a window", "Move it without edge snapping"],
  ["Numpad + / −", "Next / previous pattern"], ["Ctrl+S", "Save"], ["Ctrl+Z / Ctrl+Y", "Undo / redo"], ["Ctrl+R", "Export WAV"], ["Ctrl+Shift+R", "Master and export"], ["Ctrl+O", "Songs"],
  ["Esc", "Close the focused window"], ["P / D / B / T", "Draw / delete / paint / mute tool (typing keyboard off)"],
  ["Piano roll: Ctrl+A, Ctrl+C, Ctrl+V", "Select all, copy, paste"], ["Piano roll: Del, ↑ ↓ (Shift = octave), ← →", "Delete, transpose, move"], ["Piano roll: Ctrl+drag", "Box select"], ["Piano roll / playlist: Shift+drag", "Duplicate"],
  ["Double-click a knob", "Reset"], ["Right-click a knob", "Reset or type a value"], ["Shift+drag a knob", "Fine adjust"],
];
async function keysPane() { return h("div", { class: "col" }, h("table", { class: "keys" }, ...SHORTCUTS.map(([k, v]) => h("tr", {}, h("td", {}, h("kbd", {}, k)), h("td", {}, v))))); }
async function aboutPane() {
  return h("div", { class: "col" }, h("img", { src: "logo.svg", width: 72, height: 72, alt: "" }), h("h3", {}, `Musi-Co ${S.components?.version || ""}`),
    h("p", {}, "Free and open-source music studio. License: GPL-3.0."),
    h("p", { class: "muted" }, "Built-in instruments and effects run on Web Audio. VST3 hosting uses Spotify's pedalboard. AI: ACE-Step 1.5, Matchering, pyloudnorm."),
    h("p", { class: "muted" }, "Musi-Co is an independent project. FL Studio is a trademark of Image-Line; Musi-Co follows a similar workflow but is not affiliated with it."),
    h("p", { class: "muted" }, "Made by Omar Cherif · github.com/OMC13/musi-co"),
    h("div", { class: "row" }, h("button", { class: "btn", onclick: () => api("POST", "/api/open-url", { url: "https://github.com/OMC13/musi-co" }) }, "GitHub"), h("button", { class: "btn primary", onclick: openSupport }, "Support Musi-Co ♥"), h("button", { class: "btn", onclick: () => api("POST", "/api/open-folder", { path: "" }) }, "Open this song's folder")));
}
function openHelp() { S.setPane = "keys"; openSettings("keys"); }

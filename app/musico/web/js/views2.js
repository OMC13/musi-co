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
async function openSettings(pane = "plugins") {
  S.setPane = pane;
  WM.open("settings", { title: "Settings", x: 200, y: 50, w: 860, h: 600, render: async (b) => {
    b.innerHTML = ""; b.classList.add("settings");
    const panes = { components: "Components", plugins: "Plugins (VST3)", models: "AI models", audio: "Audio & MIDI", mcp: "MCP & agents", keys: "Shortcuts", about: "About" };
    const nav = h("nav", {}, ...Object.entries(panes).map(([k, l]) => h("button", { class: S.setPane === k ? "on" : "", onclick: () => { S.setPane = k; WM.render("settings"); } }, l)));
    const pane = h("div", { class: "pane" }, h("p", { class: "muted" }, "Loading…"));
    b.append(nav, pane);
    try { const c = await ({ components: componentsPane, plugins: pluginsPane, models: modelsPane, audio: audioPane, mcp: mcpPane, keys: keysPane, about: aboutPane }[S.setPane])(); pane.innerHTML = ""; pane.append(c); }
    catch (e) { pane.innerHTML = ""; pane.append(h("p", { class: "muted" }, e.message)); }
  } });
}
async function pluginsPane() {
  const [pl, lib] = await Promise.all([api("GET", "/api/plugins"), api("GET", "/api/plugins/library")]);
  const wrap = h("div", { class: "col" });
  const rescan = () => trackJob(api("POST", "/api/plugins/scan"), "Scanning plugins", async () => { await loadPlugins(); WM.render("settings"); });
  wrap.append(h("div", { class: "row" }, h("h3", { class: "grow" }, "Free plugin library"), h("button", { class: "btn", onclick: rescan }, "Rescan")),
    h("p", { class: "muted" }, "One click downloads the latest Windows release from the plugin's official page and adds it to Musi-Co. Paid or other free plugins: install them with their own installer, then press Rescan."));
  for (const it of lib) wrap.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("div", { class: "row" }, h("b", {}, it.name), h("span", { class: "badge" }, it.kind), h("span", { class: "badge" }, it.license)), h("small", {}, it.about)),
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
async function mcpPane() {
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
  ["F5", "Playlist"], ["F6", "Channel rack"], ["F7", "Piano roll"], ["F9", "Mixer"], ["Alt+F8", "Browser"], ["F10", "Settings"], ["F11", "AI Co-pilot"], ["F1", "Shortcuts"],
  ["Numpad + / −", "Next / previous pattern"], ["Ctrl+S", "Save"], ["Ctrl+Z / Ctrl+Y", "Undo / redo"], ["Ctrl+R", "Export WAV"], ["Ctrl+Shift+R", "Master and export"], ["Ctrl+O", "Songs"],
  ["Esc", "Close the focused window"], ["P / D / B / T", "Draw / delete / paint / mute tool (typing keyboard off)"],
  ["Piano roll: Ctrl+A, Ctrl+C, Ctrl+V", "Select all, copy, paste"], ["Piano roll: Del, ↑ ↓ (Shift = octave), ← →", "Delete, transpose, move"], ["Piano roll: Ctrl+drag", "Box select"], ["Piano roll / playlist: Shift+drag", "Duplicate"],
  ["Right-click", "Delete (steps, notes, clips), options (channels, slots)"], ["Double-click a knob", "Reset"], ["Shift+drag a knob", "Fine adjust"],
];
async function keysPane() { return h("div", { class: "col" }, h("table", { class: "keys" }, ...SHORTCUTS.map(([k, v]) => h("tr", {}, h("td", {}, h("kbd", {}, k)), h("td", {}, v))))); }
async function aboutPane() {
  return h("div", { class: "col" }, h("img", { src: "logo.svg", width: 72, height: 72, alt: "" }), h("h3", {}, "Musi-Co 0.2"),
    h("p", {}, "Free and open-source music studio. License: GPL-3.0."),
    h("p", { class: "muted" }, "Built-in instruments and effects run on Web Audio. VST3 hosting uses Spotify's pedalboard. AI: ACE-Step 1.5, Matchering, pyloudnorm."),
    h("p", { class: "muted" }, "Musi-Co is an independent project. FL Studio is a trademark of Image-Line; Musi-Co follows a similar workflow but is not affiliated with it."),
    h("button", { class: "btn", onclick: () => api("POST", "/api/open-folder", { path: "" }) }, "Open this song's folder"));
}
function openHelp() { S.setPane = "keys"; openSettings("keys"); }

/* Musi-Co windows: Co-pilot, export, songs, settings, help. */
"use strict";

/* ================================================================== COMPONENTS (installed from inside the app) */
async function openComponents() {
  WM.open("components", { icon: "box", title: "Musi-Co components", x: Math.max(20, innerWidth / 2 - 300), y: 70, w: 600, h: 430, color: "#2FD3B5", render: async (b) => { b.innerHTML = ""; b.classList.add("col", "pad"); b.append(await componentsPane()); } });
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
  WM.open("copilot", { icon: "copilot", title: "AI Co-pilot", keep: true, x: Math.max(40, innerWidth - 640), y: 60, w: 380, h: 560, color: "#FF5A3C", render: renderCopilot });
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
/* A short check of the computer for the AI engine: GPU seen by PyTorch, VRAM, free memory, disk. */
async function diagCard(st) {
  const card = h("div", { class: "card diag" });
  const gb = (b) => (b / 2 ** 30).toFixed(1) + " GB";
  const fill = (d) => {
    card.innerHTML = "";
    const t = d.torch || {}, nv = (d.nvidia || [])[0];
    const gpu = t.cuda ? `${t.gpu} · ${gb(t.vram_total)} VRAM, ${gb(t.vram_free)} free` : nv ? `${nv.name} (not used by PyTorch)` : "No NVIDIA GPU found";
    const warn = d.warnings || [];
    card.append(h("div", { class: "row" }, h("b", { class: "grow" }, warn.length ? "Check of your computer" : "Your computer is ready"),
      h("button", { class: "btn sm", onclick: () => load(1) }, "Check again")),
      h("small", { class: t.cuda ? "ok" : "bad" }, "GPU: " + gpu + (t.torch ? ` · PyTorch ${t.torch}` : "")),
      h("small", { class: "muted" }, `Memory: ${gb(d.ram_free)} free of ${gb(d.ram_total)}` + (nv ? ` · GPU in use now ${nv.util}%, ${gb(nv.vram_used)} used` : "")),
      ...warn.map((w) => h("small", { class: "bad" }, "• " + w)));
    if (t.error || (t.torch && !t.cuda && nv)) card.append(h("button", { class: "btn", onclick: () => trackJob(api("POST", "/api/ai/engine/repair"), "Repairing AI engine", () => WM.render("copilot"), () => WM.render("copilot")) }, "Repair engine (reinstall PyTorch for NVIDIA)"));
  };
  const load = async (fresh) => {
    card.innerHTML = "";
    card.append(h("small", { class: "muted" }, "Checking your GPU and memory…"));
    try { const d = await api("GET", "/api/ai/engine/diagnose" + (fresh ? "?fresh=1" : "")); S.aiDiag = d; fill(d); }
    catch (e) { card.innerHTML = ""; card.append(h("small", { class: "bad" }, "The check failed: " + e.message)); }
  };
  if (S.aiDiag && !st.starting) fill(S.aiDiag); else if (st.diag) fill(st.diag); else load(0);
  return card;
}
const GB = (b) => (b / 2 ** 30).toFixed(1) + " GB";
function memoryCard() {
  const card = h("div", { class: "card mem" });
  const closeEng = h("input", { type: "checkbox", checked: !!S.memCloseEngine });
  closeEng.addEventListener("change", () => (S.memCloseEngine = closeEng.checked));
  const fill = (m) => {
    card.innerHTML = "";
    const pct = m.ram_total ? Math.round(100 - (m.ram_free / m.ram_total) * 100) : 0;
    card.append(h("div", { class: "row" }, h("b", { class: "grow" }, `Memory ${pct}% used · ${GB(m.ram_free)} free of ${GB(m.ram_total)}`),
      h("button", { class: "btn sm primary", title: "Frees only what Musi-Co holds. Other programs are never closed.", onclick: async (e) => {
        e.target.disabled = true; e.target.textContent = "Freeing…";
        try {
          const r = await api("POST", "/api/ai/memory/free", { close_engine: closeEng.checked });
          const gain = (r.after - r.before) / 2 ** 30;
          toast((gain > 0.05 ? `Freed ${gain.toFixed(1)} GB. ` : "Done. ") + (r.done || []).join(" "));
          fill(r);
          if (closeEng.checked) WM.render("copilot");
        } catch (er) { toast(er.message, true); e.target.disabled = false; e.target.textContent = "Free memory"; }
      } }, "Free memory")),
      h("div", { class: "pbar" }, h("i", { style: { width: pct + "%", background: pct > 90 ? "var(--red,#ff5a5a)" : "" } })),
      h("small", { class: "muted" }, `Musi-Co ${GB(m.musico)}` + (m.engine_running ? ` · AI engine ${GB(m.engine)}` : "")),
      m.engine_running ? h("label", { class: "row" }, closeEng, h("small", {}, "Also close the AI engine and its models (it reloads the next time you generate)")) : null);
    if (m.heavy && m.heavy.length) card.append(h("details", {}, h("summary", {}, h("small", {}, "What uses the most memory (to close yourself if you want)")),
      ...m.heavy.map((p) => h("small", { class: "muted", style: { display: "block" } }, `${p.name} · ${GB(p.bytes)}`))));
  };
  card.append(h("small", { class: "muted" }, "Reading memory…"));
  api("GET", "/api/ai/memory").then(fill).catch(() => card.remove());
  return card;
}
function sourcePicker(providers) {
  const kind = S.genKind = S.genKind || "music";
  const opts = [];
  if (kind === "music") opts.push(["local", "This computer (ACE-Step, free, offline)"]);
  for (const p of providers) if (p.kinds.includes(kind)) opts.push([p.id, `${p.name} online` + ((p.note || {})[kind] ? ` (${p.note[kind]})` : (p.paid_kinds || []).includes(kind) ? " (paid plan)" : p.has_key ? "" : " (needs your free key)")]);
  if (!opts.some(([v]) => v === S.genSrc)) S.genSrc = opts[0][0];
  const sel = h("select", { "aria-label": "Where to generate" }, ...opts.map(([v, l]) => h("option", { value: v, selected: v === S.genSrc }, l)));
  sel.addEventListener("change", () => { S.genSrc = sel.value; WM.render("copilot"); });
  const tab = (k, label) => h("button", { class: "btn sm" + (kind === k ? " primary" : ""), onclick: () => { S.genKind = k; WM.render("copilot"); } }, label);
  return h("div", { class: "col" }, h("div", { class: "row" }, tab("music", "Music"), tab("voice", "Voice")), h("label", { class: "field" }, h("span", {}, "Make it on"), sel));
}
function keyCard(p) {
  const inp = h("input", { type: "password", placeholder: p.has_key ? `Saved (${p.key_hint}). Paste a new one to replace it` : `Paste your ${p.name} API key`, "aria-label": `${p.name} API key` });
  return h("div", { class: "card" }, h("b", {}, p.name), h("small", { class: "muted" }, p.free),
    h("div", { class: "row nowrap" }, inp,
      h("button", { class: "btn sm", onclick: async () => {
        if (!inp.value.trim()) { toast("Paste the key first"); return; }
        try { await api("PUT", `/api/ai/cloud/${p.id}/key`, { key: inp.value }); toast("Key saved on this computer"); WM.render("copilot"); } catch (e) { toast(e.message, true); }
      } }, "Save"),
      p.has_key ? h("button", { class: "btn sm", onclick: async () => { await api("PUT", `/api/ai/cloud/${p.id}/key`, { key: "" }); toast("Key removed"); WM.render("copilot"); } }, "Remove") : null,
      h("button", { class: "btn sm", onclick: () => api("POST", "/api/open-url", { url: p.key_url }) }, p.key_label || "Get a free key")),
    h("small", { class: "muted" }, "The key stays on this computer and is sent only to " + p.name + "."));
}
function cloudView(p, wrap) {
  wrap.append(keyCard(p));
  if (!p.has_key) return wrap;
  if (S.genErr) wrap.append(h("div", { class: "card bad" }, h("div", { class: "row" }, h("b", { class: "grow" }, "The last generation stopped"), h("button", { class: "btn sm", onclick: () => { S.genErr = null; WM.render("copilot"); } }, "×")), h("pre", { class: "log" }, S.genErr)));
  const kind = S.genKind;
  const g = S.gen = S.gen || { prompt: "Dark trap beat, oud melody, heavy 808, room for vocals", inst: true, lyrics: "", dur: 60, key: "", lang: "en" };
  const v = S.voiceGen = S.voiceGen || { text: "", voice: "", style: "" };
  const models = (kind === "music" ? p.music_models : p.voice_models) || [];
  const model = h("select", { "aria-label": "Model" }, ...models.map((m) => h("option", { value: m, selected: (S.cloudModel || {})[p.id + kind] === m }, (p.model_names || {})[m] || m)));
  model.addEventListener("change", () => { S.cloudModel = { ...(S.cloudModel || {}), [p.id + kind]: model.value }; });
  const lang = h("select", { "aria-label": "Language" }, ...[["en", "English"], ["ar", "Arabic"], ["fr", "French"], ["es", "Spanish"], ["ja", "Japanese"], ["ko", "Korean"], ["zh", "Chinese"]].map(([x, l]) => h("option", { value: x, selected: g.lang === x }, l)));
  const send = (body, label) => trackJob(api("POST", "/api/ai/cloud/generate", { provider: p.id, kind, model: model.value, language: lang.value, start_beat: 0, ...body }), label, () => pull(true),
    (err) => { S.genErr = err; WM.isOpen("copilot") && WM.render("copilot"); });
  if (kind === "music") {
    const prompt = h("textarea", { rows: 4, "aria-label": "Describe the music" }, g.prompt);
    const inst = h("input", { type: "checkbox", checked: g.inst });
    const lyr = h("textarea", { rows: 5, placeholder: "[Verse]\n…\n[Chorus]\n…", "aria-label": "Lyrics" }, g.lyrics);
    const lyrBox = h("label", { class: "field", hidden: g.inst }, h("span", {}, "Lyrics"), lyr);
    inst.addEventListener("change", () => { lyrBox.hidden = inst.checked; });
    const dur = h("input", { type: "number", min: 10, max: 300, value: Math.min(300, g.dur), "aria-label": "Length in seconds" });
    const key = h("input", { value: g.key, placeholder: "e.g. A minor", "aria-label": "Key" });
    wrap.append(h("label", { class: "field" }, h("span", {}, "Describe the music"), prompt),
      h("div", { class: "row" }, h("label", { class: "field grow" }, h("span", {}, "Length (s)"), dur), h("label", { class: "field grow" }, h("span", {}, "Key"), key)),
      h("label", { class: "row" }, inst, "Instrumental"), lyrBox,
      h("div", { class: "row" }, h("label", { class: "field grow" }, h("span", {}, "Vocal language"), lang), h("label", { class: "field grow" }, h("span", {}, "Model"), model)),
      h("small", { class: "muted" }, `Tempo follows the song (${S.d.bpm} BPM). Your computer does no work; the result lands on a new playlist track.`),
      h("button", { class: "btn primary", onclick: async () => {
        Object.assign(g, { prompt: prompt.value, inst: inst.checked, lyrics: lyr.value, dur: +dur.value, key: key.value, lang: lang.value });
        await flush(); S.genErr = null;
        send({ prompt: g.prompt, lyrics: g.lyrics, instrumental: g.inst, duration: g.dur, key: g.key }, `Generating on ${p.name}`);
      } }, "Generate"));
  } else {
    const text = h("textarea", { rows: 5, placeholder: "The words to speak", "aria-label": "Words to speak" }, v.text);
    const voices = p.voices || [];
    const voice = h("input", { value: v.voice || voices[0] || "", list: "voices-" + p.id, "aria-label": "Voice" });
    const dl = h("datalist", { id: "voices-" + p.id }, ...voices.map((x) => h("option", { value: x })));
    const style = h("input", { value: v.style, placeholder: "e.g. Say cheerfully, like a radio host", "aria-label": "How to say it" });
    wrap.append(h("label", { class: "field" }, h("span", {}, "Words to speak"), text),
      h("div", { class: "row" }, h("label", { class: "field grow" }, h("span", {}, "Voice"), voice, dl), h("label", { class: "field grow" }, h("span", {}, "Language"), lang)),
      p.id === "gemini" ? h("label", { class: "field" }, h("span", {}, "How to say it (optional)"), style) : null,
      h("label", { class: "field" }, h("span", {}, "Model"), model),
      h("small", { class: "muted" }, "The voice lands on a new playlist track."),
      h("button", { class: "btn primary", onclick: async () => {
        Object.assign(v, { text: text.value, voice: voice.value, style: style.value });
        await flush(); S.genErr = null;
        send({ text: v.text, voice: v.voice, style: v.style }, `Making a voice on ${p.name}`);
      } }, "Make the voice"));
  }
  return wrap;
}
async function genView() {
  const wrap = h("div", { class: "col" });
  if (S.components && !S.components.full) { wrap.append(h("div", { class: "card" }, h("b", {}, "AI needs the audio components"), h("button", { class: "btn primary", onclick: openComponents }, "Install components"))); return wrap; }
  let providers = [];
  try { providers = await api("GET", "/api/ai/cloud"); } catch (e) { /* offline is fine */ }
  wrap.append(memoryCard(), sourcePicker(providers));
  if (S.genSrc !== "local") {
    const p = providers.find((x) => x.id === S.genSrc);
    if (p) return cloudView(p, wrap);
  }
  let st;
  try { st = await api("GET", "/api/ai/engine"); } catch (e) { st = { installed: false }; }
  const again = (ms) => setTimeout(() => WM.isOpen("copilot") && S.cp === "gen" && WM.render("copilot"), ms);
  const logBox = (n = 8) => st.log ? h("pre", { class: "log" }, st.log.split("\n").filter((l) => l.trim()).slice(-n).join("\n")) : null;
  if (st.busy) {
    wrap.append(h("div", { class: "card" }, h("b", {}, { models: "Downloading the AI models…", repair: "Repairing the AI engine…" }[st.busy] || "Installing the AI engine…"),
      h("p", { class: "muted" }, "The progress is in the box at the bottom right. You can keep working meanwhile.")));
    again(4000);
    return wrap;
  }
  if (!st.installed) {
    wrap.append(h("div", { class: "card" }, h("b", {}, "Install the AI music engine"),
      h("p", { class: "muted" }, "Musi-Co uses ACE-Step 1.5 (MIT) to make music on your own NVIDIA GPU. It downloads PyTorch and the engine, then the models (about 15 GB in all, once)."),
      h("button", { class: "btn primary", onclick: () => trackJob(api("POST", "/api/ai/engine/install"), "Installing AI engine", () => WM.render("copilot"), () => WM.render("copilot")) }, "Install AI engine")));
    return wrap;
  }
  wrap.append(await diagCard(st));
  wrap.append(h("div", { class: "row" }, h("small", { class: "muted grow" }, "Where the models are, the space they use, Check and Delete:"), h("button", { class: "btn sm", onclick: () => openSettings("models") }, "Manage models")));
  if (!st.models_ready) {
    wrap.append(h("div", { class: "card" }, h("b", {}, "Download the AI models"),
      h("p", { class: "muted" }, "About 10 GB, once. The bar shows the size, speed and time left. If the connection drops, Musi-Co tries again by itself and goes on where it stopped; Stop is in the box at the bottom right."),
      h("button", { class: "btn primary", onclick: () => { trackJob(api("POST", "/api/ai/engine/models"), "Downloading AI models", () => WM.render("copilot"), () => WM.render("copilot")); again(800); } }, "Download models")));
    return wrap;
  }
  if (!st.running) {
    const title = st.starting ? "Loading the models into memory…" : st.crashed ? `The engine closed (code ${st.exit_code})` : "AI engine installed";
    const note = st.starting ? "This takes one to a few minutes. Generate appears here when the engine is ready."
      : st.crashed ? "Most often memory ran out. Close other big apps, then start it again. The last lines of its log are below."
      : "Start it when you want to generate. It uses GPU and system memory while running.";
    wrap.append(h("div", { class: "card" + (st.crashed ? " bad" : "") }, h("b", {}, title), h("p", { class: "muted" }, note),
      st.starting ? null : h("button", { class: "btn primary", onclick: async () => { try { await api("POST", "/api/ai/engine/start"); } catch (e) { toast(e.message, true); } WM.render("copilot"); } }, st.crashed ? "Start again" : "Start engine"),
      (st.starting || st.crashed) ? logBox() : null));
    if (st.starting) again(3000);
    return wrap;
  }
  if (S.genErr) wrap.append(h("div", { class: "card bad" }, h("div", { class: "row" }, h("b", { class: "grow" }, "The last generation stopped"), h("button", { class: "btn sm", onclick: () => { S.genErr = null; WM.render("copilot"); } }, "×")),
    h("pre", { class: "log" }, S.genErr)));
  wrap.append(planCard(st));
  if (st.generating) wrap.append(h("small", { class: "muted" }, "A generation is running" + (st.waiting ? `, and ${st.waiting} more waiting` : "") + ". A new one waits for it, so they never fight for memory. Its Stop button is in the box at the bottom right."));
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
      S.genErr = null;
      trackJob(api("POST", "/api/ai/generate", { prompt: g.prompt, lyrics: g.lyrics, instrumental: g.inst, duration: g.dur, key: g.key, language: g.lang, start_beat: 0 }), "Generating music", () => pull(true),
        (err) => { S.genErr = err; WM.isOpen("copilot") && WM.render("copilot"); });
    } }, "Generate"),
    h("button", { class: "btn", onclick: async () => { await api("POST", "/api/ai/engine/stop"); WM.render("copilot"); } }, "Stop engine (free GPU memory)"));
  return wrap;
}
function planCard(st) {
  const plan = st.plan || {};
  const sel = h("select", { "aria-label": "Memory use" }, ...[["auto", "Automatic"], ["low", "Low memory (slower, safest)"], ["normal", "Normal (fastest, needs more memory)"]]
    .map(([v, l]) => h("option", { value: v, selected: (plan.mode || S.aiMode || "auto") === v }, l)));
  sel.addEventListener("change", async () => {
    try {
      const r = await api("PUT", "/api/ai/memory-mode", { mode: sel.value }); S.aiMode = sel.value;
      if (r.restart_needed) toast("Applies the next time the engine starts. Press Stop engine, then Start engine.");
    } catch (e) { toast(e.message, true); }
  });
  return h("details", { class: "card" }, h("summary", {}, h("b", {}, "Memory use: " + (plan.label || "Automatic"))),
    ...(plan.notes || []).map((n) => h("small", { class: "muted", style: { display: "block" } }, "• " + n)),
    h("label", { class: "field" }, h("span", {}, "Mode"), sel));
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
  const showResult = (r) => WM.open("export", { icon: "disc", title: "Exported", render: (b) => { b.innerHTML = ""; b.append(resultCard(r)); } });
  WM.open("export", { icon: "disc", title: "Export", x: 300, y: 120, w: 520, h: 300, render: body });
}

/* ================================================================== SONGS */
async function openSongs() {
  const list = await api("GET", "/api/projects");
  WM.open("songs", { icon: "folder", title: "Songs", x: 260, y: 80, w: 620, h: 480, render: (b) => {
    b.innerHTML = ""; b.classList.add("col", "pad");
    const name = h("input", { value: "New song", "aria-label": "Song name" });
    const tempo = h("input", { type: "number", value: 130, min: 20, max: 999, style: { width: "80px" }, "aria-label": "Tempo" });
    b.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, "New song")), name, tempo, h("button", { class: "btn primary", onclick: async () => { if (!(await confirmUnsaved())) return; E.stop(); await flush(); await api("POST", "/api/project/new", { name: name.value, bpm: +tempo.value }); WM.close("songs"); await pull(true); WM.closeTransient(); } }, "Create")));
    b.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, "Song file"), h("small", {}, "A .musico file holds the song and all its sounds.")),
      h("button", { class: "btn", onclick: () => openSongFile() }, "Open a .musico file…"), h("button", { class: "btn", onclick: saveSongFile }, "Save this song as .musico…")));
    for (const p of list) b.append(h("div", { class: "item" }, h("div", { class: "grow" }, h("b", {}, p.name), h("small", {}, `${p.bpm} BPM · ${p.channels} channels · ${new Date(p.modified * 1000).toLocaleString()}`)),
      p.id === S.d.id ? h("span", { class: "badge" }, "Open") : h("button", { class: "btn", onclick: async () => { if (!(await confirmUnsaved())) return; E.stop(); await flush(); await api("POST", "/api/project/open", { id: p.id }); WM.close("songs"); WM.closeTransient(); await pull(true); } }, "Open")));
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
  WM.open("settings", { icon: "btnSettings", title: "Settings", x: 180, y: 40, w: 900, h: 620, color: "#8C9BFF", render: async (b) => {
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
  const auto = h("select", {}, ...[[0, "Off (save with Ctrl+S)"], [1, "Every minute"], [2, "Every 2 minutes"], [5, "Every 5 minutes"], [10, "Every 10 minutes"]].map(([m, l]) => h("option", { value: m, selected: (S.autosave || 0) === m }, l)));
  auto.addEventListener("change", () => setAutosave(+auto.value));
  return h("div", { class: "col" }, h("h3", {}, "General"),
    setRow("Auto-save", "Saves your song by itself. When it's off, closing without saving asks you first.", auto),
    setRow("Typing keyboard to piano", "Letters play notes. Turn off to use letters as shortcuts (Ctrl+T).", toggleCtl(S.typing, () => toggleTyping())),
    setRow("Keyboard octave", "The octave of the bottom row (Z…M).", oct),
    setRow("Default snap", "Playlist and piano roll grid.", snap),
    setRow("Metronome", "Click on every beat while playing.", toggleCtl(E.metronome, (v) => { E.metronome = v; UI.renderTop(); })),
    setRow("Window edge snapping", "Windows stick to each other and to the edges. Hold Alt while dragging to place freely.", toggleCtl(WM.snapOn !== false, (v) => { WM.snapOn = v; try { localStorage.setItem("wm:snap", v ? "1" : "0"); } catch (e) {} })),
    ...(window.pywebview && navigator.userAgent.includes("Windows") ? [setRow("Musi-Co title bar", "Window buttons inside the toolbar instead of the Windows frame. Takes effect when Musi-Co opens again.", toggleCtl(TitleBar.st.setting !== false, (v) => api("POST", "/api/window/titlebar", { on: v }).then(() => toast("Restart Musi-Co to see the change.")).catch((e) => toast(e.message, true))))] : []),
    setRow("Check for updates at start", "Looks for a new release on GitHub. The bell in the toolbar shows when one is ready.", toggleCtl(localStorage.getItem("update:auto") !== "0", (v) => localStorage.setItem("update:auto", v ? "1" : "0"))),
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
  const web = await webDevices();
  const wrap = h("div", { class: "col audiopane" });
  // ------------------------------------------------ OUTPUT
  const driver = h("select", {}, h("option", { value: "wasapi", selected: cfg.driver !== "asio" }, "Windows audio (WASAPI, shared)"), h("option", { value: "asio", selected: cfg.driver === "asio", disabled: !d.asio }, "ASIO (low latency)" + (d.asio ? "" : " · no ASIO driver found")));
  const outSel = h("select", {}, h("option", { value: "" }, "Windows default"), ...web.outs.filter((o) => o.deviceId !== "default").map((o) => h("option", { value: o.deviceId, selected: cfg.out === o.deviceId }, devName(o))));
  outSel.addEventListener("change", async () => { AudioCfg.set({ out: outSel.value }); try { await E.setOutput(outSel.value); toast("Output device changed."); } catch (e) { toast(e.message, true); } });
  const asioOuts = d.outputs.filter((o) => /asio/i.test(o.hostapi));
  const asioSel = h("select", {}, h("option", { value: "" }, asioOuts.length ? "Choose an ASIO driver…" : "No ASIO driver found"), ...asioOuts.map((o) => h("option", { value: o.id, selected: d.asio_output === o.id }, o.name)));
  const blockSel = h("select", {}, ...[64, 128, 256, 512, 1024, 2048].map((n) => h("option", { value: n, selected: (d.asio_block || 256) === n }, `${n} samples (${((n / (E.ctx.sampleRate || 44100)) * 1000).toFixed(1)} ms)`)));
  const asioBox = h("div", { class: "col", hidden: cfg.driver !== "asio" },
    setRow("ASIO driver", "ASIO4ALL, FL Studio ASIO, or your audio interface's own driver.", asioSel), setRow("Buffer size", "Smaller is faster but can crackle.", blockSel),
    h("div", { class: "row" }, h("button", { class: "btn primary", onclick: async () => { await api("POST", "/api/audio/asio", { device: asioSel.value === "" ? null : +asioSel.value, block: +blockSel.value }); AudioCfg.set({ driver: "asio" }); try { const i = await E.asioStart(); toast(`ASIO on: ${i.device}, ${i.latency_ms} ms.`); } catch (e) { toast("ASIO: " + e.message, true); } WM.render("settings"); } }, E.asio ? "Restart ASIO" : "Start ASIO"),
      E.asio ? h("span", { class: "ok" }, `Running · ${E.asio.info.device} · ${E.asio.info.latency_ms} ms`) : h("span", { class: "muted" }, "Not running")));
  const wasBox = h("div", { class: "col", hidden: cfg.driver === "asio" }, setRow("Output device", "Speakers or headphones.", outSel));
  driver.addEventListener("change", () => { AudioCfg.set({ driver: driver.value }); if (driver.value !== "asio") { E.asioStop(); toast("Playing through Windows audio."); } asioBox.hidden = driver.value !== "asio"; wasBox.hidden = driver.value === "asio"; });
  const vol = h("input", { type: "range", min: -40, max: 6, step: 0.5, value: S.d.mixer[0].vol_db || 0, "aria-label": "Output volume" });
  const volTxt = h("span", { class: "mono" }, (S.d.mixer[0].vol_db || 0).toFixed(1) + " dB");
  vol.addEventListener("input", () => { editQuiet((dd) => (dd.mixer[0].vol_db = +vol.value)); volTxt.textContent = (+vol.value).toFixed(1) + " dB"; UI.masterKnob && UI.masterKnob.setValue(+vol.value); });
  vol.addEventListener("change", commit);
  const rate = h("select", {}, ...[[0, "Automatic (44.1 kHz)"], [44100, "44.1 kHz"], [48000, "48 kHz"], [88200, "88.2 kHz"], [96000, "96 kHz"]].map(([v, l]) => h("option", { value: v, selected: (cfg.rate || 0) === v }, l)));
  const lat = h("select", {}, ...[["interactive", "Lowest (interactive)"], ["balanced", "Balanced"], ["playback", "Safe (playback)"]].map(([v, l]) => h("option", { value: v, selected: cfg.latency === v }, l)));
  rate.addEventListener("change", () => AudioCfg.set({ rate: +rate.value }));
  lat.addEventListener("change", () => AudioCfg.set({ latency: lat.value }));
  const outMeter = levelMeter(outputLevel);
  wrap.append(h("div", { class: "acard" }, h("div", { class: "ahead" }, glyphSvg("headphones", "currentColor", 20), h("h3", {}, "Output"), h("span", { class: "spacer" }), h("span", { class: "badge acc" }, `${E.ctx.sampleRate} Hz · ${Math.round((E.ctx.baseLatency || 0) * 1000 + (E.ctx.outputLatency || 0) * 1000)} ms`)),
    setRow("Driver", "How Musi-Co plays sound.", driver), wasBox, asioBox,
    setRow("Volume", "The master output.", h("div", { class: "row nowrap" }, vol, volTxt)),
    setRow("Output level", "Moves while Musi-Co plays.", outMeter),
    setRow("Speaker test", "Plays three notes on each side.", h("div", { class: "row nowrap" }, h("button", { class: "btn sm", onclick: () => testTone("L") }, "◀ Left"), h("button", { class: "btn sm", onclick: () => testTone("C") }, "Both"), h("button", { class: "btn sm", onclick: () => testTone("R") }, "Right ▶"))),
    setRow("Sample rate", "Applies after restarting the audio engine.", rate), setRow("Latency", "Raise it if you hear crackles.", lat),
    h("div", { class: "row" }, h("button", { class: "btn", onclick: async () => { await flush(); S.reloading = true; location.reload(); } }, "Restart the audio engine"))));
  // ------------------------------------------------ INPUT
  const ic = Mic.cfg();
  const inSel = h("select", { "aria-label": "Microphone" }, ...web.ins.map((x) => h("option", { value: x.deviceId === "default" ? "" : x.deviceId, selected: (ic.inDevice || "") === (x.deviceId === "default" ? "" : x.deviceId) }, devName(x))));
  inSel.addEventListener("change", async () => { AudioCfg.set({ inDevice: inSel.value }); try { await Mic.open(inSel.value); } catch (e) { toast(e.message, true); } });
  let micErr = null; try { await Mic.open(); } catch (e) { micErr = e.message; }
  const dbv = h("b", { class: "dbval" }, "−∞ dB");
  const inMeter = levelMeter(() => { const l = Mic.level(); dbv.textContent = dbText(l.db); dbv.classList.toggle("clip", !!l.clip); return l; });
  const gain = h("input", { type: "range", min: 0, max: 3, step: 0.01, value: ic.inGain, "aria-label": "Input gain" }), gainTxt = h("span", { class: "mono" }, Math.round(ic.inGain * 100) + "%");
  gain.addEventListener("input", () => { Mic.setGain(+gain.value); gainTxt.textContent = Math.round(gain.value * 100) + "%"; });
  const monOn = h("input", { type: "checkbox", checked: ic.monitor }), monVol = h("input", { type: "range", min: 0, max: 1.5, step: 0.01, value: ic.monVol, "aria-label": "Monitor volume" });
  const applyMon = () => Mic.setMonitor(monOn.checked, +monVol.value);
  monOn.addEventListener("change", applyMon); monVol.addEventListener("input", applyMon);
  const eng = h("select", {}, h("option", { value: "window", selected: cfg.recEngine !== "driver" }, "Musi-Co (recommended)"), h("option", { value: "driver", selected: cfg.recEngine === "driver", disabled: !d.available }, "Audio driver (MME, WASAPI, ASIO)" + (d.available ? "" : " · needs components")));
  eng.addEventListener("change", () => AudioCfg.set({ recEngine: eng.value }));
  const drvIn = h("select", {}, h("option", { value: "" }, "Windows default"), ...d.inputs.map((i) => h("option", { value: i.id, selected: d.selected == i.id }, `${i.name} · ${i.hostapi} · ${i.channels} ch`)));
  drvIn.addEventListener("change", () => api("POST", "/api/audio/input", { device: drvIn.value === "" ? null : +drvIn.value }).then(() => toast("Driver input saved.")));
  wrap.append(h("div", { class: "acard" }, h("div", { class: "ahead" }, glyphSvg("mic", "currentColor", 20), h("h3", {}, "Input (microphone)"), h("span", { class: "spacer" }), Mic.stream ? h("span", { class: "badge acc" }, "● Live") : h("span", { class: "badge" }, "Closed")),
    micErr ? h("p", { class: "warn" }, `The microphone can't be opened: ${micErr}. Allow microphone access in Windows Settings › Privacy & security › Microphone.`) : null,
    setRow("Microphone", "Your mic, headset or audio interface input.", inSel),
    setRow("Level", "Speak or sing: stay in green and yellow, never red.", h("div", { class: "row nowrap" }, inMeter, dbv)),
    setRow("Input gain", "Makes the microphone louder or quieter.", h("div", { class: "row nowrap" }, gain, gainTxt)),
    setRow("Hear yourself", "Live monitoring through your output. Use headphones to avoid feedback.", h("div", { class: "row nowrap" }, h("label", { class: "row nowrap" }, monOn, "On"), monVol)),
    setRow("Mic check", "Records 3 seconds and plays them back.", h("button", { class: "btn", onclick: (e) => micCheck(e.currentTarget) }, "Start mic check")),
    setRow("Record with", "Use the driver for ASIO interfaces.", eng),
    cfg.recEngine === "driver" ? setRow("Driver input", "Only for recording with the driver.", drvIn) : null,
    h("div", { class: "row" }, h("button", { class: "btn primary", onclick: openRecorder }, "🎙 Open the recorder"), h("small", { class: "muted" }, "The recorder walks you through recording a take step by step."))));
  // ------------------------------------------------ ALL DEVICES
  const tbl = h("div", { class: "devgrid" });
  const devRow = (icon, name, sub, tags, on) => h("div", { class: "devrow" + (on ? " on" : "") }, glyphSvg(icon, "currentColor", 16), h("div", { class: "grow col", style: { gap: "1px" } }, h("b", {}, name), sub ? h("small", { class: "muted" }, sub) : null), ...tags.map((t) => h("span", { class: "badge" + (t.acc ? " acc" : "") }, t.t)));
  const grp = (title, rows) => rows.length ? [h("h4", {}, title), ...rows] : [];
  tbl.append(...grp("Windows · outputs", web.outs.filter((o) => o.deviceId !== "default" && o.deviceId !== "communications").map((o) => devRow("headphones", devName(o), null, (cfg.out || "") === o.deviceId ? [{ t: "In use", acc: 1 }] : [], (cfg.out || "") === o.deviceId))),
    ...grp("Windows · inputs", web.ins.filter((o) => o.deviceId !== "default" && o.deviceId !== "communications").map((o) => devRow("mic", devName(o), null, (ic.inDevice || "") === o.deviceId ? [{ t: "In use", acc: 1 }] : [], (ic.inDevice || "") === o.deviceId))));
  if (d.available) for (const api_ of d.hostapis) {
    const outs = d.outputs.filter((o) => o.hostapi === api_), ins = d.inputs.filter((o) => o.hostapi === api_);
    if (!outs.length && !ins.length) continue;
    tbl.append(h("h4", {}, `Driver · ${api_}`), ...outs.map((o) => devRow("headphones", o.name, `${Math.round(o.rate)} Hz${o.latency ? " · " + Math.round(o.latency * 1000) + " ms" : ""}`, [{ t: `${o.channels} out` }, ...(o.default ? [{ t: "Default", acc: 1 }] : [])])),
      ...ins.map((o) => devRow("mic", o.name, `${Math.round(o.rate)} Hz`, [{ t: `${o.channels} in` }, ...(o.default ? [{ t: "Default", acc: 1 }] : [])])));
  } else tbl.append(h("small", { class: "muted" }, "Install the audio components to see every driver (MME, DirectSound, WASAPI, ASIO)."));
  wrap.append(h("div", { class: "acard" }, h("div", { class: "ahead" }, glyphSvg("bars", "currentColor", 20), h("h3", {}, "All audio devices"), h("span", { class: "spacer" }), h("button", { class: "btn sm", onclick: () => WM.render("settings") }, "Refresh")), tbl));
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
  else if (r.newer) box.append(h("b", { class: "ok" }, `Musi-Co ${r.latest} is ready`), h("small", { class: "muted" }, `You have ${r.current}. ${updateSizeText(r)}`), r.notes ? h("pre", { class: "sel", style: { whiteSpace: "pre-wrap", maxHeight: "220px" } }, r.notes) : null,
    h("div", { class: "row" }, h("button", { class: "btn primary", onclick: installUpdate }, "Update now"), h("button", { class: "btn", onclick: () => api("POST", "/api/open-url", { url: r.url }) }, "Release page")));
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
  if (pl.scanning) wrap.append(h("p", { class: "muted" }, "Looking for new plugins…"));
  if (!pl.plugins.length) wrap.append(h("p", { class: "muted" }, "No VST3 plugins found yet. Install one above, then they appear in the browser under Plugin database."));
  if (pl.failed && pl.failed.length) {
    wrap.append(h("h4", {}, "Found but could not be opened"),
      h("p", { class: "muted" }, "Musi-Co found these plugins but they did not start; the reason is under each one. Only 64-bit VST3 plugins work (not VST2 .dll or CLAP). Plugins installed anywhere else, for example by their own installer, can be added with Add a plugin folder. If you just installed or fixed one, press Try again."));
    for (const f of pl.failed) wrap.append(h("div", { class: "item slim" }, h("div", { class: "grow" }, h("b", {}, f.name), h("small", { class: "sel" }, f.error), h("small", { class: "muted sel" }, f.path)), h("button", { class: "btn sm", onclick: rescan }, "Try again")));
  }
  for (const p of pl.plugins) wrap.append(h("div", { class: "item slim" }, h("div", { class: "grow" }, h("b", {}, p.name), h("small", {}, `${p.vendor || ""} ${p.bundled ? "· installed by Musi-Co" : ""}`)), h("span", { class: "badge" }, p.is_instrument ? "Instrument" : "Effect")));
  for (const f of pl.user_folders) wrap.append(h("div", { class: "row" }, h("code", { class: "grow" }, f), h("button", { class: "btn sm", onclick: () => trackJob(api("POST", "/api/plugins/folders", { folders: pl.user_folders.filter((x) => x !== f) }), "Scanning", () => WM.render("settings")) }, "Remove")));
  return wrap;
}
async function modelsPane() {
  let ov;
  try { ov = await api("GET", "/api/models/overview"); } catch (e) { return h("p", { class: "bad" }, "Could not read the models: " + e.message); }
  const wrap = h("div", { class: "col" });
  const fmt = (b) => (b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : b >= 1e6 ? (b / 1e6).toFixed(0) + " MB" : Math.max(0, Math.round(b / 1e3)) + " KB");
  const again = () => WM.isOpen("settings") && S.setPane === "models" && WM.render("settings");
  const open = (body) => api("POST", "/api/models/open", body).catch((e) => toast(e.message, true));
  const run = (path, body, label) => { trackJob(api("POST", path, body), label, again, again); setTimeout(again, 900); };
  const del = async (m) => {
    const extra = m.repo === "ACE-Step/Ace-Step1.5" ? " The Co-pilot can't make music on this computer until you download it again." : " You can download it again later.";
    if (!(await confirmBox(`Delete ${m.name} (${fmt(m.size_bytes || 0)})?${extra}`))) return;
    try { const r = await api("POST", "/api/models/delete", { repo: m.repo }); toast(`Deleted ${m.name}. Freed ${fmt(r.freed || 0)}.`); } catch (e) { toast(e.message, true); }
    again();
  };
  const checkLine = (c) => {
    if (!c) return null;
    const how = c.mode === "offline" ? " (without internet, so only the weight files)" : "";
    return c.ok ? h("small", { class: "ok" }, `Checked ${c.when}${how}: all ${c.checked} files are whole.`)
      : h("small", { class: "bad sel" }, `Checked ${c.when}${how}: ` + [c.missing.length ? `${c.missing.length} missing` : "", c.bad.length ? `${c.bad.length} broken (${c.bad.slice(0, 3).join(", ")}${c.bad.length > 3 ? "…" : ""})` : ""].filter(Boolean).join(", ") + ". Repair downloads only those again.");
  };
  const item = (m) => {
    const st = m.status || (m.installed ? "installed" : "missing");
    const btn = (label, on, cls = "btn sm") => h("button", { class: cls, onclick: on }, label);
    const dl = (label) => btn(label, () => run("/api/models/download", { repo: m.repo, allow: m.allow }, `Downloading ${m.name}`), "btn sm primary");
    const state = { installed: h("span", { class: "ok" }, "Installed · " + fmt(m.size_bytes || 0)),
      partial: h("span", { class: "bad" }, "Not finished · " + fmt(m.size_bytes || 0) + " so far"),
      downloading: h("span", { class: "muted" }, "Downloading… the bar is at the bottom right") }[st] || null;
    const acts = st === "installed" ? [btn("Open folder", () => open({ repo: m.repo })), btn("Check", () => run("/api/models/verify", { repo: m.repo, allow: m.allow }, `Checking ${m.name}`)),
        m.check && !m.check.ok ? btn("Repair", () => run("/api/models/repair", { repo: m.repo, allow: m.allow }, `Repairing ${m.name}`), "btn sm primary") : null, btn("Delete", () => del(m))]
      : st === "partial" ? [dl("Resume download"), btn("Open folder", () => open({ repo: m.repo })), btn("Delete", () => del(m))]
      : st === "downloading" ? [btn("Open folder", () => open({ repo: m.repo }))]
      : [dl("Download")];
    return h("div", { class: "item" }, h("div", { class: "grow col" },
      h("div", { class: "row" }, h("b", {}, m.name), m.role ? h("span", { class: "badge" }, m.role) : null, state),
      h("small", {}, `${m.repo}${m.vram ? " · VRAM " + m.vram : ""}${m.license ? " · " + m.license : ""}`), m.note ? h("small", { class: "muted" }, m.note) : null,
      m.folder && st !== "missing" ? h("small", { class: "muted sel" }, m.folder) : null, checkLine(m.check)),
      h("div", { class: "row" }, ...acts.filter(Boolean)));
  };
  const sc = ov.shared_cache || {};
  wrap.append(h("div", { class: "card" },
    h("div", { class: "row" }, h("b", { class: "grow" }, `Your AI models use ${fmt(ov.total_bytes)}`), h("span", { class: "muted" }, `${fmt(ov.disk_free)} free on this drive`)),
    ov.engine_bytes ? h("small", { class: "muted" }, `The AI engine itself (PyTorch and ACE-Step) uses ${fmt(ov.engine_bytes)} more.`) : null,
    h("div", { class: "row" }, h("button", { class: "btn", onclick: () => open({ where: "engine_models" }) }, "Open the ACE-Step models folder"), h("button", { class: "btn", onclick: () => open({ where: "models" }) }, "Open the other models folder")),
    h("small", { class: "muted" }, "Check compares every file with Hugging Face, so a broken download is found and Repair fixes only those files. A download that stops goes on by itself where it stopped."),
    sc.bytes > 5e7 ? h("div", { class: "row" }, h("small", { class: "grow" }, `Hugging Face download cache: ${fmt(sc.bytes)}. Older downloads left it behind and your models don't need it. Other apps that use Hugging Face may download a little again.`),
      h("button", { class: "btn sm", onclick: async () => { if (!(await confirmBox(`Clear the Hugging Face download cache (${fmt(sc.bytes)})?`))) return; try { const r = await api("POST", "/api/models/clear-cache"); toast(`Freed ${fmt(r.freed || 0)}.`); } catch (e) { toast(e.message, true); } again(); } }, "Clear")) : null));
  const q = h("input", { type: "search", class: "grow", placeholder: "Search Hugging Face, or paste a repo id", "aria-label": "Search Hugging Face" });
  const results = h("div", { class: "col" });
  const search = async () => {
    results.innerHTML = "";
    if (!q.value.trim()) return;
    if (q.value.includes("/") && !q.value.includes(" ")) results.append(item({ repo: q.value.trim(), name: q.value.trim() }));
    try { for (const m of await api("GET", `/api/models/search?q=${encodeURIComponent(q.value)}`)) results.append(item({ repo: m.repo, name: m.repo, role: m.pipeline || "", note: `${m.downloads ?? 0} downloads` })); } catch (e) { results.append(h("p", { class: "muted" }, "Search failed: " + e.message)); }
  };
  q.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Enter") search(); });
  const mine = ov.models.filter((m) => m.status !== "missing"), rest = ov.models.filter((m) => m.status === "missing");
  wrap.append(h("h3", {}, "On this computer"), ...(mine.length ? mine.map(item) : [h("p", { class: "muted" }, "No models yet.")]),
    rest.length ? h("h3", {}, "Recommended") : null, ...rest.map(item),
    h("h3", {}, "Find more"), h("p", { class: "muted" }, "Open models from Hugging Face; everything runs on this computer. ACE-Step is used by the Co-pilot; other models are stored for upcoming features."),
    h("div", { class: "row" }, q, h("button", { class: "btn", onclick: search }, "Search")), results);
  if (ov.downloading && ov.downloading.length) setTimeout(again, 3000);
  return wrap;
}
const SHORTCUTS = [
  ["Space", "Play / stop"], ["L", "Switch PAT / SONG mode"], ["Ctrl+T", "Typing keyboard to piano on/off"], ["F4", "New pattern"], ["F2", "Rename pattern"],
  ["F5", "Playlist"], ["F6", "Channel rack"], ["F7", "Piano roll"], ["F8", "Plugin library"], ["F9", "Mixer"], ["Alt+F8", "Browser"], ["Shift+F4", "Patterns"], ["Shift+F3", "Voice Live"], ["Shift+F2", "Looper"], ["F10", "Settings"], ["F11", "AI Co-pilot"], ["F1", "Shortcuts"],
  ["Channel rack: Del", "Delete the selected channels"], ["Channel rack: Ctrl+A", "Select every channel"], ["Channel rack: drag on empty space", "Select several channels"], ["Alt+↑ / Alt+↓", "Move the selected channel"],
  ["Playlist: Ctrl+B", "Duplicate the selected clip"], ["Right-click", "Options everywhere · right-drag deletes clips and notes"], ["Window title: right-click", "Snap the window to half the screen"], ["Alt+drag a window", "Move it without edge snapping"],
  ["Numpad + / −", "Next / previous pattern"], ["Ctrl+S", "Save"], ["Ctrl+Z / Ctrl+Y", "Undo / redo"], ["Ctrl+R", "Export WAV"], ["Ctrl+Shift+R", "Master and export"], ["Ctrl+O", "Songs"], ["Ctrl+Shift+O", "Open a .musico file"], ["Ctrl+Shift+S", "Save as .musico file"],
  ["Esc", "Close the focused window"], ["P / D / B / T", "Draw / delete / paint / mute tool (typing keyboard off)"],
  ["Piano roll: Ctrl+A, Ctrl+C, Ctrl+V", "Select all, copy, paste"], ["Piano roll: Del, ↑ ↓ (Shift = octave), ← →", "Delete, transpose, move"], ["Piano roll: Ctrl+drag", "Box select"], ["Piano roll / playlist: Shift+drag", "Duplicate"],
  ["Double-click a knob", "Reset"], ["Right-click a knob", "Reset or type a value"], ["Shift+drag a knob", "Fine adjust"],
  ["Looper: 1 to 5", "REC / PLAY on that track (Shift+1 to 5 clears it)"], ["Looper: Q W E R T", "STOP a track (hold to clear)"], ["Looper: A S D F", "INPUT FX A to D"], ["Looper: Z X C V", "TRACK FX A to D"],
  ["Looper: Space", "ALL START / STOP"], ["Looper: U, B, G", "Undo/redo, rhythm, tap tempo"], ["Looper: N", "BOUNCE with the last bounce setup"], ["Looper: KEYS & MIDI button", "Put any button on your own key or MIDI pad"],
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

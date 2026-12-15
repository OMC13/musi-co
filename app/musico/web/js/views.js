/* Musi-Co windows: browser, channel rack, playlist, piano roll, mixer, instrument and effect windows. */
"use strict";

const SNAPS = [[4, "Bar"], [1, "Beat"], [0.5, "1/2 beat"], [0.25, "1/4 beat (step)"], [0.125, "1/8 beat"], [0, "None"]];
const snapTo = (b, q) => (q ? Math.round(b / q) * q : b);
const floorTo = (b, q) => (q ? Math.floor(b / q) * q : b);

/* ================================================================== BROWSER */
const Browser = {
  open: { project: true, generators: true, packs: true },
  packs: [], rendered: { exports: [], recorded: [] },
  async load() { try { this.packs = await api("GET", "/api/packs"); } catch (e) {} try { this.rendered = await api("GET", "/api/rendered"); } catch (e) {} this.render(); },
  render() {
    const host = $("#browserTree");
    if (!host || !S.d) return;
    const q = ($("#browserSearch").value || "").toLowerCase();
    host.innerHTML = "";
    const match = (s) => !q || String(s).toLowerCase().includes(q);
    const folder = (key, label, icon, kids, extra) => {
      const items = kids.filter(Boolean);
      if (q && !items.length) return null;
      const isOpen = q ? true : !!this.open[key];
      const head = h("div", { class: "bf", onclick: () => { this.open[key] = !this.open[key]; this.render(); } },
        h("span", { class: "bcaret" + (isOpen ? " open" : "") }, "▸"), h("span", { class: "bicon " + icon }), h("span", { class: "blabel" }, label), extra || null);
      return h("div", { class: "bgroup" }, head, isOpen ? h("div", { class: "bkids" }, items) : null);
    };
    const leaf = (label, o = {}) => {
      if (!match(label)) return null;
      const el = h("div", { class: "bl" + (o.cls ? " " + o.cls : ""), draggable: o.drag ? "true" : "false", "data-hint": o.hint || label, title: o.hint || "" },
        o.dot ? h("span", { class: "bdot", style: { background: o.dot } }) : h("span", { class: "bicon " + (o.icon || "file") }), h("span", { class: "blabel" }, label), o.tag ? h("span", { class: "btag" }, o.tag) : null);
      if (o.on) el.addEventListener("click", o.on);
      if (o.dbl) el.addEventListener("dblclick", o.dbl);
      if (o.drag) el.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/musico", JSON.stringify(o.drag)); e.dataTransfer.effectAllowed = "copy"; });
      return el;
    };
    const d = S.d;
    host.append(
      folder("project", "Current project", "proj", [
        folder("p_pat", "Patterns", "fold", d.patterns.map((p) => leaf(p.name, { dot: p.color, on: () => selectPattern(p.id), dbl: () => { selectPattern(p.id); openRack(); }, drag: { kind: "pattern", ref: p.id }, hint: "Click to select · drag into the playlist" }))),
        folder("p_ch", "Channels", "fold", d.channels.map((c) => leaf(c.name, { dot: c.color, on: () => openChannel(c.id) }))),
        folder("p_ins", "Mixer", "fold", d.mixer.filter((m, i) => i === 0 || m.fx.length || d.channels.some((c) => c.insert === i)).map((m) => leaf(m.name, { icon: "mix", on: () => { S.selInsert = d.mixer.indexOf(m); openMixer(); } }))),
      ]),
      folder("generators", "Plugin database · Instruments", "plug", [
        ...Object.entries(INSTRUMENTS).map(([k, v]) => folder("g_" + k, v.label, "synth", Object.keys(v.cls.PRESETS).map((pr) =>
          leaf(pr, { icon: "preset", on: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: pr, name: k === "sampler" ? "Sampler" : pr }), drag: { kind: "inst", synth: k, preset: pr }, hint: `${v.label} · ${v.about}. Click to add a channel.` })))),
        folder("g_vst", "VST3 instruments", "fold", S.plugins.filter((p) => p.is_instrument).map((p) => leaf(p.name, { icon: "vst", tag: "VST3", on: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }), drag: { kind: "vst", p } }))
          .concat([leaf("Get free plugins…", { icon: "dl", on: () => openSettings("plugins") })])),
      ]),
      folder("effects", "Plugin database · Effects", "plug", [
        ...Object.entries(EFFECTS).map(([k, v]) => leaf(v.label, { icon: "fx", drag: { kind: "fx", type: k }, on: () => addFx(S.selInsert ?? 1, { type: k }), hint: `${v.about}. Click to add to the selected mixer track, or drag onto a mixer slot.` })),
        ...S.plugins.filter((p) => !p.is_instrument).map((p) => leaf(p.name, { icon: "vst", tag: "VST3", drag: { kind: "vstfx", p }, on: () => addFx(S.selInsert ?? 1, { type: "vst", p }) })),
      ]),
      folder("packs", "Packs", "pack", (this.packs.length ? [] : [leaf("Install components to get the sample packs", { icon: "dl", on: () => openComponents() })]).concat(this.packs.map((pk) => folder("pk_" + pk.name, pk.name, pk.kind === "folder" ? "fold" : "pack",
        pk.files.map((f) => leaf(f.split(/[\/\\]/).pop().replace(/\.(wav|mp3|flac|ogg|aiff?)$/i, ""), { icon: "wave", drag: { kind: "sample", src: f }, on: () => previewSample(f), dbl: () => addChannel({ type: "sampler", sample: f, name: f.split(/[\/\\]/).pop().replace(/\.\w+$/, "") }), hint: "Click to hear · double-click or drag to the channel rack" }))))
        .concat([h("button", { class: "bl add", onclick: addSampleFolder }, "+ Add a sample folder")]))),
      folder("recorded", "Recorded", "rec", this.rendered.recorded.map((f) => leaf(f, { icon: "wave", on: () => previewSample("media:" + f), drag: { kind: "sample", src: "media:" + f } }))),
      folder("rendered", "Rendered", "ren", this.rendered.exports.map((f) => leaf(f, { icon: "wave", on: () => previewUrl("/files/exports/" + encodeURIComponent(f)) }))
        .concat([leaf("Open exports folder", { icon: "fold", on: () => api("POST", "/api/open-folder", { path: "" }) })])),
      folder("ai", "AI", "ai", [leaf("Co-pilot · Generate", { icon: "ai", on: () => openCopilot("gen") }), leaf("Co-pilot · Mix assistant", { icon: "ai", on: () => openCopilot("mix") }),
        leaf("Co-pilot · Master", { icon: "ai", on: () => openCopilot("master") }), leaf("Model hub", { icon: "ai", on: () => openSettings("models") })]),
    );
  },
};
let previewSrc = null;
async function previewSample(src) {
  E.resume();
  const buf = await loadSample(src);
  if (!buf) return toast("Could not load that sample.", true);
  if (previewSrc) try { previewSrc.stop(); } catch (e) {}
  previewSrc = E.ctx.createBufferSource(); previewSrc.buffer = buf; previewSrc.connect(E.G.out); previewSrc.start();
}
function previewUrl(url) { previewSample(url); }
async function addSampleFolder() {
  const r = await api("POST", "/api/dialog/folder");
  let p = r.path;
  if (!p) p = await ask("Add a sample folder", "", "Paste the full folder path, e.g. C:\\Users\\you\\Music\\Samples");
  if (!p) return;
  const st = await api("GET", "/api/settings");
  await api("POST", "/api/sample-folders", { folders: [...(st.sample_folders || []), p] });
  Browser.open.packs = true;
  Browser.load();
}

/* ================================================================== CHANNEL RACK */
function openRack() {
  WM.open("rack", { title: () => `Channel rack · ${Song.pattern(S.d).name}`, keep: true, x: 30, y: 40, w: 760, h: 360, color: "#9BD36A", render: renderRack });
}
function patternSteps(p) { return Math.max(16, Math.round(Song.patternBeats(S.d, p) * 4)); }
function renderRack(body) {
  const d = S.d, p = Song.pattern(d), nSteps = patternSteps(p);
  body.innerHTML = "";
  body.classList.add("rack");
  const tools = WM.wins.rack.tools;
  tools.innerHTML = "";
  tools.append(
    h("button", { class: "tbtn sm", "data-hint": "Previous pattern (Numpad -)", onclick: () => stepPattern(-1) }, "◀"),
    h("button", { class: "tbtn sm wide", "data-hint": "Choose pattern", onclick: (e) => patternMenu(e.currentTarget) }, p.name),
    h("button", { class: "tbtn sm", "data-hint": "Next pattern (Numpad +)", onclick: () => stepPattern(1) }, "▶"),
    h("button", { class: "tbtn sm", "data-hint": "Add a bar to this pattern", onclick: () => edit((dd) => { const q = Song.pattern(dd); q.bars = Math.ceil(Song.patternBeats(dd, q) / sig(dd)) + 1; }) }, "+ bar"),
    h("button", { class: "tbtn sm", "data-hint": "Remove the last bar", onclick: () => edit((dd) => { const q = Song.pattern(dd); q.bars = Math.max(1, Math.ceil(Song.patternBeats(dd, q) / sig(dd)) - 1); trimPattern(dd, q); }) }, "− bar"));
  const list = h("div", { class: "rack-rows" });
  for (const ch of d.channels) {
    if (ch.type === "audio") continue;
    const cell = p.data[ch.id] || { steps: [], notes: [] };
    const sel = S.selCh === ch.id;
    const name = h("button", { class: "chname" + (sel ? " sel" : ""), style: { "--c": ch.color }, "data-hint": `${ch.name} · click: open · right-click: options`, onclick: () => { selectChannel(ch.id); openChannel(ch.id); }, oncontextmenu: (e) => { e.preventDefault(); channelMenu(ch, e.clientX, e.clientY); } }, ch.name);
    const ins = h("button", { class: "insnum", "data-hint": `Mixer track ${ch.insert}. Click to change`, onclick: (e) => Menu.at(e.currentTarget, d.mixer.map((m, i) => ({ label: `${i === 0 ? "Master" : i + " · " + m.name}`, checked: ch.insert === i, on: () => edit((dd) => (Song.channel(dd, ch.id).insert = i)) }))) }, ch.insert === 0 ? "M" : String(ch.insert));
    let grid;
    if ((cell.notes || []).length) {
      const cv = h("canvas", { class: "miniroll", "data-hint": "Notes from the piano roll. Click to edit." });
      cv.addEventListener("click", () => { selectChannel(ch.id); openPiano(); });
      requestAnimationFrame(() => drawMiniRoll(cv, cell.notes, Song.patternBeats(d, p), ch.color));
      grid = cv;
    } else {
      grid = h("div", { class: "steps" });
      for (let i = 0; i < nSteps; i++) {
        const on = !!(cell.steps || [])[i];
        const b = h("button", { class: "step" + (on ? " on" : "") + (Math.floor(i / 4) % 2 ? " alt" : ""), "data-i": i, "aria-label": `${ch.name} step ${i + 1}` });
        grid.append(b);
      }
      stepPaint(grid, ch.id);
    }
    const row = h("div", { class: "rrow" + (sel ? " sel" : ""), "data-ch": ch.id },
      led(!ch.mute, () => edit((dd) => (Song.channel(dd, ch.id).mute = !ch.mute)), "Mute / unmute"),
      knob({ size: 22, small: true, label: "Pan", min: -1, max: 1, def: 0, value: ch.pan || 0, bipolar: true, fmt: (v) => (Math.abs(v) < 0.01 ? "C" : v < 0 ? Math.round(-v * 100) + "% L" : Math.round(v * 100) + "% R"), onInput: (v) => editQuiet((dd) => (Song.channel(dd, ch.id).pan = v)), onChange: () => commit() }),
      knob({ size: 22, small: true, label: "Volume", min: 0, max: 1.25, def: 0.78, value: ch.vol ?? 0.78, fmt: (v) => Math.round(v * 100) + "%", onInput: (v) => editQuiet((dd) => (Song.channel(dd, ch.id).vol = v)), onChange: () => commit() }),
      ins, name, grid,
      h("button", { class: "selled" + (sel ? " on" : ""), "aria-label": "Select channel", "data-hint": "Select (the keyboard plays this channel)", onclick: () => selectChannel(ch.id) }));
    row.addEventListener("dragover", (e) => e.preventDefault());
    row.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); const m = dragData(e); if (m && m.kind === "sample") edit((dd) => { const c = Song.channel(dd, ch.id); if (c.type === "sampler") { c.sample = m.src; c.name = m.src.split("/").pop().replace(/\.\w+$/, ""); } }); else if (m) dropIntoRack(m); });
    list.append(row);
  }
  const add = h("button", { class: "rack-add", "data-hint": "Add a channel (instrument)", onclick: (e) => Menu.at(e.currentTarget, addChannelMenu()) }, "+");
  body.append(list, h("div", { class: "rack-foot" }, add, h("span", { class: "muted" }, "Left-click a step to add, right-click to remove, drag to paint. Drop samples here.")));
  body.ondragover = (e) => e.preventDefault();
  body.ondrop = (e) => { e.preventDefault(); const m = dragData(e); if (m) dropIntoRack(m); else if (e.dataTransfer.files.length) importToRack([...e.dataTransfer.files]); };
}
function trimPattern(d, p) { const L = (p.bars || 1) * sig(d); for (const cd of Object.values(p.data)) { cd.steps = (cd.steps || []).slice(0, L * 4); cd.notes = (cd.notes || []).filter((n) => n.s < L); } }
function stepPaint(grid, chId) {
  grid.addEventListener("contextmenu", (e) => e.preventDefault());
  grid.addEventListener("pointerdown", (e) => {
    const b = e.target.closest(".step");
    if (!b) return;
    e.preventDefault();
    const val = e.button === 2 ? false : !b.classList.contains("on");
    const apply = (btn) => {
      const i = +btn.dataset.i;
      btn.classList.toggle("on", val);
      editQuiet((dd) => { const pc = Song.pattern(dd); const cd = pc.data[chId] || (pc.data[chId] = { steps: [], notes: [] }); while (cd.steps.length <= i) cd.steps.push(false); cd.steps[i] = val; });
      if (val && !E.playing) E.preview(chId);
    };
    apply(b);
    const mv = (ev) => { const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".step"); if (t && grid.contains(t) && t.classList.contains("on") !== val) apply(t); };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); commit(); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  });
}
function drawMiniRoll(cv, notes, beats, color) {
  const w = cv.clientWidth || 300, hh = cv.clientHeight || 26;
  const g = fitCanvas(cv, w, hh);
  g.clearRect(0, 0, w, hh);
  const lo = Math.min(...notes.map((n) => n.p)), hi = Math.max(...notes.map((n) => n.p));
  const rng = Math.max(12, hi - lo + 1), rh = hh / rng, bw = w / beats;
  g.fillStyle = color;
  for (const n of notes) g.fillRect(n.s * bw, hh - (n.p - lo + 1) * rh, Math.max(2, n.d * bw - 1), Math.max(2, rh));
}
function dragData(e) { try { return JSON.parse(e.dataTransfer.getData("text/musico")); } catch (er) { return null; } }
function dropIntoRack(m) {
  if (m.kind === "sample") addChannel({ type: "sampler", sample: m.src, name: m.src.split("/").pop().replace(/\.\w+$/, "") });
  else if (m.kind === "inst") addChannel({ type: m.synth === "sampler" ? "sampler" : "synth", synth: m.synth, preset: m.preset, name: m.preset });
  else if (m.kind === "vst") addChannel({ type: "vst", path: m.p.path, plugin_name: m.p.plugin_name, name: m.p.name });
}
async function importToRack(files) {
  for (const f of files) { const fd = new FormData(); fd.append("file", f); try { const r = await api("POST", "/api/media/upload", null, fd); addChannel({ type: "sampler", sample: r.src, name: r.name }); } catch (e) { toast(e.message, true); } }
}
function addChannelMenu() {
  return [
    { header: "Built-in instruments" },
    ...Object.entries(INSTRUMENTS).filter(([k]) => k !== "sampler").map(([k, v]) => ({ label: v.label, sub: Object.keys(v.cls.PRESETS).map((pr) => ({ label: pr, on: () => addChannel({ type: "synth", synth: k, preset: pr, name: pr }) })) })),
    { label: "Sampler (empty)", on: () => addChannel({ type: "sampler", sample: "", name: "Sampler" }) },
    { label: "Sampler from file…", on: async () => importToRack(await pickFile("audio/*", true)) },
    "-",
    { header: "VST3 instruments" },
    ...(S.plugins.filter((p) => p.is_instrument).map((p) => ({ label: p.name, on: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }) }))),
    { label: "Get free plugins…", on: () => openSettings("plugins") },
  ];
}
function addChannel(o) {
  let id;
  edit((d) => {
    const used = new Set(d.channels.map((c) => c.insert));
    let ins = 1; while (used.has(ins) && ins < d.mixer.length) ins++;
    if (ins >= d.mixer.length) d.mixer.push(newInsert(d.mixer.length));
    const ch = { id: uid(), name: o.name || "Channel", color: (INSTRUMENTS[o.synth]?.color) || COLORS[d.channels.length % COLORS.length], type: o.type, vol: 0.78, pan: 0, mute: false, root: 60, insert: ins, params: {} };
    if (o.type === "sampler") { ch.sample = o.sample || ""; ch.preset = o.preset || ""; }
    if (o.type === "synth") { ch.synth = o.synth; ch.preset = o.preset || ""; }
    if (o.type === "vst") Object.assign(ch, { path: o.path, plugin_name: o.plugin_name || "", state: null });
    d.mixer[ins].name = ch.name.slice(0, 16);
    d.channels.push(ch);
    id = ch.id;
  });
  selectChannel(id);
  if (!WM.isOpen("rack")) openRack();
  return id;
}
const COLORS = ["#FF5A3C", "#2FD3B5", "#E8B04B", "#8C9BFF", "#C98BFF", "#5BC0F8", "#F27BB0", "#9BD36A", "#F2994A", "#56CCF2"];
function newInsert(i) { return { id: uid(), name: i === 0 ? "Master" : `Insert ${i}`, vol_db: 0, pan: 0, mute: false, solo: false, fx: [], route: 0 }; }
function selectChannel(id) { S.selCh = id; for (const r of $$(".rrow")) { const on = r.dataset.ch === id; r.classList.toggle("sel", on); $(".selled", r)?.classList.toggle("on", on); $(".chname", r)?.classList.toggle("sel", on); } if (WM.isOpen("piano")) WM.render("piano"); UI.renderTop(); }
function channelMenu(ch, x, y) {
  Menu.open([
    { header: ch.name },
    { label: "Open instrument", on: () => openChannel(ch.id) },
    { label: "Piano roll", key: "F7", on: () => { selectChannel(ch.id); openPiano(); } },
    { label: "Rename…", on: async () => { const n = await ask("Rename channel", ch.name); if (n) edit((d) => (Song.channel(d, ch.id).name = n)); } },
    { label: "Color", sub: COLORS.map((c) => ({ label: c, on: () => edit((d) => (Song.channel(d, ch.id).color = c)) })) },
    { label: "Clone", on: () => edit((d) => { const c = JSON.parse(JSON.stringify(Song.channel(d, ch.id))); c.id = uid(); c.name += " 2"; d.channels.splice(d.channels.indexOf(Song.channel(d, ch.id)) + 1, 0, c); }) },
    { label: "Move up", on: () => moveChannel(ch.id, -1) },
    { label: "Move down", on: () => moveChannel(ch.id, 1) },
    { label: "Clear steps and notes", on: () => edit((d) => { delete Song.pattern(d).data[ch.id]; }) },
    "-",
    { label: "Delete channel", on: async () => { if (await confirmBox(`Delete ${ch.name}?`)) edit((d) => { d.channels = d.channels.filter((c) => c.id !== ch.id); for (const p of d.patterns) delete p.data[ch.id]; d.playlist.clips = d.playlist.clips.filter((c) => !(c.kind === "audio" && c.ref === ch.id)); }); } },
  ], x, y);
}
function moveChannel(id, dir) { edit((d) => { const i = d.channels.findIndex((c) => c.id === id), j = i + dir; if (j < 0 || j >= d.channels.length) return; [d.channels[i], d.channels[j]] = [d.channels[j], d.channels[i]]; }); }

/* ================================================================== PATTERNS */
function selectPattern(id) { edit((d) => { d.current_pattern = id; }); S.brush = { kind: "pattern", ref: id }; }
function stepPattern(dir) { const d = S.d; const i = d.patterns.findIndex((p) => p.id === d.current_pattern); const j = i + dir; if (j >= 0 && j < d.patterns.length) selectPattern(d.patterns[j].id); else if (j >= d.patterns.length) newPattern(); }
function newPattern() { edit((d) => { const p = { id: uid(), name: `Pattern ${d.patterns.length + 1}`, color: COLORS[d.patterns.length % COLORS.length], data: {} }; d.patterns.push(p); d.current_pattern = p.id; }); S.brush = { kind: "pattern", ref: S.d.current_pattern }; }
function patternMenu(anchor) {
  const d = S.d;
  Menu.at(anchor, [
    ...d.patterns.map((p) => ({ label: p.name, checked: p.id === d.current_pattern, on: () => selectPattern(p.id) })),
    "-",
    { label: "New pattern", key: "F4", on: newPattern },
    { label: "Rename…", key: "F2", on: renamePattern },
    { label: "Clone", on: () => edit((dd) => { const p = JSON.parse(JSON.stringify(Song.pattern(dd))); p.id = uid(); p.name += " (2)"; dd.patterns.push(p); dd.current_pattern = p.id; }) },
    { label: "Delete", disabled: d.patterns.length < 2, on: async () => { if (await confirmBox("Delete this pattern and its playlist clips?")) edit((dd) => { const id = dd.current_pattern; dd.patterns = dd.patterns.filter((p) => p.id !== id); dd.playlist.clips = dd.playlist.clips.filter((c) => !(c.kind === "pattern" && c.ref === id)); dd.current_pattern = dd.patterns[0].id; }); } },
  ]);
}
async function renamePattern() { const p = Song.pattern(S.d); const n = await ask("Rename pattern", p.name); if (n) edit((d) => (Song.pattern(d).name = n)); }

/* ================================================================== PLAYLIST */
const PL = { ppb: 22, th: 46, hw: 132, rh: 24, sel: null, tool: "draw" };
function openPlaylist() { WM.open("playlist", { title: "Playlist · Arrangement", keep: true, x: 260, y: 10, w: 980, h: 560, color: "#5BC0F8", render: renderPlaylist, onResize: () => drawPlaylist() }); }
function renderPlaylist(body) {
  const w = WM.wins.playlist;
  w.tools.innerHTML = "";
  const tool = (k, label, key) => h("button", { class: "tbtn sm" + (PL.tool === k ? " on" : ""), "data-hint": `${label} tool (${key})`, onclick: () => { PL.tool = k; WM.render("playlist"); } }, label);
  w.tools.append(tool("draw", "Draw", "P"), tool("paint", "Paint", "B"), tool("del", "Delete", "D"), tool("mute", "Mute", "T"),
    h("span", { class: "tsep" }), h("button", { class: "tbtn sm", "data-hint": "Zoom out", onclick: () => { PL.ppb = Math.max(4, PL.ppb / 1.3); drawPlaylist(true); } }, "−"),
    h("button", { class: "tbtn sm", "data-hint": "Zoom in", onclick: () => { PL.ppb = Math.min(120, PL.ppb * 1.3); drawPlaylist(true); } }, "+"));
  if (!body.dataset.built) {
    body.dataset.built = "1";
    body.classList.add("pl");
    const picker = h("div", { class: "picker" });
    const cv = h("canvas", { class: "pl-cv" });
    const spacer = h("div", { class: "spacer" });
    const scroller = h("div", { class: "scroller" }, spacer);
    const area = h("div", { class: "pl-area" }, cv, scroller);
    body.append(picker, area);
    scroller.addEventListener("scroll", () => drawPlaylist());
    scroller.addEventListener("pointerdown", plDown);
    scroller.addEventListener("contextmenu", (e) => e.preventDefault());
    scroller.addEventListener("dblclick", plDbl);
    scroller.addEventListener("wheel", (e) => { if (e.ctrlKey) { e.preventDefault(); PL.ppb = clamp(PL.ppb * (e.deltaY < 0 ? 1.15 : 0.87), 4, 120); drawPlaylist(true); } }, { passive: false });
    scroller.addEventListener("dragover", (e) => e.preventDefault());
    scroller.addEventListener("drop", plDrop);
    scroller.addEventListener("pointermove", (e) => { const p = plPos(e); scroller.style.cursor = p.clip && p.edge ? "ew-resize" : p.clip ? "grab" : "default"; });
    Object.assign(PL, { cv, spacer, scroller, picker, area });
    new ResizeObserver(() => drawPlaylist()).observe(area);
  }
  renderPicker();
  drawPlaylist(true);
}
function renderPicker() {
  const d = S.d, pk = PL.picker;
  if (!pk) return;
  pk.innerHTML = "";
  pk.append(h("div", { class: "pk-h" }, "Patterns"));
  for (const p of d.patterns) {
    const on = S.brush?.kind === "pattern" ? S.brush.ref === p.id : d.current_pattern === p.id;
    const el = h("div", { class: "pk" + (on ? " on" : ""), draggable: "true", style: { "--c": p.color }, "data-hint": "Click to paint with this pattern · drag into a track", onclick: () => selectPattern(p.id), ondblclick: renamePattern }, p.name);
    el.addEventListener("dragstart", (e) => e.dataTransfer.setData("text/musico", JSON.stringify({ kind: "pattern", ref: p.id })));
    pk.append(el);
  }
  const audio = d.channels.filter((c) => c.type === "audio");
  if (audio.length) pk.append(h("div", { class: "pk-h" }, "Audio clips"));
  for (const c of audio) {
    const el = h("div", { class: "pk audio" + (S.brush?.kind === "audio" && S.brush.ref === c.id ? " on" : ""), style: { "--c": c.color }, draggable: "true", onclick: () => { S.brush = { kind: "audio", ref: c.id }; renderPicker(); } }, c.name);
    el.addEventListener("dragstart", (e) => e.dataTransfer.setData("text/musico", JSON.stringify({ kind: "audio", ref: c.id })));
    pk.append(el);
  }
  pk.append(h("button", { class: "pk-new", onclick: newPattern, "data-hint": "New pattern (F4)" }, "+ Pattern"));
}
function plMetrics() {
  const d = S.d, ar = PL.area;
  const vw = ar.clientWidth, vh = ar.clientHeight;
  const songB = Song.songBeats(d);
  const totalB = Math.max(songB + 32, Math.ceil(vw / PL.ppb) + 8);
  return { vw, vh, totalB, W: PL.hw + totalB * PL.ppb, H: PL.rh + d.playlist.tracks.length * PL.th + 40 };
}
function drawPlaylist(resize) {
  if (!PL.cv || !WM.isOpen("playlist")) return;
  const d = S.d, M = plMetrics();
  PL.spacer.style.width = M.W + "px"; PL.spacer.style.height = M.H + "px";
  const g = fitCanvas(PL.cv, M.vw, M.vh);
  const sx = PL.scroller.scrollLeft, sy = PL.scroller.scrollTop, ppb = PL.ppb, th = PL.th, rh = PL.rh, hw = PL.hw, sg = sig(d);
  g.fillStyle = "#1A1D23"; g.fillRect(0, 0, M.vw, M.vh);
  // grid
  g.save(); g.beginPath(); g.rect(hw, rh, M.vw - hw, M.vh - rh); g.clip();
  const b0 = Math.floor(sx / ppb), b1 = Math.ceil((sx + M.vw) / ppb);
  d.playlist.tracks.forEach((t, i) => { const y = rh + i * th - sy; if (y > M.vh || y + th < rh) return; g.fillStyle = i % 2 ? "#21252C" : "#1E2228"; g.fillRect(hw, y, M.vw, th); });
  for (let b = b0; b <= b1; b++) { const x = hw + b * ppb - sx; g.fillStyle = b % sg === 0 ? "#363B45" : "#262A32"; if (ppb > 6 || b % sg === 0) g.fillRect(Math.round(x), rh, 1, M.vh); }
  for (let i = 0; i <= d.playlist.tracks.length; i++) { g.fillStyle = "#14161B"; g.fillRect(hw, rh + i * th - sy, M.vw, 1); }
  // clips
  for (const c of d.playlist.clips) {
    const x = hw + c.start * ppb - sx, y = rh + c.track * th - sy + 1, w = c.len * ppb, hh = th - 2;
    if (x > M.vw || x + w < hw || y > M.vh || y + hh < rh) continue;
    drawClip(g, c, x, y, w, hh);
  }
  // playhead
  if (d.mode === "song") { const px = hw + E.position() * ppb - sx; g.fillStyle = "#F3F1EC"; g.fillRect(Math.round(px), rh, 2, M.vh); }
  g.restore();
  // ruler
  g.fillStyle = "#2A2E36"; g.fillRect(hw, 0, M.vw, rh);
  g.fillStyle = "#14161B"; g.fillRect(hw, rh - 1, M.vw, 1);
  g.font = "11px JetBrains Mono, monospace";
  for (let b = Math.floor(b0 / sg) * sg; b <= b1; b += sg) { const x = hw + b * ppb - sx; if (x < hw - 2) continue; const bar = b / sg + 1; if (ppb * sg < 40 && bar % 4 !== 1) continue; g.fillStyle = "#A6A9B4"; g.fillText(String(bar), x + 3, 15); g.fillRect(Math.round(x), 16, 1, rh - 16); }
  if (d.mode === "song") { const px = hw + E.position() * ppb - sx; if (px >= hw) { g.fillStyle = "#FF5A3C"; g.beginPath(); g.moveTo(px - 5, 4); g.lineTo(px + 6, 4); g.lineTo(px + 0.5, 12); g.fill(); } }
  // track headers
  g.save(); g.beginPath(); g.rect(0, rh, hw, M.vh - rh); g.clip();
  d.playlist.tracks.forEach((t, i) => {
    const y = rh + i * th - sy;
    if (y > M.vh || y + th < rh) return;
    const grd = g.createLinearGradient(0, y, 0, y + th); grd.addColorStop(0, "#343943"); grd.addColorStop(1, "#2B2F37");
    g.fillStyle = grd; g.fillRect(0, y, hw, th - 1);
    g.fillStyle = "#14161B"; g.fillRect(0, y + th - 1, hw, 1);
    g.fillStyle = t.mute ? "#6B6F7A" : "#DADAD6"; g.font = "12px Inter, sans-serif"; g.fillText(t.name, 10, y + 18);
    g.beginPath(); g.arc(hw - 14, y + th / 2, 5, 0, 7); g.fillStyle = t.mute ? "#3A3E48" : "#2FD3B5"; g.fill();
  });
  g.restore();
  g.fillStyle = "#2A2E36"; g.fillRect(0, 0, hw, rh);
  g.fillStyle = "#A6A9B4"; g.font = "11px Inter, sans-serif"; g.fillText(d.mode === "song" ? "SONG" : "PAT mode", 10, 15);
  g.fillStyle = "#14161B"; g.fillRect(hw - 1, 0, 1, M.vh);
}
function drawClip(g, c, x, y, w, hh) {
  const d = S.d;
  let color = "#8C9BFF", label = "", isPat = c.kind === "pattern", pat = null, ch = null;
  if (isPat) { pat = d.patterns.find((p) => p.id === c.ref); if (!pat) return; color = pat.color; label = pat.name; }
  else { ch = Song.channel(d, c.ref); if (!ch) return; color = ch.color; label = ch.name; }
  const sel = PL.sel === c.id;
  g.globalAlpha = c.mute ? 0.4 : 1;
  const grd = g.createLinearGradient(0, y, 0, y + hh); grd.addColorStop(0, color + "55"); grd.addColorStop(1, color + "30");
  g.fillStyle = grd; roundRect(g, x + 0.5, y, Math.max(3, w - 1), hh, 4); g.fill();
  g.fillStyle = color + "CC"; roundRect(g, x + 0.5, y, Math.max(3, w - 1), 14, [4, 4, 0, 0]); g.fill();
  g.strokeStyle = sel ? "#F3F1EC" : color; g.lineWidth = sel ? 2 : 1; roundRect(g, x + 0.5, y, Math.max(3, w - 1), hh, 4); g.stroke();
  g.save(); g.beginPath(); g.rect(x, y, w, hh); g.clip();
  g.fillStyle = "#0E0F13"; g.font = "600 10px Inter, sans-serif"; g.fillText(label, x + 5, y + 10.5);
  const iy = y + 16, ih = hh - 19;
  if (isPat) {
    const PLn = Song.patternBeats(d, pat);
    const all = [];
    for (const [cid, cd] of Object.entries(pat.data)) { const cc = Song.channel(d, cid); (cd.steps || []).forEach((on, i) => on && all.push({ s: i / 4, d: 0.25, p: cc ? (cc.root || 60) + d.channels.indexOf(cc) : 60 })); for (const n of cd.notes || []) all.push(n); }
    if (all.length) {
      const lo = Math.min(...all.map((n) => n.p)), hi = Math.max(...all.map((n) => n.p)), rng = Math.max(8, hi - lo + 1);
      g.fillStyle = "#F3F1ECCC";
      for (let base = -(c.off || 0); base < c.len; base += PLn) for (const n of all) {
        const nx = x + (base + n.s) * PL.ppb; if (nx > x + w) continue;
        g.fillRect(nx, iy + ih - ((n.p - lo + 1) / rng) * ih, Math.max(1.5, n.d * PL.ppb - 1), Math.max(1.5, ih / rng));
      }
    }
  } else {
    const buf = E.buffers.get(ch.file);
    const pk = buf && buf !== "loading" ? peaksOf(buf) : null;
    if (pk) {
      g.fillStyle = "#F3F1ECCC";
      const spb = 60 / Number(d.bpm), mid = iy + ih / 2;
      for (let px = 0; px < w; px++) { const t = (c.off || 0) + (px / PL.ppb) * spb; const v = pk.pk[Math.floor(t * pk.perSec)] || 0; g.fillRect(x + px, mid - (v * ih) / 2, 1, Math.max(1, v * ih)); }
    }
  }
  g.restore(); g.globalAlpha = 1;
}
function roundRect(g, x, y, w, hh, r) { g.beginPath(); g.roundRect ? g.roundRect(x, y, w, hh, r) : g.rect(x, y, w, hh); }
function plPos(e) {
  const r = PL.scroller.getBoundingClientRect();
  const vx = e.clientX - r.left, vy = e.clientY - r.top;
  const sx = PL.scroller.scrollLeft, sy = PL.scroller.scrollTop;
  const beat = (vx - PL.hw + sx) / PL.ppb, track = Math.floor((vy - PL.rh + sy) / PL.th);
  const inHead = vx < PL.hw, inRuler = vy < PL.rh;
  let clip = null, edge = false;
  if (!inHead && !inRuler) for (let i = S.d.playlist.clips.length - 1; i >= 0; i--) {
    const c = S.d.playlist.clips[i];
    if (c.track === track && beat >= c.start && beat < c.start + c.len) { clip = c; edge = (c.start + c.len - beat) * PL.ppb < 8; break; }
  }
  return { vx, vy, beat, track, inHead, inRuler, clip, edge };
}
function plSnap() { return S.snap === 0 ? 0 : Math.max(S.snap, PL.ppb < 10 ? sig(S.d) : PL.ppb < 30 ? 1 : S.snap); }
function plDown(e) {
  const p = plPos(e), d = S.d;
  if (p.inRuler && !p.inHead) {
    if (d.mode !== "song") edit((dd) => (dd.mode = "song"));
    const seek = (ev) => { const q = plPos(ev); E.seek(Math.max(0, snapTo(q.beat, 1))); };
    seek(e);
    const up = () => { window.removeEventListener("pointermove", seek); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", seek); window.addEventListener("pointerup", up);
    return;
  }
  if (p.inHead) {
    if (p.track < 0 || p.track >= d.playlist.tracks.length) return;
    if (p.vx > PL.hw - 24) edit((dd) => (dd.playlist.tracks[p.track].mute = !dd.playlist.tracks[p.track].mute));
    else if (e.button === 2) Menu.open([{ label: "Rename track…", on: async () => { const n = await ask("Rename track", d.playlist.tracks[p.track].name); if (n) edit((dd) => (dd.playlist.tracks[p.track].name = n)); } }, { label: "Delete clips on this track", on: () => edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.track !== p.track))) }], e.clientX, e.clientY);
    return;
  }
  if (p.track < 0) return;
  if (e.button === 2 || PL.tool === "del") { if (p.clip) edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.id !== p.clip.id))); else plEraseDrag(e); return; }
  if (PL.tool === "mute") { if (p.clip) edit((dd) => { const c = dd.playlist.clips.find((x) => x.id === p.clip.id); c.mute = !c.mute; }); return; }
  const q = plSnap();
  if (p.clip) {
    PL.sel = p.clip.id;
    let c = p.clip;
    if (e.shiftKey && !p.edge) { const copy = { ...c, id: uid() }; edit((dd) => dd.playlist.clips.push(copy)); c = S.d.playlist.clips.find((x) => x.id === copy.id); PL.sel = c.id; }
    const b0 = p.beat, start0 = c.start, len0 = c.len, tr0 = c.track, id = c.id, edge = p.edge;
    S.dragging = true;
    PL.scroller.setPointerCapture(e.pointerId);
    const mv = (ev) => {
      const pp = plPos(ev);
      editQuiet((dd) => {
        const cc = dd.playlist.clips.find((x) => x.id === id);
        if (edge) cc.len = Math.max(q || 0.25, snapTo(len0 + pp.beat - b0, q) || q || 0.25);
        else { cc.start = Math.max(0, snapTo(start0 + pp.beat - b0, q)); cc.track = clamp(pp.track, 0, dd.playlist.tracks.length - 1); }
      }, true);
      drawPlaylist();
    };
    const up = () => { PL.scroller.removeEventListener("pointermove", mv); PL.scroller.removeEventListener("pointerup", up); S.dragging = false; commit(); drawPlaylist(); };
    PL.scroller.addEventListener("pointermove", mv); PL.scroller.addEventListener("pointerup", up);
    drawPlaylist();
    return;
  }
  // place a new clip
  const brush = S.brush || { kind: "pattern", ref: d.current_pattern };
  const place = (beat, track) => {
    const start = Math.max(0, floorTo(beat, q || 0.25));
    let clip;
    if (brush.kind === "audio") {
      const ch = Song.channel(d, brush.ref); const buf = ch && E.buffers.get(ch.file);
      const len = buf && buf !== "loading" ? (buf.duration * Number(d.bpm)) / 60 : 4;
      clip = { id: uid(), track, kind: "audio", ref: brush.ref, start, len, off: 0 };
    } else {
      const pat = d.patterns.find((x) => x.id === brush.ref) || Song.pattern(d);
      clip = { id: uid(), track, kind: "pattern", ref: pat.id, start, len: Song.patternBeats(d, pat), off: 0 };
    }
    return clip;
  };
  const first = place(p.beat, p.track);
  edit((dd) => { dd.playlist.clips.push(first); if (dd.mode !== "song") dd.mode = "song"; });
  PL.sel = first.id;
  if (PL.tool === "paint") {
    let last = first.start;
    const mv = (ev) => { const pp = plPos(ev); const st = floorTo(pp.beat, first.len); if (st >= last + first.len) { const c = place(st, p.track); c.start = st; editQuiet((dd) => dd.playlist.clips.push(c), true); last = st; drawPlaylist(); } };
    const up = () => { PL.scroller.removeEventListener("pointermove", mv); PL.scroller.removeEventListener("pointerup", up); commit(); };
    PL.scroller.setPointerCapture(e.pointerId); PL.scroller.addEventListener("pointermove", mv); PL.scroller.addEventListener("pointerup", up);
  }
}
function plEraseDrag(e) {
  const mv = (ev) => { const p = plPos(ev); if (p.clip) { editQuiet((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.id !== p.clip.id)), true); drawPlaylist(); } };
  const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); commit(); };
  window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
}
function plDbl(e) {
  const p = plPos(e);
  if (p.inHead && p.track >= 0) { ask("Rename track", S.d.playlist.tracks[p.track].name).then((n) => n && edit((dd) => (dd.playlist.tracks[p.track].name = n))); return; }
  if (p.clip && p.clip.kind === "pattern") { selectPattern(p.clip.ref); openRack(); }
  else if (p.clip) openChannel(p.clip.ref);
}
async function plDrop(e) {
  e.preventDefault();
  const p = plPos(e), m = dragData(e), d = S.d;
  const start = Math.max(0, floorTo(p.beat, plSnap() || 0.25)), track = Math.max(0, p.track);
  if (m && m.kind === "pattern") { const pat = d.patterns.find((x) => x.id === m.ref); edit((dd) => { dd.playlist.clips.push({ id: uid(), track, kind: "pattern", ref: m.ref, start, len: Song.patternBeats(dd, pat), off: 0 }); dd.mode = "song"; }); return; }
  if (m && m.kind === "audio") { const ch = Song.channel(d, m.ref); const buf = E.buffers.get(ch.file); edit((dd) => { dd.playlist.clips.push({ id: uid(), track, kind: "audio", ref: m.ref, start, len: buf && buf !== "loading" ? (buf.duration * Number(dd.bpm)) / 60 : 4, off: 0 }); dd.mode = "song"; }); return; }
  if (m && m.kind === "sample") { addAudioClip(m.src, m.src.split("/").pop().replace(/\.\w+$/, ""), start, track); return; }
  for (const f of [...e.dataTransfer.files]) {
    const fd = new FormData(); fd.append("file", f);
    try { const r = await api("POST", "/api/media/upload", null, fd); await addAudioClip(r.src, r.name, start, track); } catch (er) { toast(er.message, true); }
  }
}
async function addAudioClip(src, name, start, track) {
  const buf = await loadSample(src);
  if (!buf) return toast("Could not read that audio.", true);
  E.buffers.set(src, buf);
  edit((d) => {
    const used = new Set(d.channels.map((c) => c.insert)); let ins = 1; while (used.has(ins) && ins < d.mixer.length) ins++;
    if (ins >= d.mixer.length) d.mixer.push(newInsert(d.mixer.length));
    const ch = { id: uid(), name, color: COLORS[d.channels.length % COLORS.length], type: "audio", file: src, vol: 0.78, pan: 0, mute: false, root: 60, insert: ins, params: {} };
    d.mixer[ins].name = name.slice(0, 16);
    d.channels.push(ch);
    d.playlist.clips.push({ id: uid(), track, kind: "audio", ref: ch.id, start, len: (buf.duration * Number(d.bpm)) / 60, off: 0 });
    d.mode = "song";
  });
}

/* ================================================================== PIANO ROLL */
const PR = { ppb: 64, kh: 14, kw: 54, rh: 22, vh: 70, lo: 12, hi: 119, sel: new Set(), len: 0.5, tool: "draw", clip: null, scrolled: false };
function openPiano() {
  if (!S.selCh) { const c = S.d.channels.find((x) => x.type !== "audio"); if (c) S.selCh = c.id; }
  WM.open("piano", { title: () => `Piano roll · ${Song.channel(S.d, S.selCh)?.name || ""}`, keep: true, x: 200, y: 60, w: 980, h: 520, color: "#FF5A3C", render: renderPiano, onResize: () => drawPiano() });
}
function renderPiano(body) {
  const w = WM.wins.piano;
  w.tools.innerHTML = "";
  const chans = S.d.channels.filter((c) => c.type !== "audio");
  const chSel = h("select", { class: "tsel", "aria-label": "Channel", "data-hint": "Channel to edit" }, ...chans.map((c) => h("option", { value: c.id, selected: c.id === S.selCh }, c.name)));
  chSel.addEventListener("change", () => selectChannel(chSel.value));
  const tool = (k, label, key) => h("button", { class: "tbtn sm" + (PR.tool === k ? " on" : ""), "data-hint": `${label} (${key})`, onclick: () => { PR.tool = k; WM.render("piano"); } }, label);
  const lenSel = h("select", { class: "tsel", "aria-label": "Note length", "data-hint": "New note length" }, ...[[4, "1 bar"], [2, "1/2"], [1, "1/4"], [0.5, "1/8"], [0.25, "1/16"], [0.125, "1/32"]].map(([v, l]) => h("option", { value: v, selected: PR.len == v }, l)));
  lenSel.addEventListener("change", () => (PR.len = +lenSel.value));
  w.tools.append(chSel, tool("draw", "Draw", "P"), tool("del", "Delete", "D"), lenSel,
    h("button", { class: "tbtn sm", "data-hint": "Quantize selected notes (or all) to the snap", onclick: quantizeNotes }, "Quantize"),
    h("button", { class: "tbtn sm", "data-hint": "Remove every note of this channel in this pattern", onclick: () => editNotes(() => []) }, "Clear"));
  if (!body.dataset.built) {
    body.dataset.built = "1";
    body.classList.add("pr");
    const cv = h("canvas", { class: "pl-cv" });
    const spacer = h("div", { class: "spacer" });
    const scroller = h("div", { class: "scroller" }, spacer);
    const area = h("div", { class: "pl-area" }, cv, scroller);
    body.append(area);
    scroller.addEventListener("scroll", () => drawPiano());
    scroller.addEventListener("pointerdown", prDown);
    scroller.addEventListener("contextmenu", (e) => e.preventDefault());
    scroller.addEventListener("pointermove", (e) => { const p = prPos(e); scroller.style.cursor = p.note && p.edge ? "ew-resize" : p.note ? "move" : "default"; });
    scroller.addEventListener("wheel", (e) => { if (e.ctrlKey) { e.preventDefault(); PR.ppb = clamp(PR.ppb * (e.deltaY < 0 ? 1.15 : 0.87), 12, 400); drawPiano(); } }, { passive: false });
    Object.assign(PR, { cv, spacer, scroller, area });
    new ResizeObserver(() => drawPiano()).observe(area);
  }
  PR.sel = new Set([...PR.sel].filter((id) => prNotes().some((n) => n.id === id)));
  drawPiano();
  if (!PR.scrolled) { PR.scrolled = true; requestAnimationFrame(() => { PR.scroller.scrollTop = (PR.hi - 76) * PR.kh; drawPiano(); }); }
}
function prCell(d = S.d) { const p = Song.pattern(d); return p.data[S.selCh] || { steps: [], notes: [] }; }
function prNotes(d = S.d) { const c = prCell(d); (c.notes || []).forEach((n) => { if (!n.id) n.id = uid(); }); return c.notes || []; }
function editNotes(fn, quiet) {
  const apply = (d) => { const p = Song.pattern(d); const c = p.data[S.selCh] || (p.data[S.selCh] = { steps: [], notes: [] }); c.notes = fn((c.notes || []).map((n) => ({ ...n, id: n.id || uid() }))); };
  if (quiet) editQuiet(apply, true); else edit(apply);
  drawPiano();
}
function prPos(e) {
  const r = PR.scroller.getBoundingClientRect();
  const vx = e.clientX - r.left, vy = e.clientY - r.top;
  const sx = PR.scroller.scrollLeft, sy = PR.scroller.scrollTop;
  const vhTop = PR.area.clientHeight - PR.vh;
  const beat = (vx - PR.kw + sx) / PR.ppb;
  const pitch = PR.hi - Math.floor((vy - PR.rh + sy) / PR.kh);
  const zone = vx < PR.kw ? "keys" : vy < PR.rh ? "ruler" : vy > vhTop ? "vel" : "grid";
  let note = null, edge = false;
  if (zone === "grid") for (const n of prNotes()) if (n.p === pitch && beat >= n.s && beat < n.s + n.d) { note = n; edge = (n.s + n.d - beat) * PR.ppb < 7; }
  return { vx, vy, beat, pitch, zone, note, edge, vhTop };
}
function drawPiano() {
  if (!PR.cv || !WM.isOpen("piano")) return;
  const d = S.d, ar = PR.area, vw = ar.clientWidth, vh = ar.clientHeight;
  const notes = prNotes(), pat = Song.pattern(d), PLn = Song.patternBeats(d, pat), sg = sig(d);
  const totalB = Math.max(PLn + sg * 4, Math.ceil((vw - PR.kw) / PR.ppb) + 4);
  PR.spacer.style.width = PR.kw + totalB * PR.ppb + "px";
  PR.spacer.style.height = PR.rh + (PR.hi - PR.lo + 1) * PR.kh + PR.vh + "px";
  const g = fitCanvas(PR.cv, vw, vh);
  const sx = PR.scroller.scrollLeft, sy = PR.scroller.scrollTop, kw = PR.kw, kh = PR.kh, rh = PR.rh, ppb = PR.ppb, velTop = vh - PR.vh;
  const ch = Song.channel(d, S.selCh), color = ch?.color || "#FF5A3C";
  g.fillStyle = "#1A1D23"; g.fillRect(0, 0, vw, vh);
  g.save(); g.beginPath(); g.rect(kw, rh, vw - kw, velTop - rh); g.clip();
  for (let p = PR.lo; p <= PR.hi; p++) { const y = rh + (PR.hi - p) * kh - sy; if (y > velTop || y + kh < rh) continue; g.fillStyle = isBlack(p) ? "#1D2026" : "#252930"; g.fillRect(kw, y, vw, kh); g.fillStyle = p % 12 === 0 ? "#343842" : "#1A1D22"; g.fillRect(kw, y + kh - 1, vw, 1); }
  const q = S.snap || 0.25;
  for (let b = Math.floor(sx / ppb / q) * q; b * ppb < sx + vw; b += q) { const x = kw + b * ppb - sx; g.fillStyle = Math.abs(b % sg) < 1e-6 ? "#454A55" : Math.abs(b % 1) < 1e-6 ? "#30343D" : "#252830"; g.fillRect(Math.round(x), rh, 1, velTop); }
  g.fillStyle = "#0E0F1388"; g.fillRect(kw + PLn * ppb - sx, rh, vw, velTop);
  for (const n of notes) {
    const x = kw + n.s * ppb - sx, y = rh + (PR.hi - n.p) * kh - sy, w = n.d * ppb;
    if (x > vw || x + w < kw || y > velTop || y + kh < rh) continue;
    const sel = PR.sel.has(n.id);
    const grd = g.createLinearGradient(0, y, 0, y + kh); grd.addColorStop(0, sel ? "#FFFFFF" : color); grd.addColorStop(1, sel ? "#E0DED8" : shade(color, -30));
    g.fillStyle = grd; roundRect(g, x + 0.5, y + 1, Math.max(3, w - 1), kh - 2, 3); g.fill();
    g.strokeStyle = "#0E0F13AA"; g.lineWidth = 1; g.stroke();
    if (w > 28 && kh >= 12) { g.fillStyle = "#0E0F13"; g.font = "9px Inter, sans-serif"; g.fillText(noteName(n.p), x + 4, y + kh - 3.5); }
  }
  if (d.mode !== "song") { const px = kw + E.position() * ppb - sx; g.fillStyle = "#F3F1EC"; g.fillRect(Math.round(px), rh, 2, velTop); }
  if (PR.box) { g.strokeStyle = "#F3F1EC"; g.setLineDash([4, 3]); g.strokeRect(PR.box.x0, PR.box.y0, PR.box.x1 - PR.box.x0, PR.box.y1 - PR.box.y0); g.setLineDash([]); }
  g.restore();
  // velocity lane
  g.fillStyle = "#15171C"; g.fillRect(kw, velTop, vw, PR.vh);
  g.fillStyle = "#2A2E36"; g.fillRect(0, velTop, vw, 1);
  g.save(); g.beginPath(); g.rect(kw, velTop, vw - kw, PR.vh); g.clip();
  for (const n of notes) { const x = kw + n.s * ppb - sx, hh = ((n.v ?? 100) / 127) * (PR.vh - 10); g.fillStyle = PR.sel.has(n.id) ? "#F3F1EC" : color; g.fillRect(x, vh - hh - 2, 3, hh); g.beginPath(); g.arc(x + 1.5, vh - hh - 2, 3, 0, 7); g.fill(); }
  g.restore();
  // ruler
  g.fillStyle = "#2A2E36"; g.fillRect(kw, 0, vw, rh); g.fillStyle = "#A6A9B4"; g.font = "11px JetBrains Mono, monospace";
  for (let b = Math.floor(sx / ppb / sg) * sg; b * ppb < sx + vw; b += sg) { const x = kw + b * ppb - sx; if (x < kw) continue; g.fillText(String(b / sg + 1), x + 3, 15); g.fillRect(Math.round(x), 16, 1, 6); }
  // keys
  g.save(); g.beginPath(); g.rect(0, rh, kw, velTop - rh); g.clip();
  for (let p = PR.lo; p <= PR.hi; p++) {
    const y = rh + (PR.hi - p) * kh - sy; if (y > velTop || y + kh < rh) continue;
    const pressed = S.pressed && S.pressed.has(p);
    g.fillStyle = pressed ? color : isBlack(p) ? "#16181D" : "#E8E6E0"; g.fillRect(0, y, isBlack(p) ? kw * 0.62 : kw, kh - 1);
    if (isBlack(p)) { g.fillStyle = "#E8E6E0"; g.fillRect(kw * 0.62, y, kw * 0.38, kh - 1); }
    if (p % 12 === 0) { g.fillStyle = "#0E0F13"; g.font = "9px Inter, sans-serif"; g.fillText(noteName(p), kw - 24, y + kh - 3); }
  }
  g.restore();
  g.fillStyle = "#2A2E36"; g.fillRect(0, 0, kw, rh); g.fillRect(0, velTop, kw, PR.vh);
  g.fillStyle = "#A6A9B4"; g.font = "10px Inter, sans-serif"; g.fillText("Velocity", 6, velTop + 16);
}
function shade(hex, amt) { const n = parseInt(hex.slice(1), 16); const c = (v) => clamp(v + amt, 0, 255); return `rgb(${c(n >> 16)},${c((n >> 8) & 255)},${c(n & 255)})`; }
function prDown(e) {
  const p = prPos(e);
  PR.scroller.focus?.();
  if (p.zone === "keys") { if (p.pitch >= PR.lo && p.pitch <= PR.hi) { E.keyOn(S.selCh, p.pitch, 100); const up = () => { E.keyOff(S.selCh, p.pitch); window.removeEventListener("pointerup", up); }; window.addEventListener("pointerup", up); } return; }
  if (p.zone === "ruler") { if (S.d.mode !== "pat") edit((d) => (d.mode = "pat")); E.seek(Math.max(0, Math.floor(p.beat))); return; }
  if (p.zone === "vel") { prVelDrag(e); return; }
  const q = S.snap || 0.25;
  if (e.button === 2 || PR.tool === "del") {
    const del = (pp) => { if (pp.note) editNotes((ns) => ns.filter((n) => n.id !== pp.note.id), true); };
    del(p);
    const mv = (ev) => del(prPos(ev));
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); commit(); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
    return;
  }
  if (e.ctrlKey && !p.note) {   // box select
    const r = PR.scroller.getBoundingClientRect();
    PR.box = { x0: p.vx, y0: p.vy, x1: p.vx, y1: p.vy };
    const mv = (ev) => { PR.box.x1 = ev.clientX - r.left; PR.box.y1 = ev.clientY - r.top; drawPiano(); };
    const up = (ev) => {
      window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up);
      const a = prPos({ clientX: r.left + Math.min(PR.box.x0, PR.box.x1), clientY: r.top + Math.min(PR.box.y0, PR.box.y1) });
      const b = prPos({ clientX: r.left + Math.max(PR.box.x0, PR.box.x1), clientY: r.top + Math.max(PR.box.y0, PR.box.y1) });
      PR.sel = new Set(prNotes().filter((n) => n.s + n.d > a.beat && n.s < b.beat && n.p <= a.pitch && n.p >= b.pitch).map((n) => n.id));
      PR.box = null; drawPiano();
    };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
    return;
  }
  let target = p.note;
  if (!target) {
    if (p.pitch < PR.lo || p.pitch > PR.hi || p.beat < 0) return;
    target = { id: uid(), p: p.pitch, s: Math.max(0, floorTo(p.beat, q)), d: PR.len, v: S.lastVel || 100 };
    editNotes((ns) => [...ns, target], true);
    PR.sel = new Set([target.id]);
    E.preview(S.selCh, target.p);
    // drag to set length
    const mv = (ev) => { const pp = prPos(ev); const len = Math.max(q, Math.ceil((pp.beat - target.s) / q) * q); if (len !== target.d) { target.d = len; editNotes((ns) => ns.map((n) => (n.id === target.id ? { ...n, d: len } : n)), true); } };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); PR.len = target.d; commit(); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
    return;
  }
  if (!PR.sel.has(target.id)) PR.sel = new Set([target.id]);
  const edge = p.edge, b0 = p.beat, p0 = p.pitch;
  const orig = new Map(prNotes().filter((n) => PR.sel.has(n.id)).map((n) => [n.id, { ...n }]));
  if (e.shiftKey && !edge) { const copies = [...orig.values()].map((n) => ({ ...n, id: uid() })); editNotes((ns) => [...ns, ...copies], true); }
  let lastP = p0;
  S.dragging = true;
  const mv = (ev) => {
    const pp = prPos(ev);
    const db = snapTo(pp.beat - b0, q), dp = pp.pitch - p0;
    editNotes((ns) => ns.map((n) => {
      const o = orig.get(n.id); if (!o) return n;
      return edge ? { ...n, d: Math.max(q, snapTo(o.d + (pp.beat - b0), q)) } : { ...n, s: Math.max(0, o.s + db), p: clamp(o.p + dp, PR.lo, PR.hi) };
    }), true);
    if (!edge && pp.pitch !== lastP) { lastP = pp.pitch; E.preview(S.selCh, clamp(target.p + (pp.pitch - p0), 0, 127)); }
  };
  const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); S.dragging = false; const n = prNotes().find((x) => x.id === target.id); if (n) { PR.len = n.d; S.lastVel = n.v; } commit(); };
  window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
}
function prVelDrag(e) {
  const set = (ev) => {
    const p = prPos(ev);
    const v = clamp(Math.round(((PR.area.clientHeight - p.vy - 2) / (PR.vh - 10)) * 127), 1, 127);
    const near = prNotes().filter((n) => Math.abs(n.s - p.beat) * PR.ppb < 6 || (PR.sel.has(n.id) && PR.sel.size > 1 && ev.altKey));
    if (near.length) { const ids = new Set(near.map((n) => n.id)); editNotes((ns) => ns.map((n) => (ids.has(n.id) ? { ...n, v } : n)), true); S.lastVel = v; UI.hint(`Velocity ${v}`); }
  };
  set(e);
  const up = () => { window.removeEventListener("pointermove", set); window.removeEventListener("pointerup", up); commit(); };
  window.addEventListener("pointermove", set); window.addEventListener("pointerup", up);
}
function quantizeNotes() { const q = S.snap || 0.25; editNotes((ns) => ns.map((n) => (PR.sel.size && !PR.sel.has(n.id) ? n : { ...n, s: Math.max(0, snapTo(n.s, q)) }))); }
function prKey(e) {
  if (!WM.isOpen("piano") || WM.focused !== "piano") return false;
  const k = e.key;
  if ((e.ctrlKey || e.metaKey) && k.toLowerCase() === "a") { PR.sel = new Set(prNotes().map((n) => n.id)); drawPiano(); return true; }
  if ((e.ctrlKey || e.metaKey) && k.toLowerCase() === "c") { S.noteClip = prNotes().filter((n) => PR.sel.has(n.id)).map((n) => ({ ...n })); toast(`${S.noteClip.length} notes copied`); return true; }
  if ((e.ctrlKey || e.metaKey) && k.toLowerCase() === "v" && S.noteClip?.length) {
    const min = Math.min(...S.noteClip.map((n) => n.s)), at = E.playing ? floorTo(E.position(), S.snap || 0.25) : Math.max(...prNotes().map((n) => n.s + n.d), 0);
    const add = S.noteClip.map((n) => ({ ...n, id: uid(), s: n.s - min + at }));
    editNotes((ns) => [...ns, ...add]); PR.sel = new Set(add.map((n) => n.id)); return true;
  }
  if (k === "Delete" || k === "Backspace") { if (PR.sel.size) { editNotes((ns) => ns.filter((n) => !PR.sel.has(n.id))); PR.sel.clear(); } return true; }
  if (PR.sel.size && (k === "ArrowUp" || k === "ArrowDown")) { const dp = (k === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 12 : 1); editNotes((ns) => ns.map((n) => (PR.sel.has(n.id) ? { ...n, p: clamp(n.p + dp, 0, 127) } : n))); return true; }
  if (PR.sel.size && (k === "ArrowLeft" || k === "ArrowRight")) { const db = (k === "ArrowRight" ? 1 : -1) * (S.snap || 0.25); editNotes((ns) => ns.map((n) => (PR.sel.has(n.id) ? { ...n, s: Math.max(0, n.s + db) } : n))); return true; }
  return false;
}

/* ================================================================== MIXER */
function openMixer() { WM.open("mixer", { title: "Mixer", keep: true, x: 120, y: 120, w: 1040, h: 430, color: "#E8B04B", render: renderMixer }); }
function renderMixer(body) {
  const d = S.d;
  body.innerHTML = "";
  body.classList.add("mixer");
  if (S.selInsert == null || S.selInsert >= d.mixer.length) S.selInsert = 0;
  const strips = h("div", { class: "strips" });
  d.mixer.forEach((m, i) => {
    const sel = S.selInsert === i;
    const feeds = d.channels.filter((c) => (c.insert ?? 0) === i).length;
    const meter = h("canvas", { class: "meter", "data-ins": i, width: 14, height: 150 });
    const s = h("div", { class: "strip" + (sel ? " sel" : "") + (i === 0 ? " master" : "") + (m.mute ? " muted" : ""), onclick: () => { S.selInsert = i; renderMixer(body); } },
      h("div", { class: "snum" }, i === 0 ? "M" : String(i)),
      h("div", { class: "sname", title: m.name, ondblclick: async () => { const n = await ask("Rename mixer track", m.name); if (n) edit((dd) => (dd.mixer[i].name = n)); } }, m.name),
      h("div", { class: "srow" }, led(!m.mute, () => edit((dd) => (dd.mixer[i].mute = !m.mute)), "Mute"), i ? h("button", { class: "solo" + (m.solo ? " on" : ""), "data-hint": "Solo", onclick: (e) => { e.stopPropagation(); edit((dd) => (dd.mixer[i].solo = !m.solo)); } }, "S") : null),
      knob({ size: 28, label: "Pan", min: -1, max: 1, def: 0, value: m.pan || 0, bipolar: true, fmt: (v) => (Math.abs(v) < 0.01 ? "Center" : v < 0 ? Math.round(-v * 100) + "% left" : Math.round(v * 100) + "% right"), onInput: (v) => editQuiet((dd) => (dd.mixer[i].pan = v)), onChange: commit }),
      h("div", { class: "fwrap" }, meter, fader({ min: -60, max: 6, def: 0, value: m.vol_db || 0, height: 150, label: `${m.name} volume`, onInput: (v) => editQuiet((dd) => (dd.mixer[i].vol_db = v)), onChange: commit })),
      h("div", { class: "sdb" }, (m.vol_db > 0 ? "+" : "") + (m.vol_db || 0).toFixed(1)),
      h("div", { class: "sfx" + (m.fx.length ? " has" : "") }, m.fx.length ? `${m.fx.length} FX` : "–"),
      i ? h("button", { class: "route", "data-hint": "Send this track to…", onclick: (e) => { e.stopPropagation(); Menu.at(e.currentTarget, d.mixer.map((x, j) => j !== i && { label: j === 0 ? "Master" : `${j} · ${x.name}`, checked: (m.route || 0) === j, on: () => edit((dd) => (dd.mixer[i].route = j)) })); } }, "→ " + ((m.route || 0) === 0 ? "M" : m.route)) : h("div", { class: "route ghost" }, "OUT"),
      feeds ? h("div", { class: "feeds" }, `${feeds} ch`) : null);
    s.addEventListener("dragover", (e) => e.preventDefault());
    s.addEventListener("drop", (e) => { e.preventDefault(); const dd = dragData(e); if (dd && (dd.kind === "fx" || dd.kind === "vstfx")) addFx(i, dd.kind === "fx" ? { type: dd.type } : { type: "vst", p: dd.p }); });
    strips.append(s);
  });
  strips.append(h("button", { class: "strip add", "data-hint": "Add a mixer track", onclick: () => edit((dd) => dd.mixer.push(newInsert(dd.mixer.length))) }, "+"));
  // FX rack for the selected insert
  const m = d.mixer[S.selInsert];
  const slots = h("div", { class: "slots" });
  for (let k = 0; k < Math.max(8, m.fx.length + 1); k++) {
    const f = m.fx[k];
    if (!f) { slots.append(h("button", { class: "slot empty", "data-hint": "Add an effect", onclick: (e) => Menu.at(e.currentTarget, fxMenu(S.selInsert, k)) }, h("span", {}, `Slot ${k + 1}`), h("span", { class: "muted" }, "+"))); continue; }
    const name = f.type === "vst" ? f.name : EFFECTS[f.type]?.label || f.type;
    slots.append(h("div", { class: "slot" + (f.enabled === false ? " off" : ""), oncontextmenu: (e) => { e.preventDefault(); slotMenu(S.selInsert, f, e.clientX, e.clientY); } },
      led(f.enabled !== false, () => edit((dd) => { const x = dd.mixer[S.selInsert].fx.find((y) => y.id === f.id); x.enabled = x.enabled === false; }), "Enable / bypass"),
      h("button", { class: "slotname", "data-hint": "Open · right-click for options", onclick: () => openFx(S.selInsert, f.id) }, name),
      h("button", { class: "wbtn", "aria-label": "Effect options", onclick: (e) => slotMenu(S.selInsert, f, e.clientX, e.clientY) }, "▾")));
  }
  const panel = h("div", { class: "fxpanel" }, h("div", { class: "fxhead" }, h("b", {}, S.selInsert === 0 ? "Master" : `${S.selInsert} · ${m.name}`),
    h("button", { class: "tbtn sm" + (m.armed ? " on rec" : ""), "data-hint": "Record your microphone into this mixer track (arm, then press Record and Play)", onclick: () => edit((dd) => { dd.mixer.forEach((x) => (x.armed = false)); dd.mixer[S.selInsert].armed = !m.armed; }) }, "🎙 Arm")),
    slots, m.fx.some((f) => f.type === "vst") ? h("small", { class: "muted" }, "Tracks with VST effects are processed by the engine a moment after each change.") : null);
  body.append(strips, panel);
}
function fxMenu(insert, index) {
  return [{ header: "Built-in" }, ...Object.entries(EFFECTS).map(([k, v]) => ({ label: v.label, on: () => addFx(insert, { type: k }, index) })),
    "-", { header: "VST3" }, ...S.plugins.filter((p) => !p.is_instrument).map((p) => ({ label: p.name, on: () => addFx(insert, { type: "vst", p }, index) })),
    { label: "Get free plugins…", on: () => openSettings("plugins") }];
}
function slotMenu(insert, f, x, y) {
  Menu.open([{ label: "Open", on: () => openFx(insert, f.id) }, { label: "Replace", sub: fxMenu(insert, null).map((it) => it.on ? { ...it, on: () => { removeFx(insert, f.id); it.on(); } } : it) },
    { label: "Move up", on: () => moveFx(insert, f.id, -1) }, { label: "Move down", on: () => moveFx(insert, f.id, 1) }, "-", { label: "Remove", on: () => removeFx(insert, f.id) }], x, y);
}
function addFx(insert, o, index) {
  let id;
  edit((d) => {
    while (insert >= d.mixer.length) d.mixer.push(newInsert(d.mixer.length));
    const f = o.type === "vst" ? { id: uid(), type: "vst", path: o.p.path, plugin_name: o.p.plugin_name || "", name: o.p.name, state: null, enabled: true }
      : { id: uid(), type: o.type, params: { ...fxDefaults(o.type), ...(o.type === "ducker" ? { source: d.channels.find((c) => /vocal|vox|voice|rec/i.test(c.name))?.insert || 1 } : {}) }, enabled: true };
    const fx = d.mixer[insert].fx;
    if (index == null || index > fx.length) fx.push(f); else fx.splice(index, 0, f);
    id = f.id;
  });
  S.selInsert = insert;
  if (!WM.isOpen("mixer")) openMixer();
  openFx(insert, id);
}
function removeFx(insert, id) { WM.close(`fx:${insert}:${id}`); edit((d) => (d.mixer[insert].fx = d.mixer[insert].fx.filter((f) => f.id !== id))); }
function moveFx(insert, id, dir) { edit((d) => { const fx = d.mixer[insert].fx; const i = fx.findIndex((f) => f.id === id), j = i + dir; if (j < 0 || j >= fx.length) return; [fx[i], fx[j]] = [fx[j], fx[i]]; }); }

/* ================================================================== PARAMETER PANELS */
function paramPanel(defs, values, onSet, opts = {}) {
  const groups = {};
  for (const df of defs) (groups[df.group || ""] = groups[df.group || ""] || []).push(df);
  const wrap = h("div", { class: "pgroups" });
  for (const [g, list] of Object.entries(groups)) {
    const box = h("div", { class: "pgroup" }, g ? h("div", { class: "pg-title" }, g) : null);
    const row = h("div", { class: "pg-knobs" });
    for (const df of list) {
      const v = values[df.k] ?? df.def;
      if (df.kind === "select") {
        const sel = h("select", { class: "psel", "aria-label": df.label }, ...df.opts.map((o, i) => h("option", { value: i, selected: o === v }, df.labels ? df.labels[i] : o)));
        sel.addEventListener("change", () => onSet(df.k, df.opts[+sel.value], true));
        row.append(h("label", { class: "pfield" }, h("span", { class: "k-label" }, df.label), sel));
      } else if (df.kind === "toggle") {
        row.append(h("label", { class: "pfield toggle" }, led(!!v, () => onSet(df.k, v ? 0 : 1, true), df.label), h("span", { class: "k-label" }, df.label)));
      } else if (df.kind === "insert") {
        const sel = h("select", { class: "psel", "aria-label": df.label }, ...S.d.mixer.map((m, i) => h("option", { value: i, selected: Number(v) === i }, i === 0 ? "Master" : `${i} · ${m.name}`)));
        sel.addEventListener("change", () => onSet(df.k, +sel.value, true));
        row.append(h("label", { class: "pfield" }, h("span", { class: "k-label" }, df.label), sel));
      } else {
        row.append(knob({ ...df, value: v, size: opts.size || 40, showValue: true, onInput: (x) => onSet(df.k, x, false), onChange: (x) => onSet(df.k, x, true) }));
      }
    }
    box.append(row);
    if (opts.extra && opts.extra[g]) box.append(opts.extra[g]());
    wrap.append(box);
  }
  return wrap;
}

/* ================================================================== INSTRUMENT WINDOW */
function openChannel(id) {
  const ch = Song.channel(S.d, id);
  if (!ch) return;
  selectChannel(id);
  if (ch.type === "audio") { toast(`${ch.name} is an audio clip. Edit it in the playlist; its level is on mixer track ${ch.insert}.`); return; }
  WM.open("ch:" + id, { title: () => { const c = Song.channel(S.d, id); return c ? `${c.name} · ${c.type === "vst" ? "VST3" : INSTRUMENTS[c.type === "sampler" ? "sampler" : c.synth]?.label}` : ""; },
    x: 280, y: 70, w: 720, h: 520, color: ch.color, render: (b) => renderChannel(b, id), onClose: () => { if (S.scopes) delete S.scopes["ch:" + id]; } });
}
function renderChannel(body, id) {
  const d = S.d, ch = Song.channel(d, id);
  if (!ch) { WM.close("ch:" + id); return; }
  body.innerHTML = "";
  body.classList.add("chwin");
  const type = ch.type === "sampler" ? "sampler" : ch.synth;
  const head = h("div", { class: "chhead" },
    knob({ size: 30, label: "Volume", min: 0, max: 1.25, def: 0.78, value: ch.vol ?? 0.78, fmt: (v) => Math.round(v * 100) + "%", showValue: true, onInput: (v) => editQuiet((dd) => (Song.channel(dd, id).vol = v)), onChange: commit }),
    knob({ size: 30, label: "Pan", min: -1, max: 1, def: 0, value: ch.pan || 0, bipolar: true, showValue: true, fmt: (v) => (Math.abs(v) < 0.01 ? "C" : (v < 0 ? "L" : "R") + Math.round(Math.abs(v) * 100)), onInput: (v) => editQuiet((dd) => (Song.channel(dd, id).pan = v)), onChange: commit }),
    h("label", { class: "pfield" }, h("span", { class: "k-label" }, "Mixer"), (() => { const s = h("select", { class: "psel", "aria-label": "Mixer track" }, ...d.mixer.map((m, i) => h("option", { value: i, selected: ch.insert === i }, i ? `${i} · ${m.name}` : "Master"))); s.addEventListener("change", () => edit((dd) => (Song.channel(dd, id).insert = +s.value))); return s; })()),
    h("label", { class: "pfield" }, h("span", { class: "k-label" }, "Root note"), (() => { const s = h("select", { class: "psel", "aria-label": "Root note" }, ...Array.from({ length: 49 }, (_, i) => 36 + i).map((p) => h("option", { value: p, selected: (ch.root || 60) === p }, noteName(p)))); s.addEventListener("change", () => edit((dd) => (Song.channel(dd, id).root = +s.value))); return s; })()),
    h("div", { class: "spacer" }),
    h("button", { class: "btn", "data-hint": "Open the piano roll for this channel (F7)", onclick: () => { selectChannel(id); openPiano(); } }, "Piano roll"));
  body.append(head);
  const scope = h("canvas", { class: "scope", "data-hint": "Oscilloscope and spectrum of this channel" });
  (S.scopes = S.scopes || {})["ch:" + id] = { cv: scope, an: () => E.G.chans[id]?.an, color: ch.color };
  if (ch.type === "vst") { body.append(scope); renderVstPanel(body, ch, id); body.append(pianoKeys(id)); return; }
  const cls = INSTRUMENTS[type].cls;
  const presets = Object.keys(cls.PRESETS);
  const user = userPresets(type);
  const presetSel = h("select", { class: "psel wide", "aria-label": "Preset" }, h("option", { value: "" }, "(custom)"), ...presets.map((p) => h("option", { value: p, selected: ch.preset === p && !Object.keys(ch.params || {}).length }, p)),
    user.length ? h("optgroup", { label: "My presets" }, ...user.map((u) => h("option", { value: "user:" + u.name }, u.name))) : null);
  const applyPreset = (v) => edit((dd) => { const c = Song.channel(dd, id); if (v.startsWith("user:")) { const u = user.find((x) => "user:" + x.name === v); c.preset = ""; c.params = { ...u.params }; } else { c.preset = v; c.params = {}; } });
  presetSel.addEventListener("change", () => applyPreset(presetSel.value));
  const cycle = (dir) => { const all = presets; const i = all.indexOf(ch.preset); applyPreset(all[(i + dir + all.length) % all.length]); };
  const bar = h("div", { class: "presetbar" }, h("span", { class: "k-label" }, "Preset"), h("button", { class: "tbtn sm", "aria-label": "Previous preset", onclick: () => cycle(-1) }, "◀"), presetSel, h("button", { class: "tbtn sm", "aria-label": "Next preset", onclick: () => cycle(1) }, "▶"),
    h("button", { class: "tbtn sm", "data-hint": "Save these settings as your own preset", onclick: async () => { const n = await ask("Save preset as", ch.name); if (n) { saveUserPreset(type, n, resolveParams(type, ch.preset, ch.params)); WM.render("ch:" + id); toast("Preset saved."); } } }, "Save"));
  body.append(bar);
  const top = h("div", { class: "vizrow" }, scope);
  if (type === "sampler") top.append(sampleView(ch, id));
  else top.append(envView(resolveParams(type, ch.preset, ch.params)));
  body.append(top);
  const values = resolveParams(type, ch.preset, ch.params);
  body.append(paramPanel(cls.DEFS, values, (k, v, done) => {
    const f = (dd) => { const c = Song.channel(dd, id); c.params = { ...(c.params || {}), [k]: v }; };
    if (done) { edit(f, { skip: "ch:" + id }); const ev = $(".envview", body); if (ev) ev.replaceWith(envView(resolveParams(type, Song.channel(S.d, id).preset, Song.channel(S.d, id).params))); }
    else editQuiet(f);
  }));
  body.append(pianoKeys(id));
}
function userPresets(type) { try { return JSON.parse(localStorage.getItem("presets:" + type)) || []; } catch (e) { return []; } }
function saveUserPreset(type, name, params) { const l = userPresets(type).filter((x) => x.name !== name); l.push({ name, params }); localStorage.setItem("presets:" + type, JSON.stringify(l)); }
function envView(p) {
  const a = p.a_attack ?? p.attack ?? (p.decay != null ? 0.003 : null), dcy = p.a_decay ?? p.decay, s = p.a_sustain ?? p.sustain ?? 0, r = p.a_release ?? p.release ?? 0.08;
  const cv = h("canvas", { class: "envview", "data-hint": "Amplitude envelope" });
  requestAnimationFrame(() => {
    if (!cv.isConnected) return;
    const w = cv.clientWidth, hh = cv.clientHeight, g = fitCanvas(cv, w, hh);
    g.fillStyle = "#12141A"; g.fillRect(0, 0, w, hh);
    if (a == null) { g.fillStyle = "#A6A9B4"; g.font = "11px Inter"; g.fillText("No envelope", 10, 20); return; }
    const tot = a + (dcy ?? 0.3) + 0.4 + (r ?? 0.3), sx = (w - 16) / tot, base = hh - 10, top = 12;
    const sus = s ?? 0;
    g.beginPath(); g.moveTo(8, base); let x = 8 + a * sx; g.lineTo(x, top); x += (dcy ?? 0.3) * sx; g.lineTo(x, base - (base - top) * sus); x += 0.4 * sx; g.lineTo(x, base - (base - top) * sus); x += (r ?? 0.3) * sx; g.lineTo(x, base);
    const grd = g.createLinearGradient(0, top, 0, base); grd.addColorStop(0, "#FF5A3C66"); grd.addColorStop(1, "#FF5A3C08");
    g.fillStyle = grd; g.fill(); g.strokeStyle = "#FF5A3C"; g.lineWidth = 2; g.stroke();
    g.fillStyle = "#A6A9B4"; g.font = "10px Inter"; g.fillText("A  D  S  R", 10, 12);
  });
  return cv;
}
function sampleView(ch, id) {
  const cv = h("canvas", { class: "envview", "data-hint": "The loaded sample. Drop a file here to replace it." });
  const box = h("div", { class: "samplebox" }, cv, h("div", { class: "row" },
    h("button", { class: "btn", onclick: async () => { const [f] = await pickFile("audio/*"); if (!f) return; const fd = new FormData(); fd.append("file", f); const r = await api("POST", "/api/media/upload", null, fd); edit((dd) => { const c = Song.channel(dd, id); c.sample = r.src; c.name = r.name; }); } }, "Load sample…"),
    h("span", { class: "muted ell" }, (ch.sample || "No sample").split("/").pop())));
  box.addEventListener("dragover", (e) => e.preventDefault());
  box.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); const m = dragData(e); if (m?.kind === "sample") edit((dd) => { Song.channel(dd, id).sample = m.src; }); });
  loadSample(ch.sample).then((buf) => {
    if (!cv.isConnected) return;
    const w = cv.clientWidth, hh = cv.clientHeight, g = fitCanvas(cv, w, hh);
    g.fillStyle = "#12141A"; g.fillRect(0, 0, w, hh);
    if (!buf) return;
    const pk = peaksOf(buf), n = pk.pk.length;
    g.fillStyle = ch.color;
    for (let x = 0; x < w; x++) { const v = pk.pk[Math.floor((x / w) * n)] || 0; g.fillRect(x, hh / 2 - (v * hh) / 2, 1, Math.max(1, v * hh)); }
    const st = (resolveParams("sampler", ch.preset, ch.params).start || 0) * w;
    g.fillStyle = "#F3F1EC"; g.fillRect(st, 0, 2, hh);
  });
  return box;
}
function pianoKeys(chId, lo = 48, hi = 84) {
  const el = h("div", { class: "pkeys", "data-hint": "Click to play · the computer keyboard plays the selected channel (Ctrl+T)" });
  const whites = [];
  for (let p = lo; p <= hi; p++) if (!isBlack(p)) whites.push(p);
  const ww = 100 / whites.length;
  whites.forEach((p, i) => el.append(h("div", { class: "pk-w", "data-p": p, style: { left: i * ww + "%", width: ww + "%" } }, p % 12 === 0 ? h("span", {}, noteName(p)) : null)));
  for (let p = lo; p <= hi; p++) if (isBlack(p)) { const i = whites.indexOf(p - 1); el.append(h("div", { class: "pk-b", "data-p": p, style: { left: (i + 1) * ww - ww * 0.3 + "%", width: ww * 0.6 + "%" } })); }
  el.addEventListener("pointerdown", (e) => {
    const k = e.target.closest("[data-p]"); if (!k) return;
    e.preventDefault();
    let cur = +k.dataset.p; E.keyOn(chId, cur, 100); k.classList.add("down");
    const mv = (ev) => { const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".pkeys [data-p]"); if (t && +t.dataset.p !== cur) { E.keyOff(chId, cur); $$(".down", el).forEach((x) => x.classList.remove("down")); cur = +t.dataset.p; E.keyOn(chId, cur, 100); t.classList.add("down"); } };
    const up = () => { E.keyOff(chId, cur); $$(".down", el).forEach((x) => x.classList.remove("down")); window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  });
  return el;
}
function markKeys() { for (const k of $$(".pkeys [data-p]")) k.classList.toggle("down", !!S.pressed?.has(+k.dataset.p)); }

/* ---- VST channel / VST effect panels */
function renderVstPanel(body, item, key, isFx) {
  const bar = h("div", { class: "presetbar" },
    h("b", {}, item.name || item.path.split(/[\\/]/).pop()),
    h("span", { class: "muted ell" }, item.path),
    h("div", { class: "spacer" }),
    h("button", { class: "btn primary", "data-hint": "Open the plugin's own window. Close it to save your changes.", onclick: () => api("POST", "/api/vst/editor", { key, path: item.path, plugin_name: item.plugin_name, state: item.state }).then((r) => toast(r.message)).catch((e) => toast(e.message, true)) }, "Show plugin window"));
  const search = h("input", { type: "search", placeholder: "Filter parameters…", class: "psearch", "aria-label": "Filter parameters" });
  const grid = h("div", { class: "vstgrid" }, h("p", { class: "muted" }, "Loading parameters…"));
  body.append(bar, h("div", { class: "row" }, search, h("small", { class: "muted" }, isFx ? "" : "Play with the computer keyboard (Ctrl+T) or the keys below. The sound plays through the engine.")), grid);
  let all = [];
  const show = () => {
    grid.innerHTML = "";
    const q = search.value.toLowerCase();
    const list = all.filter((p) => !q || p.label.toLowerCase().includes(q) || p.name.toLowerCase().includes(q)).slice(0, 64);
    if (!list.length) grid.append(h("p", { class: "muted" }, all.length ? "No match." : "This plugin exposes no parameters. Use its window."));
    for (const p of list) {
      const out = h("span", { class: "k-val" }, p.text);
      const k = knob({ size: 40, label: p.label.slice(0, 16), min: 0, max: 1, def: p.raw, value: p.raw, fmt: () => out.textContent,
        onChange: (v) => api("POST", "/api/vst/param", { key, path: item.path, plugin_name: item.plugin_name, state: item.state, name: p.name, raw: v }).then((r) => {
          out.textContent = r.text || v.toFixed(2); p.raw = v;
          if (isFx) edit((dd) => { const f = dd.mixer[isFx.insert].fx.find((x) => x.id === key); f.state = r.state; f.state_rev = Date.now(); }, { skip: "fx:" + isFx.insert + ":" + key });
          else edit((dd) => { const c = Song.channel(dd, key); c.state = r.state; c.state_rev = Date.now(); }, { skip: "ch:" + key });
        }).catch((e) => toast(e.message, true)) });
      k.append(out);
      grid.append(k);
    }
  };
  search.addEventListener("input", show);
  api("POST", "/api/vst/params", { key, path: item.path, plugin_name: item.plugin_name, state: item.state }).then((r) => { all = r; show(); }).catch((e) => { grid.innerHTML = ""; grid.append(h("p", { class: "muted" }, "Could not load the plugin: " + e.message)); });
}

/* ================================================================== EFFECT WINDOW */
function openFx(insert, fxId) {
  const f = S.d.mixer[insert]?.fx.find((x) => x.id === fxId);
  if (!f) return;
  const wid = `fx:${insert}:${fxId}`;
  WM.open(wid, { title: () => { const x = S.d.mixer[insert]?.fx.find((y) => y.id === fxId); return x ? `${x.type === "vst" ? x.name : EFFECTS[x.type].label} · ${insert === 0 ? "Master" : "Insert " + insert}` : ""; },
    x: 360, y: 120, w: 560, h: f.type === "vst" ? 460 : 380, color: "#C98BFF", render: (b) => renderFx(b, insert, fxId), onClose: () => { if (S.scopes) delete S.scopes[wid]; } });
}
function renderFx(body, insert, fxId) {
  const wid = `fx:${insert}:${fxId}`;
  const f = S.d.mixer[insert]?.fx.find((x) => x.id === fxId);
  if (!f) { WM.close(wid); return; }
  body.innerHTML = "";
  body.classList.add("fxwin");
  body.append(h("div", { class: "presetbar" }, led(f.enabled !== false, () => edit((d) => { const x = d.mixer[insert].fx.find((y) => y.id === fxId); x.enabled = x.enabled === false; }), "Enable / bypass"),
    h("b", {}, f.type === "vst" ? f.name : EFFECTS[f.type].label), h("span", { class: "muted" }, f.type === "vst" ? "VST3 effect" : EFFECTS[f.type].about), h("div", { class: "spacer" }),
    h("button", { class: "btn", onclick: () => removeFx(insert, fxId) }, "Remove")));
  if (f.type === "vst") { renderVstPanel(body, f, fxId, { insert }); return; }
  const viz = h("canvas", { class: "fxviz" });
  (S.scopes = S.scopes || {})[wid] = { cv: viz, an: () => E.G.ins[insert]?.an, fx: () => E.G.fxObj(insert, fxId), type: f.type, color: "#C98BFF" };
  body.append(viz);
  const values = { ...fxDefaults(f.type), ...(f.params || {}) };
  body.append(paramPanel(EFFECTS[f.type].cls.DEFS, values, (k, v, done) => {
    const fn = (d) => { const x = d.mixer[insert].fx.find((y) => y.id === fxId); x.params = { ...(x.params || {}), [k]: v }; };
    if (done) edit(fn, { skip: wid }); else editQuiet(fn);
  }, { size: 44 }));
}

/* ---- visualizers: oscilloscope + spectrum, EQ curve, gain reduction */
const vizBuf = new Float32Array(2048), vizFreq = new Uint8Array(1024);
const EQF = (() => { const f = new Float32Array(200); for (let i = 0; i < 200; i++) f[i] = 20 * Math.pow(1000, i / 199); return f; })();
function drawScopes() {
  if (!S.scopes) return;
  for (const [id, sc] of Object.entries(S.scopes)) {
    if (!sc.cv.isConnected) { delete S.scopes[id]; continue; }
    const an = sc.an && sc.an();
    const w = sc.cv.clientWidth, hh = sc.cv.clientHeight;
    if (!w || !hh) continue;
    const g = fitCanvas(sc.cv, w, hh);
    const bg = g.createLinearGradient(0, 0, 0, hh); bg.addColorStop(0, "#14171D"); bg.addColorStop(1, "#0E1014");
    g.fillStyle = bg; g.fillRect(0, 0, w, hh);
    g.strokeStyle = "#1F232B"; g.lineWidth = 1;
    for (let i = 1; i < 4; i++) { g.beginPath(); g.moveTo(0, (hh * i) / 4); g.lineTo(w, (hh * i) / 4); g.stroke(); }
    if (!an) continue;
    // spectrum
    an.getByteFrequencyData(vizFreq);
    const xOf = (f) => (Math.log(f / 20) / Math.log(1000)) * w;
    g.beginPath(); g.moveTo(0, hh);
    for (let i = 1; i < vizFreq.length; i++) { const f = (i * 44100) / 2 / vizFreq.length; if (f < 20) continue; g.lineTo(xOf(f), hh - (vizFreq[i] / 255) * hh * 0.95); }
    g.lineTo(w, hh); g.closePath();
    const sg = g.createLinearGradient(0, 0, 0, hh); sg.addColorStop(0, (sc.color || "#FF5A3C") + "66"); sg.addColorStop(1, (sc.color || "#FF5A3C") + "08");
    g.fillStyle = sg; g.fill();
    // EQ / filter curve
    const fx = sc.fx && sc.fx();
    if (fx && fx.response) {
      const mag = fx.response(EQF);
      g.beginPath();
      for (let i = 0; i < EQF.length; i++) { const db = 20 * Math.log10(Math.max(1e-4, mag[i])); const y = hh / 2 - (db / 24) * (hh / 2); i ? g.lineTo(xOf(EQF[i]), y) : g.moveTo(xOf(EQF[i]), y); }
      g.strokeStyle = "#F3F1EC"; g.lineWidth = 2; g.stroke();
      g.fillStyle = "#A6A9B4"; g.font = "10px Inter"; for (const f of [100, 1000, 10000]) g.fillText(f >= 1000 ? f / 1000 + "k" : f, xOf(f) + 2, hh - 4);
    } else {
      an.getFloatTimeDomainData(vizBuf);
      let start = 0; for (let i = 1; i < 1024; i++) if (vizBuf[i - 1] < 0 && vizBuf[i] >= 0) { start = i; break; }
      g.beginPath();
      for (let x = 0; x < w; x++) { const v = vizBuf[start + Math.floor((x / w) * 1000)] || 0; const y = hh / 2 - v * hh * 0.45; x ? g.lineTo(x, y) : g.moveTo(x, y); }
      g.strokeStyle = sc.color || "#2FD3B5"; g.lineWidth = 1.6; g.shadowColor = sc.color || "#2FD3B5"; g.shadowBlur = 6; g.stroke(); g.shadowBlur = 0;
    }
    if (fx && fx.reduction) { const gr = -fx.reduction(); g.fillStyle = "#FF5A3C"; g.fillRect(w - 18, 4, 12, Math.min(hh - 8, gr * 6)); g.fillStyle = "#A6A9B4"; g.font = "10px JetBrains Mono"; g.fillText(`GR ${gr.toFixed(1)} dB`, w - 96, 14); }
  }
}

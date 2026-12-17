/* Musi-Co windows: browser, channel rack, playlist, piano roll, mixer, instrument and effect windows. */
"use strict";

const SNAPS = [[4, "Bar"], [1, "Beat"], [0.5, "1/2 beat"], [0.25, "1/4 beat (step)"], [0.125, "1/8 beat"], [0, "None"]];
const snapTo = (b, q) => (q ? Math.round(b / q) * q : b);
const floorTo = (b, q) => (q ? Math.floor(b / q) * q : b);

/* ================================================================== ICONS (browser folders, library tiles) */
const GLYPHS = {
  sax: { d: "M14 2h5v2h-2v10.5a5.5 5.5 0 0 1-11 0V12h2.2v2.4a3.3 3.3 0 0 0 6.6 0V4H14zM4.5 9.5h4.2v2H4.5zM15.4 7h1.6v1.4h-1.6zM15.4 10h1.6v1.4h-1.6z" },
  harp: { d: "M5 2.5c5.5 1 10.5 5 13.5 10.5l1 8.5H5zM7 6.2V19.5h10.3l-.5-5.4C14.6 10.3 11.2 7.4 7 6.2zM8.6 9.5h1v8h-1zM11.2 11h1v6.5h-1zM13.8 13.5h1v4h-1z", eo: 1 },
  note: { d: "M9 18.5a2.5 2.5 0 1 1-2-2.45V5l11-2v11.5a2.5 2.5 0 1 1-2-2.45V7.2L9 8.6z" },
  star: { d: "M12 2.5l2.9 6 6.6.8-4.9 4.5 1.3 6.5L12 17l-5.9 3.3 1.3-6.5-4.9-4.5 6.6-.8z" },
  grid: { d: "M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h8v8h-8z" },
  piano: { d: "M2.5 5h19v14h-19zM6 5h2.2v8H6zM10.9 5h2.2v8h-2.2zM15.8 5H18v8h-2.2z", eo: true },
  drum: { d: "M3 8.5C3 6.6 7 5 12 5s9 1.6 9 3.5v7C21 17.4 17 19 12 19s-9-1.6-9-3.5zM5 8.5c0 .9 3 2 7 2s7-1.1 7-2-3-2-7-2-7 1.1-7 2z", eo: true },
  wave: { d: "M2 12h2.5l2-6 3 12 3-14 3 16 2.5-10 1.5 2H22", s: true },
  bars: { d: "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4", s: true },
  plug: { d: "M8 2v5M16 2v5M6 7h12v4a6 6 0 0 1-12 0zM12 17v5", s: true },
  knob: { d: "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18zM12 12l4.5-4.5", s: true },
  mixer: { d: "M6 3v18M12 3v18M18 3v18M3.5 15h5M9.5 8h5M15.5 12h5", s: true },
  box: { d: "M3 7l9-4 9 4v10l-9 4-9-4zM3 7l9 4 9-4M12 11v10", s: true },
  flame: { d: "M12 2c1 4 6 6 6 12a6 6 0 0 1-12 0c0-3 2-5 3-6 0 2 1 3 2 3 0-4-1-6 1-9z" },
  disc: { d: "M12 2a10 10 0 1 1 0 20 10 10 0 1 1 0-20zM12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6z", eo: true },
  house: { d: "M3 11l9-8 9 8v10h-6v-6H9v6H3z" },
  bolt: { d: "M13 2L4 14h7l-1 8 9-12h-7z" },
  guitar: { d: "M19 2l3 3-2 2-1-1-4.5 4.5a4 4 0 0 1-1 5.5 4.5 4.5 0 0 1-3 4 4 4 0 0 1-6.5-4 4 4 0 0 1 4-3 4 4 0 0 1 5.5-1L18 7.5l-1-1z" },
  skull: { d: "M12 2a8 8 0 0 0-8 8c0 3 1.5 4.5 3 5.5V19h2v-2h2v2h2v-2h2v2h2v-3.5c1.5-1 3-2.5 3-5.5a8 8 0 0 0-8-8zM8.5 9a2 2 0 1 1 0 4 2 2 0 0 1 0-4zm7 0a2 2 0 1 1 0 4 2 2 0 0 1 0-4z", eo: true },
  violin: { d: "M11 1h2v7h-2zM10 8c-3 0-4 2-3 4-2 1-2 5 0 7 2 2 8 2 10 0 2-2 2-6 0-7 1-2 0-4-3-4z" },
  horn: { d: "M2 9.5h8l9-5.5v16l-9-5.5H2zM5 14.5l1.5 5h3L8 14.5" },
  flute: { d: "M2 15L18 3l3 3L5 18zM8 12.5l.8.8M11 10.3l.8.8M14 8.1l.8.8", s: true },
  moon: { d: "M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z" },
  coffee: { d: "M4 8h12v6a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM16 9.5h2a2.8 2.8 0 0 1 0 5.6h-2M8 2.5c0 1.8 1.6 1.8 1.6 3.6M12 2.5c0 1.8 1.6 1.8 1.6 3.6", s: true },
  crescent: { d: "M13.5 3.5a8.5 8.5 0 1 0 0 17 6.8 6.8 0 1 1 0-17zM17.2 8.8l1 2 2.2.3-1.6 1.5.4 2.2-2-1-2 1 .4-2.2-1.6-1.5 2.2-.3z" },
  mic: { d: "M12 2.5a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0v-6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3.5M8.5 21.5h7", s: true },
  heart: { d: "M12 20.5s-7.5-4.6-9.3-9.2C1.4 8 3.4 4.5 7 4.5c2.1 0 3.6 1.2 5 3 1.4-1.8 2.9-3 5-3 3.6 0 5.6 3.5 4.3 6.8-1.8 4.6-9.3 9.2-9.3 9.2z" },
  sparkle: { d: "M12 2l2.2 6.3 6.3 2.2-6.3 2.2L12 19l-2.2-6.3L3.5 10.5l6.3-2.2z" },
  download: { d: "M12 3v12M7 10l5 5 5-5M4 20h16", s: true },
  headphones: { d: "M4 15v-3a8 8 0 0 1 16 0v3M4 14h3.5v6.5H4zM16.5 14H20v6.5h-3.5z", s: true },
  globe: { d: "M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 1 0 0-19zM2.5 12h19M12 2.5c3 3 3 16 0 19M12 2.5c-3 3-3 16 0 19", s: true },
  leaf: { d: "M5 19C5 9 11 4 20 4c0 9-5 15-15 15zM5 19l8-8", s: true },
  crown: { d: "M3 18l-1-11 6 5 4-8 4 8 6-5-1 11z" },
  rocket: { d: "M12 2c4 3 5 7 5 11l-2 4H9l-2-4c0-4 1-8 5-11zM12 8a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 17l-3 4.5 4-1.5M15 17l3 4.5-4-1.5", eo: true },
  gamepad: { d: "M6 8h12a4 4 0 0 1 4 4l-1 5a2.5 2.5 0 0 1-4.5 1L15 16H9l-1.5 2A2.5 2.5 0 0 1 3 17l-1-5a4 4 0 0 1 4-4zM7 10.5v4M5 12.5h4", eo: true },
  sun: { d: "M12 7a5 5 0 1 0 0 10 5 5 0 1 0 0-10zM12 1.5v2.5M12 20v2.5M1.5 12H4M20 12h2.5M4.6 4.6l1.8 1.8M17.6 17.6l1.8 1.8M4.6 19.4l1.8-1.8M17.6 6.4l1.8-1.8", s: true },
  palm: { d: "M12 22V11M12 11c-2-4-6-5-9-4 3 0 6 1 9 4zm0 0c2-4 6-5 9-4-3 0-6 1-9 4zm0 0c-1-3-1-6 1-9 1 3 0 6-1 9z", s: true },
  oud: { d: "M14 2l2 2-3 3c3 2 4 6 2 10-2 4-8 5-11 2s-2-9 2-11c4-2 6-1 7 0zM8.5 13.5a1.6 1.6 0 1 0 .1 0z", eo: true },
  bell: { d: "M12 2.5a6 6 0 0 1 6 6v5l2 3H4l2-3v-5a6 6 0 0 1 6-6zM10 19.5a2 2 0 0 0 4 0" },
  mallet: { d: "M3 17h18v3H3zM5 13h14v3H5zM7 9h10v3H7zM14 2.5l1.2 1.2-5.5 5.5-1.2-1.2zM15.5 1a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6z" },
  layers: { d: "M12 2l10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5", s: true },
  citrus: { d: "M12 2a10 10 0 1 1 0 20 10 10 0 1 1 0-20zM12 4.5v15M4.5 12h15M6.7 6.7l10.6 10.6M17.3 6.7L6.7 17.3", s: true },
  folder: { d: "" },
  eye: { d: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6z", eo: true },
  bag: { d: "M5 8h14l-1 13H6zM9 8V6a3 3 0 0 1 6 0v2", s: true },
  film: { d: "M3 4h18v16H3zM7 4v16M17 4v16M3 8h4M3 12h4M3 16h4M17 8h4M17 12h4M17 16h4", s: true },
  pen: { d: "M4 20l1-5L16 4l4 4L9 19zM14 6l4 4", s: true },
  brush: { d: "M20.5 3.5c-3 1.2-7.6 5.6-9.8 8.6l2 2c3-2.2 7.4-6.8 8.6-9.8zM10 13.6c-2.2-.3-4 1.3-4 3.4 0 1.3-.8 2.2-2.5 2.6 1.4 1.1 3.3 1.6 5 1.2 2.2-.5 3.6-2.4 3.4-4.6z" },
  eraser: { d: "M3.5 15.5L13 6l6.5 6.5-7 7H8zM8.2 10.8l6.5 6.5M8 19.5h12.5", s: true },
  mute: { d: "M3 9h4l5-4.5v15L7 15H3zM16 9.5l5 5M21 9.5l-5 5", s: true },
  clock: { d: "M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 1 0 0-19zM12 7v5l3.5 2", s: true },
  cloud: { d: "M7 19a5 5 0 0 1-.8-9.9A6.5 6.5 0 0 1 18.6 10 4.5 4.5 0 0 1 18 19z" },
  waves: { d: "M2 8c2.5-2 5-2 7.5 0s5 2 7.5 0 3.5-1.5 5-1M2 13c2.5-2 5-2 7.5 0s5 2 7.5 0 3.5-1.5 5-1M2 18c2.5-2 5-2 7.5 0s5 2 7.5 0 3.5-1.5 5-1", s: true },
};
const ICON_COLORS = ["#FF5A3C", "#FF8A3D", "#E8B04B", "#F2D94E", "#9BD04A", "#4CC38A", "#2FD3B5", "#4FC3F7", "#5B8CFF", "#8C9BFF", "#C98BFF", "#F27BB0", "#FF3CAC", "#E70013", "#A0A4AE", "#6B5B4B"];
function glyphSvg(g, color = "#fff", size = 16) {
  const G = GLYPHS[g] || GLYPHS.note;
  const el = svg("svg", { viewBox: "0 0 24 24", width: size, height: size });
  if (G.d) el.append(svg("path", G.s ? { d: G.d, fill: "none", stroke: color, "stroke-width": 2.2, "stroke-linecap": "round", "stroke-linejoin": "round" } : { d: G.d, fill: color, "fill-rule": G.eo ? "evenodd" : "nonzero" }));
  return el;
}
/* a folder-shaped icon with a colored body and a white glyph */
function folderIcon(color, glyph, cls = "ficon") {
  const el = svg("svg", { viewBox: "0 0 28 22", class: cls });
  el.append(svg("path", { d: "M1 4a2 2 0 0 1 2-2h7.2l2.4 2.4H25a2 2 0 0 1 2 2V19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2z", fill: shade(color, -55) }));
  el.append(svg("path", { d: "M1 8a2 2 0 0 1 2-2h22a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2z", fill: color }));
  el.append(svg("path", { d: "M3 6h22a2 2 0 0 1 2 2v3H1V8a2 2 0 0 1 2-2z", fill: "#fff", opacity: ".16" }));
  const G = GLYPHS[glyph];
  if (G && G.d) {
    const g = svg("g", { transform: "translate(8.6 8.4) scale(0.45)" });
    g.append(svg("path", G.s ? { d: G.d, fill: "none", stroke: "#fff", "stroke-width": 2.6, "stroke-linecap": "round", "stroke-linejoin": "round" } : { d: G.d, fill: "#fff", "fill-rule": G.eo ? "evenodd" : "nonzero" }));
    el.append(g);
  }
  return el;
}
const PACK_ICONS = { trap: ["flame", "#FF5A3C"], "boom bap": ["disc", "#E8B04B"], house: ["house", "#4FC3F7"], arabic: ["drum", "#C98BFF"], fx: ["bolt", "#F2D94E"], drill: ["skull", "#8C9BFF"],
  rock: ["guitar", "#FF8A3D"], metal: ["flame", "#A0A4AE"], classical: ["violin", "#B98A5A"], orchestra: ["violin", "#B98A5A"], jazz: ["horn", "#E8B04B"], "lo-fi": ["moon", "#9B8CFF"], lofi: ["moon", "#9B8CFF"], tunis: ["crescent", "#E70013"] };
function defaultIcon(key) {
  const D = { project: ["star", "#E8B04B"], p_pat: ["grid", "#FF8A3D"], p_ch: ["piano", "#9BD04A"], p_ins: ["mixer", "#E8B04B"], generators: ["piano", "#FF5A3C"], g_vst: ["plug", "#C98BFF"],
    effects: ["knob", "#8C9BFF"], packs: ["box", "#2FD3B5"], recorded: ["mic", "#FF3B30"], rendered: ["disc", "#4FC3F7"], ai: ["sparkle", "#FF8A3D"], userfolders: ["folder", "#A0A4AE"] };
  if (D[key]) return { g: D[key][0], c: D[key][1] };
  if (key.startsWith("g_")) { const k = key.slice(2); const I = INSTRUMENTS[k]; return { g: (I && I.glyph) || "note", c: (I && I.color) || "#FF5A3C" }; }
  if (key.startsWith("fxc_")) return { g: "knob", c: "#8C9BFF" };
  if (key.startsWith("pk_")) { const n = key.slice(3).toLowerCase(); for (const [k, v] of Object.entries(PACK_ICONS)) if (n.includes(k)) return { g: v[0], c: v[1] }; return { g: "folder", c: "#7E8694" }; }
  return { g: "folder", c: "#7E8694" };
}
const Icons = {
  map: (() => { try { return JSON.parse(localStorage.getItem("bicons") || "{}"); } catch (e) { return {}; } })(),
  get(key) { return { ...defaultIcon(key), ...(this.map[key] || {}) }; },
  set(key, v) { if (v) this.map[key] = v; else delete this.map[key]; try { localStorage.setItem("bicons", JSON.stringify(this.map)); } catch (e) {} Browser.render(); },
};

/* ================================================================== BROWSER */
const Browser = {
  open: { project: true, generators: true, packs: true },
  packs: [], rendered: { exports: [], recorded: [] }, folders: {},
  async load() { try { this.packs = await api("GET", "/api/packs"); } catch (e) {} try { this.rendered = await api("GET", "/api/rendered"); } catch (e) {} this.render(); },
  render() {
    const host = $("#browserTree");
    if (!host || !S.d) return;
    const q = ($("#browserSearch").value || "").toLowerCase();
    host.innerHTML = "";
    this.folders = {};
    const match = (s) => !q || String(s).toLowerCase().includes(q);
    const folder = (key, label, kids, menu) => {
      const items = kids.filter(Boolean);
      if (q && !items.length) return null;
      this.folders[key] = label;
      const isOpen = q ? true : !!this.open[key];
      const ic = Icons.get(key);
      const head = h("div", { class: "bf", "data-hint": `${label} · right-click for options`, onclick: () => { this.open[key] = !this.open[key]; this.render(); } },
        h("span", { class: "bcaret" + (isOpen ? " open" : "") }, "▸"), folderIcon(ic.c, ic.g), h("span", { class: "blabel" }, label), h("span", { class: "btag" }, String(items.length)));
      head.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open([{ header: label }, { label: isOpen ? "Collapse" : "Expand", on: () => { this.open[key] = !isOpen; this.render(); } },
        { label: "Change icon…", on: () => openIconLibrary(key) }, { label: "Reset icon", disabled: !Icons.map[key], on: () => Icons.set(key, null) }, ...(menu || []), "-",
        { label: "Collapse all", on: () => { this.open = {}; this.render(); } }], e.clientX, e.clientY); });
      return h("div", { class: "bgroup" }, head, isOpen ? h("div", { class: "bkids" }, items) : null);
    };
    const leaf = (label, o = {}) => {
      if (!match(label)) return null;
      const el = h("div", { class: "bl" + (o.cls ? " " + o.cls : ""), draggable: o.drag ? "true" : "false", "data-hint": o.hint || label },
        o.dot ? h("span", { class: "bdot", style: { background: o.dot } }) : o.glyph ? glyphSvg(o.glyph, o.gc || "currentColor", 14) : h("span", { class: "bicon " + (o.icon || "preset") }), h("span", { class: "blabel" }, label), o.tag ? h("span", { class: "btag" }, o.tag) : null);
      if (o.on) el.addEventListener("click", o.on);
      if (o.dbl) el.addEventListener("dblclick", o.dbl);
      if (o.menu) el.addEventListener("contextmenu", (e) => { e.preventDefault(); e.stopPropagation(); Menu.open([{ header: label }, ...o.menu()], e.clientX, e.clientY); });
      if (o.drag) el.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/musico", JSON.stringify(o.drag)); e.dataTransfer.effectAllowed = "copy"; });
      return el;
    };
    const d = S.d;
    const sampleLeaf = (f) => { const nm = f.split(/[\/\\]/).pop().replace(/\.(wav|mp3|flac|ogg|aiff?)$/i, "");
      return leaf(nm, { glyph: "wave", gc: "#2FD3B5", drag: { kind: "sample", src: f }, on: () => previewSample(f), hint: "Click to hear · drag to the channel rack, a pad or the playlist · right-click to add",
        menu: () => [{ label: "Preview", on: () => previewSample(f) }, { label: "Add as a new channel", on: () => addChannel({ type: "sampler", sample: f, name: nm }) },
          { label: "Load into the selected sampler", disabled: Song.channel(S.d, S.selCh)?.type !== "sampler", on: () => edit((dd) => { const c = Song.channel(dd, S.selCh); c.sample = f; c.name = nm; }) },
          { label: "Place in the playlist", on: () => { addAudioClip(f, nm, Math.floor(E.position()), firstFreeTrack()); openPlaylist(); } }] }); };
    const instFolders = Object.entries(INSTRUMENTS).map(([k, v]) => folder("g_" + k, v.label, Object.keys(v.cls.PRESETS).map((pr) =>
      leaf(pr, { icon: "preset", on: () => openPreview({ kind: "inst", synth: k, preset: pr, name: v.label, about: v.about, color: v.color, glyph: v.glyph }), drag: { kind: "inst", synth: k, preset: pr }, hint: `${v.label} · ${pr}. Click to try it · drag to the channel rack or right-click to add it.`,
        menu: () => [{ label: "Add as a new channel", on: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: pr, name: pr }) },
          { label: "Load into the selected channel", disabled: !(Song.channel(S.d, S.selCh)?.synth === k), on: () => edit((dd) => { const c = Song.channel(dd, S.selCh); c.preset = pr; c.params = {}; c.name = pr; }) }] }))));
    host.append(
      folder("project", "Current project", [
        folder("p_pat", "Patterns", d.patterns.map((p) => leaf(p.name, { dot: p.color, on: () => selectPattern(p.id), dbl: () => { selectPattern(p.id); openRack(); }, drag: { kind: "pattern", ref: p.id }, hint: "Click to select · drag into the playlist", menu: () => patternItemMenu(p) }))),
        folder("p_ch", "Channels", d.channels.map((c) => leaf(c.name, { dot: c.color, on: () => openChannel(c.id), menu: () => [{ label: "Open", on: () => openChannel(c.id) }, { label: "Piano roll", on: () => { selectChannel(c.id); openPiano(); } }, "-", { label: "Delete channel", cls: "danger", on: () => deleteChannels([c.id]) }] }))),
        folder("p_ins", "Mixer", d.mixer.filter((m, i) => i === 0 || m.fx.length || d.channels.some((c) => c.insert === i)).map((m) => leaf(m.name, { glyph: "mixer", gc: "#E8B04B", on: () => { S.selInsert = d.mixer.indexOf(m); openMixer(); } }))),
      ]),
      folder("generators", "Instruments", [...instFolders,
        folder("g_vst", "VST3 instruments", S.plugins.filter((p) => p.is_instrument).map((p) => leaf(p.name, { glyph: "plug", gc: "#C98BFF", tag: "VST3", on: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }), drag: { kind: "vst", p } }))
          .concat([leaf("Get free plugins…", { glyph: "download", gc: "#9BD04A", on: () => openSettings("plugins") })]))]),
      folder("effects", "Effects", [
        ...Object.entries(EFFECTS).map(([k, v]) => leaf(v.label, { icon: "fx", drag: { kind: "fx", type: k }, on: () => addFx(S.selInsert ?? 1, { type: k }), hint: `${v.about}. Click to add to the selected mixer track, or drag onto a mixer slot.`,
          menu: () => [{ label: "Add to the selected mixer track", on: () => addFx(S.selInsert ?? 1, { type: k }) }, { label: "Add to the master", on: () => addFx(0, { type: k }) }] })),
        ...S.plugins.filter((p) => !p.is_instrument).map((p) => leaf(p.name, { glyph: "plug", gc: "#8C9BFF", tag: "VST3", drag: { kind: "vstfx", p }, on: () => addFx(S.selInsert ?? 1, { type: "vst", p }) })),
      ]),
      folder("packs", "Packs", (this.packs.length ? [] : [leaf("Install components to get the sample packs", { glyph: "download", gc: "#9BD04A", on: () => openComponents() })])
        .concat(this.packs.map((pk) => folder("pk_" + pk.name, pk.name, pk.files.map(sampleLeaf), pk.kind === "folder" ? [{ label: "Remove this folder from Musi-Co", on: () => removeSampleFolder(pk.path) }] : [])))
        .concat([h("button", { class: "bl add", onclick: addSampleFolder }, "+ Add a sample folder")]), [{ label: "Add a sample folder…", on: addSampleFolder }, { label: "Refresh", on: () => this.load() }]),
      folder("recorded", "Recorded", this.rendered.recorded.map((f) => leaf(f, { glyph: "wave", gc: "#FF5A3C", on: () => previewSample("media:" + f), drag: { kind: "sample", src: "media:" + f } }))),
      folder("rendered", "Rendered", this.rendered.exports.map((f) => leaf(f, { glyph: "disc", gc: "#4FC3F7", on: () => previewUrl("/files/exports/" + encodeURIComponent(f)) }))
        .concat([leaf("Open exports folder", { glyph: "folder", on: () => api("POST", "/api/open-folder", { path: "" }) })])),
      folder("ai", "AI", [leaf("Co-pilot · Generate", { glyph: "sparkle", gc: "#FF8A3D", on: () => openCopilot("gen") }), leaf("Co-pilot · Mix assistant", { glyph: "sparkle", gc: "#FF8A3D", on: () => openCopilot("mix") }),
        leaf("Co-pilot · Master", { glyph: "sparkle", gc: "#FF8A3D", on: () => openCopilot("master") }), leaf("Model hub", { glyph: "download", gc: "#FF8A3D", on: () => openSettings("models") })]),
    );
  },
};
async function removeSampleFolder(path) {
  const st = await api("GET", "/api/settings");
  await api("POST", "/api/sample-folders", { folders: (st.sample_folders || []).filter((f) => f !== path) });
  Browser.load();
}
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
  WM.open("rack", { icon: "rack", title: () => `Channel rack · ${Song.pattern(S.d).name}`, keep: true, x: 30, y: 40, w: 800, h: 380, color: "#9BD36A", render: renderRack });
}
function patternSteps(p) { return Math.max(16, Math.round(Song.patternBeats(S.d, p) * 4)); }
const TRASH = "M9 3h6l1 2h4v2H4V5h4zM6 9h12l-1 12H7z";
/* step buttons keep their shape: one size for all, scaled to the window width */
function fitRackSteps(body) {
  const n = body._nSteps || 16, W = body.clientWidth; if (!W) return;
  const fit = Math.max(12, Math.min(34, Math.floor((W - 310 - Math.ceil(n / 4) * 3) / n - 2)));
  const sw = Math.round(clamp(fit * RACK.zx, 8, 96)), sh = Math.round(clamp(clamp(fit * 1.3, 22, 40) * RACK.zy, 18, 96));
  body.style.setProperty("--sw", sw + "px");
  body.style.setProperty("--sh", sh + "px");
  body.style.setProperty("--stepsw", (n * (sw + 2) + Math.ceil(n / 4) * 3) + "px");
}
function renderRack(body) {
  const d = S.d, p = Song.pattern(d), nSteps = patternSteps(p);
  S.selChs = new Set([...(S.selChs || [])].filter((id) => d.channels.some((c) => c.id === id)));
  body.innerHTML = "";
  body.classList.add("rack");
  const tools = WM.wins.rack.tools;
  tools.innerHTML = "";
  tools.append(
    h("button", { class: "tbtn sm", "data-tip": "Previous pattern|Numpad −", onclick: () => stepPattern(-1) }, "◀"),
    h("button", { class: "tbtn sm wide", "data-tip": "Choose pattern", onclick: (e) => patternMenu(e.currentTarget) }, h("i", { class: "pswatch", style: { "--c": p.color } }), p.name, "▾"),
    h("button", { class: "tbtn sm", "data-tip": "Next pattern|Numpad +", onclick: () => stepPattern(1) }, "▶"),
    h("button", { class: "tbtn sm", "data-tip": "Add a bar to this pattern", onclick: () => edit((dd) => { const q = Song.pattern(dd); q.bars = Math.ceil(Song.patternBeats(dd, q) / sig(dd)) + 1; }) }, "+ bar"),
    h("button", { class: "tbtn sm", "data-tip": "Remove the last bar", onclick: () => edit((dd) => { const q = Song.pattern(dd); q.bars = Math.max(1, Math.ceil(Song.patternBeats(dd, q) / sig(dd)) - 1); trimPattern(dd, q); }) }, "− bar"));
  if (S.selChs.size > 1) tools.append(h("span", { class: "rack-sel" }, `${S.selChs.size} selected`,
    h("button", { class: "tbtn sm", "data-tip": "Delete the selected channels|Del", onclick: () => deleteChannels([...S.selChs]) }, "Delete"),
    h("button", { class: "tbtn sm", "data-tip": "Clear the selection|Esc", onclick: () => { S.selChs.clear(); WM.render("rack"); } }, "✕")));
  const list = h("div", { class: "rack-rows" });
  body._nSteps = nSteps;
  if (!body._rro) { body._rro = new ResizeObserver(() => fitRackSteps(body)); body._rro.observe(body); }
  fitRackSteps(body);
  for (const ch of d.channels) {
    if (ch.type === "audio") continue;
    const cell = p.data[ch.id] || { steps: [], notes: [] };
    const sel = S.selCh === ch.id, msel = S.selChs.has(ch.id);
    const name = h("button", { class: "chname" + (sel ? " sel" : ""), style: { "--c": ch.color }, "data-hint": `${ch.name} · click: open · Ctrl+click: add to selection · right-click: options`,
      onclick: (e) => { if (e.ctrlKey || e.metaKey) { toggleChSel(ch.id); return; } if (e.shiftKey) { rangeChSel(ch.id); return; } selectChannel(ch.id); openChannel(ch.id); },
      oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); channelMenu(ch, e.clientX, e.clientY); } }, ch.name);
    const ins = h("button", { class: "insnum" + (ch.insert ? "" : " none"), "data-tip": `Mixer track ${ch.insert || "Master"}`, onclick: (e) => Menu.at(e.currentTarget, insertMenu(ch)), oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); Menu.open(insertMenu(ch), e.clientX, e.clientY); } }, ch.insert === 0 ? "--" : String(ch.insert));
    let grid;
    if ((cell.notes || []).length) {
      const cv = h("canvas", { class: "miniroll", "data-hint": "Notes from the piano roll. Click to edit." });
      cv.addEventListener("click", () => { selectChannel(ch.id); openPiano(); });
      cv.addEventListener("contextmenu", (e) => { e.preventDefault(); e.stopPropagation(); Menu.open([{ header: ch.name }, { label: "Open the piano roll", on: () => { selectChannel(ch.id); openPiano(); } }, { label: "Clear notes", on: () => edit((dd) => { const c = Song.pattern(dd).data[ch.id]; if (c) c.notes = []; }) }], e.clientX, e.clientY); });
      requestAnimationFrame(() => drawMiniRoll(cv, cell.notes, Song.patternBeats(d, p), ch.color));
      grid = cv;
    } else {
      grid = h("div", { class: "steps", style: { "--c": ch.color } });
      for (let i = 0; i < nSteps; i++) {
        const on = !!(cell.steps || [])[i];
        grid.append(h("button", { class: "step" + (on ? " on" : "") + (Math.floor(i / 4) % 2 ? " alt" : ""), "data-i": i, "aria-label": `${ch.name} step ${i + 1}` }));
      }
      stepPaint(grid, ch);
    }
    const mute = led(!ch.mute, (e) => { if (e.ctrlKey) soloChannel(ch.id); else edit((dd) => (Song.channel(dd, ch.id).mute = !ch.mute)); }, "Mute · right-click: solo", "#7CE35A");
    mute.addEventListener("contextmenu", (e) => { e.preventDefault(); e.stopPropagation(); soloChannel(ch.id); });
    const row = h("div", { class: "rrow" + (sel ? " sel" : "") + (msel ? " msel" : ""), "data-ch": ch.id },
      mute,
      knob({ size: 22, small: true, label: "Pan", min: -1, max: 1, def: 0, value: ch.pan || 0, bipolar: true, fmt: (v) => (Math.abs(v) < 0.01 ? "Center" : v < 0 ? Math.round(-v * 100) + "% L" : Math.round(v * 100) + "% R"), onInput: (v) => editQuiet((dd) => (Song.channel(dd, ch.id).pan = v)), onChange: () => commit() }),
      knob({ size: 22, small: true, label: "Volume", min: 0, max: 1.25, def: 0.78, value: ch.vol ?? 0.78, fmt: (v) => Math.round(v * 100) + "%", onInput: (v) => editQuiet((dd) => (Song.channel(dd, ch.id).vol = v)), onChange: () => commit() }),
      ins, name, grid,
      h("button", { class: "selled" + (msel || sel ? " on" : ""), "aria-label": "Select channel", "data-tip": "Select · drag over several to select them", "data-ch": ch.id }),
      h("button", { class: "chdel", "aria-label": "Delete channel", "data-tip": "Delete this channel (Ctrl+Z undoes)", onclick: (e) => { e.stopPropagation(); deleteChannels(S.selChs.has(ch.id) && S.selChs.size > 1 ? [...S.selChs] : [ch.id]); } }, glyphPath(TRASH)));
    row.addEventListener("dragover", (e) => e.preventDefault());
    row.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); const m = dragData(e); if (m && m.kind === "sample") edit((dd) => { const c = Song.channel(dd, ch.id); if (c.type === "sampler") { c.sample = m.src; c.name = m.src.split("/").pop().replace(/\.\w+$/, ""); } else dropIntoRack(m); }); else if (m) dropIntoRack(m); });
    list.append(row);
  }
  const add = h("button", { class: "rack-add", "data-tip": "Add a channel", onclick: (e) => Menu.at(e.currentTarget, addChannelMenu()) }, "+");
  body.append(list, h("div", { class: "rack-foot" }, add, h("span", { class: "muted" }, "Click a step to add, right-click to remove. Drag on empty space to select channels. F8 opens the plugin library.")));
  body.ondragover = (e) => e.preventDefault();
  body.ondrop = (e) => { e.preventDefault(); const m = dragData(e); if (m) dropIntoRack(m); else if (e.dataTransfer.files.length) importToRack([...e.dataTransfer.files]); };
  body.oncontextmenu = (e) => { if (e.defaultPrevented) return; e.preventDefault(); Menu.open(rackMenu(), e.clientX, e.clientY); };
  body.onpointerdown = (e) => rackPointer(e, body, list);
}
function glyphPath(d) { const s = svg("svg", { viewBox: "0 0 24 24" }); s.append(svg("path", { d })); return s; }
function rackMenu() {
  const n = S.selChs?.size || 0;
  return [{ header: "Channel rack" }, { label: "Add channel", sub: addChannelMenu() }, { label: "Plugin library…", key: "F8", on: openLibrary },
    "-", { label: "Select all channels", key: "Ctrl+A", on: () => { S.selChs = new Set(S.d.channels.filter((c) => c.type !== "audio").map((c) => c.id)); WM.render("rack"); } },
    { label: "Clear selection", disabled: !n, on: () => { S.selChs.clear(); WM.render("rack"); } },
    { label: `Delete selected channels${n ? " (" + n + ")" : ""}`, disabled: !n, cls: "danger", on: () => deleteChannels([...S.selChs]) },
    "-", { label: "Clear this pattern", on: () => edit((d) => { Song.pattern(d).data = {}; }) }, { label: "Unmute all", on: () => edit((d) => d.channels.forEach((c) => (c.mute = false))) }];
}
/* rubber-band selection and painting over the select LEDs */
function rackPointer(e, body, list) {
  if (e.button !== 0) return;
  const led0 = e.target.closest(".selled");
  if (led0) {
    e.preventDefault();
    const id = led0.dataset.ch;
    const val = !S.selChs.has(id);
    if (!e.ctrlKey && !e.shiftKey && val) S.selChs.clear();
    const apply = (cid) => { if (val) S.selChs.add(cid); else S.selChs.delete(cid); const r = $(`.rrow[data-ch="${cid}"]`, list); if (r) { r.classList.toggle("msel", val); $(".selled", r).classList.toggle("on", val || S.selCh === cid); } };
    apply(id);
    if (val && S.selChs.size === 1) selectChannel(id);
    const mv = (ev) => { const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".selled"); if (t && list.contains(t) && S.selChs.has(t.dataset.ch) !== val) apply(t.dataset.ch); };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); WM.render("rack"); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
    return;
  }
  if (e.target.closest("button,.knob,canvas,select,input,.steps")) return;
  e.preventDefault();
  const br = body.getBoundingClientRect();
  const x0 = e.clientX - br.left + body.scrollLeft, y0 = e.clientY - br.top + body.scrollTop;
  const box = h("div", { class: "marquee" });
  body.append(box);
  const base = e.ctrlKey || e.shiftKey ? new Set(S.selChs) : new Set();
  let moved = false;
  const mv = (ev) => {
    const x1 = ev.clientX - br.left + body.scrollLeft, y1 = ev.clientY - br.top + body.scrollTop;
    if (Math.abs(x1 - x0) + Math.abs(y1 - y0) > 4) moved = true;
    const L = Math.min(x0, x1), T = Math.min(y0, y1), R = Math.max(x0, x1), B = Math.max(y0, y1);
    Object.assign(box.style, { left: L + "px", top: T + "px", width: R - L + "px", height: B - T + "px" });
    const sel = new Set(base);
    for (const r of $$(".rrow", list)) { const rr = r.getBoundingClientRect(); const rt = rr.top - br.top + body.scrollTop, rb = rr.bottom - br.top + body.scrollTop; const hit = rb > T && rt < B; if (hit) sel.add(r.dataset.ch); r.classList.toggle("msel", sel.has(r.dataset.ch)); $(".selled", r).classList.toggle("on", sel.has(r.dataset.ch) || S.selCh === r.dataset.ch); }
    S.selChs = sel;
  };
  const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); box.remove(); if (!moved && !base.size) S.selChs.clear(); WM.render("rack"); };
  window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
}
function toggleChSel(id) { S.selChs = S.selChs || new Set(); if (S.selCh && !S.selChs.size) S.selChs.add(S.selCh); if (S.selChs.has(id)) S.selChs.delete(id); else S.selChs.add(id); WM.render("rack"); }
function rangeChSel(id) {
  const ids = S.d.channels.filter((c) => c.type !== "audio").map((c) => c.id);
  const a = ids.indexOf(S.selCh), b = ids.indexOf(id);
  if (a < 0) return selectChannel(id);
  S.selChs = new Set(ids.slice(Math.min(a, b), Math.max(a, b) + 1)); WM.render("rack");
}
function deleteChannels(ids) {
  if (!ids.length) return;
  const names = ids.map((id) => Song.channel(S.d, id)?.name).filter(Boolean);
  for (const id of ids) WM.close("ch:" + id);
  edit((d) => {
    d.channels = d.channels.filter((c) => !ids.includes(c.id));
    for (const p of d.patterns) for (const id of ids) delete p.data[id];
    d.playlist.clips = d.playlist.clips.filter((c) => !(c.kind === "audio" && ids.includes(c.ref)));
  });
  if (S.selChs) for (const id of ids) S.selChs.delete(id);
  if (ids.includes(S.selCh)) S.selCh = S.d.channels.find((c) => c.type !== "audio")?.id || null;
  toast(`Deleted ${names.length > 2 ? names.length + " channels" : names.join(" and ")}. Ctrl+Z to undo.`);
}
function soloChannel(id) {
  const others = S.d.channels.filter((c) => c.id !== id);
  const soloed = !Song.channel(S.d, id).mute && others.every((c) => c.mute);
  edit((d) => d.channels.forEach((c) => (c.mute = soloed ? false : c.id !== id)));
}
function insertMenu(ch) {
  const d = S.d;
  return [{ header: "Route to mixer track" }, { label: "Next free track", on: () => edit((dd) => { const used = new Set(dd.channels.map((c) => c.insert)); let i = 1; while (used.has(i)) i++; while (i >= dd.mixer.length) dd.mixer.push(newInsert(dd.mixer.length)); Song.channel(dd, ch.id).insert = i; dd.mixer[i].name = ch.name.slice(0, 16); }) },
    "-", ...d.mixer.map((m, i) => ({ label: i === 0 ? "Master (no track)" : `${i} · ${m.name}`, checked: ch.insert === i, on: () => edit((dd) => (Song.channel(dd, ch.id).insert = i)) }))];
}
function trimPattern(d, p) { const L = (p.bars || 1) * sig(d); for (const cd of Object.values(p.data)) { cd.steps = (cd.steps || []).slice(0, L * 4); cd.notes = (cd.notes || []).filter((n) => n.s < L); } }
function stepPaint(grid, ch) {
  const chId = ch.id;
  grid.addEventListener("contextmenu", (e) => e.preventDefault());
  grid.addEventListener("pointerdown", (e) => {
    const b = e.target.closest(".step");
    if (!b) return;
    e.preventDefault(); e.stopPropagation();
    if (e.button === 2 && !b.classList.contains("on")) {
      // right-click on an empty step: step tools
      const x = e.clientX, y = e.clientY;
      const up0 = () => { window.removeEventListener("pointerup", up0); Menu.open(stepMenu(ch), x, y); };
      window.addEventListener("pointerup", up0);
      return;
    }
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
function stepMenu(ch) {
  const n = patternSteps(Song.pattern(S.d));
  const setSteps = (fn) => edit((d) => { const pc = Song.pattern(d); const cd = pc.data[ch.id] || (pc.data[ch.id] = { steps: [], notes: [] }); const st = Array.from({ length: n }, (_, i) => !!(cd.steps || [])[i]); cd.steps = fn(st); });
  return [{ header: `${ch.name} · steps` }, { label: "Fill each 2 steps", on: () => setSteps((st) => st.map((_, i) => i % 2 === 0)) }, { label: "Fill each 4 steps", on: () => setSteps((st) => st.map((_, i) => i % 4 === 0)) },
    { label: "Fill each 8 steps", on: () => setSteps((st) => st.map((_, i) => i % 8 === 0)) }, { label: "Off-beats", on: () => setSteps((st) => st.map((_, i) => i % 4 === 2)) },
    { label: "Randomize", on: () => setSteps((st) => st.map(() => Math.random() < 0.3)) }, "-",
    { label: "Shift left", on: () => setSteps((st) => [...st.slice(1), st[0]]) }, { label: "Shift right", on: () => setSteps((st) => [st[st.length - 1], ...st.slice(0, -1)]) },
    { label: "Reverse", on: () => setSteps((st) => st.reverse()) }, { label: "Invert", on: () => setSteps((st) => st.map((x) => !x)) }, "-",
    { label: "Clear", on: () => setSteps((st) => st.map(() => false)) }, { label: "Open the piano roll", on: () => { selectChannel(ch.id); openPiano(); } }];
}
function drawMiniRoll(cv, notes, beats, color) {
  const w = cv.clientWidth || 300, hh = cv.clientHeight || 26;
  const g = fitCanvas(cv, w, hh);
  g.clearRect(0, 0, w, hh);
  if (!notes.length) return;
  const lo = Math.min(...notes.map((n) => n.p)), hi = Math.max(...notes.map((n) => n.p));
  const rng = Math.max(12, hi - lo + 1), rh = hh / rng, bw = w / beats;
  g.fillStyle = color;
  for (const n of notes) g.fillRect(n.s * bw, hh - (n.p - lo + 1) * rh, Math.max(2, n.d * bw - 1), Math.max(2, rh));
}
function dragData(e) { try { return JSON.parse(e.dataTransfer.getData("text/musico")); } catch (er) { return null; } }
function dropIntoRack(m, params) {
  if (m.kind === "sample") return addChannel({ type: "sampler", sample: m.src, name: m.src.split("/").pop().replace(/\.\w+$/, ""), params });
  if (m.kind === "inst") return addChannel({ type: m.synth === "sampler" ? "sampler" : "synth", synth: m.synth, preset: m.preset, name: m.preset });
  if (m.kind === "vst") return addChannel({ type: "vst", path: m.p.path, plugin_name: m.p.plugin_name, name: m.p.name });
  return null;
}
async function importToRack(files) {
  for (const f of files) { const fd = new FormData(); fd.append("file", f); try { const r = await api("POST", "/api/media/upload", null, fd); addChannel({ type: "sampler", sample: r.src, name: r.name }); } catch (e) { toast(e.message, true); } }
}
function addChannelMenu() {
  const fams = {};
  for (const [k, v] of Object.entries(INSTRUMENTS)) if (k !== "sampler" && k !== "real") (fams[v.family || "Synths"] = fams[v.family || "Synths"] || []).push([k, v]);
  return [
    { label: "Plugin library…", key: "F8", on: openLibrary },
    { header: "Real instruments (recorded)" },
    ...[...new Set(REAL_DATA.map((r) => r.family))].map((f) => ({ label: f, sub: REAL_DATA.filter((r) => r.family === f).map((r) => ({ label: r.label, on: () => addChannel({ type: "synth", synth: "real", preset: r.label, name: r.label }) })) })),
    ...Object.entries(fams).flatMap(([fam, list]) => [{ header: fam }, ...list.map(([k, v]) => ({ label: v.label, sub: Object.keys(v.cls.PRESETS).map((pr) => ({ label: pr, on: () => addChannel({ type: "synth", synth: k, preset: pr, name: pr }) })) }))]),
    { header: "Samples" },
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
    if (o.type === "sampler") { ch.sample = o.sample || ""; ch.preset = o.preset || ""; ch.params = { track: 1, ...(o.params || {}) }; }
    if (o.type === "synth") { ch.synth = o.synth; ch.preset = o.preset || ""; if (o.params) ch.params = { ...o.params }; }
    if (o.type === "vst") Object.assign(ch, { path: o.path, plugin_name: o.plugin_name || "", state: null });
    d.mixer[ins].name = ch.name.slice(0, 16);
    d.channels.push(ch);
    id = ch.id;
  });
  selectChannel(id);
  if (!WM.isOpen("rack")) openRack();
  return id;
}
const COLORS = ["#FF5A3C", "#2FD3B5", "#E8B04B", "#8C9BFF", "#C98BFF", "#5BC0F8", "#F27BB0", "#9BD36A", "#F2994A", "#56CCF2", "#E70013", "#F2D94E"];
const COLOR_NAMES = ["Coral", "Teal", "Amber", "Periwinkle", "Violet", "Sky", "Pink", "Lime", "Orange", "Cyan", "Red", "Yellow"];
function colorMenu(onPick) { return COLORS.map((c, i) => ({ label: COLOR_NAMES[i], color: c, on: () => onPick(c) })).concat([{ label: "Custom…", on: async () => { const v = await ask("Color (hex)", "#"); if (/^#[0-9a-f]{6}$/i.test(v || "")) onPick(v); } }]); }
function newInsert(i) { return { id: uid(), name: i === 0 ? "Master" : `Insert ${i}`, vol_db: 0, pan: 0, mute: false, solo: false, fx: [], route: 0 }; }
function selectChannel(id) {
  S.selCh = id;
  for (const r of $$(".rrow")) { const on = r.dataset.ch === id; r.classList.toggle("sel", on); $(".selled", r)?.classList.toggle("on", on || !!S.selChs?.has(r.dataset.ch)); $(".chname", r)?.classList.toggle("sel", on); }
  if (WM.isOpen("piano")) WM.render("piano");
  UI.renderTop();
}
function channelMenu(ch, x, y) {
  const n = S.selChs?.size || 0;
  Menu.open([
    { header: ch.name },
    { label: "Open instrument", on: () => openChannel(ch.id) },
    { label: "Piano roll", key: "F7", on: () => { selectChannel(ch.id); openPiano(); } },
    { label: "Rename…", key: "F2", on: async () => { const nm = await ask("Rename channel", ch.name); if (nm) edit((d) => (Song.channel(d, ch.id).name = nm)); } },
    { label: "Color", sub: colorMenu((c) => edit((d) => (Song.channel(d, ch.id).color = c))) },
    { label: "Mixer track", sub: insertMenu(ch) },
    { label: "Steps", sub: stepMenu(ch).slice(1) },
    "-",
    { label: "Clone", on: () => edit((d) => { const c = JSON.parse(JSON.stringify(Song.channel(d, ch.id))); c.id = uid(); c.name += " 2"; d.channels.splice(d.channels.indexOf(Song.channel(d, ch.id)) + 1, 0, c); }) },
    { label: "Move up", key: "Alt+↑", on: () => moveChannel(ch.id, -1) },
    { label: "Move down", key: "Alt+↓", on: () => moveChannel(ch.id, 1) },
    { label: ch.mute ? "Unmute" : "Mute", on: () => edit((d) => (Song.channel(d, ch.id).mute = !ch.mute)) },
    { label: "Solo", on: () => soloChannel(ch.id) },
    { label: "Clear steps and notes", on: () => edit((d) => { delete Song.pattern(d).data[ch.id]; }) },
    "-",
    { label: "Select all channels", on: () => { S.selChs = new Set(S.d.channels.filter((c) => c.type !== "audio").map((c) => c.id)); WM.render("rack"); } },
    n > 1 ? { label: `Delete ${n} selected channels`, cls: "danger", on: () => deleteChannels([...S.selChs]) } : null,
    { label: "Delete channel", key: "Del", cls: "danger", on: () => deleteChannels([ch.id]) },
  ], x, y);
}
function moveChannel(id, dir) { edit((d) => { const i = d.channels.findIndex((c) => c.id === id), j = i + dir; if (j < 0 || j >= d.channels.length) return; [d.channels[i], d.channels[j]] = [d.channels[j], d.channels[i]]; }); }

/* ================================================================== PATTERNS */
function selectPattern(id) { edit((d) => { d.current_pattern = id; }); S.brush = { kind: "pattern", ref: id }; }
function stepPattern(dir) { const d = S.d; const i = d.patterns.findIndex((p) => p.id === d.current_pattern); const j = i + dir; if (j >= 0 && j < d.patterns.length) selectPattern(d.patterns[j].id); else if (j >= d.patterns.length) newPattern(); }
function newPattern() { edit((d) => { const p = { id: uid(), name: `Pattern ${d.patterns.length + 1}`, color: COLORS[d.patterns.length % COLORS.length], data: {} }; d.patterns.push(p); d.current_pattern = p.id; }); S.brush = { kind: "pattern", ref: S.d.current_pattern }; }
function clonePattern(id) { edit((dd) => { const p = JSON.parse(JSON.stringify(dd.patterns.find((x) => x.id === (id || dd.current_pattern)))); p.id = uid(); p.name += " (2)"; dd.patterns.push(p); dd.current_pattern = p.id; }); }
async function deletePattern(id) {
  if (S.d.patterns.length < 2) return;
  if (!(await confirmBox("Delete this pattern and its playlist clips?"))) return;
  edit((dd) => { dd.patterns = dd.patterns.filter((p) => p.id !== id); dd.playlist.clips = dd.playlist.clips.filter((c) => !(c.kind === "pattern" && c.ref === id)); if (dd.current_pattern === id) dd.current_pattern = dd.patterns[0].id; });
}
function patternItemMenu(p) {
  return [{ label: "Select", on: () => selectPattern(p.id) }, { label: "Open in the channel rack", on: () => { selectPattern(p.id); openRack(); } },
    { label: "Rename…", on: async () => { const n = await ask("Rename pattern", p.name); if (n) edit((d) => (d.patterns.find((x) => x.id === p.id).name = n)); } },
    { label: "Color", sub: colorMenu((c) => edit((d) => (d.patterns.find((x) => x.id === p.id).color = c))) },
    { label: "Clone", on: () => clonePattern(p.id) }, "-", { label: "Delete", cls: "danger", disabled: S.d.patterns.length < 2, on: () => deletePattern(p.id) }];
}
function patternMenu(anchor) {
  const d = S.d;
  Menu.at(anchor, [
    ...d.patterns.map((p) => ({ label: p.name, color: p.color, checked: p.id === d.current_pattern, on: () => selectPattern(p.id) })),
    "-",
    { label: "New pattern", key: "F4", on: newPattern },
    { label: "Rename…", key: "F2", on: renamePattern },
    { label: "Color", sub: colorMenu((c) => edit((dd) => (Song.pattern(dd).color = c))) },
    { label: "Clone", on: () => clonePattern() },
    { label: "Patterns window", key: "Shift+F4", on: openPatterns },
    { label: "Delete", cls: "danger", disabled: d.patterns.length < 2, on: () => deletePattern(d.current_pattern) },
  ]);
}
async function renamePattern() { const p = Song.pattern(S.d); const n = await ask("Rename pattern", p.name); if (n) edit((d) => (Song.pattern(d).name = n)); }
function openPatterns() { WM.open("patterns", { icon: "patterns", title: "Patterns", keep: true, x: 60, y: 60, w: 560, h: 340, color: "#FF8A3D", render: renderPatterns }); }
function renderPatterns(body) {
  const d = S.d;
  body.innerHTML = ""; body.classList.add("patwin");
  for (const p of d.patterns) {
    const cv = h("canvas");
    const nCh = Object.values(p.data).filter((c) => (c.steps || []).some(Boolean) || (c.notes || []).length).length;
    const card = h("div", { class: "patcard" + (p.id === d.current_pattern ? " on" : ""), style: { "--c": p.color }, draggable: "true", "data-hint": "Click: select · double-click: channel rack · drag into the playlist · right-click: options",
      onclick: () => selectPattern(p.id), ondblclick: () => { selectPattern(p.id); openRack(); } }, h("b", {}, p.name), cv, h("small", {}, `${Song.patternBeats(d, p) / sig(d)} bar${Song.patternBeats(d, p) / sig(d) > 1 ? "s" : ""} · ${nCh} channel${nCh === 1 ? "" : "s"}`));
    card.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open([{ header: p.name }, ...patternItemMenu(p)], e.clientX, e.clientY); });
    card.addEventListener("dragstart", (e) => e.dataTransfer.setData("text/musico", JSON.stringify({ kind: "pattern", ref: p.id })));
    body.append(card);
    requestAnimationFrame(() => drawPatternPreview(cv, p));
  }
  body.append(h("button", { class: "patcard new", "data-tip": "New pattern|F4", onclick: newPattern }, "+"));
}
function drawPatternPreview(cv, pat) {
  if (!cv.isConnected) return;
  const d = S.d, w = cv.clientWidth, hh = cv.clientHeight, g = fitCanvas(cv, w, hh), L = Song.patternBeats(d, pat);
  g.clearRect(0, 0, w, hh);
  const rows = Object.entries(pat.data).filter(([, c]) => (c.steps || []).some(Boolean) || (c.notes || []).length);
  rows.forEach(([cid, c], i) => {
    const ch = Song.channel(d, cid), y = (i / Math.max(rows.length, 1)) * hh, rh = Math.max(2, hh / Math.max(rows.length, 1) - 1);
    g.fillStyle = ch?.color || pat.color;
    (c.steps || []).forEach((on, k) => on && g.fillRect((k / 4 / L) * w, y, Math.max(2, w / L / 4 - 1), rh));
    for (const n of c.notes || []) g.fillRect((n.s / L) * w, y, Math.max(2, (n.d / L) * w - 1), rh);
  });
}

/* ================================================================== PLAYLIST */
const PL = { ppb: 22, th: 46, hw: 132, rh: 24, sel: null, tool: "draw" };
function openPlaylist() { WM.open("playlist", { icon: "playlist", title: "Playlist · Arrangement", keep: true, x: 260, y: 10, w: 980, h: 560, color: "#5BC0F8", render: renderPlaylist, onResize: () => drawPlaylist() }); }
function renderPlaylist(body) {
  const w = WM.wins.playlist;
  w.tools.innerHTML = "";
  const TOOL_GLYPH = { draw: "pen", paint: "brush", del: "eraser", mute: "mute" };
  const tool = (k, label, key) => h("button", { class: "tbtn sm ptool" + (PL.tool === k ? " on" : ""), "data-hint": `${label} tool (${key})`, onclick: () => { PL.tool = k; WM.render("playlist"); } }, glyphSvg(TOOL_GLYPH[k], "currentColor", 13), label);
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
  g.fillStyle = TH.cvBg; g.fillRect(0, 0, M.vw, M.vh);
  // grid
  g.save(); g.beginPath(); g.rect(hw, rh, M.vw - hw, M.vh - rh); g.clip();
  const b0 = Math.floor(sx / ppb), b1 = Math.ceil((sx + M.vw) / ppb);
  d.playlist.tracks.forEach((t, i) => { const y = rh + i * th - sy; if (y > M.vh || y + th < rh) return; g.fillStyle = i % 2 ? TH.rowA : TH.rowB; g.fillRect(hw, y, M.vw, th); });
  for (let b = b0; b <= b1; b++) { const x = hw + b * ppb - sx; g.fillStyle = b % sg === 0 ? TH.gridBar : TH.gridBeat; if (ppb > 6 || b % sg === 0) g.fillRect(Math.round(x), rh, 1, M.vh); }
  for (let i = 0; i <= d.playlist.tracks.length; i++) { g.fillStyle = TH.gridLine; g.fillRect(hw, rh + i * th - sy, M.vw, 1); }
  // clips
  for (const c of d.playlist.clips) {
    const x = hw + c.start * ppb - sx, y = rh + c.track * th - sy + 1, w = c.len * ppb, hh = th - 2;
    if (x > M.vw || x + w < hw || y > M.vh || y + hh < rh) continue;
    drawClip(g, c, x, y, w, hh);
  }
  // playhead
  const php = d.mode === "song" ? E.position() : S.songPos || 0;
  { const px = hw + php * ppb - sx; g.globalAlpha = d.mode === "song" ? 1 : 0.35; g.fillStyle = TH.text; g.fillRect(Math.round(px), rh, 2, M.vh); g.globalAlpha = 1; }
  g.restore();
  // ruler
  g.fillStyle = TH.ruler; g.fillRect(hw, 0, M.vw, rh);
  g.fillStyle = TH.gridLine; g.fillRect(hw, rh - 1, M.vw, 1);
  g.font = "11px JetBrains Mono, monospace";
  for (let b = Math.floor(b0 / sg) * sg; b <= b1; b += sg) { const x = hw + b * ppb - sx; if (x < hw - 2) continue; const bar = b / sg + 1; if (ppb * sg < 40 && bar % 4 !== 1) continue; g.fillStyle = TH.muted; g.fillText(String(bar), x + 3, 15); g.fillRect(Math.round(x), 16, 1, rh - 16); }
  { const px = hw + php * ppb - sx; if (px >= hw) { g.globalAlpha = d.mode === "song" ? 1 : 0.4; g.fillStyle = TH.accent; g.beginPath(); g.moveTo(px - 5, 4); g.lineTo(px + 6, 4); g.lineTo(px + 0.5, 12); g.fill(); g.globalAlpha = 1; } }
  // track headers
  g.save(); g.beginPath(); g.rect(0, rh, hw, M.vh - rh); g.clip();
  d.playlist.tracks.forEach((t, i) => {
    const y = rh + i * th - sy;
    if (y > M.vh || y + th < rh) return;
    const grd = g.createLinearGradient(0, y, 0, y + th); grd.addColorStop(0, TH.raise1); grd.addColorStop(1, TH.raise2);
    g.fillStyle = grd; g.fillRect(0, y, hw, th - 1);
    g.fillStyle = TH.gridLine; g.fillRect(0, y + th - 1, hw, 1);
    g.fillStyle = t.mute ? TH.dim : TH.text; g.font = "12px Inter, sans-serif"; g.fillText(t.name, 10, y + 18);
    g.beginPath(); g.arc(hw - 14, y + th / 2, 5, 0, 7); g.fillStyle = t.mute ? TH.panel3 : TH.pulse; g.fill();
  });
  g.restore();
  g.fillStyle = TH.ruler; g.fillRect(0, 0, hw, rh);
  g.fillStyle = TH.muted; g.font = "11px Inter, sans-serif"; g.fillText(d.mode === "song" ? "SONG" : "PAT mode", 10, 15);
  g.fillStyle = TH.gridLine; g.fillRect(hw - 1, 0, 1, M.vh);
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
  g.strokeStyle = sel ? TH.text : color; g.lineWidth = sel ? 2 : 1; roundRect(g, x + 0.5, y, Math.max(3, w - 1), hh, 4); g.stroke();
  g.save(); g.beginPath(); g.rect(x, y, w, hh); g.clip();
  g.fillStyle = "#0E0F13"; g.font = "600 10px Inter, sans-serif"; g.fillText(label, x + 5, y + 10.5);
  const iy = y + 16, ih = hh - 19;
  if (isPat) {
    const PLn = Song.patternBeats(d, pat);
    const all = [];
    for (const [cid, cd] of Object.entries(pat.data)) { const cc = Song.channel(d, cid); (cd.steps || []).forEach((on, i) => on && all.push({ s: i / 4, d: 0.25, p: cc ? (cc.root || 60) + d.channels.indexOf(cc) : 60 })); for (const n of cd.notes || []) all.push(n); }
    if (all.length) {
      const lo = Math.min(...all.map((n) => n.p)), hi = Math.max(...all.map((n) => n.p)), rng = Math.max(8, hi - lo + 1);
      g.fillStyle = hexA(TH.text, 0.8);
      for (let base = -(c.off || 0); base < c.len; base += PLn) for (const n of all) {
        const nx = x + (base + n.s) * PL.ppb; if (nx > x + w) continue;
        g.fillRect(nx, iy + ih - ((n.p - lo + 1) / rng) * ih, Math.max(1.5, n.d * PL.ppb - 1), Math.max(1.5, ih / rng));
      }
    }
  } else {
    const buf = E.buffers.get(ch.file);
    const pk = buf && buf !== "loading" ? peaksOf(buf) : null;
    if (pk) {
      g.fillStyle = hexA(TH.text, 0.8);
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
/* keep the playhead in view while the song plays (page-flip, like FL) */
function plFollow(b) {
  if (!PL.scroller || PL.drag) return;
  const x = PL.hw + b * PL.ppb, sx = PL.scroller.scrollLeft, vw = PL.area.clientWidth;
  if (x > sx + vw - 30 || x < sx + PL.hw) PL.scroller.scrollLeft = Math.max(0, x - PL.hw - 40);
}
function plSnap() { return S.snap === 0 ? 0 : Math.max(S.snap, PL.ppb < 10 ? sig(S.d) : PL.ppb < 30 ? 1 : S.snap); }
function plDown(e) {
  if (onScrollbar(e, PL.scroller) || e.button === 1) return; // the scrollbars only scroll; the middle button pans
  const p = plPos(e), d = S.d;
  if (p.inRuler && !p.inHead) {
    if (d.mode !== "song") edit((dd) => (dd.mode = "song"));
    const seek = (ev) => { const q = plPos(ev); const b = Math.max(0, ev.shiftKey ? q.beat : snapTo(q.beat, plSnap() || 1)); S.songPos = b; E.seek(b); drawPlaylist(); };
    seek(e);
    const up = () => { window.removeEventListener("pointermove", seek); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", seek); window.addEventListener("pointerup", up);
    return;
  }
  if (p.inHead) {
    if (p.track < 0 || p.track >= d.playlist.tracks.length) return;
    if (p.vx > PL.hw - 24) edit((dd) => (dd.playlist.tracks[p.track].mute = !dd.playlist.tracks[p.track].mute));
    else if (e.button === 2) Menu.open(trackMenu(p.track), e.clientX, e.clientY);
    return;
  }
  if (p.track < 0) return;
  if (e.button === 2) { plRight(e, p); return; }
  if (PL.tool === "del") { if (p.clip) edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.id !== p.clip.id))); else plEraseDrag(e); return; }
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
/* right button: click = menu, drag = erase clips (FL style) */
function plRight(e, p) {
  const x0 = e.clientX, y0 = e.clientY;
  let erasing = false;
  const mv = (ev) => {
    if (!erasing && Math.abs(ev.clientX - x0) + Math.abs(ev.clientY - y0) > 5) { erasing = true; if (p.clip) editQuiet((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.id !== p.clip.id)), true); }
    if (erasing) { const q = plPos(ev); if (q.clip) { editQuiet((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.id !== q.clip.id)), true); drawPlaylist(); } }
  };
  const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); if (erasing) commit(); else if (p.clip) { PL.sel = p.clip.id; drawPlaylist(); Menu.open(clipMenu(p.clip), x0, y0); } else Menu.open(plEmptyMenu(p), x0, y0); };
  window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
}
function clipMenu(c) {
  const d = S.d, isPat = c.kind === "pattern", pat = isPat ? d.patterns.find((x) => x.id === c.ref) : null, ch = !isPat ? Song.channel(d, c.ref) : null;
  const upd = (fn) => edit((dd) => { const x = dd.playlist.clips.find((y) => y.id === c.id); if (x) fn(x, dd); });
  return [{ header: isPat ? pat?.name : ch?.name },
    { label: isPat ? "Open in the channel rack" : "Open channel", on: () => { if (isPat) { selectPattern(c.ref); openRack(); } else openChannel(c.ref); } },
    isPat ? { label: "Open in the piano roll", on: () => { selectPattern(c.ref); openPiano(); } } : null,
    isPat ? { label: "Rename pattern…", on: async () => { const n = await ask("Rename pattern", pat.name); if (n) edit((dd) => (dd.patterns.find((x) => x.id === c.ref).name = n)); } } : null,
    { label: "Color", sub: colorMenu((col) => edit((dd) => { if (isPat) dd.patterns.find((x) => x.id === c.ref).color = col; else Song.channel(dd, c.ref).color = col; })) },
    isPat ? { label: "Make unique", on: () => edit((dd) => { const src = dd.patterns.find((x) => x.id === c.ref); const np = JSON.parse(JSON.stringify(src)); np.id = uid(); np.name = src.name + " (u)"; dd.patterns.push(np); dd.playlist.clips.find((x) => x.id === c.id).ref = np.id; }) } : null,
    "-",
    { label: "Duplicate after", key: "Ctrl+B", on: () => edit((dd) => { const x = dd.playlist.clips.find((y) => y.id === c.id); dd.playlist.clips.push({ ...x, id: uid(), start: x.start + x.len }); }) },
    { label: c.mute ? "Unmute" : "Mute", on: () => upd((x) => (x.mute = !x.mute)) },
    isPat ? { label: "Fit to pattern length", on: () => upd((x, dd) => (x.len = Song.patternBeats(dd, pat))) } : null,
    { label: "Split at the playhead", disabled: !(E.position() > c.start && E.position() < c.start + c.len), on: () => edit((dd) => { const x = dd.playlist.clips.find((y) => y.id === c.id); const at = snapTo(E.position(), plSnap() || 0.25); const right = { ...x, id: uid(), start: at, len: x.start + x.len - at, off: (x.off || 0) + (x.kind === "audio" ? ((at - x.start) * 60) / Number(dd.bpm) : at - x.start) }; x.len = at - x.start; dd.playlist.clips.push(right); }) },
    "-",
    { label: "Delete", key: "Del", cls: "danger", on: () => edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((x) => x.id !== c.id))) },
    isPat ? { label: "Delete every clip of this pattern", cls: "danger", on: () => edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((x) => !(x.kind === "pattern" && x.ref === c.ref)))) } : null];
}
function plEmptyMenu(p) {
  const d = S.d;
  return [{ header: `Track ${p.track + 1} · bar ${Math.floor(p.beat / sig(d)) + 1}` },
    { label: `Place “${Song.pattern(d).name}” here`, on: () => edit((dd) => { dd.playlist.clips.push({ id: uid(), track: p.track, kind: "pattern", ref: dd.current_pattern, start: Math.max(0, floorTo(p.beat, plSnap() || 0.25)), len: Song.patternBeats(dd, Song.pattern(dd)), off: 0 }); dd.mode = "song"; }) },
    { label: "Place pattern", sub: d.patterns.map((pt) => ({ label: pt.name, color: pt.color, on: () => edit((dd) => { dd.playlist.clips.push({ id: uid(), track: p.track, kind: "pattern", ref: pt.id, start: Math.max(0, floorTo(p.beat, plSnap() || 0.25)), len: Song.patternBeats(dd, pt), off: 0 }); dd.mode = "song"; }) })) },
    { label: "Import audio here…", on: async () => { for (const f of await pickFile("audio/*", true)) { const fd = new FormData(); fd.append("file", f); try { const r = await api("POST", "/api/media/upload", null, fd); await addAudioClip(r.src, r.name, Math.max(0, floorTo(p.beat, 1)), p.track); } catch (er) { toast(er.message, true); } } } },
    { label: "Play from here", on: () => { if (d.mode !== "song") edit((dd) => (dd.mode = "song")); E.seek(Math.max(0, floorTo(p.beat, 1))); if (!E.playing) startPlay(); } },
    "-", { label: "Tool", sub: [["draw", "Draw", "P"], ["paint", "Paint", "B"], ["del", "Delete", "D"], ["mute", "Mute", "T"]].map(([k, l, key]) => ({ label: l, key, checked: PL.tool === k, on: () => { PL.tool = k; WM.render("playlist"); } })) },
    { label: "Track", sub: trackMenu(p.track).slice(1) }];
}
function trackMenu(i) {
  const d = S.d, t = d.playlist.tracks[i];
  return [{ header: t.name },
    { label: "Rename…", on: async () => { const n = await ask("Rename track", t.name); if (n) edit((dd) => (dd.playlist.tracks[i].name = n)); } },
    { label: t.mute ? "Unmute" : "Mute", on: () => edit((dd) => (dd.playlist.tracks[i].mute = !t.mute)) },
    { label: "Solo", on: () => edit((dd) => { const solo = dd.playlist.tracks.every((x, j) => (j === i ? !x.mute : x.mute)); dd.playlist.tracks.forEach((x, j) => (x.mute = solo ? false : j !== i)); }) },
    { label: "Insert a track above", on: () => edit((dd) => { dd.playlist.tracks.splice(i, 0, { name: `Track ${dd.playlist.tracks.length + 1}`, mute: false }); dd.playlist.clips.forEach((c) => { if (c.track >= i) c.track++; }); }) },
    { label: "Add a track at the end", on: () => edit((dd) => dd.playlist.tracks.push({ name: `Track ${dd.playlist.tracks.length + 1}`, mute: false })) },
    "-", { label: "Delete clips on this track", cls: "danger", on: () => edit((dd) => (dd.playlist.clips = dd.playlist.clips.filter((c) => c.track !== i))) }];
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
  WM.open("piano", { icon: "piano", title: () => `Piano roll · ${Song.channel(S.d, S.selCh)?.name || ""}`, keep: true, x: 200, y: 60, w: 980, h: 520, color: "#FF5A3C", render: renderPiano, onResize: () => drawPiano() });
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
    h("button", { class: "tbtn sm", "data-hint": "Remove every note of this channel in this pattern", onclick: () => editNotes(() => []) }, "Clear"), ...loopRecButtons("piano"));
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
  const ch = Song.channel(d, S.selCh), color = ch?.color || TH.accent;
  g.fillStyle = TH.cvBg; g.fillRect(0, 0, vw, vh);
  g.save(); g.beginPath(); g.rect(kw, rh, vw - kw, velTop - rh); g.clip();
  for (let p = PR.lo; p <= PR.hi; p++) { const y = rh + (PR.hi - p) * kh - sy; if (y > velTop || y + kh < rh) continue; g.fillStyle = isBlack(p) ? TH.prBlack : TH.prWhite; g.fillRect(kw, y, vw, kh); g.fillStyle = p % 12 === 0 ? TH.gridBar : TH.gridLine; g.fillRect(kw, y + kh - 1, vw, 1); }
  const q = S.snap || 0.25;
  for (let b = Math.floor(sx / ppb / q) * q; b * ppb < sx + vw; b += q) { const x = kw + b * ppb - sx; g.fillStyle = Math.abs(b % sg) < 1e-6 ? TH.gridBar : Math.abs(b % 1) < 1e-6 ? TH.gridBeat : TH.rowA; g.fillRect(Math.round(x), rh, 1, velTop); }
  g.fillStyle = hexA(TH.bg, 0.55); g.fillRect(kw + PLn * ppb - sx, rh, vw, velTop);
  for (const n of notes) {
    const x = kw + n.s * ppb - sx, y = rh + (PR.hi - n.p) * kh - sy, w = n.d * ppb;
    if (x > vw || x + w < kw || y > velTop || y + kh < rh) continue;
    const sel = PR.sel.has(n.id);
    const grd = g.createLinearGradient(0, y, 0, y + kh); grd.addColorStop(0, sel ? TH.keyW : color); grd.addColorStop(1, sel ? TH.muted : shade(color, -30));
    g.fillStyle = grd; roundRect(g, x + 0.5, y + 1, Math.max(3, w - 1), kh - 2, 3); g.fill();
    g.strokeStyle = "#0E0F13AA"; g.lineWidth = 1; g.stroke();
    if (w > 28 && kh >= 12) { g.fillStyle = "#0E0F13"; g.font = "9px Inter, sans-serif"; g.fillText(noteName(n.p), x + 4, y + kh - 3.5); }
  }
  if (d.mode !== "song") { const px = kw + E.position() * ppb - sx; g.fillStyle = TH.text; g.fillRect(Math.round(px), rh, 2, velTop); }
  if (PR.box) { g.strokeStyle = TH.text; g.setLineDash([4, 3]); g.strokeRect(PR.box.x0, PR.box.y0, PR.box.x1 - PR.box.x0, PR.box.y1 - PR.box.y0); g.setLineDash([]); }
  g.restore();
  // velocity lane
  g.fillStyle = TH.bg; g.fillRect(kw, velTop, vw, PR.vh);
  g.fillStyle = TH.ruler; g.fillRect(0, velTop, vw, 1);
  g.save(); g.beginPath(); g.rect(kw, velTop, vw - kw, PR.vh); g.clip();
  for (const n of notes) { const x = kw + n.s * ppb - sx, hh = ((n.v ?? 100) / 127) * (PR.vh - 10); g.fillStyle = PR.sel.has(n.id) ? TH.text : color; g.fillRect(x, vh - hh - 2, 3, hh); g.beginPath(); g.arc(x + 1.5, vh - hh - 2, 3, 0, 7); g.fill(); }
  g.restore();
  // ruler
  g.fillStyle = TH.ruler; g.fillRect(kw, 0, vw, rh); g.fillStyle = TH.muted; g.font = "11px JetBrains Mono, monospace";
  for (let b = Math.floor(sx / ppb / sg) * sg; b * ppb < sx + vw; b += sg) { const x = kw + b * ppb - sx; if (x < kw) continue; g.fillText(String(b / sg + 1), x + 3, 15); g.fillRect(Math.round(x), 16, 1, 6); }
  // keys
  g.save(); g.beginPath(); g.rect(0, rh, kw, velTop - rh); g.clip();
  for (let p = PR.lo; p <= PR.hi; p++) {
    const y = rh + (PR.hi - p) * kh - sy; if (y > velTop || y + kh < rh) continue;
    const pressed = S.pressed && S.pressed.has(p);
    g.fillStyle = pressed ? color : isBlack(p) ? TH.keyB : TH.keyW; g.fillRect(0, y, isBlack(p) ? kw * 0.62 : kw, kh - 1);
    if (isBlack(p)) { g.fillStyle = TH.keyW; g.fillRect(kw * 0.62, y, kw * 0.38, kh - 1); }
    if (p % 12 === 0) { g.fillStyle = "#0E0F13"; g.font = "9px Inter, sans-serif"; g.fillText(noteName(p), kw - 24, y + kh - 3); }
  }
  g.restore();
  g.fillStyle = TH.ruler; g.fillRect(0, 0, kw, rh); g.fillRect(0, velTop, kw, PR.vh);
  g.fillStyle = TH.muted; g.font = "10px Inter, sans-serif"; g.fillText("Velocity", 6, velTop + 16);
}
function shade(hex, amt) { const n = parseInt(hex.slice(1), 16); const c = (v) => clamp(v + amt, 0, 255); return `rgb(${c(n >> 16)},${c((n >> 8) & 255)},${c(n & 255)})`; }
function prDown(e) {
  if (onScrollbar(e, PR.scroller) || e.button === 1) return; // the scrollbars only scroll; the middle button pans
  const p = prPos(e);
  PR.scroller.focus?.();
  if (p.zone === "keys") { if (p.pitch >= PR.lo && p.pitch <= PR.hi) { E.keyOn(S.selCh, p.pitch, 100); const up = () => { E.keyOff(S.selCh, p.pitch); window.removeEventListener("pointerup", up); }; window.addEventListener("pointerup", up); } return; }
  if (p.zone === "ruler") { if (S.d.mode !== "pat") edit((d) => (d.mode = "pat")); E.seek(Math.max(0, Math.floor(p.beat))); return; }
  if (p.zone === "vel") { prVelDrag(e); return; }
  const q = S.snap || 0.25;
  if (e.button === 2 || PR.tool === "del") {
    const del = (pp) => { if (pp.note) editNotes((ns) => ns.filter((n) => n.id !== pp.note.id), true); };
    const right = e.button === 2, x0 = e.clientX, y0 = e.clientY;
    let moved = !right;
    if (!right) del(p);
    const mv = (ev) => { if (!moved && Math.abs(ev.clientX - x0) + Math.abs(ev.clientY - y0) > 5) { moved = true; del(p); } if (moved) del(prPos(ev)); };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); if (moved) commit(); else Menu.open(p.note ? noteMenu(p.note) : prEmptyMenu(p), x0, y0); };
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
function noteMenu(n) {
  if (!PR.sel.has(n.id)) { PR.sel = new Set([n.id]); drawPiano(); }
  const ids = new Set(PR.sel), many = ids.size > 1;
  const map = (fn) => editNotes((ns) => ns.map((x) => (ids.has(x.id) ? fn(x) : x)));
  return [{ header: many ? `${ids.size} notes` : `${noteName(n.p)} · velocity ${n.v ?? 100}` },
    { label: "Velocity…", on: async () => { const v = parseInt(await ask("Velocity (1-127)", String(n.v ?? 100))); if (v >= 1 && v <= 127) map((x) => ({ ...x, v })); } },
    { label: "Length", sub: [[4, "1 bar"], [2, "1/2"], [1, "1/4"], [0.5, "1/8"], [0.25, "1/16"], [0.125, "1/32"]].map(([v, l]) => ({ label: l, on: () => map((x) => ({ ...x, d: v })) })) },
    { label: "Transpose", sub: [[12, "+1 octave"], [7, "+5th"], [1, "+1 semitone"], [-1, "−1 semitone"], [-7, "−5th"], [-12, "−1 octave"]].map(([v, l]) => ({ label: l, on: () => map((x) => ({ ...x, p: clamp(x.p + v, 0, 127) })) })) },
    { label: "Duplicate after", on: () => { const sel = prNotes().filter((x) => ids.has(x.id)); const span = Math.max(...sel.map((x) => x.s + x.d)) - Math.min(...sel.map((x) => x.s)); const add = sel.map((x) => ({ ...x, id: uid(), s: x.s + span })); editNotes((ns) => [...ns, ...add]); PR.sel = new Set(add.map((x) => x.id)); } },
    { label: "Quantize", on: quantizeNotes },
    { label: "Make legato", on: () => editNotes((ns) => { const sorted = [...ns].sort((a, b) => a.s - b.s); return ns.map((x) => { if (!ids.has(x.id)) return x; const nx = sorted.find((y) => y.s > x.s + 1e-6); return nx ? { ...x, d: nx.s - x.s } : x; }); }) },
    "-", { label: "Select all", key: "Ctrl+A", on: () => { PR.sel = new Set(prNotes().map((x) => x.id)); drawPiano(); } },
    { label: "Copy", key: "Ctrl+C", on: () => { S.noteClip = prNotes().filter((x) => ids.has(x.id)).map((x) => ({ ...x })); toast(`${S.noteClip.length} notes copied`); } },
    { label: "Delete", key: "Del", cls: "danger", on: () => { editNotes((ns) => ns.filter((x) => !ids.has(x.id))); PR.sel.clear(); } }];
}
const CHORDS = { "Major": [0, 4, 7], "Minor": [0, 3, 7], "7th": [0, 4, 7, 10], "Major 7th": [0, 4, 7, 11], "Minor 7th": [0, 3, 7, 10], "Sus4": [0, 5, 7], "Power (5th)": [0, 7, 12], "Diminished": [0, 3, 6], "Hijaz (Arabic)": [0, 1, 4, 7] };
function prEmptyMenu(p) {
  const q = S.snap || 0.25, at = Math.max(0, floorTo(p.beat, q));
  return [{ header: `${noteName(p.pitch)} · beat ${(at + 1).toFixed(2)}` },
    { label: "Add a chord here", sub: Object.entries(CHORDS).map(([nm, iv]) => ({ label: nm, on: () => { const add = iv.map((x) => ({ id: uid(), p: clamp(p.pitch + x, 0, 127), s: at, d: PR.len, v: S.lastVel || 100 })); editNotes((ns) => [...ns, ...add]); PR.sel = new Set(add.map((x) => x.id)); for (const n of add) E.preview(S.selCh, n.p); } })) },
    { label: "Paste here", key: "Ctrl+V", disabled: !S.noteClip?.length, on: () => { const min = Math.min(...S.noteClip.map((n) => n.s)); const add = S.noteClip.map((n) => ({ ...n, id: uid(), s: n.s - min + at })); editNotes((ns) => [...ns, ...add]); PR.sel = new Set(add.map((n) => n.id)); } },
    { label: "Select all", key: "Ctrl+A", on: () => { PR.sel = new Set(prNotes().map((x) => x.id)); drawPiano(); } },
    { label: "Quantize all", on: () => { PR.sel.clear(); quantizeNotes(); } },
    { label: "New note length", sub: [[4, "1 bar"], [2, "1/2"], [1, "1/4"], [0.5, "1/8"], [0.25, "1/16"], [0.125, "1/32"]].map(([v, l]) => ({ label: l, checked: PR.len === v, on: () => { PR.len = v; WM.render("piano"); } })) },
    { label: "Tool", sub: [["draw", "Draw", "P"], ["del", "Delete", "D"]].map(([k, l, key]) => ({ label: l, key, checked: PR.tool === k, on: () => { PR.tool = k; WM.render("piano"); } })) },
    "-", { label: "Clear every note", cls: "danger", on: () => editNotes(() => []) }];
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
function openMixer() { WM.open("mixer", { icon: "mixer", title: "Mixer", keep: true, x: 120, y: 120, w: 1060, h: 440, color: "#E8B04B", render: renderMixer }); }
function stripMenu(i) {
  const d = S.d, m = d.mixer[i], used = d.channels.some((c) => c.insert === i);
  return [{ header: i === 0 ? "Master" : `${i} · ${m.name}` },
    { label: "Rename…", on: async () => { const n = await ask("Rename mixer track", m.name); if (n) edit((dd) => (dd.mixer[i].name = n)); } },
    { label: "Color", sub: colorMenu((c) => edit((dd) => (dd.mixer[i].color = c))) },
    i ? { label: "Route to", sub: d.mixer.map((x, j) => j !== i && { label: j === 0 ? "Master" : `${j} · ${x.name}`, checked: (m.route || 0) === j, on: () => edit((dd) => (dd.mixer[i].route = j)) }) } : null,
    { label: m.mute ? "Unmute" : "Mute", on: () => edit((dd) => (dd.mixer[i].mute = !m.mute)) },
    i ? { label: m.solo ? "Unsolo" : "Solo", on: () => edit((dd) => (dd.mixer[i].solo = !m.solo)) } : null,
    i ? { label: m.armed ? "Disarm recording" : "Arm for recording", on: () => edit((dd) => { dd.mixer.forEach((x) => (x.armed = false)); dd.mixer[i].armed = !m.armed; }) } : null,
    "-", { label: "Reset volume and pan", on: () => edit((dd) => { dd.mixer[i].vol_db = 0; dd.mixer[i].pan = 0; }) },
    { label: "Add effect", sub: fxMenu(i, null) },
    { label: "Remove all effects", disabled: !m.fx.length, on: () => edit((dd) => (dd.mixer[i].fx = [])) },
    "-", { label: "Delete this track", cls: "danger", disabled: i === 0 || used || i !== d.mixer.length - 1, on: () => edit((dd) => { dd.mixer.pop(); if (S.selInsert >= dd.mixer.length) S.selInsert = dd.mixer.length - 1; }) }];
}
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
    const s = h("div", { class: "strip" + (sel ? " sel" : "") + (i === 0 ? " master" : "") + (m.mute ? " muted" : "") + (m.armed ? " armed" : ""), style: { "--c": m.color || "transparent" }, onclick: () => { S.selInsert = i; renderMixer(body); } },
      h("div", { class: "scolor" }),
      h("div", { class: "snum" }, i === 0 ? "M" : String(i)),
      h("div", { class: "sname", title: m.name, ondblclick: async () => { const n = await ask("Rename mixer track", m.name); if (n) edit((dd) => (dd.mixer[i].name = n)); } }, m.name),
      h("div", { class: "srow" }, led(!m.mute, () => edit((dd) => (dd.mixer[i].mute = !m.mute)), "Mute"), i ? h("button", { class: "solo" + (m.solo ? " on" : ""), "data-tip": "Solo", onclick: (e) => { e.stopPropagation(); edit((dd) => (dd.mixer[i].solo = !m.solo)); } }, "S") : null),
      knob({ size: 28, label: "Pan", min: -1, max: 1, def: 0, value: m.pan || 0, bipolar: true, fmt: (v) => (Math.abs(v) < 0.01 ? "Center" : v < 0 ? Math.round(-v * 100) + "% left" : Math.round(v * 100) + "% right"), onInput: (v) => editQuiet((dd) => (dd.mixer[i].pan = v)), onChange: commit }),
      h("div", { class: "fwrap" }, meter, fader({ min: -60, max: 6, def: 0, value: m.vol_db || 0, height: 150, label: `${m.name} volume`, onInput: (v) => editQuiet((dd) => (dd.mixer[i].vol_db = v)), onChange: commit })),
      h("div", { class: "sdb" }, (m.vol_db > 0 ? "+" : "") + (m.vol_db || 0).toFixed(1)),
      h("div", { class: "sfx" + (m.fx.length ? " has" : "") }, m.fx.length ? `${m.fx.length} FX` : "–"),
      i ? h("button", { class: "route", "data-tip": "Send this track to…", onclick: (e) => { e.stopPropagation(); Menu.at(e.currentTarget, d.mixer.map((x, j) => j !== i && { label: j === 0 ? "Master" : `${j} · ${x.name}`, checked: (m.route || 0) === j, on: () => edit((dd) => (dd.mixer[i].route = j)) })); } }, "→ " + ((m.route || 0) === 0 ? "M" : m.route)) : h("div", { class: "route ghost" }, "OUT"),
      feeds ? h("div", { class: "feeds" }, `${feeds} ch`) : null);
    s.addEventListener("contextmenu", (e) => { if (e.defaultPrevented) return; e.preventDefault(); S.selInsert = i; Menu.open(stripMenu(i), e.clientX, e.clientY); });
    s.addEventListener("dragover", (e) => e.preventDefault());
    s.addEventListener("drop", (e) => { e.preventDefault(); const dd = dragData(e); if (dd && (dd.kind === "fx" || dd.kind === "vstfx")) addFx(i, dd.kind === "fx" ? { type: dd.type } : { type: "vst", p: dd.p }); });
    strips.append(s);
  });
  strips.append(h("button", { class: "strip add", "data-tip": "Add a mixer track", onclick: () => edit((dd) => dd.mixer.push(newInsert(dd.mixer.length))) }, "+"));
  // FL-style effect slots for the selected track
  const m = d.mixer[S.selInsert];
  const slots = h("div", { class: "slots" });
  for (let k = 0; k < Math.max(10, m.fx.length + 1); k++) {
    const f = m.fx[k];
    let slot;
    if (!f) slot = h("div", { class: "slot empty", "data-hint": "Click to add an effect, or drop one here", onclick: (e) => Menu.at(e.currentTarget, fxMenu(S.selInsert, k)), oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); Menu.open(fxMenu(S.selInsert, k), e.clientX, e.clientY); } },
      h("span", { class: "snumb" }, k + 1), h("span", {}, "Slot " + (k + 1)), h("span", { class: "sarrow" }, "▾"));
    else {
      const name = f.type === "vst" ? f.name : EFFECTS[f.type]?.label || f.type;
      slot = h("div", { class: "slot" + (f.enabled === false ? " off" : ""), oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); slotMenu(S.selInsert, f, e.clientX, e.clientY); } },
        h("span", { class: "snumb" }, k + 1),
        led(f.enabled !== false, () => edit((dd) => { const x = dd.mixer[S.selInsert].fx.find((y) => y.id === f.id); x.enabled = x.enabled === false; }), "Enable / bypass"),
        h("button", { class: "slotname", "data-hint": "Open · right-click for options", onclick: () => openFx(S.selInsert, f.id) }, name),
        f.type !== "vst" ? knob({ size: 20, small: true, label: "Mix", min: 0, max: 1, def: 1, value: f.mix ?? 1, fmt: (v) => Math.round(v * 100) + "% wet", onInput: (v) => editQuiet((dd) => (dd.mixer[S.selInsert].fx.find((y) => y.id === f.id).mix = v)), onChange: commit }) : null,
        h("button", { class: "wbtn", "aria-label": "Effect options", onclick: (e) => slotMenu(S.selInsert, f, e.clientX, e.clientY) }, "▾"));
    }
    slot.addEventListener("dragover", (e) => { e.preventDefault(); slot.classList.add("drop"); });
    slot.addEventListener("dragleave", () => slot.classList.remove("drop"));
    slot.addEventListener("drop", (e) => { e.preventDefault(); e.stopPropagation(); slot.classList.remove("drop"); const dd = dragData(e); if (dd && (dd.kind === "fx" || dd.kind === "vstfx")) addFx(S.selInsert, dd.kind === "fx" ? { type: dd.type } : { type: "vst", p: dd.p }, k); });
    slots.append(slot);
  }
  const panel = h("div", { class: "fxpanel" }, h("div", { class: "fxhead" }, h("b", {}, S.selInsert === 0 ? "Master" : `${S.selInsert} · ${m.name}`),
    h("button", { class: "tbtn sm" + (m.armed ? " on rec" : ""), "data-tip": "Record your microphone into this mixer track (arm, then press Record and Play)", onclick: () => edit((dd) => { dd.mixer.forEach((x) => (x.armed = false)); dd.mixer[S.selInsert].armed = !m.armed; }) }, "🎙 Arm")),
    slots, m.fx.some((f) => f.type === "vst") ? h("small", { class: "muted" }, "Tracks with VST effects are processed by the engine a moment after each change.") : null);
  body.append(strips, panel);
}
function fxMenu(insert, index) {
  const groups = {};
  for (const [k, v] of Object.entries(EFFECTS)) (groups[v.group || "Other"] = groups[v.group || "Other"] || []).push({ label: v.label, on: () => addFx(insert, { type: k }, index) });
  const order = ["Vocal", "Dynamics", "Tone", "Space", "Movement", "Color", "Other"].filter((g) => groups[g]);
  return [{ label: "Plugin library…", key: "F8", on: () => openLibrary("effects") }, { header: "Built-in" }, ...order.map((g) => ({ label: g, sub: groups[g] })),
    { label: "Mix and master chains", sub: Object.keys(FX_CHAINS).map((n) => ({ label: n, on: () => addFxChain(insert, n, index) })) },
    "-", { header: "VST3" }, ...S.plugins.filter((p) => !p.is_instrument).map((p) => ({ label: p.name, on: () => addFx(insert, { type: "vst", p }, index) })),
    { label: "Get free plugins…", on: () => openSettings("plugins") }];
}
function slotMenu(insert, f, x, y) {
  const idx = S.d.mixer[insert].fx.findIndex((z) => z.id === f.id);
  Menu.open([{ header: f.type === "vst" ? f.name : EFFECTS[f.type]?.label }, { label: "Open", on: () => openFx(insert, f.id) },
    { label: f.enabled === false ? "Enable" : "Bypass", on: () => edit((dd) => { const z = dd.mixer[insert].fx.find((y) => y.id === f.id); z.enabled = z.enabled === false; }) },
    { label: "Replace", sub: (function wrap(list) { return list.map((it) => it && it.sub ? { ...it, sub: wrap(it.sub) } : it && it.on ? { ...it, on: () => { removeFx(insert, f.id); it.on(); } } : it); })(fxMenu(insert, idx)) },
    { label: "Move up", on: () => moveFx(insert, f.id, -1) }, { label: "Move down", on: () => moveFx(insert, f.id, 1) },
    { label: "Copy to the master", on: () => edit((dd) => dd.mixer[0].fx.push({ ...JSON.parse(JSON.stringify(f)), id: uid() })) }, "-", { label: "Remove", cls: "danger", on: () => removeFx(insert, f.id) }], x, y);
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
/* adds a ready-made chain of built-in effects in one step */
function addFxChain(insert, name, index) {
  const chain = FX_CHAINS[name]; if (!chain) return;
  edit((d) => {
    while (insert >= d.mixer.length) d.mixer.push(newInsert(d.mixer.length));
    const fx = d.mixer[insert].fx, at = index == null || index > fx.length ? fx.length : index;
    fx.splice(at, 0, ...chain.map(([type, p]) => ({ id: uid(), type, params: { ...fxDefaults(type), ...p }, enabled: true })));
  });
  S.selInsert = insert;
  if (!WM.isOpen("mixer")) openMixer();
  toast(`${name} added (${chain.length} effects). Open any of them to adjust.`);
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
  WM.open("ch:" + id, { icon: (() => { const c = Song.channel(S.d, id); return c?.type === "vst" ? "plug" : INSTRUMENTS[c?.type === "sampler" ? "sampler" : c?.synth]?.glyph || "note"; })(), title: () => { const c = Song.channel(S.d, id); return c ? `${c.name} · ${c.type === "vst" ? "VST3" : INSTRUMENTS[c.type === "sampler" ? "sampler" : c.synth]?.label}` : ""; },
    x: 280, y: 60, w: 760, h: INSTRUMENTS[ch.synth]?.skin ? 600 : 540, color: ch.color, render: (b) => renderChannel(b, id), onClose: () => { if (S.scopes) { delete S.scopes["ch:" + id]; delete S.scopes["viz:" + id]; } if (ch.type === "vst") VstLink.editor(id, "close"); } });
}
function renderChannel(body, id) {
  const d = S.d, ch = Song.channel(d, id);
  if (!ch) { WM.close("ch:" + id); return; }
  body.innerHTML = "";
  const type = ch.type === "sampler" ? "sampler" : ch.synth;
  const I = INSTRUMENTS[type];
  body.className = "wbody chwin" + (I?.skin ? " skin skin-" + I.skin : "");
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
  if (ch.type === "vst") { renderVstSlot(body, ch, id, null); body.append(pianoKeys(id)); return; }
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
  if (I.skin) body.append(h("div", { class: "nameplate" }, glyphSvg(I.glyph || "note", "currentColor", 26), h("div", { class: "col", style: { gap: "1px" } }, h("b", {}, I.label), h("small", {}, I.about)), h("span", { class: "spacer" }), h("span", { class: "fam" }, I.family || "")));
  body.append(bar);
  if (type === "real") body.append(realPanel(ch, id));
  const viz = instViz(type, id);
  const top = h("div", { class: "vizrow" + (viz ? " skinned" : "") }, viz || scope);
  if (viz) top.append(scope);
  else if (type === "sampler") top.append(sampleView(ch, id));
  else if (type === "osc3") top.append(oscView(resolveParams(type, ch.preset, ch.params)), envView(resolveParams(type, ch.preset, ch.params)));
  else top.append(envView(resolveParams(type, ch.preset, ch.params)));
  body.append(top);
  if (type === "citra") { body.append(citraPanel(ch, id), pianoKeys(id)); return; }
  const values = resolveParams(type, ch.preset, ch.params);
  body.append(paramPanel(cls.DEFS, values, (k, v, done) => {
    const f = (dd) => { const c = Song.channel(dd, id); c.params = { ...(c.params || {}), [k]: v }; };
    if (done) {
      edit(f, { skip: "ch:" + id }); const now = resolveParams(type, Song.channel(S.d, id).preset, Song.channel(S.d, id).params);
      const ov = $(".oscview", body); if (ov) ov.replaceWith(oscView(now));
      const ev = $(".envview:not(.oscview)", body); if (ev && type !== "sampler") ev.replaceWith(envView(now));
    }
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
/* one cycle of each oscillator and of the mix, so the shapes are easy to see */
function oscView(p) {
  const cv = h("canvas", { class: "envview oscview", "data-hint": "The three oscillators (thin lines) and what they make together (thick line)" });
  const shape = (w, x) => {
    x = x - Math.floor(x);
    switch (w) {
      case "sine": return Math.sin(2 * Math.PI * x);
      case "triangle": return 1 - 4 * Math.abs(x - 0.5);
      case "sawtooth": return 2 * x - 1;
      case "square": return x < 0.5 ? 1 : -1;
      case "pulse": return x < 0.25 ? 1 : -0.6;
      case "thin pulse": return x < 0.1 ? 1 : -0.3;
      case "organ": return [[1, 1], [2, 0.8], [3, 0.6], [4, 0.45], [6, 0.3], [8, 0.25]].reduce((a, [n, k]) => a + k * Math.sin(2 * Math.PI * n * x), 0) / 2.4;
      case "bell": return [[1, 1], [2, 0.5], [3, 0.15], [5, 0.35], [7, 0.12], [9, 0.2]].reduce((a, [n, k]) => a + k * Math.sin(2 * Math.PI * n * x), 0) / 1.8;
      case "noise": return Math.sin(x * 9871.3) * Math.cos(x * 3121.7);
      default: return 0;
    }
  };
  requestAnimationFrame(() => {
    if (!cv.isConnected) return;
    const w = cv.clientWidth, hh = cv.clientHeight, g = fitCanvas(cv, w, hh), mid = hh / 2, amp = hh * 0.38;
    g.fillStyle = "#12141A"; g.fillRect(0, 0, w, hh);
    g.strokeStyle = "#ffffff14"; g.beginPath(); g.moveTo(0, mid); g.lineTo(w, mid); g.stroke();
    const cols = ["#FF5A3C", "#2FD3B5", "#E8B04B"], cyc = 2;
    const mix = new Float32Array(w); let tot = 0;
    [1, 2, 3].forEach((o, i) => {
      const lvl = p[`o${o}_level`]; if (lvl <= 0) return; tot += lvl;
      const ratio = Math.pow(2, p[`o${o}_coarse`] / 12);
      g.strokeStyle = cols[i] + "88"; g.lineWidth = 1; g.beginPath();
      for (let x = 0; x < w; x++) { const v = shape(p[`o${o}_wave`], (x / w) * cyc * ratio) * lvl; mix[x] += v; x ? g.lineTo(x, mid - v * amp) : g.moveTo(x, mid - v * amp); }
      g.stroke();
    });
    if (p.sub > 0) { tot += p.sub; for (let x = 0; x < w; x++) mix[x] += Math.sin(Math.PI * (x / w) * cyc) * p.sub; }
    g.strokeStyle = "#F3F1EC"; g.lineWidth = 2; g.beginPath();
    for (let x = 0; x < w; x++) { const v = mix[x] / Math.max(1, tot); x ? g.lineTo(x, mid - v * amp) : g.moveTo(x, mid - v * amp); }
    g.stroke();
    g.fillStyle = "#A6A9B4"; g.font = "10px Inter"; g.fillText("OSCILLATORS", 8, 12);
  });
  return cv;
}
function sampleView(ch, id) {
  const cv = h("canvas", { class: "envview", "data-hint": "The loaded sample. Drop a file here to replace it." });
  const box = h("div", { class: "samplebox" }, cv, h("div", { class: "row" },
    h("button", { class: "btn", onclick: async () => { const [f] = await pickFile("audio/*"); if (!f) return; const fd = new FormData(); fd.append("file", f); const r = await api("POST", "/api/media/upload", null, fd); edit((dd) => { const c = Song.channel(dd, id); c.sample = r.src; c.name = r.name; }); } }, "Load sample…"),
    h("button", { class: "btn" + (resolveParams("sampler", ch.preset, ch.params).track ? " on" : ""), "data-hint": "On: the sample is re-pitched across the keyboard from its root note. Off: every key plays it as it is (best for drums).",
      onclick: () => edit((dd) => { const c = Song.channel(dd, id); const on = resolveParams("sampler", c.preset, c.params).track; c.params = { ...(c.params || {}), track: on ? 0 : 1 }; }) }, "Play across keys"),
    h("button", { class: "btn", "data-hint": "Listen to the sample and set its root note, so every key plays in tune", onclick: async () => {
      const r = detectRoot(await loadSample(Song.channel(S.d, id)?.sample));
      if (r == null) { toast("This sound has no clear pitch (like most drums), so the root note stays as it is.", true); return; }
      const root = Math.max(36, Math.min(84, r));
      edit((dd) => { const c = Song.channel(dd, id); c.root = root; c.params = { ...(c.params || {}), track: 1 }; });
      toast(`Root note set to ${noteName(root)}.`);
    } }, "Find root note"),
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
function pianoKeys(chId, lo = 48, hi = 84, fns) {
  const on = fns ? fns.on : (p, vv) => E.keyOn(chId, p, vv), off = fns ? fns.off : (p) => E.keyOff(chId, p);
  const el = h("div", { class: "pkeys", "data-hint": "Click to play · the computer keyboard plays the selected channel (Ctrl+T)" });
  const whites = [];
  for (let p = lo; p <= hi; p++) if (!isBlack(p)) whites.push(p);
  const ww = 100 / whites.length;
  whites.forEach((p, i) => el.append(h("div", { class: "pk-w", "data-p": p, style: { left: i * ww + "%", width: ww + "%" } }, p % 12 === 0 ? h("span", {}, noteName(p)) : null)));
  for (let p = lo; p <= hi; p++) if (isBlack(p)) { const i = whites.indexOf(p - 1); el.append(h("div", { class: "pk-b", "data-p": p, style: { left: (i + 1) * ww - ww * 0.3 + "%", width: ww * 0.6 + "%" } })); }
  el.addEventListener("pointerdown", (e) => {
    const k = e.target.closest("[data-p]"); if (!k) return;
    e.preventDefault();
    let cur = +k.dataset.p; on(cur, 100); k.classList.add("down");
    const mv = (ev) => { const t = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".pkeys [data-p]"); if (t && +t.dataset.p !== cur) { off(cur); $$(".down", el).forEach((x) => x.classList.remove("down")); cur = +t.dataset.p; on(cur, 100); t.classList.add("down"); } };
    const up = () => { off(cur); $$(".down", el).forEach((x) => x.classList.remove("down")); window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  });
  return el;
}
function markKeys() { for (const k of $$(".pkeys [data-p]")) k.classList.toggle("down", !!S.pressed?.has(+k.dataset.p)); }

/* ---- VST channel / VST effect panels */
/* The plugin's own window, shown inside this Musi-Co window (like FL Studio), with its parameters as a second tab. */
function renderVstSlot(body, item, key, isFx) {
  S.vstTab = S.vstTab || {};
  const tab = S.vstTab[key] || "plugin";
  const l = tab === "plugin" ? VstLink.openFor(item, key, !isFx) : VstLink.ensure(item, key, !isFx);
  const ed = l ? l.editor : { state: "closed" };
  const set = (t) => { S.vstTab[key] = t; if (t === "params" && ed.state === "embedded") VstLink.editor(key, "close"); WM.render(isFx ? `fx:${isFx.insert}:${key}` : "ch:" + key); };
  const tabs = h("div", { class: "vsttabs" },
    h("button", { class: "btn" + (tab === "plugin" ? " on" : ""), "data-hint": "The plugin's own controls", onclick: () => set("plugin") }, "Plugin"),
    h("button", { class: "btn" + (tab === "params" ? " on" : ""), "data-hint": "Every parameter as a knob", onclick: () => set("params") }, "Parameters"),
    h("span", { class: "muted ell" }, item.name || item.path.split(/[\\/]/).pop()),
    h("div", { class: "spacer" }),
    tab === "plugin" && ed.state === "floating" ? h("button", { class: "btn", "data-hint": "Show the plugin inside this window again", onclick: () => VstLink.editor(key, "embed") }, "Put it back inside") : null,
    tab === "plugin" && ed.state === "embedded" ? h("button", { class: "btn", "data-hint": "Let the plugin's window float on its own above Musi-Co", onclick: () => VstLink.editor(key, "float") }, "Float") : null);
  body.append(tabs);
  if (tab === "params") { renderVstPanel(body, item, key, isFx); return; }
  const dpr = window.devicePixelRatio || 1;
  const view = h("div", { class: "vstview" + (ed.state === "embedded" ? " live" : ""), "data-vst": key,
    style: ed.state === "embedded" && ed.w ? { width: Math.ceil(ed.w / dpr) + "px", height: Math.ceil(ed.h / dpr) + "px" } : {} });
  let msg = "Opening the plugin…";
  if (!l || l.dead) msg = (l && l.error) || "The plugin could not be started. Check it in Settings › Plugins.";
  else if (ed.state === "embedded") msg = "Another window covers the plugin. Click here to bring it to the front.";
  else if (ed.state === "floating") msg = "The plugin's window floats above Musi-Co.";
  view.append(h("div", { class: "vsthint" }, msg));
  if (!l || l.dead) view.append(h("button", { class: "btn", style: { marginLeft: "8px" }, onclick: () => { VstLink.failed = {}; VstLink.crashes = {}; if (l) VstLink.drop(key, false); WM.render(isFx ? `fx:${isFx.insert}:${key}` : "ch:" + key); } }, "Try again"));
  body.append(view);
}
function renderVstPanel(body, item, key, isFx) {
  const search = h("input", { type: "search", placeholder: "Filter parameters…", class: "psearch", "aria-label": "Filter parameters" });
  const grid = h("div", { class: "vstgrid" }, h("p", { class: "muted" }, "Loading parameters…"));
  body.append(h("div", { class: "row" }, search, h("small", { class: "muted" }, isFx ? "" : "Play with the computer keyboard (Ctrl+T) or the keys below.")), grid);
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
  WM.open(wid, { icon: f.type === "vst" ? "plug" : (FX_INFO[f.type] || [0, "knob"])[1], title: () => { const x = S.d.mixer[insert]?.fx.find((y) => y.id === fxId); return x ? `${x.type === "vst" ? x.name : EFFECTS[x.type].label} · ${insert === 0 ? "Master" : "Insert " + insert}` : ""; },
    x: 360, y: 120, w: 560, h: f.type === "vst" ? 460 : 380, color: "#C98BFF", render: (b) => renderFx(b, insert, fxId), onClose: () => { if (S.scopes) delete S.scopes[wid]; if (f.type === "vst") VstLink.editor(fxId, "close"); } });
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
  if (f.type === "vst") { renderVstSlot(body, f, fxId, { insert }); return; }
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
    const w = sc.cv.clientWidth, hh = sc.cv.clientHeight;
    if (!w || !hh) continue;
    const g = fitCanvas(sc.cv, w, hh);
    if (sc.draw) { try { sc.draw(g, w, hh); } catch (e) { console.error(e); delete S.scopes[id]; } continue; }
    const an = sc.an && sc.an();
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

/* ================================================================== ZOOM AND PAN (as in FL Studio)
   Ctrl + wheel zooms across, Alt + wheel zooms up and down, both around the spot under the mouse.
   The middle mouse button drags the view. They act on the window under the mouse, whichever is in front. */
const RACK = { zx: 1, zy: 1 }, MIX = { z: 1 }, NAV = { altWheel: false };
/* true when the press is on a native scrollbar of el, so it only scrolls and never draws */
function onScrollbar(e, el) {
  if (!el) return false;
  const r = el.getBoundingClientRect();
  return e.clientX - r.left >= el.clientWidth || e.clientY - r.top >= el.clientHeight;
}
function zoomTo(sc, axis, pos, f, apply) {
  // pos: the mouse in the view, past the fixed headers; the content under it stays under it
  const before = axis === "x" ? sc.scrollLeft : sc.scrollTop;
  const k = apply(f); // returns new size / old size
  const v = Math.max(0, (pos + before) * k - pos);
  if (axis === "x") sc.scrollLeft = v; else sc.scrollTop = v;
}
function plZoom(e, axis, f) {
  const sc = PL.scroller, r = sc.getBoundingClientRect();
  if (axis === "x") zoomTo(sc, "x", Math.max(0, e.clientX - r.left - PL.hw), f, (f) => { const o = PL.ppb; PL.ppb = clamp(o * f, 4, 120); drawPlaylist(true); return PL.ppb / o; });
  else zoomTo(sc, "y", Math.max(0, e.clientY - r.top - PL.rh), f, (f) => { const o = PL.th; PL.th = Math.round(clamp(o * f, 20, 160)); drawPlaylist(true); return PL.th / o; });
  drawPlaylist();
}
function prZoom(e, axis, f) {
  const sc = PR.scroller, r = sc.getBoundingClientRect();
  if (axis === "x") zoomTo(sc, "x", Math.max(0, e.clientX - r.left - PR.kw), f, (f) => { const o = PR.ppb; PR.ppb = clamp(o * f, 12, 400); drawPiano(); return PR.ppb / o; });
  else zoomTo(sc, "y", Math.max(0, e.clientY - r.top - PR.rh), f, (f) => { const o = PR.kh; PR.kh = Math.round(clamp(o * f, 6, 40)); if (PR.kh === o && f !== 1) PR.kh = clamp(o + (f > 1 ? 1 : -1), 6, 40); drawPiano(); return PR.kh / o; });
  drawPiano();
}
function rackZoom(e, axis, f, body) {
  const r = body.getBoundingClientRect(), cs = () => parseFloat(body.style.getPropertyValue(axis === "x" ? "--sw" : "--sh")) || 17;
  zoomTo(body, axis, axis === "x" ? e.clientX - r.left : e.clientY - r.top, f, (f) => {
    const o = cs();
    if (axis === "x") RACK.zx = clamp(RACK.zx * f, 0.4, 4); else RACK.zy = clamp(RACK.zy * f, 0.8, 2.6);
    fitRackSteps(body);
    return (cs() + 2) / (o + 2);
  });
}
function mixZoom(e, f, body) {
  MIX.z = clamp(MIX.z * f, 0.8, 2.2);
  body.style.setProperty("--stripw", Math.round(68 * MIX.z) + "px");
}
/* Ctrl/Alt + wheel anywhere: never zooms the whole app window, only the panel under the mouse */
function onNavWheel(e) {
  if (!(e.ctrlKey || e.altKey) || e.metaKey) return;
  e.preventDefault();
  if (e.target.closest?.(".knob,.fader,.lp-enc,input,select,textarea")) return; // controls keep their own wheel
  const win = e.target.closest?.(".win"), id = win?.dataset.id, dy = e.deltaY || e.deltaX;
  if (!id || !dy) return;
  const axis = e.ctrlKey ? "x" : "y", f = dy < 0 ? 1.15 : 1 / 1.15;
  if (e.altKey) NAV.altWheel = true;
  if (id === "playlist" && PL.scroller) plZoom(e, axis, f);
  else if (id === "piano" && PR.scroller) prZoom(e, axis, f);
  else if (id === "rack") rackZoom(e, axis, f, WM.wins.rack.body);
  else if (id === "mixer") mixZoom(e, f, WM.wins.mixer.body);
  else return;
  e.stopPropagation();
}
/* middle button: drag the view of the panel under the mouse */
function onNavPan(e) {
  if (e.button !== 1) return;
  const win = e.target.closest?.(".win");
  if (!win) return;
  const sc = e.target.closest(".scroller") || win.querySelector(".wbody .strips") && e.target.closest(".strips") || win.querySelector(".wbody");
  if (!sc) return;
  e.preventDefault(); e.stopPropagation();
  WM.focus(win.dataset.id);
  let x = e.clientX, y = e.clientY;
  const prev = sc.style.cursor; sc.style.cursor = "grabbing";
  const mv = (ev) => { sc.scrollLeft -= ev.clientX - x; sc.scrollTop -= ev.clientY - y; x = ev.clientX; y = ev.clientY; };
  const up = () => { sc.style.cursor = prev; window.removeEventListener("pointermove", mv, true); window.removeEventListener("pointerup", up, true); };
  window.addEventListener("pointermove", mv, true); window.addEventListener("pointerup", up, true);
}
/* letting go of Alt after Alt + wheel must not wake the window's menu and take the keys away */
function onNavAltUp(e) { if (e.key === "Alt" && NAV.altWheel) { e.preventDefault(); NAV.altWheel = false; } }

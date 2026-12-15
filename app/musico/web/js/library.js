/* Musi-Co: plugin library (F8), instrument visuals, Citra layers panel, icon library, MCP, support and updates. */
"use strict";

/* ================================================================== PLUGIN LIBRARY (F8) */
const FX_INFO = {
  eq: ["EQ & filter", "waves", "#5B8CFF"], filter: ["EQ & filter", "leaf", "#4FC3F7"], comp: ["Dynamics", "knob", "#E8B04B"], limiter: ["Dynamics", "bolt", "#FF8A3D"], ducker: ["Dynamics", "headphones", "#F2D94E"],
  reverb: ["Space", "cloud", "#8C9BFF"], delay: ["Space", "clock", "#C98BFF"], chorus: ["Modulation", "waves", "#2FD3B5"], widener: ["Modulation", "globe", "#4CC38A"], dist: ["Color", "flame", "#FF5A3C"],
};
const LIB = { cat: "all", q: "" };
function openLibrary(cat) {
  if (cat) LIB.cat = cat;
  WM.open("library", { title: "Plugin library", keep: true, x: 120, y: 40, w: 900, h: 560, color: "#FFB627", render: renderLibrary });
}
function libItems() {
  const items = [];
  for (const [k, v] of Object.entries(INSTRUMENTS)) {
    const presets = Object.keys(v.cls.PRESETS);
    items.push({ kind: "inst", cat: "i:" + (v.family || "Synths"), name: v.label, about: v.about, color: v.color, glyph: v.glyph || "note", tag: `${presets.length} presets`,
      add: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: presets[0], name: k === "sampler" ? "Sampler" : presets[0] }),
      menu: () => presets.map((pr) => ({ label: pr, on: () => addChannel({ type: k === "sampler" ? "sampler" : "synth", synth: k, preset: pr, name: k === "sampler" ? "Sampler" : pr }) })),
      drag: { kind: "inst", synth: k, preset: presets[0] } });
  }
  for (const p of S.plugins.filter((x) => x.is_instrument)) items.push({ kind: "inst", cat: "i:VST3", name: p.name, about: p.vendor || "VST3 instrument", color: "#7E57C2", glyph: "plug", tag: "VST3", add: () => addChannel({ type: "vst", path: p.path, plugin_name: p.plugin_name, name: p.name }), drag: { kind: "vst", p } });
  for (const [k, v] of Object.entries(EFFECTS)) { const [cat, g, c] = FX_INFO[k] || ["Effects", "knob", "#8C9BFF"]; items.push({ kind: "fx", cat: "e:" + cat, name: v.label, about: v.about, color: c, glyph: g, tag: "Effect", add: () => addFx(S.selInsert || 1, { type: k }), drag: { kind: "fx", type: k } }); }
  for (const p of S.plugins.filter((x) => !x.is_instrument)) items.push({ kind: "fx", cat: "e:VST3", name: p.name, about: p.vendor || "VST3 effect", color: "#5E35B1", glyph: "plug", tag: "VST3", add: () => addFx(S.selInsert || 1, { type: "vst", p }), drag: { kind: "vstfx", p } });
  return items;
}
function renderLibrary(body) {
  body.innerHTML = ""; body.classList.add("lib");
  const items = libItems();
  const cats = [...new Set(items.map((i) => i.cat))];
  const navBtn = (k, label, color) => h("button", { class: LIB.cat === k ? "on" : "", style: { "--c": color || "var(--dim)" }, onclick: () => { LIB.cat = k; WM.render("library"); } }, h("i"), label, h("span", { class: "spacer" }), h("small", { class: "muted" }, String(items.filter((x) => k === "all" || (k === "instruments" ? x.kind === "inst" : k === "effects" ? x.kind === "fx" : x.cat === k)).length)));
  const nav = h("nav", {}, navBtn("all", "Everything"), h("h4", {}, "Instruments"), navBtn("instruments", "All instruments", "#FF5A3C"),
    ...cats.filter((c) => c.startsWith("i:")).map((c) => navBtn(c, c.slice(2), items.find((x) => x.cat === c).color)),
    h("h4", {}, "Effects"), navBtn("effects", "All effects", "#8C9BFF"), ...cats.filter((c) => c.startsWith("e:")).map((c) => navBtn(c, c.slice(2), items.find((x) => x.cat === c).color)),
    h("h4", {}, "More"), h("button", { onclick: () => openSettings("plugins") }, glyphSvg("download", "currentColor", 14), "Get free plugins"));
  const q = h("input", { type: "search", placeholder: "Search instruments and effects…", value: LIB.q, class: "grow", "aria-label": "Search the library" });
  const grid = h("div", { class: "grid" });
  const fill = () => {
    grid.innerHTML = "";
    const qq = LIB.q.toLowerCase();
    const list = items.filter((x) => (LIB.cat === "all" || (LIB.cat === "instruments" ? x.kind === "inst" : LIB.cat === "effects" ? x.kind === "fx" : x.cat === LIB.cat)) && (!qq || (x.name + " " + x.about + " " + x.cat).toLowerCase().includes(qq)));
    if (!list.length) grid.append(h("p", { class: "muted" }, "Nothing matches."));
    for (const it of list) {
      const t = h("button", { class: "tile", style: { "--c": it.color }, draggable: "true", "data-hint": `${it.name} · ${it.about}. Click to add${it.kind === "fx" ? " to the selected mixer track" : ""}, right-click for presets, or drag it.` },
        h("div", { class: "art" }, h("span", { class: "kind" }, it.kind === "fx" ? "FX" : it.cat.slice(2).toUpperCase()), glyphSvg(it.glyph, "#fff", 46)), h("b", {}, it.name), h("small", {}, it.about));
      t.addEventListener("click", () => { it.add(); if (it.kind === "fx" && !WM.isOpen("mixer")) openMixer(); });
      t.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open([{ header: it.name }, { label: it.kind === "fx" ? "Add to the selected mixer track" : "Add as a new channel", on: it.add }, ...(it.menu ? ["-", { header: "Presets" }, ...it.menu()] : [])], e.clientX, e.clientY); });
      t.addEventListener("dragstart", (e) => { e.dataTransfer.setData("text/musico", JSON.stringify(it.drag)); e.dataTransfer.effectAllowed = "copy"; });
      grid.append(t);
    }
  };
  q.addEventListener("input", () => { LIB.q = q.value; fill(); });
  q.addEventListener("keydown", (e) => e.stopPropagation());
  body.append(nav, h("div", { class: "libwrap" }, h("div", { class: "ltop" }, q, h("span", { class: "muted" }, S.selInsert ? `Effects go to mixer track ${S.selInsert}` : "")), grid));
  fill();
}

/* ================================================================== INSTRUMENT VISUALS (one per skin) */
const VIZ = {
  bg(g, w, hh, a, b) { const gr = g.createLinearGradient(0, 0, 0, hh); gr.addColorStop(0, a); gr.addColorStop(1, b); g.fillStyle = gr; g.fillRect(0, 0, w, hh); },
  active(inst) { return inst ? [...inst.voices.keys()] : []; },
  recent(inst, now, span = 2) { return inst && inst.hits ? inst.hits.filter((x) => now - x.t < span && now >= x.t) : []; },
  winds(g, w, hh, inst, now, st) {
    VIZ.bg(g, w, hh, "#2B1D10", "#160E07");
    const act = VIZ.active(inst), y = hh / 2, x0 = 24, x1 = w - 24;
    const tube = g.createLinearGradient(0, y - 12, 0, y + 12); tube.addColorStop(0, "#F4D7A1"); tube.addColorStop(0.5, "#C9954F"); tube.addColorStop(1, "#7A5426");
    g.fillStyle = tube; g.beginPath(); g.roundRect(x0, y - 10, x1 - x0, 20, 10); g.fill();
    const pc = act.length ? act[act.length - 1] % 12 : -1, holes = 8, closed = pc < 0 ? 0 : Math.round(8 - (pc / 11) * 8);
    for (let i = 0; i < holes; i++) { const hx = x0 + 70 + i * ((x1 - x0 - 110) / (holes - 1)); g.beginPath(); g.arc(hx, y, 5, 0, 7); g.fillStyle = i < closed ? "#3A2412" : "#1A0F06"; g.fill(); if (i < closed) { g.strokeStyle = "#F8E3B9"; g.lineWidth = 1.5; g.stroke(); } }
    st.p = st.p || [];
    if (act.length) for (let k = 0; k < 3; k++) st.p.push({ x: x1 - 4, y: y + (Math.random() - 0.5) * 16, vx: 1.5 + Math.random() * 2.5, vy: (Math.random() - 0.5) * 0.8, a: 1 });
    st.p = st.p.filter((q) => q.a > 0.02 && q.x < w + 10);
    for (const q of st.p) { q.x += q.vx; q.y += q.vy; q.a *= 0.95; g.fillStyle = `rgba(255,236,200,${q.a * 0.6})`; g.beginPath(); g.arc(q.x, q.y, 2, 0, 7); g.fill(); }
  },
  brass(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#2A2008", "#120D02");
    const cx = w - 70, cy = hh / 2;
    for (const hit of VIZ.recent(inst, now, 1.6)) { const age = now - hit.t, r = 20 + age * 120; g.strokeStyle = `rgba(255,214,102,${Math.max(0, 1 - age / 1.6) * 0.7})`; g.lineWidth = 3; g.beginPath(); g.arc(cx, cy, r, -1.2, 1.2); g.stroke(); }
    const gr = g.createLinearGradient(0, cy - 40, 0, cy + 40); gr.addColorStop(0, "#FFF0B3"); gr.addColorStop(0.45, "#E8B23A"); gr.addColorStop(1, "#8A5A00");
    g.fillStyle = gr; g.beginPath(); g.moveTo(30, cy - 6); g.lineTo(cx - 40, cy - 8); g.quadraticCurveTo(cx - 10, cy - 12, cx, cy - 40); g.lineTo(cx, cy + 40); g.quadraticCurveTo(cx - 10, cy + 12, cx - 40, cy + 8); g.lineTo(30, cy + 6); g.closePath(); g.fill();
    g.fillStyle = "#5A3A00"; g.beginPath(); g.ellipse(cx, cy, 8, 40, 0, 0, 7); g.fill();
    const act = VIZ.active(inst); for (let i = 0; i < 3; i++) { g.fillStyle = act.length && (act[0] + i) % 3 === 0 ? "#FFF5CC" : "#B07D1A"; g.fillRect(90 + i * 26, cy - 22, 12, 14); }
  },
  strings(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#3A1A0C", "#1A0A04");
    const act = VIZ.active(inst), names = ["G", "D", "A", "E"];
    for (let s = 0; s < 4; s++) {
      const y = 22 + s * ((hh - 44) / 3), on = act.some((p) => Math.min(3, Math.max(0, Math.floor((p - 48) / 7))) === s);
      g.beginPath();
      for (let x = 20; x < w - 20; x += 3) { const amp = on ? 5 * Math.sin(((x - 20) / (w - 40)) * Math.PI) : 0; const yy = y + amp * Math.sin(now * 60 + x * 0.25); x === 20 ? g.moveTo(x, yy) : g.lineTo(x, yy); }
      g.strokeStyle = on ? "#FFE3B0" : "#B98A5A"; g.lineWidth = on ? 2 : 1.2; g.shadowColor = "#FFB060"; g.shadowBlur = on ? 10 : 0; g.stroke(); g.shadowBlur = 0;
      g.fillStyle = "#D8B48A"; g.font = "10px Inter"; g.fillText(names[s], 6, y + 3);
    }
    if (act.length) { const bx = w / 2 + Math.sin(now * 2.2) * w * 0.18; const gr = g.createLinearGradient(0, 0, 0, hh); gr.addColorStop(0, "#EDE1C8"); gr.addColorStop(1, "#8C6A3C"); g.fillStyle = gr; g.save(); g.translate(bx, hh / 2); g.rotate(-0.12); g.fillRect(-4, -hh / 2 + 6, 8, hh - 12); g.restore(); }
  },
  mallets(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#22160E", "#0E0805");
    const n = 14, bw = (w - 40) / n;
    const glow = new Array(n).fill(0);
    for (const hit of VIZ.recent(inst, now, 2)) { const i = ((hit.p % n) + n) % n; glow[i] = Math.max(glow[i], Math.exp(-(now - hit.t) * 2.5)); }
    for (let i = 0; i < n; i++) {
      const bh = hh * (0.85 - (i / n) * 0.45), x = 20 + i * bw, y = (hh - bh) / 2;
      const gr = g.createLinearGradient(x, 0, x + bw, 0); gr.addColorStop(0, "#8A4B22"); gr.addColorStop(0.5, "#C17A3F"); gr.addColorStop(1, "#7A3F1A");
      g.fillStyle = gr; g.beginPath(); g.roundRect(x + 2, y, bw - 4, bh, 4); g.fill();
      if (glow[i] > 0.01) { g.fillStyle = `rgba(255,220,150,${glow[i] * 0.8})`; g.shadowColor = "#FFC870"; g.shadowBlur = 18 * glow[i]; g.beginPath(); g.roundRect(x + 2, y, bw - 4, bh, 4); g.fill(); g.shadowBlur = 0; }
      g.fillStyle = "#2A1408"; g.beginPath(); g.arc(x + bw / 2, y + 8, 2, 0, 7); g.arc(x + bw / 2, y + bh - 8, 2, 0, 7); g.fill();
    }
  },
  perc(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#1E1710", "#0C0906");
    const cx = w / 2, cy = hh / 2, R = Math.min(w, hh * 2) * 0.38;
    const skin = g.createRadialGradient(cx - R * 0.3, cy - R * 0.4, 4, cx, cy, R); skin.addColorStop(0, "#F7E7C6"); skin.addColorStop(1, "#C9A66B");
    g.fillStyle = "#5A3A1C"; g.beginPath(); g.ellipse(cx, cy, R + 8, R * 0.42 + 6, 0, 0, 7); g.fill();
    g.fillStyle = skin; g.beginPath(); g.ellipse(cx, cy, R, R * 0.42, 0, 0, 7); g.fill();
    for (const hit of VIZ.recent(inst, now, 1.2)) { const age = now - hit.t, r = age * R * 1.6; if (r > R) continue; g.strokeStyle = `rgba(90,50,10,${(1 - r / R) * 0.7})`; g.lineWidth = 2; g.beginPath(); g.ellipse(cx, cy, r, r * 0.42, 0, 0, 7); g.stroke(); }
  },
  tunis(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#0B2A4A", "#061628");
    const hits = VIZ.recent(inst, now, 1), pulse = hits.reduce((m, x) => Math.max(m, Math.exp(-(now - x.t) * 4)), 0);
    const star = (x, y, r, rot, fill, stroke) => { g.save(); g.translate(x, y); g.rotate(rot); g.beginPath(); for (let i = 0; i < 16; i++) { const rr = i % 2 ? r * 0.72 : r, a = (i / 16) * Math.PI * 2; g.lineTo(Math.cos(a) * rr, Math.sin(a) * rr); } g.closePath(); if (fill) { g.fillStyle = fill; g.fill(); } if (stroke) { g.strokeStyle = stroke; g.lineWidth = 1.5; g.stroke(); } g.restore(); };
    for (let x = 0; x < w + 40; x += 56) for (let y = -10; y < hh + 40; y += 56) star(x + ((y / 56) % 2) * 28, y, 16, 0.39, null, "rgba(255,255,255,.09)");
    const act = VIZ.active(inst).length;
    star(w / 2, hh / 2, 34 + pulse * 10, now * (act ? 0.8 : 0.15), "#E70013", "#FFFFFF");
    g.fillStyle = "#fff"; g.beginPath(); g.arc(w / 2, hh / 2, 15, 0, 7); g.fill();
    g.fillStyle = "#E70013"; g.beginPath(); g.arc(w / 2 + 2, hh / 2, 11, 0, 7); g.fill(); g.fillStyle = "#fff"; g.beginPath(); g.arc(w / 2 + 6, hh / 2, 9.5, 0, 7); g.fill();
    star(w / 2 + 6, hh / 2, 5, 0.2, "#E70013");
  },
  keys(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#17191F", "#0B0C10");
    const act = new Set(VIZ.active(inst)), lo = 48, n = 29, kw = (w - 20) / n;
    let wi = 0;
    for (let p = lo; wi < n; p++) { if (isBlack(p)) continue; const x = 10 + wi * kw; g.fillStyle = act.has(p) ? TH.accent : "#ECEAE4"; g.fillRect(x, 16, kw - 1.5, hh - 28); wi++; }
    wi = 0;
    for (let p = lo; wi < n; p++) { if (isBlack(p)) { const x = 10 + wi * kw - kw * 0.3; g.fillStyle = act.has(p) ? TH.accent2 : "#16181D"; g.fillRect(x, 16, kw * 0.6, (hh - 28) * 0.6); } else wi++; }
  },
  pluck(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#2B1A0E", "#120A04");
    g.fillStyle = "#3A220F"; g.beginPath(); g.arc(w * 0.72, hh / 2, hh * 0.32, 0, 7); g.fill();
    for (let s = 0; s < 6; s++) {
      const y = 16 + s * ((hh - 32) / 5);
      const hit = VIZ.recent(inst, now, 2.5).filter((x) => Math.min(5, Math.max(0, Math.floor((x.p - 40) / 6))) === s).pop();
      const amp = hit ? 6 * Math.exp(-(now - hit.t) * 2.2) : 0;
      g.beginPath(); for (let x = 12; x < w - 12; x += 3) { const yy = y + amp * Math.sin(((x - 12) / (w - 24)) * Math.PI) * Math.sin(now * 70 + x * 0.3); x === 12 ? g.moveTo(x, yy) : g.lineTo(x, yy); }
      g.strokeStyle = amp > 0.2 ? "#FFE8C0" : "#C4A27A"; g.lineWidth = 1 + s * 0.25; g.stroke();
    }
  },
  citra(g, w, hh, inst, now) {
    VIZ.bg(g, w, hh, "#2A1C04", "#120C02");
    const lv = inst && inst.levels ? inst.levels() : [-1, -1, -1, -1], cols = ["#FFB627", "#9BD04A", "#FF7A3D", "#F2D94E"];
    lv.forEach((l, i) => {
      const x = 16 + i * ((w - 32) / 4), cw = (w - 32) / 4 - 10;
      g.fillStyle = "#00000055"; g.beginPath(); g.roundRect(x, 14, cw, hh - 28, 8); g.fill();
      if (l < 0) { g.fillStyle = "#6E6250"; g.font = "11px Inter"; g.fillText("off", x + 10, hh / 2); return; }
      const lvl = Math.min(1, l / 4), bh = (hh - 40) * (0.12 + lvl * 0.88);
      const gr = g.createLinearGradient(0, hh - 20 - bh, 0, hh - 20); gr.addColorStop(0, cols[i]); gr.addColorStop(1, shade(cols[i], -80));
      g.fillStyle = gr; g.beginPath(); g.roundRect(x + 6, hh - 20 - bh, cw - 12, bh, 6); g.fill();
      g.fillStyle = "#FFF4D6"; g.font = "600 11px Inter"; g.fillText("Layer " + (i + 1), x + 8, 30);
    });
  },
};
function instViz(type, id) {
  const I = INSTRUMENTS[type];
  const skin = I.skin;
  if (!skin || !VIZ[skin]) return null;
  const cv = h("canvas", { class: "instviz", "data-hint": `${I.label} · play the keyboard to see it move` });
  const st = {};
  (S.scopes = S.scopes || {})["viz:" + id] = { cv, draw: (g, w, hh) => VIZ[skin](g, w, hh, E.G.chans[id]?.inst, E.ctx.currentTime, st) };
  return cv;
}

/* ================================================================== CITRA PANEL */
function citraPanel(ch, id) {
  const p = resolveParams("citra", ch.preset, ch.params);
  const set = (k, v, done = true) => { const f = (dd) => { const c = Song.channel(dd, id); c.params = { ...resolveParams("citra", c.preset, c.params), [k]: v }; c.preset = ""; }; if (done) edit(f); else editQuiet(f); };
  const wrap = h("div", { class: "citra-layers" });
  const fams = {};
  for (const k of CITRA_ENGINES()) (fams[INSTRUMENTS[k].family || "Synths"] = fams[INSTRUMENTS[k].family || "Synths"] || []).push(k);
  for (let i = 1; i <= 4; i++) {
    const k = `l${i}_`, on = !!p[k + "on"], eng = INSTRUMENTS[p[k + "engine"]] ? p[k + "engine"] : "keys";
    const es = h("select", { class: "psel", "aria-label": `Layer ${i} instrument` }, ...Object.entries(fams).map(([f, list]) => h("optgroup", { label: f }, ...list.map((e) => h("option", { value: e, selected: e === eng }, INSTRUMENTS[e].label)))));
    es.addEventListener("change", () => { const e = es.value; const pr = Object.keys(INSTRUMENTS[e].cls.PRESETS)[0]; edit((dd) => { const c = Song.channel(dd, id); c.params = { ...resolveParams("citra", c.preset, c.params), [k + "engine"]: e, [k + "preset"]: pr, [k + "on"]: 1 }; c.preset = ""; }); });
    const ps = h("select", { class: "psel", "aria-label": `Layer ${i} preset` }, ...Object.keys(INSTRUMENTS[eng].cls.PRESETS).map((pr) => h("option", { value: pr, selected: pr === p[k + "preset"] }, pr)));
    ps.addEventListener("change", () => set(k + "preset", ps.value));
    const kb = (kk, label, min, max, def, extra = {}) => knob({ size: 34, label, min, max, def, value: p[k + kk], showValue: true, ...extra, onInput: (v) => set(k + kk, v, false), onChange: (v) => set(k + kk, v) });
    wrap.append(h("div", { class: "citra-layer" + (on ? " on" : ""), style: { "--c": ["#FFB627", "#9BD04A", "#FF7A3D", "#F2D94E"][i - 1] } },
      h("div", { class: "row nowrap" }, led(on, () => set(k + "on", on ? 0 : 1), `Layer ${i} on/off`, ["#FFB627", "#9BD04A", "#FF7A3D", "#F2D94E"][i - 1]), h("b", {}, `Layer ${i}`), h("span", { class: "spacer" }), glyphSvg(INSTRUMENTS[eng].glyph || "note", "currentColor", 16)),
      es, ps, h("div", { class: "row nowrap" }, kb("vol", "Level", 0, 1.5, 0.8, { fmt: (v) => Math.round(v * 100) + "%" }), kb("pan", "Pan", -1, 1, 0, { bipolar: true }), kb("oct", "Octave", -2, 2, 0, { step: 1, bipolar: true }))));
  }
  return h("div", { class: "col" }, wrap, h("div", { class: "row" }, knob({ size: 40, label: "Volume", min: 0, max: 1.5, def: 0.9, value: p.volume, showValue: true, onInput: (v) => set("volume", v, false), onChange: (v) => set("volume", v) }),
    h("small", { class: "muted grow" }, "Citra plays up to four instruments at once from one channel. Pick an instrument and preset for each layer, then balance them.")));
}

/* ================================================================== ICON LIBRARY */
function openIconLibrary(key) {
  S.iconKey = key || S.iconKey || "packs";
  WM.open("icons", { title: "Icon library", x: 220, y: 70, w: 560, h: 520, color: "#2FD3B5", render: renderIconLibrary });
}
function renderIconLibrary(body) {
  body.innerHTML = ""; body.classList.add("iconlib");
  const key = S.iconKey, cur = Icons.get(key);
  const folders = Object.entries(Browser.folders);
  const fsel = h("select", { "aria-label": "Browser folder" }, ...folders.map(([k, l]) => h("option", { value: k, selected: k === key }, l)));
  fsel.addEventListener("change", () => { S.iconKey = fsel.value; WM.render("icons"); });
  const preview = h("div", { class: "row" }, folderIcon(cur.c, cur.g, "ficon big"), h("b", {}, Browser.folders[key] || key));
  const grid = h("div", { class: "icongrid" }, ...Object.keys(GLYPHS).map((g) => h("button", { class: g === cur.g ? "on" : "", "data-tip": g, onclick: () => { Icons.set(key, { ...Icons.map[key], g, c: cur.c }); WM.render("icons"); } }, folderIcon(cur.c, g))));
  const sw = h("div", { class: "swatches" }, ...ICON_COLORS.map((c) => h("button", { class: "swatch" + (c === cur.c ? " on" : ""), style: { background: c }, "aria-label": c, onclick: () => { Icons.set(key, { g: cur.g, c }); WM.render("icons"); } })));
  const custom = h("input", { type: "color", value: cur.c, "aria-label": "Custom color" });
  custom.addEventListener("change", () => { Icons.set(key, { g: cur.g, c: custom.value }); WM.render("icons"); });
  body.append(h("div", { class: "row" }, h("span", { class: "muted" }, "Folder"), fsel, h("span", { class: "spacer" }), h("button", { class: "btn sm", onclick: () => { Icons.set(key, null); WM.render("icons"); } }, "Reset")),
    preview, h("h4", {}, "Color"), h("div", { class: "row" }, sw, custom), h("h4", {}, "Symbol"), grid,
    h("small", { class: "muted" }, "Tip: right-click any folder in the browser to change its icon."));
}

/* ================================================================== MCP (its own window) */
async function openMcp() {
  WM.open("mcp", { title: "MCP · AI agents", x: Math.max(40, innerWidth - 700), y: 50, w: 600, h: 560, color: "#2FD3B5", render: async (b) => {
    b.innerHTML = ""; b.classList.add("col", "pad");
    let cfg; try { cfg = await api("GET", "/api/mcp/config"); } catch (e) { b.append(h("p", { class: "muted" }, e.message)); return; }
    const txt = JSON.stringify(cfg, null, 2);
    const live = S.agents.length;
    b.append(h("div", { class: "hero" }, h("div", { class: "led" + (live ? " on" : "") }), h("div", { class: "col", style: { gap: "2px" } }, h("b", {}, live ? `Connected: ${S.agents.join(", ")}` : "No agent connected right now"), h("small", { class: "muted" }, "Musi-Co has a built-in MCP server. AI agents can read your song, add channels, write notes and drums, arrange, mix, master and generate music while Musi-Co is open."))),
      h("h3", {}, "Claude Desktop"), h("p", { class: "muted" }, "Settings › Developer › Edit Config. Paste this into claude_desktop_config.json, then restart Claude Desktop:"),
      h("pre", { class: "sel" }, txt), h("div", { class: "row" }, h("button", { class: "btn primary", onclick: () => navigator.clipboard.writeText(txt).then(() => toast("Copied.")) }, "Copy config"), h("button", { class: "btn", onclick: () => WM.render("mcp") }, "Refresh")),
      h("h3", {}, "Claude Code, Cursor and others"), h("p", { class: "muted" }, "Use the same command and arguments (a stdio MCP server). For Claude Code:"),
      h("pre", { class: "sel" }, `claude mcp add musico -- ${[cfg.mcpServers?.musico?.command, ...(cfg.mcpServers?.musico?.args || [])].map((x) => (/\s/.test(x) ? `"${x}"` : x)).join(" ")}`),
      h("h3", {}, "What agents can do"), h("p", { class: "muted" }, "get_song, list_sounds, set_song, add_channel, set_channel, delete_channel, add_pattern, set_steps, write_notes, place_pattern, clear_playlist, import_audio, set_mixer_track, add_effect, set_effect, remove_effect, analyze_mix, apply_mix_suggestions, export_song, generate_music."));
  } });
}

/* ================================================================== SUPPORT */
const SUPPORT_LINKS = [
  { name: "Buy me a coffee on Ba9chich", about: "Tip Omar on Ba9chich, the Tunisian creator support site. Every dinar keeps Musi-Co free.", url: "https://ba9chich.com/en/omarcherifx33", color: "#E70013", glyph: "heart" },
  { name: "Star Musi-Co on GitHub", about: "Stars help other musicians find the project. Report bugs and ideas there too.", url: "https://github.com/OMC13/musi-co", color: "#24292F", glyph: "star" },
  { name: "Instagram · @omar_chereef", about: "Follow for updates, beats and behind the scenes.", url: "https://www.instagram.com/omar_chereef/", color: "#C13584", glyph: "heart" },
  { name: "TikTok · @omar_chereef", about: "Short videos about Musi-Co and the AI tools Omar builds.", url: "https://www.tiktok.com/@omar_chereef", color: "#111111", glyph: "note" },
];
function openSupport() {
  WM.open("support", { title: "Support Musi-Co", x: Math.max(40, innerWidth / 2 - 280), y: 60, w: 560, h: 520, color: "#FF4D6D", render: (b) => {
    b.innerHTML = ""; b.classList.add("col", "pad");
    b.append(h("div", { class: "hero" }, h("img", { src: "logo.svg", width: 56, height: 56, alt: "" }), h("div", { class: "col", style: { gap: "4px" } }, h("h3", {}, "Musi-Co is free and open source"), h("p", { class: "muted" }, "Made by Omar Cherif in Tunisia. If Musi-Co helps your music, you can support its development:"))),
      ...SUPPORT_LINKS.map((l) => h("div", { class: "support-card", style: { "--c": l.color }, role: "button", tabindex: 0, onclick: () => api("POST", "/api/open-url", { url: l.url }) },
        h("div", { class: "sico" }, glyphSvg(l.glyph, "#fff", 22)), h("div", { class: "grow col", style: { gap: "2px" } }, h("b", {}, l.name), h("small", { class: "muted" }, l.about)), h("span", { class: "muted" }, "↗"))),
      h("small", { class: "muted" }, "Thank you ♥"));
  } });
}

/* ================================================================== UPDATES (GitHub releases) */
async function checkUpdates(silent) {
  let r;
  try { r = await api("GET", "/api/update/check"); } catch (e) { if (!silent) toast("Could not check for updates: " + e.message, true); return null; }
  S.update = r;
  if (r.newer) {
    const el = h("div", { class: "toast" }, h("b", {}, `Musi-Co ${r.latest} is available`), h("small", {}, `You have ${r.current}.`),
      h("div", { class: "row" }, h("button", { class: "btn sm primary", onclick: () => { el.remove(); installUpdate(); } }, "Update now"), h("button", { class: "btn sm", onclick: () => { el.remove(); openSettings("updates"); } }, "What's new"), h("button", { class: "btn sm", onclick: () => el.remove() }, "Later")));
    $("#toasts").append(el);
  } else if (!silent) toast(`You have the latest version (${r.current}).`);
  return r;
}
async function installUpdate() {
  await flush();
  const res = await trackJob(api("POST", "/api/update/install"), "Downloading the update");
  if (res) document.body.append(h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, "Installing the update…"), h("p", { class: "muted" }, "Musi-Co closes now and the installer opens. Your songs and settings stay."))));
}

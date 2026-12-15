/* Musi-Co UI toolkit: DOM helpers, knobs, faders, LEDs, menus, dialogs and the window manager. */
"use strict";
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const uid = () => Math.random().toString(16).slice(2, 10);
const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const noteName = (p) => NOTE_NAMES[((p % 12) + 12) % 12] + Math.floor(p / 12);
const isBlack = (p) => [1, 3, 6, 8, 10].includes(((p % 12) + 12) % 12);

function h(tag, attrs = {}, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "class") el.className = v;
    else if (k === "style" && typeof v === "object") { for (const [sk, sv] of Object.entries(v)) { if (sv == null) continue; if (sk.startsWith("--")) el.style.setProperty(sk, sv); else el.style[sk] = sv; } }
    else if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2).toLowerCase(), v);
    else if (k === "html") el.innerHTML = v;
    else if (v === true) el.setAttribute(k, "");
    else el.setAttribute(k, v);
  }
  for (const kid of kids.flat(Infinity)) if (kid !== null && kid !== undefined && kid !== false) el.append(kid.nodeType ? kid : document.createTextNode(kid));
  return el;
}
function svg(tag, attrs = {}, ...kids) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  for (const kid of kids.flat()) if (kid) el.append(kid);
  return el;
}

async function api(method, path, body, form) {
  const opt = { method, headers: {} };
  if (form) opt.body = form;
  else if (body !== undefined && body !== null) { opt.body = JSON.stringify(body); opt.headers["Content-Type"] = "application/json"; }
  const r = await fetch(path, opt);
  let data = {};
  try { data = await r.json(); } catch (e) {}
  if (!r.ok) { const err = new Error((data && (data.error || data.detail)) || `HTTP ${r.status}`); err.status = r.status; throw err; }
  return data;
}

function toast(msg, err) {
  if (err && typeof needsComponents === "function" && needsComponents(msg)) err = false;
  const t = h("div", { class: "toast" + (err ? " err" : "") }, msg);
  $("#toasts").append(t);
  setTimeout(() => t.classList.add("out"), err ? 6000 : 3200);
  setTimeout(() => t.remove(), err ? 6500 : 3700);
}

async function trackJob(promise, label, onDone, onErr) {
  let jid;
  try { jid = (await promise).job; } catch (e) { toast(e.message, true); return null; }
  const bar = h("i"), msg = h("small");
  const stop = h("button", { class: "btn sm", hidden: true, title: "Stop this and clean up what it left", onclick: async () => {
    stop.disabled = true; stop.textContent = "Stopping…";
    try { await api("POST", `/api/jobs/${jid}/cancel`); } catch (e) { toast(e.message, true); stop.disabled = false; stop.textContent = "Stop"; }
  } }, "Stop");
  const el = h("div", { class: "toast job" }, h("div", { class: "row" }, h("b", { class: "grow" }, label), stop), h("div", { class: "pbar" }, bar), msg);
  $("#toasts").append(el);
  for (;;) {
    await new Promise((r) => setTimeout(r, 600));
    let j;
    try { j = await api("GET", `/api/jobs/${jid}`); } catch (e) { continue; }
    bar.style.width = Math.max(2, j.progress * 100) + "%";
    msg.textContent = j.message || "";
    stop.hidden = !j.can_cancel;
    if (j.status === "cancelled") { el.remove(); toast(j.message || `${label} stopped`); onErr && onErr(null); return null; }
    if (j.status === "done") { el.remove(); onDone && onDone(j.result); return j.result; }
    if (j.status === "error") { el.remove(); toast(`${label} failed: ${String(j.error).split("\n")[0]}`, true); onErr && onErr(j.error); return null; }
  }
}

/* ------------------------------------------------------------------ value formatting */
function fmtVal(v, def) {
  if (def && def.labels && def.opts) { const i = def.opts.indexOf(v); return i >= 0 ? def.labels[i] : String(v); }
  if (typeof v !== "number") return String(v);
  const u = def?.unit ? " " + def.unit : "";
  if (def?.unit === "Hz" && v >= 1000) return (v / 1000).toFixed(v >= 10000 ? 1 : 2) + " kHz";
  if (def?.step === 1 || Number.isInteger(def?.step)) return Math.round(v) + u;
  const a = Math.abs(v);
  return (a >= 100 ? v.toFixed(0) : a >= 10 ? v.toFixed(1) : a >= 1 ? v.toFixed(2) : v.toFixed(3)) + u;
}

/* ------------------------------------------------------------------ knob */
function knob(o) {
  const size = o.size || 36, r = size / 2 - 3, cx = size / 2, cy = size / 2;
  const norm = (v) => { if (o.log) return Math.log(v / o.min) / Math.log(o.max / o.min); return (v - o.min) / (o.max - o.min); };
  const denorm = (n) => { n = clamp(n, 0, 1); let v = o.log ? o.min * Math.pow(o.max / o.min, n) : o.min + n * (o.max - o.min); if (o.step) v = Math.round(v / o.step) * o.step; return clamp(v, o.min, o.max); };
  let value = o.value ?? o.def ?? o.min;
  const A0 = 135, SWEEP = 270;
  const arcPath = (a0, a1) => {
    const p = (a) => [cx + r * Math.cos((a * Math.PI) / 180), cy + r * Math.sin((a * Math.PI) / 180)];
    const [x0, y0] = p(a0), [x1, y1] = p(a1);
    return `M ${x0} ${y0} A ${r} ${r} 0 ${a1 - a0 > 180 ? 1 : 0} 1 ${x1} ${y1}`;
  };
  const track = svg("path", { d: arcPath(A0, A0 + SWEEP), class: "k-track" });
  const fill = svg("path", { class: "k-fill", style: o.color ? `stroke:${o.color}` : "" });
  const body = svg("circle", { cx, cy, r: r - 4, class: "k-body" });
  const ptr = svg("line", { class: "k-ptr" });
  const s = svg("svg", { width: size, height: size, viewBox: `0 0 ${size} ${size}` }, track, fill, body, ptr);
  const lab = o.label ? h("span", { class: "k-label" }, o.label) : null;
  const val = o.showValue ? h("span", { class: "k-val" }) : null;
  const el = h("div", { class: "knob" + (o.small ? " small" : ""), tabindex: 0, role: "slider", "aria-label": o.label || "knob" }, s, lab, val);
  const draw = () => {
    const n = clamp(norm(value), 0, 1);
    const a = A0 + n * SWEEP;
    const base = o.bipolar ? A0 + SWEEP / 2 : A0;
    fill.setAttribute("d", Math.abs(a - base) < 0.5 ? "" : a > base ? arcPath(base, a) : arcPath(a, base));
    const rad = (a * Math.PI) / 180;
    ptr.setAttribute("x1", cx + (r - 12) * Math.cos(rad) * 0.2); ptr.setAttribute("y1", cy + (r - 12) * Math.sin(rad) * 0.2);
    ptr.setAttribute("x1", cx + Math.cos(rad) * 3); ptr.setAttribute("y1", cy + Math.sin(rad) * 3);
    ptr.setAttribute("x2", cx + Math.cos(rad) * (r - 6)); ptr.setAttribute("y2", cy + Math.sin(rad) * (r - 6));
    const txt = (o.fmt || ((v) => fmtVal(v, o)))(value);
    el.dataset.hint = `${o.label || ""}: ${txt}`;
    if (val) val.textContent = txt;
  };
  const set = (v, fire) => { value = v; draw(); if (fire) o.onInput && o.onInput(value); };
  el.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault(); el.focus();
    el.setPointerCapture(e.pointerId);
    let n0 = norm(value), y0 = e.clientY;
    const mv = (ev) => { const k = ev.shiftKey ? 1200 : 200; set(denorm(n0 + (y0 - ev.clientY) / k), true); UI.hint(el.dataset.hint); };
    const up = () => { el.removeEventListener("pointermove", mv); el.removeEventListener("pointerup", up); o.onChange && o.onChange(value); };
    el.addEventListener("pointermove", mv); el.addEventListener("pointerup", up);
  });
  el.addEventListener("dblclick", () => { set(o.def ?? o.min, true); o.onChange && o.onChange(value); });
  el.addEventListener("contextmenu", (e) => {
    e.preventDefault(); e.stopPropagation();
    Menu.open([{ header: o.label || "Value" },
      { label: "Reset", key: "Dbl-click", on: () => { set(o.def ?? o.min, true); o.onChange && o.onChange(value); } },
      { label: "Type a value…", on: async () => { const r = await ask(o.label || "Value", String(Math.round(value * 1000) / 1000), `${o.min} … ${o.max}${o.unit ? " " + o.unit : ""}`); const v = parseFloat(r); if (!isNaN(v)) { set(clamp(v, o.min, o.max), true); o.onChange && o.onChange(value); } } },
      { label: "Minimum", on: () => { set(o.min, true); o.onChange && o.onChange(value); } },
      { label: "Maximum", on: () => { set(o.max, true); o.onChange && o.onChange(value); } }], e.clientX, e.clientY);
  });
  el.addEventListener("wheel", (e) => { e.preventDefault(); const st = o.step || (o.log ? 0 : (o.max - o.min) / 100); const nv = o.log ? denorm(norm(value) - Math.sign(e.deltaY) * 0.01) : clamp(value - Math.sign(e.deltaY) * st, o.min, o.max); set(nv, true); clearTimeout(el._wt); el._wt = setTimeout(() => o.onChange && o.onChange(value), 250); }, { passive: false });
  el.addEventListener("keydown", (e) => { if (e.key === "ArrowUp" || e.key === "ArrowDown") { e.preventDefault(); e.stopPropagation(); set(denorm(norm(value) + (e.key === "ArrowUp" ? 0.01 : -0.01)), true); o.onChange && o.onChange(value); } });
  el.setValue = (v) => { value = v; draw(); };
  draw();
  return el;
}

/* ------------------------------------------------------------------ vertical fader (dB) */
function fader(o) {
  const H = o.height || 120;
  const thumb = h("div", { class: "f-thumb" });
  const fill = h("div", { class: "f-fill" });
  const el = h("div", { class: "fader", style: { height: H + "px" }, tabindex: 0, role: "slider", "aria-label": o.label || "Volume" }, h("div", { class: "f-track" }, fill), thumb);
  const toN = (db) => clamp((db - o.min) / (o.max - o.min), 0, 1) ** 0.6;
  const toDb = (n) => o.min + Math.pow(clamp(n, 0, 1), 1 / 0.6) * (o.max - o.min);
  let v = o.value;
  const draw = () => { const n = toN(v); thumb.style.bottom = n * (H - 14) + "px"; fill.style.height = n * 100 + "%"; el.dataset.hint = `${o.label || "Volume"}: ${v <= o.min + 0.1 ? "-∞" : (v > 0 ? "+" : "") + v.toFixed(1) + " dB"}`; };
  el.addEventListener("pointerdown", (e) => {
    e.preventDefault(); el.setPointerCapture(e.pointerId);
    const n0 = toN(v), y0 = e.clientY;
    const mv = (ev) => { v = toDb(n0 + (y0 - ev.clientY) / (ev.shiftKey ? H * 6 : H - 14)); draw(); o.onInput && o.onInput(v); UI.hint(el.dataset.hint); };
    const up = () => { el.removeEventListener("pointermove", mv); el.removeEventListener("pointerup", up); o.onChange && o.onChange(v); };
    el.addEventListener("pointermove", mv); el.addEventListener("pointerup", up);
  });
  el.addEventListener("dblclick", () => { v = o.def ?? 0; draw(); o.onInput && o.onInput(v); o.onChange && o.onChange(v); });
  el.addEventListener("contextmenu", (e) => { e.preventDefault(); e.stopPropagation(); const setv = (x) => { v = x; draw(); o.onInput && o.onInput(v); o.onChange && o.onChange(v); };
    Menu.open([{ header: o.label || "Volume" }, { label: "Reset to 0 dB", on: () => setv(o.def ?? 0) }, { label: "Type a value (dB)…", on: async () => { const r = parseFloat(await ask("Volume (dB)", v.toFixed(1))); if (!isNaN(r)) setv(clamp(r, o.min, o.max)); } }, { label: "Silence (-∞)", on: () => setv(o.min) }], e.clientX, e.clientY); });
  el.addEventListener("wheel", (e) => { e.preventDefault(); v = clamp(v - Math.sign(e.deltaY) * 0.5, o.min, o.max); draw(); o.onInput && o.onInput(v); clearTimeout(el._wt); el._wt = setTimeout(() => o.onChange && o.onChange(v), 250); }, { passive: false });
  el.setValue = (nv) => { v = nv; draw(); };
  draw();
  return el;
}

function led(on, onclick, hint, color) {
  const b = h("button", { class: "led" + (on ? " on" : ""), "data-hint": hint || "", "aria-label": hint || "toggle", "aria-pressed": on ? "true" : "false", style: color ? { "--led": color } : null });
  b.addEventListener("click", (e) => { e.stopPropagation(); onclick && onclick(e); });
  return b;
}

/* ------------------------------------------------------------------ menus */
const Menu = {
  el: null, stack: [], _t: 0,
  /* every menu level is its own fixed panel on the page, so a scrolling menu never cuts off the submenu next to it */
  open(items, x, y) {
    this.close();
    const m = this._panel(items, 0);
    document.body.append(m);
    const r = m.getBoundingClientRect();
    m.style.left = Math.max(4, Math.min(x, innerWidth - r.width - 6)) + "px";
    m.style.top = Math.max(4, Math.min(y, innerHeight - r.height - 6)) + "px";
    this.el = m; this.stack = [m];
    setTimeout(() => {
      document.addEventListener("pointerdown", this._away = (e) => { if (!this.stack.some((p) => p.contains(e.target))) this.close(); }, true);
      document.addEventListener("keydown", this._key = (e) => { if (e.key === "Escape") { e.stopPropagation(); this.close(); } }, true);
      addEventListener("blur", this._blur = () => this.close());
    }, 0);
  },
  _panel(list, level) {
    const m = h("div", { class: "menu" + (level ? " sub" : ""), role: "menu" });
    m.addEventListener("pointerenter", () => clearTimeout(this._t));
    m.addEventListener("contextmenu", (e) => e.preventDefault());
    for (const it of list) {
      if (!it) continue;
      if (it === "-") { m.append(h("div", { class: "msep" })); continue; }
      if (it.header) { m.append(h("div", { class: "mhead" }, it.header)); continue; }
      const row = h("button", { class: "mitem" + (it.disabled ? " dis" : "") + (it.checked ? " chk" : "") + (it.sub ? " hassub" : "") + (it.cls ? " " + it.cls : ""), role: "menuitem", disabled: it.disabled, "aria-haspopup": it.sub ? "menu" : null },
        h("span", { class: "mcheck" }, it.checked ? "✓" : ""), it.color ? h("span", { class: "mcolor", style: { background: it.color } }) : null, h("span", { class: "mlabel" }, it.label), h("span", { class: "mkey" }, it.key || (it.sub ? "›" : "")));
      if (it.sub) {
        const show = () => { clearTimeout(this._t); this._openSub(row, it.sub, level + 1); };
        row.addEventListener("pointerenter", () => { clearTimeout(this._t); this._t = setTimeout(show, 90); });
        row.addEventListener("click", (e) => { e.stopPropagation(); show(); });
      } else {
        row.addEventListener("pointerenter", () => { clearTimeout(this._t); if (this.stack.length > level + 1) this._t = setTimeout(() => this._trim(level + 1), 220); });
        row.addEventListener("click", (e) => { e.stopPropagation(); this.close(); it.on && it.on(); });
      }
      m.append(row);
    }
    return m;
  },
  _trim(n) { while (this.stack.length > n) { const p = this.stack.pop(); p._row && p._row.classList.remove("open"); p.remove(); } },
  _openSub(row, list, level) {
    if (this.stack[level] && this.stack[level]._row === row) { this._trim(level + 1); return; }
    this._trim(level);
    const sub = this._panel(list.filter(Boolean).length ? list : [{ label: "(empty)", disabled: true }], level);
    sub._row = row; row.classList.add("open");
    sub.style.visibility = "hidden";
    document.body.append(sub);
    const r = row.getBoundingClientRect(), sr = sub.getBoundingClientRect();
    let left = r.right + 2;
    if (left + sr.width > innerWidth - 4) left = Math.max(4, r.left - sr.width - 2);
    let top = r.top - 5;
    if (top + sr.height > innerHeight - 6) top = Math.max(4, innerHeight - sr.height - 6);
    sub.style.left = left + "px"; sub.style.top = top + "px"; sub.style.visibility = "";
    this.stack.push(sub);
  },
  at(el, items) { const r = el.getBoundingClientRect(); this.open(items, r.left, r.bottom + 2); },
  close() {
    clearTimeout(this._t);
    if (this.stack.length) { this._trim(0); }
    if (this.el) { this.el.remove(); this.el = null; }
    if (this._away) { document.removeEventListener("pointerdown", this._away, true); document.removeEventListener("keydown", this._key, true); removeEventListener("blur", this._blur); this._away = null; }
  },
};

/* ------------------------------------------------------------------ small dialogs */
function ask(title, value = "", label = "") {
  return new Promise((res) => {
    const inp = h("input", { value, "aria-label": label || title });
    const done = (v) => { bg.remove(); res(v); };
    const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, title), label ? h("small", {}, label) : null, inp,
      h("div", { class: "row end" }, h("button", { class: "btn", onclick: () => done(null) }, "Cancel"), h("button", { class: "btn primary", onclick: () => done(inp.value) }, "OK"))));
    inp.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Enter") done(inp.value); if (e.key === "Escape") done(null); });
    document.body.append(bg); inp.focus(); inp.select();
  });
}
function confirmBox(title) {
  return new Promise((res) => {
    const done = (v) => { bg.remove(); res(v); };
    const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg" }, h("h3", {}, title),
      h("div", { class: "row end" }, h("button", { class: "btn", onclick: () => done(false) }, "Cancel"), h("button", { class: "btn primary", onclick: () => done(true) }, "OK"))));
    document.body.append(bg);
  });
}
function pickFile(accept, multiple) {
  return new Promise((res) => { const i = h("input", { type: "file", accept, multiple }); i.addEventListener("change", () => res([...i.files])); i.click(); });
}

/* ------------------------------------------------------------------ window manager */
/* a window's title icon: the same picture as its toolbar button, an instrument glyph, or a color dot */
function winIcon(o) {
  const box = h("span", { class: "wicon2" });
  let ic = null;
  if (typeof o.icon === "string") { const src = document.querySelector(`.winbtns [data-win="${o.icon}"] svg, #${o.icon} svg`); if (src) ic = src.cloneNode(true); else if (typeof glyphSvg === "function" && GLYPHS[o.icon]) ic = glyphSvg(o.icon, "currentColor", 16); }
  else if (o.icon instanceof Element) ic = o.icon;
  if (!ic) return h("span", { class: "wicon", style: o.color ? { background: o.color } : null });
  box.style.color = o.color || "var(--accent)";
  box.append(ic);
  return box;
}
const WM = {
  wins: {}, z: 20, focused: null, snapOn: (() => { try { return localStorage.getItem("wm:snap") !== "0"; } catch (e) { return true; } })(),
  geom(id, def) { try { return { ...def, ...(JSON.parse(localStorage.getItem("win:" + id)) || {}) }; } catch (e) { return def; } },
  save(id, w) { try { localStorage.setItem("win:" + id, JSON.stringify({ x: w.x, y: w.y, w: w.w, h: w.h, max: w.max })); } catch (e) {} },
  open(id, o) {
    let w = this.wins[id];
    if (w) { w.o = { ...w.o, ...o }; w.el.hidden = false; this.focus(id); this.render(id); return w; }
    const ws = $("#workspace");
    const g = this.geom(id, { x: o.x ?? 40 + Object.keys(this.wins).length * 24, y: o.y ?? 30 + Object.keys(this.wins).length * 20, w: o.w ?? 640, h: o.h ?? 400, max: !!o.max });
    const body = h("div", { class: "wbody" });
    const tools = h("div", { class: "wtools" });
    const title = h("span", { class: "wtitle" }, o.title);
    const el = h("section", { class: "win", "data-id": id, role: "dialog", "aria-label": o.title },
      h("header", { class: "whead" }, winIcon(o), title, tools,
        h("div", { class: "wbtns" },
          h("button", { class: "wbtn", "aria-label": "Maximize", "data-hint": "Maximize", onclick: () => this.toggleMax(id) }, "▢"),
          h("button", { class: "wbtn close", "aria-label": "Close", "data-hint": "Close (Esc)", onclick: () => this.close(id) }, "✕"))),
      body, h("div", { class: "wresize", "aria-hidden": "true" }),
      ...["n", "s", "e", "w", "ne", "nw", "se", "sw"].map((d) => h("div", { class: "wrz " + d, "data-dir": d, "aria-hidden": "true" })));
    ws.append(el);
    w = this.wins[id] = { id, el, body, tools, title, o, ...g };
    this.place(w);
    el.addEventListener("pointerdown", () => this.focus(id), true);
    const head = $(".whead", el);
    head.addEventListener("dblclick", (e) => { if (!e.target.closest("button,select,input")) this.toggleMax(id); });
    head.addEventListener("contextmenu", (e) => { e.preventDefault(); this.headMenu(id, e.clientX, e.clientY); });
    head.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || e.target.closest("button,select,input,textarea,a,label,.knob,canvas,[data-nodrag]")) return;
      e.preventDefault();
      const wr = $("#workspace").getBoundingClientRect();
      let x0 = e.clientX - w.x, y0 = e.clientY - w.y, unsnapped = false;
      head.setPointerCapture(e.pointerId);
      el.classList.add("dragging");
      let zone = null;
      const mv = (ev) => {
        // dragging a maximized or snapped window: give it back its own size, under the pointer (like Windows 11)
        if (!unsnapped && (w.max || w.restore) && Math.abs(ev.clientX - e.clientX) + Math.abs(ev.clientY - e.clientY) > 6) {
          unsnapped = true;
          const r = w.restore || { w: w.w, h: w.h };
          const fx = (e.clientX - wr.left - (w.max ? 0 : w.x)) / (w.max ? wr.width : w.w);
          const top = w.max ? 0 : w.y;
          if (w.max) { w.max = false; el.classList.remove("max"); }
          w.w = r.w; w.h = r.h; w.restore = null;
          x0 = wr.left + fx * w.w; y0 = e.clientY - top;
        }
        if (w.max) return;
        const px = ev.clientX - wr.left, py = ev.clientY - wr.top;
        zone = this.snapZone(px, py);
        this.zonePreview(zone);
        const p = zone ? { x: ev.clientX - x0, y: ev.clientY - y0 } : this.snapMove(w, ev.clientX - x0, ev.clientY - y0, ev.altKey);
        if (zone) this.guides();
        w.x = p.x; w.y = Math.max(0, p.y); this.place(w);
      };
      const up = () => {
        head.removeEventListener("pointermove", mv); head.removeEventListener("pointerup", up); el.classList.remove("dragging"); this.guides(); this.zonePreview(null);
        if (zone) this.snapTo(id, zone);
        this.save(id, w);
      };
      head.addEventListener("pointermove", mv); head.addEventListener("pointerup", up);
    });
    for (const rz of $$(".wrz, .wresize", el)) rz.addEventListener("pointerdown", (e) => {
      if (w.max) return;
      e.preventDefault(); e.stopPropagation(); rz.setPointerCapture(e.pointerId);
      const dir = rz.dataset.dir || "se";
      const X = e.clientX, Y = e.clientY, g0 = { x: w.x, y: w.y, w: w.w, h: w.h };
      w.restore = null;
      const mv = (ev) => {
        const dx = ev.clientX - X, dy = ev.clientY - Y;
        let { x, y, w: ww, h: hh } = g0;
        if (dir.includes("e")) ww = Math.max(260, g0.w + dx);
        if (dir.includes("s")) hh = Math.max(140, g0.h + dy);
        if (dir.includes("w")) { ww = Math.max(260, g0.w - dx); x = g0.x + g0.w - ww; }
        if (dir.includes("n")) { hh = Math.max(140, g0.h - dy); y = Math.max(0, g0.y + g0.h - hh); hh = g0.y + g0.h - y; }
        if (dir.includes("e") || dir.includes("s")) { w.x = x; w.y = y; const p = this.snapSize(w, ww, hh, ev.altKey); ww = dir.includes("e") ? p.w : ww; hh = dir.includes("s") ? p.h : hh; }
        Object.assign(w, { x, y, w: ww, h: hh }); this.place(w); o.onResize && o.onResize();
      };
      const up = () => { rz.removeEventListener("pointermove", mv); rz.removeEventListener("pointerup", up); this.guides(); this.save(id, w); this.render(id); };
      rz.addEventListener("pointermove", mv); rz.addEventListener("pointerup", up);
    });
    this.focus(id);
    this.render(id);
    return w;
  },
  SNAP: 12,
  /* Windows 11-style snap zones: drop a window on a side, a corner or the top */
  snapZone(px, py) {
    if (this.snapOn === false) return null;
    const ws = $("#workspace"), W = ws.clientWidth, H = ws.clientHeight, E = 16, C = 70;
    if (py <= 4) return "max";
    if (px <= E) return py < C ? "tl" : py > H - C ? "bl" : "l";
    if (px >= W - E) return py < C ? "tr" : py > H - C ? "br" : "r";
    return null;
  },
  zoneRect(z) {
    const ws = $("#workspace"), W = ws.clientWidth, H = ws.clientHeight, hw = Math.round(W / 2), hh = Math.round(H / 2);
    return { max: { x: 0, y: 0, w: W, h: H }, l: { x: 0, y: 0, w: hw, h: H }, r: { x: hw, y: 0, w: W - hw, h: H },
      tl: { x: 0, y: 0, w: hw, h: hh }, tr: { x: hw, y: 0, w: W - hw, h: hh }, bl: { x: 0, y: hh, w: hw, h: H - hh }, br: { x: hw, y: hh, w: W - hw, h: H - hh } }[z];
  },
  zonePreview(z) {
    const ws = $("#workspace");
    let p = $(".snapzone", ws);
    if (!z) { if (p) p.remove(); return; }
    if (!p) { p = h("div", { class: "snapzone" }); ws.append(p); }
    const r = this.zoneRect(z);
    Object.assign(p.style, { left: r.x + 6 + "px", top: r.y + 6 + "px", width: r.w - 12 + "px", height: r.h - 12 + "px" });
  },
  snapTo(id, z) {
    const w = this.wins[id];
    if (z === "max") { if (!w.max) this.toggleMax(id); return; }
    if (!w.restore) w.restore = { w: w.w, h: w.h };
    Object.assign(w, this.zoneRect(z));
    this.place(w); this.save(id, w); this.render(id);
  },
  /* edges a window can snap to: the workspace borders and every other open window */
  edges(self) {
    const ws = $("#workspace"), W = ws.clientWidth, H = ws.clientHeight;
    const xs = [0, W], ys = [0, H];
    for (const o of Object.values(this.wins)) {
      if (o === self || o.el.hidden || o.max) continue;
      xs.push(o.x, o.x + o.w); ys.push(o.y, o.y + o.h);
    }
    return { xs, ys, W, H };
  },
  snapMove(w, x, y, off) {
    const g = [];
    if (!off && this.snapOn !== false) {
      const { xs, ys } = this.edges(w), S = this.SNAP;
      let bx = null, by = null;
      for (const c of xs) { if (Math.abs(x - c) < S && (bx === null || Math.abs(x - c) < Math.abs(bx.d))) bx = { v: c, d: x - c, line: c }; if (Math.abs(x + w.w - c) < S && (bx === null || Math.abs(x + w.w - c) < Math.abs(bx.d))) bx = { v: c - w.w, d: x + w.w - c, line: c }; }
      for (const c of ys) { if (Math.abs(y - c) < S && (by === null || Math.abs(y - c) < Math.abs(by.d))) by = { v: c, d: y - c, line: c }; if (Math.abs(y + w.h - c) < S && (by === null || Math.abs(y + w.h - c) < Math.abs(by.d))) by = { v: c - w.h, d: y + w.h - c, line: c }; }
      if (bx) { x = bx.v; g.push({ x: bx.line }); }
      if (by) { y = by.v; g.push({ y: by.line }); }
    }
    this.guides(g);
    return { x: Math.max(-w.w + 80, x), y: Math.max(0, y) };
  },
  snapSize(w, ww, hh, off) {
    const g = [];
    if (!off && this.snapOn !== false) {
      const { xs, ys } = this.edges(w), S = this.SNAP;
      for (const c of xs) if (Math.abs(w.x + ww - c) < S) { ww = c - w.x; g.push({ x: c }); break; }
      for (const c of ys) if (Math.abs(w.y + hh - c) < S) { hh = c - w.y; g.push({ y: c }); break; }
    }
    this.guides(g);
    return { w: ww, h: hh };
  },
  guides(list = []) {
    const ws = $("#workspace");
    $$(".snapguide", ws).forEach((x) => x.remove());
    for (const gd of list) ws.append(h("div", { class: "snapguide " + (gd.x !== undefined ? "v" : "h"), style: gd.x !== undefined ? { left: gd.x - 1 + "px" } : { top: gd.y - 1 + "px" } }));
  },
  headMenu(id, x, y) {
    const w = this.wins[id], ws = $("#workspace"), W = ws.clientWidth, H = ws.clientHeight;
    const put = (g) => { w.max = false; Object.assign(w, g); this.place(w); this.save(id, w); this.render(id); };
    Menu.open([{ header: typeof w.o.title === "function" ? w.o.title() : w.o.title },
      { label: w.max ? "Restore" : "Maximize", key: "Dbl-click", on: () => this.toggleMax(id) },
      { label: "Snap to the left half", on: () => put({ x: 0, y: 0, w: Math.round(W / 2), h: H }) },
      { label: "Snap to the right half", on: () => put({ x: Math.round(W / 2), y: 0, w: W - Math.round(W / 2), h: H }) },
      { label: "Snap to the top half", on: () => put({ x: 0, y: 0, w: W, h: Math.round(H / 2) }) },
      { label: "Snap to the bottom half", on: () => put({ x: 0, y: Math.round(H / 2), w: W, h: H - Math.round(H / 2) }) },
      { label: "Center", on: () => put({ x: Math.max(0, Math.round((W - w.w) / 2)), y: Math.max(0, Math.round((H - w.h) / 2)) }) },
      { label: "Edge snapping", checked: this.snapOn !== false, on: () => { this.snapOn = this.snapOn === false; try { localStorage.setItem("wm:snap", this.snapOn ? "1" : "0"); } catch (e) {} } },
      "-", { label: "Close", key: "Esc", on: () => this.close(id) }], x, y);
  },
  place(w) {
    if (w.max) Object.assign(w.el.style, { left: "0px", top: "0px", width: "100%", height: "100%" });
    else Object.assign(w.el.style, { left: w.x + "px", top: w.y + "px", width: w.w + "px", height: w.h + "px" });
    w.el.classList.toggle("max", !!w.max);
  },
  toggleMax(id) { const w = this.wins[id]; w.max = !w.max; this.place(w); this.save(id, w); this.render(id); },
  render(id) {
    const w = this.wins[id];
    if (!w || w.el.hidden) return;
    if (w.o.title) w.title.textContent = typeof w.o.title === "function" ? w.o.title() : w.o.title;
    try { w.o.render(w.body, w); } catch (e) { console.error(e); }
  },
  renderAll() { for (const id of Object.keys(this.wins)) this.render(id); },
  focus(id) {
    const w = this.wins[id];
    if (!w) return;
    w.el.style.zIndex = ++this.z;
    this.focused = id;
    $$(".win.focus").forEach((x) => x.classList.remove("focus"));
    w.el.classList.add("focus");
    UI.updateWinButtons();
  },
  close(id) {
    const w = this.wins[id];
    if (!w) return;
    if (w.o.onClose) w.o.onClose();
    if (w.o.keep) w.el.hidden = true; else { w.el.remove(); delete this.wins[id]; }
    if (this.focused === id) this.focused = null;
    UI.updateWinButtons();
  },
  isOpen(id) { const w = this.wins[id]; return !!w && !w.el.hidden; },
  toggle(id, opener) { if (this.isOpen(id) && this.focused === id) this.close(id); else opener(); },
  closeTransient() { for (const id of Object.keys(this.wins)) if (!this.wins[id].o.keep) this.close(id); },
};

/* ------------------------------------------------------------------ canvas helper with high-DPI */
function fitCanvas(cv, w, hgt) {
  const dpr = window.devicePixelRatio || 1;
  if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(hgt * dpr)) { cv.width = Math.round(w * dpr); cv.height = Math.round(hgt * dpr); }
  const g = cv.getContext("2d");
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  return g;
}

/* peaks for drawing waveforms from an AudioBuffer */
const PEAKS = new WeakMap();
function peaksOf(buf, perSec = 200) {
  if (!buf) return null;
  if (PEAKS.has(buf)) return PEAKS.get(buf);
  const d0 = buf.getChannelData(0), d1 = buf.numberOfChannels > 1 ? buf.getChannelData(1) : d0;
  const hop = Math.max(1, Math.floor(buf.sampleRate / perSec)), n = Math.floor(d0.length / hop);
  const pk = new Float32Array(n);
  for (let i = 0; i < n; i++) { let m = 0; for (let j = i * hop, e = j + hop; j < e; j += 2) { const v = Math.max(Math.abs(d0[j]), Math.abs(d1[j])); if (v > m) m = v; } pk[i] = m; }
  const res = { perSec, pk, dur: buf.duration };
  PEAKS.set(buf, res);
  return res;
}

/* ------------------------------------------------------------------ tooltips for icon-only buttons */
const Tip = {
  el: null, t: null,
  init() {
    document.addEventListener("pointerover", (e) => {
      const t = e.target.closest && e.target.closest("[data-tip]");
      clearTimeout(this.t);
      if (!t) { this.hide(); return; }
      this.t = setTimeout(() => this.show(t), 280);
    });
    document.addEventListener("pointerdown", () => { clearTimeout(this.t); this.hide(); }, true);
  },
  show(t) {
    if (!t.isConnected) return;
    this.hide();
    const [title, key] = t.dataset.tip.split("|");
    const el = this.el = h("div", { class: "tip" }, h("b", {}, title), key ? h("kbd", {}, key) : null);
    document.body.append(el);
    const r = t.getBoundingClientRect(), er = el.getBoundingClientRect();
    el.style.left = clamp(r.left + r.width / 2 - er.width / 2, 6, innerWidth - er.width - 6) + "px";
    el.style.top = (r.bottom + 8 + er.height > innerHeight ? r.top - er.height - 8 : r.bottom + 8) + "px";
  },
  hide() { if (this.el) { this.el.remove(); this.el = null; } },
};

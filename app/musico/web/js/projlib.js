/* Musi-Co project library: every song in one screen, with names, covers, icons and colors.
   The Musi-Co logo is its button: click it to open the library, click it again to go back to the open song. */
"use strict";

const LIB_ICONS = {
  note: "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
  notes: "M10 17V4c3 1 7 3 7 8M10 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
  mic: "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3M8 22h8",
  drum: "M4 8c0-2 3.6-3.5 8-3.5S20 6 20 8s-3.6 3.5-8 3.5S4 10 4 8zM4 8v8c0 2 3.6 3.5 8 3.5s8-1.5 8-3.5V8M15.5 2 12 8M8.5 2 12 8",
  keys: "M3 4h18v16H3zM7.5 4v9h2V4M14.5 4v9h2V4M8.5 13v7M15.5 13v7M12 4v16",
  wave: "M2 12h3l3-8 4 16 4-12 3 4h3",
  headphones: "M3 18v-6a9 9 0 0 1 18 0v6M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z",
  guitar: "M21 3l-8 8M19 1.5l3.5 3.5M12.5 10.5a3.5 3.5 0 0 0-4.6-.4 2.6 2.6 0 0 0-.8 2.3C4.3 12.6 2 14.5 2 17c0 2.8 2.2 5 5 5 2.5 0 4.4-2.3 4.6-5.1a2.6 2.6 0 0 0 2.3-.8 3.5 3.5 0 0 0-.4-4.6zM7.5 16.5h.01",
  vinyl: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM12 12h.01",
  bolt: "M13 2 4 14h7l-1 8 9-12h-7z",
  fire: "M12 22c4 0 7-3 7-7 0-4.5-3-6.5-4-9.5-1 2-2 3-3 3 0-3-1-5.5-3-7.5 0 4.5-4 7-4 14 0 4 3 7 7 7z",
  star: "M12 2.5l2.9 6.4 7 .7-5.2 4.7 1.5 6.9L12 17.6l-6.2 3.6 1.5-6.9L2.1 9.6l7-.7z",
  heart: "M12 20.5s-7.5-4.6-9.3-9.2C1.4 8 3.4 4.5 7 4.5c2.1 0 3.6 1.2 5 3 1.4-1.8 2.9-3 5-3 3.6 0 5.6 3.5 4.3 6.8-1.8 4.6-9.3 9.2-9.3 9.2z",
  moon: "M21 13A9 9 0 1 1 11 3a7 7 0 0 0 10 10z",
  sun: "M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
  rocket: "M5 15c-1.5 1.3-2 5-2 5s3.7-.5 5-2c.7-.8.7-2.1-.1-2.9-.8-.8-2.1-.8-2.9-.1zM12 15l-3-3a22 22 0 0 1 2-4A13 13 0 0 1 22 2c0 2.7-.8 7.5-6 11a22 22 0 0 1-4 2zM9 12H4s.6-3 2-4c1.6-1.1 5 0 5 0M12 15v5s3-.6 4-2c1.1-1.6 0-5 0-5",
};
function libIcon(name, size = 24) {
  const s = svg("svg", { viewBox: "0 0 24 24", width: size, height: size, fill: "none", stroke: "currentColor", "stroke-width": 1.9, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" });
  s.append(svg("path", { d: LIB_ICONS[name] || LIB_ICONS.note }));
  return s;
}

const ProjLib = {
  isOpen: false, list: [], current: null, q: "", sort: "recent", info: null,

  /* the logo button; the title bar can move it anywhere, it only needs this call */
  bindButton(btn) {
    if (!btn || btn._lib) return;
    btn._lib = true;
    btn.addEventListener("click", () => this.toggle());
  },
  async boot() {
    this.bindButton($("#btnLibrary"));
    try { this.info = await api("GET", "/api/library"); } catch (e) { return; }
    if (this.info.show_at_start && !this.info.opened_file) this.open();
  },
  toggle() { this.isOpen ? this.close() : this.open(); },
  async open(opts = {}) {
    Menu.close?.();
    if (!this.el) this.build();
    this.isOpen = true;
    const bar = $("#mainbar");
    if (bar) document.documentElement.style.setProperty("--lib-top", Math.round(bar.getBoundingClientRect().bottom) + "px");
    document.body.classList.add("lib-open");
    this.el.hidden = false;
    this.mark();
    await this.load();
    if (opts.create) this.newDialog();
    else setTimeout(() => this.el && !this.el.hidden && this.search.focus({ preventScroll: true }), 40);
  },
  close() {
    if (!this.isOpen) return;
    this.isOpen = false;
    document.body.classList.remove("lib-open");
    if (this.el) this.el.hidden = true;
    this.mark();
  },
  mark() {
    const b = $("#btnLibrary");
    if (!b) return;
    b.classList.toggle("on", this.isOpen);
    const back = S.d ? `Back to “${S.d.name}”` : "Back to the song";
    b.dataset.tip = this.isOpen ? back : "Project library";
    b.setAttribute("aria-label", this.isOpen ? back : "Project library");
    b.setAttribute("aria-pressed", this.isOpen ? "true" : "false");
  },
  async load() {
    try { this.info = await api("GET", "/api/library"); } catch (e) { toast("Could not read your songs: " + e.message, true); return; }
    this.list = this.info.projects; this.current = this.info.current;
    this.render();
  },

  /* ------------------------------------------------ screen */
  build() {
    this.search = h("input", { type: "search", placeholder: "Search songs…", "aria-label": "Search songs", oninput: () => { this.q = this.search.value; this.render(); } });
    this.search.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); if (this.search.value) { this.search.value = ""; this.q = ""; this.render(); } else this.close(); } });
    const sort = h("select", { "aria-label": "Sort songs", onchange: () => { this.sort = sort.value; this.render(); } },
      h("option", { value: "recent" }, "Last edited"), h("option", { value: "name" }, "Name"), h("option", { value: "created" }, "Newest"));
    this.atStart = h("input", { type: "checkbox", onchange: async () => { try { await api("POST", "/api/library/prefs", { show_at_start: this.atStart.checked }); } catch (e) { toast(e.message, true); } } });
    this.count = h("small", { class: "pl-count" });
    this.grid = h("div", { class: "pl-grid", role: "list" });
    this.backBtn = h("button", { class: "btn", onclick: () => this.close() });
    this.el = h("section", { id: "projlib", hidden: true, "aria-label": "Project library" },
      h("div", { class: "pl-head" },
        h("div", { class: "pl-title" }, h("h2", {}, "Projects"), this.count),
        h("div", { class: "pl-tools" }, this.search, sort,
          h("button", { class: "btn", onclick: () => openSongFile() }, "Open .musico file…"),
          h("button", { class: "btn primary", onclick: () => this.newDialog() }, "+ New project"))),
      this.grid,
      h("div", { class: "pl-foot" }, h("label", { class: "row nowrap" }, this.atStart, "Show the library when Musi-Co opens"), h("div", { class: "spacer" }), this.backBtn));
    this.el.addEventListener("contextmenu", (e) => { if (!e.target.closest("input,select")) e.preventDefault(); });
    document.body.append(this.el);
  },
  items() {
    const q = this.q.trim().toLowerCase();
    let l = this.list.map((p) => (p.id === this.current && S.d ? { ...p, name: S.d.name, unsaved: !!S.unsaved } : p));
    if (q) l = l.filter((p) => p.name.toLowerCase().includes(q));
    if (this.sort === "name") l.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base", numeric: true }));
    else if (this.sort === "created") l.sort((a, b) => b.created - a.created);
    else l.sort((a, b) => (b.id === this.current) - (a.id === this.current) || b.modified - a.modified);
    return l;
  },
  render() {
    if (!this.el) return;
    const l = this.items();
    this.count.textContent = `${this.list.length} song${this.list.length === 1 ? "" : "s"}`;
    this.atStart.checked = !!this.info?.show_at_start;
    this.backBtn.textContent = S.d ? `Back to “${S.d.name}”` : "Back";
    this.backBtn.hidden = !S.d;
    this.grid.innerHTML = "";
    if (!this.q) this.grid.append(h("button", { class: "pl-card pl-new", role: "listitem", onclick: () => this.newDialog() },
      h("div", { class: "pl-cover" }, h("span", { class: "pl-plus" }, "+")), h("div", { class: "pl-info" }, h("b", {}, "New project"), h("small", {}, "Start an empty song"))));
    for (const p of l) this.grid.append(this.card(p));
    if (this.q && !l.length) this.grid.append(h("p", { class: "muted pl-empty" }, `No song is called “${this.q}”.`));
  },
  cover(p, big) {
    const c = h("div", { class: "pl-cover", style: { "--c": p.color } });
    if (p.cover) { c.style.backgroundImage = `url("${p.cover}")`; c.classList.add("img"); }
    else c.append(h("span", { class: "pl-glyph" }, libIcon(p.icon, big ? 56 : 46)));
    return c;
  },
  card(p) {
    const cur = p.id === this.current;
    const more = h("button", { class: "pl-more", "aria-label": `More for ${p.name}`, "data-tip": "Rename, cover, icon, color", onclick: (e) => { e.stopPropagation(); Menu.at(e.currentTarget, this.menu(p)); } },
      svg("svg", { viewBox: "0 0 24 24", width: 16, height: 16 }, svg("circle", { cx: 5, cy: 12, r: 2 }), svg("circle", { cx: 12, cy: 12, r: 2 }), svg("circle", { cx: 19, cy: 12, r: 2 })));
    const cv = this.cover(p);
    if (cur) cv.append(h("span", { class: "pl-badge" }, "Open now"));
    const name = h("b", { class: "pl-name", title: p.name }, p.name);
    const card = h("div", { class: "pl-card" + (cur ? " cur" : ""), role: "listitem", tabindex: 0, style: { "--c": p.color }, "aria-label": `${p.name}${cur ? ", open now" : ""}` },
      cv, more,
      h("div", { class: "pl-info" }, h("div", { class: "row nowrap" }, name, p.unsaved ? h("i", { class: "pl-dot", title: "Has unsaved changes" }) : null),
        h("small", {}, `${Math.round(p.bpm * 100) / 100} BPM · ${p.channels} channel${p.channels === 1 ? "" : "s"} · ${ago(p.modified)}`)));
    card.addEventListener("click", () => this.openSong(p));
    card.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); this.openSong(p); } else if (e.key === "F2") { e.preventDefault(); this.rename(p); } });
    card.addEventListener("contextmenu", (e) => { e.preventDefault(); Menu.open(this.menu(p), e.clientX, e.clientY); });
    return card;
  },
  menu(p) {
    const colors = this.info?.colors || [];
    return [
      { label: p.id === this.current ? "Back to this song" : "Open", on: () => this.openSong(p) },
      { label: "Rename…", key: "F2", on: () => this.rename(p) },
      { label: "Edit look…", on: () => this.lookDialog(p) }, "-",
      { label: "Choose a cover picture…", on: () => this.pickCover(p) },
      p.cover ? { label: "Remove the cover", on: () => this.removeCover(p) } : null,
      { label: "Icon", sub: Object.keys(LIB_ICONS).map((k) => ({ label: k[0].toUpperCase() + k.slice(1), checked: !p.cover && p.icon === k, on: () => this.setLook(p, { icon: k }) })) },
      { label: "Color", sub: colors.map((c) => ({ label: c, color: c, checked: p.color.toUpperCase() === c.toUpperCase(), on: () => this.setLook(p, { color: c }) })) },
    ];
  },

  /* ------------------------------------------------ actions */
  async openSong(p) {
    if (p.id === this.current) return this.close();
    if (!(await confirmUnsaved())) return;
    E.stop(); await flush();
    try { await api("POST", "/api/project/open", { id: p.id }); } catch (e) { return toast(e.message, true); }
    WM.closeTransient(); await pull(true);
    this.current = p.id;
    this.close();
    toast(`Opened “${S.d.name}”.`);
  },
  async rename(p) {
    const n = await ask("Rename song", p.name);
    if (n === null || !n.trim() || n.trim() === p.name) return;
    try {
      if (p.id === this.current) await flush();
      await api("POST", `/api/library/${encodeURIComponent(p.id)}`, { name: n });
      if (p.id === this.current) await pull(true);
    } catch (e) { return toast(e.message, true); }
    await this.load(); this.mark();
  },
  async setLook(p, look) {
    try { await api("POST", `/api/library/${encodeURIComponent(p.id)}`, look); } catch (e) { return toast(e.message, true); }
    await this.load();
  },
  async pickCover(p) {
    const [f] = await pickFile("image/png,image/jpeg,image/webp,image/gif");
    if (!f) return false;
    const fd = new FormData(); fd.append("file", f);
    try { await api("POST", `/api/library/${encodeURIComponent(p.id)}/cover`, null, fd); } catch (e) { toast(e.message, true); return false; }
    await this.load();
    return true;
  },
  async removeCover(p) {
    try { await api("DELETE", `/api/library/${encodeURIComponent(p.id)}/cover`); } catch (e) { return toast(e.message, true); }
    await this.load();
  },

  /* a picker for the icon and the color, used by Edit look and New project */
  lookPicker(state, onChange) {
    const colors = this.info?.colors || [];
    const sw = h("div", { class: "pl-swatches", role: "radiogroup", "aria-label": "Color" });
    const ic = h("div", { class: "pl-icons", role: "radiogroup", "aria-label": "Icon" });
    const paint = () => {
      sw.innerHTML = ""; ic.innerHTML = "";
      for (const c of colors) sw.append(h("button", { class: "pl-sw" + (state.color.toUpperCase() === c.toUpperCase() ? " on" : ""), role: "radio", "aria-checked": String(state.color.toUpperCase() === c.toUpperCase()), "aria-label": c, style: { "--c": c }, onclick: () => { state.color = c; paint(); onChange(); } }));
      for (const k of Object.keys(LIB_ICONS)) ic.append(h("button", { class: "pl-ic" + (state.icon === k ? " on" : ""), role: "radio", "aria-checked": String(state.icon === k), "aria-label": k, style: { "--c": state.color }, onclick: () => { state.icon = k; paint(); onChange(); } }, libIcon(k, 20)));
    };
    paint();
    return h("div", { class: "col", style: { gap: "8px" } }, h("h4", {}, "Color"), sw, h("h4", {}, "Icon"), ic);
  },
  dialog(title, body, okLabel, onOk) {
    return new Promise((res) => {
      const done = async (ok) => { if (ok && (await onOk()) === false) return; bg.remove(); document.removeEventListener("keydown", key, true); res(ok); };
      const key = (e) => { if (e.key === "Escape") { e.stopPropagation(); done(false); } else if (e.key === "Enter" && e.target.tagName === "INPUT") { e.preventDefault(); e.stopPropagation(); done(true); } };
      const bg = h("div", { class: "dlg-bg" }, h("div", { class: "dlg pl-dlg" }, h("h3", {}, title), body,
        h("div", { class: "row end" }, h("button", { class: "btn", onclick: () => done(false) }, "Cancel"), h("button", { class: "btn primary", onclick: () => done(true) }, okLabel))));
      document.body.append(bg);
      document.addEventListener("keydown", key, true);
      setTimeout(() => $("input", bg)?.focus(), 30);
    });
  },
  async lookDialog(p) {
    const st = { name: p.name, color: p.color, icon: p.icon };
    const name = h("input", { value: p.name, "aria-label": "Song name", maxlength: 80 });
    const prev = h("div", { class: "pl-prev" });
    const coverBtns = h("div", { class: "row" });
    const paintPrev = () => {
      const cur = this.list.find((x) => x.id === p.id) || p;
      prev.innerHTML = ""; prev.append(this.cover({ ...cur, color: st.color, icon: st.icon }, true));
      coverBtns.innerHTML = "";
      coverBtns.append(h("button", { class: "btn sm", onclick: async () => { if (await this.pickCover(p)) paintPrev(); } }, cur.cover ? "Change picture…" : "Choose a picture…"),
        cur.cover ? h("button", { class: "btn sm", onclick: async () => { await this.removeCover(p); paintPrev(); } }, "Remove picture") : null);
    };
    paintPrev();
    const body = h("div", { class: "col" }, h("div", { class: "row nowrap", style: { alignItems: "flex-start", gap: "14px" } },
      h("div", { class: "col", style: { gap: "8px" } }, prev, coverBtns),
      h("div", { class: "col grow" }, h("h4", {}, "Name"), name, h("small", { class: "muted" }, "A cover picture shows in place of the icon. Remove the picture to see the icon and color again."))),
      this.lookPicker(st, paintPrev));
    await this.dialog("Edit look", body, "Save", async () => {
      const nm = name.value.trim();
      if (!nm) { toast("A song needs a name.", true); return false; }
      try {
        if (nm !== p.name && p.id === this.current) await flush();
        await api("POST", `/api/library/${encodeURIComponent(p.id)}`, { ...(nm !== p.name ? { name: nm } : {}), color: st.color, icon: st.icon });
        if (nm !== p.name && p.id === this.current) await pull(true);
      } catch (e) { toast(e.message, true); return false; }
      await this.load(); this.mark();
    });
  },
  async newDialog() {
    const colors = this.info?.colors || ["#FF5A3C"];
    const st = { color: colors[this.list.length % colors.length], icon: "note" };
    const name = h("input", { value: `Song ${this.list.length + 1}`, "aria-label": "Song name", maxlength: 80 });
    const tempo = h("input", { type: "number", value: 130, min: 20, max: 999, "aria-label": "Tempo in BPM", style: { width: "90px" } });
    const prev = h("div", { class: "pl-prev" });
    const paintPrev = () => { prev.innerHTML = ""; prev.append(this.cover({ color: st.color, icon: st.icon }, true)); };
    paintPrev();
    const body = h("div", { class: "col" }, h("div", { class: "row nowrap", style: { alignItems: "flex-start", gap: "14px" } }, prev,
      h("div", { class: "col grow" }, h("h4", {}, "Name"), name, h("h4", {}, "Tempo (BPM)"), tempo)), this.lookPicker(st, paintPrev));
    await this.dialog("New project", body, "Create", async () => {
      const nm = name.value.trim() || "Untitled", bpm = clamp(+tempo.value || 130, 20, 999);
      if (!(await confirmUnsaved())) return false;
      E.stop(); await flush();
      try { await api("POST", "/api/project/new", { name: nm, bpm }); } catch (e) { toast(e.message, true); return false; }
      WM.closeTransient(); await pull(true);
      try { await api("POST", `/api/library/${encodeURIComponent(S.d.id)}`, { color: st.color, icon: st.icon }); } catch (e) {}
      this.current = S.d.id;
      this.close();
      toast(`Created “${nm}”.`);
    });
  },

  /* keys while the library is open: Escape goes back to the song, the rest stays out of the song's shortcuts */
  keyDown(e) {
    if (!this.isOpen) return false;
    const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (ctrl && (k === "s" || (k === "o" && e.shiftKey))) return false;
    if (document.querySelector(".dlg-bg")) return true;
    if (e.key === "Escape") { if (!Menu.el) { e.preventDefault(); this.close(); } return true; }
    if (ctrl && (k === "n")) { e.preventDefault(); this.newDialog(); return true; }
    if (ctrl && (k === "f" || k === "o")) { e.preventDefault(); this.search.focus(); return true; }
    if (!e.target?.closest?.("input,select,textarea") && /^Arrow/.test(e.key)) { this.arrow(e); return true; }
    if (e.target?.closest?.("input,select,textarea,button,.pl-card")) return true;
    if (e.key.length === 1 && !ctrl && !e.altKey) { this.search.focus(); return true; }
    return true;
  },
  arrow(e) {
    const cards = $$(".pl-card", this.grid);
    if (!cards.length) return;
    e.preventDefault();
    let i = cards.indexOf(document.activeElement);
    const cols = Math.max(1, Math.round(this.grid.clientWidth / (cards[0].offsetWidth + 16)));
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -cols, ArrowDown: cols }[e.key];
    i = i < 0 ? 0 : clamp(i + step, 0, cards.length - 1);
    cards[i].focus();
  },
};

function ago(t) {
  const s = Math.max(0, Date.now() / 1000 - t);
  if (s < 60) return "edited just now";
  const m = Math.round(s / 60); if (m < 60) return `edited ${m} min ago`;
  const hr = Math.round(m / 60); if (hr < 24) return `edited ${hr} h ago`;
  const d = Math.round(hr / 24); if (d < 30) return `edited ${d} day${d > 1 ? "s" : ""} ago`;
  return "edited " + new Date(t * 1000).toLocaleDateString();
}

/* Musi-Co title bar: the window buttons live in the toolbar (Windows), plus the update bell. */
"use strict";
const TitleBar = {
  st: { custom: false },
  ICONS: {
    min: '<svg viewBox="0 0 12 12"><path d="M2 6.5h8"/></svg>',
    max: '<svg viewBox="0 0 12 12"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx=".6"/></svg>',
    restore: '<svg viewBox="0 0 12 12"><rect x="2" y="3.8" width="6.2" height="6.2" rx=".6"/><path d="M4 3.8V2.6c0-.3.3-.6.6-.6h4.8c.3 0 .6.3.6.6v4.8c0 .3-.3.6-.6.6H8.2"/></svg>',
    close: '<svg viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7"/></svg>',
    bell: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5a2.2 2.2 0 0 0 4 0"/></svg>',
  },
  async init() {
    const row = $("#mainbar .tb-row1");
    if (!row) return;
    this.addBell(row);
    this.showLastUpdate();
    // the window may still be setting up its frame when the page loads: wait a little for it
    for (let i = 0; i < 24; i++) {
      try { this.st = await api("GET", "/api/window"); } catch (e) { this.st = { custom: false }; }
      if (this.st.custom || this.st.error || this.st.setting === false || !navigator.userAgent.includes("Windows")) break;
      await new Promise((r) => setTimeout(r, 250));
    }
    if (!this.st.custom) return;
    document.documentElement.classList.add("custom-frame");
    row.classList.add("drag-row");
    if (!this.st.native_drag) {
      // older WebView2: pywebview moves the window from these elements instead
      row.classList.add("pywebview-drag-region");
      row.querySelectorAll(":scope > .spacer").forEach((s) => s.classList.add("pywebview-drag-region"));
      row.addEventListener("dblclick", (e) => { if (e.target === row || e.target.classList.contains("spacer")) this.act("maximize"); });
    }
    const b = (cls, tip, act) => { const el = h("button", { class: "wbtn " + cls, "aria-label": tip, "data-tip": tip, onclick: () => this.act(act) }); return el; };
    this.bMin = b("min", "Minimize", "minimize"); this.bMax = b("max", "Maximize", "maximize"); this.bClose = b("close", "Close", "close");
    this.bMin.innerHTML = this.ICONS.min; this.bClose.innerHTML = this.ICONS.close;
    row.append(h("div", { class: "winctl" }, this.bMin, this.bMax, this.bClose));
    this.paintMax(this.st.maximized);
    let t; window.addEventListener("resize", () => { clearTimeout(t); t = setTimeout(() => this.refresh(), 120); });
    this.sendColor();
    if (typeof Theme !== "undefined") { const apply = Theme.apply; Theme.apply = function (...a) { const r = apply.apply(this, a); TitleBar.sendColor(); return r; }; }
  },
  paintMax(m) { if (!this.bMax) return; this.bMax.innerHTML = m ? this.ICONS.restore : this.ICONS.max; const tip = m ? "Restore" : "Maximize"; this.bMax.dataset.tip = tip; this.bMax.setAttribute("aria-label", tip); document.documentElement.classList.toggle("win-max", !!m); },
  async refresh() { try { const s = await api("GET", "/api/window"); this.paintMax(s.maximized); } catch (e) {} },
  async act(a) { try { await api("POST", "/api/window/action", { action: a }); } catch (e) { toast(e.message, true); } setTimeout(() => this.refresh(), 250); },
  sendColor() {
    const c = getComputedStyle(document.documentElement).getPropertyValue("--top-1").trim();
    if (/^#[0-9a-f]{6}$/i.test(c)) api("POST", "/api/window/color", { color: c }).catch(() => {});
  },

  /* ---------------- update bell */
  addBell(row) {
    const before = $("#btnSupport", row);
    this.bell = h("button", { id: "btnUpdate", class: "tbtn round upd", "aria-label": "Updates", "data-tip": "Updates", onclick: (e) => { e.stopPropagation(); this.togglePop(); } });
    this.bell.innerHTML = this.ICONS.bell;
    if (before) before.before(this.bell); else row.append(this.bell);
    const auto = () => localStorage.getItem("update:auto") !== "0";
    setTimeout(() => { if (auto() && !S.update) checkUpdates(true); }, 10000);
    setInterval(() => { if (auto()) checkUpdates(true); }, 6 * 3600e3);
  },
  setUpdate(r) {
    if (!this.bell) return;
    const on = !!(r && r.newer);
    this.bell.classList.toggle("has", on);
    const tip = on ? `Musi-Co ${r.latest} is ready` : "Updates";
    this.bell.dataset.tip = tip; this.bell.setAttribute("aria-label", tip);
    if (this.pop) this.fillPop();
  },
  togglePop() {
    if (this.pop) return this.closePop();
    this.pop = h("div", { class: "upd-pop", onclick: (e) => e.stopPropagation() });
    document.body.append(this.pop);
    const r = this.bell.getBoundingClientRect();
    this.pop.style.top = r.bottom + 8 + "px";
    this.pop.style.right = Math.max(8, innerWidth - r.right - 8) + "px";
    this.fillPop();
    if (!S.update) checkUpdates(true);
    this._off = (e) => { if (e.type === "keydown" && e.key !== "Escape") return; this.closePop(); };
    setTimeout(() => { document.addEventListener("click", this._off); document.addEventListener("keydown", this._off, true); });
  },
  closePop() {
    if (!this.pop) return;
    this.pop.remove(); this.pop = null;
    document.removeEventListener("click", this._off); document.removeEventListener("keydown", this._off, true);
  },
  fillPop() {
    const p = this.pop, r = S.update;
    p.innerHTML = "";
    if (!r) return p.append(h("b", {}, "Updates"), h("small", { class: "muted" }, "Checking…"));
    if (r.error) return p.append(h("b", {}, "Could not check for updates"), h("small", { class: "muted" }, r.error),
      h("div", { class: "row end" }, h("button", { class: "btn sm", onclick: () => checkUpdates(false) }, "Try again")));
    if (!r.newer) return p.append(h("b", {}, `You have the latest version (${r.current}).`),
      h("div", { class: "row end" }, h("button", { class: "btn sm", onclick: () => checkUpdates(false) }, "Check again")));
    p.append(h("b", {}, `Musi-Co ${r.latest} is ready`), h("small", { class: "muted" }, `You have ${r.current}. ${updateSizeText(r)}`),
      r.notes ? h("pre", { class: "upd-notes" }, r.notes) : null,
      h("div", { class: "row end" },
        h("button", { class: "btn sm", onclick: () => this.closePop() }, "Later"),
        h("button", { class: "btn sm", onclick: () => api("POST", "/api/open-url", { url: r.url }) }, "Release page"),
        h("button", { class: "btn sm primary", onclick: () => { this.closePop(); installUpdate(); } }, "Update now")));
  },
  /* after Musi-Co opens again: say what the update did, once */
  async showLastUpdate() {
    let r = null;
    try { r = await api("GET", "/api/update/result"); } catch (e) {}
    if (r && r.to) {
      if (r.ok) toast(`Musi-Co is updated to ${r.to}.`);
      else toast(`The update to ${r.to} did not finish, so Musi-Co kept ${r.from}. ${r.error || ""}`, true);
    }
    for (let i = 0; i < 50 && !(S.components && S.components.version); i++) await new Promise((res) => setTimeout(res, 200));
    const v = S.components && S.components.version;
    if (!v) return;
    let seen = null; try { seen = localStorage.getItem("app:version"); localStorage.setItem("app:version", v); } catch (e) {}
    if (seen && seen !== v && !(r && r.to)) toast(`Musi-Co is updated to ${v}.`);
  },
};
function updateSizeText(r) {
  const d = r.delta;
  const kb = (n) => (n >= 1048576 ? (n / 1048576).toFixed(1) + " MB" : Math.max(1, Math.round(n / 1024)) + " KB");
  if (d) return d.files ? `Downloads ${d.files} changed file${d.files === 1 ? "" : "s"} (${kb(d.bytes)})${d.deps ? " and updates the libraries" : ""}, then Musi-Co restarts.` : "Musi-Co restarts to finish.";
  return r.size ? `Downloads ${kb(r.size)}, then Musi-Co restarts by itself.` : "";
}
window.addEventListener("DOMContentLoaded", () => TitleBar.init().catch((e) => console.error(e)));

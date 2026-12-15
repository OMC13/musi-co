/* Musi-Co Real Instruments: free multisampled recordings (VSCO 2 CE, VCSL, FreePats), fetched on first use and kept on disk. */
"use strict";
const REAL_BY_ID = Object.fromEntries(REAL_DATA.map((r) => [r.id, r]));
const REAL_STATUS = {};
const REAL_COLORS = { Strings: "#D9824A", Winds: "#79B26A", Brass: "#E3AE45", Guitars: "#E0533D", Keys: "#8C9BFF", Mallets: "#2FC3A8", Plucked: "#C98BFF", Percussion: "#FF8A3D" }; // id -> {loaded, total}

class RealInst extends Instrument {
  constructor(ctx, out, p, ch) {
    super(ctx, out, p); this.ch = ch;
    this.tone = ctx.createBiquadFilter(); this.tone.type = "lowpass"; this.tone.Q.value = 0.5;
    this.amp = ctx.createGain(); this.tone.connect(this.amp).connect(out);
    this.load(p.lib); this.update(p);
  }
  load(lib) {
    this.lib = lib; this.R = REAL_BY_ID[lib]; this.bufs = [];
    if (!this.R) { this.loading = Promise.resolve(); return; }
    const st = REAL_STATUS[lib] = REAL_STATUS[lib] || { loaded: 0, total: this.R.notes.length, failed: 0 };
    const jobs = this.R.notes.map((_, k) => loadSample(`/real/${lib}/${k}`).then((b) => { if (this.lib !== lib) return; this.bufs[k] = b; if (b) st.loaded = Math.max(st.loaded, this.bufs.filter(Boolean).length); else st.failed++; }));
    this.loading = Promise.all(jobs);
  }
  ready() { return this.loading; }
  update(p) {
    this.p = p; if (p.lib !== this.lib) this.load(p.lib);
    const t = this.ctx.currentTime;
    this.tone.frequency.setTargetAtTime(200 * Math.pow(100, p.tone), t, 0.02);
    this.amp.gain.setTargetAtTime(p.volume, t, 0.02);
  }
  zone(pitch) {
    const R = this.R; if (!R) return -1;
    if (R.kind === "kit") { const n = R.notes.length, k = ((pitch - R.notes[0]) % n + n) % n; return this.bufs[k] ? k : -1; }
    let best = -1, bd = 1e9;
    for (let k = 0; k < R.notes.length; k++) { if (!this.bufs[k]) continue; const dd = Math.abs(R.notes[k] - pitch) + (R.notes[k] < pitch ? 0.1 : 0); if (dd < bd) { bd = dd; best = k; } }
    return best;
  }
  noteOn(t, pitch, vel = 100, dur = null) {
    const k = this.zone(pitch); if (k < 0) return;
    const p = this.p, ctx = this.ctx, R = this.R, buf = this.bufs[k];
    const s = ctx.createBufferSource(); s.buffer = buf;
    const semis = (R.kind === "kit" ? 0 : pitch - R.notes[k]) + p.pitch + p.fine / 100;
    s.playbackRate.value = Math.pow(2, semis / 12);
    const g = ctx.createGain();
    const v = Math.pow(vel / 127, 1 + p.velsens * 1.5);
    g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(v, t + Math.max(0.002, p.attack));
    s.connect(g).connect(this.tone);
    s.start(t, Math.min(buf.duration * 0.5, p.start));
    let done = false;
    const rel = R.kind === "kit" ? Math.max(p.release, 0.6) : p.release;
    const voice = { stop: (when, fast) => { if (done) return; done = true; release(g.gain, when, fast ? 0.01 : rel); try { s.stop(when + (fast ? 0.05 : rel * 2 + 0.05)); } catch (e) {} } };
    s.onended = () => { try { g.disconnect(); } catch (e) {} this.all.delete(voice); };
    if (dur && p.hold && R.kind !== "kit") voice.stop(t + dur);
    this.track(pitch, voice);
  }
}
RealInst.DEFS = [
  { k: "volume", label: "Volume", min: 0, max: 2, def: 1, group: "Sound" },
  { k: "tone", label: "Tone", min: 0, max: 1, def: 1, group: "Sound" },
  { k: "velsens", label: "Velocity", min: 0, max: 1, def: 0.5, group: "Sound" },
  { k: "pitch", label: "Pitch", min: -24, max: 24, def: 0, step: 1, unit: "st", group: "Sound", bipolar: true },
  { k: "fine", label: "Fine", min: -100, max: 100, def: 0, step: 1, unit: "ct", group: "Sound", bipolar: true },
  { k: "attack", label: "Attack", min: 0.002, max: 1.5, def: 0.004, unit: "s", group: "Envelope" },
  { k: "release", label: "Release", min: 0.02, max: 4, def: 0.35, unit: "s", group: "Envelope" },
  { k: "start", label: "Start", min: 0, max: 0.3, def: 0, unit: "s", group: "Envelope" },
  { k: "hold", label: "Note length", kind: "toggle", def: 1, group: "Envelope" },
];
RealInst.PRESETS = Object.fromEntries(REAL_DATA.map((r) => [r.label, { lib: r.id, release: r.release }]));
INSTRUMENTS.real = { label: "Real Instruments", cls: RealInst, color: "#D9A066", about: "Recorded instruments: strings, winds, brass, sax, guitars, pianos, percussion", family: "Real instruments", glyph: "violin", skin: "real" };

/* channel window panel: what is playing, where it comes from, download state */
function realPanel(ch, id) {
  const p = resolveParams("real", ch.preset, ch.params), R = REAL_BY_ID[p.lib];
  const box = h("div", { class: "realpanel" });
  if (!R) return box;
  const st = h("span", { class: "rp-st" });
  const bar = h("div", { class: "rp-bar" }, h("i"));
  const tick = () => {
    if (!box.isConnected) return;
    const s = REAL_STATUS[R.id] || { loaded: 0, total: R.notes.length, failed: 0 };
    bar.firstChild.style.width = (100 * s.loaded / s.total) + "%";
    st.textContent = s.loaded >= s.total ? `${s.total} recorded notes ready (saved on this computer)` : s.failed && s.loaded + s.failed >= s.total ? `Could not download ${s.failed} notes. Check the internet connection.` : `Downloading recorded notes… ${s.loaded}/${s.total}`;
    if (s.loaded < s.total) setTimeout(tick, 400);
  };
  setTimeout(tick, 0);
  const lo = noteName(R.notes[0]), hi = noteName(R.notes[R.notes.length - 1]);
  box.append(h("div", { class: "rp-top" }, glyphSvg(R.glyph, "currentColor", 30),
    h("div", { class: "col", style: { gap: "2px" } }, h("b", {}, R.label), h("small", {}, R.kind === "kit" ? `${R.notes.length} hits mapped from ${lo}` : `Range ${lo} – ${hi} · ${R.notes.length} sampled notes`)),
    h("span", { class: "spacer" }), h("span", { class: "fam" }, R.family)),
    bar, h("div", { class: "rp-foot" }, st, h("span", { class: "spacer" }), h("small", { class: "rp-credit" }, R.credit)));
  return box;
}

/* ---------------------------------------------------------------- Sound library window */
const SL = { tab: "real", q: "", lic: "cc0", res: null, busy: false, audio: null, info: null };
function openSoundLib(tab) {
  if (tab) SL.tab = tab;
  WM.open("soundlib", { icon: "violin", title: "Sound library", x: 220, y: 50, w: 900, h: 600, color: "#D9A066", render: renderSoundLib });
}
async function renderSoundLib(b) {
  b.innerHTML = ""; b.className = "wbody soundlib";
  const tabs = h("div", { class: "sl-tabs" }, ...[["real", "Real instruments"], ["fs", "Freesound search"]].map(([k, l]) => h("button", { class: SL.tab === k ? "on" : "", onclick: () => { SL.tab = k; WM.render("soundlib"); } }, l)));
  b.append(tabs);
  if (SL.tab === "real") {
    b.append(h("p", { class: "muted sl-intro" }, "Recorded instruments from free, public-domain (CC0) libraries. Each one downloads once (a few MB) the first time you play it, then works offline."));
    let info = SL.info; try { info = SL.info = await api("GET", "/api/realinst"); } catch (e) {}
    const byId = Object.fromEntries((info?.instruments || []).map((x) => [x.id, x]));
    for (const fam of [...new Set(REAL_DATA.map((r) => r.family))]) {
      const grid = h("div", { class: "sl-grid" });
      for (const r of REAL_DATA.filter((x) => x.family === fam)) {
        const st = byId[r.id] || { cached: 0, total: r.notes.length }, ready = st.cached >= st.total, job = st.job && st.job.running;
        grid.append(h("div", { class: "sl-card" + (ready ? " ready" : "") },
          h("span", { class: "sl-ic" }, glyphSvg(r.glyph, "currentColor", 24)),
          h("div", { class: "col grow", style: { gap: "2px", minWidth: 0 } }, h("b", {}, r.label), h("small", {}, ready ? "Ready · offline" : job ? `Downloading ${st.job.done}/${st.total}` : st.cached ? `${st.cached}/${st.total} notes saved` : `${st.total} notes · not downloaded`)),
          h("button", { class: "btn sm", "data-tip": "Add as a new channel", onclick: () => { addChannel({ type: "synth", synth: "real", preset: r.label, name: r.label }); toast(`${r.label} added to the channel rack.`); } }, "Add"),
          ready ? h("button", { class: "tbtn sm", "aria-label": "Delete the downloaded files", "data-tip": "Free the disk space (downloads again when used)", onclick: async () => { await api("POST", `/api/realinst/${r.id}/delete`); WM.render("soundlib"); } }, "✕")
            : h("button", { class: "tbtn sm", "data-tip": "Download now so it works offline", disabled: job, onclick: async () => { await api("POST", `/api/realinst/${r.id}/download`); slPoll(); WM.render("soundlib"); } }, "⤓")));
      }
      b.append(h("h4", { class: "sl-fam" }, fam), grid);
    }
    b.append(h("p", { class: "muted sl-credit" }, "Sources: ", ...Object.values(info?.sources || {}).filter((v, i, a) => a.indexOf(v) === i).map((s) => h("span", { class: "chip" }, s))));
    return;
  }
  // Freesound
  const cfg = await api("GET", "/api/settings").catch(() => ({}));
  const key = h("input", { type: "password", value: cfg.freesound_key || "", placeholder: "Paste your Freesound API key", "aria-label": "Freesound API key" });
  key.addEventListener("keydown", (e) => e.stopPropagation());
  key.addEventListener("change", async () => { await api("POST", "/api/freesound/key", { key: key.value }); toast("Freesound key saved."); });
  b.append(h("div", { class: "sl-fs-key" }, h("span", { class: "muted" }, "Freesound has thousands of free recordings, including mezwed, zokra, gasba, darbuka and oud. Search needs a free API key:"),
    h("div", { class: "row nowrap" }, key, h("button", { class: "btn sm", onclick: () => api("POST", "/api/open-url", { url: "https://freesound.org/apiv2/apply/" }) }, "Get a free key"))));
  const q = h("input", { value: SL.q, placeholder: "Search: mezwed, zokra, darbuka, oud, violin…", "aria-label": "Search Freesound" });
  q.addEventListener("keydown", (e) => { e.stopPropagation(); if (e.key === "Enter") go(); });
  const lic = h("select", { "aria-label": "License" }, h("option", { value: "cc0", selected: SL.lic === "cc0" }, "CC0 only (no credit needed)"), h("option", { value: "by", selected: SL.lic === "by" }, "CC0 + Attribution (credit the author)"));
  lic.addEventListener("change", () => (SL.lic = lic.value));
  const go = async () => {
    SL.q = q.value.trim(); if (!SL.q) return;
    SL.busy = true; WM.render("soundlib");
    try { SL.res = await api("GET", `/api/freesound/search?q=${encodeURIComponent(SL.q)}&lic=${SL.lic}`); } catch (e) { SL.res = { error: e.message }; }
    SL.busy = false; WM.render("soundlib");
  };
  b.append(h("div", { class: "row nowrap sl-search" }, q, lic, h("button", { class: "btn primary", onclick: go }, SL.busy ? "Searching…" : "Search")));
  const list = h("div", { class: "sl-results" });
  if (SL.res?.error) list.append(h("p", { class: "warn" }, SL.res.error));
  for (const r of SL.res?.results || []) {
    const url = r.previews?.["preview-hq-mp3"];
    list.append(h("div", { class: "sl-row" },
      h("button", { class: "tbtn sm", "aria-label": "Listen", onclick: () => { if (SL.audio) SL.audio.pause(); SL.audio = new Audio(url); SL.audio.play(); } }, "▶"),
      h("div", { class: "col grow", style: { gap: "1px", minWidth: 0 } }, h("b", { class: "ell" }, r.name), h("small", { class: "muted ell" }, `${r.username} · ${(r.duration || 0).toFixed(1)} s · ${/Creative Commons 0|publicdomain\/zero/i.test(r.license) ? "CC0" : "CC BY (credit " + r.username + ")"}`)),
      h("button", { class: "btn sm", onclick: async (e) => {
        e.currentTarget.disabled = true;
        try { const g = await api("POST", "/api/freesound/get", { id: r.id, name: r.name, url, user: r.username, license: r.license });
          addChannel({ type: "sampler", sample: g.src, name: r.name.replace(/\.\w+$/, "").slice(0, 24) }); toast("Added to the channel rack as a sampler. Credits are kept in sounds/freesound/CREDITS.txt."); }
        catch (err) { toast(err.message, true); } } }, "Add to rack")));
  }
  if (!SL.res && !SL.busy) list.append(h("p", { class: "muted" }, "Tip: for a mezwed you can play melodically, add a long single note, open the sampler and turn on Key track."));
  b.append(list);
}
function slPoll() { clearTimeout(SL.pt); SL.pt = setTimeout(async () => { if (!WM.isOpen("soundlib")) return; const i = await api("GET", "/api/realinst").catch(() => null); SL.info = i; if (i && i.instruments.some((x) => x.job?.running)) slPoll(); WM.render("soundlib"); }, 900); }

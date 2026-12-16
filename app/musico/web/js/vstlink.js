/* VST links: each VST channel (and each open VST effect window) talks straight to its plugin's own process.
   - sound: a "vstin" audio node in the channel strip asks the process for sound through a Worker that holds the
     WebSocket, so the plugin plays through Musi-Co's mixer like any other instrument;
   - notes: the keyboard, the piano roll and the playlist send notes timed to the exact frame of that stream;
   - window: the plugin's own window is placed over the ".vstview" box of its Musi-Co window and follows it. */
"use strict";

const VST_WORKER = `
let ws = null, port = null;
onmessage = (e) => {
  const m = e.data;
  if (m.open) {
    port = m.port || null;
    ws = new WebSocket(m.url);
    ws.binaryType = "arraybuffer";
    ws.onopen = () => { ws.send(JSON.stringify({ t: "hello", sr: m.sr })); postMessage({ t: "open" }); };
    ws.onclose = () => postMessage({ t: "closed" });
    ws.onerror = () => postMessage({ t: "error" });
    ws.onmessage = (ev) => {
      if (typeof ev.data === "string") {
        const j = JSON.parse(ev.data);
        if (j.t === "z") { if (port) port.postMessage({ z: j.n }); }
        else postMessage(j);
      } else if (port) { const f = new Float32Array(ev.data); port.postMessage({ buf: f }, [f.buffer]); }
    };
    if (port) port.onmessage = (ev) => { if (ws && ws.readyState === 1 && ev.data.need) ws.send(JSON.stringify({ t: "need", n: ev.data.need })); };
  } else if (m.send) { if (ws && ws.readyState === 1) ws.send(JSON.stringify(m.send)); }
  else if (m.close) { try { ws && ws.close(); } catch (e) {} close(); }
};`;

const VstLink = {
  links: {},
  workerUrl: null,
  failed: {},
  crashes: {},
  trackTimer: null,

  sid(item, key) { return item.state || `${key}.bin`; },
  sig(item, key) { return [item.path, item.plugin_name || "", this.sid(item, key)].join("|"); },
  live(key) { const l = this.links[key]; return !!(l && l.audio && l.rep && l.open); },
  has(key) { const l = this.links[key]; return !!(l && !l.dead); },

  /* keep one link per VST channel; effects get one while their window is open */
  sync(d) {
    if (!E.ctx) return;
    const want = new Set();
    for (const ch of d.channels) if (ch.type === "vst" && ch.path) { want.add(ch.id); this.ensure(ch, ch.id, true); }
    for (const m of d.mixer) for (const f of m.fx) if (f.type === "vst" && this.links[f.id]) { want.add(f.id); this.ensure(f, f.id, false); }
    for (const k of Object.keys(this.links)) if (!want.has(k)) this.drop(k, true);
    for (const l of Object.values(this.links)) this.wire(l);
  },
  ensure(item, key, audio) {
    const sig = this.sig(item, key);
    let l = this.links[key];
    if (l && l.sig === sig && !l.dead) return l;
    if (l && l.sig === sig && (this.crashes[key] || []).filter((t) => Date.now() - t < 60000).length > 3) return l;
    if (Date.now() - (this.failed[key + sig] || 0) < 15000) return l && l.sig === sig ? l : null;
    if (l) this.drop(key, false);
    l = this.links[key] = { key, sig, audio, item, open: false, rep: null, editor: { state: "closed" }, node: null, worker: null, dead: false };
    this.connect(l);
    return l;
  },
  async connect(l) {
    try {
      const r = await api("POST", "/api/vst/live/open", { key: l.key, path: l.item.path, plugin_name: l.item.plugin_name, state: l.item.state });
      if (this.links[l.key] !== l) return;
      l.editor = r.editor || l.editor;
      l.instrument = r.instrument;
      if (!r.port) throw new Error("The plugin process gave no address.");
      if (!this.workerUrl) this.workerUrl = URL.createObjectURL(new Blob([VST_WORKER], { type: "text/javascript" }));
      const w = l.worker = new Worker(this.workerUrl);
      let port2 = null;
      if (l.audio && r.instrument) {
        const ch = new MessageChannel();
        l.node = new AudioWorkletNode(E.ctx, "vstin", { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2] });
        l.node.port.postMessage({ port: ch.port1 }, [ch.port1]);
        l.node.port.onmessage = (e) => { l.rep = e.data; };
        port2 = ch.port2;
        this.wire(l);
      } else l.audio = false;
      w.onmessage = (e) => this.onMsg(l, e.data);
      w.postMessage({ open: true, url: `ws://127.0.0.1:${r.port}/?t=${encodeURIComponent(r.token)}`, sr: E.ctx.sampleRate, port: port2 }, port2 ? [port2] : []);
    } catch (e) {
      if (this.links[l.key] !== l) return;
      l.dead = true;
      this.failed[l.key + l.sig] = Date.now();
      l.error = e.message;
      toast(`${l.item.name || "Plugin"}: ${e.message}`, true);
      E.scheduleRenders();
      WM.render("ch:" + l.key);
    }
  },
  wire(l) {
    if (!l.node) return;
    const C = E.G && E.G.chans[l.key];
    const target = C ? C.gain : null;
    if (l.target === target) return;
    if (l.target) try { l.node.disconnect(l.target); } catch (e) {}
    if (target) l.node.connect(target);
    l.target = target;
  },
  onMsg(l, m) {
    if (m.t === "open") { l.open = true; if (l.wantEditor) this.editor(l.key, l.wantEditor); }
    else if (m.t === "closed" || m.t === "error") {
      const was = l.open; l.open = false; l.rep = null;
      if (this.links[l.key] === l && !l.dropping) {
        // the plugin process ended (crash or restart): play from renders until it is back
        l.dead = true;
        const c = (this.crashes[l.key] = (this.crashes[l.key] || []).filter((t) => Date.now() - t < 60000));
        c.push(Date.now());
        if (was && c.length <= 3) {
          toast(`${l.item.name || "Plugin"} stopped working. Starting it again…`, true);
          setTimeout(() => { if (E.d) this.sync(E.d); }, 1500);
        } else if (was) toast(`${l.item.name || "Plugin"} keeps stopping, so it plays from a render for now. Press Try again in its window.`, true);
        E.scheduleRenders();
        WM.render("ch:" + l.key);
      }
    } else if (m.t === "hello") { if (m.editor) this.onEditor(l, m.editor); }
    else if (m.t === "editor") this.onEditor(l, m);
    else if (m.t === "state") {
      // the plugin's settings changed in its window: record them (renders for export use them)
      editQuiet((d) => {
        const c = Song.channel(d, l.key);
        if (c) { c.state = m.sid; c.state_rev = Date.now(); }
        for (const ins of d.mixer) for (const f of ins.fx) if (f.id === l.key) { f.state = m.sid; f.state_rev = Date.now(); }
      });
    }
  },
  onEditor(l, info) {
    const before = l.editor && l.editor.state;
    l.editor = info;
    if (info.state === "closed") l.wantEditor = null;
    if (info.state === "embedded") this.track(true);
    const wid = this.winId(l.key);
    if (wid && before !== info.state) {
      WM.render(wid);
      if (info.state === "embedded") requestAnimationFrame(() => this.fitWindow(wid, l.key));
    }
  },
  winId(key) {
    if (WM.isOpen("ch:" + key)) return "ch:" + key;
    return Object.keys(WM.wins).find((id) => id.startsWith("fx:") && id.endsWith(":" + key) && WM.isOpen(id)) || null;
  },
  /* make the Musi-Co window big enough to show the whole plugin window */
  fitWindow(wid, key) {
    const w = WM.wins[wid];
    if (!w || w.max) return;
    const ws = $("#workspace");
    const needW = w.el.offsetWidth - w.body.clientWidth + w.body.scrollWidth;
    const needH = w.el.offsetHeight - w.body.clientHeight + w.body.scrollHeight;
    const nw = Math.min(ws.clientWidth, Math.max(w.w, needW)), nh = Math.min(ws.clientHeight, Math.max(w.h, needH));
    if (nw === w.w && nh === w.h) return;
    w.w = nw; w.h = nh;
    w.x = Math.max(0, Math.min(w.x, ws.clientWidth - w.w)); w.y = Math.max(0, Math.min(w.y, ws.clientHeight - w.h));
    WM.place(w); WM.save(wid, w);
  },
  drop(key, stop) {
    const l = this.links[key];
    if (!l) return;
    l.dropping = true;
    delete this.links[key];
    try { if (l.node) l.node.disconnect(); } catch (e) {}
    if (l.worker) l.worker.postMessage({ close: true });
    if (stop) api("POST", "/api/vst/live/stop", { key }).catch(() => {});
  },
  send(key, msg) { const l = this.links[key]; if (l && l.worker && l.open) { l.worker.postMessage({ send: msg }); return true; } return false; },

  /* ---------- notes */
  frameAt(l, t) { const r = l.rep; return r ? Math.max(0, Math.round(r.played + t * E.ctx.sampleRate - r.frame)) : undefined; },
  note(key, t, p, v, dur) {
    const l = this.links[key];
    if (!l || !this.live(key)) return false;
    const at = this.frameAt(l, t);
    this.send(key, { t: "on", p, v, at });
    if (dur != null) this.send(key, { t: "off", p, at: at + Math.max(1, Math.round(dur * E.ctx.sampleRate)) });
    return true;
  },
  key(ch, on, p, v) {
    const l = this.links[ch.id] || this.ensure(ch, ch.id, true);
    if (l && l.open) return this.send(ch.id, { t: on ? "on" : "off", p, v });
    // the page can't stream this plugin: its process plays the note on the sound card itself
    if (!l || l.dead) api("POST", "/api/vst/note", { key: ch.id, type: on ? "on" : "off", p, v }).catch(() => {});
    return true;
  },
  panicAll() { for (const k of Object.keys(this.links)) this.send(k, { t: "panic" }); },

  /* ---------- the plugin's window */
  editor(key, what = "open") {
    const l = this.links[key];
    if (!l) return;
    if (what !== "close") l.wantEditor = what === "float" ? "float" : "open";
    else l.wantEditor = null;
    if (!this.send(key, { t: "editor", do: what }) && l.dead)
      api("POST", "/api/vst/editor", { key, path: l.item.path, plugin_name: l.item.plugin_name, state: l.item.state, do: what }).catch((e) => toast(e.message, true));
  },
  openFor(item, key, audio) { const l = this.ensure(item, key, audio); if (l && !l.dead && l.editor.state === "closed" && l.wantEditor !== "open") this.editor(key, "open"); return l; },

  /* keep each embedded plugin window over its box: position, the part that shows, and hidden when covered */
  track(on) {
    if (on && !this.trackTimer) { const loop = () => { this.trackTimer = requestAnimationFrame(loop); this.place(); }; this.trackTimer = requestAnimationFrame(loop); }
  },
  place() {
    let any = false;
    const dpr = window.devicePixelRatio || 1;
    const vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
    const menuOpen = !!document.querySelector(".menu, .dlg-bg, #picker, .fatal, .snapzone, .lp-veil");
    for (const l of Object.values(this.links)) {
      if (l.editor.state !== "embedded" || !l.open) continue;
      any = true;
      const el = document.querySelector(`.vstview[data-vst="${l.key}"]`);
      let msg = { t: "place", x: 0, y: 0, cx: 0, cy: 0, cw: 0, ch: 0, vis: false };
      if (el && el.isConnected && !document.hidden) {
        const r = el.getBoundingClientRect();
        const win = el.closest(".win"), body = el.closest(".wbody");
        let vis = r.width > 0 && r.height > 0 && win && !win.hidden && !menuOpen;
        // the visible part: inside its window body and the page
        const b = body ? body.getBoundingClientRect() : r;
        let x0 = Math.max(r.left, b.left, 0), y0 = Math.max(r.top, b.top, 0), x1 = Math.min(r.right, b.right, vw), y1 = Math.min(r.bottom, b.bottom, vh);
        // another Musi-Co window on top of it hides it (a native window can't be drawn under page content)
        if (vis && win) {
          const z = +win.style.zIndex || 0;
          for (const o of Object.values(WM.wins)) {
            if (o.el === win || o.el.hidden || (+o.el.style.zIndex || 0) < z) continue;
            const q = o.el.getBoundingClientRect();
            if (q.left < x1 && q.right > x0 && q.top < y1 && q.bottom > y0) { vis = false; break; }
          }
        }
        if (vis && x1 > x0 && y1 > y0) {
          const X = Math.round(r.left * dpr), Y = Math.round(r.top * dpr);
          msg = { t: "place", x: X, y: Y, cx: Math.round(x0 * dpr) - X, cy: Math.round(y0 * dpr) - Y, cw: Math.round((x1 - x0) * dpr), ch: Math.round((y1 - y0) * dpr), vis: true };
        }
        if (el.classList.contains("covered") === !!msg.vis) el.classList.toggle("covered", !msg.vis);
      }
      const s = JSON.stringify(msg);
      const now = performance.now();
      if (s !== l.lastPlace || (msg.vis && now - (l.placeAt || 0) > 1000)) { l.lastPlace = s; l.placeAt = now; this.send(l.key, msg); }
    }
    if (!any && this.trackTimer) { cancelAnimationFrame(this.trackTimer); this.trackTimer = null; }
  },
};
window.addEventListener("resize", () => { for (const l of Object.values(VstLink.links)) l.lastPlace = null; });

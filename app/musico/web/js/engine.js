/* Musi-Co audio engine: builds the audio graph from the song, schedules playback, renders offline. */
"use strict";

const SR = 44100;
const sig = (d) => d.sig || 4;

/* ------------------------------------------------------------------ audio settings (stored in this window) */
const AudioCfg = {
  get() { try { return { driver: "wasapi", out: "", rate: 0, latency: "interactive", ...JSON.parse(localStorage.getItem("audio") || "{}") }; } catch (e) { return { driver: "wasapi", out: "", rate: 0, latency: "interactive" }; } },
  set(o) { try { localStorage.setItem("audio", JSON.stringify({ ...this.get(), ...o })); } catch (e) {} },
};

/* ------------------------------------------------------------------ song helpers (shared with the UI) */
const Song = {
  pattern(d, id) { return d.patterns.find((p) => p.id === (id || d.current_pattern)) || d.patterns[0]; },
  channel(d, id) { return d.channels.find((c) => c.id === id); },
  patternBeats(d, p) {
    let end = Math.max(4, (p.bars || 0) * sig(d));
    for (const cd of Object.values(p.data || {})) {
      const st = cd.steps || [];
      for (let i = st.length - 1; i >= 0; i--) if (st[i]) { end = Math.max(end, (i + 1) / 4); break; }
      for (const n of cd.notes || []) end = Math.max(end, n.s + n.d);
    }
    return Math.max(sig(d), Math.ceil(end / sig(d) - 1e-6) * sig(d));
  },
  songBeats(d) {
    let end = 0;
    for (const c of d.playlist.clips) end = Math.max(end, c.start + c.len);
    return Math.max(sig(d), Math.ceil(end / sig(d) - 1e-6) * sig(d));
  },
  loopBeats(d) { return d.mode === "song" ? Song.songBeats(d) : Song.patternBeats(d, Song.pattern(d)); },
  /* note events in content beats [x0, x1): {ch, b, p, v, d} */
  events(d, x0, x1, onlyCh) {
    const out = [];
    const emit = (p, base, from, to, cutEnd) => {
      for (const [cid, cd] of Object.entries(p.data || {})) {
        if (onlyCh && cid !== onlyCh) continue;
        const ch = Song.channel(d, cid);
        if (!ch) continue;
        (cd.steps || []).forEach((on, i) => {
          if (!on) return;
          const b = base + i * 0.25;
          if (b >= from && b < to && b < cutEnd) out.push({ ch: cid, b, p: ch.root || 60, v: typeof on === "number" ? on : 100, d: 0.25 });
        });
        for (const n of cd.notes || []) {
          const b = base + n.s;
          if (b >= from && b < to && b < cutEnd) out.push({ ch: cid, b, p: n.p, v: n.v ?? 100, d: Math.min(n.d, cutEnd - b) });
        }
      }
    };
    if (d.mode !== "song") {
      const p = Song.pattern(d);
      emit(p, 0, x0, x1, Infinity);
    } else {
      for (const c of d.playlist.clips) {
        if (c.kind !== "pattern" || d.playlist.tracks[c.track]?.mute || c.mute) continue;
        const end = c.start + c.len;
        if (end <= x0 || c.start >= x1) continue;
        const p = d.patterns.find((q) => q.id === c.ref);
        if (!p) continue;
        const PL = Song.patternBeats(d, p);
        const off = c.off || 0;
        for (let base = c.start - off; base < Math.min(end, x1); base += PL) {
          if (base + PL <= Math.max(x0, c.start)) continue;
          emit(p, base, Math.max(x0, c.start), Math.min(x1, end), end);
        }
      }
    }
    return out;
  },
  /* audio regions in content beats: {ch, start, len, off(sec)} */
  audioRegions(d) {
    if (d.mode !== "song") return [];
    return d.playlist.clips.filter((c) => c.kind === "audio" && !d.playlist.tracks[c.track]?.mute && !c.mute)
      .map((c) => ({ id: c.id, ch: c.ref, start: c.start, len: c.len, off: c.off || 0 }));
  },
};

/* ------------------------------------------------------------------ graph */
class Graph {
  constructor(ctx, opts = {}) {
    this.ctx = ctx; this.offline = !!opts.offline; this.env = opts.env || {};
    this.ins = []; this.chans = {}; this.d = null;
    this.out = ctx.createGain();
    if (!opts.noDestination) this.out.connect(ctx.destination);
  }
  bpm() { return this.d ? Number(this.d.bpm) : 120; }

  sync(d) {
    this.d = d;
    const ctx = this.ctx;
    // inserts
    d.mixer.forEach((m, i) => {
      let I = this.ins[i];
      if (!I) {
        I = this.ins[i] = { input: ctx.createGain(), pan: ctx.createStereoPanner(), vol: ctx.createGain(), mute: ctx.createGain(),
                            an: ctx.createAnalyser(), output: ctx.createGain(), fx: [], fxSig: null, route: null, frozen: null };
        I.an.fftSize = 2048;
        I.pan.connect(I.vol).connect(I.mute).connect(I.output);
        I.output.connect(I.an);
        I.input.connect(I.pan);
      }
      const hasVst = m.fx.some((f) => f.type === "vst" && f.enabled !== false);
      const fsig = JSON.stringify(m.fx.map((f) => [f.id, f.type, f.enabled !== false])) + (hasVst ? "v" : "");
      if (fsig !== I.fxSig) this.rebuildFx(I, m, i, hasVst);
      else for (const f of I.fx) { const src = m.fx.find((x) => x.id === f.id); if (src && f.obj) { f.obj.set({ ...fxDefaults(f.type), ...(src.params || {}) }); const mix = src.mix ?? 1; if (f.wet) f.wet.gain.setTargetAtTime(mix, ctx.currentTime, 0.01); if (f.dry) f.dry.gain.setTargetAtTime(1 - mix, ctx.currentTime, 0.01); } }
      const t = ctx.currentTime;
      I.pan.pan.setTargetAtTime(m.pan || 0, t, 0.01);
      I.vol.gain.setTargetAtTime(Math.pow(10, (m.vol_db || 0) / 20), t, 0.01);
    });
    // routing & solo
    const solo = d.mixer.some((m, i) => i > 0 && m.solo);
    d.mixer.forEach((m, i) => {
      const I = this.ins[i];
      const target = i === 0 ? this.out : (this.ins[m.route || 0] || this.ins[0]).input;
      if (I.route !== target) { if (I.route) try { I.output.disconnect(I.route); } catch (e) {} I.output.connect(target); I.route = target; }
      const audible = !m.mute && (i === 0 || !solo || m.solo);
      I.mute.gain.setTargetAtTime(audible ? 1 : 0, ctx.currentTime, 0.01);
    });
    this.wireSidechains(d);
    // channels
    const seen = new Set();
    for (const ch of d.channels) {
      seen.add(ch.id);
      let C = this.chans[ch.id];
      const kindSig = ch.type + "|" + (ch.synth || "");
      if (!C || C.kindSig !== kindSig) {
        if (C) this.removeChannel(ch.id);
        C = this.chans[ch.id] = { kindSig, gain: ctx.createGain(), pan: ctx.createStereoPanner(), an: ctx.createAnalyser(), inst: null, insert: null };
        C.an.fftSize = 2048;
        C.gain.connect(C.pan); C.pan.connect(C.an);
        if (ch.type === "sampler") C.inst = new Sampler(ctx, C.gain, resolveParams("sampler", ch.preset, ch.params), ch);
        else if (ch.type === "synth" && INSTRUMENTS[ch.synth]) C.inst = new INSTRUMENTS[ch.synth].cls(ctx, C.gain, resolveParams(ch.synth, ch.preset, ch.params), ch, { offline: this.offline });
      } else if (C.inst) {
        const type = ch.type === "sampler" ? "sampler" : ch.synth;
        C.inst.update(resolveParams(type, ch.preset, ch.params));
        if (C.inst.setChannel) C.inst.setChannel(ch);
      }
      const ins = this.ins[ch.insert ?? 0] || this.ins[0];
      if (C.insert !== ins) { if (C.insert) try { C.pan.disconnect(C.insert.input); } catch (e) {} C.pan.connect(ins.input); C.insert = ins; }
      const t = ctx.currentTime;
      C.gain.gain.setTargetAtTime(ch.mute ? 0 : ch.vol ?? 0.78, t, 0.01);
      C.pan.pan.setTargetAtTime(ch.pan || 0, t, 0.01);
    }
    for (const id of Object.keys(this.chans)) if (!seen.has(id)) this.removeChannel(id);
  }

  removeChannel(id) {
    const C = this.chans[id];
    if (!C) return;
    if (C.inst) C.inst.dispose();
    try { C.pan.disconnect(); C.gain.disconnect(); } catch (e) {}
    delete this.chans[id];
  }

  rebuildFx(I, m, idx, hasVst) {
    try { I.input.disconnect(); } catch (e) {}
    for (const f of I.fx) if (f.obj) f.obj.dispose();
    I.fx = []; I.fxSig = JSON.stringify(m.fx.map((f) => [f.id, f.type, f.enabled !== false])) + (hasVst ? "v" : "");
    I.hasVst = hasVst;
    if (I.frozenIn) { try { I.frozenIn.disconnect(); } catch (e) {} I.frozenIn = null; }
    if (hasVst) {
      // the chain is processed by the engine (frozen); the live input is muted and the frozen audio plays instead
      I.frozenIn = this.ctx.createGain(); I.frozenIn.connect(I.pan);
      return;
    }
    let node = I.input;
    for (const f of m.fx) {
      if (f.enabled === false || !EFFECTS[f.type]) continue;
      const obj = new EFFECTS[f.type].cls(this.ctx, { ...fxDefaults(f.type), ...(f.params || {}) }, this);
      // FL-style slot mix: dry/wet around each effect
      const sum = this.ctx.createGain(), dry = this.ctx.createGain(), wet = this.ctx.createGain();
      const mix = f.mix ?? 1; dry.gain.value = 1 - mix; wet.gain.value = mix;
      node.connect(obj.input); node.connect(dry).connect(sum);
      obj.output.connect(wet).connect(sum);
      node = sum;
      I.fx.push({ id: f.id, type: f.type, obj, dry, wet });
    }
    node.connect(I.pan);
    I.sidechains = null;
  }

  wireSidechains(d) {
    d.mixer.forEach((m, i) => {
      const I = this.ins[i];
      for (const f of I.fx) {
        if (f.type !== "ducker") continue;
        const src = this.ins[Number(f.obj.p.source)];
        if (f.src === src) continue;
        if (f.src) try { f.src.output.disconnect(f.obj.node); } catch (e) {}
        if (src && src !== I) { src.output.connect(f.obj.node, 0, 1); f.src = src; }
      }
    });
  }

  ready() { return Promise.all(Object.values(this.chans).map((c) => c.inst && c.inst.ready())); }
  finalize() { for (const c of Object.values(this.chans)) if (c.inst && c.inst.finalize) c.inst.finalize(); }
  noteOn(chId, t, p, v, dur) { const C = this.chans[chId]; if (C && C.inst) C.inst.noteOn(t, p, v, dur); }
  noteOff(chId, t, p) { const C = this.chans[chId]; if (C && C.inst) C.inst.noteOff(t, p); }
  allOff(t) { for (const C of Object.values(this.chans)) if (C.inst) C.inst.allOff(t); }
  fxObj(insert, fxId) { const I = this.ins[insert]; return I && I.fx.find((f) => f.id === fxId)?.obj; }
}

/* ------------------------------------------------------------------ WAV */
function encodeWav(channels, sr = SR, bits = 24) {
  const n = channels[0].length, nc = channels.length, bps = bits / 8;
  const buf = new ArrayBuffer(44 + n * nc * bps), v = new DataView(buf);
  const w = (o, s) => { for (let i = 0; i < s.length; i++) v.setUint8(o + i, s.charCodeAt(i)); };
  w(0, "RIFF"); v.setUint32(4, 36 + n * nc * bps, true); w(8, "WAVE"); w(12, "fmt ");
  v.setUint32(16, 16, true); v.setUint16(20, bits === 32 ? 3 : 1, true); v.setUint16(22, nc, true); v.setUint32(24, sr, true);
  v.setUint32(28, sr * nc * bps, true); v.setUint16(32, nc * bps, true); v.setUint16(34, bits, true); w(36, "data"); v.setUint32(40, n * nc * bps, true);
  let o = 44;
  for (let i = 0; i < n; i++) for (let c = 0; c < nc; c++) {
    const s = Math.max(-1, Math.min(1, channels[c][i]));
    if (bits === 32) v.setFloat32(o, channels[c][i], true);
    else if (bits === 24) { const x = Math.round(s * 8388607); v.setUint8(o, x & 255); v.setUint8(o + 1, (x >> 8) & 255); v.setUint8(o + 2, (x >> 16) & 255); }
    else v.setInt16(o, Math.round(s * 32767), true);
    o += bps;
  }
  return new Blob([buf], { type: "audio/wav" });
}

/* ------------------------------------------------------------------ engine */
const E = {
  ctx: null, G: null, d: null, playing: false, startCtx: 0, startBeat: 0, pos: 0, sched: 0, timer: null,
  sources: new Set(), metronome: false, vstBufs: {}, freezes: {}, vstPending: {}, buffers: new Map(), onTick: null,
  liveWs: null, status: "",

  async init() {
    const cfg = AudioCfg.get();
    try { this.ctx = new AudioContext({ latencyHint: cfg.latency || "interactive", sampleRate: cfg.rate || SR }); }
    catch (e) { this.ctx = new AudioContext({ latencyHint: "interactive", sampleRate: SR }); }
    if (cfg.out && cfg.driver !== "asio") this.setOutput(cfg.out);
    // Voice Live's listener decides in the audio thread, so its deciding code is loaded there first
    await this.ctx.audioWorklet.addModule("js/vlcore.js");
    await this.ctx.audioWorklet.addModule("js/worklets.js");
    this.G = new Graph(this.ctx, { env: { bpm: () => this.bpm() } });
    this.G.env = this.G;
  },
  bpm() { return this.d ? Number(this.d.bpm) : 120; },
  sync(d) {
    const modeChanged = this.d && (this.d.mode !== d.mode || this.d.current_pattern !== d.current_pattern);
    this.d = d;
    this.G.sync(d);
    if (window.VstLink) VstLink.sync(d);
    this.loadAudio(d);
    this.scheduleRenders();
    if (this.playing && modeChanged) this.play(0);
  },
  resume() { if (this.ctx.state !== "running") this.ctx.resume(); },

  /* ---------- audio devices */
  async setOutput(id) {
    if (!this.ctx.setSinkId) throw new Error("This window cannot choose an output device; it uses the Windows default.");
    await this.ctx.setSinkId(id || "");
  },
  /* ASIO: tap the master and stream it to the engine process, which plays it on the ASIO driver */
  async asioStart() {
    const cfg = AudioCfg.get();
    const st = await api("GET", "/api/audio/devices");
    if (!st.available) throw new Error("Install the audio components first (Settings › Components).");
    if (!st.asio) throw new Error("Windows reports no ASIO driver. Install your interface's driver (Behringer UMC: \"UMC Driver\" from behringer.com) and restart Musi-Co.");
    const dev = st.asio_output ?? ""; // a name, or empty: the engine picks the interface's own driver
    const inputs = st.asio_input || "1";
    this.asioStop();
    const micWasOpen = !!(window.Mic && Mic.src);
    if (micWasOpen) Mic.close();
    const ws = new WebSocket(`ws://${location.host}/ws/asio`);
    ws.binaryType = "arraybuffer";
    const ready = new Promise((res, rej) => {
      ws.onopen = () => ws.send(JSON.stringify({ device: dev, rate: this.ctx.sampleRate, block: st.asio_block || 256, inputs }));
      ws.onmessage = (m) => { if (typeof m.data !== "string") return; const r = JSON.parse(m.data); if (r.ok) res(r); else rej(new Error(r.error)); };
      ws.onerror = () => rej(new Error("Could not reach the audio engine."));
      setTimeout(() => rej(new Error("The ASIO driver did not answer within 10 seconds.")), 10000);
    });
    let info;
    try { info = await ready; } catch (e) { try { ws.close(); } catch (er) {} throw e; }
    const block = info.block || st.asio_block || 256;
    const tap = new AudioWorkletNode(this.ctx, "tap", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2] });
    tap.port.postMessage({ size: Math.max(128, Math.min(1024, block)) });
    tap.port.onmessage = (e) => { if (ws.readyState === 1 && ws.bufferedAmount < 1 << 17) ws.send(e.data.buffer); };
    const silent = this.ctx.createGain(); silent.gain.value = 0;
    try { this.G.out.disconnect(this.ctx.destination); } catch (e) {}
    this.G.out.connect(tap); tap.connect(silent).connect(this.ctx.destination);
    // the microphone through the same ASIO stream
    let inNode = null;
    if (info.inputs) {
      inNode = new AudioWorkletNode(this.ctx, "asioin", { numberOfInputs: 0, numberOfOutputs: 1, outputChannelCount: [2] });
      inNode.port.postMessage({ target: Math.max(256, block * 2) });
    }
    ws.onmessage = (m) => { if (typeof m.data !== "string" && inNode) inNode.port.postMessage(m.data, [m.data]); };
    // let go of the Windows output: the ASIO driver plays everything now, and the interface isn't held twice
    let sinkNone = false;
    if (this.ctx.setSinkId) { try { await this.ctx.setSinkId({ type: "none" }); sinkNone = true; } catch (e) {} }
    ws.onclose = () => { if (this.asio && this.asio.ws === ws) { toast("ASIO stopped. Musi-Co plays through Windows audio again."); this.asioStop(); } };
    this.asio = { ws, tap, silent, info, inNode, sinkNone };
    if (micWasOpen) Mic.open().catch(() => {});
    UI.status(`ASIO · ${info.device} · ${info.total_ms ?? info.latency_ms} ms`);
    setTimeout(() => UI.status(""), 4000);
    return info;
  },
  asioStop() {
    const a = this.asio; this.asio = null;
    if (!a) return;
    const micWasAsio = window.Mic && Mic.asioIn;
    if (micWasAsio) Mic.close();
    try { this.G.out.disconnect(a.tap); } catch (e) {}
    try { a.tap.disconnect(); a.silent.disconnect(); } catch (e) {}
    try { a.inNode && a.inNode.disconnect(); } catch (e) {}
    try { a.ws.close(); } catch (e) {}
    try { this.G.out.connect(this.ctx.destination); } catch (e) {}
    if (a.sinkNone && this.ctx.setSinkId) this.ctx.setSinkId(AudioCfg.get().out || "").catch(() => {});
    if (micWasAsio) Mic.open().catch(() => {});
  },

  /* ---------- timing */
  beatAt(t) { return this.startBeat + ((t - this.startCtx) * this.bpm()) / 60; },
  timeAt(b) { return this.startCtx + ((b - this.startBeat) * 60) / this.bpm(); },
  loopLen() {
    const d = this.d, L = Song.loopBeats(d);
    if (d.mode !== "song") return L;
    // song mode: an empty playlist plays on (like FL); playing past the end runs to the next bar line before looping
    const sg = sig(d);
    if (!d.playlist.clips.length) return 512 * sg;
    const from = this.playing ? this.startBeat || 0 : this.pos || 0;
    return Math.max(L, Math.ceil((from + 1e-6) / sg) * sg + sg);
  },
  position() { if (!this.playing) return this.pos; const L = this.loopLen(); const b = this.beatAt(this.ctx.currentTime); return ((b % L) + L) % L; },

  play(from = null) {
    this.resume();
    this.stop(true);
    const L = this.loopLen();
    this.startBeat = from ?? (this.pos >= L ? 0 : this.pos);
    this.startCtx = this.ctx.currentTime + 0.06;
    this.sched = this.startBeat;
    this.playing = true;
    this.firstRange = true;
    this.tick();
    this.timer = setInterval(() => this.tick(), 25);
  },
  stop(keep) {
    if (this.playing) this.pos = this.position();
    if (!keep && !this.playing) this.pos = 0;
    this.playing = false;
    clearInterval(this.timer);
    const t = this.ctx.currentTime;
    for (const s of this.sources) { try { s.stop(t + 0.01); } catch (e) {} }
    this.sources.clear();
    this.G.allOff(t);
    if (window.VstLink) VstLink.panicAll();
  },
  seek(b) { if (this.playing) this.play(b); else this.pos = b; },

  tick() {
    const d = this.d, L = this.loopLen();
    const horizon = this.beatAt(this.ctx.currentTime + 0.12);
    if (horizon <= this.sched) return;
    this.scheduleRange(this.sched, horizon, L);
    this.sched = horizon;
  },
  scheduleRange(c0, c1, L) {
    const d = this.d;
    for (let k = Math.floor(c0 / L); k * L < c1; k++) {
      const base = k * L, x0 = Math.max(0, c0 - base), x1 = Math.min(L, c1 - base);
      if (x1 <= x0) continue;
      for (const e of Song.events(d, x0, x1)) {
        const t = this.timeAt(base + e.b);
        if (this.vstChan(e.ch)) {
          // VST instruments play live in their own process, notes timed to the sample of its stream
          VstLink.note(e.ch, Math.max(t, this.ctx.currentTime), e.p, e.v, (e.d * 60) / this.bpm());
          continue;
        }
        this.G.noteOn(e.ch, Math.max(t, this.ctx.currentTime), e.p, e.v, (e.d * 60) / this.bpm());
      }
      if (this.metronome) for (let b = Math.ceil(x0); b < x1; b++) this.click(this.timeAt(base + b), b % sig(d) === 0);
      this.scheduleBuffers(base, x0, x1, this.firstRange && k === Math.floor(c0 / L));
    }
    this.firstRange = false;
  },
  /* audio clips, rendered VST channels and frozen inserts */
  regions() {
    const d = this.d, L = this.loopLen(), out = [];
    for (const r of Song.audioRegions(d)) {
      const ch = Song.channel(d, r.ch);
      const buf = ch && this.buffers.get(ch.file);
      if (buf && buf !== "loading") out.push({ buf, node: this.G.chans[ch.id]?.gain, start: r.start, len: r.len, off: r.off });
    }
    for (const [cid, v] of Object.entries(this.vstBufs)) if (v.buf && v.mode === this.modeKey() && this.G.chans[cid] && !VstLink.live(cid)) out.push({ buf: v.buf, node: this.G.chans[cid].gain, start: 0, len: L, off: 0 });
    for (const [i, v] of Object.entries(this.freezes)) { const I = this.G.ins[i]; if (v.buf && v.mode === this.modeKey() && I && I.frozenIn) out.push({ buf: v.buf, node: I.frozenIn, start: 0, len: L, off: 0 }); }
    return out;
  },
  scheduleBuffers(base, x0, x1, first) {
    const spb = 60 / this.bpm();
    for (const r of this.regions()) {
      if (!r.node) continue;
      let offBeats = null;
      if (r.start >= x0 && r.start < x1) offBeats = 0;
      else if (first && r.start < x0 && r.start + r.len > x0) offBeats = x0 - r.start;
      if (offBeats === null) continue;
      const s = this.ctx.createBufferSource();
      s.buffer = r.buf;
      s.connect(r.node);
      const when = Math.max(this.ctx.currentTime, this.timeAt(base + r.start + offBeats));
      const off = r.off + offBeats * spb;
      const dur = (r.len - offBeats) * spb;
      if (off < r.buf.duration) { s.start(when, off, Math.max(0.01, dur)); this.sources.add(s); s.onended = () => this.sources.delete(s); }
    }
  },
  click(t, accent) {
    const o = this.ctx.createOscillator(), g = this.ctx.createGain();
    o.frequency.value = accent ? 1760 : 1320;
    g.gain.setValueAtTime(0.25, t); g.gain.exponentialRampToValueAtTime(0.001, t + 0.05);
    o.connect(g).connect(this.G.out); o.start(t); o.stop(t + 0.06);
  },

  /* ---------- audio files used by audio clips */
  loadAudio(d) {
    for (const ch of d.channels) {
      if (ch.type !== "audio" || !ch.file || this.buffers.has(ch.file)) continue;
      this.buffers.set(ch.file, "loading");
      loadSample(ch.file).then((b) => this.buffers.set(ch.file, b));
    }
  },

  /* ---------- keyboard / live */
  /* when: an audio-clock time to play at (Voice Live plays each note a fixed few ms after it was heard, so
     notes keep their spacing however late the page gets the news). Left out: now. */
  keyOn(chId, p, v = 100, when = 0) {
    this.resume();
    const ch = Song.channel(this.d, chId);
    if (!ch) return;
    if (ch.type === "vst") return VstLink.key(ch, true, p, v);
    this.G.noteOn(chId, Math.max(this.ctx.currentTime, when || 0), p, v, null);
  },
  keyOff(chId, p, when = 0) {
    const ch = Song.channel(this.d, chId);
    if (!ch) return;
    if (ch.type === "vst") return VstLink.key(ch, false, p, 0);
    this.G.noteOff(chId, Math.max(this.ctx.currentTime, when || 0), p);
  },
  preview(chId, p = null) { const ch = Song.channel(this.d, chId); if (!ch) return; const pitch = p ?? (ch.root || 60); this.keyOn(chId, pitch, 100); setTimeout(() => this.keyOff(chId, pitch), 250); },

  /* ---------- VST instruments and VST effect chains are rendered by the engine process */
  modeKey() { const d = this.d; return d.mode === "song" ? "song" : "pat:" + d.current_pattern; },
  vstChan(id) { const ch = Song.channel(this.d, id); return ch && ch.type === "vst"; },
  scheduleRenders() {
    clearTimeout(this.renderTimer);
    this.renderTimer = setTimeout(() => this.renderVst(), 500);
  },
  /* VST instruments render offline only for export, or while their live process isn't running */
  async renderVst(all = false) {
    const d = this.d, L = this.loopLen(), secs = (L * 60) / this.bpm();
    for (const ch of d.channels.filter((c) => c.type === "vst")) {
      // (a track with a VST effect plays a processed copy, so its VST instruments are still rendered for it)
      const frozenIns = d.mixer[ch.insert ?? 0]?.fx.some((f) => f.type === "vst" && f.enabled !== false);
      if (!all && VstLink.has(ch.id) && !frozenIns) continue;
      const ev = Song.events(d, 0, L, ch.id).map((e) => ({ t: (e.b * 60) / this.bpm(), p: e.p, v: e.v, d: (e.d * 60) / this.bpm() }));
      const sigS = JSON.stringify([ev, ch.path, ch.plugin_name, ch.state, ch.state_rev, secs]);
      const cur = this.vstBufs[ch.id];
      if (cur && cur.sig === sigS) continue;
      if (!ev.length) { this.vstBufs[ch.id] = { sig: sigS, buf: null, mode: this.modeKey() }; continue; }
      this.setStatus(`Rendering ${ch.name}…`);
      try {
        const r = await api("POST", "/api/vst/render", { key: ch.id, path: ch.path, plugin_name: ch.plugin_name, state: ch.state, events: ev, length: secs + 2 });
        const buf = await loadSample("/files/" + r.file);
        this.vstBufs[ch.id] = { sig: sigS, buf, mode: this.modeKey() };
        if (this.playing) this.restartRegions();
      } catch (e) { toast(`${ch.name}: ${e.message}`, true); this.vstBufs[ch.id] = { sig: sigS, buf: null, mode: this.modeKey() }; }
    }
    await this.renderFreezes();
    this.setStatus("");
  },
  async renderFreezes() {
    const d = this.d;
    for (let i = 0; i < d.mixer.length; i++) {
      const m = d.mixer[i];
      if (!m.fx.some((f) => f.type === "vst" && f.enabled !== false)) { delete this.freezes[i]; continue; }
      const feeding = d.channels.filter((c) => (c.insert ?? 0) === i);
      const sigS = JSON.stringify([this.modeKey(), m.fx, feeding, Song.events(d, 0, this.loopLen()).filter((e) => feeding.some((c) => c.id === e.ch)), Song.audioRegions(d), d.bpm]);
      if (this.freezes[i]?.sig === sigS) continue;
      this.setStatus(`Processing ${m.name} plugins…`);
      // a track with a VST effect is processed as a whole by the plugin host, which has no version of these
      const OFFLINE = new Set(["eq", "comp", "reverb", "delay", "chorus", "dist", "filter", "limiter", "pitch", "gate", "phaser", "lofi"]);
      const lost = m.fx.filter((f) => f.type !== "vst" && f.enabled !== false && !OFFLINE.has(f.type)).map((f) => EFFECTS[f.type]?.label || f.type);
      if (lost.length) toast(`${m.name}: ${lost.join(", ")} can't run next to a VST effect on the same mixer track. Move ${lost.length > 1 ? "them" : "it"} to another track (route this track into it).`, true);
      try {
        const dry = await this.renderOffline({ onlyInsertInput: i });
        const fd = new FormData();
        fd.append("key", "ins" + i); fd.append("chain", JSON.stringify(m.fx)); fd.append("bpm", d.bpm);
        fd.append("file", encodeWav([dry.getChannelData(0), dry.getChannelData(1)], SR, 32), "dry.wav");
        const r = await api("POST", "/api/vst/chain", null, fd);
        SAMPLE_CACHE.delete("/files/" + r.file);
        const buf = await loadSample("/files/" + r.file);
        this.freezes[i] = { sig: sigS, buf, mode: this.modeKey() };
        if (this.playing) this.restartRegions();
      } catch (e) { toast(`${m.name}: ${e.message}`, true); this.freezes[i] = { sig: sigS, buf: null, mode: this.modeKey() }; }
    }
  },
  restartRegions() { if (this.playing) this.play(this.position()); },
  setStatus(s) { this.status = s; if (window.UI) UI.status(s); },

  /* ---------- offline rendering: whole song, stems, or one insert's dry input */
  async renderOffline(opts = {}) {
    const d = JSON.parse(JSON.stringify(this.d));
    const L = this.loopLen(), spb = 60 / Number(d.bpm);
    const tail = opts.onlyInsertInput != null ? 0.5 : 3;
    const len = Math.ceil((L * spb + tail) * SR);
    const stemIns = opts.stems ? d.mixer.map((m, i) => i).filter((i) => i === 0 || d.channels.some((c) => (c.insert ?? 0) === i)).slice(0, 15) : null;
    const nch = stemIns ? stemIns.length * 2 : 2;
    const octx = new OfflineAudioContext(nch, len, SR);
    await octx.audioWorklet.addModule("js/worklets.js");
    const G = new Graph(octx, { offline: true, noDestination: true });
    G.env = G;
    if (opts.onlyInsertInput != null) {
      const k = opts.onlyInsertInput;
      d.channels = d.channels.filter((c) => (c.insert ?? 0) === k);
      d.mixer = d.mixer.map((m, i) => ({ ...m, fx: [], vol_db: 0, pan: 0, mute: false, solo: false, route: i === k ? 0 : m.route }));
      d.mixer[0] = { ...d.mixer[0], fx: [], vol_db: 0 };
    }
    G.sync(d);
    await G.ready();
    if (stemIns) {
      octx.destination.channelCount = nch; octx.destination.channelCountMode = "explicit"; octx.destination.channelInterpretation = "discrete";
      const merger = octx.createChannelMerger(nch);
      stemIns.forEach((ins, j) => { const sp = octx.createChannelSplitter(2); G.ins[ins].output.connect(sp); sp.connect(merger, 0, 2 * j); sp.connect(merger, 1, 2 * j + 1); });
      merger.connect(octx.destination);
    } else G.out.connect(octx.destination);
    for (const e of Song.events(d, 0, L)) {
      if (Song.channel(d, e.ch)?.type === "vst") continue;
      G.noteOn(e.ch, e.b * spb, e.p, e.v, e.d * spb);
    }
    G.finalize();
    const regions = [];
    for (const r of Song.audioRegions(d)) { const ch = Song.channel(d, r.ch); const b = ch && this.buffers.get(ch.file); if (b && b !== "loading" && G.chans[ch.id]) regions.push({ buf: b, node: G.chans[ch.id].gain, ...r }); }
    for (const [cid, v] of Object.entries(this.vstBufs)) if (v.buf && G.chans[cid]) regions.push({ buf: v.buf, node: G.chans[cid].gain, start: 0, len: L, off: 0 });
    if (opts.onlyInsertInput == null) for (const [i, v] of Object.entries(this.freezes)) if (v.buf && G.ins[i]?.frozenIn) regions.push({ buf: v.buf, node: G.ins[i].frozenIn, start: 0, len: L, off: 0 });
    for (const r of regions) { const s = octx.createBufferSource(); s.buffer = r.buf; s.connect(r.node); s.start(r.start * spb, r.off, r.len * spb); }
    const out = await octx.startRendering();
    if (stemIns) out.stemInserts = stemIns;
    return out;
  },
  async ensureRendered() { await this.renderVst(true); },
};

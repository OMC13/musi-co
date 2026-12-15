/* Looper engine (audio thread) for the Musi-Co Looper.
   One stereo input (the mic after the input effects) and six stereo outputs: tracks 1 to 5, then the rhythm.
   Everything that has to be sample accurate lives here: the shared measure clock, recording and overdubbing,
   loop length and tempo from the first loop, quantized start, stop and record, latency compensation,
   one level of undo and redo per track, reverse, one shot, speed, fades and the rhythm machine.
   The page (looper.js) sends button presses and settings, and gets a status message about 30 times a second. */
const LP_SH = 14, LP_CH = 1 << LP_SH, LP_MASK = LP_CH - 1;
const LP_MAX_SEC = 300; // five minutes a track
let LP_CLOCK = null; // the looper's clock, shared with the effects below (all processors of one page share this scope)

/* Rhythm patterns: 16 steps a measure (sixteenths in 4/4). k kick, s snare, h closed hat, o open hat, c click, r rim. */
const LP_PATTERNS = [
  { name: "Rock", k: "x.......x.x.....", s: "....x.......x...", h: "x.x.x.x.x.x.x.x." },
  { name: "Pop", k: "x...x...x...x...", s: "....x.......x...", h: "x.x.x.x.x.x.x.x.", o: "..............x." },
  { name: "Hip-hop", k: "x......x..x.....", s: "....x.......x...", h: "x.x.x.x.x.x.x.xx" },
  { name: "Boom bap", k: "x.....x...x..x..", s: "....x.......x...", h: "x.x.x.x.x.x.x.x." },
  { name: "Trap", k: "x.......x.....x.", s: "........x.......", h: "x.xxx.x.x.xxx.xx" },
  { name: "House", k: "x...x...x...x...", s: "....x.......x...", h: "x.x.x.x.x.x.x.x.", o: "..x...x...x...x." },
  { name: "Funk", k: "x..x..x...x..x..", s: "....x..x.x..x...", h: "xxxxxxxxxxxxxxxx" },
  { name: "Dembow", k: "x...x...x...x...", s: "...x..x....x..x.", h: "x.x.x.x.x.x.x.x." },
  { name: "Drum & bass", k: "x.........x.....", s: "....x.......x...", h: "x.x.x.x.x.x.x.x." },
  { name: "Maqsoum", k: "x.......x.......", s: "..x...x.....x...", r: "x...x...x...x..." },
  { name: "Saidi", k: "x.....x.x.......", s: "..x.........x...", r: "....x.......x..." },
  { name: "Malfuf", k: "x.......x.......", s: "......x.......x.", h: "x.x.x.x.x.x.x.x." },
  { name: "Ayoub", k: "x.....x.x.....x.", s: "....x.......x..." },
  { name: "Shuffle", k: "x.....x.x.....x.", s: "....x.......x...", h: "x..xx..xx..xx..x" },
  { name: "Metronome", c: "x...x...x...x..." },
];
const LP_KITS = [
  { name: "Studio", kick: [150, 48, 0.32], snare: [190, 0.16, 0.7], hat: 0.035, open: 0.22 },
  { name: "808", kick: [120, 42, 0.7], snare: [230, 0.2, 0.55], hat: 0.03, open: 0.3 },
  { name: "Tight", kick: [180, 60, 0.18], snare: [260, 0.09, 0.8], hat: 0.02, open: 0.12 },
];

class LooperProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    const sr = sampleRate;
    this.sr = sr;
    this.bpm = 100; this.beats = 4; this.quant = "measure"; this.recAction = "dub"; this.lat = 0;
    this.firstSetsTempo = true; this.countIn = false; this.minBpm = 60; this.maxBpm = 200;
    this.gm = 0; this.running = false;
    this.tracks = [];
    for (let i = 0; i < 5; i++) this.tracks.push(this.newTrack());
    this.rh = { on: false, pat: 0, kit: 0, step: -1, voices: [] };
    this.noiseSeed = 22222;
    this.declick = Math.round(0.006 * sr);
    this.stEvery = Math.round(sr / 30); this.stN = 0;
    this.port.onmessage = (e) => this.msg(e.data || {});
  }

  newTrack() {
    return {
      st: "empty", cl: [], cr: [], L: 0, n: 0, anchor: 0, recBpm: 0, free: false, tempoRec: false,
      recCount: 0, recLen: 0, endAt: null, pend: null, tail: 0, wpos: 0, fph: 0, osStart: 0,
      g: 0, gTo: 0, gStep: 0, afterFade: null, undo: null, undoSt: 0, lastW: -1, peak: 0,
      // settings
      sync: true, reverse: false, oneShot: false, speed: 1, dubMode: "over", fb: 1, startMode: "imm", stopMode: "imm",
      fadeIn: 1, fadeOut: 1, measures: 0, bounce: false, input: true,
    };
  }

  /* ---------- messages from the page ---------- */
  msg(m) {
    if (m.t === "cfg") {
      for (const k of ["beats", "quant", "recAction", "lat", "firstSetsTempo", "countIn", "minBpm", "maxBpm"]) if (m[k] != null) this[k] = m[k];
      if (m.bpm) this.bpm = Math.max(20, Math.min(320, m.bpm));
    } else if (m.t === "tempo") { this.bpm = Math.max(20, Math.min(320, m.bpm)); }
    else if (m.t === "trk") { Object.assign(this.tracks[m.i], m.set || {}); }
    else if (m.t === "btn") this.button(m.i, m.b);
    else if (m.t === "all") this.allBtn(m.b);
    else if (m.t === "rhythm") {
      const r = this.rh;
      if (m.pat != null) r.pat = Math.max(0, Math.min(LP_PATTERNS.length - 1, m.pat | 0));
      if (m.kit != null) r.kit = Math.max(0, Math.min(LP_KITS.length - 1, m.kit | 0));
      if (m.on != null) this.setRhythm(!!m.on);
      if (m.toggle) this.setRhythm(this.running ? !r.on : true);
    } else if (m.t === "load") this.load(m);
    else if (m.t === "get") this.send(m);
    else if (m.t === "clearAll") { for (let i = 0; i < 5; i++) this.clear(i); this.running = false; }
    else if (m.t === "bounceSet") this.bounceSet(m);
  }

  setRhythm(on) {
    const r = this.rh;
    if (on && !this.running) { this.gm = 0; this.running = true; r.step = -1; }
    r.on = on;
    if (!on) r.voices.length = 0;
  }

  /* ---------- the clock ---------- */
  M() { return (60 * this.beats * this.sr) / this.bpm; } // samples a measure
  anyActive() {
    for (const t of this.tracks) if (t.st === "rec" || t.st === "dub" || t.st === "play" || t.pend) return true;
    return false;
  }
  masterLoop() { // the longest playing synced loop: "loop" quantize waits for its start
    let best = null;
    for (const t of this.tracks) if ((t.st === "play" || t.st === "dub") && t.n > 0 && !t.free && (!best || t.n > best.n)) best = t;
    return best;
  }
  nextAt(kind, t) {
    const gm = this.gm, eps = 1e-7;
    if (kind === "loopOwn" && t && t.n > 0) return t.anchor + Math.ceil((gm - t.anchor - eps) / t.n) * t.n;
    if (this.quant === "loop") {
      const m = this.masterLoop();
      if (m) return m.anchor + Math.ceil((gm - m.anchor - eps) / m.n) * m.n;
    }
    return Math.ceil(gm - eps);
  }
  startClock(at) { this.gm = at; this.running = true; this.rh.step = -1; }

  /* ---------- buttons ---------- */
  button(i, b) {
    const t = this.tracks[i];
    if (!t) return;
    if (b === "rp") this.recPlay(t);
    else if (b === "stop") this.stopBtn(t);
    else if (b === "clear") this.clear(i, true);
    else if (b === "undo") this.undoBtn(t);
    else if (b === "play") { if (t.st === "stop") this.recPlay(t); }
  }

  recPlay(t) {
    if (t.pend) { t.pend = null; return; } // a second press cancels what was waiting
    if (t.st === "empty") return this.armRec(t);
    if (t.st === "rec") return this.stopRec(t);
    if (t.st === "play") { if (t.oneShot) return this.startPlay(t, true); return this.startDub(t); }
    if (t.st === "dub") { t.st = "play"; return; }
    if (t.st === "stop") {
      if (!this.running) { this.startClock(0); this.startPlay(t); return; }
      if (t.free || this.quant === "off" || t.oneShot && t.n === 0) return this.startPlay(t);
      t.pend = { a: "play", at: this.nextAt("q", t) };
    }
  }

  armRec(t) {
    const empty = this.tracks.every((x) => x.st === "empty");
    if (!this.running) {
      if (this.countIn && !(t.sync === false)) { this.startClock(-1); t.pend = { a: "rec", at: 0 }; this.countClick = true; return; }
      this.startClock(0);
      t.tempoRec = this.firstSetsTempo && empty && !this.rh.on && t.sync !== false;
      return this.beginRec(t);
    }
    if (t.sync === false || this.quant === "off") return this.beginRec(t);
    t.pend = { a: "rec", at: this.nextAt("q", t) };
  }

  beginRec(t) {
    t.st = "rec"; t.pend = null; t.cl = []; t.cr = []; t.recCount = 0; t.recLen = 0; t.L = 0; t.n = 0;
    t.anchor = this.gm; t.free = t.sync === false; t.recBpm = this.bpm; t.g = 1; t.gTo = 1; t.tail = 0; t.undo = null; t.undoSt = 0;
    t.endAt = !t.free && !t.tempoRec && t.measures > 0 ? t.anchor + t.measures : null;
    t.n = t.endAt != null ? t.measures : 0; t.stopping = false; t.stopAfterRec = false;
  }

  stopRec(t) {
    if (t.st !== "rec" || t.stopping) return;
    const M = this.M();
    if (t.free || t.tempoRec) {
      const len = Math.max(64, t.recCount);
      if (t.tempoRec) {
        let n = Math.max(1, Math.round(len / M));
        let bpm = (60 * this.beats * this.sr * n) / len;
        while (bpm > this.maxBpm && n > 1) { n--; bpm = (60 * this.beats * this.sr * n) / len; }
        while (bpm < this.minBpm) { n++; bpm = (60 * this.beats * this.sr * n) / len; }
        this.bpm = bpm; t.n = n; t.anchor = 0; this.gm = n; t.recBpm = bpm;
        this.port.postMessage({ t: "tempo", bpm });
      }
      t.tempoRec = false;
      return this.finishRec(t, len);
    }
    // a synced loop is a whole number of measures; a press up to a quarter measure late cuts back, otherwise it runs on to the bar
    const n = t.measures > 0 ? t.measures : Math.max(1, Math.floor(t.recCount / M + 0.75));
    t.n = n; t.stopping = true;
    t.endAt = t.anchor + n;
    if (this.gm >= t.endAt - 1e-9) this.finishRec(t, Math.round(n * M));
  }

  finishRec(t, L) {
    L = Math.max(64, Math.min(L, LP_MAX_SEC * this.sr));
    this.ensure(t, L);
    const W = Math.max(0, t.recCount - this.lat); // indices written so far
    if (W > L) { // fold what was played past the loop end back on its start
      for (let k = L; k < W && k < t.recLen; k++) {
        const j = k % L;
        this.wr(t, j, this.rd(t.cl, k), this.rd(t.cr, k), true);
        this.wr(t, k, 0, 0, false);
      }
    }
    t.cl.length = t.cr.length = ((L - 1) >> LP_SH) + 1;
    // clear what lies beyond the end in the last chunk
    const last = t.cl.length - 1, from = L - (last << LP_SH);
    t.cl[last].fill(0, from); t.cr[last].fill(0, from);
    t.L = L; t.endAt = null; t.recBpm = t.recBpm || this.bpm;
    t.tail = Math.min(this.lat, L); t.wpos = W % L;
    t.fph = 0; t.stopping = false;
    t.undo = { full: true }; t.undoSt = 1;
    t.st = this.recAction === "play" ? "play" : "dub";
    if (t.oneShot) { t.st = "stop"; t.g = 0; t.tail = 0; }
    t.lastW = -1;
  }

  startDub(t) {
    t.st = "dub"; t.undo = { full: false, map: [] }; t.undoSt = 0; t.lastW = -1;
  }

  startPlay(t, restart) {
    t.pend = null; t.st = "play"; t.afterFade = null;
    if (t.free || t.oneShot) { t.fph = 0; t.osStart = this.gm; }
    if (restart) t.fph = 0;
    t.g = 0; t.gTo = 1; t.gStep = 1 / Math.max(1, t.startMode === "fade" ? t.fadeIn * this.sr : this.declick);
  }

  stopBtn(t) {
    if (t.pend && t.pend.a !== "stop") { t.pend = null; if (t.st === "empty" || t.st === "stop") return; }
    if (t.st === "rec") { // stop while recording keeps the loop and stops it
      this.stopRec(t);
      if (t.st === "rec") { t.stopAfterRec = true; return; }
      return this.stopNow(t, true);
    }
    if (t.st === "dub") t.st = "play";
    if (t.st !== "play") return;
    if (t.stopMode === "loop" && !t.free && t.n > 0 && this.quant !== "off") { t.pend = { a: "stop", at: this.nextAt("loopOwn", t) }; return; }
    if (t.stopMode === "loop" && (t.free || t.oneShot)) { t.stopAtEnd = true; return; }
    this.stopNow(t, t.stopMode !== "fade");
  }

  stopNow(t, quick) {
    t.pend = null; t.stopAtEnd = false;
    if (t.st === "dub") t.st = "play";
    t.gTo = 0; t.gStep = 1 / Math.max(1, quick ? this.declick : t.fadeOut * this.sr); t.afterFade = "stop";
  }

  clear(i, undoable) {
    const t = this.tracks[i], keep = {};
    for (const k of ["sync", "reverse", "oneShot", "speed", "dubMode", "fb", "startMode", "stopMode", "fadeIn", "fadeOut", "measures", "bounce", "input"]) keep[k] = t[k];
    const u = this.tracks[i] = Object.assign(this.newTrack(), keep);
    // a cleared loop can come back with UNDO/REDO (the track is left in the "redo" state)
    if (undoable && t.L > 0 && t.st !== "rec") {
      u.undo = { full: true, data: { cl: t.cl, cr: t.cr, L: t.L, n: t.n, anchor: t.anchor, recBpm: t.recBpm, free: t.free, st: "stop", fph: t.fph } };
      u.undoSt = 2;
    }
  }

  /* BOUNCE: the page mixed several tracks into one (see lpBounceMix in looper.js); put the mix on the target
     track and empty the sources. Each source can come back with UNDO/REDO, and UNDO on the target takes the mix away. */
  bounceSet(m) {
    const dst = m.dst | 0, D = this.tracks[dst];
    if (!D || !m.L || !m.L.length) return;
    const src = (m.src || []).filter((i) => this.tracks[i]);
    const wasPlaying = src.concat([dst]).some((i) => { const t = this.tracks[i]; return t.L > 0 && (t.st === "play" || t.st === "dub"); });
    for (const i of src) if (i !== dst) this.clear(i, true);
    const keep = {};
    for (const k of ["sync", "dubMode", "fb", "startMode", "stopMode", "fadeIn", "fadeOut", "measures", "bounce", "input"]) keep[k] = D[k];
    const u = this.tracks[dst] = Object.assign(this.newTrack(), keep);
    const Lt = m.L.length;
    this.ensure(u, Lt);
    for (let c = 0; c < u.cl.length; c++) {
      u.cl[c].set(m.L.subarray(c << LP_SH, Math.min(Lt, (c + 1) << LP_SH)));
      u.cr[c].set(m.R.subarray(c << LP_SH, Math.min(Lt, (c + 1) << LP_SH)));
    }
    Object.assign(u, { L: Lt, n: m.n || 0, anchor: m.n ? m.anchor || 0 : 0, recBpm: this.bpm, free: !m.n, fph: 0 });
    // UNDO on the target gives back what it held before (or empties it), REDO puts the mix back
    u.undo = D.L > 0 && D.st !== "rec" ? { full: true, swap: { cl: D.cl, cr: D.cr, L: D.L, n: D.n, anchor: D.anchor, recBpm: D.recBpm, free: D.free, fph: D.fph } } : { full: true };
    u.undoSt = 1;
    if (wasPlaying && this.running) { u.st = "play"; u.g = 1; u.gTo = 1; } else { u.st = "stop"; u.g = 0; u.gTo = 0; }
  }

  undoBtn(t) {
    if (t.st === "dub") t.st = "play";
    if (t.st === "rec") { this.clear(this.tracks.indexOf(t)); return; }
    const u = t.undo;
    if (!u || !t.undoSt) return;
    if (u.full && u.swap) { // two versions of the loop: swap them
      const cur = { cl: t.cl, cr: t.cr, L: t.L, n: t.n, anchor: t.anchor, recBpm: t.recBpm, free: t.free, fph: t.fph };
      Object.assign(t, u.swap); u.swap = cur; t.undoSt = t.undoSt === 1 ? 2 : 1;
      if (t.st === "empty") t.st = "stop";
      return;
    }
    if (u.full) {
      if (t.undoSt === 1) { // take the whole recording away
        u.data = { cl: t.cl, cr: t.cr, L: t.L, n: t.n, anchor: t.anchor, recBpm: t.recBpm, free: t.free, st: t.st, fph: t.fph };
        t.cl = []; t.cr = []; t.L = 0; t.st = "empty"; t.pend = null; t.undoSt = 2;
      } else {
        const d = u.data;
        Object.assign(t, { cl: d.cl, cr: d.cr, L: d.L, n: d.n, anchor: d.anchor, recBpm: d.recBpm, free: d.free, fph: d.fph });
        t.st = d.st === "dub" ? "play" : d.st; if (!this.running && t.st === "play") t.st = "stop";
        u.data = null; t.undoSt = 1; t.g = t.st === "play" ? 1 : 0; t.gTo = t.g;
      }
      return;
    }
    for (const c in u.map) {
      const p = u.map[c]; if (!p) continue;
      const l = t.cl[c], r = t.cr[c]; t.cl[c] = p[0]; t.cr[c] = p[1]; u.map[c] = [l, r];
    }
    t.undoSt = t.undoSt === 1 ? 2 : 1;
  }

  allBtn(b) {
    const busy = this.tracks.some((t) => t.st === "rec" || t.st === "dub" || t.st === "play");
    if (b === "stop" || (b !== "start" && busy)) {
      for (const t of this.tracks) {
        t.pend = null;
        if (t.st === "rec") { this.stopRec(t); if (t.st === "rec") { const M = this.M(); this.finishRec(t, Math.round(t.n * M)); } }
        if (t.st === "dub" || t.st === "play") { t.st = "stop"; t.g = 0; t.gTo = 0; t.afterFade = null; }
      }
      this.running = false; this.rh.voices.length = 0;
      return;
    }
    if (this.running) { for (const t of this.tracks) if (t.st === "stop" && t.L > 0 && !t.pend) this.recPlay(t); return; }
    this.startClock(0);
    for (const t of this.tracks) if (t.st === "stop" && t.L > 0) this.startPlay(t);
  }

  /* ---------- buffers ---------- */
  ensure(t, len) {
    const need = ((len - 1) >> LP_SH) + 1;
    while (t.cl.length < need) { t.cl.push(new Float32Array(LP_CH)); t.cr.push(new Float32Array(LP_CH)); }
  }
  rd(ch, k) { const c = ch[k >> LP_SH]; return c ? c[k & LP_MASK] : 0; }
  wr(t, k, l, r, add) {
    const c = k >> LP_SH, o = k & LP_MASK;
    if (add) { t.cl[c][o] += l; t.cr[c][o] += r; } else { t.cl[c][o] = l; t.cr[c][o] = r; }
  }
  backup(t, c) {
    const u = t.undo;
    if (!u || u.full || u.map[c]) return;
    u.map[c] = [t.cl[c].slice(), t.cr[c].slice()]; t.undoSt = 1;
  }

  /* where a track plays, in samples from its start (fractional); null when it is silent */
  pos(t) {
    if (t.L <= 0) return null;
    if (t.free || t.oneShot || t.n <= 0) return t.fph;
    const x = ((this.gm - t.anchor) * t.speed) / t.n;
    return (x - Math.floor(x)) * t.L;
  }
  rate(t) { // samples a sample for free and one-shot tracks
    if (t.free || t.n <= 0) return t.speed;
    return (t.speed * t.L * this.bpm) / (60 * this.beats * this.sr * t.n);
  }

  load(m) {
    const t = this.tracks[m.i]; if (!t) return;
    const L = m.L.length; this.clear(m.i);
    const u = this.tracks[m.i];
    this.ensure(u, L);
    for (let c = 0; c < u.cl.length; c++) {
      u.cl[c].set(m.L.subarray(c << LP_SH, Math.min(L, (c + 1) << LP_SH)));
      u.cr[c].set((m.R || m.L).subarray(c << LP_SH, Math.min(L, (c + 1) << LP_SH)));
    }
    Object.assign(u, { L, n: m.n || 0, anchor: m.anchor || 0, recBpm: m.recBpm || this.bpm, free: !!m.free || !m.n, st: "stop", g: 0, gTo: 0 });
    if (m.set) Object.assign(u, m.set);
  }
  send(m) {
    const t = this.tracks[m.i];
    if (!t || !t.L) { this.port.postMessage({ t: "data", id: m.id, i: m.i, empty: true }); return; }
    const L = new Float32Array(t.L), R = new Float32Array(t.L);
    for (let c = 0; c < t.cl.length; c++) {
      const n = Math.min(LP_CH, t.L - (c << LP_SH));
      L.set(t.cl[c].subarray(0, n), c << LP_SH); R.set(t.cr[c].subarray(0, n), c << LP_SH);
    }
    this.port.postMessage({ t: "data", id: m.id, i: m.i, L, R, n: t.n, anchor: t.anchor, recBpm: t.recBpm, free: t.free }, [L.buffer, R.buffer]);
  }

  /* ---------- rhythm ---------- */
  noise() { this.noiseSeed = (this.noiseSeed * 1664525 + 1013904223) >>> 0; return this.noiseSeed / 2147483648 - 1; }
  hit(kind, acc) {
    const kit = LP_KITS[this.rh.kit], sr = this.sr;
    const v = { kind, t: 0, amp: acc ? 1 : 0.8, ph: 0, hp: 0, lp: 0 };
    if (kind === "k") { v.f0 = kit.kick[0]; v.f1 = kit.kick[1]; v.dec = kit.kick[2]; v.amp *= 0.95; }
    else if (kind === "s") { v.f0 = kit.snare[0]; v.dec = kit.snare[1]; v.nz = kit.snare[2]; v.amp *= 0.55; }
    else if (kind === "h") { v.dec = kit.hat; v.amp *= 0.28; }
    else if (kind === "o") { v.dec = kit.open; v.amp *= 0.26; }
    else if (kind === "r") { v.f0 = 1700; v.dec = 0.03; v.amp *= 0.35; }
    else { v.f0 = acc ? 1500 : 1000; v.dec = 0.025; v.amp *= 0.4; }
    v.k = Math.exp(-1 / (v.dec * sr));
    if (kind === "o" || kind === "h") this.rh.voices = this.rh.voices.filter((x) => x.kind !== "o"); // a closed hat chokes the open one
    if (this.rh.voices.length > 24) this.rh.voices.shift();
    this.rh.voices.push(v);
  }
  rhythmSample() {
    let s = 0;
    const sr = this.sr, vs = this.rh.voices;
    for (let i = vs.length - 1; i >= 0; i--) {
      const v = vs[i];
      const e = v.amp * Math.pow(v.k, v.t); v.t++;
      let x = 0;
      if (v.kind === "k") {
        const f = v.f1 + (v.f0 - v.f1) * Math.exp(-v.t / (0.04 * sr));
        v.ph += f / sr; x = Math.sin(2 * Math.PI * v.ph) + (v.t < 0.003 * sr ? 0.5 * this.noise() : 0);
      } else if (v.kind === "s") {
        v.ph += v.f0 / sr; const n = this.noise(); v.hp = 0.6 * (v.hp + n - (v.lp || 0)); v.lp = n;
        x = (1 - v.nz) * Math.sin(2 * Math.PI * v.ph) * Math.exp(-v.t / (0.05 * sr)) + v.nz * v.hp * 1.4;
      } else if (v.kind === "h" || v.kind === "o") {
        const n = this.noise(); const y = n - v.lp; v.lp = n; v.hp = 0.7 * v.hp + 0.3 * y; x = y - v.hp;
      } else { v.ph += v.f0 / sr; x = Math.sin(2 * Math.PI * v.ph); }
      s += x * e;
      if (e < 0.0005) vs.splice(i, 1);
    }
    return s;
  }
  rhythmTick() {
    const steps = this.beats * 4, x = this.gm * steps, step = Math.floor(x + 1e-9);
    if (step === this.rh.step) return;
    this.rh.step = step;
    const counting = this.gm < 0;
    const p = counting || !this.rh.on ? LP_PATTERNS[LP_PATTERNS.length - 1] : LP_PATTERNS[this.rh.pat];
    if (!counting && !this.rh.on) return;
    const s = ((step % steps) + steps) % steps, i = s % 16;
    for (const k of ["k", "s", "h", "o", "c", "r"]) if (p[k] && p[k][i] === "x") this.hit(k, s === 0);
  }

  /* ---------- audio ---------- */
  process(inputs, outputs) {
    const inp = inputs[0] || [], il = inp[0], ir = inp[1] || inp[0];
    const N = (outputs[0] && outputs[0][0] && outputs[0][0].length) || 128;
    const T = this.tracks, play = this.play || (this.play = new Float32Array(10));
    for (let s = 0; s < N; s++) {
      const xl = il ? il[s] : 0, xr = ir ? ir[s] : 0;
      // pending actions at this sample
      if (this.running) {
        for (let i = 0; i < 5; i++) {
          const t = T[i], p = t.pend;
          if (p && this.gm >= p.at - 1e-9) {
            t.pend = null;
            if (p.a === "rec") { this.countClick = false; t.tempoRec = false; this.beginRec(t); t.anchor = p.at; }
            else if (p.a === "play") this.startPlay(t);
            else if (p.a === "stop") this.stopNow(t, true);
          }
          if (t.st === "rec" && t.endAt != null && this.gm >= t.endAt - 1e-9) {
            this.finishRec(t, Math.round(t.n * this.M()));
            if (t.stopAfterRec) { t.stopAfterRec = false; this.stopNow(t, true); }
          }
        }
      }
      // playback
      let busL = 0, busR = 0;
      for (let i = 0; i < 5; i++) {
        const t = T[i];
        play[2 * i] = play[2 * i + 1] = 0;
        if ((t.st !== "play" && t.st !== "dub") || t.L <= 0) continue;
        let p = this.pos(t);
        if (t.oneShot && t.fph >= t.L) { t.st = "stop"; t.g = 0; continue; }
        if (t.reverse) p = t.L - 1 - p;
        const i0 = Math.floor(p), f = p - i0, i1 = i0 + 1 >= t.L ? 0 : i0 + 1;
        let l = this.rd(t.cl, i0) * (1 - f) + this.rd(t.cl, i1) * f;
        let r = this.rd(t.cr, i0) * (1 - f) + this.rd(t.cr, i1) * f;
        // gain ramp for fades and declicks
        if (t.g !== t.gTo) {
          t.g += t.g < t.gTo ? t.gStep : -t.gStep;
          if (Math.abs(t.g - t.gTo) <= t.gStep) {
            t.g = t.gTo;
            if (t.afterFade === "stop") { t.afterFade = null; t.st = "stop"; }
          }
        }
        const mute = t.st === "dub" && t.dubMode === "replace" ? 0 : 1;
        l *= t.g * mute; r *= t.g * mute;
        play[2 * i] = l; play[2 * i + 1] = r; busL += l; busR += r;
      }
      // recording and overdubbing
      for (let i = 0; i < 5; i++) {
        const t = T[i];
        if (t.st !== "rec" && t.st !== "dub" && !(t.st === "play" && t.tail > 0)) continue;
        let inL = t.input ? xl : 0, inR = t.input ? xr : 0;
        if (t.bounce) { inL += busL - play[2 * i]; inR += busR - play[2 * i + 1]; }
        if (t.st === "rec") {
          const k = t.recCount - this.lat;
          t.recCount++;
          if (k >= 0) {
            if (k >= LP_MAX_SEC * this.sr) { this.stopRec(t); if (t.st === "rec") this.finishRec(t, Math.round(t.n * this.M()) || k); continue; }
            if ((k & LP_MASK) === 0 || t.cl.length <= k >> LP_SH) this.ensure(t, k + 1);
            this.wr(t, k, inL, inR, false); if (k + 1 > t.recLen) t.recLen = k + 1;
          }
          continue;
        }
        if (t.tail > 0) { // the end of the first take, still on its way through the input latency
          this.wr(t, t.wpos, inL, inR, true); t.wpos = (t.wpos + 1) % t.L; t.tail--; continue;
        }
        // overdub at the place that was heard when this input was played
        let w = this.pos(t) - this.lat * this.rate(t);
        w = Math.floor(((w % t.L) + t.L) % t.L + 1e-4) % t.L; // the clock is a sum of small steps: don't let rounding slip a sample
        if (t.reverse) w = t.L - 1 - w;
        if (w === t.lastW) continue;
        t.lastW = w;
        this.backup(t, w >> LP_SH);
        const c = w >> LP_SH, o = w & LP_MASK;
        if (t.dubMode === "replace") { t.cl[c][o] = inL; t.cr[c][o] = inR; }
        else { t.cl[c][o] = t.cl[c][o] * t.fb + inL; t.cr[c][o] = t.cr[c][o] * t.fb + inR; }
      }
      // outputs
      for (let i = 0; i < 5; i++) {
        const o = outputs[i];
        if (!o) continue;
        if (o[0]) o[0][s] = play[2 * i]; if (o[1]) o[1][s] = play[2 * i + 1];
        const a = Math.abs(play[2 * i]) + Math.abs(play[2 * i + 1]);
        const t = T[i];
        if (t.st === "rec" || (t.st === "dub")) { const b = Math.abs(xl) + Math.abs(xr); if (b > t.peak) t.peak = b; }
        if (a > t.peak) t.peak = a;
      }
      let rs = 0;
      if (this.running && (this.rh.on || this.gm < 0)) { this.rhythmTick(); rs = this.rhythmSample(); }
      else if (this.rh.voices.length) rs = this.rhythmSample();
      const ro = outputs[5];
      if (ro) { if (ro[0]) ro[0][s] = rs; if (ro[1]) ro[1][s] = rs; }
      // advance the clock and the free running tracks
      if (this.running) {
        this.gm += this.bpm / (60 * this.beats * this.sr);
        for (let i = 0; i < 5; i++) {
          const t = T[i];
          if ((t.st === "play" || t.st === "dub") && t.L > 0 && (t.free || t.oneShot || t.n <= 0)) {
            t.fph += this.rate(t);
            if (t.fph >= t.L) {
              if (t.stopAtEnd) { t.stopAtEnd = false; t.st = "stop"; t.g = 0; t.fph = 0; }
              else if (!t.oneShot) t.fph -= t.L;
            }
          }
        }
        if (!this.anyActive() && !this.rh.on && this.gm >= 0) this.running = false;
      }
    }
    LP_CLOCK = { gm: this.gm, bpm: this.bpm, beats: this.beats, running: this.running, frame: (typeof currentFrame === "number" ? currentFrame : 0) + N };
    if (++this.stN * N >= this.stEvery) { this.stN = 0; this.status(); }
    return true;
  }

  status() {
    const M = this.M();
    const tracks = this.tracks.map((t) => {
      let pos = 0;
      if (t.st === "rec") pos = t.free || t.tempoRec ? (t.recCount / M) % 1 : ((this.gm - t.anchor) % 1 + 1) % 1;
      else if (t.L > 0) { const p = this.pos(t); pos = p == null ? 0 : p / t.L; if (t.reverse) pos = 1 - pos; }
      const o = {
        st: t.st, pos, L: t.L, n: t.n, free: t.free, wait: t.pend ? t.pend.a : t.endAt != null ? "end" : t.stopAtEnd ? "stop" : "",
        undo: t.undoSt === 1, redo: t.undoSt === 2, peak: Math.min(1, t.peak), rec: t.st === "rec" ? t.recCount / this.sr : 0,
        tempoRec: !!t.tempoRec,
      };
      t.peak = 0;
      return o;
    });
    this.port.postMessage({ t: "st", gm: this.gm, bpm: this.bpm, beats: this.beats, running: this.running, rhythm: this.rh.on, step: this.rh.step, tracks });
  }
}
registerProcessor("looper", LooperProcessor);

/* Effects that need the looper's beat: slicer, roll (beat repeat), tempo-synced filter sweep, and a few that are simplest
   per sample: isolator, ring modulator, radio. Mode chosen when made; parameters come in messages. */
const LFX_SLICES = ["x.x.x.x.x.x.x.x.", "xx.xxx.xxx.xx.x.", "x..x..x..x..x.x.", "xxx.xxx.xxx.xxx.", "x.xxx.xx.x.xx.xx", "xx..xx..xx..xx..", "x...x...x...x...", "x.x.xx.xx.x.xxx."];
class LoopFxProcessor extends AudioWorkletProcessor {
  constructor(o) {
    super();
    this.mode = (o && o.processorOptions && o.processorOptions.mode) || "slicer";
    this.p = {}; this.alive = true; this.sr = sampleRate;
    this.env = 0; this.t = 0;
    this.f = Array.from({ length: 16 }, () => ({ ic1: 0, ic2: 0 }));
    if (this.mode === "roll") { this.rl = new Float32Array(this.sr * 4); this.rr = new Float32Array(this.sr * 4); this.w = 0; this.rStart = -1; }
    // a stereo history buffer for the effects that read the past: seconds kept per mode
    const keep = { vibrato: 0.1, freeze: 2, revdelay: 6, moddelay: 4.2, granular: 3, warp: 4, twist: 4, scatter: 9, beatshift: 9, vinyl: 0.1, pbend: 0.2 }[this.mode];
    if (keep) { this.BL = new Float32Array(Math.ceil(this.sr * keep)); this.BR = new Float32Array(this.BL.length); this.w = 0; }
    if (this.mode === "freeze") { this.FL = new Float32Array(this.sr * 2); this.FR = new Float32Array(this.sr * 2); this.fl = 0; this.fp = 0; }
    if (this.mode === "granular") this.grains = [];
    this.ph = 0; this.e = 0; this.g = 1; this.held = 0; this.cur = 0; this.rate = 1; this.oscPh = [0, 0, 0, 0]; this.lfoPh = 0; this.dprev = 0;
    if (this.mode === "vocoder") { this.va = Array.from({ length: 14 }, () => ({ ic1: 0, ic2: 0, e: 0 })); this.vs = Array.from({ length: 14 }, () => ({ ic1: 0, ic2: 0 })); }
    this.seed = 12345; this.lp = [0, 0];
    this.port.onmessage = (e) => {
      const m = e.data || {};
      if (m.p) Object.assign(this.p, m.p);
      if (m.trigger) this.trig = true;
      if (m.bye) this.alive = false;
    };
  }
  beatNow() {
    const c = LP_CLOCK, f = typeof currentFrame === "number" ? currentFrame : this.t;
    if (!c || !c.running) return { b: (f * (c ? c.bpm : 120)) / 60 / this.sr, db: (c ? c.bpm : 120) / 60 / this.sr };
    return { b: c.gm * c.beats + ((f - c.frame) * c.bpm) / 60 / this.sr, db: c.bpm / 60 / this.sr };
  }
  static svf(st, x, g, k) {
    const a1 = 1 / (1 + g * (g + k)), a2 = g * a1, a3 = g * a2;
    const v3 = x - st.ic2, v1 = a1 * st.ic1 + a2 * v3, v2 = st.ic2 + a2 * st.ic1 + a3 * v3;
    st.ic1 = 2 * v1 - st.ic1; st.ic2 = 2 * v2 - st.ic2;
    st.lp = v2; st.bp = v1; st.hp = x - k * v1 - v2;
    return st;
  }

  /* history buffer helpers */
  put(l, r) { this.BL[this.w] = l; this.BR[this.w] = r; this.w = (this.w + 1) % this.BL.length; }
  ago(buf, d) { // d samples before the newest (fractional)
    const n = buf.length, x = this.w - 1 - d, i0 = Math.floor(x), f = x - i0;
    const a = buf[((i0 % n) + n) % n], c = buf[(((i0 + 1) % n) + n) % n];
    return a + (c - a) * f;
  }
  rnd() { this.seed = (this.seed * 1664525 + 1013904223) >>> 0; return this.seed / 4294967296; }

  /* the rest of the effects, one sample at a time; returns [left, right] */
  more(xl, xr, b, db, p, g) {
    const sr = this.sr, m = p.mix ?? 1, S = LoopFxProcessor.svf, F = this.f, out = this._o || (this._o = [0, 0]);
    const wet = (l, r) => { out[0] = xl * (1 - m) + l * m; out[1] = xr * (1 - m) + r * m; return out; };
    const spb = 1 / db; // samples a beat
    switch (this.mode) {
      case "vibrato": {
        this.put(xl, xr);
        this.lfoPh = (this.lfoPh + (p.rate ?? 5) / sr) % 1;
        const d = (0.002 + (p.depth ?? 0.5) * 0.004 * (1 + Math.sin(2 * Math.PI * this.lfoPh))) * sr;
        return wet(this.ago(this.BL, d), this.ago(this.BR, d));
      }
      case "freeze": {
        this.put(xl, xr);
        if (this.trig) { // keep the last moment and hold it
          this.trig = false;
          const n = Math.max(256, Math.min(this.FL.length, Math.round((p.len ?? 0.25) * sr)));
          for (let k = 0; k < n; k++) { this.FL[k] = this.ago(this.BL, n - 1 - k); this.FR[k] = this.ago(this.BR, n - 1 - k); }
          this.fl = n; this.fp = 0; this.fe = 0;
        }
        if (!this.fl) return wet(xl, xr);
        // two read heads half a length apart, each under a raised-cosine window: they add up to a steady sound
        const n = this.fl, a = this.fp, c = (this.fp + n / 2) % n;
        const wa = Math.sin((Math.PI * a) / n) ** 2, wc = Math.sin((Math.PI * c) / n) ** 2;
        this.fp = (this.fp + 1) % n;
        this.fe += (1 - this.fe) * (1 - Math.exp(-1 / ((p.attack ?? 0.05) * sr + 1)));
        const lv = this.fe * (p.level ?? 1);
        const l = (this.FL[a | 0] * wa + this.FL[c | 0] * wc) * lv, r = (this.FR[a | 0] * wa + this.FR[c | 0] * wc) * lv;
        out[0] = xl * (1 - m) + l * m + xl * m * (p.through ?? 0); out[1] = xr * (1 - m) + r * m + xr * m * (p.through ?? 0); return out;
      }
      case "revdelay": { // each slice of time is played back to front
        const n = Math.max(64, Math.min(this.BL.length / 2 - 2, Math.round((p.time ?? 1) * spb)));
        this.ph = (this.ph + 1) % n;
        const q = this.ph, win = Math.min(1, q / 256, (n - q) / 256);
        const l = this.ago(this.BL, 2 * q) * win, r = this.ago(this.BR, 2 * q) * win;
        const fb = p.feedback ?? 0.3;
        this.put(xl + l * fb, xr + r * fb);
        return wet(l, r);
      }
      case "moddelay": {
        const n = Math.min(this.BL.length - sr * 0.02, (p.time ?? 0.5) * spb);
        this.lfoPh = (this.lfoPh + (p.rate ?? 0.6) / sr) % 1;
        const md = (p.depth ?? 0.4) * 0.006 * sr, s1 = Math.sin(2 * Math.PI * this.lfoPh), s2 = Math.cos(2 * Math.PI * this.lfoPh);
        let l = this.ago(this.BL, n + md * (1 + s1)), r = this.ago(this.BR, n + md * (1 + s2));
        const gg = g(p.tone ?? 4000); l = S(F[0], l, gg, 1.2).lp; r = S(F[1], r, gg, 1.2).lp;
        const fb = p.feedback ?? 0.45;
        this.put(xl + l * fb, xr + r * fb);
        return wet(l, r);
      }
      case "granular": {
        this.put(xl + (this.gl || 0) * (p.feedback ?? 0.2), xr + (this.gr || 0) * (p.feedback ?? 0.2));
        const size = Math.round((p.size ?? 0.08) * sr), dens = p.density ?? 20;
        if (this.rnd() < dens / sr && this.grains.length < 24) {
          const pitch = Math.pow(2, ((p.pitch ?? 0) + (this.rnd() < (p.octaves ?? 0) ? 12 : 0)) / 12);
          this.grains.push({ k: 0, n: size, d: size * Math.max(1, pitch) + this.rnd() * (p.spray ?? 0.5) * sr, r: pitch, pan: this.rnd() * 2 - 1 });
        }
        let l = 0, r = 0;
        for (let k = this.grains.length - 1; k >= 0; k--) {
          const gr = this.grains[k], w = Math.sin((Math.PI * gr.k) / gr.n) ** 2, d = gr.d - gr.k * gr.r + gr.k;
          const v = (this.ago(this.BL, d) + this.ago(this.BR, d)) * 0.5 * w;
          l += v * (1 - Math.max(0, gr.pan) * 0.7); r += v * (1 + Math.min(0, gr.pan) * 0.7);
          if (++gr.k >= gr.n) this.grains.splice(k, 1);
        }
        const norm = 1 / Math.max(1, Math.sqrt(dens * (p.size ?? 0.08)));
        this.gl = l * norm; this.gr = r * norm;
        return wet(this.gl, this.gr);
      }
      case "warp": case "twist": {
        // warp: the sound slows to a stop like a tape machine; twist: a short loop spins up in pitch
        this.put(xl, xr);
        if (this.trig) { this.trig = false; this.rp = 0; this.age = 0; this.loopN = Math.max(256, Math.round((p.len ?? 0.5) * spb)); }
        if (this.rp == null) return wet(xl, xr);
        const T = Math.max(1, (p.time ?? 2) * spb);
        this.age++;
        const k = Math.min(1, this.age / T);
        let l, r;
        if (this.mode === "warp") {
          const rate = Math.max(0, 1 - k) ** (p.curve ?? 1.5);
          this.rp += 1 - rate; // how far behind real time the tape has fallen
          if (this.rp > this.BL.length - 2) this.rp = this.BL.length - 2;
          l = this.ago(this.BL, this.rp) * (rate > 0.01 ? 1 : rate * 100); r = this.ago(this.BR, this.rp) * (rate > 0.01 ? 1 : rate * 100);
        } else {
          const rate = Math.pow(2, (k * (p.rise ?? 24)) / 12), n = this.loopN;
          this.rp = (this.rp + rate) % n;
          const d = this.age - 1 + n - this.rp; // read inside the loop caught at the start
          l = this.ago(this.BL, Math.min(this.BL.length - 2, d % (this.BL.length - 2))); r = this.ago(this.BR, Math.min(this.BR.length - 2, d % (this.BR.length - 2)));
          const gg = g(400 * Math.pow(40, k)); l = S(F[0], l, gg, 1.4).lp; r = S(F[1], r, gg, 1.4).lp;
        }
        return wet(l, r);
      }
      case "scatter": { // steps of the last measure played back in another order
        this.put(xl, xr);
        const step = p.step ?? 0.25, sx = b / step, si = Math.floor(sx), k = ((si % 16) + 16) % 16;
        const pats = [[0, 1, 2, 3, 0, 1, 2, 3, 8, 9, 10, 11, 8, 9, 14, 15], [0, 0, 2, 2, 4, 4, 6, 6, 8, 8, 10, 10, 12, 12, 14, 14], [0, 1, 0, 1, 4, 5, 4, 5, 8, 9, 8, 9, 12, 12, 12, 12], [3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12]];
        if (si !== this.lastStep) { this.lastStep = si; this.skip = this.rnd() > (p.depth ?? 0.8); }
        const src = pats[(p.type | 0) % pats.length][k], back = (((k - src) % 16) + 16) % 16;
        if (this.skip || !back) return wet(xl, xr);
        const d = Math.min(this.BL.length - 2, back * step * spb), f = sx - si, win = Math.min(1, f * 40, (1 - f) * 40);
        return wet(this.ago(this.BL, d) * win + xl * (1 - win), this.ago(this.BR, d) * win + xr * (1 - win));
      }
      case "beatshift": {
        this.put(xl, xr);
        const d = Math.min(this.BL.length - 2, (p.shift ?? 0.5) * spb);
        return wet(this.ago(this.BL, d), this.ago(this.BR, d));
      }
      case "vinyl": {
        this.put(xl, xr);
        this.lfoPh = (this.lfoPh + 0.55 / sr) % 1;
        const d = (0.003 + (p.wow ?? 0.4) * 0.0025 * Math.sin(2 * Math.PI * this.lfoPh)) * sr;
        const gg = g(p.tone ?? 5000);
        let l = S(F[0], this.ago(this.BL, d), gg, 0.9).lp, r = S(F[1], this.ago(this.BR, d), gg, 0.9).lp;
        const nz = p.noise ?? 0.4, cr = this.rnd() < nz * 0.0015 ? (this.rnd() - 0.5) * 0.6 * nz : 0, hiss = (this.rnd() - 0.5) * 0.006 * nz;
        const c2 = S(F[2], cr, g(3000), 2).bp;
        l += c2 + hiss; r += c2 + hiss;
        return wet(l, r);
      }
      case "slowgear": { // every new note swells in, like a violin bow
        const x = Math.max(Math.abs(xl), Math.abs(xr));
        this.e = Math.max(x, this.e * Math.exp(-1 / (0.03 * sr)));
        const th = Math.pow(10, (p.sens ?? -30) / 20);
        if (this.e > th && !this.held) { this.held = 1; this.g = 0; }
        if (this.e < th * 0.3) this.held = 0;
        this.g = Math.min(1, this.g + 1 / (Math.max(0.02, p.rise ?? 0.5) * sr));
        const gg = this.held ? this.g : Math.min(this.g, 1);
        return wet(xl * gg * gg, xr * gg * gg);
      }
      case "pump": { // sidechain-style ducking on every beat
        const rate = p.rate ?? 1, ph = (((b / rate) % 1) + 1) % 1;
        const gg = 1 - (p.depth ?? 0.7) * Math.exp(-ph * (p.release ?? 6));
        return wet(xl * gg, xr * gg);
      }
      case "touchwah": {
        const x = (Math.abs(xl) + Math.abs(xr)) * 0.5;
        const c = x > this.e ? 0.002 : 0.08; this.e += (x - this.e) * (1 - Math.exp(-1 / (c * sr)));
        const lo = p.low ?? 300, hi = p.high ?? 3000, k = Math.min(1, this.e * (p.sens ?? 8));
        const fc = (p.down ? hi * Math.pow(lo / hi, k) : lo * Math.pow(hi / lo, k)), gg = g(fc), q = 1 / (p.q ?? 5);
        return wet(S(F[0], xl, gg, q).bp * 2, S(F[1], xr, gg, q).bp * 2);
      }
      case "stepfilter": {
        const step = p.step ?? 0.25, si = Math.floor(b / step);
        if (si !== this.lastStep) { this.lastStep = si; let h = (si * 2654435761) >>> 0; h ^= h >>> 15; this.tgt = (h % 1000) / 1000; }
        this.cur += ((this.tgt ?? 0.5) - this.cur) * (1 - Math.exp(-1 / ((p.smooth ?? 0.004) * sr + 1)));
        const lo = p.low ?? 200, hi = p.high ?? 6000, gg = g(lo * Math.pow(hi / lo, this.cur)), k = 1 / (p.q ?? 4);
        return wet(S(F[0], xl, gg, k).lp, S(F[1], xr, gg, k).lp);
      }
      case "mpan": {
        const a = ((p.pos ?? 0) + 1) * Math.PI / 4, cl = Math.cos(a) * Math.SQRT2, cr = Math.sin(a) * Math.SQRT2, mono = (xl + xr) * 0.5;
        return wet(mono * cl, mono * cr);
      }
      case "vocoder": case "oscbot": {
        // a synth voice played by the voice: oscbot follows the loudness, vocoder follows the whole shape of the sound
        const note = p.note ?? 48, chords = [[0], [0, 12], [0, 7], [0, 4, 7], [0, 3, 7], [0, 7, 12, 19]];
        const ch = chords[(p.chord | 0) % chords.length];
        let car = 0;
        for (let k = 0; k < ch.length; k++) {
          const f = 440 * Math.pow(2, (note + ch[k] - 69) / 12);
          this.oscPh[k] = (this.oscPh[k] + f / sr) % 1;
          car += (p.wave === "square" ? (this.oscPh[k] < 0.5 ? 1 : -1) : 2 * this.oscPh[k] - 1) / ch.length;
        }
        const x = (xl + xr) * 0.5;
        if (this.mode === "oscbot") {
          const a = Math.abs(x), c = a > this.e ? 0.003 : 0.06; this.e += (a - this.e) * (1 - Math.exp(-1 / (c * sr)));
          const gg = g((p.tone ?? 2500) * (0.3 + Math.min(1, this.e * 6))), v = S(F[0], car, gg, 0.8).lp * Math.min(1.5, this.e * 4);
          return wet(v, v);
        }
        let v = 0;
        for (let k = 0; k < 14; k++) {
          const fc = 120 * Math.pow(70, k / 13), gg = g(fc), q = 1 / 6;
          const an = S(this.va[k], x, gg, q).bp * q, ab = Math.abs(an), st = this.va[k]; // bp * k: unity gain at the band's centre
          st.e += (ab - st.e) * (1 - Math.exp(-1 / ((ab > st.e ? 0.002 : 0.03) * sr)));
          v += S(this.vs[k], car, gg, q).bp * q * st.e;
        }
        v = Math.tanh(v * 6 * (p.level ?? 1)) + S(F[0], x, g(6000), 0.7).hp * (p.sib ?? 0.3);
        return wet(v, v);
      }
      case "pbend": { // a pitch shifter that glides to the bend while the switch is held
        this.put(xl, xr);
        if (this.trig) { this.trig = false; this.cur = 0; }
        const tgt = p.bend ?? -12, spd = Math.abs(tgt) / Math.max(1, (p.time ?? 1) * spb);
        this.cur += Math.max(-spd, Math.min(spd, tgt - this.cur));
        const r = Math.pow(2, this.cur / 12), W = Math.round(0.06 * sr);
        this.dprev = (((this.dprev + 1 - r) % W) + W) % W;
        const d1 = this.dprev, d2 = (d1 + W / 2) % W, w1 = Math.sin((Math.PI * d1) / W) ** 2, w2 = 1 - w1;
        return wet(this.ago(this.BL, d1) * w1 + this.ago(this.BL, d2) * w2, this.ago(this.BR, d1) * w1 + this.ago(this.BR, d2) * w2);
      }
    }
    out[0] = xl; out[1] = xr; return out;
  }
  process(inputs, outputs) {
    const inp = inputs[0] || [], out = outputs[0], il = inp[0], ir = inp[1] || inp[0];
    if (!out || !out[0]) return this.alive;
    const ol = out[0], or = out[1] || out[0], N = ol.length, p = this.p, sr = this.sr;
    if (!il) { ol.fill(0); or.fill(0); this.t += N; return this.alive; }
    const { b: b0, db } = this.beatNow();
    const g = (fc) => Math.tan((Math.PI * Math.min(fc, sr * 0.45)) / sr);
    const db2 = (x) => (x <= -40 ? 0 : Math.pow(10, x / 20));
    for (let i = 0; i < N; i++) {
      const b = b0 + i * db; let xl = il[i], xr = ir[i], yl = xl, yr = xr;
      if (this.mode === "slicer") {
        const step = p.step || 0.25, pat = LFX_SLICES[(p.pattern | 0) % LFX_SLICES.length];
        const sx = b / step, si = Math.floor(sx), on = pat[((si % 16) + 16) % 16] === "x" && sx - si < (p.duty ?? 0.6);
        const target = on ? 1 : 0, c = on ? 0.004 : 0.003 + (p.soft ?? 0.3) * 0.02;
        this.env += (target - this.env) * (1 - Math.exp(-1 / (c * sr)));
        const gg = 1 - (p.depth ?? 1) + (p.depth ?? 1) * this.env;
        yl = xl * gg; yr = xr * gg;
      } else if (this.mode === "roll") {
        const L = this.rl.length;
        this.rl[this.w] = xl; this.rr[this.w] = xr;
        if (this.trig) {
          this.trig = false;
          const len = p.len || 0.5, off = (((b / len) % 1) + 1) % 1;
          this.lenS = Math.max(64, Math.min(L - 1, Math.round((len / db))));
          this.rStart = this.w - Math.round(off * this.lenS);
        }
        if (this.rStart !== -1) {
          const d = ((this.w - this.rStart) % this.lenS + this.lenS) % this.lenS, k = ((this.rStart + d) % L + L) % L;
          const m = p.mix ?? 1; yl = xl * (1 - m) + this.rl[k] * m; yr = xr * (1 - m) + this.rr[k] * m;
        }
        this.w = (this.w + 1) % L;
      } else if (this.mode === "sweep") {
        const rate = p.rate || 4, ph = (((b / rate) % 1) + 1) % 1, tri = ph < 0.5 ? ph * 2 : 2 - ph * 2;
        const lo = p.min || 200, hi = p.max || 6000, fc = lo * Math.pow(hi / lo, tri), gg = g(fc), k = 1 / (p.q || 2);
        const a = LoopFxProcessor.svf(this.f[0], xl, gg, k), c = LoopFxProcessor.svf(this.f[1], xr, gg, k);
        const ty = p.type || "lowpass";
        yl = ty === "highpass" ? a.hp : ty === "bandpass" ? a.bp : a.lp; yr = ty === "highpass" ? c.hp : ty === "bandpass" ? c.bp : c.lp;
      } else if (this.mode === "isolator") {
        const gl = g(250), gh = g(2500), k = Math.SQRT2;
        // three Linkwitz-Riley bands (two Butterworths in a row), which add back up to the whole sound
        const S = LoopFxProcessor.svf, F = this.f;
        const sides = [[xl, 0], [xr, 8]].map(([x, o]) => {
          const lo = S(F[o + 1], S(F[o], x, gl, k).lp, gl, k).lp, rest = S(F[o + 3], S(F[o + 2], x, gl, k).hp, gl, k).hp;
          const mid = S(F[o + 5], S(F[o + 4], rest, gh, k).lp, gh, k).lp, hi = S(F[o + 7], S(F[o + 6], rest, gh, k).hp, gh, k).hp;
          return lo * db2(p.low ?? 0) + mid * db2(p.mid ?? 0) + hi * db2(p.high ?? 0);
        });
        yl = sides[0]; yr = sides[1];
      } else if (this.mode === "ring") {
        const m = Math.sin((2 * Math.PI * (p.freq || 70) * this.t) / sr), mix = p.mix ?? 1;
        yl = xl * (1 - mix) + xl * m * mix; yr = xr * (1 - mix) + xr * m * mix;
      } else if (this.mode === "radio") {
        const gg = g(p.tone || 1500), k = 1 / 1.6, dr = Math.pow(10, (p.drive ?? 12) / 20);
        this.seed = (this.seed * 1664525 + 1013904223) >>> 0;
        const n = ((this.seed / 4294967296) - 0.5) * (p.noise ?? 0.02) * (Math.random() < 0.002 ? 8 : 1);
        const a = LoopFxProcessor.svf(this.f[0], (xl + xr) * 0.5, gg, k).bp;
        yl = yr = Math.tanh(a * dr) / Math.tanh(dr) * 0.9 + n;
      } else if (this.mode !== "slicer") {
        const r = this.more(xl, xr, b, db, p, g);
        yl = r[0]; yr = r[1];
      }
      ol[i] = yl; or[i] = yr; this.t++;
    }
    return this.alive;
  }
}
registerProcessor("loopfx", LoopFxProcessor);

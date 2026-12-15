/* Musi-Co Voice Live core: decides what a beatbox hit is and which note you sing.
   Loaded twice: in the page (voicelive.js draws and records) and in the audio thread (worklets.js listens, decides and
   plays the drum sounds itself, so nothing waits for the page). No page objects here; tests run it in Node. */
"use strict";
(function (root) {
  const DEF_TRIGS = [
    { id: "kick", name: "Kick" }, { id: "snare", name: "Snare" }, { id: "hat", name: "Hat" }, { id: "ohat", name: "Open hat" },
  ];
  const VL = {
    DEF_TRIGS,
    MAX_TRIGS: 8,
    /* sounds you can add, with how to make them and which drum sound they look for in the rack */
    KINDS: {
      kick: { name: "Kick", hint: "“b”, “bm”, “dum”", color: "#FF5A3C", find: [/kick/i, /\bbd\b|doum|808/i] },
      snare: { name: "Snare", hint: "“pf”, “k”, “psh”", color: "#2FD3B5", find: [/snare|\bsd\b/i, /clap|tek|rim/i] },
      hat: { name: "Hat", hint: "“ts”, “t”", color: "#E8B04B", find: [/^(?!.*open).*(hat|\bhh\b)/i, /sak|shaker/i] },
      ohat: { name: "Open hat", hint: "“tssss”", color: "#C98BFF", find: [/open/i, /ohh|\boh\b|crash|ride/i] },
      bass: { name: "Bass", hint: "“dmmm”, lip bass, throat bass", color: "#5B8CFF", find: [/\bbass\b|\bsub\b|808/i] },
      clap: { name: "Clap", hint: "“kch”, “pts”", color: "#F27BB0", find: [/clap/i, /snare/i] },
      rim: { name: "Rim", hint: "“tk”, a tongue click", color: "#9BD04A", find: [/rim|stick/i, /click|wood/i] },
      tom: { name: "Tom", hint: "“dun”, “bom”", color: "#FF8A3D", find: [/tom/i, /conga|bongo|darbuka|derbouka/i] },
      crash: { name: "Crash", hint: "“kssshh”", color: "#4FC3F7", find: [/crash|cymbal/i, /ride|splash/i] },
      custom: { name: "My sound", hint: "any sound you like", color: "#A0A4AE", find: [] },
    },
    COLORS: ["#FF5A3C", "#2FD3B5", "#E8B04B", "#C98BFF", "#5B8CFF", "#F27BB0", "#9BD04A", "#4FC3F7"],
    NAMES: ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"],
    SCALES: { chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10], hijaz: [0, 1, 4, 5, 7, 8, 10],
      mpent: [0, 3, 5, 7, 10], Mpent: [0, 2, 4, 7, 9], blues: [0, 3, 5, 6, 7, 10], dorian: [0, 2, 3, 5, 7, 9, 10] },
    SCALE_LABEL: { chromatic: "Every note", major: "Major", minor: "Minor", hijaz: "Hijaz", mpent: "Minor pentatonic", Mpent: "Major pentatonic", blues: "Blues", dorian: "Dorian", custom: "My notes" },
    KEY_PROFILE: { major: [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88], minor: [6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17] },
    /* how long after the start of a hit it is measured: shorter is sooner, longer tells similar sounds apart better */
    RESP: { fast: 6, bal: 12, precise: 20 },

    midi: (f) => 69 + 12 * Math.log2(f / 440),
    name: (p) => VL.NAMES[((Math.round(p) % 12) + 12) % 12] + (Math.floor(Math.round(p) / 12) - 1),
    kind: (t) => VL.KINDS[t?.kind || t?.id] || VL.KINDS.custom,

    /* ================================================================ beatbox: what kind of hit
       A take holds the measures of a hit taken at each response time (f6, f12, f20). Old takes (before 0.7.2) hold f and ff. */
    takeF(x, ms) {
      if (!x) return null;
      if (x["f" + ms]) return x["f" + ms];
      if (ms === 12) return x.f || null;
      if (ms === 6) return x.ff || null;
      return null;
    },
    /* the measures compared. ver 3: energy over 13 bands, the shape of the sound (MFCC), brightness, noisiness, how it
       starts and fades, how tonal it is. ver 2 (old takes): bands and four simple measures. Groups for weighting. */
    vec(f, ver = 3) {
      const b = f.bands || [f.low, f.lmid, f.mid, f.high];
      const base = [...b.map((x) => Math.log10(x + 1e-3)), Math.log2(Math.max(50, f.cen)) / 2, (f.zcr || 0) * 4, (f.flat || 0) * 3, (f.rise || 0)];
      if (ver < 3 || !f.mfcc) return base;
      const e = f.env || [1 / 3, 1 / 3, 1 / 3];
      return [...base, ...f.mfcc.map((c) => c / 10), Math.log2(Math.max(50, f.roll || 50)) / 2, f.peaky || 0, f.period || 0,
        e[0] * 2, e[1] * 2, e[2] * 2, f.lowDecay || 0];
    },
    groups(ver, nb = 13) { // which measure belongs to which group: 0 bands, 1 simple, 2 shape (MFCC), 3 tone and time
      const g = [...Array(nb).fill(0), 1, 1, 1, 3];
      if (ver >= 3) g.push(...Array(12).fill(2), 1, 3, 3, 3, 3, 3, 3);
      return g;
    },
    /* tried on your own takes; the one that tells your sounds apart best is used */
    WEIGHTS: [[1, 1, 1, 1], [1, 1, 0.35, 1], [0.5, 1, 1, 1.4], [1, 0.6, 0.7, 2.2], [0.35, 1, 1.6, 1]],

    /* without training: rough templates of each sound, as energy per band */
    TEMPLATES: {
      kick: [0.18, 0.32, 0.22, 0.11, 0.06, 0.04, 0.025, 0.015, 0.01, 0.005, 0.003, 0.002, 0],
      bass: [0.22, 0.36, 0.2, 0.09, 0.05, 0.035, 0.02, 0.012, 0.008, 0.004, 0.002, 0.001, 0],
      snare: [0.01, 0.03, 0.06, 0.09, 0.12, 0.13, 0.13, 0.12, 0.11, 0.09, 0.06, 0.04, 0.01],
      hat: [0, 0, 0.003, 0.005, 0.008, 0.012, 0.02, 0.04, 0.08, 0.17, 0.3, 0.27, 0.09],
      ohat: [0, 0, 0.003, 0.005, 0.008, 0.012, 0.02, 0.04, 0.08, 0.17, 0.3, 0.27, 0.09],
    },
    /* a guess with no training: kick, snare or hat by the spread of energy; a low sound that rings on with a clear
       pitch (a hummed bass) is "tonal", not a kick */
    rule(f) {
      let cls;
      if (f.bands) {
        const T = VL.TEMPLATES, x = f.bands;
        const fit = (t) => { let xt = 0, tt = 0, xx = 0; for (let i = 0; i < x.length; i++) { xt += x[i] * t[i]; tt += t[i] * t[i]; xx += x[i] * x[i]; } return xx - (xt * xt) / tt; };
        cls = ["kick", "snare", "hat"].map((c) => [c, fit(T[c])]).sort((a, b) => a[1] - b[1])[0][0];
      } else if (f.low + f.lmid > 0.5 && f.cen < 2500) cls = "kick";
      else if (f.high > 0.6 || f.cen > 9000) cls = "hat";
      else cls = "snare";
      return { cls, tonal: cls === "kick" && VL.tonal(f) };
    },
    /* a voiced, steady sound (humming, singing, a hummed bass) rather than a hit: it doesn't fade within the window,
       it has a clear pitch or a peaky low end, and little noise */
    tonal(f) {
      if (f.period == null) return false;
      const e = f.env || [0.5, 0.3, 0.2];
      const sustained = e[2] >= 0.24 && (f.lowDecay ?? 0) > -0.35, rise = f.rise ?? 0.5;
      if (!sustained || (f.flat || 0) >= 0.35) return false;
      // a kick peaks in its first moments (a plosive); a hum swells. A swelling sound needs less proof of pitch.
      if (rise > 0.35) return f.period > 0.5 || f.peaky > 0.45;
      return rise > 0.2 && (f.period > 0.72 || f.peaky > 0.62);
    },
    /* the spread of each measure within your own sounds, so measures that tell your sounds apart count most */
    scales(vecs, have) {
      const D = vecs[have[0]][0].length, sd = Array(D).fill(0); let n = 0;
      for (const c of have) {
        const xs = vecs[c], m = Array(D).fill(0);
        for (const x of xs) for (let i = 0; i < D; i++) m[i] += x[i] / xs.length;
        for (const x of xs) for (let i = 0; i < D; i++) sd[i] += (x[i] - m[i]) ** 2;
        n += xs.length - 1;
      }
      return sd.map((v) => Math.max(0.08, Math.sqrt(v / Math.max(1, n))));
    },
    dist(a, b, sd, w) {
      let s = 0, ws = 0;
      for (let i = 0; i < a.length; i++) { const wi = w ? w[i] : 1; s += wi * ((a[i] - b[i]) / sd[i]) ** 2; ws += wi; }
      return Math.sqrt(s / ws);
    },
    /* the 3 closest takes of each sound vote */
    knn(v, M, skip = null) {
      const score = M.have.map((c) => {
        const ds = [];
        for (const x of M.vecs[c]) if (x !== skip) ds.push(VL.dist(v, x, M.sd, M.w));
        ds.sort((a, b) => a - b); const k = Math.min(3, ds.length);
        return [c, k ? ds.slice(0, k).reduce((a, b) => a + b, 0) / k : Infinity];
      }).sort((a, b) => a[1] - b[1]);
      const [b1, b2] = score;
      return { cls: b1[0], d: b1[1], conf: b2 ? b2[1] / (b1[1] + b2[1] + 1e-9) : 1 };
    },
    selfTestVecs(M) {
      const have = M.have.filter((c) => M.vecs[c].length >= 3);
      if (have.length < 2) return null;
      const conf = {}; let ok = 0, n = 0; const ds = [];
      for (const c of have) for (const x of M.vecs[c]) {
        const r = VL.knn(x, M, x); n++; ds.push(r.d);
        if (r.cls === c) ok++; else { const k = [c, r.cls].sort().join("+"); conf[k] = (conf[k] || 0) + 1; }
      }
      const worst = Object.entries(conf).sort((a, b) => b[1] - a[1])[0];
      ds.sort((a, b) => a - b);
      return { acc: ok / n, n, worst: worst && worst[1] >= Math.max(2, n * 0.08) ? worst[0].split("+") : null, d90: ds[Math.floor(ds.length * 0.9)] };
    },
    /* everything the listener needs from your training, worked out once.
       train: { id: [take, …] }, ids: the trigger ids in order, ms: the response time. */
    buildModel(train, ids, ms = 12) {
      const feats = {};
      for (const id of ids) feats[id] = (train?.[id] || []).map((x) => VL.takeF(x, ms)).filter(Boolean);
      const have = ids.filter((c) => feats[c].length >= 2);
      // the newest measures only when every take has them, so all takes are compared alike
      const ver = have.length && have.every((c) => feats[c].every((f) => f.mfcc)) ? 3 : 2;
      const vecs = {}; for (const id of ids) vecs[id] = feats[id].map((f) => VL.vec(f, ver));
      const peaks = ids.flatMap((c) => feats[c].map((f) => f.peak)).sort((a, b) => a - b);
      const M = { ids: ids.slice(), have, ver, ms, vecs, sd: null, w: null, rej: null, test: null, T: VL.templatesOf(feats, ids), tonalIds: [],
        minPeak: peaks.length >= 6 ? 0.3 * peaks[Math.floor(peaks.length * 0.2)] : 0, missing: ids.filter((c) => (train?.[c] || []).length && !feats[c].length) };
      M.M = VL.markers(M.T, ids);
      M.bands = {}; for (const id of ids) M.bands[id] = feats[id].map((f) => f.bands).filter(Boolean);
      // which of your sounds are themselves tonal (a trained bass): those take tonal hits
      M.tonalIds = have.filter((c) => feats[c].filter((f) => VL.tonal(f)).length >= feats[c].length / 2);
      if (have.length >= 2) {
        M.sd = VL.scales(vecs, have);
        const g = VL.groups(ver, vecs[have[0]][0].length - (ver >= 3 ? 23 : 4));
        let best = null;
        for (const W of VL.WEIGHTS) {
          const w = g.map((k) => W[k]), t = VL.selfTestVecs({ ...M, w });
          if (!t) { best = best || { w, t: null }; break; }
          if (!best || !best.t || t.acc > best.t.acc + 0.005) best = { w, t };
        }
        M.w = best.w; M.test = best.t;
        // how far a hit may be from your sounds and still count: well past how much your own takes differ
        if (M.test) M.rej = Math.max(1.2, M.test.d90 * 2.2);
      }
      return M;
    },
    /* the average sound of each trigger (energy per band) */
    templatesOf(feats, ids) {
      const out = {};
      for (const c of ids) {
        const xs = (feats[c] || []).filter((f) => f.bands);
        if (xs.length >= 2) { const m = Array(xs[0].bands.length).fill(0); for (const f of xs) f.bands.forEach((v, i) => (m[i] += v / xs.length)); out[c] = m; }
        else out[c] = VL.TEMPLATES[c] || null;
      }
      return out;
    },
    /* two sounds that are much alike (a hat and an open hat) are never heard as both at once */
    alike(a, b) {
      if (!a || !b) return false;
      let ab = 0, aa = 0, bb = 0; for (let i = 0; i < a.length; i++) { ab += a[i] * b[i]; aa += a[i] * a[i]; bb += b[i] * b[i]; }
      return ab / Math.sqrt(aa * bb || 1) > 0.93;
    },
    /* the bands where each sound stands out most from the others (a kick in the lows, a hat in the highs) */
    markers(T, ids) {
      const out = {};
      for (const c of ids) {
        if (!T[c]) { out[c] = []; continue; }
        const others = ids.filter((o) => o !== c && T[o] && !VL.alike(T[c], T[o]));
        if (!others.length) { out[c] = []; continue; }
        out[c] = T[c].map((v, i) => [i, Math.log((v + 1e-3) / (Math.max(...others.map((o) => T[o][i])) + 1e-3))]).sort((a, b) => b[1] - a[1]).slice(0, 3).filter((x) => x[1] > 0.7).map((x) => x[0]);
      }
      return out;
    },
    /* two sounds at once (a kick with a hat): the hit holds each sound's marker bands louder than they ever are in the
       other sound alone, and no third sound's markers stand out. strict (0 to 1): how clearly both have to show. */
    decompose(f, M, strict = 0.5, feats = null) {
      const x = f.bands; if (!x) return null;
      const T = M.T, MK = M.M, pres = (b, c) => MK[c].reduce((s, i) => s + b[i], 0);
      const lim = (c, inn) => {
        const own = (feats?.[inn] || []).map((t) => pres(t, c));
        let L;
        if (own.length >= 3) { const m = own.reduce((a, b) => a + b, 0) / own.length, sd = Math.sqrt(own.reduce((a, b) => a + (b - m) ** 2, 0) / own.length); L = Math.max(m + (3 + 3 * strict) * sd, Math.max(...own) * (1.2 + strict)); }
        else L = pres(T[inn], c) * (2 + 3 * strict);
        return Math.max(L, 0.015 + 0.03 * strict);
      };
      const cand = M.have.filter((c) => (M.vecs[c] || []).length >= 3 && MK[c]?.length && T[c]);
      let best = null;
      for (let i = 0; i < cand.length; i++) for (let j = i + 1; j < cand.length; j++) {
        const a = cand[i], b = cand[j];
        if (VL.alike(T[a], T[b])) continue;
        const sc = Math.min(pres(x, a) / lim(a, b), pres(x, b) / lim(b, a));
        if (sc <= 1) continue;
        const third = cand.filter((c) => c !== a && c !== b && !VL.alike(T[c], T[a]) && !VL.alike(T[c], T[b]));
        if (third.some((c) => pres(x, c) > Math.max(lim(c, a), lim(c, b)))) continue;
        if (!best || sc > best.sc) best = { pair: [a, b], sc };
      }
      return best ? best.pair : null;
    },
    /* the decision for one hit. opt.pitch: your voice also plays notes, so tonal sounds go to the melody, not to the drums.
       opt.both: two sounds at once. Returns { hits: [ids], cls, how, conf, reject, tonal } */
    decide(f, M, opt = {}) {
      const ids = M.ids;
      const tonal = VL.tonal(f);
      if (!M.sd) { // fewer than two of your sounds trained: the rough guess, kept to the triggers you have
        const r = VL.rule(f);
        let cls = r.cls;
        if (cls === "hat" && !ids.includes("hat") && ids.includes("ohat")) cls = "ohat";
        if (cls === "kick" && tonal && ids.includes("bass")) cls = "bass";
        if (M.have.length === 1 && M.have[0] === "ohat" && cls === "hat") cls = "ohat";
        if (opt.pitch && tonal && cls !== "bass") return { hits: [], cls, how: "tonal", conf: 0.5, tonal };
        return { hits: ids.includes(cls) ? [cls] : [], cls, how: "rule", conf: 0.5, tonal };
      }
      const v = VL.vec(f, M.ver), r = VL.knn(v, M);
      const reject = M.rej != null && r.d > M.rej;
      // a hummed note that none of your tonal sounds claims belongs to the melody
      if (opt.pitch && tonal && !M.tonalIds.includes(r.cls) && !(r.d < (M.rej || 2) * 0.45)) return { hits: [], cls: r.cls, how: "tonal", conf: r.conf, d: r.d, tonal };
      if (reject) return { hits: [], cls: r.cls, how: "ignored", conf: r.conf, d: r.d, reject: true, tonal };
      let hits = [r.cls];
      if (opt.both) { const p = VL.decompose(f, M, 0.5, opt.feats || M.bands); if (p) hits = p; }
      return { hits, cls: r.cls, how: "trained", conf: r.conf, d: r.d, tonal };
    },
    velocity(peak) { const db = 20 * Math.log10(Math.max(peak, 1e-5)); return Math.max(20, Math.min(127, Math.round(20 + ((db + 46) / 44) * 107))); },
    melodyVelocity(rms) { const db = 20 * Math.log10(Math.max(rms, 1e-5)); return Math.max(30, Math.min(127, Math.round(35 + ((db + 48) / 40) * 92))); },

    /* ================================================================ melody: which notes are allowed */
    allowed(root, scale, custom) {
      if (scale === "custom") return custom && custom.some(Boolean) ? custom.slice() : Array(12).fill(true);
      const a = Array(12).fill(false); for (const s of VL.SCALES[scale] || VL.SCALES.chromatic) a[(root + s) % 12] = true; return a;
    },
    snap(m, allowed) {
      const r = Math.round(m);
      if (!allowed || allowed[((r % 12) + 12) % 12]) return r;
      for (let k = 1; k < 12; k++) {
        const dn = r - k, up = r + k, okD = allowed[((dn % 12) + 12) % 12], okU = allowed[((up % 12) + 12) % 12];
        if (okD && okU) return m - dn <= up - m ? dn : up;
        if (okD) return dn; if (okU) return up;
      }
      return r;
    },
    detectKey(hist) { // hist: time spent on each of the 12 notes
      let best = null;
      const mean = (a) => a.reduce((s, v) => s + v, 0) / a.length, hm = mean(hist);
      for (const mode of ["major", "minor"]) {
        const P = VL.KEY_PROFILE[mode], pm = mean(P);
        for (let r = 0; r < 12; r++) {
          let num = 0, a = 0, b = 0;
          for (let i = 0; i < 12; i++) { const x = hist[(i + r) % 12] - hm, y = P[i] - pm; num += x * y; a += x * x; b += y * y; }
          const c = num / Math.sqrt(a * b || 1);
          if (!best || c > best.r) best = { root: r, mode, r: c };
        }
      }
      return best;
    },
    /* a chord on a sung note, built from the allowed notes (so it fits the key) */
    chord(p, allowed, type) {
      if (type === "power") return [p, p + 7, p + 12];
      if (type === "octave") return [p, p + 12];
      const n = type === "seventh" ? 4 : 3;
      if (!allowed || allowed.every(Boolean)) return [0, 4, 7, 10].slice(0, n).map((i) => p + i);
      const out = [p]; let q = p;
      while (out.length < n) { let steps = 0; while (steps < 2) { q++; if (allowed[((q % 12) + 12) % 12]) steps++; } out.push(q); }
      return out;
    },

    /* ================================================================ melody: from pitch readings to notes on and off
       Readings come every 2.5 ms (fr.dt says how often). A clear, steady voice starts its note at once (two readings);
       a less clear one waits a little longer. Stickiness (0 to 1) only slows changes from one note to the next:
       higher ignores more wobble and vibrato and keeps a note through short dips. */
    trackerOpts(steady = 0.5, octave = 0, allowed = null) {
      const s = Math.max(0, Math.min(1, steady));
      return { minConf: 0.74 + 0.1 * s, sureConf: 0.9, onMs: 10 + 8 * s, offMs: 28 + 40 * s, changeMs: 18 + 70 * s,
        margin: 0.12 + 0.3 * s, minNote: 45 + 130 * s, medMs: 12 + 12 * s, octave, allowed };
    },
    Tracker: class {
      constructor(o = {}) { this.o = Object.assign(VL.trackerOpts(0.5), o); this.reset(); }
      reset() { this.note = null; this.sung = null; this.raw = null; this.cand = null; this.next = null; this.unv = 0; this.hist = []; this.since = 0; this.hold = 0; }
      /* no new note for a moment (a drum hit just fired, and its burst is not a sung note) */
      holdOff(ms) { this.hold = Math.max(this.hold, ms); this.cand = null; }
      feed(fr) {
        const o = this.o, ev = [], dt = fr.dt || 5;
        if (this.hold > 0) this.hold -= dt;
        const voiced = fr.f > 60 && fr.f < 1400 && fr.conf >= o.minConf;
        if (!voiced) {
          // silence ends a note quickly; a moment of unclear pitch inside a note does not, and doesn't undo a change in progress
          const gone = fr.f === 0 && fr.conf === 0;
          this.cand = null; if (gone || this.note === null) { this.next = null; this.hist = []; }
          if (this.note !== null && (this.unv += gone ? 2 * dt : dt) >= o.offMs) { ev.push({ type: "off", p: this.note, t: fr.t }); this.note = null; this.sung = null; this.raw = null; }
          return ev;
        }
        this.unv = 0;
        let m = VL.midi(fr.f);
        // a reading an octave away from the note being held is almost always a mistake of the pitch reader
        if (this.sung !== null && Math.abs(Math.abs(m - this.sung) - 12) < 0.7) m += m > this.sung ? -12 : 12;
        const medN = Math.max(1, Math.round(o.medMs / dt) | 1);
        this.hist.push(m); if (this.hist.length > medN) this.hist.shift();
        const med = [...this.hist].sort((a, b) => a - b)[this.hist.length >> 1];
        this.raw = med;
        const sung = VL.snap(med, o.allowed);
        if (this.note === null) {
          if (this.hold > 0) return ev;
          if (this.cand && Math.abs(m - this.cand.m) < 0.6) { this.cand.n++; this.cand.ms += dt; this.cand.m += (m - this.cand.m) * 0.4; this.cand.rms = Math.max(this.cand.rms, fr.rms); this.cand.sure = this.cand.sure && fr.conf >= o.sureConf; }
          else this.cand = { m, n: 1, ms: dt, rms: fr.rms, t: fr.t, sure: fr.conf >= o.sureConf };
          // clear and steady: play now. Otherwise listen a little longer.
          if ((this.cand.sure && this.cand.n >= 2) || this.cand.ms >= o.onMs) {
            const p = VL.snap(this.cand.m, o.allowed);
            this.sung = p; this.note = p + 12 * o.octave; this.since = 0; this.hist = [this.cand.m];
            ev.push({ type: "on", p: this.note, v: VL.melodyVelocity(this.cand.rms), t: this.cand.t }); this.cand = null;
          }
          return ev;
        }
        this.since += dt;
        // stay on a note until the voice is clearly past the middle between two notes, on one new note, for a while
        const away = Math.abs(med - this.sung) > 0.5 + o.margin && sung !== this.sung;
        // vibrato and wobble make single readings fall back now and then: they slow the change down instead of cancelling it
        if (!away) { if (this.next && (this.next.ms -= 2 * dt) <= 0) this.next = null; return ev; }
        if (this.next && this.next.p === sung) this.next.ms += dt;
        else if (this.next && Math.abs(sung - this.next.p) === 1 && this.next.ms > 2 * dt) this.next.ms -= dt;
        else this.next = { p: sung, ms: dt };
        const need = o.changeMs * (Math.abs(sung - this.sung) === 12 ? 2 : 1);
        if (this.next.ms >= need && this.since >= o.minNote) {
          const p = sung + 12 * o.octave;
          ev.push({ type: "off", p: this.note, t: fr.t }, { type: "on", p, v: VL.melodyVelocity(fr.rms), t: fr.t, legato: true });
          this.note = p; this.sung = sung; this.next = null; this.since = 0;
        }
        return ev;
      }
    },
  };
  root.VL = VL;
  if (typeof module !== "undefined" && module.exports) module.exports = { VL };
})(typeof globalThis !== "undefined" ? globalThis : this);

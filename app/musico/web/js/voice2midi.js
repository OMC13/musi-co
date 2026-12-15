/* Musi-Co Voice to MIDI: beatbox into a drum pattern, hum or sing into a melody.
   Everything runs here, on this computer, with no model to download:
   - melody: YIN pitch tracking (de Cheveigné & Kawahara, 2002), then notes from the stable parts
   - beatbox: spectral-flux onsets, then each hit is sorted into kick / snare / hat / open hat by its spectrum
   - "your own sounds": the clearest hit of each kind (or a held note of your voice) becomes a sampler. */
"use strict";

/* ================================================================== ANALYSIS (no DOM, testable in Node) */
const V2M = {
  CLASSES: ["kick", "snare", "hat", "ohat"],
  LABEL: { kick: "Kick", snare: "Snare", hat: "Hat", ohat: "Open Hat" },
  SHORT: { kick: "K", snare: "S", hat: "H", ohat: "O" },
  COLOR: { kick: "#FF5A3C", snare: "#E8B04B", hat: "#2FD3B5", ohat: "#5BC0F8" },

  mono(chs) {
    if (chs.length === 1) return Float32Array.from(chs[0]);
    const n = chs[0].length, y = new Float32Array(n);
    for (const c of chs) for (let i = 0; i < n; i++) y[i] += c[i] / chs.length;
    return y;
  },

  /* in-place radix-2 FFT */
  fft(re, im) {
    const n = re.length;
    for (let i = 1, j = 0; i < n; i++) {
      let bit = n >> 1;
      for (; j & bit; bit >>= 1) j ^= bit;
      j ^= bit;
      if (i < j) { [re[i], re[j]] = [re[j], re[i]]; [im[i], im[j]] = [im[j], im[i]]; }
    }
    for (let len = 2; len <= n; len <<= 1) {
      const a = (-2 * Math.PI) / len, wr = Math.cos(a), wi = Math.sin(a);
      for (let i = 0; i < n; i += len) {
        let cr = 1, ci = 0;
        for (let k = 0; k < len / 2; k++) {
          const p = i + k, q = p + len / 2;
          const tr = re[q] * cr - im[q] * ci, ti = re[q] * ci + im[q] * cr;
          re[q] = re[p] - tr; im[q] = im[p] - ti; re[p] += tr; im[p] += ti;
          const nr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = nr;
        }
      }
    }
  },
  hann(n) { const w = new Float32Array(n); for (let i = 0; i < n; i++) w[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (n - 1)); return w; },
  /* magnitude spectrum of x[start .. start+n) */
  spectrum(x, start, n, win) {
    const re = new Float64Array(n), im = new Float64Array(n);
    for (let i = 0; i < n; i++) { const k = start + i; re[i] = k >= 0 && k < x.length ? x[k] * win[i] : 0; }
    this.fft(re, im);
    const m = new Float64Array(n / 2);
    for (let i = 0; i < n / 2; i++) m[i] = Math.hypot(re[i], im[i]);
    return m;
  },
  rmsAt(x, c, half) {
    let s = 0, n = 0;
    for (let i = Math.max(0, c - half); i < Math.min(x.length, c + half); i++) { s += x[i] * x[i]; n++; }
    return n ? Math.sqrt(s / n) : 0;
  },
  median(a) { if (!a.length) return 0; const s = [...a].sort((p, q) => p - q), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; },
  percentile(a, q) { if (!a.length) return 0; const s = [...a].sort((p, r) => p - r); return s[Math.min(s.length - 1, Math.floor(q * s.length))]; },

  /* ---------------------------------------------------------------- melody */
  /* YIN pitch track, one frame every 10 ms. Returns {hop, frames:[{t, midi|null, rms, conf}]} */
  pitchTrack(x, sr, o = {}) {
    const fmin = o.fmin || 60, fmax = o.fmax || 1100, thr = o.thr || 0.15;
    // low-pass and decimate to ~11-12 kHz: the voice's fundamental lives far below that
    const fac = Math.max(1, Math.round(sr / 11025)), sr2 = sr / fac, n2 = Math.floor(x.length / fac);
    const y = new Float32Array(n2);
    for (let i = 0; i < n2; i++) { let s = 0; for (let k = 0; k < fac; k++) s += x[i * fac + k]; y[i] = s / fac; }
    const tmax = Math.ceil(sr2 / fmin), tmin = Math.floor(sr2 / fmax), W = Math.max(tmax + 2, Math.round(sr2 * 0.03));
    const hop = Math.round(sr2 * 0.01), d = new Float64Array(tmax + 1), frames = [];
    for (let st = 0; st + W + tmax < n2; st += hop) {
      let e = 0; for (let i = 0; i < W; i++) e += y[st + i] * y[st + i];
      const rms = Math.sqrt(e / W);
      d[0] = 1;
      let run = 0;
      for (let tau = 1; tau <= tmax; tau++) {
        let s = 0;
        for (let i = 0; i < W; i++) { const v = y[st + i] - y[st + i + tau]; s += v * v; }
        run += s; d[tau] = run > 0 ? (s * tau) / run : 1; // cumulative mean normalised difference
      }
      let best = -1;
      for (let tau = Math.max(2, tmin); tau < tmax; tau++) {
        if (d[tau] < thr) { while (tau + 1 < tmax && d[tau + 1] < d[tau]) tau++; best = tau; break; }
      }
      if (best < 0) { let m = Infinity; for (let tau = Math.max(2, tmin); tau < tmax; tau++) if (d[tau] < m) { m = d[tau]; best = tau; } }
      const a = d[best - 1], b = d[best], c = d[best + 1] ?? b, den = a - 2 * b + c;
      const tau = den ? best + (0.5 * (a - c)) / den : best;
      const conf = 1 - b, f = sr2 / tau;
      frames.push({ t: (st + W / 2) / sr2, midi: f > fmin * 0.95 && f < fmax ? 69 + 12 * Math.log2(f / 440) : null, rms, conf });
    }
    // loudness gate relative to the take, and a confidence gate
    const loud = this.percentile(frames.map((f) => f.rms), 0.95) || 0;
    const gate = Math.max(0.004, loud * (o.gate ?? 0.12));
    for (const f of frames) if (f.rms < gate || f.conf < (o.minConf ?? 0.6)) f.midi = null;
    // smooth: median of 5 voiced frames, and pull octave jumps back next to the neighbours
    const mids = frames.map((f) => f.midi);
    for (let i = 0; i < frames.length; i++) {
      if (mids[i] == null) continue;
      const nb = []; for (let k = i - 3; k <= i + 3; k++) if (k !== i && mids[k] != null) nb.push(mids[k]);
      if (nb.length >= 2) { const m = this.median(nb); let v = mids[i]; while (v - m > 9) v -= 12; while (m - v > 9) v += 12; frames[i].midi = v; }
    }
    const sm = frames.map((f) => f.midi);
    for (let i = 0; i < frames.length; i++) {
      if (sm[i] == null) continue;
      const w = []; for (let k = i - 2; k <= i + 2; k++) if (sm[k] != null) w.push(sm[k]);
      frames[i].midi = this.median(w);
    }
    return { hop: hop / sr2, frames };
  },

  /* notes from a pitch track: [{t, dur, midi (float median), vel}] */
  melody(x, sr, o = {}) {
    const { hop, frames } = this.pitchTrack(x, sr, o);
    const minDur = o.minDur ?? 0.07, notes = [];
    const rms = frames.map((f) => f.rms);
    // a dip in loudness between two louder places splits a note (repeated "da da da")
    const dip = (i) => {
      let a = 0, b = 0;
      for (let k = Math.max(0, i - 10); k < i; k++) a = Math.max(a, rms[k]);
      for (let k = i + 1; k <= Math.min(rms.length - 1, i + 10); k++) b = Math.max(b, rms[k]);
      return rms[i] < 0.45 * Math.min(a, b) && rms[i] <= rms[i - 1] && rms[i] <= rms[i + 1];
    };
    let seg = null, off = 0;
    const close = () => {
      if (seg && seg.f.length * hop >= minDur) {
        const ps = seg.f.map((f) => f.midi), core = ps.slice(Math.floor(ps.length * 0.2), Math.ceil(ps.length * 0.85));
        const m = this.median(core.length ? core : ps);
        notes.push({ t: seg.f[0].t - hop / 2, dur: seg.f.length * hop, midi: m, rms: Math.max(...seg.f.map((f) => f.rms)) });
      }
      seg = null; off = 0;
    };
    for (let i = 0; i < frames.length; i++) {
      const f = frames[i];
      if (f.midi == null || (seg && dip(i))) { close(); continue; }
      if (!seg) { seg = { f: [f] }; continue; }
      const ref = this.median(seg.f.slice(-12).map((q) => q.midi));
      if (Math.abs(f.midi - ref) > 0.75) {
        off++;
        if (off >= 4) { // the pitch moved for good: the new note starts where it moved
          const moved = seg.f.splice(seg.f.length - (off - 1), off - 1);
          close(); seg = { f: [...moved, f] };
        } else seg.f.push(f);
      } else { off = 0; seg.f.push(f); }
    }
    close();
    const top = Math.max(1e-6, ...notes.map((n) => n.rms));
    for (const n of notes) n.vel = Math.round(60 + 60 * Math.sqrt(n.rms / top));
    return notes;
  },

  SCALES: { major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10], hijaz: [0, 1, 4, 5, 7, 8, 10], pent: [0, 3, 5, 7, 10] },
  KEY_PROFILE: { major: [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88], minor: [6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17] },
  /* Krumhansl key finding on the notes' pitch classes, weighted by length */
  detectKey(notes) {
    const h = new Array(12).fill(0);
    for (const n of notes) h[((Math.round(n.midi) % 12) + 12) % 12] += n.dur;
    let best = { root: 0, mode: "major", r: -2 };
    const corr = (a, b) => { const ma = a.reduce((s, v) => s + v, 0) / 12, mb = b.reduce((s, v) => s + v, 0) / 12; let num = 0, da = 0, db = 0; for (let i = 0; i < 12; i++) { num += (a[i] - ma) * (b[i] - mb); da += (a[i] - ma) ** 2; db += (b[i] - mb) ** 2; } return da && db ? num / Math.sqrt(da * db) : 0; };
    for (const mode of ["major", "minor"]) for (let root = 0; root < 12; root++) {
      const prof = this.KEY_PROFILE[mode].map((_, i) => this.KEY_PROFILE[mode][(i - root + 12) % 12]);
      const r = corr(h, prof); if (r > best.r) best = { root, mode, r };
    }
    return best;
  },
  snap(midi, root, scale) {
    const sc = this.SCALES[scale];
    if (!sc) return Math.round(midi);
    let best = Math.round(midi), bd = Infinity;
    for (let p = Math.floor(midi) - 2; p <= Math.ceil(midi) + 2; p++) if (sc.includes(((p - root) % 12 + 12) % 12)) { const dd = Math.abs(p - midi); if (dd < bd) { bd = dd; best = p; } }
    return best;
  },

  /* ---------------------------------------------------------------- beatbox */
  onsets(x, sr, o = {}) {
    const N = 1024, H = 256, win = this.hann(N), sens = o.sens ?? 0.5;
    const fl = [], en = [];
    let prev = null;
    for (let st = -N / 2; st + N / 2 < x.length; st += H) {
      const m = this.spectrum(x, st, N, win);
      const lg = m.map((v) => Math.log1p(100 * v));
      let f = 0; if (prev) for (let i = 1; i < lg.length; i++) f += Math.max(0, lg[i] - prev[i]);
      fl.push(f); en.push(this.rmsAt(x, st + N / 2, N / 2)); prev = lg;
    }
    const mean = fl.reduce((a, b) => a + b, 0) / Math.max(1, fl.length);
    const loud = this.percentile(en, 0.98) || 0;
    const lam = 1.6 - 1.3 * sens, minGap = Math.round((o.minGap ?? 0.07) * sr / H);
    const out = [];
    for (let i = 1; i < fl.length - 1; i++) {
      let isMax = true; for (let k = Math.max(0, i - 3); k <= Math.min(fl.length - 1, i + 3); k++) if (fl[k] > fl[i]) { isMax = false; break; }
      if (!isMax) continue;
      const loc = this.median(fl.slice(Math.max(0, i - 12), i + 12));
      const peakEn = Math.max(...en.slice(i, i + 6));
      if (fl[i] > loc + lam * mean && peakEn > loud * (0.18 - 0.12 * sens)) {
        if (out.length && i - out[out.length - 1].i < minGap) { if (fl[i] > out[out.length - 1].f) out[out.length - 1] = { i, f: fl[i] }; continue; }
        out.push({ i, f: fl[i] });
      }
    }
    // exact start: where the attack rises, measured on the bright part so an earlier sound's tail doesn't count
    const w = Math.max(8, Math.round(0.0015 * sr));
    return out.map(({ i }) => {
      const c = i * H, a = Math.max(1, c - Math.round(0.025 * sr)), b = Math.min(x.length - w, c + Math.round(0.02 * sr));
      const e = []; for (let k = a; k < b; k += w) { let q = 0; for (let j = k; j < k + w; j++) { const v = x[j] - x[j - 1]; q += v * v; } e.push(q); }
      if (!e.length) return c / sr;
      let mx = 0, at = 0; e.forEach((v, k) => { if (v > mx) { mx = v; at = k; } });
      const base = Math.min(...e.slice(0, at + 1));
      let k0 = at; while (k0 > 0 && e[k0 - 1] > base + 0.15 * (mx - base)) k0--;
      return Math.max(0, a + k0 * w - Math.round(0.001 * sr)) / sr;
    });
  },
  /* spectral shape of one hit (the first 46 ms) and how long it rings */
  hitFeatures(x, sr, t, tNext) {
    const N = 2048, win = this.hann(N), s0 = Math.round(t * sr), end = Math.min(x.length, Math.round((tNext ?? t + 0.6) * sr));
    // only what is new in this hit: the tail of the previous sound (just before it) is taken away
    const m = this.spectrum(x, s0, N, win), mb = this.spectrum(x, s0 - N, N, win);
    const df = sr / N; let tot = 0, cen = 0; const band = { low: 0, lmid: 0, mid: 0, high: 0 };
    for (let i = 1; i < m.length; i++) {
      const f = i * df, p = Math.max(0, m[i] * m[i] - 1.5 * mb[i] * mb[i]); tot += p; cen += f * p;
      if (f < 250) band.low += p; else if (f < 1200) band.lmid += p; else if (f < 5000) band.mid += p; else band.high += p;
    }
    for (const k in band) band[k] /= tot || 1;
    let peak = 0, pk = s0;
    for (let k = s0; k < Math.min(end, s0 + Math.round(0.03 * sr)); k++) if (Math.abs(x[k]) > peak) { peak = Math.abs(x[k]); pk = k; }
    const half = Math.round(0.004 * sr), pr = this.rmsAt(x, pk, half);
    let decay = (end - pk) / sr;
    for (let k = pk; k < end; k += half) if (this.rmsAt(x, k, half) < pr * 0.12) { decay = (k - pk) / sr; break; }
    // how much is still ringing 60 ms after the peak (an open hat rings, a closed one stops)
    // measured on the bright part only, so a kick still booming underneath doesn't count
    const hp = (c) => { let q = 0, k = 0; for (let i = Math.max(1, c - half); i < Math.min(x.length, c + half); i++) { const v = x[i] - x[i - 1]; q += v * v; k++; } return k ? Math.sqrt(q / k) : 0; };
    const r60 = pk + Math.round(0.06 * sr);
    const ring = r60 < end ? hp(r60) / (hp(pk) || 1) : Math.min(1, decay / 0.16);
    let z = 0; const zn = Math.min(end, s0 + Math.round(0.04 * sr));
    for (let k = s0 + 1; k < zn; k++) if ((x[k] >= 0) !== (x[k - 1] >= 0)) z++;
    return { centroid: tot ? cen / tot : 0, ...band, decay, ring, peak, zcr: z / Math.max(1, (zn - s0) / sr) };
  },
  isOpen(f) { return f.ring > 0.25 || f.decay > 0.16; },
  classify(f) {
    if (f.low + f.lmid > 0.55 && f.centroid < 1600) return "kick";
    if (f.high > 0.6 || f.centroid > 6000) return this.isOpen(f) ? "ohat" : "hat";
    return "snare";
  },
  beatbox(x, sr, o = {}) {
    const ts = this.onsets(x, sr, o);
    const hits = ts.map((t, i) => { const f = this.hitFeatures(x, sr, t, ts[i + 1]); return { t, f, cls: this.classify(f), end: ts[i + 1] ?? x.length / sr }; });
    // every mouth is different: when the non-kick sounds fall into a darker and a brighter group, the darker is the snare
    const rest = hits.filter((h) => h.cls !== "kick"), lc = rest.map((h) => Math.log(Math.max(50, h.f.centroid)));
    if (rest.length >= 3 && Math.max(...lc) - Math.min(...lc) > Math.log(1.5)) {
      let a = Math.min(...lc), b = Math.max(...lc);
      for (let it = 0; it < 20; it++) {
        const A = lc.filter((v) => Math.abs(v - a) <= Math.abs(v - b)), B = lc.filter((v) => Math.abs(v - a) > Math.abs(v - b));
        if (!A.length || !B.length) break;
        a = A.reduce((s, v) => s + v, 0) / A.length; b = B.reduce((s, v) => s + v, 0) / B.length;
      }
      if (b - a > Math.log(1.4)) rest.forEach((h, i) => { h.cls = Math.abs(lc[i] - a) <= Math.abs(lc[i] - b) ? "snare" : this.isOpen(h.f) ? "ohat" : "hat"; });
    }
    const top = Math.max(1e-6, ...hits.map((h) => h.f.peak));
    for (const h of hits) h.vel = Math.round(55 + 72 * Math.sqrt(h.f.peak / top));
    return hits;
  },

  /* ---------------------------------------------------------------- to the song */
  /* hits -> {cls: steps[]} on a 16th grid; grid = 1 (16ths) or 2 (8ths) */
  toSteps(hits, bpm, zero, bars, sig, grid) {
    const n = bars * sig * 4, rows = {};
    for (const h of hits) {
      if (h.cls === "off") continue;
      let st = Math.round(((h.t - zero) * bpm / 60) * 4 / grid) * grid;
      if (st === n && n) st = 0; // a hit just before the loop restarts belongs to its downbeat
      if (st < 0 || st >= n) continue;
      (rows[h.cls] = rows[h.cls] || new Array(n).fill(false))[st] = true;
    }
    return rows;
  },
  /* hits -> {cls: notes[]} with the feel and the velocity kept */
  toDrumNotes(hits, bpm, zero, maxBeats) {
    const rows = {};
    for (const h of hits) {
      if (h.cls === "off") continue;
      const s = (h.t - zero) * bpm / 60;
      if (s < -0.05 || s >= maxBeats) continue;
      (rows[h.cls] = rows[h.cls] || []).push({ p: 60, s: Math.max(0, +s.toFixed(4)), d: 0.25, v: h.vel });
    }
    return rows;
  },
  /* notes -> piano-roll notes; q = grid in beats (0 = free) */
  toNotes(notes, bpm, zero, o = {}) {
    const q = o.q ?? 0.25, out = [], spb = 60 / bpm;
    for (const n of notes) {
      if (n.off) continue;
      let s = (n.t - zero) / spb, e = (n.t + n.dur - zero) / spb;
      if (q) { s = Math.round(s / q) * q; e = Math.max(s + q, Math.round(e / q) * q); }
      if (e <= 0 || (o.maxBeats && s >= o.maxBeats)) continue;
      s = Math.max(0, s);
      out.push({ p: Math.max(0, Math.min(127, this.snap(n.midi, o.root ?? 0, o.scale) + 12 * (o.octave || 0))), s: +s.toFixed(4), d: +(e - s).toFixed(4), v: n.vel });
    }
    out.sort((a, b) => a.s - b.s);
    const fill = Math.max(q, 0.25); // a small breath between two notes is not a rest: the first note holds until the next
    for (let i = 0; i < out.length - 1; i++) {
      const gap = out[i + 1].s - (out[i].s + out[i].d);
      if (gap < 0 || gap <= fill + 1e-6) out[i].d = Math.max(q || 0.05, +(out[i + 1].s - out[i].s).toFixed(4));
    }
    if (o.maxBeats) for (const n of out) n.d = Math.min(n.d, +(o.maxBeats - n.s).toFixed(4));
    return out.filter((n, i) => !(i && n.s === out[i - 1].s && n.p === out[i - 1].p));
  },

  /* ---------------------------------------------------------------- your own sounds */
  slice(x, sr, t0, t1, fadeOut = 0.02) {
    const a = Math.max(0, Math.round(t0 * sr)), b = Math.min(x.length, Math.round(t1 * sr));
    const y = x.slice(a, b);
    let pk = 0; for (const v of y) pk = Math.max(pk, Math.abs(v));
    let last = y.length; while (last > 1 && Math.abs(y[last - 1]) < pk * 0.004) last--;
    const z = y.slice(0, last), fi = Math.round(0.002 * sr), fo = Math.min(z.length >> 1, Math.round(fadeOut * sr)), g = pk ? 0.89 / pk : 1;
    for (let i = 0; i < z.length; i++) { let w = g; if (i < fi) w *= i / fi; if (i > z.length - fo) w *= (z.length - i) / fo; z[i] *= w; }
    return z;
  },
  MAXLEN: { kick: 0.45, snare: 0.35, hat: 0.14, ohat: 0.45 },
  /* the clearest hit of each kind, cut out of the take */
  kitFromTake(x, sr, hits) {
    const kit = {};
    for (const cls of this.CLASSES) {
      const list = hits.filter((h) => h.cls === cls);
      if (!list.length) continue;
      // prefer loud hits that ring alone (no other hit right after them)
      const best = list.reduce((a, b) => ((b.f.peak * Math.min(1, (b.end - b.t) / 0.12)) > (a.f.peak * Math.min(1, (a.end - a.t) / 0.12)) ? b : a));
      kit[cls] = this.slice(x, sr, best.t - 0.003, Math.min(best.t + this.MAXLEN[cls], best.end - 0.004), cls === "hat" ? 0.03 : 0.06);
    }
    return kit;
  },
  /* the longest steady note of your voice, for a "my voice" sampler */
  voiceFromTake(x, sr, notes) {
    const cand = notes.filter((n) => !n.off && n.dur >= 0.2).sort((a, b) => b.dur - a.dur)[0];
    if (!cand) return null;
    const t0 = cand.t + Math.min(0.03, cand.dur * 0.1), t1 = Math.min(cand.t + cand.dur, t0 + 3);
    const root = Math.round(cand.midi);
    return { data: this.slice(x, sr, t0, t1, 0.08), root, fine: -Math.round((cand.midi - root) * 100) };
  },
};
if (typeof module !== "undefined") module.exports = { V2M };

/* ================================================================== THE WINDOW */
if (typeof window !== "undefined") {
  /* settings remembered between uses */
  var VZ = Object.assign({ mode: "beat", bars: 2, metro: true, countIn: true, sens: 0.5, grid: 1, kit: "own", q: 0.25, scale: "off", root: "auto", octave: 0, inst: "voice" },
    (() => { try { return JSON.parse(localStorage.getItem("v2m")) || {}; } catch (e) { return {}; } })());
  const vzSave = () => { const { mode, bars, metro, countIn, sens, grid, kit, q, scale, root, octave, inst } = VZ; localStorage.setItem("v2m", JSON.stringify({ mode, bars, metro, countIn, sens, grid, kit, q, scale, root, octave, inst })); };
  const vz = { take: null, hits: [], notes: [], key: null, rec: null };

  const V2M_KITS = { own: "My own sounds (from this take)", Trap: "Trap kit (Musi Trap)", "Boom Bap": "Boom Bap kit", House: "House kit", Rock: "Rock kit", Jazz: "Jazz kit", Tunisian: "Tunisian kit (darbouka)" };
  const V2M_ROLE = { kick: "kick", snare: "snare", hat: "hat", ohat: "ohat" };
  const V2M_TUNIS = { kick: "doum", snare: "tek", hat: "sak", ohat: "chk" };
  const V2M_INST = [
    { k: "voice", label: "My voice (sampler from this take)" },
    { k: "osc3|Saw Lead", label: "Musi 3xOsc · Saw Lead" }, { k: "supersaw|Trance Lead", label: "Musi Supersaw · Lead" },
    { k: "keys|Electric Piano", label: "Musi Keys · Electric Piano" }, { k: "pluck|Guitar", label: "Musi Pluck · Guitar" }, { k: "pluck|Oud", label: "Musi Pluck · Oud" },
    { k: "strings|Violin", label: "Musi Strings · Violin" }, { k: "winds|Flute", label: "Musi Winds · Flute" }, { k: "brass|Trumpet", label: "Musi Brass · Trumpet" },
    { k: "mezwed|Mezwed", label: "Musi Mezwed · Mezwed" }, { k: "bass808|Trap 808", label: "Musi 808 · Trap 808 (bass)" },
  ].filter((o) => o.k === "voice" || INSTRUMENTS[o.k.split("|")[0]]);
  const KEYS = NOTE_NAMES;

  var openVoice = function (mode) {
    if (mode) { VZ.mode = mode; vzSave(); }
    WM.open("voice", { icon: "mic", title: "Voice to beat & melody", x: Math.max(30, innerWidth / 2 - 380), y: 36, w: 760, h: 640, color: "#FF8A3D", keep: true, render: renderVoice,
      onClose: () => { if (vz.rec) stopVoiceRec(true); if (!Mic.recording && !AudioCfg.get().monitor) Mic.close(); } });
  };

  function analyse() {
    const t = vz.take; if (!t) return;
    if (VZ.mode === "beat") { vz.hits = V2M.beatbox(t.x, t.sr, { sens: VZ.sens }); vz.notes = []; }
    else { vz.notes = V2M.melody(t.x, t.sr); vz.hits = []; vz.key = vz.notes.length ? V2M.detectKey(vz.notes) : null; }
    // with no metronome the first sound is the downbeat
    if (t.free) { const first = VZ.mode === "beat" ? vz.hits[0]?.t : vz.notes[0]?.t; t.zero = first != null ? Math.max(0, first - 0.005) : 0; }
  }
  /* how long the new pattern is: the recorded bars, or (without the metronome) up to the bar where the last sound starts or ends */
  function takeBeats() {
    const t = vz.take, sg = sig(S.d);
    if (!t.free) return VZ.bars * sg;
    const bt = (s) => (s - t.zero) * S.d.bpm / 60;
    const last = VZ.mode === "beat" ? Math.max(0, ...vz.hits.filter((x) => x.cls !== "off").map((x) => bt(x.t) + 0.05))
      : Math.max(0, ...vz.notes.filter((n) => !n.off).map((n) => bt(n.t + n.dur) - 0.2));
    return Math.max(1, Math.ceil(last / sg)) * sg;
  }

  async function startVoiceRec() {
    try { await Mic.open(); } catch (e) { return toast("The microphone could not be opened: " + e.message, true); }
    E.resume();
    const ctx = E.ctx, spb = 60 / S.d.bpm, sg = sig(S.d), t0 = ctx.currentTime;
    Mic.startRec();
    const r = vz.rec = { t0, free: !VZ.metro, lat: (ctx.outputLatency || ctx.baseLatency || 0) + 0.012 };
    if (VZ.metro) {
      const start = t0 + 0.15, ci = VZ.countIn ? sg : 0, total = ci + VZ.bars * sg;
      for (let b = 0; b < total; b++) E.click(start + b * spb, b % sg === 0);
      r.zeroAt = start + ci * spb; r.endAt = r.zeroAt + VZ.bars * sg * spb;
      r.timer = setTimeout(() => stopVoiceRec(), (r.endAt - ctx.currentTime + 0.35) * 1000);
      r.tick = setInterval(() => { if (WM.isOpen("voice")) renderStatus(); }, 100);
    }
    WM.render("voice");
  }
  function stopVoiceRec(cancel) {
    const r = vz.rec; if (!r) return;
    clearTimeout(r.timer); clearInterval(r.tick); vz.rec = null;
    const [L, R] = Mic.stopRec();
    if (cancel) return;
    const sr = E.ctx.sampleRate, x = V2M.mono([L, R]);
    if (x.length < sr * 0.3) { toast("The take was too short."); return WM.render("voice"); }
    vz.take = { x, sr, free: r.free, zero: r.free ? 0 : r.zeroAt - r.t0 + r.lat };
    analyse(); WM.render("voice");
  }
  async function importVoice() {
    const f = await pickFile("audio/*"); const file = Array.isArray(f) ? f[0] : f; if (!file) return;
    try {
      const buf = await E.ctx.decodeAudioData(await file.arrayBuffer());
      const chs = []; for (let c = 0; c < buf.numberOfChannels; c++) chs.push(buf.getChannelData(c));
      vz.take = { x: V2M.mono(chs), sr: buf.sampleRate, free: true, zero: 0 };
      analyse(); WM.render("voice");
    } catch (e) { toast("This file could not be read: " + e.message, true); }
  }
  function playTake() {
    const t = vz.take; if (!t) return; E.resume();
    const b = E.ctx.createBuffer(1, t.x.length, t.sr); b.copyToChannel(t.x, 0);
    const s = E.ctx.createBufferSource(); s.buffer = b; s.connect(E.G.out); s.start();
  }

  function renderStatus() {
    const el = $(".v2m-status"); if (!el) return;
    const r = vz.rec;
    if (!r) { el.textContent = ""; return; }
    if (r.free) { el.textContent = "● Recording… press Stop when you're done"; return; }
    const now = E.ctx.currentTime, spb = 60 / S.d.bpm, sg = sig(S.d);
    if (now < r.zeroAt) el.textContent = `Get ready… ${Math.min(sg, Math.max(1, Math.ceil((r.zeroAt - now) / spb - 0.01)))}`;
    else { const b = Math.floor((now - r.zeroAt) / spb); el.textContent = `● Recording bar ${Math.min(VZ.bars, Math.floor(b / sg) + 1)} of ${VZ.bars}`; }
  }

  function sel(label, value, opts, on) {
    const s = h("select", { "aria-label": label }, ...opts.map(([v, t]) => h("option", { value: v, selected: String(v) === String(value) }, t)));
    s.addEventListener("change", () => on(s.value));
    return h("label", { class: "row nowrap v2m-field" }, h("span", { class: "muted" }, label), s);
  }

  function renderVoice(b) {
    b.innerHTML = ""; b.classList.add("col", "pad", "v2m");
    const beat = VZ.mode === "beat";
    const seg = h("div", { class: "seg v2m-seg" },
      h("button", { class: beat ? "on" : "", onclick: () => { VZ.mode = "beat"; vzSave(); if (vz.take) analyse(); WM.render("voice"); } }, "🥁 Beatbox → drums"),
      h("button", { class: beat ? "" : "on", onclick: () => { VZ.mode = "hum"; vzSave(); if (vz.take) analyse(); WM.render("voice"); } }, "🎵 Hum or sing → melody"));
    b.append(seg, h("p", { class: "muted v2m-intro" }, beat
      ? "Beatbox into the microphone. Musi-Co finds every hit, sorts it into kick, snare, hat or open hat, and writes the beat as a pattern, played with your own mouth sounds or a kit."
      : "Hum, sing or whistle a melody. Musi-Co follows the pitch, turns it into notes in the piano roll, and plays them with your own voice or any instrument."));

    // 1 · record
    const recBtn = h("button", { class: "btn primary v2m-rec" + (vz.rec ? " live" : ""), onclick: () => (vz.rec ? stopVoiceRec() : startVoiceRec()) }, h("i", { class: "recdot" }), vz.rec ? "Stop" : "Record");
    b.append(h("div", { class: "rstep" }, h("span", { class: "rnum" }, "1"), h("div", { class: "grow col" },
      h("b", {}, "Record"),
      h("div", { class: "row" },
        h("label", { class: "row nowrap" }, h("input", { type: "checkbox", checked: VZ.metro, onchange: (e) => { VZ.metro = e.target.checked; vzSave(); WM.render("voice"); } }), h("span", {}, `Metronome at ${Math.round(S.d.bpm)} BPM`)),
        VZ.metro ? h("label", { class: "row nowrap" }, h("input", { type: "checkbox", checked: VZ.countIn, onchange: (e) => { VZ.countIn = e.target.checked; vzSave(); } }), h("span", {}, "1 bar count-in")) : null,
        VZ.metro ? sel("Length", VZ.bars, [1, 2, 4, 8].map((n) => [n, `${n} bar${n > 1 ? "s" : ""}`]), (v) => { VZ.bars = +v; vzSave(); }) : null),
      h("small", { class: "muted" }, VZ.metro ? "Recording stops by itself at the end. Use headphones so the click doesn't get into the take." : "Without the metronome, your first sound becomes beat 1 at the song's tempo."),
      h("div", { class: "row" }, recBtn, levelMeter(() => Mic.level(), "lmeter v2m-meter"), h("span", { class: "v2m-status" }),
        h("span", { class: "spacer" }), h("button", { class: "btn", onclick: importVoice, disabled: !!vz.rec }, "Use a file…")))));
    renderStatus();
    if (!Mic.stream) Mic.open().catch(() => {});

    // 2 · check
    const cv = h("canvas", { class: "v2m-view" });
    const t = vz.take, n = beat ? vz.hits.filter((x) => x.cls !== "off").length : vz.notes.filter((x) => !x.off).length;
    let summary = "Nothing recorded yet.";
    if (t) {
      if (beat) { const c = {}; for (const x of vz.hits) if (x.cls !== "off") c[x.cls] = (c[x.cls] || 0) + 1; summary = n ? `${n} hits: ` + V2M.CLASSES.filter((k) => c[k]).map((k) => `${c[k]} ${V2M.LABEL[k].toLowerCase()}`).join(", ") + "." : "No hits found. Try again a little louder, or raise the sensitivity."; }
      else summary = n ? `${n} notes${vz.key ? `, sounds like ${KEYS[vz.key.root]} ${vz.key.mode}` : ""}.` : "No clear notes found. Hum a little louder and hold each note.";
    }
    const tools = [];
    if (beat) {
      const sl = h("input", { type: "range", min: 0, max: 1, step: 0.05, value: VZ.sens, "aria-label": "Sensitivity" });
      sl.addEventListener("change", () => { VZ.sens = +sl.value; vzSave(); if (vz.take) { analyse(); WM.render("voice"); } });
      tools.push(h("label", { class: "row nowrap v2m-field" }, h("span", { class: "muted" }, "Sensitivity"), sl),
        sel("Timing", VZ.grid, [[1, "Snap to 1/16"], [2, "Snap to 1/8"], [0, "Keep my feel (notes)"]], (v) => { VZ.grid = +v; vzSave(); }));
    } else {
      tools.push(sel("Timing", VZ.q, [[0.25, "Snap to 1/16"], [0.5, "Snap to 1/8"], [0, "Keep my feel"]], (v) => { VZ.q = +v; vzSave(); }),
        sel("Scale", VZ.scale, [["off", "Any note"], ["major", "Major"], ["minor", "Minor"], ["hijaz", "Hijaz"], ["pent", "Minor pentatonic"]], (v) => { VZ.scale = v; vzSave(); WM.render("voice"); }),
        VZ.scale !== "off" ? sel("Key", VZ.root, [["auto", vz.key ? `Auto (${KEYS[vz.key.root]})` : "Auto"], ...KEYS.map((k, i) => [i, k])], (v) => { VZ.root = v; vzSave(); WM.render("voice"); }) : null,
        sel("Octave", VZ.octave, [[-2, "−2"], [-1, "−1"], [0, "As sung"], [1, "+1"], [2, "+2"]], (v) => { VZ.octave = +v; vzSave(); WM.render("voice"); }));
    }
    b.append(h("div", { class: "rstep" }, h("span", { class: "rnum" }, "2"), h("div", { class: "grow col" },
      h("div", { class: "row" }, h("b", {}, "Check"), h("span", { class: "muted" }, summary), h("span", { class: "spacer" }), t ? h("button", { class: "btn sm", onclick: playTake }, "▶ Listen to the take") : null),
      cv, t ? h("small", { class: "muted" }, beat ? "Click a hit to change it: kick → snare → hat → open hat → ignore." : "Click a note to leave it out or bring it back.") : null,
      h("div", { class: "row" }, ...tools))));
    requestAnimationFrame(() => drawView(cv));
    cv.addEventListener("click", (e) => clickView(cv, e));

    // 3 · sounds and add
    const soundSel = beat
      ? sel("Sounds", VZ.kit, Object.entries(V2M_KITS), (v) => { VZ.kit = v; vzSave(); })
      : sel("Sound", VZ.inst, V2M_INST.map((o) => [o.k, o.label]), (v) => { VZ.inst = v; vzSave(); });
    b.append(h("div", { class: "rstep" }, h("span", { class: "rnum" }, "3"), h("div", { class: "grow col" },
      h("b", {}, "Add to the song"),
      h("div", { class: "row" }, soundSel, h("span", { class: "spacer" }), h("button", { class: "btn primary", disabled: !t || !n, onclick: (e) => addVoiceToSong(e.currentTarget) }, "Add as a new pattern")),
      h("small", { class: "muted" }, beat ? "Each sound gets its own channel, and the beat lands in a new pattern in the channel rack." : "The melody lands in a new pattern; the piano roll opens so you can fix any note."))));
  }

  /* the take, the grid and what was found */
  function viewGeom(cv) {
    const t = vz.take, w = cv.clientWidth, hh = cv.clientHeight;
    const dur = t ? t.x.length / t.sr : 1, start = t ? Math.max(0, Math.min(t.zero, dur) - 0.25) : 0;
    return { w, hh, start, dur, X: (s) => ((s - start) / Math.max(0.1, dur - start)) * w };
  }
  function drawView(cv) {
    const { w, hh, start, dur, X } = viewGeom(cv); if (!w) return;
    const g = fitCanvas(cv, w, hh), t = vz.take;
    g.fillStyle = "#0B0D11"; g.fillRect(0, 0, w, hh);
    if (!t) { g.fillStyle = "#ffffff55"; g.font = "13px system-ui"; g.textAlign = "center"; g.fillText(vz.rec ? "Recording…" : "Your take will show here", w / 2, hh / 2); return; }
    // beat grid from the downbeat
    const spb = 60 / S.d.bpm, sg = sig(S.d);
    for (let k = 0; ; k++) { const s = t.zero + k * spb; if (s > dur) break; const x = X(s); g.fillStyle = k % sg === 0 ? "#ffffff30" : "#ffffff10"; g.fillRect(x, 0, 1, hh); if (k % sg === 0) { g.fillStyle = "#ffffff55"; g.font = "10px system-ui"; g.textAlign = "left"; g.fillText(String(k / sg + 1), x + 3, 11); } }
    // waveform
    const a = Math.round(start * t.sr), per = Math.max(1, Math.floor((t.x.length - a) / w));
    g.fillStyle = VZ.mode === "beat" ? "#ffffff40" : "#ffffff22";
    for (let px = 0; px < w; px++) { let mn = 0, mx = 0; for (let i = a + px * per; i < a + (px + 1) * per && i < t.x.length; i++) { const v = t.x[i]; if (v < mn) mn = v; if (v > mx) mx = v; } g.fillRect(px, hh / 2 - mx * hh * 0.45, 1, Math.max(1, (mx - mn) * hh * 0.45)); }
    if (VZ.mode === "beat") {
      for (const x of vz.hits) {
        const px = X(x.t), off = x.cls === "off", c = off ? "#777" : V2M.COLOR[x.cls];
        g.fillStyle = c; g.globalAlpha = off ? 0.5 : 1; g.fillRect(px - 1, 16, 2, hh - 16);
        g.beginPath(); g.arc(px, 24, 9, 0, Math.PI * 2); g.fill();
        g.fillStyle = "#0B0D11"; g.font = "bold 10px system-ui"; g.textAlign = "center"; g.fillText(off ? "×" : V2M.SHORT[x.cls], px, 28);
        g.globalAlpha = 1;
      }
    } else {
      const live = vz.notes.filter((n) => !n.off), ps = (live.length ? live : vz.notes).map((n) => n.midi), lo = Math.min(...ps, 60) - 2, hi = Math.max(...ps, 60) + 2;
      const Y = (m) => hh - 8 - ((m - lo) / Math.max(1, hi - lo)) * (hh - 26);
      const root = notesRoot();
      for (const n of vz.notes) {
        const p = V2M.snap(n.midi, root, VZ.scale) + 12 * VZ.octave, x0 = X(n.t), x1 = Math.max(x0 + 3, X(n.t + n.dur)), y = Y(n.midi);
        g.globalAlpha = n.off ? 0.3 : 1; g.fillStyle = n.off ? "#777" : "#FF8A3D";
        g.fillRect(x0, y - 4, x1 - x0, 8);
        g.fillStyle = "#fff"; g.font = "10px system-ui"; g.textAlign = "left"; g.fillText(noteName(p), x0, y - 7);
        g.globalAlpha = 1;
      }
    }
  }
  function notesRoot() { return VZ.root === "auto" ? (vz.key?.root ?? 0) : +VZ.root; }
  function clickView(cv, e) {
    if (!vz.take) return;
    const r = cv.getBoundingClientRect(), px = e.clientX - r.left, { X } = viewGeom(cv);
    if (VZ.mode === "beat") {
      let best = null, bd = 12; for (const x of vz.hits) { const d = Math.abs(X(x.t) - px); if (d < bd) { bd = d; best = x; } }
      if (!best) return;
      const order = [...V2M.CLASSES, "off"]; best.cls = order[(order.indexOf(best.cls) + 1) % order.length];
    } else {
      const n = vz.notes.find((q) => px >= X(q.t) - 3 && px <= X(q.t + q.dur) + 3); if (!n) return; n.off = !n.off;
    }
    WM.render("voice");
  }

  async function uploadWav(data, sr, name) {
    const blob = new Blob([encodeWav([data, data], sr, 24)], { type: "audio/wav" });
    const fd = new FormData(); fd.append("file", blob, name + ".wav");
    return (await api("POST", "/api/media/upload", null, fd)).src;
  }
  function voicePatternName(base) { let i = 1; while (S.d.patterns.some((p) => p.name === `${base} ${i}`)) i++; return `${base} ${i}`; }

  async function addVoiceToSong(btn) {
    const t = vz.take; if (!t) return;
    btn.disabled = true;
    try {
      const sg = sig(S.d), beats = takeBeats();
      if (VZ.mode === "beat") {
        const used = V2M.CLASSES.filter((c) => vz.hits.some((x) => x.cls === c));
        const ids = {}, stamp = new Date().toTimeString().slice(0, 8).replace(/:/g, "");
        if (VZ.kit === "own") {
          const kit = V2M.kitFromTake(t.x, t.sr, vz.hits);
          for (const c of used) { const src = await uploadWav(kit[c], t.sr, `Beatbox ${V2M.LABEL[c]} ${stamp}`); ids[c] = addChannel({ type: "sampler", sample: src, name: `My ${V2M.LABEL[c]}` }); }
        } else {
          if (!Browser.packs.length) await Browser.load();
          for (const c of used) {
            const role = VZ.kit === "Tunisian" ? V2M_TUNIS[c] : V2M_ROLE[c];
            const f = findPackSample(role, VZ.kit) || findPackSample(V2M_ROLE[c], VZ.kit);
            ids[c] = addChannel({ type: "sampler", sample: f || "", name: V2M.LABEL[c] });
          }
        }
        const rows = VZ.grid ? V2M.toSteps(vz.hits, S.d.bpm, t.zero, beats / sg, sg, VZ.grid) : V2M.toDrumNotes(vz.hits, S.d.bpm, t.zero, beats);
        edit((d) => {
          const p = { id: uid(), name: voicePatternName("Beatbox"), color: "#FF8A3D", data: {}, bars: beats / sg };
          for (const c of used) p.data[ids[c]] = VZ.grid ? { steps: rows[c] || new Array(beats * 4).fill(false), notes: [] } : { steps: [], notes: (rows[c] || []).map((q) => ({ id: uid(), ...q })) };
          d.patterns.push(p); d.current_pattern = p.id;
        });
        if (!WM.isOpen("rack")) openRack();
        toast(`Your beat is in a new pattern with ${used.length} sound${used.length > 1 ? "s" : ""}. Press Space to hear it.`);
      } else {
        const notes = V2M.toNotes(vz.notes, S.d.bpm, t.zero, { q: VZ.q, scale: VZ.scale, root: notesRoot(), octave: VZ.octave, maxBeats: beats });
        let id;
        if (VZ.inst === "voice") {
          const v = V2M.voiceFromTake(t.x, t.sr, vz.notes);
          if (!v) throw new Error("No note was held long enough to make a voice sampler. Pick an instrument instead.");
          const src = await uploadWav(v.data, t.sr, `My voice ${noteName(v.root)}`);
          id = addChannel({ type: "sampler", sample: src, name: "My Voice", preset: "Melodic sample" });
          edit((d) => { const ch = d.channels.find((c) => c.id === id); ch.root = v.root; ch.params = { ...resolveParams("sampler", "Melodic sample", {}), fine: v.fine, cut: 1 }; });
        } else {
          const [synth, preset] = VZ.inst.split("|");
          id = addChannel({ type: "synth", synth, preset, name: preset });
        }
        edit((d) => {
          const p = { id: uid(), name: voicePatternName("Melody"), color: "#FF8A3D", data: {}, bars: beats / sg };
          p.data[id] = { steps: [], notes: notes.map((q) => ({ id: uid(), ...q })) };
          d.patterns.push(p); d.current_pattern = p.id;
        });
        selectChannel(id); openPiano();
        toast(`${notes.length} notes added in a new pattern. Fix any note in the piano roll, then press Space.`);
      }
    } catch (e) { toast(e.message, true); }
    btn.disabled = false;
  }
}

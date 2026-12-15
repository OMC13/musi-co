/* AudioWorklet processors used by Musi-Co's built-in instruments and effects. */

// Karplus-Strong plucked string, polyphonic. Notes arrive as messages (live) or processorOptions (offline).
class KarplusProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    this.voices = [];
    this.pending = (options.processorOptions && options.processorOptions.notes) ? options.processorOptions.notes.slice() : [];
    this.pending.sort((a, b) => a.when - b.when);
    this.port.onmessage = (e) => {
      const m = e.data;
      if (m.type === "note") { this.pending.push(m); this.pending.sort((a, b) => a.when - b.when); }
      else if (m.type === "off") { for (const v of this.voices) if (v.p === m.p && !v.relFrame) v.relFrame = Math.round(m.when * sampleRate); }
      else if (m.type === "alloff") { this.voices = []; this.pending = []; }
    };
  }
  voice(m) {
    const N = Math.max(2, Math.round(sampleRate / m.freq));
    const buf = new Float32Array(N);
    const a = Math.min(0.99, Math.max(0.01, m.bright));
    let y = 0;
    for (let i = 0; i < N; i++) { const x = Math.random() * 2 - 1; y = y + a * (x - y); buf[i] = y * m.vel; }
    return { buf, N, idx: 0, p: m.p, start: Math.round(m.when * sampleRate), relFrame: m.dur ? Math.round((m.when + m.dur) * sampleRate) : 0,
             decay: m.decay, gain: 1, pan: m.pan || 0 };
  }
  process(inputs, outputs) {
    const out = outputs[0];
    const L = out[0], R = out[1] || out[0];
    const f0 = currentFrame, n = L.length;
    while (this.pending.length && Math.round(this.pending[0].when * sampleRate) < f0 + n) this.voices.push(this.voice(this.pending.shift()));
    for (const v of this.voices) {
      for (let i = 0; i < n; i++) {
        const f = f0 + i;
        if (f < v.start) continue;
        const j = v.idx, k = j + 1 === v.N ? 0 : j + 1;
        const s = v.buf[j];
        v.buf[j] = (s + v.buf[k]) * 0.5 * v.decay;
        v.idx = k;
        if (v.relFrame && f >= v.relFrame) v.gain *= 0.9985;
        const o = s * v.gain;
        L[i] += o * (1 - Math.max(0, v.pan));
        if (R !== L) R[i] += o * (1 + Math.min(0, v.pan));
      }
    }
    this.voices = this.voices.filter((v) => v.gain > 0.0005 && (f0 - v.start) < sampleRate * 12);
    return true;
  }
}
registerProcessor("karplus", KarplusProcessor);

// Sidechain ducker: input 0 = signal, input 1 = trigger (e.g. the vocal). Lowers input 0 while input 1 is loud.
class DuckerProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [{ name: "amount", defaultValue: 6 }, { name: "attack", defaultValue: 0.01 }, { name: "release", defaultValue: 0.25 }];
  }
  constructor() { super(); this.env = 0; this.peak = 0.25; }
  process(inputs, outputs, params) {
    const main = inputs[0], sc = inputs[1], out = outputs[0];
    const n = out[0].length;
    const amt = params.amount[0];
    const a = Math.exp(-1 / (sampleRate * Math.max(0.0005, params.attack[0])));
    const r = Math.exp(-1 / (sampleRate * Math.max(0.005, params.release[0])));
    for (let i = 0; i < n; i++) {
      let s = 0;
      if (sc && sc.length) for (let c = 0; c < sc.length; c++) s = Math.max(s, Math.abs(sc[c][i]));
      const k = s > this.env ? a : r;
      this.env = k * this.env + (1 - k) * s;
      this.peak = Math.max(this.peak * 0.99999, this.env);
      const depth = Math.min(1, this.env / Math.max(0.05, this.peak));
      const g = Math.pow(10, (-amt * depth) / 20);
      for (let c = 0; c < out.length; c++) {
        const src = main && main.length ? (main[c] || main[0]) : null;
        out[c][i] = src ? src[i] * g : 0;
      }
    }
    return true;
  }
}
registerProcessor("ducker", DuckerProcessor);

// Taps the master output and posts interleaved stereo blocks (used by the ASIO output bridge).
class TapProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.size = 1024; this.n = 0; this.buf = new Float32Array(8192 * 2);
    this.port.onmessage = (e) => { if (e.data && e.data.size) { this.size = Math.min(8192, e.data.size); this.n = 0; } };
  }
  process(inputs) {
    const inp = inputs[0];
    if (!inp || !inp.length) return true;
    const L = inp[0], R = inp[1] || inp[0];
    for (let i = 0; i < L.length; i++) {
      this.buf[this.n * 2] = L[i]; this.buf[this.n * 2 + 1] = R[i];
      if (++this.n >= this.size) { this.port.postMessage(this.buf.slice(0, this.size * 2)); this.n = 0; }
    }
    return true;
  }
}
registerProcessor("tap", TapProcessor);

/* Voice live: listens to the microphone and reports, as they happen,
   - beatbox hits: the moment a hit starts, then 6 or 12 ms later its sound (13 bands, brightness, noisiness, loudness),
   - the sung or hummed pitch every 5 ms (YIN, de Cheveigné & Kawahara 2002).
   Both ignore the room: they follow the background noise and only react to what stands out from it.
   Deciding what a hit is and which note to play happens in the page (voicelive.js). */
const VL_EDGES = [40, 90, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 14000, 20000];
class VoiceLiveProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.mode = "off"; this.sens = 0.5; this.gate = 0.5; this.fastResp = false; this.training = false; this.minPeak = 0;
    const sr = sampleRate;
    // beatbox
    this.ring = new Float32Array(16384); this.total = 0;
    this.fast = 0; this.slow = 0; this.noise = 0.002; this.armed = true; this.hitPeak = 0; this.last = -1e9; this.pending = null;
    this.relF = Math.exp(-1 / (0.004 * sr)); this.attS = 1 - Math.exp(-1 / (0.02 * sr));
    this.nUp = 1 - Math.exp(-1 / (1.5 * sr)); this.nDown = 1 - Math.exp(-1 / (0.15 * sr));
    this.afterAcc = Math.round(0.012 * sr); this.afterFast = Math.round(0.006 * sr);
    this.wins = {}; this.re = new Float32Array(1024); this.im = new Float32Array(1024);
    // pitch: low-pass, decimate to about 16 kHz
    this.D = Math.max(1, Math.round(sr / 16000)); this.dsr = sr / this.D;
    this.lp = [0, 0, 0, 0]; this.lpc = VoiceLiveProcessor.lowpass(Math.min(0.45 * this.dsr, 4000) / sr);
    this.dw = 400; this.tauMax = Math.round(this.dsr / 65); this.dring = new Float32Array(2048); this.dn = 0; this.dc = 0;
    this.hop = Math.round(this.dsr * 0.005); this.since = 0; this.d = new Float32Array(this.tauMax + 2); this.frame = new Float32Array(this.dw + this.tauMax + 2);
    this.pnoise = 0.001;
    this.port.onmessage = (e) => {
      const m = e.data || {};
      if (m.mode) this.mode = m.mode;
      if (m.sens != null) this.sens = m.sens;
      if (m.gate != null) this.gate = m.gate;
      if (m.fast != null) this.fastResp = !!m.fast;
      if (m.training != null) this.training = !!m.training;
      if (m.minPeak != null) this.minPeak = m.minPeak;
    };
  }
  static lowpass(fc) { // biquad, Butterworth
    const w = 2 * Math.PI * fc, c = Math.cos(w), s = Math.sin(w) / Math.SQRT2, a0 = 1 + s;
    return { b0: (1 - c) / 2 / a0, b1: (1 - c) / a0, b2: (1 - c) / 2 / a0, a1: (-2 * c) / a0, a2: (1 - s) / a0 };
  }
  static fft(re, im) {
    const n = re.length;
    for (let i = 1, j = 0; i < n; i++) { let b = n >> 1; for (; j & b; b >>= 1) j ^= b; j ^= b; if (i < j) { let t = re[i]; re[i] = re[j]; re[j] = t; t = im[i]; im[i] = im[j]; im[j] = t; } }
    for (let len = 2; len <= n; len <<= 1) {
      const a = (-2 * Math.PI) / len, wr = Math.cos(a), wi = Math.sin(a);
      for (let i = 0; i < n; i += len) { let cr = 1, ci = 0; for (let k = 0; k < len / 2; k++) { const u = i + k, v = u + len / 2, tr = re[v] * cr - im[v] * ci, ti = re[v] * ci + im[v] * cr; re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; const nr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = nr; } }
    }
  }
  win(N) { if (!this.wins[N]) { const w = new Float32Array(N); for (let i = 0; i < N; i++) w[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (N - 1)); this.wins[N] = w; } return this.wins[N]; }
  spectrum(start, N) { // power spectrum of N samples starting at absolute sample `start`
    const R = this.ring, L = R.length, w = this.win(N), re = this.re.subarray(0, N), im = this.im.subarray(0, N);
    for (let i = 0; i < N; i++) { re[i] = R[(((start + i) % L) + L) % L] * w[i]; im[i] = 0; }
    VoiceLiveProcessor.fft(re, im);
    const P = new Float32Array(N / 2); for (let k = 0; k < N / 2; k++) P[k] = re[k] * re[k] + im[k] * im[k];
    return P;
  }
  /* what the hit sounds like in the `after` samples after onset `o`, minus the sound of the room just before it */
  features(o, after) {
    const sr = sampleRate, L = this.ring.length;
    const N = after >= 0.01 * sr ? 1024 : 512, end = o + after;
    const P = this.spectrum(end - N, N), B = this.spectrum(o - N - 32, N);
    const bands = new Array(VL_EDGES.length - 1).fill(0);
    let tot = 0, cen = 0, lsum = 0, cnt = 0;
    for (let k = 1; k < N / 2; k++) {
      const p = Math.max(0, P[k] - B[k]), f = (k * sr) / N;
      tot += p; cen += p * f;
      if (f >= 200) { lsum += Math.log(p + 1e-12); cnt++; }
      for (let b = 0; b < bands.length; b++) if (f < VL_EDGES[b + 1]) { if (f >= VL_EDGES[b] || b === 0) bands[b] += p; break; }
    }
    tot = tot || 1e-12;
    for (let b = 0; b < bands.length; b++) bands[b] /= tot;
    let low = 0, lmid = 0, mid = 0, high = 0;
    for (let b = 0; b < bands.length; b++) { const f = VL_EDGES[b]; if (f < 250) low += bands[b]; else if (f < 1000) lmid += bands[b]; else if (f < 4000) mid += bands[b]; else high += bands[b]; }
    let peak = 0, z = 0, prev = 0, at = 0;
    for (let i = 0; i < after; i++) { const v = this.ring[(o + i) % L], a = Math.abs(v); if (a > peak) { peak = a; at = i; } if (i && (v >= 0) !== (prev >= 0)) z++; prev = v; }
    const flat = cnt ? Math.exp(lsum / cnt) / (tot / (N / 2) + 1e-12) : 0;
    return { bands, low, lmid, mid, high, cen: cen / tot, zcr: z / after, flat: Math.min(1, flat), rise: at / after, peak, ms: Math.round((after / sr) * 1000) };
  }
  beat(x) {
    const sr = sampleRate, R = this.ring, L = R.length;
    // sensitivity 0: only loud, clear hits; 1: soft ones too. Always well above the room's own noise.
    const s = this.sens, ratio = 3.2 - 1.6 * s, refr = Math.round(0.06 * sr);
    let floor = Math.max(0.2 * Math.pow(0.05, s), this.noise * (6 - 3 * s));
    if (this.minPeak && !this.training) floor = Math.max(floor, this.minPeak * (1.5 - 1.2 * s));
    const after = this.training ? this.afterAcc : this.fastResp ? this.afterFast : this.afterAcc;
    for (let i = 0; i < x.length; i++) {
      const v = x[i], a = Math.abs(v), n = this.total + i;
      R[n % L] = v;
      this.fast = Math.max(a, this.fast * this.relF);
      this.slow += (this.fast - this.slow) * this.attS;
      if (this.armed && !this.pending && n - this.last > 0.3 * sr) this.noise += (this.fast - this.noise) * (this.fast < this.noise ? this.nDown : this.nUp);
      if (!this.armed) { this.hitPeak = Math.max(this.hitPeak, this.fast); if (this.fast < 0.55 * this.hitPeak || n - this.last > 0.6 * sr) this.armed = true; }
      if (this.armed && !this.pending && n > 0.08 * sr && n - this.last > refr && this.fast > floor && this.fast > ratio * (this.slow + 1e-4)) {
        this.armed = false; this.last = n; this.hitPeak = this.fast;
        this.pending = { o: n, t: currentTime + i / sr, after };
        this.port.postMessage({ type: "onset", t: this.pending.t });
      }
      if (this.pending && n - this.pending.o >= this.pending.after) {
        const p = this.pending, f = this.features(p.o, p.after);
        // when learning, also measure the hit the fast way, so either response setting can use the training
        const msg = { type: "hit", t: p.t, f, at: currentTime };
        if (this.training) msg.fFast = this.features(p.o, this.afterFast);
        this.port.postMessage(msg);
        this.pending = null;
      }
    }
  }
  pitch(x) {
    const c = this.lpc, s = this.lp, dr = this.dring, DL = dr.length;
    for (let i = 0; i < x.length; i++) {
      const y = c.b0 * x[i] + c.b1 * s[0] + c.b2 * s[1] - c.a1 * s[2] - c.a2 * s[3];
      s[1] = s[0]; s[0] = x[i]; s[3] = s[2]; s[2] = y;
      if (++this.dc < this.D) continue;
      this.dc = 0; dr[this.dn++ % DL] = y;
      if (++this.since < this.hop || this.dn < this.dw + this.tauMax) continue;
      this.since = 0; this.yin();
    }
  }
  yin() {
    const W = this.dw, T = this.tauMax, F = this.frame, dr = this.dring, DL = dr.length, start = this.dn - (W + T);
    for (let i = 0; i < W + T; i++) F[i] = dr[(start + i) % DL];
    let e = 0; for (let i = T; i < W + T; i++) e += F[i] * F[i];
    const rms = Math.sqrt(e / W), t = currentTime;
    // noise gate: a fixed level from the slider, and always clearly above the room's own noise
    const gate = Math.max(0.03 * Math.pow(0.06, this.gate), this.pnoise * (5 - 2.5 * this.gate));
    if (rms < gate) {
      this.pnoise += (rms - this.pnoise) * (rms < this.pnoise ? 0.2 : 0.004);
      this.port.postMessage({ type: "pitch", t, f: 0, conf: 0, rms, gate }); return;
    }
    const d = this.d; d[0] = 1; let run = 0, best = -1, bv = 1;
    const tmin = Math.round(this.dsr / 1100);
    for (let tau = 1; tau <= T; tau++) {
      let sum = 0; for (let i = 0; i < W; i++) { const df = F[i] - F[i + tau]; sum += df * df; }
      run += sum; d[tau] = run > 0 ? (sum * tau) / run : 1;
    }
    for (let tau = tmin; tau < T; tau++) {
      if (d[tau] < 0.12) { while (tau + 1 < T && d[tau + 1] < d[tau]) tau++; best = tau; bv = d[tau]; break; }
      if (d[tau] < bv) { bv = d[tau]; best = tau; }
    }
    if (best < 1 || bv > 0.3) { this.port.postMessage({ type: "pitch", t, f: 0, conf: 1 - bv, rms, gate }); return; }
    const a = d[best - 1], b = d[best], cc = d[best + 1] ?? b, den = a - 2 * b + cc;
    const tau = best + (den ? (0.5 * (a - cc)) / den : 0);
    this.port.postMessage({ type: "pitch", t, f: this.dsr / tau, conf: 1 - bv, rms, gate });
  }
  process(inputs) {
    const inp = inputs[0];
    if (!inp || !inp.length || this.mode === "off") return true;
    const L = inp[0], R = inp[1] || inp[0], n = L.length, x = new Float32Array(n);
    for (let i = 0; i < n; i++) x[i] = (L[i] + R[i]) * 0.5;
    if (this.mode === "beat") this.beat(x); else this.pitch(x);
    this.total += n;
    return true;
  }
}
registerProcessor("voicelive", VoiceLiveProcessor);

// ---------------------------------------------------------------------------
// Pitch correction (autotune) and plain pitch shifting.
// The pitch is found with YIN on a half-rate copy of the input; the shift uses two
// crossfading read heads on a delay line, so it adds no lookahead and works live.
const AT_SCALES = {
  chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10],
  harmonic: [0, 2, 3, 5, 7, 8, 11], hijaz: [0, 1, 4, 5, 7, 8, 10], majpenta: [0, 2, 4, 7, 9], minpenta: [0, 3, 5, 7, 10], blues: [0, 3, 5, 6, 7, 10],
  dorian: [0, 2, 3, 5, 7, 9, 10],
};
class AutotuneProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [{ name: "key", defaultValue: 0 }, { name: "speed", defaultValue: 0.03 }, { name: "mix", defaultValue: 1 }, { name: "shift", defaultValue: 0 }, { name: "correct", defaultValue: 1 }, { name: "humanize", defaultValue: 0 }];
  }
  constructor(o) {
    super();
    this.scale = (o.processorOptions && o.processorOptions.scale) || "chromatic";
    this.port.onmessage = (e) => { if (e.data && e.data.scale) this.scale = e.data.scale; };
    this.N = 16384; this.buf = [new Float32Array(this.N), new Float32Array(this.N)]; this.w = 0;
    this.Jn = Math.round(sampleRate * 0.03); this.P = 0; this.Pat = 0; this.t = 0; this.h = [{ d: 2, J: this.Jn }, { d: 2 + this.Jn / 2, J: this.Jn }];
    // analysis at half rate
    this.A = 1024; this.ab = new Float32Array(this.A); this.aw = 0; this.half = 0; this.hop = 0;
    this.W = 384; this.maxLag = Math.floor(sampleRate / 2 / 75); this.minLag = Math.floor(sampleRate / 2 / 1100);
    this.d = new Float32Array(this.maxLag + 2); this.cm = new Float32Array(this.maxLag + 2);
    this.cur = 0; this.target = 0; this.unvoiced = 0; this.lastNote = null; this.filled = 0;
  }
  detect() {
    const W = this.W, A = this.A, ab = this.ab, start = (this.aw - W - this.maxLag + A) % A, d = this.d, cm = this.cm;
    let e = 0;
    for (let i = 0; i < W; i++) { const x = ab[(start + i) % A]; e += x * x; }
    if (e / W < 1e-5) return null;
    for (let lag = 1; lag <= this.maxLag; lag++) {
      let s = 0;
      for (let i = 0; i < W; i++) { const x = ab[(start + i) % A] - ab[(start + i + lag) % A]; s += x * x; }
      d[lag] = s;
    }
    let run = 0; cm[0] = 1;
    for (let lag = 1; lag <= this.maxLag; lag++) { run += d[lag]; cm[lag] = run ? (d[lag] * lag) / run : 1; }
    for (let lag = this.minLag; lag < this.maxLag; lag++) {
      if (cm[lag] < 0.2) {
        while (lag + 1 < this.maxLag && cm[lag + 1] < cm[lag]) lag++;
        const a = cm[lag - 1], b = cm[lag], c = cm[lag + 1], den = a + c - 2 * b, sh = den ? (a - c) / (2 * den) : 0;
        return (sampleRate / 2) / (lag + sh);
      }
    }
    return null;
  }
  nearest(m, key) {
    const sc = AT_SCALES[this.scale] || AT_SCALES.chromatic;
    let best = Math.round(m), bd = 99;
    for (let o = -1; o <= 1; o++) for (const iv of sc) {
      const base = Math.floor((m - key) / 12) * 12 + key + iv + o * 12, dd = Math.abs(base - m);
      if (dd < bd) { bd = dd; best = base; }
    }
    // a little stickiness so a note held between two scale notes doesn't flip back and forth
    if (this.lastNote !== null && Math.abs(m - this.lastNote) < 0.58 && sc.includes((((this.lastNote - key) % 12) + 12) % 12)) return this.lastNote;
    return (this.lastNote = best);
  }
  process(inputs, outputs, params) {
    const inp = inputs[0], out = outputs[0], n = out[0].length;
    if (!inp || !inp.length) { for (const o of out) o.fill(0); return true; }
    const key = Math.round(params.key[0]) % 12, speed = Math.max(0.0005, params.speed[0]), mix = params.mix[0], fixed = params.shift[0], correct = params.correct[0] >= 0.5;
    const hum = params.humanize[0];
    const N = this.N;
    // smoothing per sample toward the target shift
    const k = 1 - Math.exp(-1 / (sampleRate * speed));
    for (let i = 0; i < n; i++) {
      const xl = inp[0][i], xr = (inp[1] || inp[0])[i];
      this.buf[0][this.w] = xl; this.buf[1][this.w] = xr;
      {
        this.half += (xl + xr) * 0.25;
        if ((this.w & 1) === 1) { this.ab[this.aw] = this.half; this.aw = (this.aw + 1) % this.A; this.half = 0; this.filled++; if (++this.hop >= 192 && this.filled > this.W + this.maxLag + 4) { this.hop = 0; this.analyse(key, hum, correct); } }
      }
      this.cur += ((correct ? this.target : 0) - this.cur) * k;
      const ratio = Math.pow(2, (this.cur + fixed) / 12), step = 1 - ratio;
      // each read head drifts through the delay line and jumps back by a whole number of
      // periods of the sung note, so the jump lands in phase and the pitch stays exact
      let gs = 0; const gv = [0, 0];
      for (let j = 0; j < 2; j++) {
        const hd = this.h[j];
        hd.d += step;
        if (hd.d < 2 || hd.d > 2 + hd.J) {
          // restart half a window away from the other head, a whole number of periods apart, so both stay in phase
          const J = this.jump(), o = this.h[1 - j];
          hd.d = Math.max(2, Math.min(2 + J, o.d + (hd.d < 2 ? J / 2 : -J / 2))); hd.J = J;
        }
        gv[j] = Math.sin((Math.PI * (hd.d - 2)) / hd.J) ** 2; gs += gv[j];
      }
      const norm = 1 / Math.max(0.35, gs);
      for (let c = 0; c < out.length; c++) {
        const b = this.buf[c < 2 ? c : 0];
        const wet = (this.read(b, this.h[0].d) * gv[0] + this.read(b, this.h[1].d) * gv[1]) * norm;
        const dry = c === 0 ? xl : xr;
        out[c][i] = dry * (1 - mix) + wet * mix;
      }
      this.t++;
      this.w = (this.w + 1) % N;
    }
    return true;
  }
  jump() { return this.P && this.t - this.Pat < sampleRate * 0.15 ? 2 * Math.max(1, Math.round(this.Jn / (2 * this.P))) * this.P : this.Jn; }
  read(b, dly) {
    let pos = this.w - dly; while (pos < 0) pos += this.N;
    const i0 = Math.floor(pos), f = pos - i0, i1 = (i0 + 1) % this.N;
    return b[i0] * (1 - f) + b[i1] * f;
  }
  analyse(key, hum, correct) {
    const f = this.detect();
    if (!f) { if (++this.unvoiced > 8) { this.target *= 0.8; this.lastNote = null; } return; }
    this.unvoiced = 0; this.P = sampleRate / f; this.Pat = this.t;
    if (!correct) return;
    const m = 69 + 12 * Math.log2(f / 440), t = this.nearest(m, key);
    let shift = t - m;
    // humanize lets small wobbles through, so held notes sound less robotic
    if (hum > 0 && Math.abs(shift) < 0.25 * hum) shift *= 1 - hum;
    this.target = Math.max(-12, Math.min(12, shift));
    this.port.postMessage({ hz: f, note: t });
  }
}
registerProcessor("autotune", AutotuneProcessor);

// Noise gate: closes below the threshold, with hold, and a range that sets how far it closes.
class GateProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() { return [{ name: "threshold", defaultValue: -45 }, { name: "range", defaultValue: 40 }, { name: "attack", defaultValue: 0.002 }, { name: "hold", defaultValue: 0.05 }, { name: "release", defaultValue: 0.12 }]; }
  constructor() { super(); this.env = 0; this.g = 0; this.held = 0; }
  process(inputs, outputs, P) {
    const inp = inputs[0], out = outputs[0], n = out[0].length;
    if (!inp || !inp.length) { for (const o of out) o.fill(0); return true; }
    const th = Math.pow(10, P.threshold[0] / 20), floor = Math.pow(10, -P.range[0] / 20);
    const a = 1 - Math.exp(-1 / (sampleRate * Math.max(0.0002, P.attack[0]))), r = 1 - Math.exp(-1 / (sampleRate * Math.max(0.005, P.release[0])));
    const det = 1 - Math.exp(-1 / (sampleRate * 0.002)), holdN = P.hold[0] * sampleRate;
    for (let i = 0; i < n; i++) {
      let s = 0; for (let c = 0; c < inp.length; c++) s = Math.max(s, Math.abs(inp[c][i]));
      this.env += (s - this.env) * (s > this.env ? det : det * 0.1);
      let open = this.env > th;
      if (open) this.held = holdN; else if (this.held > 0) { this.held--; open = true; }
      const tgt = open ? 1 : floor;
      this.g += (tgt - this.g) * (tgt > this.g ? a : r);
      for (let c = 0; c < out.length; c++) out[c][i] = (inp[c] || inp[0])[i] * this.g;
    }
    return true;
  }
}
registerProcessor("gate", GateProcessor);

// De-esser: turns down only the highs when they get loud (harsh s and t sounds).
class DeesserProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() { return [{ name: "freq", defaultValue: 6000 }, { name: "threshold", defaultValue: -28 }, { name: "amount", defaultValue: 10 }]; }
  constructor() { super(); this.z = [[0, 0, 0, 0], [0, 0, 0, 0]]; this.env = 0; this.fq = 0; this.c = null; }
  coeffs(f) {
    const w = (2 * Math.PI * Math.min(f, sampleRate * 0.45)) / sampleRate, cs = Math.cos(w), al = Math.sin(w) / (2 * 0.7071), a0 = 1 + al;
    return [(1 + cs) / 2 / a0, -(1 + cs) / a0, (1 + cs) / 2 / a0, (-2 * cs) / a0, (1 - al) / a0];
  }
  process(inputs, outputs, P) {
    const inp = inputs[0], out = outputs[0], n = out[0].length;
    if (!inp || !inp.length) { for (const o of out) o.fill(0); return true; }
    if (P.freq[0] !== this.fq) { this.fq = P.freq[0]; this.c = this.coeffs(this.fq); }
    const [b0, b1, b2, a1, a2] = this.c, th = Math.pow(10, P.threshold[0] / 20), maxCut = P.amount[0];
    const at = 1 - Math.exp(-1 / (sampleRate * 0.001)), rl = 1 - Math.exp(-1 / (sampleRate * 0.06));
    for (let i = 0; i < n; i++) {
      const hi = [0, 0];
      for (let c = 0; c < Math.min(2, out.length); c++) {
        const x = (inp[c] || inp[0])[i], z = this.z[c];
        const y = b0 * x + b1 * z[0] + b2 * z[1] - a1 * z[2] - a2 * z[3];
        z[1] = z[0]; z[0] = x; z[3] = z[2]; z[2] = y; hi[c] = y;
      }
      const s = Math.max(Math.abs(hi[0]), Math.abs(hi[1]));
      this.env += (s - this.env) * (s > this.env ? at : rl);
      const over = this.env > th ? 20 * Math.log10(this.env / th) : 0, cut = Math.min(maxCut, over * 0.8), g = Math.pow(10, -cut / 20);
      for (let c = 0; c < out.length; c++) { const x = (inp[c] || inp[0])[i], h = hi[c < 2 ? c : 0]; out[c][i] = x - h + h * g; }
    }
    return true;
  }
}
registerProcessor("deesser", DeesserProcessor);

// Lo-fi: fewer bits and a lower sample rate.
class LofiProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() { return [{ name: "bits", defaultValue: 8 }, { name: "rate", defaultValue: 11025 }, { name: "mix", defaultValue: 1 }]; }
  constructor() { super(); this.ph = 0; this.hold = [0, 0]; }
  process(inputs, outputs, P) {
    const inp = inputs[0], out = outputs[0], n = out[0].length;
    if (!inp || !inp.length) { for (const o of out) o.fill(0); return true; }
    const q = Math.pow(2, Math.max(1, P.bits[0]) - 1), step = Math.min(1, P.rate[0] / sampleRate), mix = P.mix[0];
    for (let i = 0; i < n; i++) {
      this.ph += step;
      if (this.ph >= 1) { this.ph -= 1; for (let c = 0; c < 2; c++) this.hold[c] = Math.round((inp[c] || inp[0])[i] * q) / q; }
      for (let c = 0; c < out.length; c++) { const x = (inp[c] || inp[0])[i]; out[c][i] = x * (1 - mix) + this.hold[c < 2 ? c : 0] * mix; }
    }
    return true;
  }
}
registerProcessor("lofi", LofiProcessor);

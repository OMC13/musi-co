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
   - beatbox hits: the moment a hit starts, then 12 ms later its sound (bands, brightness, noisiness, loudness),
   - the sung or hummed pitch every 5 ms (YIN, de Cheveigné & Kawahara 2002).
   Deciding what a hit is and which note to play happens in the page (voicelive.js). */
class VoiceLiveProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.mode = "off"; this.sens = 0.5; this.gate = 0.5;
    const sr = sampleRate;
    // beatbox
    this.ring = new Float32Array(8192); this.w = 0; this.total = 0;
    this.fast = 0; this.slow = 0; this.armed = true; this.hitPeak = 0; this.last = -1e9; this.pending = null;
    this.relF = Math.exp(-1 / (0.004 * sr)); this.attS = 1 - Math.exp(-1 / (0.02 * sr));
    this.after = Math.round(0.012 * sr); this.N = 512;
    this.win = new Float32Array(this.N); for (let i = 0; i < this.N; i++) this.win[i] = 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (this.N - 1));
    this.re = new Float32Array(this.N); this.im = new Float32Array(this.N);
    // pitch: low-pass, decimate to about 16 kHz
    this.D = Math.max(1, Math.round(sr / 16000)); this.dsr = sr / this.D;
    this.lp = [0, 0, 0, 0]; this.lpc = VoiceLiveProcessor.lowpass(Math.min(0.45 * this.dsr, 4000) / sr);
    this.dw = 512; this.tauMax = Math.round(this.dsr / 60); this.dring = new Float32Array(2048); this.dn = 0; this.dc = 0;
    this.hop = Math.round(this.dsr * 0.005); this.since = 0; this.d = new Float32Array(this.tauMax + 2); this.frame = new Float32Array(this.dw + this.tauMax + 2);
    this.port.onmessage = (e) => { const m = e.data || {}; if (m.mode) this.mode = m.mode; if (m.sens != null) this.sens = m.sens; if (m.gate != null) this.gate = m.gate; };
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
  spectrum(start) { // power spectrum of N samples starting at absolute sample `start`
    const N = this.N, R = this.ring, L = R.length;
    for (let i = 0; i < N; i++) { this.re[i] = R[(((start + i) % L) + L) % L] * this.win[i]; this.im[i] = 0; }
    VoiceLiveProcessor.fft(this.re, this.im);
    const P = new Float32Array(N / 2); for (let k = 0; k < N / 2; k++) P[k] = this.re[k] * this.re[k] + this.im[k] * this.im[k];
    return P;
  }
  features(o) {
    const sr = sampleRate, N = this.N, L = this.ring.length;
    const P = this.spectrum(o - 48), B = this.spectrum(o - 48 - N - 64);
    let low = 0, lmid = 0, mid = 0, high = 0, tot = 0, cen = 0;
    for (let k = 1; k < N / 2; k++) {
      const p = Math.max(0, P[k] - B[k]), f = (k * sr) / N;
      tot += p; cen += p * f;
      if (f < 250) low += p; else if (f < 1200) lmid += p; else if (f < 5000) mid += p; else high += p;
    }
    let peak = 0, z = 0, prev = 0;
    for (let i = 0; i < this.after; i++) { const v = this.ring[(o + i) % L]; peak = Math.max(peak, Math.abs(v)); if (i && (v >= 0) !== (prev >= 0)) z++; prev = v; }
    tot = tot || 1e-12;
    return { low: low / tot, lmid: lmid / tot, mid: mid / tot, high: high / tot, cen: cen / tot, zcr: z / this.after, peak };
  }
  beat(x, i0) {
    const sr = sampleRate, R = this.ring, L = R.length;
    // sensitivity: 0 = only loud, clear hits; 1 = picks up soft ones
    const ratio = 3.2 - 1.8 * this.sens, floor = 0.06 * Math.pow(0.08, this.sens), refr = Math.round(0.045 * sr);
    for (let i = 0; i < x.length; i++) {
      const v = x[i], a = Math.abs(v), n = this.total + i;
      R[n % L] = v;
      this.fast = Math.max(a, this.fast * this.relF);
      this.slow += (this.fast - this.slow) * this.attS;
      if (!this.armed) { this.hitPeak = Math.max(this.hitPeak, this.fast); if (this.fast < 0.5 * this.hitPeak || n - this.last > 0.6 * sr) this.armed = true; }
      if (this.armed && !this.pending && n > 0.08 * sr && n - this.last > refr && this.fast > floor && this.fast > ratio * (this.slow + 1e-4)) {
        this.armed = false; this.last = n; this.hitPeak = this.fast;
        this.pending = { o: n, t: currentTime + (i0 + i) / sr - x.length / sr * 0 };
        this.port.postMessage({ type: "onset", t: this.pending.t });
      }
      if (this.pending && n - this.pending.o >= this.after) {
        const f = this.features(this.pending.o);
        this.port.postMessage({ type: "hit", t: this.pending.t, f, at: currentTime });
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
    if (rms < 0.004 * Math.pow(0.15, this.gate)) { this.port.postMessage({ type: "pitch", t, f: 0, conf: 0, rms }); return; }
    const d = this.d; d[0] = 1; let run = 0, best = -1, bv = 1;
    const tmin = Math.round(this.dsr / 1100);
    for (let tau = 1; tau <= T; tau++) {
      let sum = 0; for (let i = 0; i < W; i++) { const df = F[i] - F[i + tau]; sum += df * df; }
      run += sum; d[tau] = run > 0 ? (sum * tau) / run : 1;
    }
    for (let tau = tmin; tau < T; tau++) {
      if (d[tau] < 0.15) { while (tau + 1 < T && d[tau + 1] < d[tau]) tau++; best = tau; bv = d[tau]; break; }
      if (d[tau] < bv) { bv = d[tau]; best = tau; }
    }
    if (best < 1 || bv > 0.35) { this.port.postMessage({ type: "pitch", t, f: 0, conf: 1 - bv, rms }); return; }
    const a = d[best - 1], b = d[best], cc = d[best + 1] ?? b, den = a - 2 * b + cc;
    const tau = best + (den ? (0.5 * (a - cc)) / den : 0);
    this.port.postMessage({ type: "pitch", t, f: this.dsr / tau, conf: 1 - bv, rms });
  }
  process(inputs) {
    const inp = inputs[0];
    if (!inp || !inp.length || this.mode === "off") return true;
    const L = inp[0], R = inp[1] || inp[0], n = L.length, x = new Float32Array(n);
    for (let i = 0; i < n; i++) x[i] = (L[i] + R[i]) * 0.5;
    if (this.mode === "beat") this.beat(x, 0); else this.pitch(x);
    this.total += n;
    return true;
  }
}
registerProcessor("voicelive", VoiceLiveProcessor);

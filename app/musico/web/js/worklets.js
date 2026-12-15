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

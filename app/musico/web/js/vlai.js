/* Musi-Co Voice Live AI note check: the part that doesn't depend on where it runs (the worker in the app, Node in tests).
   It takes the voice as the audio thread sends it (filtered, at about 16 kHz, 16 ms at a time), keeps the last 128 ms at
   exactly 16 kHz and, every 16 ms, asks a small pitch model (SwiftF0, MIT licence, 135 KB) which note it hears.
   The newest frame the model can judge well is the one before the last, about 32 ms back; that one is reported.
   `run(Float32Array of 2048 samples)` returns { pitch: Float32Array, confidence: Float32Array }, one value per 16 ms. */
"use strict";
(function (root) {
  const SR = 16000, HOP = 256, W = 2048;
  class VLAI {
    constructor(run) {
      this.run = run; this.ring = new Float32Array(W); this.total = 0; this.fresh = 0;
      this.pos = 0; this.prev = 0; this.busy = false; this.tEnd = 0; this.ms = 0; this.runs = 0;
    }
    /* linear resampling from the audio thread's rate to 16 kHz; the voice is already filtered below 4 kHz */
    resample(x, sr) {
      const step = sr / SR, out = [];
      let p = this.pos;
      while (p <= x.length - 1) {
        const i = Math.floor(p), f = p - i, a = i < 0 ? this.prev : x[i], b = i + 1 < 0 ? this.prev : x[i + 1] ?? x[i];
        out.push(a + (b - a) * f); p += step;
      }
      this.pos = p - x.length; this.prev = x[x.length - 1];
      return out;
    }
    /* add the next piece of voice. Returns a hint { m, conf, t } when there was a new reading, else null */
    async push(x, tEnd, sr) {
      const y = this.resample(x, sr), n = y.length, R = this.ring;
      if (n >= W) R.set(y.slice(n - W)); else { R.copyWithin(0, n); R.set(y, W - n); }
      this.total += n; this.fresh += n; this.tEnd = tEnd;
      if (this.total < W || this.fresh < HOP || this.busy) return null;
      this.fresh = 0; this.busy = true;
      const t0 = Date.now(), end = this.tEnd;
      try {
        const r = await this.run(R.slice());
        this.ms += Date.now() - t0; this.runs++;
        const k = r.pitch.length - 2, f = r.pitch[k], conf = r.confidence[k];
        // frame k is centred k hops into the window
        const t = end - (W - k * HOP) / SR;
        return { m: f > 0 ? 69 + 12 * Math.log2(f / 440) : 0, conf: f > 0 ? conf : 0, t };
      } finally { this.busy = false; }
    }
  }
  VLAI.SR = SR; VLAI.W = W;
  root.VLAI = VLAI;
  if (typeof module !== "undefined" && module.exports) module.exports = { VLAI };
})(typeof globalThis !== "undefined" ? globalThis : this);

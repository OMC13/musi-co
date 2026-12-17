/* Musi-Co Voice Live AI note check, in its own thread so it never slows the sound or the screen.
   The page hands it a message port to the audio thread: the voice comes in on it, the model's readings go back on it.
   SwiftF0 (MIT licence) runs with ONNX Runtime Web (MIT licence) on the computer's processor, one thread, no internet. */
import * as ort from "../vendor/ort/ort.wasm.bundle.min.mjs";
import "./vlai.js";

ort.env.wasm.numThreads = 1; // the page has no shared memory; one thread is plenty (about 5 ms a reading)
ort.env.wasm.wasmPaths = new URL("../vendor/ort/", import.meta.url).href;

let port = null, core = null, sent = 0;
self.onmessage = async (e) => {
  const d = e.data || {};
  if (!d.port) return;
  port = d.port;
  try {
    const s = await ort.InferenceSession.create(new URL("../models/swiftf0.onnx", import.meta.url).href, { executionProviders: ["wasm"] });
    const fmin = new ort.Tensor("float32", [46.875], []), fmax = new ort.Tensor("float32", [2093.75], []);
    const run = async (a) => {
      const r = await s.run({ audio: new ort.Tensor("float32", a, [1, a.length]), fmin, fmax });
      return { pitch: r.pitch.data, confidence: r.confidence.data };
    };
    await run(new Float32Array(self.VLAI.W)); // the first run is slow; do it before the voice arrives
    core = new self.VLAI(run);
    port.onmessage = async (ev) => {
      const m = ev.data;
      if (!m || !m.x || !core) return;
      const h = await core.push(m.x, m.t, m.sr);
      if (h) { port.postMessage({ hint: h }); if (++sent % 300 === 0) self.postMessage({ stats: { ms: core.ms / core.runs } }); }
    };
    self.postMessage({ ready: true });
  } catch (err) {
    self.postMessage({ error: String((err && err.message) || err) });
  }
};

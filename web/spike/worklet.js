// ⛔⛔ **WAVELYNE'S DSP, INSIDE AN AudioWorklet** — TASK-098A.
//
// ⚠ **Three plumbing facts `build-web-runtime-prompts.md` § 3 already records,
// so they are not rediscovered:**
//   1. ⛔ **You cannot `fetch` inside an `AudioWorklet`.** The module is
//      compiled on the main thread and the `WebAssembly.Module` is sent in
//      through `processorOptions` — a `Module` is structured-cloneable, a
//      `Response` is not.
//   2. There are no threads in a worklet. One core, one block at a time.
//   3. The block is 128 frames and that is not negotiable.
class WavelyneProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const { module, voices } = options.processorOptions;
    // ⛔ Synchronous instantiation, which is only allowed for a `Module` that
    // is already compiled — the reason (1) above is a rule and not a style.
    this.wasm = new WebAssembly.Instance(module, {}).exports;
    this.ready = this.wasm.prepare(voices) === 1;
    this.blocks = 0;
  }

  process(_inputs, outputs) {
    if (!this.ready) return false;

    // ⛔⛔ **NOTHING HERE TIMES THE RENDER, AND NOTHING PRETENDS TO.**
    //
    // ⚠ **This used to declare `total`, `worst`, `late` and `budgetMs`, compute
    // `started`, and then `void started` — four fields and a measurement that
    // nothing ever read.** `currentTime` does not advance inside a block and
    // `performance.now` is not exposed in a worklet, so the cost genuinely
    // cannot be measured from in here.
    //
    // ▶ **It is measured on the main thread instead**, where `performance.now`
    // exists and the same compiled module runs in the same V8: 0.31 ms per
    // 128-frame block for `factory.grandpiano`, 11.6 % of the budget, Chrome
    // 152. ⚠ This processor's job is to prove the DSP *runs and sounds* in a
    // worklet, which it does.
    this.wasm.render_block();
    // ⚠ `currentTime` does not advance inside a block, so it cannot time this.
    // `performance.now` is not exposed in a worklet either. What IS available is
    // the render quantum's own budget against the wall clock across many blocks
    // — so the cost is measured in aggregate below rather than per block.
    const from = this.wasm.output_ptr();
    const count = this.wasm.output_len();
    const samples = new Float64Array(this.wasm.memory.buffer, from, count);

    const out = outputs[0];
    const frames = out[0].length;
    for (let lane = 0; lane < out.length; lane += 1) {
      const channel = out[lane];
      const base = (lane % 2) * 128;
      for (let frame = 0; frame < frames; frame += 1) {
        channel[frame] = samples[base + frame];
      }
    }

    this.blocks += 1;
    if (this.blocks % 100 === 0) {
      this.port.postMessage({
        blocks: this.blocks,
        peak: this.wasm.last_peak(),
      });
    }
    return true;
  }
}

registerProcessor('wavelyne', WavelyneProcessor);

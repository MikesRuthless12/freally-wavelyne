/**
 * ⛔⛔ **HOW MANY VOICES BEFORE THE BLOCK TAKES TOO LONG?** — TASK-098A.
 *
 * ▶ **The budget is 2.667 ms**, which is what 128 frames at 48 kHz is worth. A
 * block that takes longer than the time it represents cannot keep up, and in an
 * `AudioWorklet` that is a glitch rather than a slow render.
 *
 * ⚠ **Node measures the COMPILED CODE; a browser measures the WORKLET.** This
 * script answers "how fast is Wavelyne's DSP as WebAssembly" without a device clock
 * or a graph in the way. The browser number will be worse — a worklet shares a
 * thread with the rest of the audio graph — so what comes out here is a
 * **ceiling**, and it is the honest first question: if the ceiling is too low,
 * the browser cannot rescue it.
 *
 * ⛔ **The peak is asserted.** A benchmark over silence measures an early return,
 * and would report a wonderful voice count for an instrument that made no sound.
 *
 * Run: `node web/spike/voices.mjs`
 */

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, 'target/wasm32-unknown-unknown/release/wavelyne_web_spike.wasm');
const bytes = readFileSync(wasmPath);

/** ⛔ 128 frames at 48 kHz, in milliseconds. The deadline, not a target. */
const BUDGET_MS = (128 / 48000) * 1000;

/**
 * ⛔⛔ **HOW MANY BLOCKS TO TIME, AND IT IS A SMALL NUMBER ON PURPOSE.**
 *
 * ▶ **The first draft of this script used 2000 blocks and measured an idle
 * instrument.** 2000 blocks at 128 frames is 5.3 seconds of audio, and a piano
 * note is long gone by then — the peak at 24, 32 and 64 voices came back as
 * `0.0000` and the timings were of a synth with nothing left to render. It
 * reported a wonderful voice count for an instrument doing nothing.
 *
 * ⚠ 200 blocks is 0.53 s, comfortably inside the sustain of every voice.
 */
const BLOCKS = 200;

/**
 * ⚠ Thrown away — the first blocks are the JIT compiling, not the DSP.
 *
 * ⛔ **Twenty, not five hundred.** See [`BLOCKS`]: a long warm-up is a long
 * decay, and warming up past the note is measuring the silence after it.
 */
const WARMUP = 20;

/**
 * ⛔ **What counts as "still sounding"**, so a decayed row cannot pass.
 *
 * ⚠ −60 dBFS. Below this the instrument is releasing rather than playing, and
 * the block is cheaper than the one this measurement is about.
 */
const AUDIBLE = 1e-3;

console.log(`module          ${bytes.length} bytes`);
console.log(`budget          ${BUDGET_MS.toFixed(3)} ms per 128-frame block`);
console.log('');
console.log('voices   ms/block   of budget   peak');

let last = 0;
for (const voices of [1, 2, 4, 8, 12, 16, 24, 32, 48, 64]) {
  // ⛔ **A fresh instance per point.** A synth that has been running for two
  // thousand blocks has voices in release; re-preparing is what makes each row
  // the same question.
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const wasm = instance.exports;

  if (wasm.prepare(voices) !== 1) {
    console.error(`⛔ the instrument refused to prepare ${voices} voices`);
    process.exit(2);
  }

  for (let i = 0; i < WARMUP; i += 1) wasm.render_block();

  const started = performance.now();
  for (let i = 0; i < BLOCKS; i += 1) wasm.render_block();
  const perBlock = (performance.now() - started) / BLOCKS;

  const peak = wasm.last_peak();
  const share = (perBlock / BUDGET_MS) * 100;
  console.log(
    `${String(voices).padStart(6)}   ${perBlock.toFixed(4).padStart(8)}   ` +
      `${share.toFixed(1).padStart(8)}%   ${peak.toFixed(4)}`,
  );

  // ⛔⛔ **THE PRESENCE HALF, AND IT HAS TEETH NOW.** `peak <= 0` let a decayed
  // instrument through: a piano at block 2500 reads `0.0000` on the display with
  // some tiny non-zero underneath, so the check passed while the timing was of
  // silence. ⚠ The threshold is what makes this row mean anything.
  if (peak < AUDIBLE) {
    console.error(
      `
⛔ ${voices} voices had decayed to ${peak.toExponential(2)} by the end of the run, ` +
        'so this row timed an instrument that was no longer playing',
    );
    process.exit(1);
  }

  if (perBlock <= BUDGET_MS) last = voices;
}

console.log('');
if (last === 0) {
  console.log('⛔ not even one voice fits in a block. The DSP cannot run in a browser as it is.');
  process.exit(1);
}
console.log(`✅ ${last} voices fit inside a 128-frame block, as compiled WebAssembly.`);
console.log('⚠ A ceiling: an AudioWorklet shares its thread with the rest of the graph.');

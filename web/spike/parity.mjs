/**
 * ⛔⛔ **DOES WAVELYNE'S DSP SOUND THE SAME IN WEBASSEMBLY?** — TASK-098A.
 *
 * ▶ **The gate that matters most, and it is not the voice count.** A voice
 * figure is a performance answer and can be worked on. Output that differs from
 * native is a **different instrument under the same name** — which is the exact
 * failure the `synth/` fork gate exists to prevent, arriving through a door
 * nobody was watching. A producer would open the same project on the desktop and
 * on the web and hear two records.
 *
 * ⚠ **Node, not a browser, and that is on purpose for THIS half.** The question
 * here is whether the compiled code computes the same numbers, and a browser
 * adds an `AudioWorklet`, a device clock and a rendering deadline to a question
 * that has none of those in it. The browser measures the *voice count*, which is
 * `web/spike/index.html` and `worklet.js`, served by `serve.mjs`.
 *
 * Run: `node web/spike/parity.mjs [voices] [blocks]`
 */

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const voices = Number(process.argv[2] ?? 8);
const blocks = Number(process.argv[3] ?? 64);

/** ⛔ The compiled module, as `wasm32-unknown-unknown` left it. */
const wasmPath = join(here, 'target/wasm32-unknown-unknown/release/wavelyne_web_spike.wasm');

/**
 * ⚠ **No imports supplied, deliberately.** If the module needs any, this throws
 * and the failure names what it wanted — which is a real finding about whether
 * the DSP can run in a worklet, where there is nothing to give it.
 */
const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
const wasm = instance.exports;

if (wasm.instrument_exists() !== 1) {
  console.error('⛔ the instrument is not in the WASM build at all');
  process.exit(2);
}

const started = performance.now();
if (wasm.render(voices, blocks) !== 1) {
  console.error('⛔ the WASM render refused');
  process.exit(2);
}
const wasmMs = performance.now() - started;

const from = wasm.output_ptr();
const count = wasm.output_len();
const web = new Float64Array(wasm.memory.buffer, from, count);

// ── The native half, through the same `render_into` ─────────────────────────
const printed = execFileSync(
  'cargo',
  [
    'run',
    '--release',
    '--quiet',
    '--manifest-path',
    join(here, 'Cargo.toml'),
    '--bin',
    'native',
    '--',
    String(voices),
    String(blocks),
  ],
  { encoding: 'utf8' },
);
const native = JSON.parse(printed.trim());

if (native.length !== web.length) {
  console.error(`⛔ different block lengths: native ${native.length}, wasm ${web.length}`);
  process.exit(1);
}

// ⛔ **Bit-for-bit first, and the tolerance only as a fallback report.** IEEE 754
// is deterministic; a difference here means the two builds took different code
// paths (a different `libm`, a fused multiply-add, an autovectorised reduction
// in a different order), and saying "close enough" would be answering a
// different question than the one asked.
let exact = 0;
let worst = 0;
let worstAt = -1;
for (let i = 0; i < count; i += 1) {
  if (Object.is(native[i], web[i])) {
    exact += 1;
    continue;
  }
  const gap = Math.abs(native[i] - web[i]);
  if (gap > worst) {
    worst = gap;
    worstAt = i;
  }
}

const peak = native.reduce((acc, s) => Math.max(acc, Math.abs(s)), 0);

console.log(`instrument      ${'factory.grandpiano'}`);
console.log(`voices          ${voices}`);
console.log(`blocks          ${blocks}`);
console.log(`wasm bytes      ${readFileSync(wasmPath).length}`);
console.log(`wasm render     ${wasmMs.toFixed(2)} ms`);
console.log(`native peak     ${peak.toFixed(6)}`);
console.log(`samples         ${count}`);
console.log(`bit-identical   ${exact} / ${count}`);
if (exact !== count) {
  console.log(`worst gap       ${worst.toExponential(3)} at sample ${worstAt}`);
}

// ⚠ **The render must have produced SOUND.** A comparison of two silent buffers
// is bit-identical and proves nothing — HANDOFF trap 15, in a spike.
if (peak <= 0) {
  console.error('⛔ the native render was silent, so this comparison proves nothing');
  process.exit(1);
}

if (exact === count) {
  console.log('\n✅ WASM and native agree sample for sample.');
  process.exit(0);
}

console.error(`\n⛔ ${count - exact} samples differ. The web build is a different instrument.`);
process.exit(1);

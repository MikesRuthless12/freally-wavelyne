/**
 * ⛔⛔ **WHY THE TWO BUILDS DISAGREE, AND WHETHER `libm` FIXES IT** — TASK-098D.
 *
 * ▶ `parity.mjs` proves the web build is a different instrument. This isolates
 * the cause to one thing and tests the proposed remedy directly, so TASK-098D
 * is a measured change rather than a hopeful one.
 *
 * ⚠ **Two sweeps over identical inputs.** One through `std`'s inherent `f32`
 * methods, one through the `libm` crate — each run natively and as WASM.
 *
 * ⛔ **The prediction, written before the run**: `std` differs across targets,
 * `libm` does not. If `libm` also differs, TASK-098D's premise is wrong.
 *
 * Run: `node web/spike/probe.mjs`
 */

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, 'target/wasm32-unknown-unknown/release/ronin_web_spike.wasm');
const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
const wasm = instance.exports;

/** One sweep, in WebAssembly. */
function web(useLibm) {
  const n = wasm.probe(useLibm ? 1 : 0);
  return Array.from(new Float64Array(wasm.memory.buffer, wasm.output_ptr(), n));
}

/** The same sweep, natively. */
function native(useLibm) {
  const args = [
    'run',
    '--release',
    '--quiet',
    '--manifest-path',
    join(here, 'Cargo.toml'),
    '--bin',
    'probe',
  ];
  if (useLibm) args.push('--', 'libm');
  return JSON.parse(execFileSync('cargo', args, { encoding: 'utf8' }).trim());
}

let bad = 0;
for (const [label, useLibm] of [
  ['std  ', false],
  ['libm ', true],
]) {
  const a = native(useLibm);
  const b = web(useLibm);
  let same = 0;
  let worst = 0;
  for (let i = 0; i < a.length; i += 1) {
    // ⚠ Integers: these are raw f32 bit patterns, so equality IS bit-identity.
    if (a[i] === b[i]) same += 1;
    else worst = Math.max(worst, Math.abs(a[i] - b[i]));
  }
  const verdict = same === a.length ? '✅ identical' : `⛔ ${a.length - same} differ`;
  console.log(
    `${label} native vs wasm: ${same}/${a.length} bit-identical` +
      `${same === a.length ? '' : `, worst ${worst} ULP-ish (bit distance)`}  ${verdict}`,
  );
  // ⚠ `std` differing is the FINDING, not a failure. `libm` differing would be.
  if (useLibm && same !== a.length) bad += 1;
}

if (bad > 0) {
  console.error('\n⛔⛔ `libm` is NOT identical across targets — TASK-098D would not work.');
  process.exit(1);
}
console.log('\n✅ `libm` computes the same numbers on both targets.');

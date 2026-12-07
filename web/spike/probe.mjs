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
 * Run: `node web/spike/probe.mjs`, and `ci:local --only=parity` runs it too.
 *
 * ⛔⛔ **IT USED TO BE CALLED A GATE AND NOTHING RAN IT.** Three findings, all
 * fixed here — see the notes at each: the WASM was read off disk without being
 * rebuilt, the two sweeps were never checked to be the same length (so an empty
 * probe printed a tick), and no runner invoked the file at all.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

/** ⚠ Named once: the build, the check and the artifact path all mean this. */
const TARGET = 'wasm32-unknown-unknown';

const here = dirname(fileURLToPath(import.meta.url));
const wasmPath = join(here, `target/${TARGET}/release/wavelyne_web_spike.wasm`);

// ⛔⛔ **THE TARGET IS A PREREQUISITE, AND IT SAYS SO.**
//
// ⚠ `wasm32-unknown-unknown` is named nowhere else in `scripts/` or
// `.github/`, and `web/spike/` sits outside the workspace with its own lockfile.
// Without this check a machine that has not run `rustup target add` fails the
// **parity** gate — which reads as *"the web build diverged"* when it means
// *"the toolchain is incomplete"*. The `conformance` gate reports its missing
// prerequisites for the same reason.
const installed = execFileSync('rustup', ['target', 'list', '--installed'], {
  encoding: 'utf8',
});
// ⚠ A substring test rather than a split: no rustup target contains another
// one's name, and it keeps this line free of escapes.
if (!installed.includes(TARGET)) {
  console.error(
    `⛔ the ${TARGET} target is not installed, so this gate cannot compare two builds.`,
  );
  console.error(`   Install it with:  rustup target add ${TARGET}`);
  process.exit(1);
}

// ⛔⛔ **BUILT HERE, NOT ASSUMED TO BE ON DISK.**
//
// ⚠ It read whatever `.wasm` happened to be in `target/`. A probe whose whole
// job is to compare two builds of the same source, comparing a *stale* build of
// it, is the most confidently wrong thing this file could do — and it would go
// green while doing it. The native half is rebuilt by `cargo run` already; this
// is the other half of the same guarantee.
execFileSync(
  'cargo',
  [
    'build',
    '--release',
    '--quiet',
    '--target',
    TARGET,
    '--manifest-path',
    join(here, 'Cargo.toml'),
    '--lib',
  ],
  { stdio: 'inherit' },
);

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

  // ⛔⛔ **THE TWO SWEEPS HAVE TO BE THE SAME SWEEP.**
  //
  // ⚠ **An empty probe used to PASS.** The loop counted matches up to
  // `a.length` and declared success on `same === a.length` — so zero samples
  // was `0 === 0`, a tick over nothing at all. A length that disagrees also
  // means the two binaries are not running the same code, which is a louder
  // finding than any bit difference.
  if (a.length === 0 || a.length !== b.length) {
    console.error(
      `⛔ ${label}: the sweeps are not the same sweep — native ${a.length}, wasm ${b.length}.` +
        ' Either one came back empty or the two builds are not running the same probe.',
    );
    process.exit(1);
  }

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

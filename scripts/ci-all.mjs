#!/usr/bin/env node
/**
 * ⛔⛔ **BOTH PLATFORMS, ONE AT A TIME, ON THIS MACHINE.**
 *
 * ▶ Owner instruction, 2026-09-02: *"i need to set up the npm run ci:linux and
 * npm run ci:all for this app so that way i can do them serially"*.
 *
 * ## ⛔ SERIAL IS THE POINT, NOT A SIMPLIFICATION
 *
 * ▶ Measured on the owner's sibling project, same 16 GB machine: a full Linux
 * build peaks at **5.03 GiB**. The Windows gates want a similar 5–6 GB, and
 * Windows itself wants 3–4.
 *
 * | | |
 * |---|---|
 * | Serial | ~5 GB at a time, **~11 GB left** for the editor and a DAW |
 * | Parallel | 14–15 GB of 16 — ⛔ **swapping, and the machine is unusable** |
 *
 * ⚠ So this script `await`s. It does not `Promise.all`. If that ever looks like
 * an easy speed-up, re-read the table: the wall-clock saving is real and it is
 * paid for out of the owner's ability to use their own computer.
 *
 * ## ⛔ AND IT STOPS AT THE FIRST RED
 *
 * ⚠ Windows runs first — it is the faster of the two and needs no container —
 * so a broken tree reports in minutes rather than after a cold Docker build.
 * ⛔ **A failure means the second platform never runs**, which is deliberate:
 * "Linux is also red" is not information when the cause is a syntax error.
 *
 * ## ⚠ WHAT THIS REPLACES, AND WHAT IT DOES NOT
 *
 * ▶ Together these two are the whole GitHub `gates · windows` + `gates · linux`
 * pair, run for nothing. ⛔ **What they cannot replace is the clean room.**
 * `ci:local` and `ci:linux` both read *this* working tree on *this* machine, and
 * this project's most expensive bug — `externalBin` — was green on eighteen
 * local gates and red on all three CI runners, because the machine had a file a
 * fresh checkout did not. ⚠ Green here means *push*, not *skip CI forever*.
 *
 * Usage:
 *     npm run ci:all
 *     npm run ci:all -- --only=clippy,cargo-test
 *     npm run ci:all -- --playwright      # both platforms, with the Playwright gates
 */

import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const PASSTHROUGH = process.argv.slice(2);

const say = (s) => process.stdout.write(`${s}\n`);
const rule = () => say('═'.repeat(74));

function run(script) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(ROOT, 'scripts', script), ...PASSTHROUGH], {
      stdio: 'inherit',
      cwd: ROOT,
    });
    child.on('close', (code) => resolve(code ?? 1));
    child.on('error', () => resolve(127));
  });
}

const started = Date.now();
const results = [];

rule();
say('  ⛔ 1 of 2 — WINDOWS, natively. Nothing else may run while it does.');
rule();
const windows = await run('ci-local.mjs');
results.push(['windows', windows]);

if (windows !== 0) {
  // ⛔ See the header: the second platform is not run over a known-broken tree.
  say('');
  rule();
  say('  ⛔ WINDOWS IS RED — Linux was NOT run.');
  say('     Fix it and run again. "Both platforms are red" is not two findings');
  say('     when one cause explains both.');
  rule();
  process.exit(windows);
}

say('');
rule();
say('  ⛔ 2 of 2 — LINUX, in the container. Windows has finished and released');
say('     its memory; this is the serial handover that keeps 16 GB workable.');
rule();
const linux = await run('ci-linux.mjs');
results.push(['linux', linux]);

const wall = ((Date.now() - started) / 60000).toFixed(1);
const green = results.every(([, code]) => code === 0);

say('');
rule();
for (const [name, code] of results) {
  say(`  ${name.padEnd(8)} ${code === 0 ? '✅ green' : `⛔ RED (exit ${code})`}`);
}
say(`  ${wall} minutes, both platforms, serially, zero GitHub Actions minutes.`);
if (green) {
  // ⚠ The honest next step, not a victory lap. See the header.
  say('');
  say('  ▶ Safe to push. ⚠ These both read THIS machine — the hosted Linux job');
  say('    is still the only check that runs on hardware that is not this desk.');
  say('    Push with [skip ci] if you do not want it; let it run before a merge.');
}
rule();
say('');

process.exit(green ? 0 : 1);

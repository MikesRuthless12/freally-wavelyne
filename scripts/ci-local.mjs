#!/usr/bin/env node
/**
 * `npm run ci:local` — the sixteen gates, in CI's own environment.
 *
 * ⛔ **This is not "the tests I wrote pass".** It is every gate this project
 * relies on, run the way CI runs them, with `CI=true` set so the tools take
 * their CI code paths. THE DEFINITION OF DONE step 7 is this command green.
 *
 * ⚠ **Step 7 is not step 11.** A green run here over an unpushed tree is not a
 * closed phase — that is what real GitHub CI on three operating systems is for.
 * What this buys is finding the environment differences before the push, which
 * is where most of them are.
 *
 * ⛔ **It exits non-zero on any failure.** A runner that prints a red table and
 * returns 0 is decorative, and every automation downstream of it believes the
 * exit code rather than the table.
 *
 * ⛔ **`.github/workflows/ci.yml` runs THIS FILE**, one `--only=` selection per
 * job, rather than re-listing the commands. The gate set is defined once. When
 * it was defined twice it drifted on day one — `ci-local` knew about the
 * bindings gate and `cargo audit`; the workflow ran neither — which is exactly
 * how "ci:local is green" stops predicting "CI is green", the only thing step 7
 * is for.
 *
 * Flags:
 *   `--slow`   also run `cargo deny` (minutes, and it wants the network)
 *   `--only=`  comma-separated gate ids — how CI selects a job's share
 *   `--list`   print the gate ids and exit
 */

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

const argv = process.argv.slice(2);
const RUN_SLOW = argv.includes('--slow');
const ONLY = argv
  .find((a) => a.startsWith('--only='))
  ?.slice('--only='.length)
  .split(',');

/**
 * ⛔ `CI=true`, always.
 *
 * This is the whole reason the local runner exists rather than a shell alias:
 * Playwright forbids `.only` and retries once under CI, Vitest stops watching,
 * and npm stops being interactive. A gate that is green locally and red on CI
 * is almost always one of those differences, and finding it here costs seconds
 * instead of a push-and-wait cycle.
 */
const ENVIRONMENT = { ...process.env, CI: 'true', FORCE_COLOR: '1' };

/**
 * ⛔⛔ **THE GATES THAT DELIBERATELY DO NOT RUN ON GITHUB, AND WHY.**
 *
 * ▶ This file's list and `ci.yml`'s `--only=` lists are two places that have
 * to agree, and they drifted: `relay-kinds` and `licence` were in **no** job's
 * share and in no exclusion — just missing from a hand-typed string. So a Rust
 * relay kind added without its TypeScript twin, or a re-wrapped `LICENSE`
 * shipping as mojibake inside the installer, passed CI green.
 *
 * ⛔ **An exclusion needs a REASON, which is why this is a map and not a
 * list.** `scripts/ciCoversEveryGate.test.mjs` requires every gate id here to be
 * either selected by some `--only=` in `ci.yml` or named below — so the next one
 * left out is a red test rather than a green job.
 *
 * ⚠ **The gate reads this file as TEXT rather than importing it**, and it has
 * to: this module RUNS CI at import time, so a test that imported it to read
 * one constant would run the whole suite — twice, once per worker. ⛔ Found by
 * doing exactly that. `export` is kept because it says out loud that something
 * outside reads this, but nothing imports it.
 */
export const NOT_ON_CI = {
  // ⚠ Run as their OWN steps in `ci.yml` rather than through `--only=`,
  // because they are prerequisites: every job that compiles needs the sidecar
  // staged and the one-shots baked BEFORE its gates start.
  hostproc: 'run as its own ci.yml step, before the gates that need the sidecar',
  oneshots: 'run as its own ci.yml step, before the gates that read the clips',
  // ⛔ Playwright. A Linux runner draws the same screen with different fonts,
  // and these three either open a browser or compare pictures of one.
  e2e: 'Playwright — a browser suite, run in ci:local where the fonts are the ones the shots were taken with',
  sweep: 'Playwright — the eighteen-locale sweep, same reason as e2e',
  'docs-shots':
    'Playwright — the screenshot comparison is bounded to the machine that captured them (see the manifest renderedOn)',
};

/**

 * ⚠ **Sixteen from Phase 6**: the plugin-host conformance harness joined, and
 * it is the only gate that drives a shipped BINARY rather than a library.
 *
 * The set. Order is deliberate: cheapest and most likely to fail first, so
 * a broken tree reports in seconds rather than after the e2e suite.
 */
const GATES = [
  // ⛔⛔ **FIRST, BECAUSE NOTHING IN `src-tauri` COMPILES WITHOUT IT.**
  //
  // ▶ The `externalBin` declaration in `tauri.conf.json` makes Tauri's build
  // script refuse to build `src-tauri` unless the sidecar exists for the host
  // triple — a plain `cargo clippy` or `cargo test`, not only `tauri build`.
  //
  // ⛔ **This gate exists because its absence made `ci:local` lie.** The
  // machine that wrote the declaration had a sidecar staged by an earlier
  // manual run, so eighteen gates went green locally while all three `quality`
  // jobs on CI failed with `resource path ... doesn't exist`. A runner that
  // depends on a file some *other* command left behind is not running CI's
  // environment, which is the one thing this script is for.
  {
    id: 'hostproc',
    title: 'Stage the plugin sandbox',
    command: 'node',
    args: ['scripts/build-hostproc.mjs', '--debug'],
  },
  // ⛔⛔ **SECOND, AND FOR THE SAME REASON AS THE SIDECAR.**
  //
  // ▶ `assets/oneshots/` is gitignored: 22 MB of audio this command reproduces
  // from Secretarium's engines in about two minutes. ⚠ `tauri.conf.json`
  // declares it under `bundle.resources` and two gates read the clips, so a
  // tree without them fails `cargo-test` and builds an installer whose
  // instruments are silent. A leftover from an earlier run is not this run's
  // environment — that is exactly how `ci:local` went green while all three
  // `quality` jobs failed on CI.
  {
    id: 'oneshots',
    title: 'Bake the instrument one-shots',
    command: 'cargo',
    args: ['run', '--release', '-p', 'wavelyne-dsp', '--bin', 'bake-oneshots'],
  },
  { id: 'fmt', title: 'cargo fmt', command: 'cargo', args: ['fmt', '--all', '--check'] },
  { id: 'typecheck', title: 'TypeScript', command: 'npm', args: ['run', '--silent', 'typecheck'] },
  { id: 'lint', title: 'ESLint', command: 'npm', args: ['run', '--silent', 'lint'] },
  { id: 'format', title: 'Prettier', command: 'npm', args: ['run', '--silent', 'format:check'] },
  {
    id: 'names',
    title: 'Product names',
    command: 'node',
    args: ['scripts/check-product-names.mjs'],
  },
  {
    id: 'commands',
    title: 'Every command is reachable',
    command: 'node',
    args: ['scripts/check-commands.mjs'],
  },
  {
    id: 'relay-kinds',
    title: 'The wire verbs match across the seam',
    command: 'node',
    args: ['scripts/check-relay-kinds.mjs'],
  },
  {
    id: 'denylist',
    title: 'No AI · no telemetry · no HTTP',
    command: 'node',
    args: ['scripts/check-denylist.mjs'],
  },
  {
    id: 'licences',
    title: 'Licences + credits drift',
    command: 'node',
    args: ['scripts/check-licences.mjs', '--check'],
  },
  { id: 'unit', title: 'Unit tests (vitest)', command: 'npm', args: ['run', '--silent', 'test'] },
  {
    id: 'clippy',
    title: 'clippy -D warnings',
    command: 'cargo',
    args: ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'],
  },
  {
    id: 'cargo-test',
    title: 'cargo test',
    command: 'node',
    args: ['scripts/cargo-test-parallel.mjs'],
    // ⛔⛔ **THE SAME TESTS, RUN CONCURRENTLY — NOT A SUBSET.**
    //
    // ▶ Owner instruction, 2026-09-02: *"optimize my local ci runner and my
    // cargo tests for optimal runtime ... without sharding"*. ⚠ `libtest`
    // parallelises the tests *inside* one binary and cargo runs the **binaries
    // one at a time**, so this workspace's sixty-nine of them left a 32-core
    // machine mostly idle. **417 s → 166 s**, every binary, every test, one
    // invocation, and a non-zero exit if any of them fails.
    //
    // ⚠ **Not sharding**, and the script's header says why at length: nothing
    // is split across runs and nothing is skipped.
  },
  {
    id: 'bindings',
    title: 'ts-rs bindings drift',
    command: 'node',
    args: ['scripts/check-bindings.mjs'],
    // ⛔ The script runs the ts-rs export AND asks git whether anything
    // moved. Running `cargo test export_bindings` on its own was the wired-but-
    // pending shape from Phase 0 and it is NOT a drift gate: ts-rs *writes* the
    // files, so a stale binding beside a changed struct makes the test pass,
    // overwrite the file, and leave the tree dirty with nobody looking.
    //
    // ⚠ The `skipIf` is gone with it. `src/bindings/` exists from TASK-016,
    // and a gate that skips itself when its own output directory is missing
    // cannot fail on the one change that deletes it.
  },
  {
    id: 'licence',
    title: 'installer licence shape',
    command: 'node',
    args: ['scripts/check-licence.mjs'],
    // ⛔ **The installers show `LICENSE`, and the bundler decides how.** Tauri
    // rewrites it into RTF for WiX, one source line per paragraph, inside a
    // template that declares code page 1252 over UTF-8 bytes. So a hard-wrapped
    // paragraph reads as a line, a gap, a line, a gap, and an em-dash is
    // mojibake — both of which shipped. This keeps the file in the shape that
    // renders, without making a second copy of a legal document.
  },
  { id: 'build', title: 'Front-end build', command: 'npm', args: ['run', '--silent', 'build'] },
  {
    id: 'e2e',
    title: 'Playwright e2e',
    command: 'npx',
    // ⛔ A **project**, not a file list. Naming spec files here meant a new
    // spec was invisible to CI — green, and never run. See the comment on
    // `projects` in `playwright.config.ts`.
    args: ['playwright', 'test', '--project=e2e'],
  },
  {
    id: 'sweep',
    title: '18 locales × 2 themes',
    command: 'npx',
    args: ['playwright', 'test', '--project=sweep'],
  },
  {
    // ⛔⛔ **THE PUBLIC SITE — TASK-130 … TASK-132A.**
    //
    // ▶ `docs/` is published from `main` by GitHub Pages, so it is the one
    // thing here a stranger reads first and the only one where a mistake is
    // public the moment it is pushed. ⚠ No CDN, no tracker, no font file; the
    // ladder agreeing with CHANGELOG.md in both directions; eighteen locales at
    // full key parity; every screenshot described and every description used.
    id: 'docs-site',
    title: 'The docs site',
    command: 'node',
    args: ['scripts/check-docs-site.mjs'],
  },
  {
    // ⛔⛔ **THE DOCUMENTATION SCREENSHOTS STILL SHOW THIS BUILD** — TASK-132A.
    //
    // ▶ § F-33: *"A documentation screenshot of a build that no longer exists
    // is worse than no screenshot, and it is exactly what happens without this
    // gate."*
    //
    // ⛔ `DOCS_SHOTS=check` is load-bearing. Without it the same command
    // **rewrites** `docs/img/`, so the gate would pass by overwriting the thing
    // it was meant to compare — and `ci:local` would mutate the working tree,
    // which this repository has been bitten by once already.
    id: 'docs-shots',
    title: 'Documentation screenshots still match',
    command: 'npx',
    args: ['playwright', 'test', '--project=docs-shots'],
    env: { DOCS_SHOTS: 'check' },
  },
  {
    id: 'conformance',
    title: 'Plugin-host conformance',
    command: 'node',
    args: ['scripts/host-conformance.mjs'],
    // ⛔ **TASK-075.** The half that needs no plugin runs everywhere: the
    // shipped `wavelyne-hostproc` answering over a real pipe, refusing a hostile
    // block without dying, and naming a plugin that is not there. ⚠ The pinned
    // plugins are *reported* as absent rather than skipped silently — a harness
    // that printed a green tick over nothing is worse than no harness — and
    // `--require` turns their absence into a failure on a machine that is
    // supposed to have them.
  },
  {
    id: 'parity',
    title: 'WASM/native numeric parity',
    command: 'node',
    args: ['web/spike/probe.mjs'],
    slow: true,
    // ⛔⛔ **TASK-098D's PROBE, WHICH NOTHING RAN.** It was written as a gate,
    // documented as a gate, and invoked by no runner — so the one check that can
    // tell us the web build has stopped being the same instrument was decorative.
    //
    // ⚠ **What it fails on is `libm` diverging, not `std`.** `std` differing
    // across targets is the measured FINDING that TASK-098D exists to fix; if
    // `libm` ever stops matching, the remedy itself is gone and the task's
    // premise is wrong. That is the thing worth waking someone up for.
  },
  { id: 'npm-audit', title: 'npm audit', command: 'npm', args: ['audit', '--audit-level=high'] },

  // ── Slow and optional: minutes, and it wants the network ─────────────────
  //
  // ⛔ **`cargo audit` is deliberately NOT a gate.** It reads the same RustSec
  // advisory database `cargo deny check advisories` does, so running both is
  // two answers to one question — and they would not even agree, because
  // `deny.toml` deliberately scopes *unmaintained* advisories to
  // workspace-direct crates and `cargo audit` has no such setting. One tool,
  // configured once, in a file that carries its reasons.
  { id: 'cargo-deny', title: 'cargo deny', command: 'cargo', args: ['deny', 'check'], slow: true },
];

/**
 * ⛔ **An unknown `--only=` id is a FAILURE, not an empty selection.**
 *
 * Without this, `--only=typo-gate` runs zero gates, prints "✅ ci:local is
 * green" and exits 0 — and `.github/workflows/ci.yml` passes hard-coded id
 * lists, so renaming a gate here or fat-fingering one there silently turns an
 * entire CI job into a green no-op. That is worse than having no job: the tick
 * is still there, and nobody looks at a green run.
 */
if (ONLY !== undefined) {
  const known = new Set(GATES.map((gate) => gate.id));
  const unknown = ONLY.filter((id) => !known.has(id));
  if (unknown.length > 0) {
    process.stderr.write(
      `\n\u26d4 --only names ${unknown.length} gate(s) that do not exist: ${unknown.join(', ')}\n` +
        `   known gates: ${[...known].join(', ')}\n\n` +
        'No gate ran. A selection that matches nothing must never look like a pass.\n',
    );
    process.exit(1);
  }
}

if (argv.includes('--list')) {
  for (const gate of GATES) {
    process.stdout.write(
      `${gate.id.padEnd(14)} ${gate.title}${gate.slow === true ? '  (--slow)' : ''}\n`,
    );
  }
  process.exit(0);
}

/**
 * Running a gate, on three operating systems, without either of the two traps.
 *
 * ⚠ **Trap one: `npm` and `npx` are `.cmd` shims on Windows**, and since the
 * CVE-2024-27980 fix Node refuses to spawn a `.bat` or `.cmd` at all without a
 * shell. Naming the extension does not help — it still will not run.
 *
 * ⚠ **Trap two: `shell: true` *with an args array* concatenates the arguments
 * unescaped** (Node deprecated it as DEP0190 for exactly that reason), so
 * `['--', '-D', 'warnings']` arrives as `-- -D warnings` and clippy reads
 * `warnings` as a separate argument. A gate that silently stops enforcing
 * anything is worse than one that fails.
 *
 * So: real executables (`cargo`, `node`) run with **no shell** and a real
 * argument array. Only the Windows shims go through a shell, and then as a
 * single string this function quotes itself.
 */
const NODE_SHIMS = new Set(['npm', 'npx', 'yarn', 'pnpm']);
const needsShell = (command) => process.platform === 'win32' && NODE_SHIMS.has(command);

const quote = (argument) =>
  /[\s"'&|<>^]/.test(argument) ? `"${argument.replace(/"/g, '\\"')}"` : argument;

function launch(command, args, options) {
  if (!needsShell(command)) return spawnSync(command, args, options);
  return spawnSync([command, ...args].map(quote).join(' '), { ...options, shell: true });
}

/**
 * Is the executable on PATH? A missing tool is reported, never silently skipped.
 *
 * ⚠ Memoised by command name. Seventeen gates share four executables, and eight
 * of them are `npm`/`npx`, which go through a shell on Windows at ~300 ms a
 * spawn — 2.8 s of the runner's 2.9 s of overhead was asking the same four
 * questions fourteen times.
 */
const availability = new Map();
function isAvailable(command) {
  if (!availability.has(command)) {
    availability.set(command, launch(command, ['--version'], { stdio: 'ignore' }).status === 0);
  }
  return availability.get(command);
}

/**
 * ⛔ **Before any gate runs: the version number must agree with itself.**
 *
 * `src-tauri/tauri.conf.json` no longer carries a version — Tauri reads the
 * binary crate's — which leaves two copies: the Cargo workspace's and
 * `package.json`'s. A bundle carrying the previous version is the classic
 * release bug, and step 2 of THE END-TO-END RELEASE BUILD exists to catch it at
 * the worst possible moment. This catches it at the edit.
 *
 * ⚠ It is a pre-flight rather than a sixteenth gate: a tree whose own manifests
 * disagree about what it is should not get as far as running tests.
 */
function preflight() {
  const cargo = /^version = "([^"]+)"$/m.exec(
    readFileSync(join(ROOT, 'Cargo.toml'), 'utf8').split('[workspace.package]')[1] ?? '',
  )?.[1];
  const npm = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).version;
  const tauri = JSON.parse(
    readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'),
  ).version;

  const problems = [];
  if (cargo === undefined) problems.push('Cargo.toml has no [workspace.package] version');
  if (cargo !== npm) {
    problems.push(
      `Cargo.toml says ${cargo}, package.json says ${npm} — the installer would carry one of them`,
    );
  }
  if (tauri !== undefined) {
    problems.push(
      'src-tauri/tauri.conf.json has a "version" key again. Remove it — Tauri falls back to the ' +
        'crate version, and a third copy is a third thing that can be stale on release day.',
    );
  }
  return problems;
}

const versionProblems = preflight();
if (versionProblems.length > 0) {
  process.stderr.write('\n\u26d4 THE VERSION NUMBER DISAGREES WITH ITSELF\n');
  for (const problem of versionProblems) process.stderr.write(`  \u00b7 ${problem}\n`);
  process.stderr.write('\nNo gate ran.\n');
  process.exit(1);
}

const results = [];
const startedAll = process.hrtime.bigint();

for (const gate of GATES) {
  if (ONLY !== undefined && !ONLY.includes(gate.id)) continue;
  if (gate.slow === true && !RUN_SLOW && ONLY === undefined) {
    results.push({ ...gate, state: 'skipped', note: 'slow — run with --slow' });
    continue;
  }
  if (!isAvailable(gate.command)) {
    // ⛔ Not a skip. A gate that cannot run has not passed, and a runner that
    // quietly downgrades a missing tool to "fine" is how a supply-chain check
    // stops running on somebody's machine for six months.
    results.push({ ...gate, state: 'failed', note: `\`${gate.command}\` is not on PATH` });
    continue;
  }

  process.stdout.write(`\n▶ ${gate.title}\n`);
  const started = process.hrtime.bigint();
  const run = launch(gate.command, gate.args, {
    cwd: ROOT,
    // ⚠ `gate.env` is a per-gate addition, not a replacement: `CI=true` and the
    // rest of the environment still apply. It exists for the documentation
    // screenshots, which are the same command in two modes — one writes files
    // into the repository and one compares. A gate that ran the writing mode
    // would make `ci:local` mutate the tree it is checking.
    env: { ...ENVIRONMENT, ...(gate.env ?? {}) },
    stdio: 'inherit',
  });
  const seconds = Number(process.hrtime.bigint() - started) / 1e9;
  results.push({
    ...gate,
    state: run.status === 0 ? 'passed' : 'failed',
    seconds,
    ...(run.status === 0 ? {} : { note: `exit ${run.status ?? 'signal'}` }),
  });
}

// ── The summary table ───────────────────────────────────────────────────────

// ⚠ There is deliberately no 'pending' row. Phase 0 had one, for the bindings
// gate that had nothing to check yet — and a state that means “this gate did not
// run and that is fine” is a state every future gate can be parked in.
const MARK = { passed: '  ok  ', failed: ' FAIL ', skipped: ' skip ' };
const width = Math.max(...results.map((r) => r.title.length), 24);

process.stdout.write(`\n${'─'.repeat(width + 30)}\n`);
for (const result of results) {
  const time = result.seconds === undefined ? '' : `${result.seconds.toFixed(1)}s`;
  const note = result.note === undefined ? '' : `  ${result.note}`;
  process.stdout.write(
    `${MARK[result.state]}  ${result.title.padEnd(width)}  ${time.padStart(7)}${note}\n`,
  );
}
process.stdout.write(`${'─'.repeat(width + 30)}\n`);

const failed = results.filter((r) => r.state === 'failed');
const passed = results.filter((r) => r.state === 'passed');
const total = Number(process.hrtime.bigint() - startedAll) / 1e9;

process.stdout.write(
  `${passed.length} passed · ${failed.length} failed · ` +
    `${results.filter((r) => r.state !== 'passed' && r.state !== 'failed').length} not run · ` +
    `${total.toFixed(1)}s\n`,
);

if (!RUN_SLOW && ONLY === undefined) {
  process.stdout.write('\u26a0 cargo deny did not run. Before a phase gate: --slow\n');
}

if (failed.length > 0) {
  process.stdout.write(`\n⛔ ${failed.map((f) => f.id).join(', ')} — the tree is not green.\n`);
  process.exit(1);
}

process.stdout.write(
  '\n✅ ci:local is green.\n' +
    '⚠ That is step 7, not step 11. A green local runner over an unpushed tree is\n' +
    '   not a closed phase — real GitHub CI on all three operating systems is.\n',
);

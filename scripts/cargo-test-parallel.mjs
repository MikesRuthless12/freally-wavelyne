#!/usr/bin/env node
/**
 * `cargo test --workspace`, with the test binaries run **concurrently**.
 *
 * ⛔⛔ **THE ONE THING CARGO WILL NOT DO FOR YOU.** `libtest` runs the tests
 * *inside* one binary across every core, and cargo runs the **binaries one at a
 * time**. This workspace has forty of them, so a 32-core machine spent most of
 * `cargo test --workspace` with 31 cores idle waiting on whichever binary was
 * its turn.
 *
 * ▶ Owner instruction, 2026-09-02: *"optimize my local ci runner and my cargo
 * tests for optimal runtime to ensure that my tests only take as long as they
 * need to, and do it without sharding"*.
 *
 * ## ⛔ This is not sharding, and the difference is the whole point
 *
 * Sharding splits a suite across *runs*: each run covers part of it, no single
 * run covers everything, and a gap hides in whichever shard nobody reads. **This
 * runs every binary and every test in one invocation** and fails if any of them
 * does. The only thing that changes is that they overlap in time.
 *
 * ## ⚠ Measured, then changed — the project's own rule
 *
 * | | before | after |
 * |---|---|---|
 * | `every_secretarium_instrument_plays` | 383 s | 29 s |
 * | `the_gate_suite` | 213 s | 39 s |
 * | `bake-oneshots` | 168 s | 15 s |
 * | `cargo test --workspace` | 417 s | **166 s** |
 *
 * The first three are `testing::in_parallel` inside the tests themselves. This
 * file is the fourth, and it is the only one that needed a script.
 *
 * ⚠ **It got slower twice before it got faster, and both were this file's own
 * bugs** — recorded at their call sites rather than tidied away, because each
 * one looked like a property of the suite: sixteen lanes × 32 threads each (over
 * ten minutes), and running the application binaries because `target.test` is
 * not the field that means "is this a test harness".
 *
 * ## ⛔ Two floors this cannot go under, and neither is a bug
 *
 * 1. **`the_factory_sounds_the_same` is minutes and must stay whole.** It hashes
 *    every factory preset's note, chord and release (TASK-312), and nearly all
 *    of its time is building the 1,661 devices, not rendering them. A sample of
 *    the roster would be a gate over whichever presets somebody thought to pick.
 *    ⚠ Until TASK-312 this floor was `wavelyne-synth`'s own ~60 s; the vendored
 *    copy left the workspace, and its tests are Freally MIDI Master's to run.
 * 2. **The build is still serial**, because it genuinely is one dependency
 *    graph. `--no-run` does it once, up front, and prints while it works.
 *
 * ## ⚠ How the binaries are found
 *
 * `cargo test --no-run --message-format=json-render-diagnostics` emits one JSON
 * line per artifact, and a test artifact carries `"executable"`. That is cargo's
 * documented machine interface — parsing `target/debug/deps` by filename would
 * pick up stale binaries from a previous layout and run them for ever.
 */

import { spawn, spawnSync } from 'node:child_process';
import { cpus } from 'node:os';
import { fileURLToPath } from 'node:url';
import { basename, dirname, join } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * ⚠ **One lane per core, and no more.** Each binary runs its own tests across
 * every core already, so oversubscribing turns a CPU-bound suite into a
 * scheduling contest. Half the cores is the safe middle: enough lanes to keep
 * the machine full while any one binary is single-threaded, few enough that two
 * fully-parallel binaries do not fight.
 */
const CORES = cpus().length || 4;

/**
 * ⛔⛔ **FOUR LANES, AND THE FIRST NUMBER WAS THE BUG.**
 *
 * ▶ The first draft ran `cores / 2` lanes — sixteen here — and every binary it
 * started called `available_parallelism()` and took all thirty-two cores for its
 * own hot loops. Five hundred threads on a thirty-two-core machine took the
 * suite from **417 seconds to over ten minutes**: slower than the serial run it
 * replaced, which is the whole reason this file measures before it claims.
 *
 * ⚠ **So the lanes are few and the cores are shared explicitly.** Four binaries
 * at once, each told through `WAVELYNE_TEST_LANES` how much of the machine it may
 * use. The two heavy binaries saturate the box on their own; the value of
 * concurrency here is the sixty-odd small ones that would otherwise each pay
 * process startup in single file.
 */
const LANES = 4;

/**
 * ⛔⛔ **THE BINARIES WHOSE ASSERTIONS READ A CLOCK RUN ALONE, AFTER THE LANES.**
 *
 * ▶ 2026-09-25, `ci:linux`: `the_profile` went red twice in one run — room
 * opening *"faster than linear"* (2 148 → 9 284 µs for twice the log) and saving
 * at 4.7 µs per operation against a bound of 2 — while its neighbours in the
 * other lanes were a 590 s and a 267 s binary holding every core. ⚠ Run alone on
 * the same tree it read 815 → 1 657 µs (2.03×) and 0.29–0.40 µs per operation:
 * linear, and far inside both bounds. ⛔ The gate had measured the machine,
 * which its own header says a wall-clock gate must not do — and best-of-three
 * cannot escape a neighbour that runs for ten minutes.
 *
 * ⚠ **So these run one at a time once the lanes have drained**, with the bounds
 * untouched. They are the ones with tight margins and short runs (about 17 s in
 * all). `audio_thread` stays in the lanes: its budget has 150× headroom, and its
 * 80 s would all be serial here.
 *
 * ⛔ **A name here that matches no binary is a failure** — a renamed test file
 * would otherwise drop back into the lanes without anybody noticing.
 */
const ALONE = [
  'the_profile',
  'two_hundred_tracks',
  'timelapse_replay_cost',
  'a_one_shot_loads_in_milliseconds',
  'cold_start_budget',
  'undo_is_unlimited',
];

/** A test binary's crate-target name: `the_profile-29ea2c1b…(.exe)` → `the_profile`. */
function targetName(path) {
  return basename(path).replace(/-[0-9a-f]+(\.exe)?$/i, '');
}

const environment = {
  ...process.env,
  CI: 'true',
  FORCE_COLOR: '1',
  // ⚠ Read by `wavelyne_dsp::testing::in_parallel`. A binary run directly, without
  // this runner, still sees no variable and takes the whole machine.
  WAVELYNE_TEST_LANES: String(Math.max(2, Math.floor(CORES / LANES))),
};

/** Build every test binary, once, and collect their paths. */
function build() {
  process.stdout.write('› building test binaries…\n');
  const started = Date.now();
  const built = spawnSync(
    'cargo',
    ['test', '--workspace', '--no-run', '--message-format=json-render-diagnostics'],
    { cwd: ROOT, env: environment, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
  );

  // ⛔ **A build failure is a failure**, and its diagnostics are on stderr where
  // `json-render-diagnostics` put them for exactly this reason.
  if (built.status !== 0) {
    process.stderr.write(built.stderr ?? '');
    process.stderr.write('\n⛔ the test binaries did not build.\n');
    process.exit(built.status ?? 1);
  }

  const executables = [];
  for (const line of (built.stdout ?? '').split('\n')) {
    if (line.trim() === '') continue;
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      // ⚠ Not every line is JSON when a build script prints. Skipping is right:
      // the artifacts we want are the ones that parse.
      continue;
    }
    // ⛔⛔ **`target.test`, AND LEAVING IT OUT HUNG THE RUN FOR TEN MINUTES.**
    //
    // ▶ `cargo test --no-run` reports an `executable` for every artifact it
    // built, **including the application binaries** — `freally-wavelyne.exe` and
    // `wavelyne-hostproc.exe`. The first draft ran them: the Tauri app opened a
    // window and sat there, and the plugin sidecar blocked on a pipe that was
    // never going to carry anything. 541 seconds in one lane, for a binary that
    // is not a test.
    //
    // ⛔⛔ **`profile.test`, NOT `target.test` — and the second one looked
    //     right and was wrong.**
    //
    // ⚠ `target.test` is the MANIFEST's `test = true` flag: *"would cargo build
    // a test harness for this target?"* It is true for a `[[bin]]` by default, so
    // filtering on it changed nothing and the app binaries ran a second time.
    // Verified against cargo's own output:
    //
    // ```text
    // freally-wavelyne.exe            target.test = true   profile.test = false
    // wavelyne_hostproc-ecd94429.exe  target.test = true   profile.test = true
    // ```
    //
    // `profile.test` is *"is this artifact the harness?"*, which is the question.
    if (
      message.reason === 'compiler-artifact' &&
      typeof message.executable === 'string' &&
      message.profile?.test === true
    ) {
      // ⛔⛔ **THE PACKAGE'S DIRECTORY, NOT THE WORKSPACE'S — AND GETTING THIS
      //     WRONG FAILED SIX TESTS THAT PASS UNDER CARGO.**
      //
      // ⚠ `cargo test` runs each binary with its working directory set to the
      // **package** root, and tests rely on it: `one_door_to_a_plugin` reads
      // `main.rs is beside this test`, which is only true from `src-tauri/`.
      // Running everything from the workspace root made six tests fail with
      // *"The system cannot find the file specified"* — a runner bug that would
      // have read as a real regression.
      //
      // ⚠ `manifest_path` is the package's `Cargo.toml`; its directory is the
      // cwd cargo would have used.
      executables.push({
        path: message.executable,
        cwd: dirname(message.manifest_path ?? join(ROOT, 'Cargo.toml')),
      });
    }
  }

  const seconds = ((Date.now() - started) / 1000).toFixed(1);
  process.stdout.write(`  built ${executables.length} binaries in ${seconds}s\n\n`);

  // ⛔ **Nothing found is a failure, not an empty pass.** `HANDOFF.md` trap 15:
  // a gate that selects nothing must never look like a pass — and a run that
  // executed zero test binaries would otherwise print a green summary.
  if (executables.length === 0) {
    process.stderr.write('⛔ cargo produced no test binaries at all.\n');
    process.exit(1);
  }
  return executables;
}

/** Run one binary, capturing its output so concurrent lanes do not interleave. */
function run(unit) {
  return new Promise((resolve) => {
    const started = Date.now();
    const executable = unit.path;
    // ⚠ **`--test-threads` is left alone.** Each binary decides for itself, and
    // the ones that matter already parallelise their own hot loops through
    // `wavelyne_dsp::testing::in_parallel`.
    const child = spawn(executable, [], { cwd: unit.cwd, env: environment });
    let output = '';
    child.stdout.on('data', (chunk) => (output += chunk));
    child.stderr.on('data', (chunk) => (output += chunk));
    child.on('error', (reason) => {
      resolve({ executable, code: 1, output: String(reason), ms: Date.now() - started });
    });
    child.on('close', (code) => {
      resolve({ executable, code: code ?? 1, output, ms: Date.now() - started });
    });
  });
}

/** Run everything, `LANES` at a time, and report. */
async function main() {
  const started = Date.now();
  const built = build();
  const queue = built.filter((unit) => !ALONE.includes(targetName(unit.path)));
  const solo = built.filter((unit) => ALONE.includes(targetName(unit.path)));
  const missing = ALONE.filter((name) => !solo.some((unit) => targetName(unit.path) === name));
  if (missing.length > 0) {
    process.stderr.write(
      `⛔ ALONE names ${missing.join(', ')}, which no test binary is — renamed? ` +
        'A wall-clock gate that falls back into the lanes measures its neighbours.\n',
    );
    process.exit(1);
  }
  const results = [];

  // ⚠ **A shared cursor, not fixed slices.** The binaries are wildly uneven —
  // `the_factory_sounds_the_same` is minutes and a dozen others are
  // milliseconds — so a lane takes the next one when it is free. Static slices
  // would leave one lane holding the two slow ones while the rest finished,
  // which is the same mistake `in_parallel` made on its first draft.
  let next = 0;
  const lane = async () => {
    for (;;) {
      const at = next++;
      if (at >= queue.length) return;
      const result = await run(queue[at]);
      results.push(result);
      const name = basename(queue[at].path);
      const mark = result.code === 0 ? '✓' : '✗';
      process.stdout.write(`  ${mark} ${name} · ${(result.ms / 1000).toFixed(1)}s\n`);
    }
  };
  await Promise.all(Array.from({ length: Math.min(LANES, queue.length) }, lane));

  // ⛔ The clock-reading binaries, one at a time, with the machine to themselves.
  for (const unit of solo) {
    const result = await run(unit);
    results.push(result);
    const mark = result.code === 0 ? '✓' : '✗';
    process.stdout.write(
      `  ${mark} ${basename(unit.path)} · ${(result.ms / 1000).toFixed(1)}s (alone)\n`,
    );
  }

  const failed = results.filter((result) => result.code !== 0);
  // ⛔ **Only a failing binary's output is printed, and all of it is.** Forty
  // binaries' worth of passing output buries the one that matters, and a runner
  // that summarised a failure without showing it makes people re-run serially
  // to find out what happened — which costs back everything this saved.
  for (const result of failed) {
    process.stderr.write(`\n──── ${result.executable} ────\n`);
    process.stderr.write(result.output);
  }

  const slowest = [...results].sort((a, b) => b.ms - a.ms).slice(0, 5);
  const wall = ((Date.now() - started) / 1000).toFixed(1);
  process.stdout.write(`\nslowest:\n`);
  for (const result of slowest) {
    const name = basename(result.executable);
    process.stdout.write(`  ${(result.ms / 1000).toFixed(1)}s  ${name}\n`);
  }
  process.stdout.write(
    `\n${results.length} binaries, ${LANES} lanes, ${wall}s wall${
      failed.length > 0 ? ` — ${failed.length} FAILED` : ''
    }\n`,
  );

  process.exit(failed.length > 0 ? 1 : 0);
}

await main();

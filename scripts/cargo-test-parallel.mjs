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
 * ⚠ **One exception, by name: the golden binaries' cache** (TASK-400C, the owner 2026-11-04).
 * A binary on `scripts/lib/test-cache.mjs`' list whose executable, golden files and platform
 * are byte for byte its last passing run's is reported *cached pass* and not run: its result is
 * a pure function of those, so running it again could only say the same. Anything changed runs
 * it, a failure takes its stamp away, and `WAVELYNE_TEST_CACHE=off` runs everything.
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
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { arch, availableParallelism, release } from 'node:os';
import { fileURLToPath } from 'node:url';
import { basename, dirname, join } from 'node:path';

import { clockLaunch } from './lib/clock-cores.mjs';
import { repoPath, walk } from './lib/files.mjs';
import {
  cacheable,
  cachedPass,
  CACHE_SWITCH,
  keyOf,
  mathLibraryCandidates,
  nextStamps,
  platformKey,
} from './lib/test-cache.mjs';
import {
  coresToUse,
  isHeavy,
  longestFirst,
  nextToRun,
  ranOneTest,
  threadsPerBinary,
} from './lib/test-lanes.mjs';
import {
  cargoSelections,
  parseShard,
  planShard,
  SHARD_VARIABLE,
  SPLIT_TESTS,
  testTargets,
} from './lib/test-shards.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/**
 * ⚠ **One lane per core, and no more.** Each binary runs its own tests across
 * every core already, so oversubscribing turns a CPU-bound suite into a
 * scheduling contest. Half the cores is the safe middle: enough lanes to keep
 * the machine full while any one binary is single-threaded, few enough that two
 * fully-parallel binaries do not fight.
 */
// ⚠ The cores this run may use, not the machine's: see `coresToUse` (2026-11-03).
const CORES = coresToUse(process.env, availableParallelism());

/**
 * ⚠ **Each binary's time in the last run**, so the longest start first (`longestFirst`,
 * 2026-11-03). In cargo's target folder: `target:clean` removing it costs one run in cargo's
 * order, nothing more.
 */
const TIMES = join(process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target'), 'cargo-test-times.json');

function readTimes() {
  try {
    const times = JSON.parse(readFileSync(TIMES, 'utf8'));
    return typeof times === 'object' && times !== null ? times : {};
  } catch {
    return {};
  }
}

/**
 * ⛔ **Each golden binary's last passing run** (`scripts/lib/test-cache.mjs`, TASK-400C): its
 * executable's, goldens' and platform's SHA-256s. In cargo's target folder, beside the times:
 * `target:clean` removing it costs one full run, nothing more.
 */
const STAMPS = join(process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target'), 'cargo-test-cache.json');

function readStamps() {
  try {
    return JSON.parse(readFileSync(STAMPS, 'utf8'));
  } catch {
    return undefined;
  }
}

const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

/**
 * Each golden's SHA-256, by its path from the repository root, `/`-joined (a folder: every file
 * under it, nothing skipped); `null` for a listed path that is not there.
 */
function goldenHashes(entry) {
  const hashes = new Map();
  for (const path of entry.goldens) {
    const full = join(ROOT, path);
    let files = [];
    if (existsSync(full)) {
      files = statSync(full).isDirectory() ? walk(full, { skip: new Set() }) : [full];
    }
    if (files.length === 0) hashes.set(path, null);
    for (const file of files) hashes.set(repoPath(file), sha256(file));
  }
  return hashes;
}

/** This machine, as a cached result must have been true on (`platformKey`). */
function thisPlatform() {
  const library = mathLibraryCandidates(process.platform, process.env).find((path) =>
    existsSync(path),
  );
  return platformKey({
    platform: process.platform,
    arch: arch(),
    release: release(),
    mathLibrary: library === undefined ? null : sha256(library),
  });
}

/**
 * ⛔ **Which built binaries are served from the cache**, and the key of each listed one that
 * runs (its stamp, if it passes). ⚠ A name two binaries share is never served: one stamp
 * cannot speak for both.
 */
function fromCache(built, stamps) {
  const cached = [];
  /** @type {Map<string, { name: string, key: import('./lib/test-cache.mjs').Key }>} */
  const keys = new Map();
  const platform = thisPlatform();
  for (const unit of built) {
    const name = targetName(unit.path);
    const entry = cacheable(name, process.env);
    if (entry === undefined) continue;
    if (built.filter((one) => targetName(one.path) === name).length !== 1) continue;
    const key = keyOf(sha256(unit.path), goldenHashes(entry), platform);
    if (cachedPass(stamps, name, key)) cached.push(unit);
    else keys.set(unit.path, { name, key });
  }
  return { cached, keys };
}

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
 *
 * ⚠ **Six since 2026-11-03, measured** (the owner: *"optimize my ci:local and
 * ci:linux for speed"*). On half the CPU the machine sat at 8–24 % through the
 * lanes: the 256 binaries are nearly all single-threaded, and four lanes of them
 * left most cores idle while the three lanes beside the factory binary held about
 * 650 s of work each. ⚠ The cap on threads stays: a heavy binary takes half the
 * cores (`threadsPerBinary`), not all of them, so the worst overlap is about 20
 * threads on 16, never the 500 on 32 above.
 */
const LANES = 6;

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
  // ⚠ 2026-11-03, `ci:linux`'s first run on six lanes: it sleeps a callback's 10 ms and needs
  // the sidecar's thread to answer within it, seven keyed requests of eight, and a starved
  // thread delivered four. A clock the lanes can take away, so it runs alone (0.4 s).
  'a_keyed_voice_allocates_nothing',
  // ⚠ 2026-11-03, `ci:local`'s first run on six lanes: a heavy block offers its lanes to two
  // spinning workers, and the calling thread renders whatever they have not taken (the audio
  // thread never waits on them). With the workers starved of a core, it rendered every lane
  // itself, and "a heavy block wakes the pool" and "the pool is free after a panic" read no
  // lane on a worker. The scheduler is a clock too, so it runs alone (1.8 s).
  'tracks_render_across_cores',
  // ⚠ 2026-11-12, M11's closeout: the devices' CPU benches, each a mean per block against a
  // quarter of its period. They held in the lanes until M11's preset gate (`the_preset_gate`,
  // 112 presets rendered on every core at once) shared the lanes with them: Wavelyne Storm's
  // Ultra read 27–33 % in the gate on a quiet machine, and under 25 % alone. Bounds untouched.
  'wave_one_within_its_budget',
  'wave_two_siren_within_its_budget',
  'wave_two_grain_layers_within_its_budget',
  'wave_two_storm_within_its_budget',
  'the_pair_within_its_budget',
  // ⚠ TASK-622/623: the two compressors at their heaviest, each block's least time over five
  // passes against a quarter of a 128-frame block — a clock, which the lanes would swamp.
  'the_compressors_within_their_budget',
  // ⚠ TASK-624: Wavelyne Limiter's CPU at its heaviest (Dense at 32×, the five-band mode at
  // 32×), the mean held under a quarter of a 128-frame block — a clock, swamped by a neighbour.
  'the_limiter_within_its_budget',
  // ⚠ TASK-638: the performance meter's per-track timing, held to 1 % of a 128-frame block — the
  // timing on against off, block by block on one plan, each block its least over five passes. A
  // difference of two means of about a microsecond, which a neighbour in the lanes would swamp.
  'the_track_timing_within_its_budget',
  // ⚠ Phase M14 (TASK-661, TASK-675): Wavelyne Wavetable's bench — eight voices of three 16-copy
  // oscillators, both filters and the factory rack, against half a 128-frame block; the engine
  // alone and the warped 2×/4× printed beside it. A clock the lanes can take away (about 60 s).
  'the_wavetable_within_its_budget',
  // ⚠ Phase M13 (TASK-650): Wavelyne Voice Changer's bench — its heaviest settings in both
  // latency modes against a quarter of a 128-frame block, a clock the lanes can take away.
  'the_voice_changer_within_its_budget',
  // ⚠ Phase M13 (TASK-649): Wavelyne Shaper's bench — all eleven shapers on in three bands, a mean
  // per 128-frame block against a quarter of it, a clock the lanes can take away.
  'the_shaper_within_its_budget',
  // ⚠ Phase M13 (TASK-655): every other M13 device's bench — each at its heaviest at its default
  // quality against a quarter of a 128-frame block, its best quality printed; a clock.
  'the_m13_devices_within_their_budgets',
  // ⚠ TASK-636: M12's devices at their heaviest, the same clock as the M13 bench above (ran in
  // the lanes after the merge and read 33 % for a 14 % EQ: its neighbours, not its maths).
  'the_m12_devices_within_their_budgets',
  // ⚠ The score bridge's calibration counts the clicks its worker heard inside a window: a clock
  // the lanes can take away (6 of 8 under load, 8 of 8 alone).
  'the_score_bridge_listens',
  // ⚠ A bar fingered in under 2 ms (wavelyne-score): a clock (4.1 ms under the lanes' load).
  'fingering_fixtures',
  // ⚠ TASK-437: not a clock but a PORT. It starts the real `wavelyne-mixsir`, which listens
  // on MixSir's fixed 7434 (the QR carries it), and so does `freally_wavelyne`'s phone test
  // below — two binaries in two lanes would take the port from each other (about 3 s).
  'the_sidecar_actually_serves',
];

/**
 * ⛔⛔ **CLOCK-READING TESTS INSIDE A SHARED BINARY, RUN ALONE THE SAME WAY** (2026-11-03).
 *
 * ▶ A test whose binary holds hundreds of others cannot leave the lanes with its binary; its
 * siblings run beside it on every core either way. `ci:linux`, the same night: the solved kernel
 * against the table read 3.8× of a 6× floor, the table's memory reads slowed by the cache
 * pressure of the crate's own suite, and a sidecar's delay test met a late child.
 *
 * ⚠ **So each is `#[ignore]`d where it lives, its reason naming this list, and run here by
 * itself after the lanes**: `<binary> --ignored --exact <test>`, its bounds untouched. ⛔ It
 * must report one test run and passed (`ranOneTest`): a renamed test fails here rather than
 * drop out of the run unseen.
 */
const ALONE_TESTS = [
  {
    binary: 'wavelyne_dsp',
    test: 'sample::tests::a_read_costs_a_fraction_of_solving_its_kernel',
  },
  { binary: 'wavelyne_dsp', test: 'sample::tests::a_read_costs_at_most_its_capped_kernel' },
  // ⚠ Wavelyne Sub's three qualities timed against each other: under the lanes' load Light read
  // dearer than Best (79 % against 37 %), the clock and not the order.
  { binary: 'wavelyne_dsp', test: 'devices::sub::tests::each_quality_is_measured' },
  {
    binary: 'wavelyne_host',
    test: 'sandbox::tests::the_live_voice_declares_the_delay_its_signal_really_has',
  },
  // ⚠ The app's wake-up clocks (review of M12–M14's gates): a worker answering a ring, a
  // parked or sleeping worker's pass count, Stop never waiting on speech. Each read a wall
  // clock the lanes took away (green alone, red under the lanes' full load).
  {
    binary: 'wavelyne_app',
    test: 'pacing::tests::a_switched_off_worker_parks_and_a_ring_brings_it_back',
  },
  { binary: 'wavelyne_app', test: 'pacing::tests::a_sleeping_worker_answers_a_ring_at_once' },
  { binary: 'wavelyne_app', test: 'pacing::tests::play_is_answered_at_once_and_then_every_tick' },
  { binary: 'wavelyne_app', test: 'retro::tests::the_worker_sleeps_until_something_needs_it' },
  { binary: 'wavelyne_app', test: 'score::speech::tests::stop_never_waits_for_speech_dispatcher' },
  // ⚠ The performance meter's own reading of this process: one thread spun for 1.5 s must read
  // at least 30 % of a thread. In the lanes it got less than a core (GitHub's Windows runner,
  // 2026-12-07: 0.065 where one thread is 0.075), so it runs alone, its bound untouched.
  { binary: 'wavelyne_app', test: 'perf::tests::the_os_layer_sees_this_process_working' },
  // ⚠ TASK-437: MixSir's port, not a clock — see `the_sidecar_actually_serves` in ALONE.
  {
    binary: 'freally_wavelyne',
    test: 'phone::tests::a_new_pairing_ends_the_old_and_stop_ends_the_last',
  },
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
  WAVELYNE_TEST_LANES: String(threadsPerBinary(CORES)),
};

/**
 * ⛔ **This job's shard of GitHub's Rust tests** (`WAVELYNE_TEST_SHARD=i/n`, set only by
 * `.github/workflows/ci.yml`; the owner, 2026-12-07), or `undefined`: every local run, which builds
 * and runs everything, as ever. `lib/test-shards.mjs` says what a shard holds.
 */
const SHARD = parseShard(process.env[SHARD_VARIABLE]);

/** The workspace's packages and targets, as cargo describes them (a shard's plan reads it). */
function workspace() {
  const described = spawnSync('cargo', ['metadata', '--no-deps', '--format-version', '1'], {
    cwd: ROOT,
    env: environment,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  if (described.status !== 0) {
    process.stderr.write(described.stderr ?? '');
    process.stderr.write('\n⛔ cargo metadata failed: the shard cannot be planned.\n');
    process.exit(described.status ?? 1);
  }
  return JSON.parse(described.stdout);
}

/**
 * Build every test binary, once, and collect their paths: the whole workspace, or a shard's share
 * (each of its selections one `cargo test --no-run`), every planned target checked built.
 */
function build() {
  process.stdout.write('› building test binaries…\n');
  const started = Date.now();
  if (SHARD === undefined) {
    const { executables } = buildOne(['--workspace']);
    return { executables: finish(executables, started), here: undefined, anywhere: undefined };
  }
  const metadata = workspace();
  const plan = planShard(testTargets(metadata), SHARD);
  const selections = cargoSelections(plan);
  process.stdout.write(
    `  shard ${SHARD.index}/${SHARD.count}: ${plan.targets.length} test targets ` +
      `(${plan.whole.length} packages whole, ${plan.parts.size} in part, split: ` +
      `${SPLIT_TESTS.map((one) => one.name).join(', ')})\n`,
  );
  const packageOf = new Map(metadata.packages.map((one) => [one.manifest_path, one.name]));
  const executables = [];
  const made = new Set();
  for (const selection of selections) {
    process.stdout.write(`  cargo test --no-run ${selection.join(' ')}\n`);
    const one = buildOne(selection);
    for (const unit of one.executables) {
      if (!executables.some((had) => had.path === unit.path)) executables.push(unit);
    }
    for (const artifact of one.artifacts) {
      made.add(`${packageOf.get(artifact.manifest_path)}:${artifact.target}`);
    }
  }
  // ⛔ **A planned target that built nothing is a failure**, not a test quietly left out: the
  // shards are only "every test" if each one builds all it was given.
  const unbuilt = plan.targets.filter((target) => !made.has(`${target.package}:${target.name}`));
  if (unbuilt.length > 0) {
    process.stderr.write(
      `⛔ shard ${SHARD.index}/${SHARD.count} planned ${unbuilt.length} target(s) cargo did not ` +
        `build as tests: ${unbuilt.map((t) => `${t.package}:${t.name}`).join(', ')}\n`,
    );
    process.exit(1);
  }
  // A binary's file name is its target's, `-` written `_`.
  const named = (targets) => new Set(targets.map((target) => target.name.replaceAll('-', '_')));
  return {
    executables: finish(executables, started),
    here: named(plan.targets),
    anywhere: named(testTargets(metadata)),
  };
}

/**
 * ⛔ On GitHub, a failing binary's output is printed the moment it fails, not only at the end: the
 * first public run was cut off at its time limit, and four red binaries' reasons went with it.
 */
const AT_ONCE = process.env.GITHUB_ACTIONS === 'true';

function tellAtOnce(result) {
  if (!AT_ONCE || result.code === 0) return;
  process.stderr.write(`\n──── ${result.executable} ────\n${result.output}\n`);
}

/** Report the build and refuse an empty one. */
function finish(executables, started) {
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

/** One `cargo test --no-run` over `selection`: its test executables, and every test artifact. */
function buildOne(selection) {
  const built = spawnSync(
    'cargo',
    ['test', ...selection, '--no-run', '--message-format=json-render-diagnostics'],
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
  const artifacts = [];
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
    // Every test harness built, by its package and target, so a shard can check it built all it
    // planned.
    if (message.reason === 'compiler-artifact' && message.profile?.test === true) {
      artifacts.push({ manifest_path: message.manifest_path, target: message.target?.name });
    }
  }
  return { executables, artifacts };
}

/**
 * Run one binary, capturing its output so concurrent lanes do not interleave. ⛔ A `clock` run
 * (the ones alone after the lanes) goes on `WAVELYNE_CLOCK_AFFINITY`'s cores when it is set
 * (`lib/clock-cores.mjs`): a budget read on the cores its line was set on.
 */
function run(unit, args = [], { clock = false } = {}) {
  return new Promise((resolve) => {
    const started = Date.now();
    const executable = unit.path;
    // ⚠ **`--test-threads` is left alone.** Each binary decides for itself, and
    // the ones that matter already parallelise their own hot loops through
    // `wavelyne_dsp::testing::in_parallel`.
    const launched = clock ? clockLaunch(executable, args) : { command: executable, args };
    const child = spawn(launched.command, launched.args, { cwd: unit.cwd, env: environment });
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
  const { executables: built, here, anywhere } = build();
  const results = [];

  // ⛔ The golden binaries whose executable, goldens and platform are their last passing run's
  // are not run again (`scripts/lib/test-cache.mjs`): said here, each by name, as a pass from
  // the cache. Anything else (a changed binary or golden, no stamp, a failed last run) runs.
  const stamps = readStamps();
  const { cached, keys } = fromCache(built, stamps);
  for (const unit of cached) {
    results.push({ executable: unit.path, code: 0, output: '', ms: 0, cached: true });
    process.stdout.write(
      `  ✓ ${basename(unit.path)} · cached pass (its binary and goldens are its last green ` +
        `run's; ${CACHE_SWITCH}=off runs it)\n`,
    );
  }
  const toRun = built.filter((unit) => !cached.includes(unit));

  // ⚠ The longest first, by the last run's times (`longestFirst`).
  const lanesQueue = toRun.filter((unit) => !ALONE.includes(targetName(unit.path)));
  const times = readTimes();
  const order = longestFirst(
    lanesQueue.map((unit) => targetName(unit.path)),
    times,
  );
  // ⚠ Two binaries can share a target name (a crate's lib tests and a bin's): each name takes
  // the next of its own, so every binary runs once.
  const byName = new Map();
  for (const unit of lanesQueue) {
    const name = targetName(unit.path);
    byName.set(name, [...(byName.get(name) ?? []), unit]);
  }
  const queue = order.map((name) => byName.get(name).shift());
  if (queue.length !== lanesQueue.length || queue.some((unit) => unit === undefined)) {
    process.stderr.write('⛔ the longest-first order lost a binary\n');
    process.exit(1);
  }
  const solo = toRun.filter((unit) => ALONE.includes(targetName(unit.path)));
  // ⚠ A shard holds only its own share of `ALONE`; every name must still be some target's.
  const unknown = anywhere === undefined ? [] : ALONE.filter((name) => !anywhere.has(name));
  const missing = [
    ...unknown,
    ...ALONE.filter((name) => here === undefined || here.has(name)).filter(
      (name) => !solo.some((unit) => targetName(unit.path) === name),
    ),
  ];
  if (missing.length > 0) {
    process.stderr.write(
      `⛔ ALONE names ${missing.join(', ')}, which no test binary is — renamed? ` +
        'A wall-clock gate that falls back into the lanes measures its neighbours.\n',
    );
    process.exit(1);
  }

  // ⚠ **A shared cursor, not fixed slices.** The binaries are wildly uneven —
  // `the_factory_sounds_the_same` is minutes and a dozen others are
  // milliseconds — so a lane takes the next one when it is free. Static slices
  // would leave one lane holding the two slow ones while the rest finished,
  // which is the same mistake `in_parallel` made on its first draft.
  // ⛔ And never more than `HEAVY_AT_ONCE` heavy binaries at once (`nextToRun`): a lane passes a
  // heavy one over for the next light one, or waits for a heavy slot when only heavy ones are left.
  const heavy = (unit) => isHeavy(targetName(unit.path), times);
  const pending = [...queue];
  let heavyRunning = 0;
  let waiting = [];
  const lane = async () => {
    for (;;) {
      if (pending.length === 0) return;
      const at = nextToRun(pending, heavy, heavyRunning);
      if (at < 0) {
        await new Promise((resolve) => waiting.push(resolve));
        continue;
      }
      const [unit] = pending.splice(at, 1);
      const isHeavyOne = heavy(unit);
      if (isHeavyOne) heavyRunning += 1;
      const result = await run(unit);
      if (isHeavyOne) {
        heavyRunning -= 1;
        const woken = waiting;
        waiting = [];
        for (const wake of woken) wake();
      }
      results.push(result);
      const name = basename(unit.path);
      const mark = result.code === 0 ? '✓' : '✗';
      process.stdout.write(`  ${mark} ${name} · ${(result.ms / 1000).toFixed(1)}s\n`);
      tellAtOnce(result);
    }
  };
  await Promise.all(Array.from({ length: Math.min(LANES, queue.length) }, lane));

  // ⛔ The clock-reading binaries, one at a time, with the machine to themselves.
  for (const unit of solo) {
    const result = await run(unit, [], { clock: true });
    results.push(result);
    const mark = result.code === 0 ? '✓' : '✗';
    process.stdout.write(
      `  ${mark} ${basename(unit.path)} · ${(result.ms / 1000).toFixed(1)}s (alone)\n`,
    );
    tellAtOnce(result);
  }

  // ⛔ The clock-reading tests inside shared binaries, one at a time (`ALONE_TESTS`). A shard runs
  // those of its own binaries; a binary no target is fails every shard.
  for (const { binary, test } of ALONE_TESTS) {
    if (here !== undefined && !here.has(binary) && anywhere?.has(binary)) continue;
    const unit = built.find((one) => targetName(one.path) === binary);
    const result =
      unit === undefined
        ? { executable: binary, code: 1, output: `⛔ no test binary is ${binary}\n`, ms: 0 }
        : await run(unit, ['--ignored', '--exact', test], { clock: true });
    if (result.code === 0 && !ranOneTest(result.output)) {
      result.code = 1;
      result.output += `\n⛔ ${test} did not run, once, and pass: renamed, or no longer ignored?\n`;
    }
    result.alone = test;
    results.push(result);
    const mark = result.code === 0 ? '✓' : '✗';
    process.stdout.write(`  ${mark} ${test} · ${(result.ms / 1000).toFixed(1)}s (alone)\n`);
    tellAtOnce(result);
  }

  // ⚠ This run's times, for the next run's order. A failure to write costs only the order.
  // ⚠ Not a test run alone: its time is one test's, never its binary's. ⚠ A binary served from
  // the cache keeps the time it last ran in: its next real run is that long.
  try {
    const next = Object.fromEntries(
      results
        .filter((result) => result.alone === undefined)
        .map((result) => [
          targetName(result.executable),
          result.cached === true ? times[targetName(result.executable)] : result.ms,
        ])
        .filter(([, ms]) => typeof ms === 'number'),
    );
    writeFileSync(TIMES, `${JSON.stringify(next, null, 2)}\n`);
  } catch {
    // The next run starts in cargo's order.
  }

  // ⛔ The golden binaries' stamps: a pass stamps it, a failure takes its stamp away
  // (`nextStamps`). A failure to write costs only the next run's cache.
  try {
    const ran = results
      .filter((result) => result.alone === undefined && keys.has(result.executable))
      .map((result) => ({ ...keys.get(result.executable), passed: result.code === 0 }));
    writeFileSync(STAMPS, `${JSON.stringify(nextStamps(stamps, ran), null, 2)}\n`);
  } catch {
    // The next run runs them all.
  }

  const failed = results.filter((result) => result.code !== 0);
  // ⛔ **Only a failing binary's output is printed, and all of it is.** Forty
  // binaries' worth of passing output buries the one that matters, and a runner
  // that summarised a failure without showing it makes people re-run serially
  // to find out what happened — which costs back everything this saved.
  for (const result of failed) {
    process.stderr.write(`\n──── ${result.executable} ────\n`);
    // ⚠ On GitHub it was printed the moment it failed (`tellAtOnce`): only its name again here.
    if (!AT_ONCE) process.stderr.write(result.output);
  }

  const slowest = [...results].sort((a, b) => b.ms - a.ms).slice(0, 5);
  const wall = ((Date.now() - started) / 1000).toFixed(1);
  process.stdout.write(`\nslowest:\n`);
  for (const result of slowest) {
    const name = basename(result.executable);
    process.stdout.write(`  ${(result.ms / 1000).toFixed(1)}s  ${name}\n`);
  }
  process.stdout.write(
    `\n${results.length} binaries${cached.length > 0 ? ` (${cached.length} cached)` : ''}, ` +
      `${LANES} lanes, ${wall}s wall${failed.length > 0 ? ` — ${failed.length} FAILED` : ''}\n`,
  );

  process.exit(failed.length > 0 ? 1 : 0);
}

await main();

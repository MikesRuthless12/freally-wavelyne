/**
 * ⛔⛔ **GITHUB'S RUST-TEST SHARDS** (the owner, 2026-12-07: *"split the Rust tests across parallel
 * jobs so each system finishes inside 90 minutes"*).
 *
 * ▶ Why: GitHub's first public run (47901808883) was cut off at 90 minutes on all three systems
 * inside `cargo test`: building the 403 test binaries took 17 min (Linux), 32 (macOS) and 42
 * (Windows) on their 3–4-core machines, and one test, `the_preset_gate`, ran 53 minutes by itself.
 *
 * ▶ So `.github/workflows/ci.yml` runs `cargo test` as N jobs per system, each with
 * `WAVELYNE_TEST_SHARD=i/N`, and `cargo-test-parallel.mjs` asks this file what shard `i` builds and
 * runs:
 *   - **a package whole**, by `-p`, when its tests are light: its library is built in one shard;
 *   - **a heavy package by its test targets** (`SPLIT_PACKAGE_ABOVE`), so one package's long tests
 *     do not hold one shard (MIDI Master's engine: 3,151 s of tests on GitHub's Linux machine);
 *   - **the split tests in every shard** (`SPLIT_TESTS`): each checks its own share of its items,
 *     read from the same variable (`wavelyne_dsp::testing::shard`).
 *
 * ⛔ The shards together run every test binary `cargo test --workspace` runs, exactly once (but the
 * split tests, once per shard): `scripts/test-shards.test.mjs` holds it. Locally nothing changes:
 * with no shard set, the runner builds and runs everything in one invocation, as the owner asked on
 * 2026-11-03 (*"without doing any sharding"*) for his own machine.
 */

/** The variable a shard job sets, `i/n`, 1-based. */
export const SHARD_VARIABLE = 'WAVELYNE_TEST_SHARD';

/**
 * ⛔ The tests every shard runs, each checking its own share of its items (read from
 * `SHARD_VARIABLE`). `the_preset_gate` checks every factory library's presets: 53 minutes alone on
 * GitHub's Linux machine; split by library, balanced by preset count.
 */
export const SPLIT_TESTS = [{ package: 'wavelyne-dsp', kind: 'test', name: 'the_preset_gate' }];

/**
 * Seconds each long test target took on GitHub's Linux runner (run 47901808883, 2026-12-07, six
 * lanes on four cores), by `package:target`. Anything not named counts `DEFAULT_SECONDS`. Only the
 * balance reads these: a wrong figure makes one shard slower, never a test skipped.
 */
export const SECONDS = {
  'wavelyne-explorer:find_similar_finds_its_variants': 981,
  'wavelyne-dsp:wavelyne_dsp': 724,
  'engine:modes': 621,
  'freally-library:variety': 569,
  'engine:melodic_variety': 475,
  'synth:synth': 416,
  'engine:bass': 376,
  'engine:counter': 253,
  'engine:melody': 243,
  'wavelyne-explorer:find_similar_corpus_is_byte_identical': 202,
  'engine:drum_variety': 187,
  'engine:bass808': 153,
  'wavelyne-dsp:the_amps_measured': 114,
  'engine:genre_songs': 104,
  'wavelyne-dsp:the_gate_suite': 103,
  'freally-library:bass_pitch': 103,
  'engine:lane_swap': 93,
  'engine:fills': 88,
  'wavelyne-dsp:every_control_is_heard_or_idle': 81,
  'wavelyne-app:the_vocal_chains_are_ready': 77,
  'wavelyne-app:wavelyne_app': 63,
  'freally-library:classic_pianos': 63,
  'engine:edge_cases': 57,
  'engine:drums_hats': 56,
  'engine:rolls': 56,
  'engine:chords': 54,
  'engine:every_bar_plays': 54,
  'wavelyne-wavetable:wavelyne_wavetable': 48,
  'wavelyne-app:the_busiest_studio': 48,
  'engine:drum_pitch': 46,
  'wavelyne-audio:audio_thread': 40,
  'engine:drums_core': 39,
  'wavelyne-dsp:the_wavetable_within_its_budget': 35,
  'wavelyne-studio:no_alloc': 34,
  'wavelyne-dsp:the_m12_devices_within_their_budgets': 26,
  'engine:arrange': 26,
  'freally-library:freally_library': 26,
  'wavelyne-studio:wavelyne_studio': 25,
  'wavelyne-amp:wavelyne_amp': 25,
  'engine:genre_invariants': 24,
  'wavelyne-dsp:the_drum_machine': 23,
  'wavelyne-score:listen_within_its_budget': 23,
};

/** A target not in `SECONDS`: most run in under a second. */
const DEFAULT_SECONDS = 1;

/** What building and linking one more test binary costs, on top of running it. */
const LINK_SECONDS = 3;

/** A package whose tests weigh more than this is split by its targets rather than kept whole. */
const SPLIT_PACKAGE_ABOVE = 1000;

/**
 * `"i/n"` → `{ index, count }`; nothing set → `undefined` (every local run).
 * @param {string | undefined} text
 */
export function parseShard(text) {
  if (text === undefined || text.trim() === '') return undefined;
  const match = /^\s*(\d+)\/(\d+)\s*$/.exec(text);
  const index = Number(match?.[1]);
  const count = Number(match?.[2]);
  if (match === null || index < 1 || count < 1 || index > count) {
    throw new Error(`${SHARD_VARIABLE}=${text} is not i/n with 1 <= i <= n`);
  }
  return { index, count };
}

/**
 * Every target `cargo test --workspace` makes a test binary of, from `cargo metadata --no-deps`:
 * the workspace's targets whose `test` is on, in the metadata's order.
 * @returns {{ package: string, kind: string, name: string }[]}
 */
export function testTargets(metadata) {
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((one) => members.has(one.id))
    .flatMap((one) =>
      one.targets
        .filter((target) => target.test === true)
        .map((target) => ({ package: one.name, kind: target.kind[0], name: target.name })),
    );
}

const keyOf = (target) => `${target.package}:${target.name.replaceAll('-', '_')}`;
const isSplit = (target) =>
  SPLIT_TESTS.some((one) => one.package === target.package && one.name === target.name);

/**
 * ⛔ **What shard `index` of `count` builds and runs**: `whole` packages (by `-p`), `parts` of
 * heavy packages (by their targets) and every split test; `targets` lists them all, once.
 * Balanced longest first, each unit to the lightest shard so far, ties to the lower shard and the
 * lower name, so the same workspace always gives the same plan.
 */
export function planShard(targets, { index, count }, seconds = SECONDS) {
  const weight = (target) => (seconds[keyOf(target)] ?? DEFAULT_SECONDS) + LINK_SECONDS;
  const byPackage = new Map();
  for (const target of targets) {
    if (isSplit(target)) continue;
    byPackage.set(target.package, [...(byPackage.get(target.package) ?? []), target]);
  }
  const units = [];
  for (const [name, own] of byPackage) {
    const total = own.reduce((sum, target) => sum + weight(target), 0);
    if (total > SPLIT_PACKAGE_ABOVE) {
      for (const target of own)
        units.push({ key: keyOf(target), weight: weight(target), targets: [target] });
    } else {
      units.push({ key: name, weight: total, targets: own, whole: name });
    }
  }
  units.sort((a, b) => b.weight - a.weight || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
  const loads = Array.from({ length: count }, () => 0);
  const mine = [];
  for (const unit of units) {
    let lightest = 0;
    for (let at = 1; at < count; at += 1) if (loads[at] < loads[lightest]) lightest = at;
    loads[lightest] += unit.weight;
    if (lightest + 1 === index) mine.push(unit);
  }
  const whole = mine.filter((unit) => unit.whole !== undefined).map((unit) => unit.whole);
  const parts = new Map();
  const chosen = mine.flatMap((unit) => unit.targets);
  for (const target of targets.filter(isSplit)) chosen.push(target);
  for (const target of chosen) {
    if (whole.includes(target.package)) continue;
    parts.set(target.package, [...(parts.get(target.package) ?? []), target]);
  }
  const ordered = targets.filter((target) => chosen.includes(target));
  return { targets: ordered, whole: whole.sort(), parts };
}

const FLAG = {
  lib: '--lib',
  'proc-macro': '--lib',
  bin: '--bin',
  test: '--test',
  bench: '--bench',
  example: '--example',
};

/**
 * The selections to hand `cargo test --no-run`, one invocation each: the whole packages together,
 * then each package's share by its targets.
 * @returns {string[][]}
 */
export function cargoSelections(plan) {
  const out = [];
  if (plan.whole.length > 0) out.push(plan.whole.flatMap((name) => ['-p', name]));
  for (const [name, own] of [...plan.parts].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
    const args = ['-p', name];
    for (const target of own) {
      const flag = FLAG[target.kind];
      if (flag === undefined) throw new Error(`${name}: a ${target.kind} target cargo cannot name`);
      args.push(...(flag === '--lib' ? [flag] : [flag, target.name]));
    }
    out.push(args);
  }
  return out;
}

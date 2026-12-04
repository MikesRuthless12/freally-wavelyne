#!/usr/bin/env node
/**
 * `npm run ci:local` — the gates, in CI's own environment.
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
 *   `--slow`   also run the slow gates — `cargo deny`'s advisories (minutes,
 *              and it wants the network) and `parity` (the WASM/native numeric
 *              probe)
 *   `--playwright`  also run the Playwright gates — `e2e`, `sweep` and
 *              `docs-shots`, off by default since 2026-10-17 (see
 *              `PLAYWRIGHT_BY_DEFAULT` in `scripts/lib/ci-plan.mjs`)
 *   `--only=`  comma-separated gate ids — how CI selects a job's share
 *   `--list`   print the gate ids and exit
 */

import { existsSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';

import {
  DENY_ON_WINDOWS,
  PLAYWRIGHT_GATES,
  PLAYWRIGHT_JSON,
  asideFor,
  containerSkip,
  flakyFrom,
  onlyFrom,
  playwrightOn,
  quietFor,
  selectGates,
  sideLanesFrom,
} from './lib/ci-plan.mjs';
import {
  countsOf,
  gateLine,
  legOf,
  noGateLine,
  startLine,
  summaryLine,
  tableRow,
} from './lib/ci-report.mjs';
import { clockLaunch } from './lib/clock-cores.mjs';
import { ROOT } from './lib/files.mjs';
import { denylistAbsent } from './lib/private-docs.mjs';
import { launch, launchAsync } from './lib/spawn.mjs';
import { readVersions } from './lib/version.mjs';

const argv = process.argv.slice(2);
const RUN_SLOW = argv.includes('--slow');
const RUN_PLAYWRIGHT = playwrightOn(argv);
const ONLY = onlyFrom(argv);

/**
 * ⛔⛔ **A RUN THAT STOPS BEFORE ITS FIRST GATE STILL ENDS ON ITS LAST LINE.**
 * Every refusal below (the Playwright list, an `--only` id, the plan, the
 * version pre-flight) says why on stderr and then comes here, so the run's
 * last line is the summary, 0 of 0 and why. ▶ Until it did, `ci-gates.mjs
 * watch` never saw a summary in a log that had already ended, and polled it
 * forever. ⚠ Not `--list`: that is a question, not a run, and its output is
 * the gate ids, which a summary line would only get in the way of.
 * `scripts/ci-report.test.mjs` holds every `process.exit(1)` here to this.
 *
 * @param {string} reason
 * @returns {never}
 */
function noGateRan(reason) {
  process.stdout.write(`\n${noGateLine(legOf(process.env), reason, process.uptime())}\n`);
  process.exit(1);
}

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
 * list.** `scripts/cicoverage.test.mjs` requires every gate id here to be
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
  // ⛔ TASK-424: a budget measured in microseconds on a shared two-core runner
  // reads the runner, not the code.
  'studio-budget':
    'a wall-clock bench of the audio thread against PRD § 7, held on the reference machine in ci:local --slow',
  // ⛔ The flagship register is a private document (git-ignored), so a runner has none to count:
  // there the gate could only print SKIPPED. It runs where the register is.
  'flagship-register':
    'the register is private and git-ignored — CI has none to count; ci:local holds it',
  // ⛔ The owner, 2026-12-04: the clean-room denylist never goes public, so it is in no file a
  // runner checks out (`scripts/lib/private-docs.mjs`). It runs on his PC, where the list is.
  'clean-room':
    'the denylist is private (freally-private-docs) — a hosted runner has none; ci:local holds it',
};

/**
 * ⛔ **Why the studio's budget runs on the Windows leg and not in `ci:linux`'s
 * container** — TASK-424. PRD § 7's line is the reference laptop's, and the
 * container is that laptop's WSL VM, capped at 7.25 GB and sharing its cores
 * with whatever else the machine runs: a microsecond figure there is the VM's.
 */
const STUDIO_ON_WINDOWS =
  'a wall-clock budget of the reference machine, held by the Windows leg; ' +
  "the container's cores are the VM's";

/**
 * The set. Order is deliberate: cheapest and most likely to fail first, so
 * a broken tree reports in seconds rather than after the e2e suite.
 *
 * ⚠ **The plugin-host conformance harness joined in Phase 6**, and it is the
 * only gate that drives a shipped BINARY rather than a library.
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
  // ⚠ Through `scripts/bake-oneshots.mjs` since 2026-11-03 (the owner: *"optimize
  // my ci:local and ci:linux for speed"*): it builds the bake and skips the render
  // only when the binary and every clip are, by SHA-256, the ones its last bake
  // recorded; anything else bakes again from an empty folder. Never a leftover.
  {
    id: 'oneshots',
    title: 'Bake the instrument one-shots',
    command: 'node',
    args: ['scripts/bake-oneshots.mjs'],
  },
  // ⛔ One package at a time (425.4): `cargo fmt --all --check` gave rustfmt the whole
  // workspace's targets on one command line, past Windows' 32 767 characters (os error 206).
  {
    id: 'fmt',
    side: true,
    title: 'cargo fmt',
    command: 'node',
    args: ['scripts/cargo-fmt-check.mjs'],
  },
  {
    id: 'typecheck',
    side: true,
    heavy: true,
    title: 'TypeScript',
    command: 'npm',
    args: ['run', '--silent', 'typecheck'],
  },
  // ⚠ `npm run lint` names its own heap (`--max-old-space-size=5120`). Node sizes its default
  // from the memory it sees: 4 GiB on the owner's PC, about 2 GiB in ci:linux's 7 GB container,
  // and the typed lint of the merged M12–M14 tree peaks at about 4.3 GB, so the container's
  // ESLint died out of memory (2026-11-15) while Windows' passed.
  {
    id: 'lint',
    side: true,
    heavy: true,
    title: 'ESLint',
    command: 'npm',
    args: ['run', '--silent', 'lint'],
  },
  {
    id: 'format',
    side: true,
    title: 'Prettier',
    command: 'npm',
    args: ['run', '--silent', 'format:check'],
  },
  {
    id: 'names',
    side: true,
    title: 'Product names',
    command: 'node',
    args: ['scripts/check-product-names.mjs'],
  },
  // ⛔ TASK-341, the owner's rule of 2026-10-12: no private document in what a
  // commit carries, and no task id or private file name on the site. ⚠ Not left
  // to `docs-site`: that gate decides which shapes are served, this one what
  // they may say, and a planning file outside `docs/` is public too.
  {
    id: 'private-docs',
    side: true,
    title: 'No private document is public',
    command: 'node',
    args: ['scripts/check-no-private-docs.mjs'],
  },
  {
    id: 'commands',
    side: true,
    title: 'Every command is reachable',
    command: 'node',
    args: ['scripts/check-commands.mjs'],
  },
  // ⛔ TASK-319A: `e2e/app/coverage.json`, every feature the app leg will
  // drive, held in its shape until Phase MR adds "every feature has its spec".
  {
    id: 'app-coverage',
    side: true,
    title: 'Every feature is in coverage.json',
    command: 'node',
    args: ['scripts/check-app-coverage.mjs'],
  },
  // ⛔ TASK-602 (PRD FR-192): the flagship register counted — every device with its row, every
  // started phase's references dated and sourced. `--closeout` because ci:local IS the closeout's
  // run: the closing phase's features built and its libraries at their counts, or red.
  {
    id: 'flagship-register',
    side: true,
    title: 'The flagship register is counted',
    command: 'node',
    args: ['scripts/check-flagship-register.mjs', '--closeout'],
    privateInput: denylistAbsent,
  },
  // ⛔ TASK-603 (PRD FR-193): nobody else's name ships — the never-use list over all 18 UI
  // catalogues and the docs site. The registry's own names, labels and choices and every factory
  // preset's name are the Rust half, `the_clean_room.rs`, which the cargo gates run.
  {
    id: 'clean-room',
    side: true,
    title: 'Nobody else’s name ships',
    command: 'node',
    args: ['scripts/check-clean-room.mjs'],
    privateInput: denylistAbsent,
  },
  // ⛔ TASK-405 (PRD FR-115): live listening saves no audio — its code reaches
  // for no file but `listen.json`, and the lessons' page opens no microphone.
  {
    id: 'listen-private',
    side: true,
    title: 'Listening saves no audio',
    command: 'node',
    args: ['scripts/check-listen-private.mjs'],
  },
  {
    id: 'relay-kinds',
    side: true,
    title: 'The wire verbs match across the seam',
    command: 'node',
    args: ['scripts/check-relay-kinds.mjs'],
  },
  {
    id: 'denylist',
    side: true,
    title: 'No AI · no telemetry · no HTTP',
    command: 'node',
    args: ['scripts/check-denylist.mjs'],
  },
  {
    id: 'licences',
    side: true,
    title: 'Licences + credits drift',
    command: 'node',
    args: ['scripts/check-licences.mjs', '--check'],
  },
  {
    id: 'hardware-art',
    side: true,
    title: "The hardware set is the playbook's",
    command: 'node',
    args: ['scripts/sync-fader-art.mjs', '--check'],
  },
  // ⛔ TASK-865: the VU meter, rendered once in the playbook's Blender scene.
  {
    id: 'meter-art',
    side: true,
    title: "The meters are the playbook's",
    command: 'node',
    args: ['scripts/sync-meter-art.mjs', '--check'],
  },
  {
    id: 'ui-kit',
    side: true,
    title: 'The Freally UI kit is synced, never edited',
    command: 'node',
    args: ['scripts/check-ui-kit.mjs'],
  },
  // ⛔ The owner, 2026-10-23: the ring and dot cursor in every Freally app,
  // synced byte for byte from `Freally Bugs/cursor-kit` (TASK-339).
  {
    id: 'cursor-kit',
    side: true,
    title: 'The Freally cursor kit is synced, never edited',
    command: 'node',
    args: ['scripts/check-cursor-kit.mjs'],
  },
  // ⛔ The owner, 2026-11-16: every drawing in every Freally app with one pen, synced
  // byte for byte from `Freally Bugs/plot-kit` (THE FLEET DISPLAY, TASK-679I).
  {
    id: 'plot-kit',
    side: true,
    title: 'The Freally plot kit is synced, never edited',
    command: 'node',
    args: ['scripts/check-plot-kit.mjs'],
  },
  // ⛔ The owner, 2026-11-17: every app opens with its own intro, "a Freally staple": the engine
  // and this app's scene, synced byte for byte from `Freally Bugs/intro-kit`.
  {
    id: 'intro-kit',
    side: true,
    title: 'The Freally intro kit is synced, never edited',
    command: 'node',
    args: ['scripts/check-intro-kit.mjs'],
  },
  // ⛔ The owner, 2026-11-17: every app's EULA form looks like Freally File Manager's, synced
  // byte for byte from `Freally Bugs/eula-kit` (TASK-679N).
  {
    id: 'eula-kit',
    side: true,
    title: 'The Freally EULA kit is synced, never edited',
    command: 'node',
    args: ['scripts/check-eula-kit.mjs'],
  },
  {
    id: 'ui-sfx',
    side: true,
    title: "The interface sounds are the playbook's",
    command: 'node',
    args: ['scripts/sync-ui-sfx.mjs', '--check'],
  },
  // ⛔ TASK-361B (owner, 2026-10-28: *"Its own v1.0.0 first"*): which build of
  // MIDI Master, Flipcopy and Takelight the installer carries. ⚠ The lock
  // alone, so it runs in `ci:linux`'s container and `ci.yml`'s policy job too;
  // the stage is release:local's.
  {
    id: 'bundled-pins',
    side: true,
    title: 'The bundled plugins are pinned by tag and hash',
    command: 'node',
    args: ['scripts/check-bundled-pins.mjs'],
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
    // ⛔ Its build and its tests read the staged sandbox and the baked one-shots: a selection
    // of it alone runs those first (676's ci:linux re-run, 2026-11-22). ⚠ And it has the machine
    // to itself: nothing runs in the side lane while it does (its tests time themselves).
    needs: ['hostproc', 'oneshots'],
    quiet: true,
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
    //
    // ⚠ **Save the golden binaries whose last green run is still true**
    // (TASK-400C, 2026-11-04): one on `scripts/lib/test-cache.mjs`' list whose
    // executable, goldens and platform are byte for byte that run's is said as
    // *cached pass*, by name; any change runs it, and a failure takes its stamp
    // away. `WAVELYNE_TEST_CACHE=off` runs every one.
  },
  // ⛔⛔ **TASK-424 — THE BUSIEST STUDIO WITHIN ITS BUDGET** (PRD § 7, *The
  // studio (M6)*): nothing allocated, eight cards' poll inside the frame, the
  // masters at four times real time, and the audio thread's 95th percentile
  // against a quarter of the period, read and printed (its own test, which
  // holds that line, is out while TASK-424 is open) —
  // `crates/wavelyne-app/tests/the_busiest_studio.rs`. ⚠ A wall-clock bench:
  // `#[ignore]`d from the lanes (`cargo-test` would time its neighbours), so
  // `--slow` only, here after them with the machine to itself, its two tests
  // one at a time; the profile beside them is by hand. Already built by
  // `cargo-test`'s `--no-run`.
  {
    id: 'studio-budget',
    title: 'The busiest studio within its budget',
    command: 'cargo',
    args: [
      'test',
      '-p',
      'wavelyne-app',
      '--test',
      'the_busiest_studio',
      '--',
      '--ignored',
      '--test-threads=1',
      '--nocapture',
      // ⛔ The line's own test, `the_busiest_studio_holds_prd_7s_line`, is
      // out of this list while TASK-424 is open (the owner's choice of what
      // sound to give for it); the test above prints its reading every run.
      'the_busiest_studio_plays_allocating_nothing_its_cards_inside_the_frame',
      'the_busiest_studios_masters_are_made_at_four_times_real_time',
    ],
    slow: true,
    notInTheContainer: STUDIO_ON_WINDOWS,
    // ⛔ A clock read: on `WAVELYNE_CLOCK_AFFINITY`'s cores when it is set (`lib/clock-cores.mjs`).
    clock: true,
  },
  {
    id: 'bindings',
    title: 'ts-rs bindings drift',
    // ⛔ The export builds the app, which bundles the staged sandbox: `--only=bindings` failed in
    // the container without it (2026-11-23 21:18).
    needs: ['hostproc'],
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
    side: true,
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
  // ⛔⛔ **`needs: ['build']` ON EVERY PLAYWRIGHT GATE — CRH11, 2026-09-24.**
  // ▶ Playwright serves the BUILT front end, so `--only=e2e` on its own tested
  // whatever `dist/` was on disk: the bundle from before the change being
  // checked. A selection now gets `build` added in front, and says so.
  // ⚠ `playwright: true` is what makes the runner read the JSON reporter's
  // flaky count afterwards — CRH12.
  {
    id: 'e2e',
    title: 'Playwright e2e',
    command: 'npx',
    // ⛔ A **project**, not a file list. Naming spec files here meant a new
    // spec was invisible to CI — green, and never run. See the comment on
    // `projects` in `playwright.config.ts`.
    args: ['playwright', 'test', '--project=e2e'],
    needs: ['build'],
    playwright: true,
  },
  {
    id: 'sweep',
    title: '18 locales × 2 themes',
    command: 'npx',
    args: ['playwright', 'test', '--project=sweep'],
    needs: ['build'],
    playwright: true,
  },
  {
    // ⛔⛔ **THE PUBLIC SITE — TASK-130 … TASK-132A.**
    //
    // ▶ `docs/` is the published site, so it is the one thing here a stranger
    // reads first and the only one where a mistake is public the moment it is
    // published. It is built by the Freally site kit, and this gate runs
    // `node docs/kit/build.mjs --check` first (the kit intact, every page and
    // catalogue current, every language complete, no broken link), then the
    // owner's rules: dark only, no downloads, eighteen languages, the "Done"
    // pills, free today and may be sold; the ladder agreeing with CHANGELOG.md
    // in both directions; every screenshot described and every description used.
    id: 'docs-site',
    side: true,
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
    // ⛔ `DOCS_SHOTS=check`, said out loud although it is now the default. It
    // was load-bearing when write was the default (until 2026-09-24, CRH10):
    // without it the same command **rewrote** `docs/img/`, so the gate would
    // have passed by overwriting the thing it was meant to compare. ⚠ Kept
    // explicit so that a future change of default cannot quietly turn this gate
    // into a writer — `docsShotsMode` refuses anything but `check`/`write`.
    id: 'docs-shots',
    title: 'Documentation screenshots still match',
    command: 'npx',
    args: ['playwright', 'test', '--project=docs-shots'],
    env: { DOCS_SHOTS: 'check' },
    needs: ['build'],
    playwright: true,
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
  // ⛔ High and above, with the one advisory the owner allowed by name
  // (`scripts/check-npm-audit.mjs`, 2026-10-25).
  {
    id: 'npm-audit',
    title: 'npm audit',
    command: 'node',
    args: ['scripts/check-npm-audit.mjs'],
  },
  // ⛔⛔ **The bans, the licences and the sources, on every run** (2026-10-28).
  // ▶ All of `cargo deny` ran only with `--slow`, so a git source and a licence
  // `deny.toml` did not allow stayed red for three days and nobody saw it.
  // These three read `Cargo.lock` and `deny.toml`; only the advisories below
  // fetch a database. ⚠ On the Windows leg only: see `DENY_ON_WINDOWS`.
  {
    id: 'cargo-deny',
    title: 'cargo deny (bans, licences, sources)',
    command: 'cargo',
    args: ['deny', 'check', 'bans', 'licenses', 'sources'],
    notInTheContainer: DENY_ON_WINDOWS,
  },

  // ── Slow and optional: minutes, and it wants the network ─────────────────
  //
  // ⛔ **`cargo audit` is deliberately NOT a gate.** It reads the same RustSec
  // advisory database `cargo deny check advisories` does, so running both is
  // two answers to one question — and they would not even agree, because
  // `deny.toml` deliberately scopes *unmaintained* advisories to
  // workspace-direct crates and `cargo audit` has no such setting. One tool,
  // configured once, in a file that carries its reasons.
  {
    id: 'advisories',
    title: 'cargo deny advisories',
    command: 'cargo',
    args: ['deny', 'check', 'advisories'],
    slow: true,
    notInTheContainer: DENY_ON_WINDOWS,
  },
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
/**
 * ⛔ **The gates marked `playwright: true` are the ones `PLAYWRIGHT_GATES`
 * names.** The mark decides what the switch skips here; the list decides
 * whether `ci-linux.mjs` installs a browser. A fourth Playwright gate on only
 * one of them would run in a container with no Chromium, or never be skipped.
 */
const marked = GATES.filter((gate) => gate.playwright === true).map((gate) => gate.id);
if (marked.join(',') !== PLAYWRIGHT_GATES.join(',')) {
  process.stderr.write(
    `\n⛔ The Playwright gates disagree: GATES marks ${marked.join(', ')}, ` +
      `PLAYWRIGHT_GATES in scripts/lib/ci-plan.mjs names ${PLAYWRIGHT_GATES.join(', ')}.\n` +
      'No gate ran.\n',
  );
  noGateRan('the Playwright gates in GATES and PLAYWRIGHT_GATES disagree');
}

if (ONLY !== undefined) {
  const known = new Set(GATES.map((gate) => gate.id));
  const unknown = ONLY.filter((id) => !known.has(id));
  if (unknown.length > 0) {
    process.stderr.write(
      `\n\u26d4 --only names ${unknown.length} gate(s) that do not exist: ${unknown.join(', ')}\n` +
        `   known gates: ${[...known].join(', ')}\n\n` +
        'No gate ran. A selection that matches nothing must never look like a pass.\n',
    );
    noGateRan(`--only names gates that do not exist: ${unknown.join(', ')}`);
  }
}

if (argv.includes('--list')) {
  for (const gate of GATES) {
    process.stdout.write(
      `${gate.id.padEnd(14)} ${gate.title}${gate.slow === true ? '  (--slow)' : ''}` +
        `${gate.playwright === true && !RUN_PLAYWRIGHT ? '  (--playwright)' : ''}` +
        `${gate.needs === undefined ? '' : `  (needs ${gate.needs.join(', ')})`}\n`,
    );
  }
  process.exit(0);
}

/**
 * ⛔⛔ **A SELECTION RUNS WHAT ITS GATES NEED — CRH11.** `--only=e2e` used to
 * run Playwright over whatever `dist/` was on disk. `selectGates` adds the
 * prerequisite in `GATES` order, and the line below says so, so nobody reads a
 * build in the table and wonders who asked for it.
 */
let plan;
try {
  plan = selectGates(GATES, ONLY);
} catch (error) {
  const message = error instanceof Error ? error.message : String(error);
  process.stderr.write(`\n${message}\nNo gate ran.\n`);
  noGateRan(`the plan does not hold: ${message.replace(/^⛔\s*/, '')}`);
}
for (const { id, for: dependents } of plan.added) {
  process.stdout.write(
    `▶ --only did not name ${id}; running it first, because ${dependents.join(', ')} ` +
      `${dependents.length === 1 ? 'tests' : 'test'} its output — without it they would ` +
      'check a stale build.\n',
  );
}

// ⚠ Every gate is started through `launch` from `scripts/lib/spawn.mjs`, which
// carries the two Windows traps it exists to avoid — `.cmd` shims that need a
// shell, and DEP0190's unescaped `shell: true` + args array.

/**
 * Is the executable on PATH? A missing tool is reported, never silently skipped.
 *
 * ⚠ Memoised by command name. Every gate runs one of four executables, and the
 * `npm`/`npx` ones go through a shell on Windows at ~300 ms a spawn — 2.8 s of
 * the runner's 2.9 s of overhead was asking the same four questions once per
 * gate.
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
 * ⚠ It is a pre-flight rather than one more gate: a tree whose own manifests
 * disagree about what it is should not get as far as running tests.
 *
 * ⚠ Both versions come from `readVersions` in `scripts/lib/version.mjs` — the
 * reader `check-version.mjs` and `release-upload.mjs` use — so the edit-time
 * check and the release-time one cannot disagree about what `Cargo.toml` says.
 */
function preflight() {
  const { cargo, npm } = readVersions(ROOT);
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
  noGateRan('the version number disagrees with itself');
}

const results = [];
const startedAll = process.hrtime.bigint();

/**
 * ⛔⛔ **EVERY GATE SAID THE MOMENT IT FINISHES — TASK-336.** The owner hears
 * each gate pass or go red while the run goes on, from `ci-gates.mjs watch`
 * reading this line (`scripts/lib/ci-report.mjs` has the shapes). ⚠ After a
 * newline of its own: a gate's output need not end in one, and a line that does
 * not start with `▶` is not read at all.
 */
function finish(result) {
  results.push(result);
  process.stdout.write(`\n${gateLine(result)}\n`);
}

/**
 * ⛔ **One gate, run.** In the main lane its output goes to the console as it comes; in the side
 * lane (`aside`, see `sideLanesFrom` in `scripts/lib/ci-plan.mjs`) it is held, and printed whole,
 * under its own start line, when the gate ends, so two gates' lines never interleave.
 *
 * @returns {Promise<object>} the gate's result, for {@link finish}
 */
async function runGate(gate, aside) {
  if (!aside) process.stdout.write(`\n${startLine(gate.title)}\n`);
  // ⚠ A report left by an earlier run must never be read as this one's.
  // Playwright empties `test-results/` when it starts, but not if it dies
  // before starting — so the file is removed here, first.
  const report = join(ROOT, PLAYWRIGHT_JSON);
  if (gate.playwright === true) rmSync(report, { force: true });
  const started = process.hrtime.bigint();
  const launched =
    gate.clock === true
      ? clockLaunch(gate.command, gate.args)
      : { command: gate.command, args: gate.args };
  const run = await launchAsync(launched.command, launched.args, {
    cwd: ROOT,
    // ⚠ `gate.env` is a per-gate addition, not a replacement: `CI=true` and the
    // rest of the environment still apply. It exists for the documentation
    // screenshots, which are the same command in two modes — one writes files
    // into the repository and one compares. A gate that ran the writing mode
    // would make `ci:local` mutate the tree it is checking.
    env: { ...ENVIRONMENT, ...(gate.env ?? {}) },
    capture: aside,
  });
  if (aside) process.stdout.write(`\n${startLine(gate.title)}\n${run.output}`);
  const seconds = Number(process.hrtime.bigint() - started) / 1e9;
  // ⛔⛔ **WHAT A GREEN PLAYWRIGHT RUN WAS HIDING — CRH12.** Under `CI` a test
  // that fails and passes its retry counts as passed. `flakyFrom` answers
  // `undefined`, never 0, when the report is missing — and that is said too.
  const flaky =
    gate.playwright === true
      ? flakyFrom(existsSync(report) ? readFileSync(report, 'utf8') : undefined)
      : undefined;
  const notes = [
    ...(run.status === 0 ? [] : [`exit ${run.status ?? 'signal'}`]),
    ...(gate.playwright === true && flaky === undefined
      ? [`flaky count unknown — no ${PLAYWRIGHT_JSON}`]
      : []),
    ...(flaky !== undefined && flaky > 0 ? [`(${flaky} flaky)`] : []),
  ];
  return {
    ...gate,
    state: run.status === 0 ? 'passed' : 'failed',
    seconds,
    ...(gate.playwright === true ? { flaky } : {}),
    ...(notes.length === 0 ? {} : { note: notes.join('  ') }),
  };
}

/**
 * ⛔⛔ **THE SIDE LANE** (the owner, 2026-11-22: CI to the fullest; rebuilt 2026-12-04 after the
 * recovery lost it). A gate marked `side: true` runs beside the main lane, up to `SIDE_LANES` at
 * once; a gate that reads a clock, wants the machine to itself, needs another or opens a browser
 * waits for the side lane to empty first (`quietFor`). Every gate's line is still printed the
 * moment it finishes, whichever lane it ran in.
 */
const SIDE_LANES = sideLanesFrom(process.env);
const inTheSideLane = new Set();
process.stdout.write(
  `side lane: ${SIDE_LANES === 0 ? 'off' : `${SIDE_LANES} beside the main lane`}\n`,
);

for (const gate of plan.selected) {
  const away = containerSkip(gate, process.env);
  if (away !== undefined) {
    finish({ ...gate, state: 'skipped', note: away });
    continue;
  }
  // ⛔ A gate whose private input is not on this machine (the clean-room denylist, the owner's
  // since 2026-12-04) could not look: `skip`, with why, never a pass.
  const unmet = gate.privateInput?.(process.env);
  if (unmet !== undefined) {
    finish({ ...gate, state: 'skipped', note: unmet });
    continue;
  }
  if (gate.slow === true && !RUN_SLOW && ONLY === undefined) {
    finish({ ...gate, state: 'skipped', note: 'slow — run with --slow' });
    continue;
  }
  // ⚠ Same shape as `--slow`: an explicit `--only=e2e` still runs it.
  if (gate.playwright === true && !RUN_PLAYWRIGHT && ONLY === undefined) {
    finish({ ...gate, state: 'skipped', note: 'Playwright is off — run with --playwright' });
    continue;
  }
  if (!isAvailable(gate.command)) {
    // ⛔ Not a skip. A gate that cannot run has not passed, and a runner that
    // quietly downgrades a missing tool to "fine" is how a supply-chain check
    // stops running on somebody's machine for six months.
    finish({ ...gate, state: 'failed', note: `\`${gate.command}\` is not on PATH` });
    continue;
  }

  if (SIDE_LANES > 0 && asideFor(gate, process.env)) {
    while (inTheSideLane.size >= SIDE_LANES) await Promise.race(inTheSideLane);
    const job = runGate(gate, true).then((result) => {
      finish(result);
      inTheSideLane.delete(job);
    });
    inTheSideLane.add(job);
    continue;
  }
  if (quietFor(gate)) await Promise.all(inTheSideLane);
  finish(await runGate(gate, false));
}
await Promise.all(inTheSideLane);

// ── The summary table ───────────────────────────────────────────────────────

// ⚠ There is deliberately no 'pending' row. Phase 0 had one, for the bindings
// gate that had nothing to check yet — and a state that means “this gate did not
// run and that is fine” is a state every future gate can be parked in.
const width = Math.max(...results.map((r) => r.title.length), 24);

process.stdout.write(`\n${'─'.repeat(width + 30)}\n`);
for (const result of results) process.stdout.write(`${tableRow(result, width)}\n`);
process.stdout.write(`${'─'.repeat(width + 30)}\n`);

const failed = results.filter((r) => r.state === 'failed');
const total = Number(process.hrtime.bigint() - startedAll) / 1e9;

/**
 * ⛔ **The last line, whichever verdict it is: the count and the minutes**
 * (TASK-336). `ci-gates.mjs watch` stops at it and `report` takes the minutes
 * from it, so nothing is printed after it. ⚠ Inside `ci:linux`'s container it
 * carries the container's label, and `ci-linux.mjs` prints the leg's own.
 */
const lastLine = () =>
  process.stdout.write(`\n${summaryLine(legOf(process.env), countsOf(results), total)}\n`);

if (!RUN_SLOW && ONLY === undefined) {
  process.stdout.write(
    "\u26a0 cargo deny's advisories and parity did not run. Before a phase gate: --slow\n",
  );
}
if (!RUN_PLAYWRIGHT && ONLY === undefined) {
  process.stdout.write(
    `\u26a0 Playwright did not run (${PLAYWRIGHT_GATES.join(', ')}) \u2014 it is off by default. ` +
      'To run it: --playwright\n',
  );
}

/**
 * ⛔ **Printed under the verdict, whichever verdict it is.** A flaky test is
 * not a failure and must not be allowed to read as nothing: the handoff's first
 * method lesson is *"a green total can hide a flaky test"*.
 */
function flakyLines() {
  const playwright = results.filter((r) => r.playwright === true && r.state !== 'skipped');
  const flaky = playwright.filter((r) => typeof r.flaky === 'number' && r.flaky > 0);
  const unknown = playwright.filter((r) => r.flaky === undefined);
  const count = flaky.reduce((sum, r) => sum + r.flaky, 0);
  if (count > 0) {
    process.stdout.write(
      `⚠ ${count} flaky — ${flaky.map((r) => `${r.id}: ${r.flaky}`).join(', ')}. They ` +
        'passed only on their retry. Open playwright-report/ and fix them before trusting ' +
        'this total.\n',
    );
  }
  if (unknown.length > 0) {
    process.stdout.write(
      `⚠ the flaky count for ${unknown.map((r) => r.id).join(', ')} is UNKNOWN — ` +
        `${PLAYWRIGHT_JSON} was not written. "None" was not measured.\n`,
    );
  }
}

if (failed.length > 0) {
  process.stdout.write(`\n⛔ ${failed.map((f) => f.id).join(', ')} — the tree is not green.\n`);
  flakyLines();
  lastLine();
  process.exit(1);
}

process.stdout.write(
  '\n✅ ci:local is green.\n' +
    '⚠ That is step 7, not step 11. A green local runner over an unpushed tree is\n' +
    '   not a closed phase — real GitHub CI on all three operating systems is.\n',
);
flakyLines();
lastLine();

/**
 * ⛔ **The two decisions `ci-local.mjs` makes that a test has to be able to
 * reach** — which gates a selection really runs, and what a green Playwright
 * run was hiding.
 *
 * ⚠ `ci-local.mjs` runs CI at import time, so nothing can import it to test
 * it; `cicoverage.test.mjs` reads it as text for the same reason. These live
 * here, as pure functions, and `scripts/ci-plan.test.mjs` drives them.
 *
 * Plumbing only, like `gate.mjs`: the runner owns the table and the verdict.
 */

import { IN_THE_CONTAINER, legOf } from './ci-report.mjs';

/**
 * ⛔ **Where Playwright's JSON reporter writes under `CI`.** `playwright.config.ts`
 * spells the same path, and `ci-plan.test.mjs` fails if the two disagree.
 * ⚠ Under `test-results/`, which is gitignored and which Playwright empties at
 * the START of a run — so a report found after a run is that run's.
 */
export const PLAYWRIGHT_JSON = 'test-results/playwright.json';

/**
 * ⛔⛔ **PLAYWRIGHT IS OFF IN `ci:local` AND `ci:linux` UNTIL THE OWNER TURNS IT
 * BACK ON.**
 *
 * ▶ Owner instruction, 2026-10-17: *"stop doing e2e playwright tests ... keep
 * not doing the playwright tests for now until i actually want to, because
 * local:ci & linux:ci take forever now"*.
 *
 * ⚠ **Off means skipped and SAID, never deleted.** The gates stay in `GATES`,
 * the table prints them as `skip`, and the runner names them under the verdict,
 * so a green run never reads as one that drove a browser. Every other test —
 * vitest's `src/` and `scripts/` globs, every cargo test binary — still runs,
 * and a new test written there is collected with no change here.
 *
 * ▶ `--playwright` runs them for one run, and naming one in `--only=` runs that
 * one. ⛔ **To run them by default again, set this to `true`**: it is the one
 * switch for `ci:local`, `ci:linux` and `ci:all`.
 */
export const PLAYWRIGHT_BY_DEFAULT = false;

/**
 * The gates that drive a browser. `ci-local.mjs` marks the same ones
 * `playwright: true` and refuses to start when the two disagree, because
 * `ci-linux.mjs` reads this list to decide whether to install Chromium at all.
 */
export const PLAYWRIGHT_GATES = ['e2e', 'sweep', 'docs-shots'];

/**
 * The `--only=` ids, or `undefined` when there is no selection.
 *
 * @param {readonly string[]} argv
 * @returns {string[] | undefined}
 */
export function onlyFrom(argv) {
  return argv
    .find((a) => a.startsWith('--only='))
    ?.slice('--only='.length)
    .split(',');
}

/**
 * Does a full run (no `--only=`) include the Playwright gates?
 *
 * @param {readonly string[]} argv
 */
export function playwrightOn(argv) {
  return PLAYWRIGHT_BY_DEFAULT || argv.includes('--playwright');
}

/**
 * ⚠ **Will any gate in this run open a browser?** A selection runs what it
 * names, whatever the switch says, so `--only=e2e` needs Chromium and
 * `--playwright --only=unit` does not.
 *
 * @param {readonly string[]} argv
 */
export function needsBrowser(argv) {
  const only = onlyFrom(argv);
  return only === undefined ? playwrightOn(argv) : only.some((id) => PLAYWRIGHT_GATES.includes(id));
}

/**
 * ⛔ **Why `cargo deny` runs on the Windows leg and not in `ci:linux`'s
 * container.** `deny.toml`'s `[graph]` names every target Wavelyne ships to,
 * Linux's included, so one run checks the whole graph wherever it runs, and the
 * container's image has no `cargo-deny` to run it with. `ci-plan.test.mjs`
 * holds the premise: a `[graph]` that stopped naming every target would make
 * this sentence false.
 */
export const DENY_ON_WINDOWS =
  'the graph is checked once, for every target, by the Windows leg; ' +
  'the container image carries no cargo-deny';

/**
 * ⛔ **The note a gate is skipped with inside `ci:linux`'s container, or
 * `undefined` when it runs.** A gate marked `notInTheContainer` carries its
 * reason there, and the runner prints it as `skip`, never as a pass. ⚠ Whatever
 * `--only=` or `--slow` say: a selection cannot put a tool in the image.
 *
 * @param {{ notInTheContainer?: string }} gate
 * @param {NodeJS.ProcessEnv} env
 * @returns {string | undefined}
 */
export function containerSkip(gate, env) {
  return legOf(env) === IN_THE_CONTAINER ? gate.notInTheContainer : undefined;
}

/**
 * ⛔⛔ **THE SIDE LANE: LIGHT GATES RUN BESIDE THE MAIN ONE** (the owner, 2026-11-22: CI to the
 * fullest). A gate marked `side: true` (a checker that reads files, never a build) runs beside the
 * gate in the main lane, its output held and printed whole when it ends, so the run is shorter by
 * the checkers' time and no two gates' lines interleave. ⚠ Rebuilt on 2026-12-04 from its tests:
 * the 2026-11-26 recovery kept the tests and `launchAsync`, and lost this half.
 *
 * How many run aside at once: two on Windows, one in `ci:linux`'s 7 GB container, or what
 * `WAVELYNE_CI_SIDE_LANES` asks (`0` turns the side lane off; anything not a number is ignored).
 *
 * @param {NodeJS.ProcessEnv} env
 * @returns {number}
 */
export function sideLanesFrom(env) {
  const asked = env.WAVELYNE_CI_SIDE_LANES;
  if (asked !== undefined && /^\d+$/.test(asked)) return Number(asked);
  return legOf(env) === IN_THE_CONTAINER ? 1 : 2;
}

/**
 * ⛔ **Whether a gate runs in the side lane.** Only one marked `side: true`; and ⚠ in the
 * container, never one marked `heavy: true` (ESLint, the type check): the container's 7 GB holds
 * the Rust build or one of those, not both.
 *
 * @param {{ side?: boolean, heavy?: boolean }} gate
 * @param {NodeJS.ProcessEnv} env
 * @returns {boolean}
 */
export function asideFor(gate, env) {
  if (gate.side !== true) return false;
  return !(gate.heavy === true && legOf(env) === IN_THE_CONTAINER);
}

/**
 * ⛔ **Whether a gate waits for the side lane to empty before it starts**: one that reads a clock
 * (a bench would time its neighbours), says it wants the machine to itself (`quiet: true`, the
 * cargo tests), needs another gate's output, or opens a browser.
 *
 * @param {{ quiet?: boolean, clock?: boolean, playwright?: boolean, needs?: readonly string[] }} gate
 * @returns {boolean}
 */
export function quietFor(gate) {
  return (
    gate.quiet === true ||
    gate.clock === true ||
    gate.playwright === true ||
    (gate.needs?.length ?? 0) > 0
  );
}

/**
 * ⛔⛔ **A SELECTION RUNS WHAT ITS GATES NEED, AND SAYS WHAT IT ADDED.**
 *
 * ▶ Review, 2026-09-24 (CRH11). `--only=e2e` ran Playwright against whatever
 * `dist/` was on disk — Playwright serves the BUILT front end — so the one
 * selection somebody reaches for after changing a component tested the bundle
 * from before the change, and passed or failed on the wrong code.
 *
 * ⚠ A gate declares `needs: ['build']`; a selection that names it without its
 * prerequisite gets the prerequisite added, in `GATES` order, and `added` says
 * which and why so the runner can print it. ⛔ A prerequisite that is not a gate,
 * or that sits AFTER the gate needing it, is a mistake in the gate list and
 * throws — adding it would still run the stale-dist case.
 *
 * @template {{ id: string, needs?: readonly string[] }} G
 * @param {readonly G[]} gates every gate, in the order they run
 * @param {readonly string[] | undefined} only the `--only=` ids, or undefined for all
 * @returns {{ selected: G[], added: { id: string, for: string[] }[] }}
 */
export function selectGates(gates, only) {
  const order = new Map(gates.map((gate, index) => [gate.id, index]));
  for (const gate of gates) {
    for (const need of gate.needs ?? []) {
      if (!order.has(need)) {
        throw new Error(`⛔ ${gate.id} needs "${need}", which is not a gate`);
      }
      if (order.get(need) > order.get(gate.id)) {
        throw new Error(`⛔ ${gate.id} needs ${need}, and ${need} runs after it — reorder GATES`);
      }
    }
  }

  if (only === undefined) return { selected: [...gates], added: [] };

  const chosen = new Set(only);
  /** @type {Map<string, string[]>} */
  const because = new Map();
  // ⚠ Walk until nothing changes, so a prerequisite's own prerequisite comes too.
  let grew = true;
  while (grew) {
    grew = false;
    for (const gate of gates) {
      if (!chosen.has(gate.id)) continue;
      for (const need of gate.needs ?? []) {
        if (only.includes(need)) continue;
        const list = because.get(need) ?? [];
        if (!list.includes(gate.id)) list.push(gate.id);
        because.set(need, list);
        if (!chosen.has(need)) {
          chosen.add(need);
          grew = true;
        }
      }
    }
  }

  return {
    selected: gates.filter((gate) => chosen.has(gate.id)),
    added: gates
      .filter((gate) => because.has(gate.id))
      .map((gate) => ({ id: gate.id, for: because.get(gate.id) ?? [] })),
  };
}

/**
 * ⛔⛔ **HOW MANY TESTS PASSED ONLY ON THEIR RETRY.**
 *
 * ▶ Review, 2026-09-24 (CRH12). Under `CI` Playwright retries once, and a test
 * that failed and then passed counts as passed — so the gate printed `ok` and
 * the only trace was in reporters nobody opens after a green run. ⚠ *"A green
 * total can hide a flaky test."*
 *
 * ⚠ `undefined`, never `0`, when there is nothing to read: "no flaky tests"
 * and "the report was not written" are different answers, and printing the
 * first for the second is the failure this exists to stop.
 *
 * @param {string | undefined} text the JSON reporter's file, if it was written
 * @returns {number | undefined}
 */
export function flakyFrom(text) {
  if (typeof text !== 'string') return undefined;
  try {
    const flaky = JSON.parse(text)?.stats?.flaky;
    return Number.isInteger(flaky) && flaky >= 0 ? flaky : undefined;
  } catch {
    return undefined;
  }
}

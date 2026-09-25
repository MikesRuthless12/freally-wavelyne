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

/**
 * ⛔ **Where Playwright's JSON reporter writes under `CI`.** `playwright.config.ts`
 * spells the same path, and `ci-plan.test.mjs` fails if the two disagree.
 * ⚠ Under `test-results/`, which is gitignored and which Playwright empties at
 * the START of a run — so a report found after a run is that run's.
 */
export const PLAYWRIGHT_JSON = 'test-results/playwright.json';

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

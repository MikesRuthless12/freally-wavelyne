/**
 * ⛔⛔ **WHAT `ci:local` RUNS, AND WHAT IT SAYS ABOUT A GREEN PLAYWRIGHT RUN.**
 *
 * ▶ Review, 2026-09-24, two findings in one file:
 *
 * - **CRH11.** `--only=e2e` ran Playwright against whatever `dist/` was on disk
 *   — Playwright serves the BUILT front end — so a selection that skipped
 *   `build` tested yesterday's bundle and reported on today's code.
 * - **CRH12.** Under `CI` Playwright retries once, and a test that failed and
 *   then passed is reported as passed. `ci-local` printed `ok` over it and the
 *   only record was a `github`/`html` reporter nobody opens after a green run.
 *   ⚠ The handoff's first method lesson: *"A green total can hide a flaky
 *   test."*
 *
 * ⚠ `ci-local.mjs` runs CI at import time (see `cicoverage.test.mjs`), so the
 * decisions live in `scripts/lib/ci-plan.mjs` and are driven here.
 */

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import {
  DENY_ON_WINDOWS,
  PLAYWRIGHT_BY_DEFAULT,
  PLAYWRIGHT_GATES,
  PLAYWRIGHT_JSON,
  containerSkip,
  flakyFrom,
  needsBrowser,
  onlyFrom,
  playwrightOn,
  asideFor,
  quietFor,
  selectGates,
  sideLanesFrom,
} from './lib/ci-plan.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/** The shape of `ci-local.mjs`' GATES, in its order. */
const GATES = [
  { id: 'typecheck' },
  { id: 'unit' },
  { id: 'build' },
  { id: 'e2e', needs: ['build'] },
  { id: 'sweep', needs: ['build'] },
  { id: 'docs-site' },
  { id: 'docs-shots', needs: ['build'] },
];

const ids = (plan) => plan.selected.map((gate) => gate.id);

describe('selectGates — --only with its prerequisites', () => {
  it('runs everything, in order, with no selection (the control)', () => {
    expect(ids(selectGates(GATES, undefined))).toEqual(GATES.map((gate) => gate.id));
  });

  it('⛔⛔ builds before a Playwright gate chosen on its own, and says so', () => {
    for (const id of ['e2e', 'sweep', 'docs-shots']) {
      const plan = selectGates(GATES, [id]);
      expect(ids(plan), id).toEqual(['build', id]);
      expect(plan.added, id).toEqual([{ id: 'build', for: [id] }]);
    }
  });

  it('adds build once for several of them, and names every one', () => {
    const plan = selectGates(GATES, ['docs-shots', 'e2e']);
    expect(ids(plan)).toEqual(['build', 'e2e', 'docs-shots']);
    expect(plan.added).toEqual([{ id: 'build', for: ['e2e', 'docs-shots'] }]);
  });

  it('adds nothing when build was already chosen, or not needed', () => {
    expect(selectGates(GATES, ['build', 'e2e']).added).toEqual([]);
    expect(ids(selectGates(GATES, ['unit', 'docs-site']))).toEqual(['unit', 'docs-site']);
  });

  it('⛔ refuses a prerequisite that would run AFTER the gate that needs it', () => {
    const backwards = [{ id: 'e2e', needs: ['build'] }, { id: 'build' }];
    expect(() => selectGates(backwards, ['e2e'])).toThrow(/after/i);
  });

  it('⛔ refuses a prerequisite that is not a gate', () => {
    expect(() => selectGates([{ id: 'e2e', needs: ['bulid'] }], ['e2e'])).toThrow(/bulid/);
  });
});

/**
 * ⚠ Written against the switch rather than its current value: the owner turns
 * Playwright back on by flipping `PLAYWRIGHT_BY_DEFAULT`, and these must stay
 * green on both sides of that.
 */
describe('⛔ --only=cargo-test runs what its build and its tests need', () => {
  it('stages the plugin sandbox and bakes the one-shots first (676 ci:linux re-run, 2026-11-22)', () => {
    // ▶ On a fresh volume `--only=cargo-test` failed in 8 s: `resource path
    // binaries/wavelyne-hostproc-… doesn't exist`, and two of its tests read the baked clips.
    // ⚠ Text, not import — `ci-local.mjs` runs CI at import time.
    const text = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    const gates = text
      .split(/\n {2}\{\n|\n {2}\{ /)
      .slice(1)
      .map((block) => block.split(/\n {2}\},?\n| \},?\n/)[0] ?? block)
      .map((block) => ({
        id: /id: '([^']+)'/.exec(block)?.[1],
        needs: /needs: \[([^\]]*)\]/
          .exec(block)?.[1]
          .split(',')
          .map((need) => need.trim().replace(/'/g, ''))
          .filter(Boolean),
      }))
      .filter((gate) => gate.id !== undefined);
    const { selected } = selectGates(gates, ['cargo-test']);
    expect(selected.map((gate) => gate.id)).toEqual(['hostproc', 'oneshots', 'cargo-test']);
    // ▶ And the bindings' export builds the app too: `--only=bindings` failed the same way in the
    // container (2026-11-23 21:18).
    expect(selectGates(gates, ['bindings']).selected.map((gate) => gate.id)).toEqual([
      'hostproc',
      'bindings',
    ]);
  });
});

describe('the Playwright switch — off by default since 2026-10-17', () => {
  it('reads --only= the way the runner always has', () => {
    expect(onlyFrom(['--slow'])).toBeUndefined();
    expect(onlyFrom(['--only=fmt,e2e'])).toEqual(['fmt', 'e2e']);
  });

  it('⛔ --playwright turns a full run on, whatever the default', () => {
    expect(playwrightOn(['--playwright'])).toBe(true);
    expect(playwrightOn([])).toBe(PLAYWRIGHT_BY_DEFAULT);
    expect(needsBrowser(['--playwright', '--slow'])).toBe(true);
    expect(needsBrowser([])).toBe(PLAYWRIGHT_BY_DEFAULT);
  });

  it('⛔ a selection needs a browser exactly when it names a Playwright gate', () => {
    for (const id of PLAYWRIGHT_GATES) expect(needsBrowser([`--only=fmt,${id}`]), id).toBe(true);
    expect(needsBrowser(['--only=hostproc,clippy,cargo-test'])).toBe(false);
    // ⚠ The switch decides a FULL run; a selection runs what it names.
    expect(needsBrowser(['--playwright', '--only=unit'])).toBe(false);
  });

  it('⛔ names every Playwright project ci-local.mjs runs', () => {
    // ⚠ Text, not import — `ci-local.mjs` runs CI at import time. A Playwright
    // gate missing from the list would run in a container with no Chromium.
    const runner = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    const projects = [...runner.matchAll(/'--project=([a-z0-9-]+)'/g)].map((m) => m[1]);
    expect(projects.length).toBeGreaterThan(0);
    expect(projects).toEqual(PLAYWRIGHT_GATES);
  });
});

describe('flakyFrom — the count a green Playwright run hides', () => {
  it('⛔⛔ reads stats.flaky out of the JSON reporter', () => {
    const report = JSON.stringify({ stats: { expected: 40, unexpected: 0, flaky: 2, skipped: 1 } });
    expect(flakyFrom(report)).toBe(2);
  });

  it('reads zero as zero, which is a real answer', () => {
    expect(flakyFrom(JSON.stringify({ stats: { flaky: 0 } }))).toBe(0);
  });

  it('⛔ says "unknown" rather than zero when there is nothing to read', () => {
    expect(flakyFrom(undefined)).toBeUndefined();
    expect(flakyFrom('not json')).toBeUndefined();
    expect(flakyFrom(JSON.stringify({ stats: {} }))).toBeUndefined();
  });

  it('⛔ is the same file playwright.config.ts writes', () => {
    // ⚠ Two literals that must agree, compared: a reporter writing one path and
    // a runner reading another reports "unknown" for ever and looks cautious.
    const config = readFileSync(join(ROOT, 'playwright.config.ts'), 'utf8');
    expect(config).toContain(`outputFile: '${PLAYWRIGHT_JSON}'`);
  });
});

/**
 * ⛔⛔ **`cargo deny` runs on the Windows leg and says SKIP in the container.**
 * ▶ 2026-10-28: the bans, licences and sources joined every run, and
 * `ci:linux`'s image has no `cargo-deny`, so the container would go red on a
 * tool it was never given. ⚠ Sound only while `deny.toml` checks every target
 * from one machine, so that premise is held here too.
 */
describe('containerSkip — what ci:linux leaves to the Windows leg', () => {
  const marked = { id: 'cargo-deny', notInTheContainer: DENY_ON_WINDOWS };

  it('⛔ skips a marked gate inside the container, with its reason', () => {
    expect(containerSkip(marked, { WAVELYNE_CI_LEG: 'container' })).toBe(DENY_ON_WINDOWS);
  });

  it('runs it on ci:local, and runs an unmarked gate everywhere', () => {
    expect(containerSkip(marked, {})).toBeUndefined();
    expect(containerSkip({ id: 'clippy' }, { WAVELYNE_CI_LEG: 'container' })).toBeUndefined();
  });

  it('⛔⛔ marks both cargo deny gates in ci-local.mjs, and the runner asks', () => {
    // ⚠ Text, not import — `ci-local.mjs` runs CI at import time.
    const runner = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    for (const id of ['cargo-deny', 'advisories']) {
      const block = new RegExp(`id: '${id}',[^}]*\\}`).exec(runner)?.[0] ?? '';
      expect(block, `${id} is not a gate`).toContain("command: 'cargo'");
      expect(block, `${id} runs in a container with no cargo-deny`).toContain(
        'notInTheContainer: DENY_ON_WINDOWS',
      );
    }
    expect(runner).toContain('containerSkip(gate, process.env)');
  });

  it("⛔ holds the premise: deny.toml's graph names every target, Linux's included", () => {
    const deny = readFileSync(join(ROOT, 'deny.toml'), 'utf8');
    const graph = /^\[graph\]\n([\s\S]*?)^\[/m.exec(deny)?.[1] ?? '';
    const targets = /^targets = \[([\s\S]*?)\]/m.exec(graph)?.[1] ?? '';
    for (const target of [
      'x86_64-pc-windows-msvc',
      'x86_64-apple-darwin',
      'aarch64-apple-darwin',
      'x86_64-unknown-linux-gnu',
    ]) {
      expect(targets, `deny.toml's [graph] no longer checks ${target}`).toContain(`"${target}"`);
    }
  });
});

/**
 * ⛔ **THE SIDE LANE** (the owner, 2026-11-22: *"optimize my ci local and ci linux to the fullest
 * without sharding"*): the gates that read no clock and hold no cargo lock run beside the Rust
 * build, a few at a time; what reads a clock waits for them to finish first. Nothing is split or
 * skipped: every gate still runs, in one invocation.
 */
describe('the side lane', () => {
  it('runs two beside the main lane on Windows, one in the 7 GB container, as many as asked', () => {
    expect(sideLanesFrom({})).toBe(2);
    expect(sideLanesFrom({ WAVELYNE_CI_LEG: 'container' })).toBe(1);
    expect(sideLanesFrom({ WAVELYNE_CI_SIDE_LANES: '3' })).toBe(3);
    expect(sideLanesFrom({ WAVELYNE_CI_SIDE_LANES: '0' })).toBe(0);
    expect(sideLanesFrom({ WAVELYNE_CI_SIDE_LANES: 'lots' })).toBe(2);
  });

  it('⛔ keeps a heavy gate in line in the container: its 7 GB holds the Rust build or ESLint', () => {
    const container = { WAVELYNE_CI_LEG: 'container' };
    expect(asideFor({ id: 'format', side: true }, container)).toBe(true);
    expect(asideFor({ id: 'lint', side: true, heavy: true }, container)).toBe(false);
    expect(asideFor({ id: 'lint', side: true, heavy: true }, {})).toBe(true);
    expect(asideFor({ id: 'clippy' }, {})).toBe(false);
  });

  it('⛔ waits for the side lane before a gate that reads a clock, needs another, or opens a browser', () => {
    expect(quietFor({ id: 'cargo-test', quiet: true })).toBe(true);
    expect(quietFor({ id: 'studio-budget', clock: true })).toBe(true);
    expect(quietFor({ id: 'e2e', needs: ['build'] })).toBe(true);
    expect(quietFor({ id: 'e2e', playwright: true })).toBe(true);
    expect(quietFor({ id: 'clippy' })).toBe(false);
  });

  it('⛔ never puts aside a gate that reads a clock or holds a cargo lock', () => {
    // ⚠ Text, not import — `ci-local.mjs` runs CI at import time.
    const text = readFileSync(join(ROOT, 'scripts', 'ci-local.mjs'), 'utf8');
    // ⚠ Each gate's own text: up to its closing brace, never the comment before the next.
    const blocks = text
      .split(/\n {2}\{\n|\n {2}\{ /)
      .slice(1)
      .map((block) => block.split(/\n {2}\},?\n| \},?\n/)[0] ?? block);
    const aside = blocks.filter((block) => /\bside: true\b/.test(block));
    expect(aside.length).toBeGreaterThan(10);
    for (const block of aside) {
      const id = /id: '([^']+)'/.exec(block)?.[1];
      expect(/\bclock: true\b|\bquiet: true\b|\bplaywright: true\b|needs:/.test(block), id).toBe(
        false,
      );
      expect(/command: 'cargo'/.test(block), `${id} holds cargo's build lock`).toBe(false);
    }
  });
});

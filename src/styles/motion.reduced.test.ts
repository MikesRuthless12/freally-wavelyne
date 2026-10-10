/**
 * Gate 4 of 4 — **reduced motion is a DIFFERENT PATH, not a faster one.**
 *
 * ⛔ The distinction is the whole point. Shortening `--duration-splash` from
 * 2400 ms to 200 ms still mounts an animation layer, still moves the blade, and
 * still makes somebody with a vestibular disorder ill — just briefly. The
 * splash under this setting shows a still frame and a progress bar; the cut
 * becomes a cross-fade; meters stop their ballistics smoothing.
 *
 * Components make those choices themselves. This file asserts the floor
 * underneath them, so a component that forgets still cannot animate.
 */

import { describe, expect, it } from 'vitest';

import { braceBody, declarationsIn, readTokensCss, stripComments } from './tokens.parse';

const css = readTokensCss();
const source = stripComments(css);

/** The body of the `prefers-reduced-motion: reduce` block. */
function reducedMotionBlock(): string {
  const start = source.search(/@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)\s*\{/);
  expect(start, 'tokens.css has no prefers-reduced-motion block at all').toBeGreaterThanOrEqual(0);
  const body = braceBody(source, source.indexOf('{', start));
  if (body === null) throw new Error('the prefers-reduced-motion block is not closed');
  return body.text;
}

const block = reducedMotionBlock();

describe('motion.reduced', () => {
  it('zeroes every motion duration token', () => {
    // ⛔ Every duration, not a selection. A token that keeps its value is a
    // path somebody can still animate down.
    // ⛔ Base `:root` only. Reading with at-rules included would return the
    // reduced-motion overrides themselves, and every duration would read 0ms.
    const base = declarationsIn(css, ':root', false);
    const durations = [...base.keys()].filter((t) => t.startsWith('--duration-'));
    expect(durations.length, 'no --duration-* tokens found').toBeGreaterThan(3);

    for (const token of durations) {
      const declared = new RegExp(`${token}\\s*:\\s*0m?s\\s*;`).test(block);
      expect(declared, `${token} is not zeroed under prefers-reduced-motion`).toBe(true);
    }
  });

  it('has a real duration for every one of those tokens outside the block', () => {
    // Guards the test above from passing because everything is 0 everywhere.
    const base = declarationsIn(css, ':root', false);
    for (const [token, value] of base) {
      if (!token.startsWith('--duration-')) continue;
      expect(value, `${token} is 0 even without reduced motion`).not.toMatch(/^0m?s$/);
      expect(value, `${token} is not a duration`).toMatch(/^\d+m?s$/);
    }
  });

  it('stops animation and transition on everything, including pseudo-elements', () => {
    // ⚠ `::before` and `::after` are where a spinner or a sweep usually lives,
    // and they are the ones people forget.
    for (const selector of ['*', '*::before', '*::after']) {
      expect(block, `the reduced-motion block does not cover ${selector}`).toContain(selector);
    }
    expect(block).toMatch(/animation-duration\s*:\s*0\.01ms\s*!important/);
    expect(block).toMatch(/transition-duration\s*:\s*0\.01ms\s*!important/);
    expect(block).toMatch(/animation-iteration-count\s*:\s*1\s*!important/);
    expect(block).toMatch(/scroll-behavior\s*:\s*auto\s*!important/);
  });

  it('changes no colour under reduced motion', () => {
    // ⛔ Reduced motion is about movement. A theme that also changes colour
    // under the setting is a second theme nobody designed and nobody screenshots.
    expect(block).not.toMatch(/--color-[\w-]+\s*:/);
    expect(block).not.toMatch(/--light-[\w-]+\s*:/);
  });
});

/**
 * ⛔⛔ **The producer's own Reduce is the same path, word for word** — the
 * Freally family's switch (owner, 2026-10-06; TASK-F01), written by
 * `state/motion.ts` as `html[data-motion='reduce']`.
 */
describe("motion.reduced — the producer's Reduce", () => {
  const REDUCE = "html[data-motion='reduce']";

  it('zeroes exactly the durations the system query zeroes', () => {
    const system = declarationsIn(block, ':root');
    const chosen = declarationsIn(css, REDUCE, false);
    expect(system.size, 'the system block declares no durations').toBeGreaterThan(3);
    expect(Object.fromEntries(chosen)).toEqual(Object.fromEntries(system));
  });

  it('stops animation and transition on everything, including pseudo-elements', () => {
    const head = [`${REDUCE} *`, `${REDUCE} *::before`, `${REDUCE} *::after`].join(',\n');
    const at = source.indexOf(`${head} {`);
    expect(at, `tokens.css has no "${head}" floor`).toBeGreaterThanOrEqual(0);
    const floor = braceBody(source, source.indexOf('{', at));
    if (floor === null) throw new Error("the producer's floor is not closed");
    for (const rule of [
      /animation-duration\s*:\s*0\.01ms\s*!important/,
      /transition-duration\s*:\s*0\.01ms\s*!important/,
      /animation-iteration-count\s*:\s*1\s*!important/,
      /scroll-behavior\s*:\s*auto\s*!important/,
    ]) {
      expect(floor.text).toMatch(rule);
      expect(block, 'the two floors have drifted apart').toMatch(rule);
    }
  });
});

/**
 * ⛔⛔ **Quick turns the title in half the time, and never under reduced
 * motion** (owner, 2026-10-06; TASK-F02).
 */
describe('motion — Quick', () => {
  const QUICK = "html[data-speed='quick']:not([data-motion='reduce'])";

  it('halves the wordmark, guarded by both reduced-motion paths', () => {
    // ⚠ `no-preference`, not `not (… reduce)`: older WebKit reads the latter as
    // `not all` (see tokens.css).
    const head = '@media (prefers-reduced-motion: no-preference)';
    const at = source.indexOf(`${head} {`);
    expect(at, `tokens.css has no "${head}" block`).toBeGreaterThanOrEqual(0);
    const guarded = braceBody(source, source.indexOf('{', at));
    if (guarded === null) throw new Error('the Quick block is not closed');
    const quick = declarationsIn(guarded.text, QUICK);
    const normal = declarationsIn(css, ':root', false);
    const turn = (value: string | undefined) => Number(/^(\d+)ms$/.exec(value ?? '')?.[1]);
    expect(turn(normal.get('--duration-wordmark'))).toBe(7000);
    expect(turn(quick.get('--duration-wordmark'))).toBe(
      turn(normal.get('--duration-wordmark')) / 2,
    );
  });

  it('changes only what turns — the moves stay as long as their sounds', () => {
    const quick = declarationsIn(css, QUICK);
    expect([...quick.keys()]).toEqual(['--duration-wordmark']);
  });
});

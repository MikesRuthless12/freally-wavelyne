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

import { declarationsIn, readTokensCss, stripComments } from './tokens.parse';

const css = readTokensCss();
const source = stripComments(css);

/** The body of the `prefers-reduced-motion: reduce` block. */
function reducedMotionBlock(): string {
  const start = source.search(/@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)\s*\{/);
  expect(start, 'tokens.css has no prefers-reduced-motion block at all').toBeGreaterThanOrEqual(0);
  let depth = 0;
  const open = source.indexOf('{', start);
  for (let i = open; i < source.length; i += 1) {
    if (source[i] === '{') depth += 1;
    else if (source[i] === '}') {
      depth -= 1;
      if (depth === 0) return source.slice(open + 1, i);
    }
  }
  throw new Error('the prefers-reduced-motion block is not closed');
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

/**
 * ⛔⛔ **A docked panel cuts in the timing table's time** (owner, 2026-09-30,
 * for every Freally app: *"ensure that the sound lasts as long as the panel
 * hiding/showing does"*).
 *
 * ▶ The defect this exists for (DoD review, 2026-10-09): `motion.css` gives a
 * panel's wipe `--duration-panel-show` / `--duration-panel-hide` through
 * `[data-panel-cut='true']`, and `ui_sfx.length.test.ts` holds those rules'
 * TEXT to the table — but `Region` wrote the attribute on its reduced-motion
 * FADE branch only. No panel ever matched the rules: every one wiped on
 * `--duration-cut`'s 260 ms while its sound ran 320 / 280 ms, and every gate
 * was green, because a gate over the stylesheet alone cannot see whether
 * anything wears the selector.
 *
 * ⚠ **So this asks the stylesheet's own selectors.** It renders the region,
 * reads every `motion.css` rule that times the animation on the panel's token,
 * and asks the element whether it matches one — no copy of the selector here
 * to drift from the one there.
 */

import { render, screen } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import '../../i18n';
import { stripComments } from '../../styles/tokens.parse';

import { Region } from './Region';

const MOTION = stripComments(
  readFileSync(join(__dirname, '..', '..', 'styles', 'motion.css'), 'utf8'),
);

/**
 * Every selector in `motion.css` whose rule runs the animation on `token`.
 *
 * ⚠ The innermost `{ … }` blocks only, so a keyframe's `from { … }` is read as
 * the block it is and never mistaken for a rule's selector list.
 */
function selectorsTimedBy(token: string): string[] {
  const out: string[] = [];
  for (const rule of MOTION.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const body = (rule[2] ?? '').replace(/\s+/g, '');
    if (!body.includes(`animation-duration:var(${token})`)) continue;
    out.push(...(rule[1] ?? '').split(',').map((selector) => selector.trim()));
  }
  return out;
}

function Panel({ show }: { show: boolean }) {
  return (
    <Region glyph="mixer" title="Mixer" hint="Every channel." testId="region" show={show}>
      <p>contents</p>
    </Region>
  );
}

describe('a docked panel cuts in its own rows of the table', () => {
  it('finds the rules at all', () => {
    // ⛔ The canary: a renamed token or a rewritten rule would otherwise leave
    // both lists empty, and `some` over nothing is a quiet `false` that reads
    // as the bug rather than as a broken test.
    expect(selectorsTimedBy('--duration-panel-show').length).toBeGreaterThan(0);
    expect(selectorsTimedBy('--duration-panel-hide').length).toBeGreaterThan(0);
  });

  it('⛔ shows on --duration-panel-show', () => {
    // `src/test/setup.ts` answers every media query `false`: motion allowed.
    render(<Panel show />);
    const region = screen.getByTestId('region');
    expect(region).toHaveClass('wavelyne-cut');
    expect(region).toHaveAttribute('data-cut', 'in');
    const timed = selectorsTimedBy('--duration-panel-show').filter((selector) =>
      region.matches(selector),
    );
    expect(timed, 'no panel-show rule in motion.css matches the region').not.toEqual([]);
  });

  it('⛔ hides on --duration-panel-hide, the token its unmount waits for', () => {
    const { rerender } = render(<Panel show />);
    rerender(<Panel show={false} />);
    // ⚠ Still mounted: `useCut` holds it through the exit on the same token.
    const region = screen.getByTestId('region');
    expect(region).toHaveAttribute('data-cut', 'out');
    const timed = selectorsTimedBy('--duration-panel-hide').filter((selector) =>
      region.matches(selector),
    );
    expect(timed, 'no panel-hide rule in motion.css matches the region').not.toEqual([]);
  });
});

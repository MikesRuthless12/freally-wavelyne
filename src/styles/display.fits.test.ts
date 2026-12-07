/**
 * ⛔ **A display strip never draws one figure over another**: the owner, 2026-11-09, on
 * 0.16.0's release build. With the Lessons panel at its narrowest, History's clocks ran *This
 * lesson*'s time into *All lessons*' and that into *Days practised*. Drag the panel wider and
 * they sat apart, as they should.
 *
 * ▶ Why: each cell could shrink to nothing (`min-inline-size: 0`) while its label and its figure
 * could not wrap (`white-space: nowrap`). A strip narrower than its figures squeezed the cells and
 * the text spilled out of them, over the next one. It is the kit's strip (`kit/Panel`'s
 * `Display`), so the device faces' strips (Grain Layers, Dispersion, Chord Trigger) and Retro
 * Record's had the same flaw wherever theirs ran short.
 *
 * ⚠ jsdom lays nothing out, so the rules are read as text, like `strip.fits.test.ts` beside it.
 * The layout itself was measured in Chromium from 200 px to 800 px wide (488.6, 2026-11-09).
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const CSS = stripComments(readFileSync(join(__dirname, 'kit.css'), 'utf8'));

/** Every innermost rule: its selectors and declarations. */
const RULES = [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => {
  const decls = new Map<string, string>();
  for (const line of (match[2] ?? '').split(';')) {
    const [property = '', value = ''] = line.split(/:(.*)/s).map((s) => s.trim());
    if (property) decls.set(property, value);
  }
  return { selectors: (match[1] ?? '').split(',').map((s) => s.trim()), decls };
});

/** Every declaration made for exactly `selector`, later rules winning. */
function declared(selector: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const r of RULES) {
    if (r.selectors.includes(selector)) for (const [k, v] of r.decls) out.set(k, v);
  }
  return out;
}

const STRIP = '.wavelyne-kit-display';
const CELL = '.wavelyne-kit-display-cell';
const LABEL = '.wavelyne-kit-display-label';
const VALUE = '.wavelyne-kit-display-value';

describe('⛔ a display strip never draws one figure over another (488.6)', () => {
  it('reads the rules it is about, so a restructure fails loudly', () => {
    for (const selector of [STRIP, CELL, LABEL, VALUE]) {
      expect(declared(selector).size, `kit.css has no rule for ${selector}`).toBeGreaterThan(0);
    }
  });

  it('⛔ puts a cell that does not fit on the next row', () => {
    expect(declared(STRIP).get('flex-wrap'), `${STRIP} must wrap its cells`).toBe('wrap');
  });

  it('⛔ never squeezes a cell narrower than its own label and figure', () => {
    const cell = declared(CELL);
    for (const property of ['min-inline-size', 'min-width']) {
      expect(
        cell.get(property),
        `${CELL} ${property}: 0 lets the strip squeeze a cell below its text, which then spills over the next cell`,
      ).not.toBe('0');
    }
  });

  it('⛔ breaks a label or a figure at a space only when its cell alone is wider than the strip', () => {
    // A row breaks on the cells' whole widths first; a figure breaks only in a cell that is
    // alone on its row and still too wide. Kept from wrapping, it ran past the strip instead.
    for (const selector of [LABEL, VALUE]) {
      expect(declared(selector).get('white-space'), `${selector} never wraps`).not.toBe('nowrap');
    }
  });

  it('⛔ cuts away the rule in front of each row’s first cell, never a line against the edge', () => {
    // Every cell draws its rule at its start, one pixel before itself; the strip clips at its
    // edge, so the first cell of each row loses its rule and the rest keep theirs. `clip`, not
    // `hidden`: a scroll container would let a parent flex row shrink the strip below its cells.
    const cell = declared(CELL);
    expect(cell.get('border-inline-start'), `${CELL} draws its rule`).toMatch(/^1px solid /);
    expect(cell.get('margin-inline-start'), `${CELL} sits on its rule`).toBe('-1px');
    expect(declared(STRIP).get('overflow'), `${STRIP} clips at its edge`).toBe('clip');
    expect(
      declared(`${CELL} + ${CELL}`).get('border-inline-start'),
      'the old rule only between cells drew a line against the strip’s edge on a wrapped row',
    ).toBeUndefined();
  });
});

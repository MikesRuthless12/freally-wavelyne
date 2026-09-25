/**
 * ⛔⛔ **THE SCROLLBAR THUMB IS PLACED PHYSICALLY, BECAUSE IT IS MOVED
 * PHYSICALLY** — CRA11.
 *
 * ▶ The thumb sat at `inset-inline-start: 0` and was moved by
 * `translateX(at × room)`. In a left-to-right language the two agree. Under
 * `dir="rtl"` — Arabic is one of the eighteen — the logical start is the RIGHT
 * edge while `translateX` still pushes RIGHT, so the thumb started at the right
 * and was pushed off the end of its own track: a scrollbar that shows nothing
 * and drags nowhere.
 *
 * ⚠ **The timeline does not mirror** — bar 1 is on the left in every language,
 * as on every DAW — so the thumb must not either. `ClipMenu` places itself with
 * a physical `left` for the same reason.
 *
 * ⚠ **jsdom lays nothing out and maps no logical property**, so this reads the
 * rule itself rather than pretending to measure a pixel — the approach
 * `trimcursor.test.tsx` takes for the cursor.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

// ⚠ Comments stripped, so a rule's own explanation of what it must NOT use
// cannot be read as using it.
const CSS = readFileSync(join(__dirname, '..', '..', 'styles', 'arrangement.css'), 'utf8').replace(
  /\/\*[\s\S]*?\*\//g,
  '',
);

/** The body of the one rule whose selector is exactly `selector`. */
function rule(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const found = new RegExp(`(?:^|\\n)${escaped}\\s*\\{([^}]*)\\}`).exec(CSS);
  if (found === null) throw new Error(`no rule for ${selector}`);
  return found[1] ?? '';
}

describe('⛔ CRA11 — the thumb in a right-to-left language', () => {
  it('⛔ is anchored to the physical LEFT, the side `translateX` moves it from', () => {
    const thumb = rule('.wavelyne-arr-thumb');
    expect(thumb).toMatch(/(?:^|[\s;])left:\s*0\s*;/);
    // ⛔ And never to the logical start, which flips under `dir="rtl"`.
    expect(thumb).not.toMatch(/inset-inline-start/);
    expect(thumb).not.toMatch(/inset-inline\s*:/);
  });
});

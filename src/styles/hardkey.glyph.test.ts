/**
 * ⛔ **A key's glyph sits beside its label, not above it** — TASK-387B (owner,
 * 2026-10-31: *"the "New Pattern" button … has the glyph above the "New
 * Pattern" text"*).
 *
 * ▶ Tailwind's preflight (`index.css` imports it) makes every `<svg>` a BLOCK,
 * so a `<Glyph>` inside `.wavelyne-hard-button-label` broke its line and sat
 * on top of the words. ⚠ The label stays a block (its ellipsis needs one); the
 * glyph inside it is put back on the line — for every key with a glyph, not
 * only *New pattern*.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const css = readFileSync(join(process.cwd(), 'src', 'styles', 'controls.css'), 'utf8');

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(selector: string): string {
  const at = css.indexOf(`${selector} {`);
  expect(at, `no rule for ${selector}`).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf('}', at));
}

describe('⛔ a command key with a glyph', () => {
  it('puts the glyph on the label’s line, against the preflight’s block svg', () => {
    const glyph = rule('.wavelyne-hard-button-label > svg');
    expect(glyph).toMatch(/display:\s*inline-block/);
    // ⚠ Spaced from the words by a token, never a pixel (Build Philosophy §8).
    expect(glyph).toMatch(/margin-inline-end:\s*var\(--space-/);
  });

  it('keeps the label one line, so the glyph and the words cannot part', () => {
    expect(rule('.wavelyne-hard-button-label')).toMatch(/white-space:\s*nowrap/);
  });
});

/**
 * ⛔ **A toggle key's glyph sits in the middle of its key** — the owner,
 * 2026-10-31, of the Lyric Lane's key: *"the lyrics button doesn't look right
 * either"*. ▶ The same preflight block svg left the `lyrics` glyph against the
 * key's left edge, half off it, while a letter legend (M, S, R, I) sat centred.
 */
describe('⛔ a toggle key with a glyph', () => {
  it('centres its legend, a glyph as a letter', () => {
    const key = rule('.wavelyne-hard-toggle');
    expect(key, '⛔⛔ the toggle key does not centre its legend').toMatch(/display:\s*inline-flex/);
    expect(key).toMatch(/align-items:\s*center/);
    expect(key).toMatch(/justify-content:\s*center/);
  });

  it('keeps the glyph on its line, against the preflight’s block svg', () => {
    expect(rule('.wavelyne-hard-toggle-label > svg')).toMatch(/display:\s*inline-block/);
  });
});

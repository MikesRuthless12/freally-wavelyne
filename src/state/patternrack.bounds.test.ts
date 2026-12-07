/**
 * ⛔⛔ **THE RACK'S BOUNDS ARE RUST'S, AND THIS IS WHAT HOLDS THEM TOGETHER.**
 *
 * ▶ `state/patternrack.ts` carries `MAX_PATTERNS` and `MAX_ROWS` so that the
 * no-backend view reports the model's real limits rather than zero — because
 * zero disabled *New pattern* outright, which is the defect this pair was
 * introduced to fix.
 *
 * ⛔ **A hand-copied constant is a constant that drifts**, and this one drifts
 * silently: raise `MAX_PATTERNS` in Rust and the browser keeps refusing the
 * 513th pattern with no error anywhere. So this reads the numbers out of
 * `crates/wavelyne-project/src/pattern.rs` rather than restating them.
 *
 * ⚠ **It asks the file, not a binding.** `ts-rs` exports types, not consts, so
 * there is nothing generated to compare against — the same reason
 * `state/across.test.ts` parses `window.rs` for its panel mask.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { MAX_PATTERNS, MAX_ROWS } from './patternrack';

const SOURCE = join(process.cwd(), 'crates', 'wavelyne-project', 'src', 'pattern.rs');

/**
 * The value of a `pub const NAME: usize = …;` in Rust.
 *
 * ⚠ Returns `null` rather than throwing, so "the constant was renamed" fails as
 * its own assertion with the name in it instead of as a regex error.
 */
function rustConst(source: string, name: string): number | null {
  const found = new RegExp(`pub const ${name}: usize = (\\d+)`).exec(source);
  return found === null ? null : Number(found[1]);
}

describe('the pattern rack’s bounds', () => {
  const source = readFileSync(SOURCE, 'utf8');

  it.each([
    ['MAX_PATTERNS', MAX_PATTERNS],
    ['MAX_ROWS', MAX_ROWS],
  ])('%s matches the model', (name, ours) => {
    const theirs = rustConst(source, name);
    expect(
      theirs,
      `${name} is not a \`pub const … : usize\` in pattern.rs any more`,
    ).not.toBeNull();
    expect(ours, `${name}: the page says ${ours}, pattern.rs says ${String(theirs)}`).toBe(theirs);
  });

  /**
   * ⛔ **The bound that disabled the button.** `PatternRack` renders
   * `disabled={patterns.length >= maxPatterns}`, so a zero here is not a
   * conservative default — it is the feature switched off.
   */
  it('is never zero, because zero disables the control it bounds', () => {
    expect(MAX_PATTERNS).toBeGreaterThan(0);
    expect(MAX_ROWS).toBeGreaterThan(0);
  });
});

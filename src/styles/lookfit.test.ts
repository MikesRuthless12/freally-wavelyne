/**
 * ⛔ **AN OPEN LOOK FACE IS NEVER WIDER THAN THE RACK SHOWS** — TASK-679C, one of the owner's five
 * notes on the look's samples (2026-11-15: *"the face is about 1,450 px wide, so the Editor rack
 * scrolls"*).
 *
 * ▶ The face was a fixed 60 rem (960 CSS px, 1,440 on his screen at 150 %). In an Editor narrower
 * than that the rack scrolled sideways to show one face, a part at a time. It is as wide as the
 * rack shows now, up to its own 60 rem and never under 44: the rack's list is a size container,
 * the face reads its width, the head and the main row wrap, the picture scales with the face and
 * the sections already wrapped. (`DeviceRack` brings an opened panel into view: `racklayout.test`.)
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const read = (...path: string[]) => stripComments(readFileSync(join(__dirname, ...path), 'utf8'));
const DEVICES = read('devices.css');
const LOOK = read('..', 'components', 'devices', 'look', 'look.css');

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(css: string, selector: string): string {
  const at = css.search(new RegExp(`(^|\\})\\s*${selector.replace(/[.[\]='-]/g, '\\$&')}\\s*\\{`));
  expect(at, `no rule for ${selector}`).toBeGreaterThanOrEqual(0);
  const open = css.indexOf('{', at);
  return css.slice(open + 1, css.indexOf('}', open));
}

describe('an open look face fits the rack', () => {
  it('⛔ the rack’s list says how wide it is: a size container', () => {
    expect(rule(DEVICES, '.wavelyne-device-list')).toMatch(/container-type:\s*inline-size/);
  });

  it('⛔ the face is as wide as that, never over its own 60 rem, never under 44', () => {
    const face = rule(LOOK, '.wavelyne-look-face');
    expect(face).toMatch(/inline-size:\s*clamp\(\s*44rem,\s*calc\(100cqi - 2px\),\s*60rem\s*\)/);
    // ⚠ Not a fixed width any more.
    expect(face).not.toMatch(/inline-size:\s*60rem/);
  });

  it('⛔ its head and its main row wrap rather than push the face wider', () => {
    for (const selector of ['.wavelyne-look-head', '.wavelyne-look-main']) {
      expect(rule(LOOK, selector), selector).toMatch(/flex-wrap:\s*wrap/);
    }
    // ⚠ The head's two ends are the last rule naming both.
    expect(LOOK).toMatch(
      /\.wavelyne-look-head-start,\s*\.wavelyne-look-head-end\s*\{[^}]*flex-wrap:\s*wrap/,
    );
  });

  it('its picture scales with it: as wide as the face, its height following', () => {
    const plot = rule(LOOK, '.wavelyne-look-plot');
    expect(plot).toMatch(/inline-size:\s*100%/);
    expect(plot).toMatch(/block-size:\s*auto/);
  });
});

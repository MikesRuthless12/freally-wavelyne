/**
 * ⛔ **THE TICK THAT PICKS A CARD FOR A GROUP SITS ON THE LINE OF THE CARD'S HEAD** — TASK-679C,
 * one of the owner's five notes on the look's samples (2026-11-15: *"the group-pick boxes float
 * between cards"*).
 *
 * ▶ The rack is a row whose items stretch to its height, and the tick's label centred its box in
 * that height. That was near the top while a card was as tall as its head and a few knobs. THE
 * LOOK gave every card one height (`--device-card-h`, 16.5 rem), and the box hung half-way down
 * the gap between two cards, beside nothing. It is held at the row's top now, in a box as tall as
 * the card's head, so it reads with the card's power key and name.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const read = (...path: string[]) => stripComments(readFileSync(join(__dirname, ...path), 'utf8'));
const DEVICES = read('devices.css');
const LOOK = read('..', 'components', 'devices', 'look', 'look.css');
const TOKENS = read('tokens.css');

/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(css: string, selector: string): string {
  const at = css.search(new RegExp(`(^|\\})\\s*${selector.replace(/[.[\]='-]/g, '\\$&')}\\s*\\{`));
  expect(at, `no rule for ${selector}`).toBeGreaterThanOrEqual(0);
  const open = css.indexOf('{', at);
  return css.slice(open + 1, css.indexOf('}', open));
}

describe('the tick that picks a card for a group', () => {
  it('sits in a row that stretches its items: left to itself it would float at mid-height', () => {
    expect(rule(DEVICES, '.wavelyne-device-list')).toMatch(/align-items:\s*stretch/);
  });

  it('⛔ is held at the top of the row, in a box as tall as the card’s head', () => {
    const pick = rule(DEVICES, '.wavelyne-device-pick');
    expect(pick).toMatch(/align-self:\s*flex-start/);
    expect(pick).toMatch(/block-size:\s*var\(--device-card-head\)/);
    expect(pick).toMatch(/align-items:\s*center/);
  });

  it('⛔ and the head it lines up with is that tall: one number for both', () => {
    expect(TOKENS).toMatch(/--device-card-head:\s*42px/);
    expect(rule(LOOK, '.wavelyne-device-card-head')).toMatch(
      /min-block-size:\s*var\(--device-card-head\)/,
    );
  });

  it('in a collapsed rack is as tall as the folded card', () => {
    expect(
      rule(DEVICES, ".wavelyne-device-rack[data-collapsed='true'] .wavelyne-device-pick"),
    ).toMatch(/block-size:\s*var\(--device-card-folded\)/);
  });
});

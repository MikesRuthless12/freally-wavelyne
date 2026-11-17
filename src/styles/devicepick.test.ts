/**
 * ⛔ **NO TICK BETWEEN THE CARDS; THE HEAD THE CARDS ARE PICKED BY** — TASK-102, TASK-679C, and
 * the owner, 2026-11-17: *"those were actually for grouping, i need to group the same way as
 * Ableton"*.
 *
 * ▶ A card was picked for a group by a tick that sat between the cards, held on the line of the
 * card's head (2026-11-15). It is picked by its head now, Ableton's way: pressed, Ctrl-pressed,
 * Shift-pressed, then Ctrl+G (`rackselect.test.tsx`). The tick's rules are gone with it; the head
 * keeps the one height every card's head has.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const read = (...path: string[]) => stripComments(readFileSync(join(__dirname, ...path), 'utf8'));
const DEVICES = read('devices.css');
const LOOK = read('..', 'components', 'devices', 'look', 'look.css');
const TOKENS = read('tokens.css');

describe('the head a card is picked by', () => {
  it('⛔ leaves no rule for a tick between the cards', () => {
    expect(DEVICES).not.toContain('.wavelyne-device-pick');
    expect(LOOK).not.toContain('.wavelyne-device-pick');
  });

  it('every card’s head is one height', () => {
    expect(TOKENS).toMatch(/--device-card-head:\s*42px/);
    expect(LOOK).toMatch(
      /\.wavelyne-device-card-head\s*\{[^}]*min-block-size:\s*var\(--device-card-head\)/,
    );
  });

  it('⛔ a selected card’s head is lit', () => {
    expect(DEVICES).toMatch(
      /\.wavelyne-device-card\[data-selected='true'\] \.wavelyne-device-card-head\s*\{[^}]*var\(--color-primary-ink\)/,
    );
  });
});

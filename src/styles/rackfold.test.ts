/**
 * ⛔ **A COLLAPSED RACK'S CARD IS ABLETON'S SMALL CARD** — the owner, 2026-11-17, asked whether a
 * collapsed rack should keep its cards' acts: *"it should be like ableton's collapsed rack where it
 * shows the main knobs"*, with two pictures of Ableton's EQ Eight: *"ui card small"* (its title
 * bar with its buttons, its curve, its main knobs) and *"ui card expanded"* (the curve made large,
 * every band's knobs).
 *
 * ▶ A rack of more than four devices draws collapsed (`COLLAPSE_ABOVE`). It hid every card's acts
 * (Open, Reload, Remove): on a busy track no device's face opened from its card until the rack was
 * expanded, while Ableton's small card keeps its title bar's buttons whatever its size. And a card
 * with a side chain stood its *Sidechain from* picker over its picture, a card taller than the
 * rest. ⚠ Folded now, a card is Ableton's small card: its head, its picture, its main knobs and
 * its acts. Its *Sidechain from* (Ableton keeps a side chain behind a toggle), its latency and its
 * notes wait for the rack to be expanded; the face its Open shows is the expanded card.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from './tokens.parse';

const read = (...path: string[]) => stripComments(readFileSync(join(__dirname, ...path), 'utf8'));
const SHEETS = [read('devices.css'), read('..', 'components', 'devices', 'look', 'look.css')];
const FOLDED = ".wavelyne-device-rack[data-collapsed='true'] ";

/** Every selector a collapsed rack hides (`display: none` under it), in either sheet. */
function hiddenWhenFolded(): string[] {
  const hidden: string[] = [];
  for (const css of SHEETS) {
    for (const [, selectors = '', body = ''] of css.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
      if (!/display:\s*none/.test(body)) continue;
      for (const selector of selectors.split(',').map((each) => each.trim())) {
        if (selector.startsWith(FOLDED)) hidden.push(selector.slice(FOLDED.length).trim());
      }
    }
  }
  return hidden;
}

describe('⛔ a collapsed rack’s card, Ableton’s small card', () => {
  it('⛔ keeps its head, its picture, its main knobs and its acts: Open, Reload and Remove', () => {
    const hidden = hiddenWhenFolded();
    for (const part of [
      'wavelyne-device-card-head',
      'wavelyne-device-name',
      'wavelyne-device-card-picture',
      'wavelyne-device-card-knobs',
      'wavelyne-device-card-foot',
      'wavelyne-device-card-actions',
      'wavelyne-device-plate',
    ]) {
      expect(
        hidden.filter((selector) => selector.includes(part)),
        part,
      ).toEqual([]);
    }
  });

  it('⛔ hides what waits for the rack to be expanded: its Sidechain from, latency and notes', () => {
    const hidden = hiddenWhenFolded();
    for (const part of [
      '.wavelyne-device-sidechain',
      '.wavelyne-device-latency',
      '.wavelyne-device-missing',
      '.wavelyne-device-no-editor',
      '.wavelyne-device-guess',
    ]) {
      expect(hidden, part).toContain(part);
    }
  });

  it('draws a folded card as tall as what it still shows', () => {
    const look = SHEETS[1] ?? '';
    expect(look).toMatch(
      /\.wavelyne-device-rack\[data-collapsed='true'\] \.wavelyne-device-card\s*\{[^}]*block-size:\s*auto/,
    );
  });
});

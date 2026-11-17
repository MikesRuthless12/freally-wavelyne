/**
 * ⛔ **THE KIT'S LAMP IS THE SET'S RENDERED ONE** — TASK-679K (the owner, 2026-11-16: *"can you
 * ensure that all my meters and anything else that can use blender to look and feel
 * "ULTRA-REALISTIC" can do so"*).
 *
 * ▶ The lamp beside a word (`LedWord`) and in a tab was an 8 px CSS circle. It is the fleet
 * hardware set's lamp now (`Freally/blender/fader.py`, `lamp_*`, synced by `art:fader`): a domed
 * lens in an anodized ring, smoked when off, lit green, amber or red. Its tokens and files are
 * held by `components/hardware/art.test.ts`; this holds the kit's sheet to them.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import dark from '../../public/ui/fader/dark/hardware.json';
import { declarationsIn, readTokensCss, themeDeclarations } from './tokens.parse';

const KIT = readFileSync(join(__dirname, 'kit.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** The declarations of the rule whose selector list is exactly `selector`. */
function ruleOf(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/\s+/g, '\\s*');
  const found = new RegExp(`(?:^|})\\s*${escaped}\\s*\\{([^}]*)\\}`).exec(KIT);
  if (found === null) throw new Error(`no rule for ${selector}`);
  return found[1] ?? '';
}

describe('⛔ the kit’s lamp', () => {
  it('the set has a lamp tile for every state the kit draws', () => {
    expect(Object.keys(dark.lamp.tiles).sort()).toEqual(['off', 'on', 'stop', 'warn']);
    // ⚠ 8 px across in a tile a page px larger each way: the box the kit keeps.
    expect(dark.lamp.lamp).toBe(8);
    expect(dark.lamp.tile).toBe(10);
  });

  it('wears the off tile, laid a page px past its 8 px box (its ring’s shadow)', () => {
    const before = ruleOf('.wavelyne-kit-led::before');
    expect(before).toContain('var(--hw-art-lamp_off)');
    // ⚠ 1 px of 8 each way: the tile's 10 over the lamp's 8.
    expect(before).toMatch(/inset:\s*-12\.5%/);
    expect(ruleOf('.wavelyne-kit-led')).toMatch(/inline-size:\s*8px/);
  });

  it.each([
    [
      'on',
      ".wavelyne-kit-led[data-state='on']::before,\n.wavelyne-kit-tab[aria-selected='true'] > .wavelyne-kit-led::before",
    ],
    ['warn', ".wavelyne-kit-led[data-state='warn']::before"],
    ['stop', ".wavelyne-kit-led[data-state='stop']::before"],
  ])('lit %s, it wears that tile', (state, selector) => {
    expect(ruleOf(selector)).toContain(`var(--hw-art-lamp_${state})`);
  });

  it('⛔ lit, it glows in the dark theme and not in the light (no second ring round its bezel)', () => {
    expect(
      ruleOf(
        ".wavelyne-kit-led[data-state='on'],\n.wavelyne-kit-tab[aria-selected='true'] > .wavelyne-kit-led",
      ),
    ).toContain('var(--kit-lamp-glow)');
    const root = declarationsIn(readTokensCss(), ':root');
    expect(root.get('--kit-lamp-glow')).toMatch(/^0 0 6px/);
    expect(root.get('--light-kit-lamp-glow')).toBe('none');
    expect(themeDeclarations('light').get('--kit-lamp-glow')).toBe('var(--light-kit-lamp-glow)');
  });

  it('⛔ no flat dot left under the tile: no fill, no ring of its own', () => {
    const lamp = ruleOf('.wavelyne-kit-led');
    expect(lamp).not.toMatch(/background|border:/);
  });
});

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

/**
 * ⛔ **THE LIGHT THAT SWITCHES A DEVICE IS THE SAME LAMP** — the owner, 2026-11-17: *"you should
 * just have to click the light to turn on and off the plugin … just like Ableton's"*. A device's
 * card, its group's bar and its open face switch it with the set's lamp (`LampToggle`).
 */
describe('⛔ the light that switches a device', () => {
  const CONTROLS = readFileSync(join(__dirname, 'controls.css'), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  /** The declarations of the rule in controls.css whose selector list is exactly `selector`. */
  function controlRule(selector: string): string {
    const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/\s+/g, '\\s*');
    const found = new RegExp(`(?:^|})\\s*${escaped}\\s*\\{([^}]*)\\}`).exec(CONTROLS);
    if (found === null) throw new Error(`no rule for ${selector}`);
    return found[1] ?? '';
  }

  it('wears the set’s off tile, and its on tile when pressed', () => {
    expect(controlRule('.wavelyne-lamp-toggle-lamp::before')).toContain('var(--hw-art-lamp_off)');
    expect(
      controlRule(
        ".wavelyne-lamp-toggle[aria-pressed='true'] .wavelyne-lamp-toggle-lamp::before",
      ),
    ).toContain('var(--hw-art-lamp_on)');
  });

  it('⛔ is pressed anywhere in a box the hit target’s size (§ F-35), no key round it', () => {
    const box = controlRule('.wavelyne-lamp-toggle');
    expect(box).toMatch(/inline-size:\s*var\(--hit-target-min\)/);
    expect(box).toMatch(/block-size:\s*var\(--hit-target-min\)/);
    expect(box).toMatch(/background:\s*none/);
    expect(box).toMatch(/border:\s*0/);
  });

  it('⛔ off under the pointer it is ringed white; on, it glows whatever the pointer does', () => {
    expect(
      controlRule(
        ".wavelyne-lamp-toggle[aria-pressed='false']:hover:not(:disabled) .wavelyne-lamp-toggle-lamp",
      ),
    ).toContain('var(--color-text)');
    expect(
      controlRule(
        ".wavelyne-lamp-toggle[aria-pressed='true'] .wavelyne-lamp-toggle-lamp,\n.wavelyne-lamp-toggle[aria-pressed='true']:hover:not(:disabled) .wavelyne-lamp-toggle-lamp",
      ),
    ).toContain('var(--kit-lamp-glow)');
  });
});

/**
 * ⛔ **THE LIGHT FILLS ITS CIRCLE, AND THE ARROW IS AS SMALL AS IT** — the owner, 2026-11-17, on
 * the card's head in the release app: *"the lamp needs to fill the circle and the down and up
 * arrow button needs to be as small as the circle"*. The lamp's lens is 0.54 of its tile (the
 * set's `LAMP_LENS_R` 0.27 of `LAMP_TILE` 1.0), so the tile is laid about 190 % of the circle and
 * clipped round: the lit lens is the whole circle, as Ableton's activator is. The arrow beside it
 * is a ring the circle's size, in the same hit target.
 */
describe('⛔ the card’s head: the light fills its circle, the arrow is its size', () => {
  const CONTROLS = readFileSync(join(__dirname, 'controls.css'), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const DEVICES = readFileSync(join(__dirname, 'devices.css'), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
  const block = (css: string, selector: string) => {
    const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const found = new RegExp(`(?:^|})\\s*${escaped}\\s*\\{([^}]*)\\}`).exec(css);
    if (found === null) throw new Error(`no rule for ${selector}`);
    return found[1] ?? '';
  };

  it('⛔ the lamp is clipped round, its tile laid so the lens fills it', () => {
    const lamp = block(CONTROLS, '.wavelyne-lamp-toggle-lamp');
    expect(lamp).toMatch(/overflow:\s*hidden/);
    expect(lamp).toMatch(/border-radius:\s*50%/);
    const inset = /inset:\s*(-?[\d.]+)%/.exec(
      block(CONTROLS, '.wavelyne-lamp-toggle-lamp::before'),
    );
    // ⚠ 1 / 0.54 ≈ 1.85 of the circle: an inset of 42.5 % each way or more hides the ring.
    expect(Number(inset?.[1])).toBeLessThanOrEqual(-42.5);
  });

  it('⛔ the arrow is a ring the lamp’s size, in the hit target', () => {
    const lampSize = /inline-size:\s*(\d+)px/.exec(
      block(CONTROLS, '.wavelyne-lamp-toggle-lamp'),
    )?.[1];
    const arrow = block(DEVICES, '.wavelyne-card-arrow');
    expect(arrow).toMatch(/inline-size:\s*var\(--hit-target-min\)/);
    const ring = block(DEVICES, '.wavelyne-card-arrow-ring');
    expect(ring).toMatch(new RegExp(`inline-size:\\s*${lampSize ?? 'x'}px`));
    expect(ring).toMatch(new RegExp(`block-size:\\s*${lampSize ?? 'x'}px`));
    expect(ring).toMatch(/border-radius:\s*50%/);
  });
});

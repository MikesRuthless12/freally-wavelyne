/**
 * ⛔⛔ **FR-040's LARGE TARGETS, AS THE STYLESHEET DRAWS THEM** — TASK-448 (Freally Playmaker's
 * plan: *"Every interactive element >= 44x44 px at 1x; an "Accessibility size" toggle raises to
 * >= 64 px and scales type 125 %"*).
 *
 * ⚠ jsdom has no layout, so the sizes are read where they are set: a pad is 64 px or more each
 * way (96 px larger), a slot and a note of the editor's grid 44 px (64 px larger), and the larger
 * face's type 125 %.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { stripComments } from '../../../styles/tokens.parse';

const CSS = stripComments(readFileSync(join(__dirname, 'chordtrigger.css'), 'utf8'));

/** The declarations of the rule whose selector is exactly `selector`. */
function rule(selector: string): Map<string, string> {
  for (const match of CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const heads = (match[1] ?? '').split(',').map((one) => one.trim());
    if (!heads.includes(selector)) continue;
    const out = new Map<string, string>();
    for (const declaration of (match[2] ?? '').split(';')) {
      const [property = '', value = ''] = declaration.split(/:(.*)/s).map((part) => part.trim());
      if (property !== '') out.set(property, value);
    }
    return out;
  }
  throw new Error(`chordtrigger.css has no rule for ${selector}`);
}

const px = (value: string | undefined): number => Number(/^(\d+)px$/.exec(value ?? '')?.[1] ?? 0);

const LARGE = ".wavelyne-chordtrigger-face[data-large='true']";

describe('⛔ Chord Trigger’s targets are large (FR-040)', () => {
  it('a pad: 64 px or more each way, 96 px under Larger targets', () => {
    const pad = rule('.wavelyne-chordtrigger-pad');
    expect(px(pad.get('min-inline-size'))).toBeGreaterThanOrEqual(64);
    expect(px(pad.get('min-block-size'))).toBeGreaterThanOrEqual(64);
    const large = rule(`${LARGE} .wavelyne-chordtrigger-pad`);
    expect(px(large.get('min-inline-size'))).toBeGreaterThanOrEqual(96);
    expect(px(large.get('min-block-size'))).toBeGreaterThanOrEqual(96);
  });

  it('every other control (a slot, a note, a cap, a segment, the dwell, the name): 44 px, 64 px larger', () => {
    const slot = rule('.wavelyne-chordtrigger-slot');
    expect(px(slot.get('min-inline-size'))).toBeGreaterThanOrEqual(44);
    expect(px(slot.get('min-block-size'))).toBeGreaterThanOrEqual(44);
    expect(
      px(rule(`${LARGE} .wavelyne-chordtrigger-slot`).get('min-block-size')),
    ).toBeGreaterThanOrEqual(64);
    const cap = rule('.wavelyne-chordtrigger-face .wavelyne-kit-cap');
    expect(px(cap.get('inline-size'))).toBeGreaterThanOrEqual(44);
    expect(px(cap.get('block-size'))).toBeGreaterThanOrEqual(44);
    const largeCap = rule(`${LARGE} .wavelyne-kit-cap`);
    expect(px(largeCap.get('inline-size'))).toBeGreaterThanOrEqual(64);
    expect(px(largeCap.get('block-size'))).toBeGreaterThanOrEqual(64);
    for (const kit of ['.wavelyne-kit-segment', '.wavelyne-kit-numwin']) {
      const each = rule(`.wavelyne-chordtrigger-face ${kit}`);
      expect(px(each.get('min-inline-size')), kit).toBeGreaterThanOrEqual(44);
      expect(px(each.get('min-block-size')), kit).toBeGreaterThanOrEqual(44);
      expect(px(rule(`${LARGE} ${kit}`).get('min-block-size')), kit).toBeGreaterThanOrEqual(64);
    }
    const name = rule('.wavelyne-chordtrigger-name');
    expect(px(name.get('min-block-size'))).toBeGreaterThanOrEqual(44);
    expect(
      px(rule(`${LARGE} .wavelyne-chordtrigger-name`).get('min-block-size')),
    ).toBeGreaterThanOrEqual(64);
  });

  it('the larger face’s type is 125 %', () => {
    expect(rule(LARGE).get('font-size')).toBe('125%');
  });

  it('⛔ what the scan lights is ringed — solid on a target or group, dashed on back', () => {
    expect(rule(".wavelyne-chordtrigger-face [data-scan='on']").get('outline')).toMatch(/solid/);
    expect(rule(".wavelyne-chordtrigger-face [data-scan='back']").get('outline')).toMatch(
      /dashed/,
    );
  });
});

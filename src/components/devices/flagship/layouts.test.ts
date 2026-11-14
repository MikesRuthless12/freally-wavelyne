/**
 * ⛔⛔ **EVERY CONTROL OF EACH OF THE SIX, ON ITS FACE, ONCE** — TASK-654. Each face draws every
 * control itself (the panel's grid stands aside: `OWN_CONTROLS`), so a control left out of its
 * layout would be a control nobody can reach, and one listed twice two knobs for one value. ⚠
 * Read against the registry's own lists (`crates/wavelyne-dsp/src/registry.rs`), so a control a
 * builder appends there and nobody lays out goes red here.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { OWN_CONTROLS } from '../ownControls';

import { CHORUS_LAYOUT } from './ChorusFace';
import { CLIPPER_LAYOUT } from './ClipperFace';
import { idsOf, type FaceLayout } from './ControlFace';
import { FILTER_LAYOUT } from './FilterFace';
import { FLANGER_LAYOUT } from './FlangerFace';
import { PHASER_LAYOUT } from './PhaserFace';
import { TAPE_LAYOUT } from './TapeFace';

const REGISTRY = readFileSync(
  join(__dirname, '..', '..', '..', '..', 'crates', 'wavelyne-dsp', 'src', 'registry.rs'),
  'utf8',
);

/** The ids of a `const <NAME>: … = [ … ];` list of the registry, in order. */
function idsIn(name: string): string[] {
  const start = REGISTRY.search(new RegExp(`const ${name}\\b[^=]*=\\s*(?:&)?\\[`));
  if (start < 0) throw new Error(`${name} is not in the registry`);
  const end = REGISTRY.indexOf('\n];', start);
  const body = REGISTRY.slice(start, end);
  return [...body.matchAll(/ParamSpec::(?:new|choice)\(\s*"([a-z0-9_]+)"/g)].map(
    (match) => match[1] ?? '',
  );
}

/** ⛔ The Filter's: its own 49, then `filter_block!` for filters 2 to 4. */
function filterIds(): string[] {
  const own = idsIn('FILTER_OWN');
  const macro = REGISTRY.slice(REGISTRY.indexOf('macro_rules! filter_block'));
  const fields = [
    ...macro
      .slice(0, macro.indexOf('\n}'))
      .matchAll(/concat!\("filter", \$n, "_([a-z_]+)"\)/g),
  ].map((match) => match[1] ?? '');
  return [...own, ...[2, 3, 4].flatMap((n) => fields.map((field) => `filter${String(n)}_${field}`))];
}

const DEVICES: readonly (readonly [string, FaceLayout, () => string[]])[] = [
  ['tape', TAPE_LAYOUT, () => idsIn('TAPE_PARAMS')],
  ['clipper', CLIPPER_LAYOUT, () => idsIn('CLIPPER_PARAMS')],
  ['chorus', CHORUS_LAYOUT, () => idsIn('CHORUS_PARAMS')],
  ['flanger', FLANGER_LAYOUT, () => idsIn('FLANGER_PARAMS')],
  ['phaser', PHASER_LAYOUT, () => idsIn('PHASER_PARAMS')],
  ['filter', FILTER_LAYOUT, filterIds],
];

/** The counts the builders reported (TASK-641, TASK-644, TASK-645): the parse reads real lists. */
const COUNTS: Readonly<Record<string, number>> = {
  tape: 45,
  clipper: 18,
  chorus: 26,
  flanger: 15,
  phaser: 45,
  filter: 85,
};

describe('⛔ each face lays out every control of its device, once', () => {
  for (const [type, layout, registry] of DEVICES) {
    it(`${type}: the registry's ${String(COUNTS[type])}, each exactly once`, () => {
      const wanted = registry();
      expect(wanted.length, `${type}'s list read from the registry`).toBe(COUNTS[type]);
      const drawn = idsOf(layout);
      const twice = drawn.filter((id, at) => drawn.indexOf(id) !== at);
      expect(twice, `${type}: laid out twice`).toEqual([]);
      expect([...drawn].sort(), `${type}: the layout against the registry`).toEqual(
        [...wanted].sort(),
      );
    });
  }

  it('and the panel draws no grid under any of them', () => {
    for (const [type] of DEVICES) expect(OWN_CONTROLS.has(type), type).toBe(true);
  });
});

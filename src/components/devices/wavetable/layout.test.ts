/**
 * ⛔⛔ **EVERY ONE OF WAVELYNE WAVETABLE'S CONTROLS HAS A PLACE ON ITS FACE** — TASK-674. The face
 * draws them all itself (`ownControls.ts`: the panel's grid stands aside), so a control with no
 * place would be a control nobody can reach. Held against the roster's own list
 * (`controls.fixture.json`, kept current by `wavelyne-app`'s
 * `the_faces_controls_fixture_is_the_rosters`).
 */
import { describe, expect, it } from 'vitest';

import { OWN_CONTROLS } from '../ownControls';
import fixture from './controls.fixture.json';
import { GROUP_KEYS } from './labels';
import {
  ARP_BLOCKS,
  CLIP_BLOCKS,
  GLOBAL_BLOCKS,
  KEYBOARD_BLOCKS,
  KINDS,
  LAYER_BLOCKS,
  MIXER_BLOCKS,
  NOISE_BLOCKS,
  SUB_BLOCKS,
  VARIATION_BLOCKS,
  envelopeBlocks,
  everyIdDrawn,
  filterBlocks,
  kindBlocks,
  lfoBlocks,
  oscBlocks,
  oscHead,
  type Block,
} from './layout';

// ⛔ A retired control (no live patent, 2026-12-05) has no place: every other one has.
const ROSTER = (fixture as readonly { readonly id: string; readonly retired?: boolean }[])
  .filter((param) => param.retired !== true)
  .map((param) => param.id);

describe("Wavelyne Wavetable's layout", () => {
  it('is drawn by its own face, not the panel grid', () => {
    expect(OWN_CONTROLS.has('wavetable')).toBe(true);
  });

  it('reads the real roster', () => {
    // ⚠ The canary: the synth has hundreds of controls; a fixture that stopped parsing would make
    // every assertion below pass over nothing.
    expect(ROSTER.length).toBeGreaterThan(600);
    expect(ROSTER).toContain('osc1_position');
    expect(ROSTER).toContain('macro8');
  });

  it('gives every control a place', () => {
    const drawn = new Set(everyIdDrawn());
    expect(ROSTER.filter((id) => !drawn.has(id))).toEqual([]);
  });

  it('draws no control the synth does not have', () => {
    const roster = new Set(ROSTER);
    expect(everyIdDrawn().filter((id) => !roster.has(id))).toEqual([]);
  });

  it('draws no control twice in one view', () => {
    const once = (blocks: readonly Block[], head: readonly string[] = []) => {
      const ids = [...head, ...blocks.flatMap((block) => block.ids)];
      expect(ids.length, ids.join(' ')).toBe(new Set(ids).size);
    };
    for (let n = 1; n <= 3; n += 1) {
      for (const kind of KINDS) once([...oscBlocks(n), ...kindBlocks(n, kind)], oscHead(n));
    }
    once(SUB_BLOCKS);
    once(NOISE_BLOCKS);
    once([...filterBlocks(1), ...filterBlocks(2), ...MIXER_BLOCKS]);
    for (let n = 1; n <= 4; n += 1) once(envelopeBlocks(n));
    for (let n = 1; n <= 10; n += 1) once(lfoBlocks(n));
    once(VARIATION_BLOCKS);
    once([...ARP_BLOCKS, ...CLIP_BLOCKS]);
    once([...KEYBOARD_BLOCKS, ...LAYER_BLOCKS]);
    once(GLOBAL_BLOCKS);
    // ⚠ Across the whole face only an oscillator's kinds share controls (a sample's region is a
    // multisample's too) — one kind is drawn at a time.
    const all = everyIdDrawn();
    expect(all.length).toBe(new Set(all).size);
  });

  it('names every group it draws', () => {
    const keys = new Set<string>(GROUP_KEYS);
    const blocks: Block[] = [
      ...oscBlocks(1),
      ...KINDS.flatMap((kind) => kindBlocks(1, kind)),
      ...SUB_BLOCKS,
      ...NOISE_BLOCKS,
      ...filterBlocks(1),
      ...MIXER_BLOCKS,
      ...envelopeBlocks(1),
      ...lfoBlocks(1),
      ...VARIATION_BLOCKS,
      ...ARP_BLOCKS,
      ...CLIP_BLOCKS,
      ...KEYBOARD_BLOCKS,
      ...LAYER_BLOCKS,
      ...GLOBAL_BLOCKS,
    ];
    expect(blocks.filter((block) => !keys.has(block.key)).map((block) => block.key)).toEqual([]);
  });

  it('puts the main controls first and large: one main group a part, at most', () => {
    const mains = (blocks: readonly Block[]) => blocks.filter((block) => block.main === true);
    expect(mains(oscBlocks(1))).toHaveLength(1);
    expect(oscBlocks(1)[0]?.main).toBe(true);
    for (const kind of KINDS) expect(mains(kindBlocks(1, kind)).length).toBeLessThanOrEqual(1);
    expect(mains(filterBlocks(1))).toHaveLength(1);
    expect(mains(envelopeBlocks(1))).toHaveLength(1);
    expect(mains(lfoBlocks(1))).toHaveLength(1);
  });
});

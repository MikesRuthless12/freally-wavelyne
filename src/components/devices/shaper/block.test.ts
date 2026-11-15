/**
 * ⛔ Wavelyne Shaper's block, changed one thing at a time — TASK-654: a band drawn or given back,
 * the band below followed, a slot set, the chain reordered. Each a new block; the old untouched.
 */
import { describe, expect, it } from 'vitest';

import type { ShaperBlock } from '../../../bindings/ShaperBlock';
import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import {
  ownCurve,
  playsBand,
  pointsAt,
  withCurve,
  withMoved,
  withPoints,
  withSlot,
} from './block';
import { KIND_IDS } from './controls';

const p = (x: number, y: number): ShaperPoint => ({ x, y, tension: 0, segment: 'curve' });
const RAMP = [p(0, 0), p(1, 1)];

function fresh(): ShaperBlock {
  return {
    order: [...KIND_IDS],
    curves: KIND_IDS.map(() => ({ a: [null, null, null], b: [null, null, null] })),
    bank: Array.from({ length: 11 }, () => null),
  };
}

describe('a band drawn and given back', () => {
  it('draws one band of one lane, and leaves the old block as it was', () => {
    const before = fresh();
    const after = withCurve(before, 3, 1, 2, RAMP);
    expect(ownCurve(after, 3, 1, 2)).toEqual(RAMP);
    expect(ownCurve(after, 3, 0, 2)).toBeNull();
    expect(ownCurve(before, 3, 1, 2), 'the old block').toBeNull();
  });

  it('follows the nearest band below with a curve, else the default', () => {
    const drawn = withCurve(fresh(), 0, 0, 0, RAMP);
    expect(playsBand(drawn, 0, 0, 2)).toBe(0);
    expect(playsBand(fresh(), 0, 0, 2)).toBeNull();
    expect(playsBand(withCurve(drawn, 0, 0, 1, RAMP), 0, 0, 2)).toBe(1);
  });

  it('gives a band back to the band below', () => {
    const drawn = withCurve(fresh(), 0, 0, 1, RAMP);
    expect(ownCurve(withCurve(drawn, 0, 0, 1, null), 0, 0, 1)).toBeNull();
  });
});

describe('the chain reordered', () => {
  it('moves a kind one place, and not past either end', () => {
    const block = fresh();
    expect(withMoved(block, 'pan', -1).order.slice(0, 2)).toEqual(['pan', 'volume']);
    expect(withMoved(block, 'volume', -1)).toBe(block);
    expect(withMoved(block, 'reverb', 1)).toBe(block);
  });
});

describe('the bank and the editor’s target', () => {
  it('sets and empties a slot', () => {
    const slot = { kind: 'pan', lane: 0, band: null, points: RAMP };
    const held = withSlot(fresh(), 4, slot);
    expect(held.bank[4]).toEqual(slot);
    expect(withSlot(held, 4, null).bank[4]).toBeNull();
  });

  it('shows and writes a lane or a slot — and writes nothing into an empty slot', () => {
    const block = withSlot(fresh(), 2, { kind: 'volume', lane: 0, band: 1, points: RAMP });
    const playing = KIND_IDS.map(() => [
      [RAMP, RAMP, RAMP],
      [RAMP, RAMP, RAMP],
    ]);
    expect(pointsAt(block, playing, { on: 'slot', slot: 2 })).toEqual(RAMP);
    expect(pointsAt(block, playing, { on: 'lane', kind: 1, lane: 0, band: 0 })).toBe(RAMP);
    const flat = [p(0, 0.5), p(1, 0.5)];
    expect(withPoints(block, { on: 'slot', slot: 2 }, flat).bank[2]?.points).toEqual(flat);
    expect(withPoints(block, { on: 'slot', slot: 3 }, flat)).toBe(block);
    expect(ownCurve(withPoints(block, { on: 'lane', kind: 5, lane: 1, band: 0 }, flat), 5, 1, 0)).toEqual(flat);
  });
});

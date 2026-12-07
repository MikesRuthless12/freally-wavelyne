/**
 * ⛔ The curve editor's arithmetic — TASK-654: points stay a curve the device will read, a grid
 * line is where it says, a cycle is as long as its Sync, and taps make a rate.
 */
import { describe, expect, it } from 'vitest';

import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import {
  cycleBeats,
  insertPoint,
  isSound,
  movePoint,
  removePoint,
  snapX,
  TAP_GAP_MS,
  tapped,
  tapRate,
  traceAt,
  tracePath,
  withSegment,
  withTension,
} from './curveMath';

const p = (x: number, y: number): ShaperPoint => ({ x, y, tension: 0, segment: 'curve' });

describe('the curve editor keeps a curve the device will read', () => {
  it('reads the device rules: time never runs back, never three points at one time', () => {
    expect(isSound([p(0, 0), p(1, 1)], 64)).toBe(true);
    expect(isSound([p(0.5, 0), p(0.5, 1)], 64), 'a jump').toBe(true);
    expect(isSound([p(0.5, 0), p(0.5, 1), p(0.5, 0.2)], 64), 'a third point').toBe(false);
    expect(isSound([p(0.6, 0), p(0.2, 1)], 64)).toBe(false);
    expect(isSound([p(0, 1.2)], 64)).toBe(false);
    expect(isSound([], 64)).toBe(false);
    expect(isSound([p(0, 0), p(0.5, 0), p(1, 0)], 2), 'more than the curve holds').toBe(false);
  });

  it('holds a dragged point between its neighbours, and on the graph', () => {
    const curve = [p(0, 0), p(0.5, 0.5), p(1, 1)];
    expect(movePoint(curve, 1, 0.9, 2)[1]).toMatchObject({ x: 0.9, y: 1 });
    expect(movePoint(curve, 1, 1.4, 0.3)[1]?.x).toBe(1);
    expect(movePoint(curve, 1, -1, 0.3)[1]?.x).toBe(0);
  });

  it('never lets a dragged point be a third at one time', () => {
    const jump = [p(0, 0), p(0.5, 0), p(0.5, 1), p(1, 1)];
    const moved = movePoint(jump, 3, 0.2, 1);
    expect(moved[3]?.x).toBeGreaterThan(0.5);
    expect(isSound(moved, 64)).toBe(true);
  });

  it('adds a point in time order, shaped like the segment it splits — and refuses a full curve', () => {
    const curve = [p(0, 0), { x: 1, y: 1, tension: 0.4, segment: 'power' as const }];
    const added = insertPoint(curve, 0.25, 0.75, 64);
    expect(added?.index).toBe(1);
    expect(added?.points[1]).toMatchObject({ x: 0.25, y: 0.75, segment: 'power', tension: 0.4 });
    expect(insertPoint(curve, 0.25, 0.75, 2)).toBeNull();
  });

  it('takes a point away but leaves two', () => {
    expect(removePoint([p(0, 0), p(0.5, 1), p(1, 0)], 1)).toHaveLength(2);
    expect(removePoint([p(0, 0), p(1, 0)], 1)).toBeNull();
  });

  it('reshapes and bends one segment, the bend held to −1 … 1', () => {
    const curve = [p(0, 0), p(1, 1)];
    expect(withSegment(curve, 1, 'stairs')[1]?.segment).toBe('stairs');
    expect(withTension(curve, 1, 3)[1]?.tension).toBe(1);
    expect(withTension(curve, 1, -3)[1]?.tension).toBe(-1);
  });

  it('snaps to the grid only when asked', () => {
    expect(snapX(0.3, 4, true)).toBe(0.25);
    expect(snapX(0.3, 4, false)).toBe(0.3);
    expect(snapX(1.7, 4, true)).toBe(1);
  });
});

describe('a cycle is as long as its Sync', () => {
  it('reads each note value, straight, dotted and triplet', () => {
    expect(cycleBeats(0)).toBeNull();
    expect(cycleBeats(40), 'Note').toBeNull();
    expect(cycleBeats(1), '1/128').toBeCloseTo(1 / 32);
    expect(cycleBeats(10), '1/16').toBeCloseTo(0.25);
    expect(cycleBeats(16), '1/4').toBe(1);
    expect(cycleBeats(17), '1/4 dotted').toBe(1.5);
    expect(cycleBeats(18), '1/4 triplet').toBeCloseTo(2 / 3);
    expect(cycleBeats(22), 'one bar').toBe(4);
    expect(cycleBeats(22, 3, 4), 'one bar of 3/4').toBe(3);
    expect(cycleBeats(22, 6, 8), 'one bar of 6/8').toBe(3);
    expect(cycleBeats(37), '32 bars').toBe(128);
  });
});

describe('tap tempo', () => {
  it('makes a rate from the taps, one cycle a tap, and starts again after a pause', () => {
    let taps = tapped([], 1_000);
    expect(tapRate(taps)).toBeNull();
    taps = tapped(taps, 1_500);
    taps = tapped(taps, 2_000);
    expect(tapRate(taps)).toBeCloseTo(2);
    taps = tapped(taps, 2_000 + TAP_GAP_MS + 1);
    expect(taps).toHaveLength(1);
  });
});

describe('a trace', () => {
  it('is drawn as a path across its box, the top the curve’s top', () => {
    expect(tracePath([0, 1], 100, 50)).toBe('M0.0,50.0 L100.0,0.0');
    expect(tracePath([0.5], 100, 50)).toBe('');
  });

  it('reads its level between its cells, or nothing without one', () => {
    expect(traceAt([0, 1], 0.25)).toBeCloseTo(0.25);
    expect(traceAt(null, 0.25)).toBeNull();
  });
});

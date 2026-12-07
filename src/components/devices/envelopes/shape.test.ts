/**
 * ⛔⛔ **A DRAWN SHAPE IS ONE THE BACKEND TAKES** — TASK-378, stage 2.
 *
 * ▶ `device_draw_envelope` refuses a shape out of bounds (`Shape::is_sound`):
 * more than 21 points, a time past a minute, a level past 0..1, a tension past
 * −1..1, a held point it does not have, a loop that starts after its held
 * point. Every edit here holds its numbers to those bounds, so the page never
 * sends what it could have held.
 */

import { describe, expect, it } from 'vitest';

import type { ShapeView } from '../../../bindings/ShapeView';

import {
  MAX_MS,
  MAX_POINTS,
  addPoint,
  inBounds,
  isSound,
  length,
  movePoint,
  removePoint,
  shownTime,
  timeFromShown,
  valueAt,
  withLoop,
  withLoopStart,
  withSustain,
} from './shape';

/** Handscore's bypassed envelope: DAHDSR at 0 / 5 / 0 / 200 / 0.7 / 300 ms. */
function init(): ShapeView {
  const at = (time: number, level: number) => ({
    time,
    level,
    tension: 0,
    bend: 'tension' as const,
  });
  return {
    start: 0,
    points: [at(0, 0), at(5, 1), at(0, 1), at(200, 0.7), at(300, 0)],
    sustain: 3,
    loopStart: null,
    loopMode: 'off',
  };
}

describe('an envelope shape', () => {
  it('runs through its points', () => {
    const shape = init();
    expect(length(shape)).toBe(505);
    expect(valueAt(shape, 5)).toBeCloseTo(1);
    expect(valueAt(shape, 205)).toBeCloseTo(0.7);
    expect(valueAt(shape, 10_000)).toBe(0);
  });

  it('⛔ holds a moved point to a minute and to 0..1', () => {
    const moved = movePoint(init(), 3, 1e9, 7);
    expect(moved.points[3]?.time).toBe(MAX_MS);
    expect(moved.points[3]?.level).toBe(1);
    const down = movePoint(init(), 3, -50, -2);
    expect(down.points[3]?.time).toBe(0);
    expect(down.points[3]?.level).toBe(0);
    expect(isSound(moved) && isSound(down)).toBe(true);
  });

  it('⛔ adds no 22nd point', () => {
    let shape: ShapeView | null = init();
    while (shape !== null && shape.points.length < MAX_POINTS) {
      shape = addPoint(shape, length(shape) + 10, 0.5);
    }
    expect(shape?.points).toHaveLength(MAX_POINTS);
    expect(addPoint(shape ?? init(), 1, 0.5)).toBeNull();
  });

  it('splits the segment a point lands in, and the later points stay where they were', () => {
    const added = addPoint(init(), 105, 0.9);
    expect(added?.points).toHaveLength(6);
    expect(added?.points[3]).toMatchObject({ time: 100, level: 0.9 });
    expect(added?.points[4]).toMatchObject({ time: 100, level: 0.7 });
    // ⚠ The held point is the same point, one further along.
    expect(added?.sustain).toBe(4);
    expect(length(added ?? init())).toBe(505);
  });

  it('gives a removed point’s time to the one after it, and keeps the hold on a point it has', () => {
    const gone = removePoint(init(), 4);
    expect(gone?.points).toHaveLength(4);
    expect(gone?.sustain).toBe(3);
    const held = removePoint(init(), 3);
    expect(held?.points[3]).toMatchObject({ time: 500, level: 0 });
    expect(held?.sustain).toBe(2);
    expect(removePoint({ ...init(), points: init().points.slice(0, 1), sustain: 0 }, 0)).toBeNull();
  });

  it('loops back to a point at or before the one it holds', () => {
    const looped = withLoop(init(), 'pingPong');
    expect(looped).toMatchObject({ loopMode: 'pingPong', sustain: 3, loopStart: 1 });
    expect(withLoopStart(looped, 9).loopStart).toBe(3);
    expect(withLoop(looped, 'off')).toMatchObject({ loopMode: 'off', loopStart: null });
    // ⚠ Held earlier than the loop starts, the loop goes.
    expect(withSustain(looped, 0)).toMatchObject({ sustain: 0, loopStart: null, loopMode: 'off' });
  });

  it('⛔ is put in bounds whole before it is sent', () => {
    const wild: ShapeView = {
      start: 4,
      points: Array.from({ length: 30 }, () => ({
        time: 90_000,
        level: 3,
        tension: -9,
        bend: 'sCurve' as const,
      })),
      sustain: 40,
      loopStart: 2,
      loopMode: 'forward',
    };
    expect(isSound(wild)).toBe(false);
    const held = inBounds(wild);
    expect(isSound(held)).toBe(true);
    expect(held.points).toHaveLength(MAX_POINTS);
    expect(held).toMatchObject({ start: 1, sustain: null, loopStart: null, loopMode: 'off' });
  });

  it('shows a tempo-locked time in beats at 120 BPM, and keeps it in milliseconds', () => {
    expect(shownTime(250, true)).toBe(0.5);
    expect(shownTime(250, false)).toBe(250);
    expect(timeFromShown(2, true)).toBe(1000);
  });
});

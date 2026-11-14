/**
 * ⛔⛔ **THE MODULATION BLOCK AS THE ENGINE READS IT** — TASK-654. The faces of Wavelyne Phaser and
 * Wavelyne Filter draw what the device plays, so each reading here is the engine's own rule
 * (`wavelyne_dsp::devices::motion`): pinned against the Rust constants, read from its source, and
 * against the rules its `take`, `fires`, `step_at` and `drawn_value` follow.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import {
  DEFAULT_STEPS,
  GRID_BEATS,
  MAX_POINTS,
  MAX_SLOTS,
  MAX_STEPS,
  STARTING_POINTS,
  drawnAt,
  fires,
  pointsOf,
  slotCount,
  stepAt,
  widestGap,
  withPointAdded,
  withPointLaw,
  withPointMoved,
  withPointRemoved,
  withSlot,
  withStep,
} from './motion';

const MOTION = readFileSync(
  join(__dirname, '..', '..', '..', '..', 'crates', 'wavelyne-dsp', 'src', 'devices', 'motion.rs'),
  'utf8',
);

/** A Rust array constant's numbers, in order (`1.0 / 3.0` read as the division). */
function arrayOf(name: string): number[] {
  const start = MOTION.indexOf(`const ${name}`);
  const open = MOTION.indexOf('= [', start);
  const close = MOTION.indexOf('];', open);
  return MOTION.slice(open + 3, close)
    .split(',')
    .map((text) => text.trim())
    .filter((text) => text !== '')
    .map((text) => {
      const [top = Number.NaN, bottom] = text.split('/').map((part) => Number(part.trim()));
      return bottom === undefined ? top : top / bottom;
    });
}

/** A Rust `usize` constant. */
function sizeOf(name: string): number {
  const found = new RegExp(`const ${name}: usize = (\\d+);`).exec(MOTION);
  return Number(found?.[1]);
}

describe('⛔ the limits and defaults are the engine’s', () => {
  it('the most slots, steps and points', () => {
    expect(MAX_SLOTS).toBe(sizeOf('MAX_SLOTS'));
    expect(MAX_STEPS).toBe(sizeOf('MAX_STEPS'));
    expect(MAX_POINTS).toBe(sizeOf('MAX_POINTS'));
  });

  it('the default stair and the grid, value for value', () => {
    expect(DEFAULT_STEPS).toEqual(arrayOf('DEFAULT_STEPS'));
    const grid = arrayOf('GRID_BEATS');
    expect(grid).toHaveLength(GRID_BEATS.length);
    grid.forEach((beats, at) => expect(GRID_BEATS[at]).toBeCloseTo(beats, 12));
  });
});

describe('⛔ the rhythm pattern', () => {
  it('runs a bar of the grid times the bars, from the meter, at most 128', () => {
    expect(slotCount(1, 1)).toBe(8); // eighths in 4/4
    expect(slotCount(2, 2)).toBe(32); // sixteenths, two bars
    expect(slotCount(4, 1)).toBe(12); // eighth triplets
    expect(slotCount(1, 1, 6, 8)).toBe(6); // eighths in 6/8: three quarter notes
    expect(slotCount(3, 8)).toBe(MAX_SLOTS); // 256 thirty-seconds, held to the most
  });

  it('empty fires every slot; past the drawing, the drawing repeats', () => {
    expect(fires({}, 5)).toBe(true);
    const block = { pattern: [true, false, false] };
    expect([0, 1, 2, 3, 4, 5].map((at) => fires(block, at))).toEqual([
      true,
      false,
      false,
      true,
      false,
      false,
    ]);
  });

  it('a switched slot writes the whole pattern out, the rest as they played', () => {
    expect(withSlot({}, 4, 2).pattern).toEqual([true, true, false, true]);
    expect(withSlot({ pattern: [true, false] }, 4, 0).pattern).toEqual([false, false, true, false]);
  });
});

describe('⛔ the steps', () => {
  it('empty is the default stair; past the drawn ones, the drawing repeats', () => {
    expect(stepAt({}, 3)).toEqual({ value: -0.25, random: false });
    const block = { steps: [{ value: 0.5 }, { value: -0.5, random: true }] };
    expect(stepAt(block, 2)).toEqual({ value: 0.5 });
    expect(stepAt(block, 3)).toEqual({ value: -0.5, random: true });
  });

  it('an edit writes all sixteen, kept to −1 … 1, the others as they played', () => {
    const next = withStep({}, 4, (step) => ({ ...step, value: 3 }));
    expect(next.steps).toHaveLength(MAX_STEPS);
    expect(next.steps?.[4]).toEqual({ value: 1, random: false });
    expect(next.steps?.[0]).toEqual({ value: -1, random: false });
    expect(withStep(next, 2, (step) => ({ ...step, random: true })).steps?.[2]?.random).toBe(true);
  });
});

describe('⛔ the drawn cycle', () => {
  it('empty is a sine', () => {
    for (const turns of [0, 0.125, 0.25, 0.6, 0.9]) {
      expect(drawnAt({}, turns)).toBeCloseTo(Math.sin(2 * Math.PI * turns), 12);
    }
  });

  it('a drawn one joins its points, wrapping from the last to the first', () => {
    const block = {
      drawn: [
        { x: 0, y: -1 },
        { x: 0.5, y: 1 },
      ],
    };
    expect(drawnAt(block, 0.25)).toBeCloseTo(0, 9);
    expect(drawnAt(block, 0.75)).toBeCloseTo(0, 9);
    expect(drawnAt(block, 0.5)).toBeCloseTo(1, 9);
    // ⛔ A step law holds, then jumps at its point.
    const held = {
      drawn: [
        { x: 0, y: -1 },
        { x: 0.5, y: 1, law: 'step' as const },
      ],
    };
    expect(drawnAt(held, 0.49)).toBeCloseTo(-1, 9);
    expect(drawnAt(held, 0.5)).toBeCloseTo(1, 9);
  });

  it('the first edit starts from the sine, as four points', () => {
    expect(pointsOf({})).toEqual(STARTING_POINTS);
    STARTING_POINTS.forEach((point) =>
      expect(point.y).toBeCloseTo(Math.sin(2 * Math.PI * point.x), 9),
    );
  });

  it('a moved point stays between its neighbours and inside the cycle', () => {
    const moved = withPointMoved({}, 1, 0.9, 3);
    const point = moved.drawn?.[1];
    expect(point?.y).toBe(1);
    expect(point?.x ?? 1).toBeLessThan(0.5);
    const xs = (moved.drawn ?? []).map((each) => each.x);
    expect(xs).toEqual([...xs].sort((a, b) => a - b));
  });

  it('a point is added in order, never past the most, never on a taken place', () => {
    const added = withPointAdded({}, 0.6, 0.2);
    expect(added?.drawn?.map((point) => point.x)).toEqual([0, 0.25, 0.5, 0.6, 0.75]);
    expect(withPointAdded({}, 0.5, 0)).toBeNull();
    const full = {
      drawn: Array.from({ length: MAX_POINTS }, (_, at) => ({ x: at / MAX_POINTS, y: 0 })),
    };
    expect(withPointAdded(full, 0.99, 0)).toBeNull();
  });

  it('the last point stays; a law bends its arriving segment; the keyboard adds in the widest gap', () => {
    expect(withPointRemoved({ drawn: [{ x: 0, y: 0 }] }, 0)).toBeNull();
    expect(withPointRemoved({}, 0)?.drawn).toHaveLength(3);
    expect(withPointLaw({}, 2, 'exponential').drawn?.[2]?.law).toBe('exponential');
    const gap = widestGap({
      drawn: [
        { x: 0, y: 0 },
        { x: 0.2, y: 0 },
      ],
    });
    expect(gap.x).toBeCloseTo(0.6, 9);
  });
});

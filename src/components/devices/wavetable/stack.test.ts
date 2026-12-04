/**
 * ⛔⛔ **THE WAVETABLE DRAWN OUR WAY, AS GEOMETRY** — TASK-674: the stack painted back to front,
 * stepping back up to the left; the frame a position reads, between its two; nothing drawn from
 * a table that has not arrived.
 */
import { describe, expect, it } from 'vitest';

import type { TableView } from '../../../bindings/TableView';
import {
  STACK_HEIGHT,
  frameAt,
  frameLine,
  frameNumber,
  nearestShown,
  rail,
  railAt,
  ridges,
} from './stack';

/** A table of `frames` frames, each `points` long, frame `f` a constant `f / 10`. */
function table(frames: number, points = 4, shown?: readonly number[]): TableView {
  const drawn = shown ?? Array.from({ length: frames }, (_, f) => f);
  return {
    oscillator: 0,
    source: 'factory',
    name: 'Test',
    frames,
    shown: [...drawn],
    points,
    samples: drawn.flatMap((f) => Array.from({ length: points }, () => f / 10)),
  };
}

const EMPTY: TableView = {
  oscillator: 0,
  source: 'none',
  name: '',
  frames: 0,
  shown: [],
  points: 4,
  samples: [],
};

describe('the stack', () => {
  it('is painted back first, each ridge from its own samples', () => {
    const drawn = ridges(table(3));
    expect(drawn.map((ridge) => ridge.frame)).toEqual([2, 1, 0]);
    expect(drawn.every((ridge) => ridge.line.startsWith('M') && ridge.body.endsWith('Z'))).toBe(
      true,
    );
  });

  it('steps back up and to the left: our way, never the reference’s', () => {
    const drawn = ridges(table(4));
    const back = drawn[0]?.foot ?? [0, 0];
    const front = drawn[drawn.length - 1]?.foot ?? [0, 0];
    expect(back[0]).toBeLessThan(front[0]);
    expect(back[1]).toBeLessThan(front[1]);
    expect(front[1]).toBeLessThanOrEqual(STACK_HEIGHT);
  });

  it('draws nothing of a table that has not arrived', () => {
    expect(ridges(EMPTY)).toEqual([]);
    expect(rail(EMPTY)).toBeNull();
    expect(nearestShown(EMPTY, 0.5)).toBe(-1);
    expect(frameAt(EMPTY, 0.5)).toEqual([]);
    expect(frameLine([])).toBe('');
  });

  it('marks a position along its rail, the ends at the ends', () => {
    const view = table(5);
    const line = rail(view);
    expect(railAt(view, 0)).toEqual([line?.[0], line?.[1]]);
    expect(railAt(view, 1)).toEqual([line?.[2], line?.[3]]);
  });

  it('lights the shown frame nearest a position, through a spread of the table', () => {
    const spread = table(256, 4, [0, 64, 128, 191, 255]);
    expect(nearestShown(spread, 0)).toBe(0);
    expect(nearestShown(spread, 0.5)).toBe(2);
    expect(nearestShown(spread, 1)).toBe(4);
  });
});

describe('the frame', () => {
  it('blends the two frames either side of the position, as the engine reads', () => {
    const view = table(3);
    expect(frameAt(view, 0)).toEqual([0, 0, 0, 0]);
    expect(frameAt(view, 0.25).map((v) => Number(v.toFixed(6)))).toEqual([0.05, 0.05, 0.05, 0.05]);
    expect(frameAt(view, 1)).toEqual([0.2, 0.2, 0.2, 0.2]);
  });

  it('says which frame it reads, counted from one', () => {
    expect(frameNumber(table(5), 0)).toBe(1);
    expect(frameNumber(table(5), 1)).toBe(5);
  });
});

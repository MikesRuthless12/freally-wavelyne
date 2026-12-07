/**
 * ⛔ **A DRAWN SHAPE'S POINTS, EDITED** — TASK-674: every edit keeps what the engine asks of a
 * shape (`Shape::new`): two to sixty-four points, the first at the start, none before the one
 * ahead of it, every number in range.
 */
import { describe, expect, it } from 'vitest';

import type { ShapePointView } from '../../../bindings/ShapePointView';
import { MOST_POINTS, added, changed, line, moved, nearest, ordered, removed } from './shapes';

const P = (t: number, y: number): ShapePointView => ({ t, y, curve: 0, step: false });

describe('a drawn shape', () => {
  it('starts as a straight line', () => {
    expect(line(0, 1)).toEqual([P(0, 0), P(1, 1)]);
  });

  it('takes a point where it is pressed, in order, and says where it went', () => {
    const { points, at } = added(line(-1, 1), { t: 0.5, y: 0.25 });
    expect(points.map((p) => p.t)).toEqual([0, 0.5, 1]);
    expect(at).toBe(1);
    expect(points[1]?.y).toBe(0.25);
    // Held to the pad: a press past its edges lands on them.
    expect(added(line(0, 0), { t: 2, y: -5 }).points[2]).toEqual(P(1, -1));
  });

  it('takes no point past sixty-four', () => {
    const full = Array.from({ length: MOST_POINTS }, (_, n) => P(n / MOST_POINTS, 0));
    const { points, at } = added(full, { t: 0.5, y: 0.5 });
    expect(points).toHaveLength(MOST_POINTS);
    expect(at).toBe(-1);
  });

  it('moves a point between its neighbours only, the first never off the start', () => {
    const shape = [P(0, 0), P(0.4, 0), P(0.6, 0), P(1, 0)];
    expect(moved(shape, 1, { t: 0.9, y: 2 })[1]).toEqual(P(0.6, 1));
    expect(moved(shape, 2, { t: 0.1, y: -0.5 })[2]).toEqual(P(0.4, -0.5));
    expect(moved(shape, 0, { t: 0.5, y: 0.5 })[0]).toEqual(P(0, 0.5));
  });

  it('takes a point off, never the first and never below two', () => {
    const shape = [P(0, 0), P(0.5, 1), P(1, 0)];
    expect(removed(shape, 1)).toEqual([P(0, 0), P(1, 0)]);
    expect(removed(shape, 0)).toEqual(shape);
    expect(removed([P(0, 0), P(1, 0)], 1)).toHaveLength(2);
  });

  it('bends or steps a segment, held to range, and keeps its order when a place is typed', () => {
    const shape = [P(0, 0), P(0.5, 1), P(1, 0)];
    expect(changed(shape, 1, { curve: 3 })[1]?.curve).toBe(1);
    expect(changed(shape, 1, { step: true })[1]?.step).toBe(true);
    expect(changed(shape, 1, { t: 0.95 }).map((p) => p.t)).toEqual([0, 0.95, 1]);
    expect(ordered([P(0.3, 0), P(0.1, 1)]).map((p) => p.t)).toEqual([0, 0.3]);
  });

  it('finds the point nearest a press, within reach', () => {
    const shape = [P(0, 0), P(0.5, 1), P(1, 0)];
    expect(nearest(shape, { t: 0.51, y: 0.98 })).toBe(1);
    expect(nearest(shape, { t: 0.25, y: 0.5 })).toBe(-1);
  });
});

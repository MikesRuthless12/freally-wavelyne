/**
 * ⛔ **A MULTI-SEGMENT ENVELOPE'S NODES, EDITED** — TASK-674's node editor: a node added splits
 * the segment it lands in; moved, it stays between its neighbours and nothing after it moves in
 * time; taken out, its time goes to the segment after it; the loop follows every edit and stays
 * inside the segments — so every drawing sent is one the engine's `Mseg::new` takes.
 */
import { describe, expect, it } from 'vitest';

import type { MsegDrawing } from '../../../bindings/MsegDrawing';
import type { MsegNodeView } from '../../../bindings/MsegNodeView';
import {
  MOST_NODES,
  addedNode,
  begins,
  changedNode,
  ends,
  movedNode,
  movedStart,
  removedNode,
  total,
  withLoop,
} from './mseg';

const N = (duration: number, level: number, kind = 0): MsegNodeView => ({
  duration,
  level,
  kind,
  curve: 0,
  setting: 0,
});

/** The engine's default: up, down to half, held (the loop), down to nothing. */
const DEFAULT: MsegDrawing = {
  start: 0,
  nodes: [N(0.02, 1), N(0.3, 0.5), N(0.1, 0.5, 1), N(0.3, 0)],
  loopStart: 2,
  loopEnd: 2,
};

const near = (a: number, b: number) => Math.abs(a - b) < 1e-9;

describe('a multi-segment envelope', () => {
  it('knows when each segment ends and how long it is', () => {
    expect(ends(DEFAULT).map((t) => Number(t.toFixed(2)))).toEqual([0.02, 0.32, 0.42, 0.72]);
    expect(near(total(DEFAULT), 0.72)).toBe(true);
    expect(near(begins(DEFAULT, 2), 0.32)).toBe(true);
  });

  it('splits the segment a new node lands in, nothing after it moving', () => {
    const { drawing, at } = addedNode(DEFAULT, 0.1, -0.5);
    expect(at).toBe(1);
    expect(drawing.nodes).toHaveLength(5);
    expect(near(drawing.nodes[1]?.duration ?? 0, 0.08)).toBe(true);
    expect(drawing.nodes[1]?.level).toBe(-0.5);
    expect(near(drawing.nodes[2]?.duration ?? 0, 0.22)).toBe(true);
    expect(near(total(drawing), total(DEFAULT))).toBe(true);
    // ⛔ The loop was after it: it moves along with its segment.
    expect([drawing.loopStart, drawing.loopEnd]).toEqual([3, 3]);
  });

  it('adds a last segment past the end, and grows the loop when a split lands inside it', () => {
    const past = addedNode(DEFAULT, 1, 0.25).drawing;
    expect(past.nodes).toHaveLength(5);
    expect(near(past.nodes[4]?.duration ?? 0, 0.28)).toBe(true);
    const inside = addedNode(DEFAULT, 0.35, 0.8).drawing;
    expect([inside.loopStart, inside.loopEnd]).toEqual([2, 3]);
  });

  it('takes no node past 128', () => {
    const full: MsegDrawing = {
      ...DEFAULT,
      nodes: Array.from({ length: MOST_NODES }, () => N(0.01, 0)),
    };
    expect(addedNode(full, 0.5, 0).at).toBe(-1);
  });

  it('moves a node between its neighbours, the next segment giving the difference', () => {
    const moved = movedNode(DEFAULT, 1, 0.12, 2);
    expect(near(moved.nodes[1]?.duration ?? 0, 0.1)).toBe(true);
    expect(moved.nodes[1]?.level).toBe(1);
    expect(near(moved.nodes[2]?.duration ?? 0, 0.3)).toBe(true);
    expect(near(total(moved), total(DEFAULT))).toBe(true);
    // Held between the end of the node before and the end of the one after.
    const far = movedNode(DEFAULT, 1, 5, 0);
    expect(near(ends(far)[1] ?? 0, 0.42)).toBe(true);
    expect(near(far.nodes[2]?.duration ?? 1, 0)).toBe(true);
    // The last node stretches the envelope.
    expect(near(total(movedNode(DEFAULT, 3, 1.5, 0)), 1.5)).toBe(true);
    expect(movedStart(DEFAULT, -3).start).toBe(-1);
  });

  it('takes a node out, its time to the next segment, the loop following', () => {
    const fewer = removedNode(DEFAULT, 1);
    expect(fewer.nodes).toHaveLength(3);
    expect(near(fewer.nodes[1]?.duration ?? 0, 0.4)).toBe(true);
    expect(near(total(fewer), total(DEFAULT))).toBe(true);
    expect([fewer.loopStart, fewer.loopEnd]).toEqual([1, 1]);
    // The last node standing stays.
    const one: MsegDrawing = { start: 0, nodes: [N(1, 1)], loopStart: 0, loopEnd: 0 };
    expect(removedNode(one, 0)).toBe(one);
    // The loop's own segment taken out: the loop stays inside the envelope.
    const loopless = removedNode(DEFAULT, 3);
    expect(loopless.loopEnd).toBeLessThan(loopless.nodes.length);
  });

  it('sets a node’s kind, curve and setting in range, and the loop inside the segments', () => {
    const changed = changedNode(DEFAULT, 0, { kind: 99, curve: -4, setting: 0.5 });
    expect(changed.nodes[0]).toEqual({
      duration: 0.02,
      level: 1,
      kind: 9,
      curve: -1,
      setting: 0.5,
    });
    expect(withLoop(DEFAULT, 3, 1)).toMatchObject({ loopStart: 3, loopEnd: 3 });
    expect(withLoop(DEFAULT, -2, 9)).toMatchObject({ loopStart: 0, loopEnd: 3 });
  });
});

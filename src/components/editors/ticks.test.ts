/**
 * ⛔ **The tick arithmetic the editor lanes share** — see `ticks.ts`.
 *
 * ⚠ `tracedTick` is asserted beside the automation tools that use it, and
 * `spanBetween` beside the audio editor and the take lanes. What is asserted here
 * is the merge, because its short cut is the part that could quietly disagree
 * with the four loops it replaced.
 */

import { describe, expect, it } from 'vitest';

import { mergeByTick } from './ticks';

const at = (tick: number, value: number) => ({ tick, value });

describe('laying a sweep over the committed points', () => {
  it('replaces a committed point at the same tick, and keeps tick order', () => {
    const merged = mergeByTick(
      [at(0, 1), at(480, 2), at(960, 3)],
      new Map([
        [720, at(720, 9)],
        [480, at(480, 8)],
      ]),
    );
    expect(merged).toEqual([at(0, 1), at(480, 8), at(720, 9), at(960, 3)]);
  });

  it('⛔ CRA10 — drops the committed points BETWEEN the sweep’s own, not only at them', () => {
    // ▶ A sweep sampled every 30 ticks over a curve with a point every 60 kept
    // the old points in between and drew a zigzag of old and new. The span the
    // sweep covered is replaced whole — `applyTool`'s rule for the automation
    // lane, now the rule for every lane.
    const merged = mergeByTick(
      [at(0, 1), at(60, 1), at(120, 1), at(180, 1), at(240, 1)],
      new Map([
        [30, at(30, 0)],
        [90, at(90, 0)],
        [150, at(150, 0)],
      ]),
    );
    expect(merged).toEqual([at(0, 1), at(30, 0), at(90, 0), at(150, 0), at(180, 1), at(240, 1)]);
  });

  it('⚠ a single pending point replaces exactly its own tick and nothing else', () => {
    const merged = mergeByTick([at(0, 1), at(60, 1), at(120, 1)], new Map([[60, at(60, 0)]]));
    expect(merged).toEqual([at(0, 1), at(60, 0), at(120, 1)]);
  });

  it('⚡ hands back the committed list itself when nothing is being drawn', () => {
    // ⚠ The case on every frame nobody is drawing — no Map, no sort, no copy.
    const committed = [at(0, 1), at(480, 2)];
    expect(mergeByTick(committed, new Map())).toBe(committed);
  });

  it('⛔ still keeps ONE point per tick when nothing is being drawn', () => {
    // ▶ The model allows two points at one tick — a silence from tick 0 writes
    // both of its edges there — and the lanes have always drawn only the later
    // one. The short cut must not start drawing both.
    const merged = mergeByTick([at(0, 1), at(0, 0), at(480, 1)], new Map());
    expect(merged).toEqual([at(0, 0), at(480, 1)]);
  });

  it('⛔ still puts the points in order when nothing is being drawn', () => {
    const merged = mergeByTick([at(960, 3), at(0, 1)], new Map());
    expect(merged).toEqual([at(0, 1), at(960, 3)]);
  });
});

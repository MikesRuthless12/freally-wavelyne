/**
 * ⛔ **The Cut's geometry, on the page** — TASK-061, FR-020, § F-09.
 *
 * ⚠ The front end is the only thing that knows the arrangement's zoom, scroll
 * and row layout, so it works out the intersections — and every one of these is
 * a place a stroke cuts somewhere other than where it looks.
 */

import { describe, expect, it } from 'vitest';

import type { ArrangementClip } from '../../../bindings/ArrangementClip';
import {
  CURVE,
  MAX_ANGLE,
  MAX_CROSSFADE_MS,
  angleOf,
  crossfadeMs,
  crossingX,
  planCut,
  type Row,
} from './stroke';

const BAR = 3840;

function clip(id: string, trackId: string, muted = false): ArrangementClip {
  return {
    id,
    trackId,
    startTick: 0,
    lengthTicks: BAR * 4,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'audio',
    sourceId: `source-${id}`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

/** Four rows, sixty pixels tall, stacked from the top. */
const ROWS: Row[] = ['t0', 't1', 't2', 't3'].map((trackId, at) => ({
  trackId,
  top: at * 60,
  height: 60,
}));

/** One pixel is one tick, so a crossing's x IS its tick. */
const xToTick = (x: number): number => x;

describe('the angle', () => {
  it('⚠ is measured from VERTICAL', () => {
    // ⚠ Measuring from horizontal would make every hard cut the longest fade
    // there is.
    expect(angleOf(0, 100)).toBeCloseTo(0, 6);
    expect(angleOf(100, 100)).toBeCloseTo(45, 6);
    expect(angleOf(100, 0)).toBeCloseTo(90, 6);
  });

  it('is the same drawn upwards or downwards', () => {
    expect(angleOf(100, -100)).toBeCloseTo(angleOf(100, 100), 6);
  });
});

describe('the angle-to-fade curve', () => {
  it('⛔ makes a vertical stroke a hard cut', () => {
    expect(crossfadeMs(0)).toBe(0);
  });

  it('⛔ is not linear', () => {
    // ⛔ § F-09: *"a linear mapping makes every slightly-tilted stroke produce
    // an unwanted 200 ms fade."*
    expect(crossfadeMs(MAX_ANGLE / 10)).toBeLessThan(100);
    expect(crossfadeMs(MAX_ANGLE / 10)).toBeGreaterThan(0);
  });

  it('is clamped at both ends', () => {
    expect(crossfadeMs(MAX_ANGLE)).toBe(MAX_CROSSFADE_MS);
    expect(crossfadeMs(MAX_ANGLE * 5)).toBe(MAX_CROSSFADE_MS);
    expect(crossfadeMs(Number.NaN)).toBe(0);
  });

  it("⛔ uses the SAME exponent as Rust's", () => {
    // ⛔ Two curves that drifted would mean the readout promised one fade and
    // the release delivered another — § 5, in the one place the two sides
    // genuinely compute the same thing.
    expect(CURVE).toBe(1.5);
    expect(MAX_ANGLE).toBe(80);
    expect(MAX_CROSSFADE_MS).toBe(2_000);
  });
});

describe('where a stroke crosses', () => {
  it('finds the middle of a row it passes through', () => {
    const at = crossingX({ x0: 0, y0: 0, x1: 100, y1: 240 }, ROWS[1] as Row);
    // ⚠ Row 1's middle is y = 90 of 240, so x is 90/240 of 100.
    expect(at).toBeCloseTo(37.5, 4);
  });

  it('⛔ does not cut a row it only touched', () => {
    // ⛔ § F-09: *"require a genuine crossing."*
    const onEdge = crossingX({ x0: 0, y0: 90, x1: 100, y1: 240 }, ROWS[1] as Row);
    expect(onEdge).toBeUndefined();
  });

  it('⚠ a horizontal stroke crosses nothing', () => {
    expect(crossingX({ x0: 0, y0: 90, x1: 400, y1: 90 }, ROWS[1] as Row)).toBeUndefined();
  });

  it('⛔ a horizontal stroke over a COLLAPSED row crosses nothing either', () => {
    // ⛔ A row of zero height has zero slack, so the tolerance above cannot
    // catch this one — and 0/0 is a `NaN` tick, which cuts every clip it is
    // compared against because every comparison against `NaN` is false.
    // ⚠ An earlier version of this test used an ordinary row and went GREEN
    // with the guard removed: the tolerance was doing the work.
    const collapsed: Row = { trackId: 't9', top: 90, height: 0 };
    expect(crossingX({ x0: 0, y0: 90, x1: 400, y1: 90 }, collapsed)).toBeUndefined();
  });
});

describe('planning a cut', () => {
  const clips = ROWS.map((row, at) => clip(`c${at}`, row.trackId));

  it('⛔ cuts every clip the stroke crossed', () => {
    const plan = planCut({ x0: 100, y0: -10, x1: 100, y1: 250 }, ROWS, clips, xToTick, false);
    expect(plan.cuts).toHaveLength(4);
    expect(plan.cuts.every((cut) => cut.tick === 100)).toBe(true);
  });

  it('cuts only the rows it actually crossed', () => {
    // ⚠ A stroke down the top half crosses two rows, not four.
    const plan = planCut({ x0: 100, y0: -10, x1: 100, y1: 130 }, ROWS, clips, xToTick, false);
    expect(plan.cuts.map((cut) => cut.clip)).toEqual(['c0', 'c1']);
  });

  it('⛔ a diagonal cuts each row at its OWN tick', () => {
    // ⛔ That is what makes it a slash rather than four splits at one point.
    const plan = planCut({ x0: 20, y0: -10, x1: 250, y1: 250 }, ROWS, clips, xToTick, false);
    // ⚠ **The count first.** An earlier version of this test asserted only
    // that the ticks were distinct, and went GREEN when every row was cut at
    // the stroke's start — because that tick was 0, every cut fell on a clip's
    // own edge, and an EMPTY list has distinct members vacuously.
    expect(plan.cuts).toHaveLength(4);
    const ticks = plan.cuts.map((cut) => cut.tick);
    expect(new Set(ticks).size).toBe(ticks.length);
    for (const pair of ticks.slice(1).map((tick, at) => [ticks[at] as number, tick])) {
      expect(pair[1]).toBeGreaterThan(pair[0] as number);
    }
  });

  it('⛔ Shift is a pure split with no fade', () => {
    // ⛔ § F-09: *"Shift constrains to vertical (a pure split, zero fade)."*
    const plan = planCut({ x0: 100, y0: -10, x1: 400, y1: 250 }, ROWS, clips, xToTick, true);
    expect(plan.crossfadeMs).toBe(0);
    expect(plan.cuts.every((cut) => cut.tick === 100)).toBe(true);
  });

  it('⚠ an angled stroke asks for a fade', () => {
    const plan = planCut({ x0: 0, y0: -10, x1: 250, y1: 250 }, ROWS, clips, xToTick, false);
    expect(plan.crossfadeMs).toBeGreaterThan(0);
    expect(plan.cuts.every((cut) => cut.crossfadeMs === plan.crossfadeMs)).toBe(true);
  });

  it('⛔ skips a muted clip and COUNTS it', () => {
    // ⛔ § F-09: *"Locked or muted clips are skipped, and the count of skipped
    // clips is reported."* A producer whose stroke crossed six clips and cut
    // five deserves to know why.
    const some = [clip('c0', 't0'), clip('c1', 't1', true), clip('c2', 't2')];
    const plan = planCut({ x0: 100, y0: -10, x1: 100, y1: 250 }, ROWS, some, xToTick, false);
    expect(plan.cuts.map((cut) => cut.clip)).toEqual(['c0', 'c2']);
    expect(plan.skipped).toBe(1);
  });

  it('⚠ never cuts a clip at its own edge', () => {
    // ⚠ A split at a boundary is not a split.
    const plan = planCut({ x0: 0, y0: -10, x1: 0, y1: 250 }, ROWS, clips, xToTick, false);
    expect(plan.cuts).toHaveLength(0);
  });

  it('⚠ crosses nothing when the stroke lies along one row', () => {
    const plan = planCut({ x0: 0, y0: 90, x1: 400, y1: 90 }, ROWS, clips, xToTick, false);
    expect(plan.cuts).toHaveLength(0);
  });
});

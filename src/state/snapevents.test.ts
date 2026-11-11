/**
 * ⛔⛔ **FL STUDIO'S FINER SNAPS AND ITS SNAP TO EVENTS** — TASK-437S. `1/32` and the sixth of a
 * step (FL's *1/6 step*, a sixteenth in six) join the one table (`lib/bars.ts`'s `SNAP_MODES`,
 * the roll's too); *Events* snaps to the other clips' edges — within a magnet of the pointer,
 * the grid elsewhere — so a part lands flush against its neighbour. Coverage id:
 * `@arrange.snap-events`.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import { FOUR_FOUR, SNAP_MODES, snapTicks } from '../lib/bars';
import { emptyView } from '../test/arrangement';

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { landOnEvents, snapTick, useArrangement } = await import('./arrangement');

const PPQ = 960;
const BAR = PPQ * 4;

function clip(id: string, startTick: number, lengthTicks = BAR): ArrangementClip {
  return {
    id,
    trackId: 't1',
    startTick,
    lengthTicks,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: id,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

describe('⛔ the finer snaps, in the one table', () => {
  it('⛔ lists 1/32, the sixth of a step and events', () => {
    expect(SNAP_MODES).toEqual(expect.arrayContaining(['thirtysecond', 'sixthStep', 'events']));
  });

  it('⛔ 1/32 is an eighth of a beat, the sixth of a step a twenty-fourth', () => {
    expect(snapTicks('thirtysecond', FOUR_FOUR, PPQ, 0.05)).toBe(PPQ / 8);
    expect(snapTicks('sixthStep', FOUR_FOUR, PPQ, 0.05)).toBe(PPQ / 24);
  });

  it('⚠ events counts as the adaptive grid wherever a regular step is needed', () => {
    expect(snapTicks('events', FOUR_FOUR, PPQ, 0.05)).toBe(
      snapTicks('adaptive', FOUR_FOUR, PPQ, 0.05),
    );
  });
});

describe('⛔ snap to events', () => {
  beforeEach(() => {
    // ⚠ 0.05 px a tick: the 16-pixel magnet is 320 ticks either side of an edge.
    useArrangement.setState({
      view: emptyView({ ppq: PPQ }),
      clips: [clip('a', 0), clip('b', BAR * 3)],
      snap: 'events',
      pixelsPerTick: 0.05,
    });
  });

  it('⛔ a tick near another clip’s edge lands on it', () => {
    expect(snapTick(BAR + 100)).toBe(BAR);
    expect(snapTick(BAR * 3 - 250)).toBe(BAR * 3);
  });

  it('⚠ far from every edge it is the grid', () => {
    expect(snapTick(BAR * 2 + 10)).toBe(BAR * 2);
  });

  it('⛔ a dragged clip’s end lands flush against the next one’s start', () => {
    // ⚠ Its start is 200 ticks from nothing; its end is 200 before `b`.
    expect(landOnEvents(BAR * 2 - 200, BAR, new Set(['moving']))).toBe(BAR * 2);
  });

  it('⚠ the moving clip is never its own magnet', () => {
    expect(landOnEvents(BAR + 150, BAR, new Set(['a']))).toBeUndefined();
  });
});

/**
 * ⛔ **Take lanes and the swipe** — TASK-059, FR-021.
 *
 * ⚠ Trap 8: the model is tested and the planner is tested, and neither proves a
 * producer can choose a take. These are about the gesture.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { ArrangementClip } from '../../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../../bindings/ArrangementTrack';
import { spanBetween } from '../ticks';
import { CompLanes } from './CompLanes';
import { chosenAt, clipsOn, lanesOf } from './layout';
import { resetArrangementForTest, useArrangement } from '../../../state/arrangement';
import { useMixer } from '../../../state/mixer';

const sent: unknown[] = [];

vi.mock('../../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'arrangement_edit') sent.push(args.edit);
    // ⚠ Answered with nothing, so the store does not re-read the view and
    // replace the one this test set up. What is asserted is what was SENT.
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

const TRACK = 'track-1';

function clip(id: string, startTick: number, takeLane: number): ArrangementClip {
  return {
    id,
    trackId: TRACK,
    startTick,
    lengthTicks: 960,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'audio',
    sourceId: `source-${id}`,
    transposeSemis: 0,
    placements: 1,
    takeLane,
  };
}

function track(over: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: TRACK,
    kind: 'audio',
    name: 'Vocal',
    color: 0,
    height: 64,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
    ...over,
  };
}

/** One track selected, with the given clips and comp. */
function open(clips: ArrangementClip[], over: Partial<ArrangementTrack> = {}): void {
  useArrangement.setState({
    view: {
      tracks: [track(over)],
      lengthTicks: 3840 * 8,
      contentEndTicks: 3840 * 8,
      maxLengthTicks: 3840 * 64,
      maxLengthMinutes: 120,
      lengthSeconds: 0,
      ppq: 960,
      tempoMap: [],
      timeSigMap: [],
      loopSpan: { start: 0, end: 3840, enabled: false },
      markers: [],
      settings: {
        snap: 'off',
        metronome: false,
        scaleLock: false,
        scale: { root: 0, kind: 'chromatic' },
        seed: 0,
        mixerView: 'full',
        masterEffectsOff: false,
      },
    },
    clips,
    scrollTicks: 0,
    pixelsPerTick: 0.1,
  });
  useMixer.setState({ selected: TRACK });
}

/** A lane that reports a real size — jsdom lays nothing out. */
function sized(element: HTMLElement): HTMLElement {
  element.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: 1_000,
      height: 44,
      right: 1_000,
      bottom: 44,
      x: 0,
      y: 0,
    }) as DOMRect;
  return element;
}

describe("the lanes' arithmetic", () => {
  it('⛔ derives the lane count from the clips, never fewer than one', () => {
    // ⛔ Counting on the backend meant walking every clip on the track, and
    // `two_hundred_tracks` measured that at 119 ms against a 16 ms frame.
    expect(lanesOf([], TRACK)).toBe(1);
    expect(lanesOf([clip('a', 0, 0)], TRACK)).toBe(1);
    expect(lanesOf([clip('a', 0, 0), clip('b', 0, 2)], TRACK)).toBe(3);
  });

  it('counts only the track it was asked about', () => {
    const other = { ...clip('x', 0, 5), trackId: 'track-2' };
    expect(lanesOf([clip('a', 0, 0), other], TRACK)).toBe(1);
  });

  it('puts each clip on its own lane', () => {
    const clips = [clip('a', 0, 0), clip('b', 0, 1)];
    expect(clipsOn(clips, TRACK, 1).map((each) => each.id)).toEqual(['b']);
  });

  it('⛔ reads the comp the same way the planner does', () => {
    // ⛔ `None` outside every region: a span nobody has comped plays what is
    // there in the ordinary way, which is not the same as choosing lane 0.
    const comp = [{ fromTick: 960, toTick: 1920, lane: 2 }];
    expect(chosenAt(comp, 0)).toBeUndefined();
    expect(chosenAt(comp, 960)).toBe(2);
    expect(chosenAt(comp, 1920)).toBeUndefined();
  });

  it('⛔ a click is not a swipe', () => {
    expect(spanBetween(960, 960)).toBeUndefined();
    expect(spanBetween(1920, 960)).toEqual({ fromTick: 960, toTick: 1920 });
  });
});

describe('the take lanes', () => {
  beforeEach(() => {
    sent.length = 0;
    resetArrangementForTest();
    useMixer.setState({ selected: null });
  });

  it('says so when no track is selected', () => {
    render(<CompLanes />);
    expect(screen.getByTestId('comp-empty')).toBeInTheDocument();
  });

  it('draws a row per take lane', () => {
    open([clip('a', 0, 0), clip('b', 0, 1)]);
    render(<CompLanes />);
    expect(screen.getByTestId('comp-lane-0')).toBeInTheDocument();
    expect(screen.getByTestId('comp-lane-1')).toBeInTheDocument();
    expect(screen.queryByTestId('comp-lane-2')).toBeNull();
  });

  it('⛔ a swipe chooses that lane for the bars it covered', () => {
    // ⛔ Trap 8. The comp, the swipe and the planner are all built; this is the
    // only assertion that a producer can choose a take.
    open([clip('a', 0, 0), clip('b', 0, 1)]);
    render(<CompLanes />);
    const lane = sized(screen.getByTestId('comp-lane-1'));
    fireEvent.pointerDown(lane, { button: 0, clientX: 0 });
    fireEvent.pointerMove(lane, { clientX: 200 });
    fireEvent.pointerUp(lane, { clientX: 200 });

    expect(sent).toEqual([{ do: 'compSwipe', track: TRACK, fromTick: 0, toTick: 2000, lane: 1 }]);
  });

  it('⛔ a click chooses nothing', () => {
    // ⛔ A press that did not travel wrote no region — a zero-length one is a
    // row in the comp that can never be heard.
    open([clip('a', 0, 0)]);
    render(<CompLanes />);
    const lane = sized(screen.getByTestId('comp-lane-0'));
    fireEvent.pointerDown(lane, { button: 0, clientX: 300 });
    fireEvent.pointerUp(lane, { clientX: 300 });
    expect(sent).toEqual([]);
  });

  it('⚠ a cancelled swipe chooses nothing', () => {
    open([clip('a', 0, 0)]);
    render(<CompLanes />);
    const lane = sized(screen.getByTestId('comp-lane-0'));
    fireEvent.pointerDown(lane, { button: 0, clientX: 0 });
    fireEvent.pointerMove(lane, { clientX: 400 });
    fireEvent.pointerCancel(lane);
    expect(sent).toEqual([]);
  });

  it('⛔ marks the take that is HEARD, from the same comp the planner reads', () => {
    // ⛔ § 5: a picture that decided for itself would be a picture of a mix
    // nobody is hearing.
    open([clip('a', 0, 0), clip('b', 0, 1)], {
      comp: [{ fromTick: 0, toTick: 3840, lane: 1 }],
    });
    render(<CompLanes />);
    expect(screen.getByTestId('comp-clip-b').getAttribute('data-chosen')).toBe('true');
    expect(screen.getByTestId('comp-clip-a').getAttribute('data-chosen')).toBe('false');
  });

  it('marks nothing as heard where nothing has been chosen', () => {
    open([clip('a', 0, 0), clip('b', 0, 1)]);
    render(<CompLanes />);
    expect(screen.getByTestId('comp-clip-a').getAttribute('data-chosen')).toBe('false');
    expect(screen.getByTestId('comp-clip-b').getAttribute('data-chosen')).toBe('false');
  });
});

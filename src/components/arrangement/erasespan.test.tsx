/**
 * ⛔⛔ **AN ERASE DRAG PUTS CLIPS BACK AS IT RETURNS** — TASK-903 (the owner, 2026-11-16:
 * *"ensure that when you click and drag to erase and then go back to the original spot, that
 * it readds the one's that were erased for clips in the arrangement view like it does for the
 * patterns in MIDI Master, the same exact way, so that way when you drag to erase and you keep
 * dragging and go back without letting up that it redraws the one's you deleted all the way
 * back to the original spot if you go back to it"*).
 *
 * ▶ What it was: a trail that only grew. Every clip the pointer touched joined the sweep and
 * nothing left it, so going back over your own path took nothing back, and a clip the pointer
 * jumped over between two moves was not taken at all.
 *
 * ⛔ **MIDI Master's way, exactly** (`Freally MIDI Master/src/components/DrumGrid/DrumGrid.tsx`,
 * the right-drag wipe): **a span from where the press began to where the pointer is now**,
 * worked out again at every move — the rectangle between the two corners, across lanes — so
 * dragging back shrinks it and what it let go is drawn again. Nothing is written until the
 * button comes up: one edit, one undo. Back where it began, nothing is erased and no edit is
 * sent — the clip it began on included. And having left is remembered: coming back is not
 * the same as never having moved (a press that never left its clip still erases it).
 *
 * MIDI Master's own tests of the gesture, by name, and the case here that is its twin:
 * - `e2e/lane-mute.spec.ts` › *right-dragging across cells clears them all, in one undo step*
 *   → *out: every clip between the press and the pointer, one edit*;
 * - `e2e/lane-mute.spec.ts` › *a right-click that does not travel still opens the palette*
 *   → *a press that never leaves its clip is still the click's*;
 * - `e2e/app/drums.spec.ts` › *…and a right-drag wipes what it crosses*
 *   → *the right button sweeps the same way*.
 * The coming-back cases have no test of their own there (they are its code's, and Mike's
 * words beside it); each is one here.
 *
 * Coverage id: `@arrange.erase-drag-restores`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

import type { Frame } from './draw';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const painted = vi.hoisted(() => [] as Frame[]);

vi.mock('./draw', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  prepareCanvas: vi.fn(() => ({ ctx: {}, width: 800, height: 400 })),
  readPalette: vi.fn(() => ({})),
  paint: vi.fn((_ctx: unknown, frame: Frame) => {
    painted.push(frame);
  }),
}));

const { resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { resetPickerForTest } = await import('../../state/picker');
const { Timeline } = await import('./Timeline');

/** ⚠ One bar is 192 px at this zoom. */
const PIXELS_PER_TICK = 0.05;
const BAR_PX = FIXTURE_BAR * PIXELS_PER_TICK;
/** Three lanes of 100 px. */
const TOP_Y = 50;
const MIDDLE_Y = 150;
const BOTTOM_Y = 250;

function track(id: string): ArrangementTrack {
  return {
    id,
    kind: 'midi',
    name: id,
    color: 0,
    height: 100,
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
  };
}

/** A one-bar clip starting at bar `bar` (from zero) on `lane`. */
function clip(id: string, bar: number, lane = 'top'): ArrangementClip {
  return {
    id,
    trackId: lane,
    startTick: FIXTURE_BAR * bar,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: true,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

/** Bars 0, 1, 2 and 3 on the top lane: a, b, c, d — the middle of bar `n` is `mid(n)`. */
const ROW = [clip('a', 0), clip('b', 1), clip('c', 2), clip('d', 3)];
const mid = (bar: number): number => BAR_PX * (bar + 0.5);

let frames: FrameRequestCallback[] = [];

function surface(
  clips: ArrangementClip[],
  tool: 'erase' | 'paint' | 'mute' = 'erase',
): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('top'), track('middle'), track('bottom')] }),
      clips,
      pixelsPerTick: PIXELS_PER_TICK,
      snap: 'bar',
      tool,
    });
  });
  act(() => {
    render(<Timeline />);
  });
  const canvas = screen.getByTestId('arrangement-canvas');
  canvas.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 800, height: 400, right: 800, bottom: 400, x: 0, y: 0 }) as DOMRect;
  canvas.setPointerCapture = vi.fn();
  return canvas;
}

/** Every `arrangement_edit` sent, in order. */
function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

/** The clips the newest frame still draws: what the producer sees while the hand is down. */
function shown(): string[] {
  painted.length = 0;
  const next = frames.at(-1);
  frames = [];
  next?.(0);
  const last = painted.at(-1);
  if (last === undefined) throw new Error('no frame was painted');
  return last.clips.map((each) => each.id);
}

const down = (canvas: HTMLElement, x: number, y = TOP_Y, button = 0): void => {
  fireEvent.pointerDown(canvas, { button, clientX: x, clientY: y });
};
const move = (canvas: HTMLElement, x: number, y = TOP_Y): void => {
  fireEvent.pointerMove(canvas, { clientX: x, clientY: y });
};
const up = (canvas: HTMLElement, x: number, y = TOP_Y, button = 0): void => {
  fireEvent.pointerUp(canvas, { button, clientX: x, clientY: y });
};

beforeEach(() => {
  resetArrangementForTest();
  resetPickerForTest();
  setCanvasWidth(800);
  callBackend.mockClear();
  callBackendResult.mockClear();
  painted.length = 0;
  frames = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((callback) => {
    frames.push(callback);
    return frames.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  resetArrangementForTest();
  resetPickerForTest();
});

describe('⛔ out: the span from the press to the pointer', () => {
  it('⛔ every clip between the press and the pointer goes, in ONE edit', () => {
    const canvas = surface(ROW);
    down(canvas, mid(0));
    move(canvas, mid(2));
    // ⚠ Gone from the picture before the button comes up; nothing written yet.
    expect(shown()).toEqual(['d']);
    expect(edits()).toEqual([]);
    up(canvas, mid(2));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b', 'c'] }]);
  });

  it('⛔ a clip the pointer jumped over is taken too: the span, not the trail', () => {
    // ▶ One move from bar 1 straight to bar 4: the pointer never touched b or c.
    const canvas = surface(ROW);
    down(canvas, mid(0));
    move(canvas, mid(3));
    expect(shown()).toEqual([]);
    up(canvas, mid(3));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b', 'c', 'd'] }]);
  });

  it('⛔ across lanes it is the rectangle between the two corners', () => {
    const canvas = surface([
      clip('a', 0),
      clip('b', 1),
      clip('m', 1, 'middle'),
      clip('far', 3, 'middle'),
      clip('low', 0, 'bottom'),
    ]);
    down(canvas, mid(0), TOP_Y);
    move(canvas, mid(1), MIDDLE_Y);
    // ⚠ Bars 1 and 2 of the top two lanes: not bar 4, not the lane below.
    expect(shown()).toEqual(['far', 'low']);
    up(canvas, mid(1), MIDDLE_Y);
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b', 'm'] }]);
  });

  it('⛔ a press on empty ground sweeps the same way', () => {
    const canvas = surface([clip('b', 1), clip('c', 2)]);
    down(canvas, mid(0));
    move(canvas, mid(2));
    up(canvas, mid(2));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['b', 'c'] }]);
  });

  it('⛔ the right button sweeps the same way, with the paint tool', () => {
    const canvas = surface(ROW, 'paint');
    down(canvas, mid(0), TOP_Y, 2);
    move(canvas, mid(2));
    move(canvas, mid(1));
    expect(shown()).toEqual(['c', 'd']);
    up(canvas, mid(1), TOP_Y, 2);
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
  });
});

describe('⛔ back: what the span lets go is drawn again', () => {
  it('⛔ back part of the way: the clips past the pointer come back, the rest still go', () => {
    const canvas = surface(ROW);
    down(canvas, mid(0));
    move(canvas, mid(3));
    expect(shown()).toEqual([]);
    move(canvas, mid(2));
    expect(shown()).toEqual(['d']);
    move(canvas, mid(1));
    expect(shown()).toEqual(['c', 'd']);
    up(canvas, mid(1));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
  });

  it('⛔ back all the way: every clip is drawn again, the one it began on included', () => {
    const canvas = surface(ROW);
    down(canvas, mid(0));
    move(canvas, mid(3));
    move(canvas, mid(0));
    expect(shown()).toEqual(['a', 'b', 'c', 'd']);
  });

  it('⛔ and letting go there changes nothing: no edit, so nothing to undo', () => {
    const canvas = surface(ROW);
    act(() => {
      useArrangement.setState({ selection: ['a', 'c'] });
    });
    down(canvas, mid(0));
    move(canvas, mid(3));
    move(canvas, mid(0));
    up(canvas, mid(0));
    expect(edits()).toEqual([]);
    // ⚠ And what was selected is still selected: nothing went.
    expect(useArrangement.getState().selection).toEqual(['a', 'c']);
  });

  it('⛔ out again after coming back: the span is where the pointer is now', () => {
    const canvas = surface(ROW);
    down(canvas, mid(0));
    move(canvas, mid(3));
    move(canvas, mid(0));
    move(canvas, mid(1));
    expect(shown()).toEqual(['c', 'd']);
    up(canvas, mid(1));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
  });

  it('⛔ back across a lane too: the lane it left is drawn again', () => {
    const canvas = surface([clip('a', 0), clip('m', 0, 'middle'), clip('low', 0, 'bottom')]);
    down(canvas, mid(0), TOP_Y);
    move(canvas, mid(0), BOTTOM_Y);
    expect(shown()).toEqual([]);
    move(canvas, mid(0), MIDDLE_Y);
    expect(shown()).toEqual(['low']);
    up(canvas, mid(0), MIDDLE_Y);
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'm'] }]);
  });

  it('⛔ a press on empty ground, out and back: nothing goes', () => {
    const canvas = surface([clip('b', 1), clip('c', 2)]);
    down(canvas, mid(0));
    move(canvas, mid(2));
    move(canvas, mid(0));
    expect(shown()).toEqual(['b', 'c']);
    up(canvas, mid(0));
    expect(edits()).toEqual([]);
  });
});

describe('⛔ a press that never left is still the click it was', () => {
  it('⛔ press and release on a clip erases that clip', () => {
    const canvas = surface(ROW);
    down(canvas, mid(1));
    up(canvas, mid(1));
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['b'] }]);
  });

  it('⛔ a hand that wandered inside the clip it pressed still erases it', () => {
    // ⚠ Never left: this is a click with a shaky hand, not a drag that came back.
    const canvas = surface(ROW);
    down(canvas, mid(1));
    move(canvas, mid(1) + 30);
    move(canvas, mid(1) - 20);
    expect(shown()).toEqual(['a', 'c', 'd']);
    up(canvas, mid(1) - 20);
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['b'] }]);
  });

  it('⚠ the mute tool’s stroke is as it was: what it touched stays touched', () => {
    // ⚠ Not asked for, so not changed: the owner's words are about erasing.
    const canvas = surface(ROW, 'mute');
    down(canvas, mid(0));
    move(canvas, mid(1));
    move(canvas, mid(0));
    up(canvas, mid(0));
    expect(edits()).toEqual([{ do: 'setClipsMuted', clips: ['a', 'b'], muted: true }]);
  });
});

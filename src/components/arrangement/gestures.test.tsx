/**
 * ⛔⛔ **WHAT A DRAG ON THE ARRANGEMENT COMMITS — AND WHAT IT DRAWS ON THE WAY.**
 *
 * ▶ Four defects from the second code-review pass, each one a clip landing
 * somewhere a producer did not put it:
 *
 * - **CRA2** — a move mapped the SELECTION through the clips the window had
 *   loaded. A selected clip scrolled out of the window was not found, and was
 *   sent to `max(0, delta)` on the grabbed clip's track.
 * - **CRA6** — a trim from the left stopped only at tick zero, not at the start
 *   of the material, so the clip grew past its audio and the audio slid early.
 * - **CRA12** — the preview trimmed and faded the whole selection while the
 *   release edited only the grabbed clip; and a clip `Shift`-toggled OUT of the
 *   selection and dragged previewed the whole selection moving with it.
 * - **IB2** — `pointercancel` was wired to `pointerup`, so a gesture the
 *   operating system took away was COMMITTED rather than abandoned.
 *
 * ⚠ **The painter is replaced by a spy**, so the preview is asserted as the
 * clips the frame hands it — jsdom draws nothing, and a test that looked at a
 * canvas would be asserting about a stub.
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
const { Timeline } = await import('./Timeline');

const LEFT = 0;
const TOP = 0;
/** ⚠ One bar is 192 px at this zoom. */
const PIXELS_PER_TICK = 0.05;
const BAR_PX = FIXTURE_BAR * PIXELS_PER_TICK;
/** ⚠ Below the fade corner, so a press on an edge is a TRIM. */
const BODY_Y = 60;

function track(id: string): ArrangementTrack {
  return {
    id,
    kind: 'audio',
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
    clipCount: 1,
    drumKit: false,
    comp: [],
  };
}

function clip(id: string, over: Partial<ArrangementClip> = {}): ArrangementClip {
  return {
    id,
    trackId: 't1',
    startTick: 0,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'audio',
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...over,
  };
}

let frames: FrameRequestCallback[] = [];

function surface(clips: ArrangementClip[], selection: string[] = []): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('t1'), track('t2')] }),
      clips,
      selection,
      pixelsPerTick: PIXELS_PER_TICK,
      snap: 'bar',
    });
  });
  act(() => {
    render(<Timeline />);
  });
  const canvas = screen.getByTestId('arrangement-canvas');
  canvas.getBoundingClientRect = () =>
    ({
      left: LEFT,
      top: TOP,
      width: 800,
      height: 400,
      right: LEFT + 800,
      bottom: TOP + 400,
      x: LEFT,
      y: TOP,
    }) as DOMRect;
  return canvas;
}

/** Every `arrangement_edit` sent, in order. */
function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

/** Runs the newest animation frame and answers the clips it painted. */
function paintedClips(): readonly ArrangementClip[] {
  painted.length = 0;
  const next = frames.at(-1);
  frames = [];
  next?.(0);
  const last = painted.at(-1);
  if (last === undefined) throw new Error('no frame was painted');
  return last.clips;
}

beforeEach(() => {
  resetArrangementForTest();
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
});

describe('⛔ CRA2 — a move reaches only the clips it can see', () => {
  it('⛔ a selected clip OUTSIDE the loaded window is not dragged to tick zero', () => {
    const canvas = surface([clip('c1', { startTick: FIXTURE_BAR })], ['c1', 'far-away']);
    const x = BAR_PX + BAR_PX / 2;
    fireEvent.pointerDown(canvas, { button: 0, clientX: x, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });
    fireEvent.pointerUp(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });

    const sent = edits();
    expect(sent).toHaveLength(1);
    expect(sent[0]).toEqual({
      do: 'moveClips',
      moves: [{ clip: 'c1', track: 't1', startTick: FIXTURE_BAR * 2 }],
    });
  });
});

describe('⛔ CRA6 — a trim from the left stops where the material starts', () => {
  it('⛔ it cannot reveal more than the content offset holds', () => {
    // Trimmed a quarter-bar in already, sitting at bar 3.
    const offset = FIXTURE_BAR / 4;
    const canvas = surface([
      clip('c1', { startTick: FIXTURE_BAR * 2, contentOffsetTicks: offset }),
    ]);
    const edge = BAR_PX * 2 + 1;
    fireEvent.pointerDown(canvas, { button: 0, clientX: edge, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: edge - BAR_PX * 2, clientY: BODY_Y });

    // ⚠ The preview stops at the offset too — the same arithmetic.
    const shown = paintedClips().find((each) => each.id === 'c1');
    expect(shown?.startTick).toBe(FIXTURE_BAR * 2 - offset);
    expect(shown?.contentOffsetTicks).toBe(0);

    fireEvent.pointerUp(canvas, { clientX: edge - BAR_PX * 2, clientY: BODY_Y });
    expect(edits()).toEqual([
      {
        do: 'trimClip',
        clip: 'c1',
        startTick: FIXTURE_BAR * 2 - offset,
        lengthTicks: FIXTURE_BAR + offset,
        contentOffsetTicks: 0,
      },
    ]);
  });
});

describe('⛔ CRA12 — the preview is exactly what the release commits', () => {
  it('⛔ a trim previews ONLY the grabbed clip, as the release edits only it', () => {
    const canvas = surface([clip('c1'), clip('c2', { trackId: 't2', startTick: 0 })], ['c1', 'c2']);
    const edge = BAR_PX - 1;
    fireEvent.pointerDown(canvas, { button: 0, clientX: edge, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: edge + BAR_PX, clientY: BODY_Y });

    const shown = paintedClips();
    expect(shown.find((each) => each.id === 'c1')?.lengthTicks).toBe(FIXTURE_BAR * 2);
    expect(shown.find((each) => each.id === 'c2')?.lengthTicks).toBe(FIXTURE_BAR);
  });

  it('⛔ a clip Shift-toggled OUT of the selection and dragged previews alone', () => {
    const canvas = surface([clip('c1'), clip('c2', { trackId: 't2', startTick: 0 })], ['c1', 'c2']);
    const x = BAR_PX / 2;
    fireEvent.pointerDown(canvas, { button: 0, shiftKey: true, clientX: x, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });

    const shown = paintedClips();
    expect(shown.find((each) => each.id === 'c1')?.startTick).toBe(FIXTURE_BAR);
    // ⛔ c2 is still selected, and the release does not move it.
    expect(shown.find((each) => each.id === 'c2')?.startTick).toBe(0);

    fireEvent.pointerUp(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });
    expect(edits()).toEqual([
      { do: 'moveClips', moves: [{ clip: 'c1', track: 't1', startTick: FIXTURE_BAR }] },
    ]);
  });

  it('⚠ the negative control — a move of a selected clip previews the selection', () => {
    const canvas = surface([clip('c1'), clip('c2', { trackId: 't2', startTick: 0 })], ['c1', 'c2']);
    const x = BAR_PX / 2;
    fireEvent.pointerDown(canvas, { button: 0, clientX: x, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });
    const shown = paintedClips();
    expect(shown.find((each) => each.id === 'c1')?.startTick).toBe(FIXTURE_BAR);
    expect(shown.find((each) => each.id === 'c2')?.startTick).toBe(FIXTURE_BAR);
  });
});

describe('⛔ IB2 — a cancelled gesture is abandoned, not committed', () => {
  it('⛔ a move the OS cancelled sends nothing', () => {
    const canvas = surface([clip('c1')]);
    const x = BAR_PX / 2;
    fireEvent.pointerDown(canvas, { button: 0, clientX: x, clientY: BODY_Y });
    fireEvent.pointerMove(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });
    fireEvent.pointerCancel(canvas, { clientX: x + BAR_PX, clientY: BODY_Y });
    expect(edits()).toEqual([]);

    // ⚠ And the gesture is gone: a later release commits nothing either.
    fireEvent.pointerUp(canvas, { clientX: x + BAR_PX * 2, clientY: BODY_Y });
    expect(edits()).toEqual([]);
  });

  it('⛔ a press on empty ground that was cancelled does not locate the playhead', () => {
    const canvas = surface([clip('c1')]);
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 3, clientY: BODY_Y });
    fireEvent.pointerCancel(canvas, { clientX: BAR_PX * 3, clientY: BODY_Y });
    expect(callBackend.mock.calls.filter(([command]) => command === 'transport_locate')).toEqual(
      [],
    );
  });
});

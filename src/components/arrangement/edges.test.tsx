/**
 * ⛔⛔ **A CLIP'S EDGES AND ITS AUDITION, FL STUDIO'S WAY BY FUNCTION** — TASK-437S:
 *
 * - **ripple** — the slip tool on an edge moves that edge and keeps the material at it, the
 *   content slipping at the other end (FL's manual: *preserving the data at the start/end by
 *   slipping the data at the opposite end*);
 * - **stretch** — `Alt` and an edge stretches an audio clip to its new length (the warp, FL's
 *   stretch mode), one edit;
 * - **audition** — the audition tool (FL's playback tool) sounds a pressed clip alone, through
 *   the browser's preview voice, until the button comes up.
 *
 * Coverage ids: `@arrange.ripple-edit`, `@arrange.stretch-edge`, `@arrange.audition-clip`.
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
    Promise.resolve(undefined as unknown),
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

/** ⚠ One bar is 192 px at this zoom. */
const PIXELS_PER_TICK = 0.05;
const BAR_PX = FIXTURE_BAR * PIXELS_PER_TICK;
/** The MIDI lane is the first 100 px, the audio lane the next. */
const MIDI_Y = 50;
const AUDIO_Y = 150;

function track(id: string, kind: string): ArrangementTrack {
  return {
    id,
    kind,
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

function clip(id: string, over: Partial<ArrangementClip> = {}): ArrangementClip {
  return {
    id,
    trackId: 'midi',
    startTick: FIXTURE_BAR,
    lengthTicks: FIXTURE_BAR * 2,
    contentOffsetTicks: FIXTURE_BAR,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...over,
  };
}

function surface(clips: ArrangementClip[]): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('midi', 'midi'), track('audio', 'audio')] }),
      clips,
      pixelsPerTick: PIXELS_PER_TICK,
      snap: 'bar',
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

function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

/** A press at `fromX` on `y`, dragged to `toX` and let go. */
function drag(canvas: HTMLElement, y: number, fromX: number, toX: number, altKey = false): void {
  fireEvent.pointerDown(canvas, { button: 0, clientX: fromX, clientY: y, altKey });
  fireEvent.pointerMove(canvas, { clientX: toX, clientY: y, altKey });
  fireEvent.pointerUp(canvas, { button: 0, clientX: toX, clientY: y, altKey });
}

beforeEach(() => {
  resetArrangementForTest();
  setCanvasWidth(800);
  callBackend.mockClear();
  callBackendResult.mockClear();
  painted.length = 0;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 1);
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  resetArrangementForTest();
});

describe('⛔ ripple: the slip tool on an edge', () => {
  it('⛔ the start moved later keeps the material at the start; the end slips', () => {
    const canvas = surface([clip('a')]);
    act(() => {
      useArrangement.setState({ tool: 'slip' });
    });
    // ⚠ The left edge is at 192 px; dragged a bar right.
    drag(canvas, MIDI_Y, BAR_PX + 2, BAR_PX * 2 + 2);
    expect(edits()).toEqual([
      {
        do: 'trimClip',
        clip: 'a',
        startTick: FIXTURE_BAR * 2,
        lengthTicks: FIXTURE_BAR,
        // ⛔ Unchanged: what played at the start still plays at the (new) start.
        contentOffsetTicks: FIXTURE_BAR,
      },
    ]);
  });

  it('⛔ the end moved later keeps the material at the end; the start slips', () => {
    const canvas = surface([clip('a')]);
    act(() => {
      useArrangement.setState({ tool: 'slip' });
    });
    // ⚠ The right edge is at 576 px; dragged a bar right.
    drag(canvas, MIDI_Y, BAR_PX * 3 - 2, BAR_PX * 4 - 2);
    expect(edits()).toEqual([
      {
        do: 'trimClip',
        clip: 'a',
        startTick: FIXTURE_BAR,
        lengthTicks: FIXTURE_BAR * 3,
        // ⛔ A bar earlier into the source: the content moved with the end.
        contentOffsetTicks: 0,
      },
    ]);
  });

  it('⚠ the end can slip no further than the start of the material', () => {
    const canvas = surface([clip('a')]);
    act(() => {
      useArrangement.setState({ tool: 'slip' });
    });
    drag(canvas, MIDI_Y, BAR_PX * 3 - 2, BAR_PX * 5 - 2);
    expect(edits()).toEqual([
      {
        do: 'trimClip',
        clip: 'a',
        startTick: FIXTURE_BAR,
        lengthTicks: FIXTURE_BAR * 3,
        contentOffsetTicks: 0,
      },
    ]);
  });
});

describe('⛔ stretch: Alt and an edge', () => {
  it('⛔ an audio clip’s end, Alt-dragged, stretches it to the new length — one edit', () => {
    const canvas = surface([clip('vox', { trackId: 'audio', content: 'audio' })]);
    drag(canvas, AUDIO_Y, BAR_PX * 3 - 2, BAR_PX * 4 - 2, true);
    expect(edits()).toEqual([
      { do: 'stretchClip', clip: 'vox', startTick: FIXTURE_BAR, lengthTicks: FIXTURE_BAR * 3 },
    ]);
  });

  it('⛔ and its start, Alt-dragged, stretches it from the other end', () => {
    const canvas = surface([clip('vox', { trackId: 'audio', content: 'audio' })]);
    drag(canvas, AUDIO_Y, BAR_PX + 2, 2, true);
    expect(edits()).toEqual([
      { do: 'stretchClip', clip: 'vox', startTick: 0, lengthTicks: FIXTURE_BAR * 3 },
    ]);
  });
});

describe('⛔ audition: the audition tool', () => {
  it('⛔ a pressed clip sounds alone, and stops when the button comes up', () => {
    const canvas = surface([clip('a')]);
    act(() => {
      useArrangement.setState({ tool: 'audition' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 2, clientY: MIDI_Y });
    expect(callBackend).toHaveBeenCalledWith('preview_clip', { clip: 'a' });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2, clientY: MIDI_Y });
    expect(callBackend).toHaveBeenCalledWith('preview_stop', {});
    // ⚠ Auditioning changes nothing in the song.
    expect(edits()).toEqual([]);
  });
});

/**
 * ⛔⛔ **A PATTERN PICKED, THEN PAINTED INTO THE ARRANGEMENT** — TASK-437O (the
 * owner, 2026-11-04: *"the patterns you can click and put into the actual
 * arrangement view like you can in FL Studio"*).
 *
 * Pick an entry, then: a left-click on an empty lane drops it at the snap, a
 * left-drag paints copies end to end along the lane, a right-click removes, a
 * right-drag removes what it crosses — ⛔ each gesture ONE edit, so one undo.
 * Coverage id: `@arrange.pattern-paint`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { PaletteItem } from '../../bindings/PaletteItem';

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
const { pick, resetPickerForTest, strokeStarts, usePicker } = await import('../../state/picker');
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
    startTick: 0,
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
    ...over,
  };
}

const HOOK: PaletteItem = {
  kind: 'pattern',
  id: 'hook',
  name: 'Hook',
  lengthTicks: FIXTURE_BAR,
  tracks: [],
  sources: ['hook'],
  placements: 0,
};

let frames: FrameRequestCallback[] = [];

function surface(clips: ArrangementClip[] = []): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('midi', 'midi'), track('audio', 'audio')] }),
      clips,
      pixelsPerTick: PIXELS_PER_TICK,
      snap: 'bar',
    });
    usePicker.setState({ items: [HOOK], current: null });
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

/** Runs the newest frame and answers what it painted. */
function frame(): Frame {
  painted.length = 0;
  const next = frames.at(-1);
  frames = [];
  next?.(0);
  const last = painted.at(-1);
  if (last === undefined) throw new Error('no frame was painted');
  return last;
}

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

describe('⛔ picking', () => {
  it('⛔ picking an entry makes it current and chooses the paint tool', () => {
    surface();
    act(() => {
      pick('pattern:hook');
    });
    expect(usePicker.getState().current).toBe('pattern:hook');
    expect(useArrangement.getState().tool).toBe('paint');
  });
});

describe('⛔ painting', () => {
  it('⛔ a left-click on an empty lane drops it at the snap — one edit', () => {
    const canvas = surface();
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'pattern', id: 'hook', track: 'midi', starts: [FIXTURE_BAR * 2] },
    ]);
  });

  it('⛔ a left-drag paints copies end to end, and it is still ONE edit', () => {
    const canvas = surface();
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 0.5, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.2, clientY: MIDI_Y });
    // ⚠ The copies show while the hand is still down.
    expect(frame().ghosts).toHaveLength(3);
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 3.6, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 3.6, clientY: MIDI_Y });
    const sent = edits();
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({
      do: 'paintClips',
      starts: [0, FIXTURE_BAR, FIXTURE_BAR * 2, FIXTURE_BAR * 3],
    });
  });

  it('⚠ the stroke skips a clip already on the lane', () => {
    const canvas = surface([clip('there', { startTick: FIXTURE_BAR })]);
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 0.5, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()[0]).toMatchObject({ starts: [0, FIXTURE_BAR * 2] });
  });

  it('⛔ a MIDI pattern is not painted on an audio lane, and the page says why', () => {
    const canvas = surface();
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX, clientY: AUDIO_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX, clientY: AUDIO_Y });
    expect(edits()).toEqual([]);
    expect(useArrangement.getState().problem).toBeTruthy();
  });

  it('⚠ with nothing picked, the paint tool paints nothing', () => {
    const canvas = surface();
    act(() => {
      useArrangement.setState({ tool: 'paint' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX, clientY: MIDI_Y });
    expect(edits().some((sent) => sent.do === 'paintClips')).toBe(false);
  });
});

describe('⛔ removing with the right button', () => {
  it('⛔ a right-click on a clip removes it, and opens no menu', () => {
    const canvas = surface([clip('gone', { startTick: 0 })]);
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 2, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 2, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.contextMenu(canvas, { clientX: BAR_PX / 2, clientY: MIDI_Y });
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['gone'] }]);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('⛔ a right-drag removes every clip it crosses, in ONE edit', () => {
    const canvas = surface([
      clip('a', { startTick: 0 }),
      clip('b', { startTick: FIXTURE_BAR * 2 }),
      clip('kept', { startTick: FIXTURE_BAR * 3, trackId: 'audio', content: 'audio' }),
    ]);
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 2, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    // ⚠ What it crossed is gone from the picture before the release.
    expect(frame().clips.map((each) => each.id)).toEqual(['kept']);
    fireEvent.pointerUp(canvas, { button: 2, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
  });

  it('⚠ Shift+right-click still opens the clip menu', () => {
    const canvas = surface([clip('menu', { startTick: 0 })]);
    act(() => {
      pick('pattern:hook');
    });
    fireEvent.pointerDown(canvas, { button: 2, shiftKey: true, clientX: 10, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 2, shiftKey: true, clientX: 10, clientY: MIDI_Y });
    fireEvent.contextMenu(canvas, { shiftKey: true, clientX: 10, clientY: MIDI_Y });
    expect(edits()).toEqual([]);
    expect(screen.getByRole('menu')).toBeInTheDocument();
  });
});

describe('the stroke arithmetic', () => {
  it('paints towards the pointer either way, never before tick zero', () => {
    expect(strokeStarts(4, 13, 4)).toEqual([4, 8, 12]);
    expect(strokeStarts(8, 0, 4)).toEqual([0, 4, 8]);
    expect(strokeStarts(4, -20, 4)).toEqual([0, 4]);
    expect(strokeStarts(0, 2, 4)).toEqual([0]);
  });
});

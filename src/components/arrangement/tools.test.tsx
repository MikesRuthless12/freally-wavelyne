/**
 * ⛔⛔ **THE PLAYLIST'S OTHER TOOLS, BY FUNCTION** — TASK-437Q: the erase tool
 * takes away what its stroke crosses, the mute tool mutes it (the opposite of
 * the first clip touched, so a stroke is one look), the slip tool slides a
 * clip's content with its edges held — ⛔ each stroke ONE edit, so one undo.
 * Coverage ids: `@arrange.erase-tool`, `@arrange.mute-tool`, `@arrange.slip-tool`.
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
const { resetPickerForTest, usePicker } = await import('../../state/picker');
const { Timeline } = await import('./Timeline');

/** ⚠ One bar is 192 px at this zoom. */
const PIXELS_PER_TICK = 0.05;
const BAR_PX = FIXTURE_BAR * PIXELS_PER_TICK;
/** The MIDI lane is the first 100 px. */
const MIDI_Y = 50;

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

describe('⛔ the erase tool', () => {
  it('⛔ a left-drag takes away every clip it crosses, in ONE edit', () => {
    const canvas = surface([clip('a'), clip('b', { startTick: FIXTURE_BAR * 2 })]);
    act(() => {
      useArrangement.setState({ tool: 'erase', selection: ['a'] });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
    // ⚠ And what went is no longer selected.
    expect(useArrangement.getState().selection).toEqual([]);
  });
});

describe('⛔ the mute tool', () => {
  it('⛔ mutes every clip the stroke crosses, one edit, the opposite of the first', () => {
    const canvas = surface([clip('a'), clip('b', { startTick: FIXTURE_BAR * 2, muted: true })]);
    act(() => {
      useArrangement.setState({ tool: 'mute' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    // ⚠ Shown muted while the hand is down.
    expect(frame().clips.every((each) => each.muted)).toBe(true);
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()).toEqual([{ do: 'setClipsMuted', clips: ['a', 'b'], muted: true }]);
  });

  it('⚠ a stroke that starts on a muted clip unmutes', () => {
    const canvas = surface([clip('a', { muted: true })]);
    act(() => {
      useArrangement.setState({ tool: 'mute' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    expect(edits()).toEqual([{ do: 'setClipsMuted', clips: ['a'], muted: false }]);
  });
});

describe('⛔ the slip tool', () => {
  it('⛔ slides the content by the snap, the edges held', () => {
    const canvas = surface([
      clip('a', {
        startTick: FIXTURE_BAR,
        lengthTicks: FIXTURE_BAR * 2,
        contentOffsetTicks: FIXTURE_BAR,
      }),
    ]);
    act(() => {
      useArrangement.setState({ tool: 'slip' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 1.5, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.6, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.6, clientY: MIDI_Y });
    expect(edits()).toEqual([
      {
        do: 'trimClip',
        clip: 'a',
        startTick: FIXTURE_BAR,
        lengthTicks: FIXTURE_BAR * 2,
        contentOffsetTicks: 0,
      },
    ]);
  });

  it('⚠ a slip that went nowhere sends nothing', () => {
    const canvas = surface([clip('a', { lengthTicks: FIXTURE_BAR * 2 })]);
    act(() => {
      useArrangement.setState({ tool: 'slip' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX, clientY: MIDI_Y });
    expect(edits()).toEqual([]);
  });
});

describe('⛔ selection follows (the picker)', () => {
  it('⛔ pressing a clip makes its pattern the picker’s current entry, the tool kept', () => {
    const canvas = surface([clip('placed', { sourceId: 'hook' })]);
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    expect(usePicker.getState().current).toBe('pattern:hook');
    expect(useArrangement.getState().tool).toBe('pointer');
  });
});

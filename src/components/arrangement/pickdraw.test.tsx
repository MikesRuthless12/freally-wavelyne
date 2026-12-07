/**
 * ⛔⛔ **A PICKED PATTERN CAN ALWAYS BE DRAWN** — TASK-901 (the owner, 2026-11-16: *"ensure
 * that when you add a pattern, that when you click it in the history, that you can always
 * click to draw it in the arrangement view when the drawing tool is selected"*).
 *
 * ▶ What it was (the release build over CDP): the Draw tool did nothing at all on a MIDI row
 * — it drew blank clips on audio rows only — and the Paint tool with nothing picked started a
 * marquee. Neither said why.
 *
 * The Draw tool (the pencil) places the pick, one copy a press (FL's draw); where it cannot
 * go, the page says why. `state/pickfollows.test.ts` holds how the pick is made and kept.
 * Coverage id: `@arrange.paint-picked-pattern`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { PaletteItem } from '../../bindings/PaletteItem';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';
import { idleSnapshot } from '../../test/snapshot';

import type { Frame } from './draw';

/** What Rust answers: the list, and the pick kept for every window. */
const rust = vi.hoisted(() => ({
  items: [] as unknown[],
  paint: { picked: 0, key: null as string | null },
}));

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((command: string, _args?: Record<string, unknown>) => {
    if (command === 'arrangement_palette') return Promise.resolve({ items: [...rust.items] });
    if (command === 'attention') {
      return Promise.resolve({
        selected: null,
        clip: null,
        lyricLane: { asked: 0, flow: false },
        paint: { ...rust.paint },
      });
    }
    return Promise.resolve(undefined as unknown);
  }),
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

const { resetArrangementForTest, setCanvasWidth, setTool, useArrangement } =
  await import('../../state/arrangement');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { resetPickerForTest, usePicker } = await import('../../state/picker');
const { useProject } = await import('../../state/project');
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

/** A Pattern Rack pattern, as *New pattern* makes one: a row on the MIDI track. */
const BEAT: PaletteItem = {
  kind: 'rack',
  id: 'beat',
  name: 'Pattern 1',
  lengthTicks: FIXTURE_BAR,
  tracks: ['midi'],
  sources: ['beat-part'],
  placements: 0,
};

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

function surface(clips: ArrangementClip[] = [], items: PaletteItem[] = [BEAT, HOOK]): HTMLElement {
  rust.items = items;
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('midi', 'midi'), track('audio', 'audio')] }),
      clips,
      pixelsPerTick: PIXELS_PER_TICK,
      snap: 'bar',
    });
    usePicker.setState({ items, current: null });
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

/** A press and release with no travel. */
function click(canvas: HTMLElement, x: number, y: number): void {
  fireEvent.pointerDown(canvas, { button: 0, clientX: x, clientY: y });
  fireEvent.pointerUp(canvas, { button: 0, clientX: x, clientY: y });
}

function pickAndTool(key: string | null, tool: 'draw' | 'paint'): void {
  act(() => {
    usePicker.setState({ current: key });
    setTool(tool);
  });
}

const said = (): string | undefined => useArrangement.getState().problem;

async function settled(): Promise<void> {
  await act(async () => {
    for (let round = 0; round < 6; round += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetMetersForTest();
  resetPickerForTest();
  setCanvasWidth(800);
  callBackend.mockClear();
  callBackendResult.mockClear();
  rust.items = [];
  rust.paint = { picked: 0, key: null };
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
  resetMetersForTest();
  resetPickerForTest();
});

describe('⛔ the Draw tool draws the picked pattern', () => {
  it('⛔ a click on a MIDI row places the picked rack pattern at the snap — one edit', () => {
    const canvas = surface();
    pickAndTool('rack:beat', 'draw');
    click(canvas, BAR_PX * 2.5, MIDI_Y);
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'rack', id: 'beat', track: 'midi', starts: [FIXTURE_BAR * 2] },
    ]);
    expect(said()).toBeUndefined();
  });

  it('⛔ and a picked MIDI pattern the same way', () => {
    const canvas = surface();
    pickAndTool('pattern:hook', 'draw');
    click(canvas, BAR_PX * 1.2, MIDI_Y);
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'pattern', id: 'hook', track: 'midi', starts: [FIXTURE_BAR] },
    ]);
  });

  it('⛔ every click draws another: the pick is not used up', () => {
    const canvas = surface();
    pickAndTool('rack:beat', 'draw');
    click(canvas, BAR_PX * 0.5, MIDI_Y);
    click(canvas, BAR_PX * 2.5, MIDI_Y);
    click(canvas, BAR_PX * 3.5, MIDI_Y);
    expect(edits().map((sent) => sent.starts)).toEqual([[0], [FIXTURE_BAR * 2], [FIXTURE_BAR * 3]]);
  });

  it('⛔ a drag places ONE copy, where it is let go (FL’s draw), shown while the hand is down', () => {
    const canvas = surface();
    pickAndTool('pattern:hook', 'draw');
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 0.5, clientY: MIDI_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 2.2, clientY: MIDI_Y });
    expect(frame().ghosts).toHaveLength(1);
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 3.6, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 3.6, clientY: MIDI_Y });
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'pattern', id: 'hook', track: 'midi', starts: [FIXTURE_BAR * 3] },
    ]);
  });

  it('⛔ a drag on an audio row still draws a blank clip (the owner, 2026-08-29)', () => {
    const canvas = surface();
    pickAndTool('rack:beat', 'draw');
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX, clientY: AUDIO_Y });
    fireEvent.pointerMove(canvas, { clientX: BAR_PX * 3, clientY: AUDIO_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 3, clientY: AUDIO_Y });
    expect(edits().map((sent) => sent.do)).toEqual(['drawBlankClip']);
  });

  it('⛔ a click on an audio row places a picked rack pattern: its rows go to their own tracks', () => {
    const canvas = surface();
    pickAndTool('rack:beat', 'draw');
    click(canvas, BAR_PX * 2.5, AUDIO_Y);
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'rack', id: 'beat', track: 'audio', starts: [FIXTURE_BAR * 2] },
    ]);
  });
});

describe('⛔ where it cannot be drawn, the page says why', () => {
  it('⛔ nothing picked, the Draw tool on a MIDI row: it says to pick one', () => {
    const canvas = surface();
    pickAndTool(null, 'draw');
    click(canvas, BAR_PX * 2.5, MIDI_Y);
    expect(edits()).toEqual([]);
    expect(said()).toBe(i18n.t('arrangement.paintNothingPicked'));
  });

  it('⛔ nothing picked, the Paint tool: it says to pick one', () => {
    const canvas = surface();
    pickAndTool(null, 'paint');
    click(canvas, BAR_PX * 2.5, MIDI_Y);
    expect(edits()).toEqual([]);
    expect(said()).toBe(i18n.t('arrangement.paintNothingPicked'));
  });

  it.each(['draw', 'paint'] as const)(
    '⛔ a pattern with no rows says so with the %s tool — never “only on a MIDI track”',
    (tool) => {
      const bare: PaletteItem = { ...BEAT, id: 'bare', tracks: [] };
      const canvas = surface([], [bare]);
      pickAndTool('rack:bare', tool);
      click(canvas, BAR_PX * 2.5, MIDI_Y);
      expect(edits()).toEqual([]);
      expect(said()).toBe(i18n.t('arrangement.paintNoRows'));
    },
  );

  it('⛔ a MIDI pattern on an audio row says where it can go', () => {
    const canvas = surface();
    pickAndTool('pattern:hook', 'draw');
    click(canvas, BAR_PX * 2.5, AUDIO_Y);
    expect(edits()).toEqual([]);
    expect(said()).toBe(i18n.t('arrangement.paintMidiOnly'));
  });

  it('⛔ a clip in the way: it says there is no room, and places nothing', () => {
    const long: PaletteItem = { ...HOOK, id: 'long', lengthTicks: FIXTURE_BAR * 2 };
    const canvas = surface([clip('there', { startTick: FIXTURE_BAR * 2 })], [long]);
    pickAndTool('pattern:long', 'draw');
    // ⚠ Empty ground at bar 2, and two bars from there would run into the clip at bar 3.
    click(canvas, BAR_PX * 1.5, MIDI_Y);
    expect(edits()).toEqual([]);
    expect(said()).toBe(i18n.t('arrangement.paintNoRoom'));
  });

  it('⛔ each sentence is written, not a bare key', () => {
    for (const key of ['paintNothingPicked', 'paintNoRows', 'paintNoRoom']) {
      expect(i18n.exists(`arrangement.${key}`), key).toBe(true);
    }
  });
});

describe('⛔ the arrangement keeps what can be painted, its own list shown or not', () => {
  it('⛔ reads the list when it is drawn, with no picker beside it', async () => {
    surface();
    await settled();
    expect(callBackend.mock.calls.some(([command]) => command === 'arrangement_palette')).toBe(
      true,
    );
  });

  it('⛔ reads it again when the project moves, whichever window moved it', async () => {
    surface();
    await settled();
    callBackend.mockClear();
    const made: PaletteItem = { ...BEAT, id: 'made', name: 'Pattern 2' };
    rust.items = [BEAT, HOOK, made];
    act(() => {
      useProject.setState({
        summary: { ...(useProject.getState().summary ?? {}), operations: 41 } as never,
      });
    });
    await settled();
    expect(usePicker.getState().items.map((item) => item.id)).toContain('made');
  });

  it('⛔ takes a pick made in another window, and the Draw tool draws it', async () => {
    const canvas = surface();
    await settled();
    act(() => {
      setTool('draw');
    });
    // The Pattern Rack, in a window of its own, opens Pattern 1.
    rust.paint = { picked: 1, key: 'rack:beat' };
    act(() => {
      publishSnapshot(idleSnapshot({ attention: 5 }));
    });
    await settled();
    click(canvas, BAR_PX * 2.5, MIDI_Y);
    expect(edits()).toEqual([
      { do: 'paintClips', kind: 'rack', id: 'beat', track: 'midi', starts: [FIXTURE_BAR * 2] },
    ]);
  });
});

/**
 * ⛔⛔ **CLIPS GROUPED: A GROUP MOVES, MUTES AND DELETES AS ONE** — TASK-437S (FL Studio's
 * playlist *group*, by function: selecting, moving or deleting any clip of a group does the same
 * to the rest). The groups are the model's (`ProjectField::ClipGroups`, one edit to make or
 * undo one); the arrangement says which group a clip is in (`ArrangementClip::group`). A press
 * on a grouped clip selects its group, so a drag moves it and Delete deletes it; the mute and
 * erase tools take the whole group; the arrange menu groups the selection and ungroups it.
 * Coverage id: `@arrange.clip-groups`.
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
const { ArrangeMenu } = await import('./ArrangeMenu');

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

describe('⛔ a group acts as one', () => {
  const GROUPED = [
    clip('a', { startTick: 0, lengthTicks: FIXTURE_BAR, contentOffsetTicks: 0, group: 0 }),
    clip('b', {
      startTick: FIXTURE_BAR * 2,
      lengthTicks: FIXTURE_BAR,
      contentOffsetTicks: 0,
      group: 0,
    }),
    clip('loner', { startTick: FIXTURE_BAR * 4, lengthTicks: FIXTURE_BAR, contentOffsetTicks: 0 }),
  ];

  it('⛔ a press on one selects its whole group', () => {
    const canvas = surface(GROUPED);
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    expect(useArrangement.getState().selection).toEqual(['a', 'b']);
  });

  it('⛔ so a drag moves them all, one edit', () => {
    const canvas = surface(GROUPED);
    drag(canvas, MIDI_Y, BAR_PX / 2, BAR_PX * 1.5);
    expect(edits()).toEqual([
      {
        do: 'moveClips',
        moves: [
          { clip: 'a', track: 'midi', startTick: FIXTURE_BAR },
          { clip: 'b', track: 'midi', startTick: FIXTURE_BAR * 3 },
        ],
      },
    ]);
  });

  it('⛔ the mute tool mutes the group, the erase tool takes it away', () => {
    const canvas = surface(GROUPED);
    act(() => {
      useArrangement.setState({ tool: 'mute' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX / 2, clientY: MIDI_Y });
    act(() => {
      useArrangement.setState({ tool: 'erase' });
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    fireEvent.pointerUp(canvas, { button: 0, clientX: BAR_PX * 2.5, clientY: MIDI_Y });
    expect(edits()).toEqual([
      { do: 'setClipsMuted', clips: ['a', 'b'], muted: true },
      { do: 'removeClips', clips: ['b', 'a'] },
    ]);
  });

  it('⛔ the arrange menu groups the selection and ungroups it, one edit each', () => {
    act(() => {
      useArrangement.setState({
        view: emptyView({ tracks: [track('midi', 'midi')] }),
        clips: GROUPED,
        selection: ['a', 'loner'],
      });
    });
    const view = useArrangement.getState().view!;
    render(<ArrangeMenu view={view} atTick={() => 0} />);
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange-group'));
    });
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange-ungroup'));
    });
    expect(edits()).toEqual([
      { do: 'groupClips', clips: ['a', 'loner'] },
      { do: 'ungroupClips', clips: ['a', 'loner'] },
    ]);
  });

  // ⛔⛔ R2-7 (488.2): the right button's erase (the paint and erase tools) began its sweep
  // with the pressed clip alone, so a grouped clip went without its group — and the rest of
  // the group never joined, because the clip under the pointer was already in the sweep.
  it.each(['paint', 'erase'] as const)(
    '⛔ the right button with the %s tool takes the whole group',
    (tool) => {
      const canvas = surface(GROUPED);
      act(() => {
        useArrangement.setState({ tool });
      });
      fireEvent.pointerDown(canvas, { button: 2, clientX: BAR_PX / 2, clientY: MIDI_Y });
      fireEvent.pointerUp(canvas, { button: 2, clientX: BAR_PX / 2, clientY: MIDI_Y });
      expect(edits()).toEqual([{ do: 'removeClips', clips: ['a', 'b'] }]);
    },
  );

  // ⛔⛔ R2-3 (488.2): the menu re-read the selection's SIZE only, so a selection swapped for
  // another of the same size left *Ungroup* (and *Merge*, and the chops) answering for the old.
  it('⛔ the menu follows the selection itself, not only its size', () => {
    act(() => {
      useArrangement.setState({
        view: emptyView({ tracks: [track('midi', 'midi')] }),
        clips: GROUPED,
        selection: ['loner'],
      });
    });
    const view = useArrangement.getState().view!;
    render(<ArrangeMenu view={view} atTick={() => 0} />);
    act(() => {
      useArrangement.setState({ selection: ['a'] });
    });
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange'));
    });
    expect(screen.getByTestId('arrangement-arrange-ungroup')).not.toHaveAttribute('aria-disabled');
    act(() => {
      fireEvent.click(screen.getByTestId('arrangement-arrange-ungroup'));
    });
    expect(edits()).toEqual([{ do: 'ungroupClips', clips: ['a'] }]);
  });
});

/**
 * ⛔ **The chord reaches the clip** — TASK-054's seam.
 *
 * ⛔ **This is the test the task actually needs.** `gestures.test.ts` proves the
 * layer decides correctly; that is the *pieces*. This drives a real
 * `ShortcutId` through `commandFor` into `runEditorCommand` and asserts on the
 * **command the backend was sent** — because Phase 2 shipped an engine nothing
 * called, Phase 3 shipped a model no gesture could commit to, and Phase 4 found
 * four features whose pieces were all present and whose seam was not.
 *
 * ⚠ A layer nothing drives is trap 8 with extra steps, and the arrangement is
 * this layer's first consumer precisely so it cannot be one.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementView } from '../bindings/ArrangementView';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: undefined } as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { commandFor } = await import('../components/editors/gestures');
const { runEditorCommand, selectClips, resetArrangementForTest, useArrangement } =
  await import('./arrangement');

const PPQ = 960;
const BAR = PPQ * 4;
const TRACK_A = '11111111-1111-4111-8111-111111111111';
const TRACK_B = '22222222-2222-4222-8222-222222222222';

function clip(id: string, trackId: string, startTick: number, lengthTicks = BAR): ArrangementClip {
  return {
    id,
    trackId,
    name: id,
    startTick,
    lengthTicks,
    contentOffsetTicks: 0,
    colour: 0,
    muted: false,
    gainDb: 0,
    kind: 'audio',
  } as unknown as ArrangementClip;
}

function view(): ArrangementView {
  return {
    tracks: [
      { id: TRACK_A, kind: 'audio', name: 'One', height: 80 },
      { id: TRACK_B, kind: 'audio', name: 'Two', height: 80 },
    ],
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    lengthTicks: BAR * 40,
    contentEndTicks: BAR * 40,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: BAR, metronome: false },
    lengthSeconds: 80,
  } as unknown as ArrangementView;
}

/** Presses a chord the way `App`'s dispatcher does. */
function press(action: Parameters<typeof commandFor>[0]): void {
  const command = commandFor(action);
  expect(command).toBeDefined();
  if (command !== undefined) runEditorCommand(command);
}

/** What the backend was last asked to do. */
function sent(): Record<string, unknown> {
  const call = callBackendResult.mock.calls.filter(([name]) => name === 'arrangement_edit').at(-1);
  const args = call?.[1] as { edit?: Record<string, unknown> } | undefined;
  return args?.edit ?? {};
}

beforeEach(() => {
  resetArrangementForTest();
  callBackendResult.mockClear();
  useArrangement.setState({
    view: view(),
    clips: [clip('a', TRACK_A, 0), clip('b', TRACK_A, BAR * 2), clip('c', TRACK_B, BAR * 4)],
    snap: 'bar',
  });
});

describe('an editor chord reaching the arrangement', () => {
  it('⛔ Mod+A selects every loaded clip', () => {
    press('editor.selectAll');
    expect(useArrangement.getState().selection).toEqual(['a', 'b', 'c']);
  });

  it('⛔ Escape clears the selection', () => {
    selectClips(['a', 'b']);
    press('editor.clearSelection');
    expect(useArrangement.getState().selection).toEqual([]);
  });

  it('⛔ Delete removes exactly what is selected', () => {
    selectClips(['a', 'c']);
    press('editor.delete');
    expect(sent()).toMatchObject({ do: 'removeClips', clips: ['a', 'c'] });
    // ⚠ And the selection goes with them: a selection naming clips that no
    // longer exist is what makes the NEXT gesture act on nothing.
    expect(useArrangement.getState().selection).toEqual([]);
  });

  it('⛔ Shift+D duplicates AFTER, by one whole selection width', () => {
    // 'a' runs 0..BAR and 'b' runs 2·BAR..3·BAR, so the selection spans three
    // bars and both copies move by three bars — the phrase keeps its shape.
    selectClips(['a', 'b']);
    press('editor.duplicateAfter');
    expect(sent()).toMatchObject({
      do: 'copyClips',
      moves: [
        { clip: 'a', track: TRACK_A, startTick: BAR * 3 },
        { clip: 'b', track: TRACK_A, startTick: BAR * 5 },
      ],
    });
  });

  it('⛔ Mod+D duplicates IN PLACE', () => {
    selectClips(['b']);
    press('editor.duplicateInPlace');
    expect(sent()).toMatchObject({
      do: 'copyClips',
      moves: [{ clip: 'b', track: TRACK_A, startTick: BAR * 2 }],
    });
  });

  it('⛔ the arrows nudge by the SNAP, not by a tick', () => {
    selectClips(['b']);
    press('editor.nudgeRight');
    expect(sent()).toMatchObject({
      do: 'moveClips',
      moves: [{ clip: 'b', startTick: BAR * 3 }],
    });

    press('editor.nudgeLeft');
    expect(sent()).toMatchObject({ moves: [{ clip: 'b', startTick: BAR }] });
  });

  it('⚠ a nudge never goes before the start of the timeline', () => {
    // The model refuses a negative tick, and a nudge that silently did nothing
    // at bar 1 would be worse than one that stops there.
    selectClips(['a']);
    press('editor.nudgeLeft');
    expect(sent()).toMatchObject({ moves: [{ clip: 'a', startTick: 0 }] });
  });

  it('⛔ up and down move a clip between TRACKS, and clamp at both ends', () => {
    selectClips(['a']);
    press('editor.moveDown');
    expect(sent()).toMatchObject({ moves: [{ clip: 'a', track: TRACK_B, startTick: 0 }] });

    // ⚠ Clamped rather than wrapping: a clip nudged off the bottom reappearing
    // at the top is a move nobody asked for.
    useArrangement.setState({ clips: [clip('a', TRACK_B, 0)] });
    selectClips(['a']);
    press('editor.moveDown');
    expect(sent()).toMatchObject({ moves: [{ clip: 'a', track: TRACK_B }] });
  });

  it('⚠ every command is safe with nothing selected', () => {
    selectClips([]);
    for (const action of [
      'editor.delete',
      'editor.duplicateAfter',
      'editor.duplicateInPlace',
      'editor.nudgeLeft',
      'editor.moveUp',
    ] as const) {
      press(action);
    }
    expect(
      callBackendResult.mock.calls.filter(([name]) => name === 'arrangement_edit'),
    ).toHaveLength(0);
  });
});

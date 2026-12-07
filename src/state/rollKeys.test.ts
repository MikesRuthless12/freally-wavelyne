/**
 * ⛔ **Writing a part with only the keyboard** — TASK-055, and Phase 5's own
 * demoable outcome.
 *
 * ⛔ **The roll answers the SAME commands the arrangement does**, decided by the
 * same `lib/shortcuts` table and the same `gestures/commands` mapping. That is
 * what makes TASK-054 a layer rather than a file the arrangement imports — and
 * it is why these tests drive a real `ShortcutId` rather than calling the store
 * directly.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { EditorNote } from '../bindings/EditorNote';
import type { EditorView } from '../bindings/EditorView';

import { emptyClip, fixtureNote } from '../test/editor';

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
const { runRollCommand, selectNotes, setFolded, setSnap, resetEditorForTest, useEditor } =
  await import('./editor');

const PPQ = 960;
const SOURCE = '33333333-3333-4333-8333-333333333333';

// ⚠ The shared fixture — see `src/test/editor.ts`.
const note = fixtureNote;

function view(notes: EditorNote[]): EditorView {
  return {
    ...emptyClip({
      clip: '11111111-1111-4111-8111-111111111111',
      sourceId: SOURCE,
      name: 'Verse',
      lengthTicks: PPQ * 16,
      windowLengthTicks: PPQ * 16,
      ppq: PPQ,
      track: 'track-1',
      notes,
    }),
  };
}

/** Presses a chord the way `App`'s dispatcher does. */
function press(action: Parameters<typeof commandFor>[0]): boolean {
  const command = commandFor(action);
  expect(command).toBeDefined();
  return command === undefined ? false : runRollCommand(command);
}

/** What the backend was last asked to do. */
function sent(): Record<string, unknown> {
  const call = callBackendResult.mock.calls.filter(([name]) => name === 'editor_edit').at(-1);
  const args = call?.[1] as { edit?: Record<string, unknown> } | undefined;
  return args?.edit ?? {};
}

beforeEach(() => {
  resetEditorForTest();
  callBackendResult.mockClear();
  useEditor.setState({
    view: view([
      note({ id: 'a', startTick: 0, pitch: 60 }),
      note({ id: 'b', startTick: PPQ, pitch: 64 }),
      note({ id: 'c', startTick: PPQ * 2, pitch: 61 }),
    ]),
  });
  setSnap('quarter');
});

describe('an editor chord reaching the piano roll', () => {
  it('⛔ Mod+A selects every note', () => {
    press('editor.selectAll');
    expect(useEditor.getState().selection).toEqual(['a', 'b', 'c']);
  });

  it('⛔ Escape clears the selection', () => {
    selectNotes(['a', 'b']);
    press('editor.clearSelection');
    expect(useEditor.getState().selection).toEqual([]);
  });

  it('⛔ Delete removes exactly what is selected', () => {
    selectNotes(['a', 'c']);
    press('editor.delete');
    expect(sent()).toMatchObject({ do: 'removeNotes', source: SOURCE, notes: ['a', 'c'] });
    expect(useEditor.getState().selection).toEqual([]);
  });

  it('⛔ the arrows nudge by the SNAP', () => {
    selectNotes(['b']);
    press('editor.nudgeRight');
    expect(sent()).toMatchObject({
      do: 'moveNotes',
      moves: [{ note: 'b', startTick: PPQ * 2 }],
    });
  });

  it('⚠ a nudge never goes before the start of the source', () => {
    selectNotes(['a']);
    press('editor.nudgeLeft');
    expect(sent()).toMatchObject({ moves: [{ note: 'a', startTick: 0 }] });
  });

  it('⛔ up and down move by a SEMITONE', () => {
    selectNotes(['a']);
    press('editor.moveUp');
    expect(sent()).toMatchObject({
      do: 'transposeNotes',
      pitches: [{ note: 'a', pitch: 61 }],
    });
  });

  it('⛔ Shift+up and down move by an OCTAVE', () => {
    selectNotes(['a']);
    press('editor.octaveUp');
    expect(sent()).toMatchObject({ pitches: [{ note: 'a', pitch: 72 }] });

    press('editor.octaveDown');
    expect(sent()).toMatchObject({ pitches: [{ note: 'a', pitch: 48 }] });
  });

  it('⛔ in a FOLDED roll an arrow moves to the next pitch in the scale', () => {
    // Moving a semitone there would land on a row the roll is not drawing, and
    // the note would vanish.
    setFolded(true);
    selectNotes(['a']);
    press('editor.moveUp');
    // C4 up one row in C major is D4 — 62, not the C sharp at 61.
    expect(sent()).toMatchObject({ pitches: [{ note: 'a', pitch: 62 }] });
  });

  it('⛔ an octave is still an octave when the roll is folded', () => {
    setFolded(true);
    selectNotes(['a']);
    press('editor.octaveUp');
    expect(sent()).toMatchObject({ pitches: [{ note: 'a', pitch: 72 }] });
  });

  it('⚠ a note the folded roll is not drawing is left where it is', () => {
    // It is out of key, so it has no row — and moving something invisible is
    // worse than moving nothing.
    setFolded(true);
    selectNotes(['c']);
    press('editor.moveUp');
    expect(sent()).toMatchObject({ pitches: [{ note: 'c', pitch: 61 }] });
  });

  it('⛔ a transpose near the end goes AS FAR AS IT CAN, and no further', () => {
    // ⚠ Asserting on a note already at 127 proves nothing: clamped and
    // unclamped both leave it there. A note seven semitones from the top is
    // where the two answers differ — clamped it reaches 127, unclamped it does
    // not move at all. Found by sabotaging the clamp and watching the weaker
    // assertion stay green.
    useEditor.setState({ view: view([note({ id: 'high', pitch: 120 })]) });
    selectNotes(['high']);
    press('editor.octaveUp');
    expect(sent()).toMatchObject({ pitches: [{ note: 'high', pitch: 127 }] });

    useEditor.setState({ view: view([note({ id: 'low', pitch: 5 })]) });
    selectNotes(['low']);
    press('editor.octaveDown');
    expect(sent()).toMatchObject({ pitches: [{ note: 'low', pitch: 0 }] });
  });

  it('⛔ Shift+D duplicates AFTER, and NAMES the notes rather than rebuilding them', () => {
    // ⛔⛔ **`duplicateNotes`, not `addNotes` — and the change is the whole
    // point.** ▶ This used to send a `NewNote` built in TypeScript out of four
    // fields, so the moment B5-2's `chance` and B5-3's `velocityDeviation`
    // existed every duplicated note silently lost both. ⚠ Naming the notes and
    // letting the model copy them with `..note.clone()` carries a new field by
    // construction, so this assertion is about a class of defect rather than
    // about one field.
    selectNotes(['a']);
    press('editor.duplicateAfter');
    expect(sent()).toMatchObject({
      do: 'duplicateNotes',
      notes: ['a'],
      // ⚠ The note is 480 ticks long and starts at 0, so *after* is 480.
      offsetTicks: 480,
    });
  });

  it('⛔ Mod+D duplicates IN PLACE', () => {
    selectNotes(['b']);
    press('editor.duplicateInPlace');
    expect(sent()).toMatchObject({
      do: 'duplicateNotes',
      notes: ['b'],
      // ⚠ Zero is what makes it *in place*.
      offsetTicks: 0,
    });
  });

  it('⛔ with nothing open the roll declines, so the arrangement still gets the key', () => {
    // The dispatcher falls through to `runEditorCommand` on `false`. Answering
    // `true` here would take Delete away from the arrangement for the rest of
    // the session the first time the region was shown.
    resetEditorForTest();
    expect(press('editor.delete')).toBe(false);
  });

  it('⚠ every command is safe with nothing selected', () => {
    selectNotes([]);
    for (const action of [
      'editor.delete',
      'editor.duplicateAfter',
      'editor.nudgeLeft',
      'editor.moveUp',
      'editor.octaveUp',
    ] as const) {
      press(action);
    }
    expect(callBackendResult.mock.calls.filter(([name]) => name === 'editor_edit')).toHaveLength(0);
  });
});

describe('controller lanes', () => {
  it('⛔ a lane the pattern HAS is shown whether or not it was opened', async () => {
    // A curve a producer cannot see is a curve they cannot find out is there.
    const { shownCcLanes } = await import('./editor');
    expect(shownCcLanes([{ controller: 11 }], [])).toEqual([11]);
  });

  it('⚠ opened lanes join the ones that are there, in controller order', async () => {
    const { shownCcLanes } = await import('./editor');
    expect(shownCcLanes([{ controller: 11 }], [1, 74])).toEqual([1, 11, 74]);
  });

  it('⚠ opening a lane that is already there does not double it', async () => {
    const { shownCcLanes } = await import('./editor');
    expect(shownCcLanes([{ controller: 1 }], [1])).toEqual([1]);
  });

  it('⛔ erasing a lane sends an EMPTY point list, which the seam reads as a removal', async () => {
    // An empty lane is a lane a producer can see and cannot use.
    const { removeCcLane } = await import('./editor');
    await removeCcLane(11);
    expect(sent()).toMatchObject({ do: 'setCcLane', controller: 11, points: [] });
  });
});

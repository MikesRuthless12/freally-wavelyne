/**
 * ⛔⛔ **A `Ctrl`/`Alt`-DRAG IN THE PIANO ROLL COPIES** — CRA4.
 *
 * ▶ `PointerGesture` decides a `Ctrl`- or `Alt`-drag on a note is a `copy` —
 * FR-021's *copy-drag*, the same rule the arrangement follows — and the roll
 * then treated a copy exactly like a move. The notes a producer meant to
 * duplicate were MOVED, and the phrase they meant to keep was gone from where
 * it was.
 *
 * ⛔ **A diagonal copy is ONE edit** — `duplicateNotes` carries the pitch each
 * copy lands on (CRA4), so one press of undo takes the copies away. It used to
 * be a duplicate and then a transpose of the copies, and this file asserted
 * that two-step shape; the assertion was changed with the fix.
 *
 * ⛔ **IB1 and CRA15 live here too**: an edge-drag sets a length through
 * `setNoteLengths`, and a diagonal move is one `moveNotes` carrying the pitch.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { EditorEdit } from '../../../bindings/EditorEdit';
import type { EditorView } from '../../../bindings/EditorView';
import { emptyClip, fixtureNote } from '../../../test/editor';

const sent = vi.hoisted(() => [] as EditorEdit[]);
/** What `editor_view` answers after an edit lands. */
const after = vi.hoisted((): { current: unknown } => ({ current: undefined }));

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string) =>
    Promise.resolve(name === 'editor_view' ? { value: after.current } : {}),
  ),
}));

vi.mock('../../../state/commit', () => ({
  // ⚠ Every edit lands, so the roll re-reads its view — which is how a copy's
  // new notes become known.
  commitSeam: vi.fn((_command: string, args: { edit: EditorEdit }) => {
    sent.push(args.edit);
    return Promise.resolve(true);
  }),
}));

// ⚠ The press sounds the note (B5-7); nothing here is about that.
vi.mock('../../../state/audition', () => ({ sound: vi.fn(), silence: vi.fn() }));

const { PianoRoll } = await import('./PianoRoll');
const { resetEditorForTest, useEditor } = await import('../../../state/editor');
const { GUTTER_WIDTH, ROW_HEIGHT, rowOf, rowsOf } = await import('./layout');

const PIXELS_PER_TICK = 0.1;
const ORIGINAL = fixtureNote({ id: 'n1', startTick: 0, lengthTicks: 480, pitch: 60 });

/** Where pitch `pitch` is drawn, in client pixels, on an unscrolled roll. */
function rowY(pitch: number): number {
  return rowOf(pitch, rowsOf({ root: 0, kind: 'major' }, false)) * ROW_HEIGHT + ROW_HEIGHT / 2;
}

/** Where tick `tick` is drawn, in client pixels. */
function tickX(tick: number): number {
  return GUTTER_WIDTH + tick * PIXELS_PER_TICK;
}

function open(): HTMLElement {
  const view: EditorView = emptyClip({ notes: [ORIGINAL] });
  act(() => {
    useEditor.setState({
      view,
      selection: [],
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      scrollY: 0,
      snap: 'sixteenth',
      folded: false,
    });
  });
  render(<PianoRoll />);
  const surface = screen.getByTestId('pianoroll-canvas');
  surface.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: 1_000,
      height: 2_000,
      right: 1_000,
      bottom: 2_000,
      x: 0,
      y: 0,
    }) as DOMRect;
  return surface;
}

/** A press on the note's body, a move, and a release. */
async function drag(
  surface: HTMLElement,
  to: { x: number; y: number },
  keys: { ctrlKey?: boolean; altKey?: boolean } = {},
): Promise<void> {
  const from = { x: tickX(240), y: rowY(60) };
  fireEvent.pointerDown(surface, { button: 0, clientX: from.x, clientY: from.y, ...keys });
  fireEvent.pointerMove(surface, { clientX: to.x, clientY: to.y, ...keys });
  await act(async () => {
    fireEvent.pointerUp(surface, { clientX: to.x, clientY: to.y, ...keys });
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  sent.length = 0;
  after.current = undefined;
  resetEditorForTest();
});

describe('⛔ CRA4 — a copy-drag copies', () => {
  it('⛔ Ctrl-drag sideways DUPLICATES the note by the distance dragged', async () => {
    const surface = open();
    after.current = emptyClip({
      notes: [ORIGINAL, fixtureNote({ id: 'copy', startTick: 960, lengthTicks: 480, pitch: 60 })],
    });
    await drag(surface, { x: tickX(240 + 960), y: rowY(60) }, { ctrlKey: true });

    expect(sent).toEqual([
      { do: 'duplicateNotes', source: 'pattern-1', notes: ['n1'], offsetTicks: 960 },
    ]);
    // ⚠ And the copy is what is selected afterwards — the thing just made.
    expect(useEditor.getState().selection).toEqual(['copy']);
  });

  it('⛔ Alt-drag diagonally is ONE copy that lands on the new pitch — never a second edit', async () => {
    const surface = open();
    after.current = emptyClip({
      notes: [ORIGINAL, fixtureNote({ id: 'copy', startTick: 960, lengthTicks: 480, pitch: 62 })],
    });
    await drag(surface, { x: tickX(240 + 960), y: rowY(62) }, { altKey: true });

    expect(sent).toEqual([
      {
        do: 'duplicateNotes',
        source: 'pattern-1',
        notes: ['n1'],
        offsetTicks: 960,
        pitches: [{ note: 'n1', pitch: 62 }],
      },
    ]);
    expect(useEditor.getState().selection).toEqual(['copy']);
  });

  it('⚠ the negative control — a plain drag still MOVES', async () => {
    const surface = open();
    await drag(surface, { x: tickX(240 + 960), y: rowY(60) });
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'n1', startTick: 960 }] },
    ]);
  });
});

describe('⛔ IB1 — an edge-drag resizes the note', () => {
  /** A press on one edge of the note, dragged by `by` pixels. */
  async function edgeDrag(surface: HTMLElement, x: number, by: number): Promise<void> {
    const y = rowY(60);
    fireEvent.pointerDown(surface, { button: 0, clientX: x, clientY: y });
    fireEvent.pointerMove(surface, { clientX: x + by, clientY: y });
    await act(async () => {
      fireEvent.pointerUp(surface, { clientX: x + by, clientY: y });
      await Promise.resolve();
    });
  }

  it('⛔ the END edge changes the length and nothing else', async () => {
    // ▶ It used to send nothing at all: `EditorEdit` had no edit that set a
    // length. (This test asserted that nothing was sent; changed with the fix.)
    const surface = open();
    await edgeDrag(surface, tickX(480) - 1, 48); // 480 ticks later
    expect(sent).toEqual([
      { do: 'setNoteLengths', source: 'pattern-1', lengths: [{ note: 'n1', lengthTicks: 960 }] },
    ]);
  });

  it('⛔ the START edge moves the start and keeps the END where it was', async () => {
    // ▶ It re-timed the whole note: `moveNotes`, so the far end moved too.
    const note = fixtureNote({ id: 'n1', startTick: 960, lengthTicks: 960, pitch: 60 });
    const surface = open();
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [note] }) });
    });
    await edgeDrag(surface, tickX(960) + 1, -48); // 480 ticks earlier
    expect(sent).toEqual([
      {
        do: 'setNoteLengths',
        source: 'pattern-1',
        lengths: [{ note: 'n1', startTick: 480, lengthTicks: 1_440 }],
      },
    ]);
  });

  // ⚠ Review of 2026-09-25: the start edge's two clamps and a multi-note
  // resize had no test.
  it('⛔ a START edge dragged past the end is the shortest note, ending where it did', async () => {
    const note = fixtureNote({ id: 'n1', startTick: 960, lengthTicks: 960, pitch: 60 });
    const surface = open();
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [note] }) });
    });
    await edgeDrag(surface, tickX(960) + 1, 200); // 2 000 ticks later
    expect(sent).toEqual([
      {
        do: 'setNoteLengths',
        source: 'pattern-1',
        lengths: [{ note: 'n1', startTick: 1_919, lengthTicks: 1 }],
      },
    ]);
  });

  it('⛔ a START edge dragged before the pattern stops at its first tick', async () => {
    const note = fixtureNote({ id: 'n1', startTick: 240, lengthTicks: 480, pitch: 60 });
    const surface = open();
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [note] }) });
    });
    await edgeDrag(surface, tickX(240) + 1, -100); // 1 000 ticks earlier
    expect(sent).toEqual([
      {
        do: 'setNoteLengths',
        source: 'pattern-1',
        lengths: [{ note: 'n1', startTick: 0, lengthTicks: 720 }],
      },
    ]);
  });

  it('⛔ an END edge dragged past the start is the shortest note, not none', async () => {
    const surface = open();
    await edgeDrag(surface, tickX(480) - 1, -100); // 1 000 ticks earlier
    expect(sent).toEqual([
      { do: 'setNoteLengths', source: 'pattern-1', lengths: [{ note: 'n1', lengthTicks: 1 }] },
    ]);
  });

  it('⛔ resizing one of a selection resizes every selected note, each by its own ends', async () => {
    const early = fixtureNote({ id: 'n1', startTick: 0, lengthTicks: 480, pitch: 60 });
    const late = fixtureNote({ id: 'n2', startTick: 960, lengthTicks: 480, pitch: 60 });
    const surface = open();
    // ⚠ The view re-read after each edit is the same two notes, so the second
    // drag measures from where they were.
    after.current = emptyClip({ notes: [early, late] });
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [early, late] }), selection: ['n1', 'n2'] });
    });
    // The END edge of the first, 480 ticks later: both grow by 480.
    await edgeDrag(surface, tickX(480) - 1, 48);
    // The START edge of the second, 480 ticks earlier: each keeps its own end.
    await edgeDrag(surface, tickX(960) + 1, -48);
    expect(sent).toEqual([
      {
        do: 'setNoteLengths',
        source: 'pattern-1',
        lengths: [
          { note: 'n1', lengthTicks: 960 },
          { note: 'n2', lengthTicks: 960 },
        ],
      },
      {
        do: 'setNoteLengths',
        source: 'pattern-1',
        lengths: [
          { note: 'n1', startTick: 0, lengthTicks: 480 },
          { note: 'n2', startTick: 480, lengthTicks: 960 },
        ],
      },
    ]);
  });
});

describe('⛔ CRA15 — a diagonal move is one edit', () => {
  it('⛔ the pitch rides on the move, so one undo puts both back', async () => {
    const surface = open();
    await drag(surface, { x: tickX(240 + 960), y: rowY(62) });
    expect(sent).toEqual([
      {
        do: 'moveNotes',
        source: 'pattern-1',
        moves: [{ note: 'n1', startTick: 960, pitch: 62 }],
      },
    ]);
  });

  it('⚠ a purely vertical drag is still a transpose', async () => {
    const surface = open();
    await drag(surface, { x: tickX(240), y: rowY(62) });
    expect(sent).toEqual([
      { do: 'transposeNotes', source: 'pattern-1', pitches: [{ note: 'n1', pitch: 62 }] },
    ]);
  });
});

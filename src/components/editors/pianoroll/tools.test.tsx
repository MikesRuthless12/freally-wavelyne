/**
 * ⛔⛔ **SELECT, DRAW AND ERASE, ALL THREE ALWAYS** — TASK-437E (the owner, 2026-11-04:
 * *"the "Select, Erase, and Draw" for the notes should happen no matter what"*; his
 * answer: *all three, always*).
 *
 * Whatever tool is chosen:
 * - a left-click on empty grid draws a note the snap's length (with notes selected,
 *   the first click clears the selection instead, so a click meant to deselect never
 *   leaves a note behind; the Draw tool always draws);
 * - a left-drag on a note moves it, its edges resize it;
 * - a right-click or a right-drag erases what it crosses (Shift+right-click is kept
 *   for a note menu — the roll had none to move);
 * - Ctrl+drag draws a selection box (Shift adds).
 * The tool chooses only what a plain left-DRAG on empty grid does: draw a note as
 * long as the drag (Draw), a selection box (Select), or an erase sweep (Erase).
 *
 * ⛔ And (owner, same evening): *"the left side of a note in the piano roll has a "["
 * and the right side has a "]" cursor"* — `data-edge` from the same hit test the
 * press uses; and *"the velocity for that note should follow where the note is
 * dragged to"* — while dragged, a note and its lanes' bars are drawn where it is going.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { EditorEdit } from '../../../bindings/EditorEdit';
import type { EditorView } from '../../../bindings/EditorView';
import {
  ROLL_PIXELS_PER_TICK,
  emptyClip,
  fixtureNote,
  rowY,
  settle,
  sized,
  tickX,
} from '../../../test/editor';

const sent = vi.hoisted(() => [] as EditorEdit[]);

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

vi.mock('../../../state/commit', () => ({
  commitSeam: vi.fn((_command: string, args: { edit: EditorEdit }) => {
    sent.push(args.edit);
    return Promise.resolve(true);
  }),
}));

vi.mock('../../../state/audition', () => ({ sound: vi.fn(), silence: vi.fn() }));

const { PianoRoll } = await import('./PianoRoll');
const { resetEditorForTest, useEditor } = await import('../../../state/editor');
const { pressOf } = await import('./press');
const { previewNotes } = await import('./preview');

const NOTE = fixtureNote({ id: 'n1', startTick: 960, lengthTicks: 960, pitch: 60 });
const OTHER = fixtureNote({ id: 'n2', startTick: 2880, lengthTicks: 480, pitch: 62 });

function open(
  tool: 'select' | 'draw' | 'erase' | 'mute' | 'slice',
  selection: string[] = [],
): HTMLElement {
  const view: EditorView = emptyClip({ notes: [NOTE, OTHER] });
  act(() => {
    useEditor.setState({
      view,
      selection,
      tool,
      pixelsPerTick: ROLL_PIXELS_PER_TICK,
      scrollTicks: 0,
      scrollY: 0,
      snap: 'quarter',
      folded: false,
    });
  });
  render(<PianoRoll />);
  return sized(screen.getByTestId('pianoroll-canvas'));
}

async function press(
  surface: HTMLElement,
  from: { x: number; y: number },
  to: { x: number; y: number } = from,
  keys: { button?: number; ctrlKey?: boolean; shiftKey?: boolean } = {},
): Promise<void> {
  const button = keys.button ?? 0;
  fireEvent.pointerDown(surface, { ...keys, button, clientX: from.x, clientY: from.y });
  fireEvent.pointerMove(surface, { ...keys, button, clientX: to.x, clientY: to.y });
  await settle(() => {
    fireEvent.pointerUp(surface, { ...keys, button, clientX: to.x, clientY: to.y });
  });
}

const EMPTY = { x: tickX(5_000), y: rowY(64) };

beforeEach(() => {
  sent.length = 0;
  resetEditorForTest();
});

describe('⛔ what a press means: every tool × every button', () => {
  it('reads the table the owner asked for', () => {
    const plain = { mod: false, shift: false };
    for (const tool of ['select', 'draw', 'erase'] as const) {
      expect(pressOf(tool, true, 0, plain).kind, tool).toBe(
        tool === 'erase' ? 'erase-note' : 'grab',
      );
      expect(pressOf(tool, true, 2, plain).kind, tool).toBe('sweep');
      expect(pressOf(tool, false, 2, plain).kind, tool).toBe('sweep');
      expect(pressOf(tool, false, 0, { mod: true, shift: false }).kind, tool).toBe('box');
      expect(pressOf(tool, true, 2, { mod: false, shift: true }).kind, tool).toBe('none');
    }
    expect(pressOf('select', false, 0, plain)).toEqual({ kind: 'empty', drag: 'box' });
    expect(pressOf('draw', false, 0, plain)).toEqual({ kind: 'empty', drag: 'draw' });
    expect(pressOf('erase', false, 0, plain)).toEqual({ kind: 'empty', drag: 'sweep' });
  });
});

describe('⛔ all three, always — driven on the roll', () => {
  for (const tool of ['select', 'draw', 'erase'] as const) {
    it(`${tool}: a left-click on empty grid draws a note the snap's length`, async () => {
      const surface = open(tool);
      await press(surface, EMPTY);
      expect(sent).toHaveLength(1);
      expect(sent[0]).toMatchObject({ do: 'addNotes', notes: [{ pitch: 64, lengthTicks: 960 }] });
    });

    it(`${tool}: a right-click on a note erases it`, async () => {
      const surface = open(tool);
      await press(surface, { x: tickX(1_400), y: rowY(60) }, undefined, { button: 2 });
      expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['n1'] }]);
    });

    it(`${tool}: a right-drag erases every note it crosses, in one edit`, async () => {
      const surface = open(tool);
      const from = { x: tickX(1_400), y: rowY(60) };
      fireEvent.pointerDown(surface, { button: 2, clientX: from.x, clientY: from.y });
      fireEvent.pointerMove(surface, { button: 2, clientX: tickX(2_000), clientY: rowY(61) });
      fireEvent.pointerMove(surface, { button: 2, clientX: tickX(3_000), clientY: rowY(62) });
      await settle(() => {
        fireEvent.pointerUp(surface, { button: 2, clientX: tickX(3_000), clientY: rowY(62) });
      });
      expect(sent).toHaveLength(1);
      expect(sent[0]).toMatchObject({ do: 'removeNotes' });
      expect([...(sent[0] as { notes: string[] }).notes].sort()).toEqual(['n1', 'n2']);
    });

    it(`${tool}: Ctrl+drag on empty grid draws a selection box`, async () => {
      const surface = open(tool);
      await press(
        surface,
        { x: tickX(0), y: rowY(72) },
        { x: tickX(4_000), y: rowY(48) },
        { ctrlKey: true },
      );
      expect(sent).toEqual([]);
      expect([...useEditor.getState().selection].sort()).toEqual(['n1', 'n2']);
    });
  }

  it('select: with notes selected, a click on empty grid clears them and draws nothing', async () => {
    const surface = open('select', ['n1']);
    await press(surface, EMPTY);
    expect(sent).toEqual([]);
    expect(useEditor.getState().selection).toEqual([]);
  });

  it('draw: a left-drag on empty grid draws one note as long as the drag', async () => {
    const surface = open('draw');
    await press(
      surface,
      { x: tickX(4_800), y: rowY(64) },
      { x: tickX(4_800 + 2_000), y: rowY(64) },
    );
    expect(sent).toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 4_800, lengthTicks: 1_920, pitch: 64, velocity: 100 }],
      },
    ]);
  });

  // ⛔ R3-5 (488.2): a click is where it was PRESSED. A release a few pixels off — under the
  // drag threshold, so still a click — drew the note on the row it was let go over.
  for (const tool of ['select', 'draw'] as const) {
    it(`${tool}: a click draws on the row it was pressed on, not the one let go over`, async () => {
      const surface = open(tool);
      const pressed = { x: tickX(4_800), y: rowY(64) + 7 };
      await press(surface, pressed, { x: pressed.x, y: pressed.y + 3 });
      expect(sent).toHaveLength(1);
      expect(sent[0]).toMatchObject({ do: 'addNotes', notes: [{ pitch: 64, startTick: 4_800 }] });
    });
  }

  it('erase: a left-drag on empty grid sweeps out what it crosses', async () => {
    const surface = open('erase');
    await press(surface, { x: tickX(500), y: rowY(60) }, { x: tickX(1_500), y: rowY(60) });
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['n1'] }]);
  });

  it('select: a left-drag on empty grid is a selection box', async () => {
    const surface = open('select');
    await press(surface, { x: tickX(0), y: rowY(72) }, { x: tickX(4_000), y: rowY(48) });
    expect(sent).toEqual([]);
    expect([...useEditor.getState().selection].sort()).toEqual(['n1', 'n2']);
  });
});

describe('⛔ a note’s edges show their brackets', () => {
  it('[ over the left edge, ] over the right, nothing over the body or empty grid', () => {
    const surface = open('select');
    fireEvent.pointerMove(surface, { clientX: tickX(965), clientY: rowY(60) });
    expect(surface.getAttribute('data-edge')).toBe('start');
    fireEvent.pointerMove(surface, { clientX: tickX(1_915), clientY: rowY(60) });
    expect(surface.getAttribute('data-edge')).toBe('end');
    fireEvent.pointerMove(surface, { clientX: tickX(1_400), clientY: rowY(60) });
    expect(surface.getAttribute('data-edge')).toBeNull();
    fireEvent.pointerMove(surface, EMPTY);
    expect(surface.getAttribute('data-edge')).toBeNull();
  });

  it('the erase tool shows no bracket: its left press on a note erases', () => {
    const surface = open('erase');
    fireEvent.pointerMove(surface, { clientX: tickX(965), clientY: rowY(60) });
    expect(surface.getAttribute('data-edge')).toBeNull();
  });

  // ⛔ R3-1 (488.2): the Mute and Slice tools' left press on a note mutes or cuts it, like
  // Erase's erases (`pressOf`), so a bracket there promised a resize the press never makes.
  for (const tool of ['mute', 'slice'] as const) {
    it(`the ${tool} tool shows no bracket either: its left press on a note is its own`, () => {
      const surface = open(tool);
      fireEvent.pointerMove(surface, { clientX: tickX(965), clientY: rowY(60) });
      expect(surface.getAttribute('data-edge')).toBeNull();
      fireEvent.pointerMove(surface, { clientX: tickX(1_915), clientY: rowY(60) });
      expect(surface.getAttribute('data-edge')).toBeNull();
    });
  }

  it('⚠ Ctrl held, a press on a note grabs under every tool — so its brackets show', () => {
    const surface = open('mute');
    fireEvent.pointerMove(surface, { ctrlKey: true, clientX: tickX(965), clientY: rowY(60) });
    expect(surface.getAttribute('data-edge')).toBe('start');
  });
});

describe('⛔ a dragged note is drawn where it is going — its velocity with it', () => {
  it('mid-drag, the preview has the note at its new start and pitch, its velocity kept', () => {
    const surface = open('select');
    fireEvent.pointerDown(surface, { button: 0, clientX: tickX(1_400), clientY: rowY(60) });
    fireEvent.pointerMove(surface, { button: 0, clientX: tickX(1_400 + 960), clientY: rowY(62) });
    const shown = previewNotes([NOTE, OTHER]);
    const moved = shown.find((note) => note.id === 'n1');
    expect(moved).toMatchObject({ startTick: 1_920, pitch: 62, velocity: NOTE.velocity });
    fireEvent.pointerUp(surface, { button: 0, clientX: tickX(1_400 + 960), clientY: rowY(62) });
    // ⚠ Released, the preview is gone: the edit draws it from the view.
    expect(previewNotes([NOTE, OTHER])).toEqual([NOTE, OTHER]);
  });

  it('mid-resize, the preview has the note at its new length', () => {
    const surface = open('select');
    fireEvent.pointerDown(surface, { button: 0, clientX: tickX(1_915), clientY: rowY(60) });
    fireEvent.pointerMove(surface, { button: 0, clientX: tickX(2_880), clientY: rowY(60) });
    expect(previewNotes([NOTE]).find((note) => note.id === 'n1')?.lengthTicks).toBe(1_920);
    fireEvent.pointerCancel(surface);
    expect(previewNotes([NOTE])).toEqual([NOTE]);
  });
});

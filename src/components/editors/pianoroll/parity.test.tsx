/**
 * ⛔⛔ **THE PIANO ROLL AT FL STUDIO'S PIANO ROLL'S BAR** — TASK-437R (the owner, 2026-11-04:
 * *"i also want to ensure that the arrangement view and piano rolls have just as many options
 * as FL Studio's arrangement view and piano rolls so that way I can be competitive within the
 * marketplace all while having a 100% free DAW"*).
 *
 * The gaps the parity table (`docs/product-roadmap.md` › TASK-437R) found, each built and held
 * here — parity of FUNCTION, never another program's look or names:
 * - **the tools**: Paint (a drag lays a note in every snap step it crosses), Mute (a press
 *   mutes or unmutes a note, a drag every note it crosses), Slice (a drag cuts the notes it
 *   crosses where it crosses them);
 * - **the keyboard**: a press on a key chooses every note of that pitch;
 * - **chords stamped**: with a stamp chosen, a click draws the chord;
 * - **colours**: sixteen, the note's MIDI channel; new notes drawn in the chosen one; the
 *   selection given it; a note drawn in its own;
 * - **the clipboard**: copy, cut, paste — every number a note carries kept;
 * - **select**: invert, a colour, the muted, the off-beat;
 * - **zoom**: fit the notes, the selection;
 * - **the event lanes**: pan and fine pitch, under the notes;
 * - **the playhead** runs through the roll;
 * - **the tools menu**: Limit, articulation (lengths), ends to the grid, one step long, levels.
 * Every edit is ONE operation — one press of undo.
 */

import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { EditorEdit } from '../../../bindings/EditorEdit';
import type { EditorNote } from '../../../bindings/EditorNote';
import type { EditorView } from '../../../bindings/EditorView';
import { emptyView } from '../../../test/arrangement';
import {
  ROLL_PIXELS_PER_TICK as PIXELS_PER_TICK,
  emptyClip,
  fixtureNote,
  rowY,
  settle,
  sized,
  tickX,
} from '../../../test/editor';

import type { RollFrame, RollPalette } from './draw';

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
const { Editor } = await import('../Editor');
const editor = await import('../../../state/editor');
const { resetEditorForTest, useEditor } = editor;
const { useArrangement } = await import('../../../state/arrangement');
const { GUTTER_WIDTH, rowOf, rowsOf, tickToX } = await import('./layout');
const { pressOf } = await import('./press');
const { paintRoll, rollPlayhead } = await import('./draw');
const { noteColour } = await import('./colours');

const NOTE = fixtureNote({ id: 'n1', startTick: 960, lengthTicks: 960, pitch: 60 });
const OTHER = fixtureNote({ id: 'n2', startTick: 2880, lengthTicks: 480, pitch: 62 });

type Tool = 'select' | 'draw' | 'paint' | 'erase' | 'mute' | 'slice';

function show(
  tool: Tool,
  notes: readonly EditorNote[] = [NOTE, OTHER],
  over: Partial<ReturnType<typeof useEditor.getState>> = {},
): HTMLElement {
  const view: EditorView = emptyClip({ notes: [...notes] });
  act(() => {
    useEditor.setState({
      view,
      selection: [],
      tool,
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      scrollY: 0,
      snap: 'quarter',
      folded: false,
      ...over,
    });
  });
  render(<PianoRoll />);
  return sized(screen.getByTestId('pianoroll-canvas'));
}

/** A press, a walk through `via`, and a release at the last point. */
async function drag(
  surface: HTMLElement,
  points: readonly { x: number; y: number }[],
  keys: { button?: number; shiftKey?: boolean } = {},
): Promise<void> {
  const button = keys.button ?? 0;
  const [first, ...rest] = points;
  if (first === undefined) return;
  fireEvent.pointerDown(surface, { ...keys, button, clientX: first.x, clientY: first.y });
  for (const point of rest) {
    fireEvent.pointerMove(surface, { ...keys, button, clientX: point.x, clientY: point.y });
  }
  const last = rest.at(-1) ?? first;
  await settle(() => {
    fireEvent.pointerUp(surface, { ...keys, button, clientX: last.x, clientY: last.y });
  });
}

beforeEach(() => {
  sent.length = 0;
  resetEditorForTest();
});

afterEach(() => {
  cleanup();
});

describe('⛔ the press table, with the new tools', () => {
  const plain = { mod: false, shift: false };
  it('Paint, Mute and Slice choose what a left press does; right still erases everywhere', () => {
    expect(pressOf('paint', false, 0, plain)).toEqual({ kind: 'empty', drag: 'paint' });
    expect(pressOf('mute', false, 0, plain)).toEqual({ kind: 'empty', drag: 'mute' });
    expect(pressOf('mute', true, 0, plain).kind).toBe('mute-note');
    expect(pressOf('slice', true, 0, plain).kind).toBe('slice');
    expect(pressOf('slice', false, 0, plain).kind).toBe('slice');
    // ⛔ TASK-437E: a left-drag on a note still moves it under Paint.
    expect(pressOf('paint', true, 0, plain).kind).toBe('grab');
    for (const tool of ['select', 'draw', 'paint', 'erase', 'mute', 'slice'] as const) {
      expect(pressOf(tool, true, 2, plain).kind, tool).toBe('sweep');
      expect(pressOf(tool, false, 0, { mod: true, shift: false }).kind, tool).toBe('box');
      // ⛔ The keyboard down the left: a press there chooses a pitch, never draws.
      expect(pressOf(tool, false, 0, plain, true).kind, tool).toBe('keys');
    }
  });
});

describe('⛔ Paint: a drag lays a note in every snap step it crosses, as one edit', () => {
  it('paints along the drag, each the snap long', async () => {
    const surface = show('paint');
    await drag(surface, [
      { x: tickX(4_000), y: rowY(64) },
      { x: tickX(5_500), y: rowY(64) },
      { x: tickX(7_000), y: rowY(64) },
    ]);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ do: 'addNotes', source: 'pattern-1' });
    const notes = (
      sent[0] as { notes: { startTick: number; lengthTicks: number; pitch: number }[] }
    ).notes;
    expect(notes.map((note) => note.startTick)).toEqual([3_840, 4_800, 5_760, 6_720]);
    expect(notes.every((note) => note.lengthTicks === 960 && note.pitch === 64)).toBe(true);
  });

  it('a click paints one note', async () => {
    const surface = show('paint');
    await drag(surface, [{ x: tickX(4_000), y: rowY(64) }]);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ do: 'addNotes', notes: [{ startTick: 3_840, pitch: 64 }] });
  });

  it('⛔ in the chosen colour, every number kept: placed whole', async () => {
    const surface = show('paint', [NOTE, OTHER], { colour: 3 });
    await drag(surface, [{ x: tickX(4_000), y: rowY(64) }]);
    expect(sent).toEqual([
      {
        do: 'placeNotes',
        source: 'pattern-1',
        notes: [
          {
            startTick: 3_840,
            lengthTicks: 960,
            pitch: 64,
            velocity: 100,
            chance: 100,
            velocityDeviation: 0,
            pan: 0,
            fine: 0,
            colour: 3,
          },
        ],
      },
    ]);
  });
});

describe('⛔ Mute: a press mutes a note (or unmutes it), a drag what it crosses', () => {
  it('mutes the pressed note', async () => {
    const surface = show('mute');
    await drag(surface, [{ x: tickX(1_400), y: rowY(60) }]);
    expect(sent).toEqual([
      { do: 'setChances', source: 'pattern-1', chances: [{ note: 'n1', chance: 0 }] },
    ]);
  });

  it('unmutes a muted one', async () => {
    const surface = show('mute', [{ ...NOTE, chance: 0 }, OTHER]);
    await drag(surface, [{ x: tickX(1_400), y: rowY(60) }]);
    expect(sent).toEqual([
      { do: 'setChances', source: 'pattern-1', chances: [{ note: 'n1', chance: 100 }] },
    ]);
  });

  it('a press on a chosen note mutes the whole choice, in one edit', async () => {
    const surface = show('mute', [NOTE, OTHER], { selection: ['n1', 'n2'] });
    await drag(surface, [{ x: tickX(1_400), y: rowY(60) }]);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ do: 'setChances' });
    const chances = (sent[0] as { chances: { note: string; chance: number }[] }).chances;
    expect(chances.map((each) => each.note).sort()).toEqual(['n1', 'n2']);
    expect(chances.every((each) => each.chance === 0)).toBe(true);
  });

  it('a drag from empty grid mutes every note it crosses', async () => {
    const surface = show('mute');
    await drag(surface, [
      { x: tickX(500), y: rowY(60) },
      { x: tickX(1_900), y: rowY(60) },
      { x: tickX(3_000), y: rowY(62) },
    ]);
    expect(sent).toHaveLength(1);
    const chances = (sent[0] as { chances: { note: string; chance: number }[] }).chances;
    expect(chances.map((each) => each.note).sort()).toEqual(['n1', 'n2']);
  });

  it('⛔ a muted note is drawn hollow, in its colour', () => {
    const { ctx, calls } = recorder();
    paintRoll(ctx, paintFrame({ notes: [{ ...NOTE, chance: 0 }] }));
    const noteX = GUTTER_WIDTH + tickToX(NOTE.startTick, LAYOUT);
    const outline = calls.find(
      (call) => call.op === 'strokeRect' && Math.abs(Number(call.args[0]) - noteX) < 1,
    );
    expect(outline, 'a muted note has no outline').toBeDefined();
    expect(outline?.strokeStyle).toBe('primary');
    const fill = calls.find(
      (call) => call.op === 'fillRect' && call.args[0] === noteX && call.fillStyle === 'primary',
    );
    expect(fill?.alpha ?? 1, 'a muted note is filled as if it played').toBeLessThan(0.3);
  });
});

describe('⛔ Slice: a drag cuts each note it crosses where it crosses, as one edit', () => {
  it('cuts the note under the line at the snapped tick', async () => {
    const surface = show('slice', [NOTE, OTHER], { snap: 'eighth' });
    await drag(surface, [
      { x: tickX(1_400), y: rowY(62) },
      { x: tickX(1_400), y: rowY(59) },
    ]);
    expect(sent).toEqual([
      { do: 'sliceNotes', source: 'pattern-1', cuts: [{ note: 'n1', atTick: 1_440 }] },
    ]);
  });

  it('a click on a note cuts it there', async () => {
    const surface = show('slice', [NOTE, OTHER], { snap: 'eighth' });
    await drag(surface, [{ x: tickX(1_500), y: rowY(60) }]);
    expect(sent).toEqual([
      { do: 'sliceNotes', source: 'pattern-1', cuts: [{ note: 'n1', atTick: 1_440 }] },
    ]);
  });

  it('a click on empty grid still draws (TASK-437E)', async () => {
    const surface = show('slice');
    await drag(surface, [{ x: tickX(5_000), y: rowY(64) }]);
    expect(sent[0]).toMatchObject({ do: 'addNotes' });
  });
});

describe('⛔ the keyboard down the left chooses a pitch', () => {
  it('a press on a key chooses every note of it, and draws nothing', async () => {
    const surface = show('draw');
    await drag(surface, [{ x: 10, y: rowY(60) }]);
    expect(sent).toEqual([]);
    expect(useEditor.getState().selection).toEqual(['n1']);
    await drag(surface, [{ x: 10, y: rowY(62) }], { shiftKey: true });
    expect([...useEditor.getState().selection].sort()).toEqual(['n1', 'n2']);
  });
});

describe('⛔ chords stamped: with a stamp chosen, a click draws the chord', () => {
  it('a minor triad on the clicked pitch, one edit', async () => {
    const surface = show('draw', [NOTE, OTHER], { stamp: 'minor' });
    await drag(surface, [{ x: tickX(5_000), y: rowY(64) }]);
    expect(sent).toHaveLength(1);
    const notes = (sent[0] as { notes: { pitch: number; startTick: number }[] }).notes;
    expect(notes.map((note) => note.pitch)).toEqual([64, 67, 71]);
    expect(new Set(notes.map((note) => note.startTick)).size).toBe(1);
  });
});

describe('⛔ the clipboard: copy, cut and paste, every number kept', () => {
  const RICH = fixtureNote({
    id: 'n1',
    startTick: 960,
    lengthTicks: 480,
    pitch: 60,
    velocity: 90,
    chance: 40,
    velocityDeviation: 6,
    pan: -20,
    fine: 7,
    colour: 2,
  });

  it('pastes at the first bar on screen, offsets kept', async () => {
    show('select', [RICH, OTHER], { selection: ['n1'], scrollTicks: 4_000 });
    editor.copySelection();
    await settle(() => editor.pasteNotes());
    expect(sent).toEqual([
      {
        do: 'placeNotes',
        source: 'pattern-1',
        notes: [
          {
            startTick: 7_680 + 960,
            lengthTicks: 480,
            pitch: 60,
            velocity: 90,
            chance: 40,
            velocityDeviation: 6,
            pan: -20,
            fine: 7,
            colour: 2,
          },
        ],
      },
    ]);
  });

  it('cut copies, then removes in one edit', async () => {
    show('select', [RICH, OTHER], { selection: ['n1'] });
    await settle(() => editor.cutSelection());
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['n1'] }]);
    expect(useEditor.getState().clipboard).toHaveLength(1);
  });

  it('nothing on the clipboard pastes nothing', async () => {
    show('select');
    await settle(() => editor.pasteNotes());
    expect(sent).toEqual([]);
  });
});

describe('⛔ colours, mute and choosing — the Edit menu', () => {
  it('gives the choice the chosen colour, in one edit', async () => {
    show('select', [NOTE, OTHER], { selection: ['n1'], colour: 4 });
    await settle(() => editor.colourSelection());
    expect(sent).toEqual([
      {
        do: 'setNoteValues',
        source: 'pattern-1',
        field: 'colour',
        values: [{ note: 'n1', value: 4 }],
      },
    ]);
  });

  it('mutes the choice, and unmutes it when all of it is muted', async () => {
    show('select', [NOTE, OTHER], { selection: ['n1', 'n2'] });
    await settle(() => editor.toggleMute());
    expect((sent[0] as { chances: { chance: number }[] }).chances.map((c) => c.chance)).toEqual([
      0, 0,
    ]);
    sent.length = 0;
    cleanup();
    show(
      'select',
      [
        { ...NOTE, chance: 0 },
        { ...OTHER, chance: 0 },
      ],
      { selection: ['n1', 'n2'] },
    );
    await settle(() => editor.toggleMute());
    expect((sent[0] as { chances: { chance: number }[] }).chances.map((c) => c.chance)).toEqual([
      100, 100,
    ]);
  });

  it('chooses: the inverse, a colour, the muted, the off-beat', () => {
    const offbeat = fixtureNote({ id: 'n3', startTick: 1_200, lengthTicks: 240, pitch: 64 });
    show('select', [NOTE, { ...OTHER, chance: 0, colour: 5 }, offbeat], { selection: ['n1'] });
    editor.selectWhere('invert');
    expect([...useEditor.getState().selection].sort()).toEqual(['n2', 'n3']);
    act(() => {
      useEditor.setState({ colour: 5 });
    });
    editor.selectWhere('colour');
    expect(useEditor.getState().selection).toEqual(['n2']);
    editor.selectWhere('muted');
    expect(useEditor.getState().selection).toEqual(['n2']);
    editor.selectWhere('offbeat');
    expect(useEditor.getState().selection).toEqual(['n3']);
  });
});

describe('⛔ zoom: the notes, or the choice, fitted to the roll', () => {
  it('fits every note on screen', () => {
    show('select', [NOTE, { ...OTHER, startTick: 30_000 }]);
    editor.setRollSurface(1_000, 400);
    editor.zoomToNotes('all');
    const { scrollTicks, pixelsPerTick } = useEditor.getState();
    const x = (tick: number): number => tickToX(tick, { scrollTicks, pixelsPerTick });
    expect(x(NOTE.startTick)).toBeGreaterThanOrEqual(0);
    expect(x(30_000 + OTHER.lengthTicks)).toBeLessThanOrEqual(1_000 - GUTTER_WIDTH);
    // ⚠ Pitches too: both rows inside the height.
    const { rowHeight, scrollY } = useEditor.getState();
    const rows = rowsOf({ root: 0, kind: 'major' }, false);
    for (const pitch of [60, 62]) {
      const y = rowOf(pitch, rows) * rowHeight - scrollY;
      expect(y, String(pitch)).toBeGreaterThanOrEqual(0);
      expect(y + rowHeight, String(pitch)).toBeLessThanOrEqual(400);
    }
  });

  it('fits the choice only', () => {
    show('select', [NOTE, { ...OTHER, startTick: 30_000 }], { selection: ['n1'] });
    editor.setRollSurface(1_000, 400);
    editor.zoomToNotes('selection');
    const { scrollTicks, pixelsPerTick } = useEditor.getState();
    // ⚠ The one note fills most of the width.
    expect(NOTE.lengthTicks * pixelsPerTick).toBeGreaterThan((1_000 - GUTTER_WIDTH) * 0.5);
    expect(scrollTicks).toBeLessThanOrEqual(NOTE.startTick);
  });
});

describe('⛔ the playhead runs through the roll', () => {
  const view = emptyClip({ clipStartTick: 3_840, windowStartTick: 0, windowLengthTicks: 3_840 });

  it('at the source tick the song is at, over the open clip', () => {
    expect(rollPlayhead(view, 4_000)).toBe(160);
    expect(rollPlayhead(view, 1_000)).toBeNull();
    expect(rollPlayhead(view, 3_840 * 3)).toBeNull();
    // ⚠ A repeating clip comes round again.
    expect(rollPlayhead({ ...view, looping: true }, 3_840 * 2 + 100)).toBe(100);
    // ⚠ A Pattern Rack row's part is on no timeline.
    expect(rollPlayhead({ ...view, clip: null }, 4_000)).toBeNull();
  });

  it('is drawn: a line of the signal colour across the roll', () => {
    const { ctx, calls } = recorder();
    paintRoll(ctx, paintFrame({ playheadTick: 1_000 }));
    const x = Math.round(GUTTER_WIDTH + 1_000 * LAYOUT.pixelsPerTick);
    expect(
      calls.some(
        (call) =>
          call.op === 'fillRect' &&
          call.args[0] === x &&
          call.args[2] === 1 &&
          call.fillStyle === 'signal',
      ),
    ).toBe(true);
  });
});

describe('⛔ colours: a note drawn in its own', () => {
  it('a note of colour 3 is filled with the third colour', () => {
    const { ctx, calls } = recorder();
    paintRoll(ctx, paintFrame({ notes: [{ ...NOTE, colour: 3 }] }));
    const noteX = GUTTER_WIDTH + tickToX(NOTE.startTick, LAYOUT);
    expect(
      calls.some(
        (call) => call.op === 'fillRect' && call.args[0] === noteX && call.fillStyle === 'colour3',
      ),
    ).toBe(true);
  });

  it('the sixteen are sixteen different colours in each theme, the first the palette’s', () => {
    for (const theme of ['dark', 'light'] as const) {
      expect(noteColour(0, theme)).toBeNull();
      const all = Array.from({ length: 15 }, (_, at) => noteColour(at + 1, theme));
      expect(all.every((each) => each !== null && !each.startsWith('#'))).toBe(true);
      expect(new Set(all).size, theme).toBe(15);
    }
    // ⚠ The light theme's are darker: one table, two grounds.
    expect(noteColour(3, 'light')).not.toBe(noteColour(3, 'dark'));
  });
});

describe('⛔ a note carries its name where there is room (FL Studio’s note labels)', () => {
  const ROOMY = { ...LAYOUT, rowHeight: 18, scrollY: 67 * 18 - 100 };

  it('names a note wide and tall enough, and never a narrow one', () => {
    const { ctx, calls } = recorder();
    const narrow = fixtureNote({ id: 'n9', startTick: 3_000, lengthTicks: 60, pitch: 62 });
    paintRoll(ctx, paintFrame({ layout: ROOMY, notes: [NOTE, narrow] }));
    const names = calls.filter((call) => call.op === 'fillText' && Number(call.args[1]) > 44);
    expect(names.map((call) => call.args[0])).toEqual(['C4']);
  });

  it('and none at a row too short to read', () => {
    const { ctx, calls } = recorder();
    paintRoll(ctx, paintFrame({ notes: [NOTE] }));
    expect(calls.filter((call) => call.op === 'fillText' && Number(call.args[1]) > 44)).toEqual([]);
  });
});

describe('⛔ the pan and fine-pitch lanes', () => {
  const lane = (testId: string): HTMLElement => sized(screen.getByTestId(testId), 100);

  it('draw a note’s pan, left at the bottom and right at the top, as one edit', async () => {
    act(() => {
      useEditor.setState({
        view: emptyClip({ notes: [NOTE] }),
        panLane: true,
        fineLane: true,
        pixelsPerTick: PIXELS_PER_TICK,
        scrollTicks: 0,
      });
    });
    render(<Editor />);
    const pan = lane('roll-pan-lane');
    fireEvent.pointerDown(pan, { clientX: tickX(960) + 1, clientY: 0 });
    await settle(() => {
      fireEvent.pointerUp(pan, { clientX: tickX(960) + 1, clientY: 0 });
    });
    expect(sent).toEqual([
      {
        do: 'setNoteValues',
        source: 'pattern-1',
        field: 'pan',
        values: [{ note: 'n1', value: 100 }],
      },
    ]);
    sent.length = 0;
    const fine = lane('roll-fine-lane');
    fireEvent.pointerDown(fine, { clientX: tickX(960) + 1, clientY: 100 });
    await settle(() => {
      fireEvent.pointerUp(fine, { clientX: tickX(960) + 1, clientY: 100 });
    });
    expect(sent).toEqual([
      {
        do: 'setNoteValues',
        source: 'pattern-1',
        field: 'fine',
        values: [{ note: 'n1', value: -100 }],
      },
    ]);
  });
});

describe('⛔ the toolbar carries them, each a small icon with its tooltip', () => {
  const NAMES = ['Paint', 'Mute', 'Slice', 'Edit', 'Zoom', 'More tools', 'Colour', 'Stamp'];

  it('every new control is there, named', () => {
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [NOTE] }) });
    });
    render(<Editor />);
    const bar = screen.getByRole('toolbar');
    for (const name of NAMES) {
      const control = bar.querySelector(`[aria-label^="${name}"]`);
      expect(control, `${name} is missing from the toolbar`).not.toBeNull();
      expect(control?.getAttribute('data-tip'), `${name} has no tooltip`).toContain(name);
    }
  });

  it('the tools menu runs Limit, the lengths and the levels, each one edit', async () => {
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [NOTE] }), snap: 'quarter' });
    });
    render(<Editor />);
    const run = async (item: string): Promise<EditorEdit | undefined> => {
      sent.length = 0;
      fireEvent.click(screen.getByTestId('roll-more'));
      await settle(() => {
        fireEvent.click(screen.getByTestId(`roll-more-${item}`));
      });
      return sent[0];
    };
    expect(await run('limit-48')).toMatchObject({
      do: 'transform',
      transform: { do: 'limit', low: 48, high: 71 },
    });
    expect(await run('lengths-50')).toMatchObject({
      transform: { do: 'scaleLengths', percent: 50 },
    });
    expect(await run('ends')).toMatchObject({ transform: { do: 'quantizeEnds', grid: 960 } });
    expect(await run('one-step')).toMatchObject({ transform: { do: 'fixLengths', ticks: 960 } });
    expect(await run('levels-80')).toMatchObject({
      transform: { do: 'scaleVelocities', percent: 80, offset: 0 },
    });
    // ⛔ The quantizer's dial (FL Studio's strength and swing), at the two a producer reaches for.
    expect(await run('quantize-half')).toMatchObject({
      transform: { do: 'quantize', grid: 960, strength: 0.5, swing: 0 },
    });
    expect(await run('quantize-swing')).toMatchObject({
      transform: { do: 'quantize', grid: 960, strength: 1, swing: 0.5 },
    });
  });

  // ⛔⛔ C10 (488.2): the menu's quantizers ask for the grid the roll DRAWS — the snap's step
  // counted from each bar (0 under the bar snap: the bars alone) and the song tick the clip puts
  // the pattern's 0 at — or they land notes between its lines in a clip off the step.
  it('⛔ C10: its quantizers carry the drawn grid, in a 3/4 song with the clip on beat 2', async () => {
    act(() => {
      useArrangement.setState({
        clips: [
          {
            id: 'clip-1',
            trackId: 'track-1',
            startTick: 960,
            lengthTicks: 3_840,
            contentOffsetTicks: 0,
            name: 'Verse',
            color: null,
            muted: false,
            gainDb: 0,
            loopEnabled: false,
            fadeInTicks: 0,
            fadeOutTicks: 0,
            content: 'midi',
            sourceId: 'pattern-1',
            transposeSemis: 0,
            placements: 1,
            takeLane: 0,
          },
        ],
        view: emptyView({ timeSigMap: [{ tick: 0, numerator: 3, denominator: 4 }] }),
      } as never);
      useEditor.setState({ view: emptyClip({ notes: [NOTE] }), snap: 'half' });
    });
    try {
      render(<Editor />);
      const run = async (item: string): Promise<EditorEdit | undefined> => {
        sent.length = 0;
        fireEvent.click(screen.getByTestId('roll-more'));
        await settle(() => {
          fireEvent.click(screen.getByTestId(`roll-more-${item}`));
        });
        return sent[0];
      };
      expect(await run('quantize-half')).toMatchObject({
        transform: { do: 'quantize', grid: 1_920, offset: 960, strength: 0.5 },
      });
      expect(await run('quantize-swing')).toMatchObject({
        transform: { do: 'quantize', grid: 1_920, offset: 960, swing: 0.5 },
      });
      expect(await run('ends')).toMatchObject({
        transform: { do: 'quantizeEnds', grid: 1_920, offset: 960 },
      });
      act(() => {
        useEditor.setState({ snap: 'bar' });
      });
      expect(await run('quantize-half')).toMatchObject({
        transform: { do: 'quantize', grid: 0, offset: 960 },
      });
      expect(await run('ends')).toMatchObject({
        transform: { do: 'quantizeEnds', grid: 0, offset: 960 },
      });
    } finally {
      act(() => {
        useArrangement.setState({ clips: [], view: undefined } as never);
      });
    }
  });
});

describe('⛔ rotate: the chosen notes a step along, wrapping inside their bars', () => {
  it('right, and the last step comes round to the first', async () => {
    show('select', [
      fixtureNote({ id: 'a', startTick: 0, lengthTicks: 480, pitch: 60 }),
      fixtureNote({ id: 'b', startTick: 2_880, lengthTicks: 480, pitch: 62 }),
    ]);
    await settle(() => editor.rotateNotes(1));
    expect(sent).toEqual([
      {
        do: 'moveNotes',
        source: 'pattern-1',
        moves: [
          { note: 'a', startTick: 960 },
          { note: 'b', startTick: 0 },
        ],
      },
    ]);
  });

  it('left, the first comes round to the end', async () => {
    show('select', [fixtureNote({ id: 'a', startTick: 0, lengthTicks: 480, pitch: 60 })]);
    await settle(() => editor.rotateNotes(-1));
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'a', startTick: 2_880 }] },
    ]);
  });
});

// ── A canvas that records rather than draws (see `ghosts.test.ts`). ───────────────────────

interface Call {
  readonly op: string;
  readonly args: readonly unknown[];
  readonly fillStyle: string;
  readonly strokeStyle: string;
  readonly alpha: number;
}

function recorder(): { ctx: CanvasRenderingContext2D; calls: Call[] } {
  const calls: Call[] = [];
  const state = { fillStyle: '', strokeStyle: '', globalAlpha: 1 };
  const record =
    (op: string) =>
    (...args: unknown[]): void => {
      calls.push({
        op,
        args,
        fillStyle: String(state.fillStyle),
        strokeStyle: String(state.strokeStyle),
        alpha: state.globalAlpha,
      });
    };
  const stack: (typeof state)[] = [];
  const ctx = {
    get fillStyle() {
      return state.fillStyle;
    },
    set fillStyle(value: string) {
      state.fillStyle = value;
    },
    get strokeStyle() {
      return state.strokeStyle;
    },
    set strokeStyle(value: string) {
      state.strokeStyle = value;
    },
    get globalAlpha() {
      return state.globalAlpha;
    },
    set globalAlpha(value: number) {
      state.globalAlpha = value;
    },
    lineWidth: 1,
    font: '',
    textBaseline: 'middle',
    save: () => {
      stack.push({ ...state });
    },
    restore: () => {
      Object.assign(state, stack.pop() ?? state);
    },
    clearRect: record('clearRect'),
    fillRect: record('fillRect'),
    strokeRect: record('strokeRect'),
    fillText: record('fillText'),
    beginPath: record('beginPath'),
    moveTo: record('moveTo'),
    lineTo: record('lineTo'),
    stroke: record('stroke'),
    setLineDash: () => undefined,
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

const LAYOUT = {
  rows: rowsOf({ root: 0, kind: 'major' }, false),
  rowHeight: 10,
  scrollY: 600,
  scrollTicks: 0,
  pixelsPerTick: 0.1,
};

function paintFrame(over: Partial<RollFrame> = {}): RollFrame {
  return {
    layout: LAYOUT,
    palette: {
      surface: 'surface',
      surface2: 'surface2',
      border: 'border',
      text: 'text',
      textMuted: 'textMuted',
      primary: 'primary',
      signal: 'signal',
      bg: 'bg',
    } as unknown as RollPalette,
    width: 800,
    height: 400,
    notes: [],
    ghosts: [],
    selection: new Set(),
    scale: { root: 0, kind: 'major' },
    lengthTicks: 3_840,
    ppq: 960,
    gridTicks: 240,
    marquee: null,
    windowStartTick: 0,
    windowLengthTicks: 3_840,
    signatures: [{ tick: 0, numerator: 4, denominator: 4 }],
    offset: 0,
    grid: {
      ground: 'ground',
      bar: 'gridBar',
      beat: 'gridBeat',
      step: 'gridStep',
      shade: 'shade',
      colours: Array.from({ length: 16 }, (_, at) =>
        at === 0 ? 'primary' : `colour${String(at)}`,
      ),
    },
    ...over,
  };
}

/**
 * ⛔ **The drum grid** — TASK-057, FR-021.
 *
 * ⚠ Two halves: the geometry, which is arithmetic, and the panel, which is what
 * a producer actually presses. Trap 8 says the second is the one that matters.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// ⚠ The real catalogue: a voice's name is asserted, and a stub answering with
// the key would make that assertion vacuous.
import '../../../i18n';

import type { EditorView } from '../../../bindings/EditorView';
import { callBackendResult } from '../../../lib/backend';
import { DrumGrid } from './DrumGrid';
import {
  GM_NAMES,
  boxOf,
  cellKey,
  hitsByCell,
  laneName,
  rackVoices,
  rawFor,
  rowsOf,
  sounding,
  stepTick,
  swingLate,
  swungStepTick,
  velocityAt,
} from './layout';
import { resetEditorForTest, useEditor } from '../../../state/editor';

import { emptyClip, fixtureNote } from '../../../test/editor';

const sent: unknown[] = [];

vi.mock('../../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'editor_edit') sent.push(args.edit);
    // ⚠ Answered with nothing, so the store does not re-read the view and
    // replace the one this test set up. What is asserted is what was SENT.
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

const PPQ = 960;

function open(over: Partial<EditorView> = {}): void {
  useEditor.setState({
    view: {
      ...emptyClip({
        clip: 'clip-1',
        sourceId: 'pattern-1',
        name: 'Beat',
        lengthTicks: PPQ * 4,
        windowLengthTicks: PPQ * 4,
        ppq: PPQ,
        notes: [],
        track: 'track-1',
        drumKit: true,
        drumLanes: [],
      }),
      ...over,
    },
    selection: [],
    problem: undefined,
    snap: 'sixteenth',
    folded: true,
  });
}

// ⚠ **The shared fixture**, given this file's positional shape — see
// `src/test/editor.ts`.
function note(id: string, startTick: number, pitch: number, velocity = 100) {
  return fixtureNote({ id, startTick, lengthTicks: 240, pitch, velocity });
}

describe("the grid's geometry", () => {
  it('⛔ shows only the voices in use, highest first', () => {
    // ⛔ FR-021's *note folding*, carried from TASK-055. A grid of 128 empty
    // rows is one a producer has to scroll through to find their four.
    const rows = rowsOf([note('a', 0, 36), note('b', 480, 42)], [], true);
    expect(rows.map((row) => row.pitch)).toEqual([42, 36]);
  });

  it('⛔ keeps a muted voice on screen even with no notes in it', () => {
    // ⛔ Otherwise muting a voice makes the control that unmutes it disappear.
    const rows = rowsOf(
      [],
      [{ pitch: 42, name: '', muted: true, chokeGroup: null, soloed: false }],
      true,
    );
    expect(rows.map((row) => row.pitch)).toEqual([42]);
  });

  it('shows the whole drum range when it is not folded', () => {
    const rows = rowsOf([], [], false);
    expect(rows.length).toBe(Object.keys(GM_NAMES).length);
  });

  it("names a voice by the producer's name, then by the kit's, then by its number", () => {
    expect(
      laneName(36, { pitch: 36, name: 'Thump', muted: false, chokeGroup: null, soloed: false }),
    ).toBe('Thump');
    expect(
      laneName(36, { pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }),
    ).toBe('Kick');
    expect(laneName(36, undefined)).toBe('Kick');
    expect(laneName(99, undefined)).toBe('#99');
  });

  it('⛔ finds a note by the step it STARTS in, and only that one', () => {
    // ⛔ A note longer than a step belongs to the step it began in. Otherwise
    // one hit lights four cells and clearing any of them deletes it.
    const long = { ...note('a', 0, 36), lengthTicks: PPQ * 2 };
    const cells = hitsByCell([long], 240, 16, 0, PPQ);
    expect(cells.get(cellKey(36, 0))?.note.id).toBe('a');
    expect(cells.get(cellKey(36, 1))).toBeUndefined();
    expect(cells.get(cellKey(42, 0))).toBeUndefined();
  });

  it('⚠ gives a cell two notes start in to the FIRST of them', () => {
    const cells = hitsByCell([note('a', 0, 36), note('b', 120, 36)], 240, 16, 0, PPQ);
    expect(cells.get(cellKey(36, 0))?.note.id).toBe('a');
  });

  it('places a step where the step begins', () => {
    expect(stepTick(0, 240)).toBe(0);
    expect(stepTick(4, 240)).toBe(960);
  });

  // ⛔ R5C-7, M3's closeout round five (2026-10-31). ▶ The core kit was given
  // only to a row with nothing in it, so the first kick placed in the rack took
  // the snare and both hats away with it — the rows a producer was about to
  // click next.
  it('⛔⛔ a kit row with no drum machine keeps kick, snare and both hats once a step is placed', () => {
    expect(rackVoices([], [], null).map((voice) => voice.pitch)).toEqual([46, 42, 38, 36]);
    const kicked = rackVoices([note('k', 0, 36)], [], null).map((voice) => voice.pitch);
    expect(kicked, '⛔⛔ the snare and hat rows vanished after the first kick').toEqual([
      46, 42, 38, 36,
    ]);
    // ⚠ A sound outside the core kit is a row beside it, never in place of it.
    const clapped = rackVoices([note('c', 0, 39)], [], null).map((voice) => voice.pitch);
    expect(clapped).toEqual([46, 42, 39, 38, 36]);
  });
});

describe('the drum grid', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('draws a row per voice in use, named', () => {
    open({ notes: [note('a', 0, 36)] });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-row-36')).toBeInTheDocument();
    expect(screen.getByTestId('drum-row-36').textContent).toContain('Kick');
  });

  it('⛔ places a hit when an empty step is pressed', () => {
    // ⛔ Trap 8. The notes, the operation and the undo are all built; this is
    // the only assertion that a producer can put a kick on beat one.
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
    // ⛔ TASK-387B: a press is the start of a paint, drawn at once and sent
    // when the button comes up — so a click and a drag are each ONE edit.
    expect(sent, 'the paint was sent before the button came up').toEqual([]);
    expect(screen.getByTestId('drum-cell-36-0').dataset.on).toBe('true');
    fireEvent.pointerUp(window);
    expect(sent).toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 0, lengthTicks: 240, pitch: 36, velocity: 100 }],
      },
    ]);
  });

  it('⛔ clears the hit when a filled step is pressed', () => {
    open({ notes: [note('kick-1', 0, 36)] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
    expect(sent).toEqual([]);
    expect(screen.getByTestId('drum-cell-36-0').dataset.on).toBe('false');
    fireEvent.pointerUp(window);
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['kick-1'] }]);
  });

  /**
   * ⛔⛔ **THE SWEEP, DRIVEN BY THE EVENTS A BROWSER ACTUALLY SENDS** — CRA5.
   *
   * ▶ These used to call `fireEvent.pointerEnter` on each cell, which no
   * browser sends while a pointer is CAPTURED — and every cell captured the
   * pointer on its press. So in Chromium and WebView2 the sweep was dead: the
   * other cells never heard the pointer arrive, and the only test of it was
   * green because it dispatched an event the real app never receives.
   *
   * ⚠ **So a move is dispatched to the cell the press landed on**, as a
   * captured pointer (or a touch, which captures implicitly) delivers it, with
   * the coordinates of the cell it is really over — and the grid has to work
   * out which cell that is. `elementFromPoint` is jsdom's missing half, stubbed
   * to lay the row out at 20 px a step.
   */
  const STEP_PX = 20;

  function layRowOut(pitch: number): () => void {
    const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
    Object.defineProperty(document, 'elementFromPoint', {
      configurable: true,
      value: (x: number) => screen.queryByTestId(`drum-cell-${pitch}-${Math.floor(x / STEP_PX)}`),
    });
    return () => {
      if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
      else Object.defineProperty(document, 'elementFromPoint', had);
    };
  }

  /** A pointer over step `index`, delivered to `target`. */
  function over(target: HTMLElement, index: number): void {
    fireEvent.pointerMove(target, { clientX: index * STEP_PX + STEP_PX / 2, clientY: 5 });
  }

  it('⛔ a sweep fills, decided by the FIRST cell', () => {
    // ⛔ A drag that toggled every cell it passed would leave a half-filled row
    // exactly as it was. The first cell decides, and the rest follow.
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    const restore = layRowOut(36);
    try {
      const pressed = screen.getByTestId('drum-cell-36-0');
      fireEvent.pointerDown(pressed, { button: 0, clientX: STEP_PX / 2, clientY: 5 });
      over(pressed, 1);
      over(pressed, 2);
      fireEvent.pointerUp(window);
      // ⛔⛔ TASK-387B: **ONE edit for the whole drag, one press of undo** — it
      // was an `addNotes` per cell, three presses of undo for one gesture.
      expect(sent, 'a drag across three steps was not ONE edit').toHaveLength(1);
      const [painted] = sent as { do: string; notes: { startTick: number }[] }[];
      expect(painted?.do).toBe('addNotes');
      expect(painted?.notes.map((each) => each.startTick)).toEqual([0, 240, 480]);
    } finally {
      restore();
    }
  });

  it('⛔ a sweep also follows a pointer delivered to the cell it is over', () => {
    // ⚠ The uncaptured mouse: the move arrives at the cell under the pointer.
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    const restore = layRowOut(36);
    try {
      fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), {
        button: 0,
        clientX: STEP_PX / 2,
        clientY: 5,
      });
      over(screen.getByTestId('drum-cell-36-3'), 3);
      fireEvent.pointerUp(window);
      expect(sent).toHaveLength(1);
      expect((sent[0] as { notes: unknown[] }).notes).toHaveLength(2);
    } finally {
      restore();
    }
  });

  it('a sweep touches each cell once, however many times the pointer crosses it', () => {
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    const restore = layRowOut(36);
    try {
      const pressed = screen.getByTestId('drum-cell-36-0');
      fireEvent.pointerDown(pressed, { button: 0, clientX: STEP_PX / 2, clientY: 5 });
      over(pressed, 1);
      over(pressed, 1);
      over(pressed, 0);
      fireEvent.pointerUp(window);
      expect(sent).toHaveLength(1);
      expect((sent[0] as { notes: unknown[] }).notes).toHaveLength(2);
    } finally {
      restore();
    }
  });

  it('⛔ the sweep ends on release — anywhere, not only over a cell', () => {
    // ⚠ Released off the grid, the `pointerup` never reaches a cell. The sweep
    // must end anyway, or the next plain hover paints.
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    const restore = layRowOut(36);
    try {
      const pressed = screen.getByTestId('drum-cell-36-0');
      fireEvent.pointerDown(pressed, { button: 0, clientX: STEP_PX / 2, clientY: 5 });
      fireEvent.pointerUp(window);
      over(pressed, 2);
      expect(sent).toHaveLength(1);
    } finally {
      restore();
    }
  });

  it('⛔ a clearing drag takes every hit it crosses away in ONE edit', () => {
    // ⛔ TASK-387B: the first cell held a hit, so the drag clears — once.
    open({ notes: [note('k-0', 0, 36), note('k-1', 240, 36), note('k-3', 720, 36)] });
    render(<DrumGrid />);
    const restore = layRowOut(36);
    try {
      const pressed = screen.getByTestId('drum-cell-36-0');
      fireEvent.pointerDown(pressed, { button: 0, clientX: STEP_PX / 2, clientY: 5 });
      over(pressed, 1);
      over(pressed, 2);
      over(pressed, 3);
      expect(sent).toEqual([]);
      fireEvent.pointerUp(window);
      expect(sent).toEqual([
        { do: 'removeNotes', source: 'pattern-1', notes: ['k-0', 'k-1', 'k-3'] },
      ]);
    } finally {
      restore();
    }
  });

  it('⛔ a RIGHT press adds nothing, and its erase waits for the release', () => {
    // ▶ Any button pressed a cell, so a right-click over the grid added a hit.
    // ⛔ TASK-380A: the right button is the erase now — sent when it comes up.
    open({ notes: [note('kick-1', 0, 36)] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-1'), { button: 2 });
    expect(sent).toEqual([]);
    fireEvent.pointerUp(window);
    expect(sent, 'an empty step under a right-click took nothing away').toEqual([]);
  });

  it('⛔ mutes ONE voice, leaving the rest of the kit', () => {
    // ⛔ A lane mute, not a track mute. Muting the hat must leave the kick.
    open({ notes: [note('a', 0, 42)] });
    render(<DrumGrid />);
    fireEvent.click(screen.getByTestId('drum-mute-42'));
    expect(sent).toEqual([
      {
        do: 'setDrumLane',
        track: 'track-1',
        pitch: 42,
        name: '',
        muted: true,
        chokeGroup: null,
        soloed: false,
      },
    ]);
  });

  it('unmutes a voice that is already muted', () => {
    open({
      notes: [note('a', 0, 42)],
      drumLanes: [{ pitch: 42, name: 'Hat', muted: true, chokeGroup: 1, soloed: false }],
    });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-mute-42').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('drum-mute-42'));
    expect(sent).toEqual([
      {
        do: 'setDrumLane',
        track: 'track-1',
        pitch: 42,
        name: 'Hat',
        muted: false,
        // ⚠ The choke group survives a mute: they are two settings on one lane,
        // and pressing one must not clear the other.
        chokeGroup: 1,
        soloed: false,
      },
    ]);
  });

  it('⛔ puts a voice in a choke group, and takes it back out', () => {
    open({ notes: [note('a', 0, 46)] });
    render(<DrumGrid />);
    const picker = screen.getByTestId('drum-choke-46');
    fireEvent.change(picker, { target: { value: '1' } });
    expect((sent[0] as { chokeGroup: number | null }).chokeGroup).toBe(1);

    open({
      notes: [note('a', 0, 46)],
      drumLanes: [{ pitch: 46, name: '', muted: false, chokeGroup: 1, soloed: false }],
    });
    sent.length = 0;
    fireEvent.change(screen.getByTestId('drum-choke-46'), { target: { value: '' } });
    expect((sent[0] as { chokeGroup: number | null }).chokeGroup).toBeNull();
  });

  it('⛔ goes back to the piano roll by turning the kit off', () => {
    // ⛔ The grid and the roll are two views of ONE set of notes. A producer
    // must be able to see the same phrase either way.
    open();
    render(<DrumGrid />);
    fireEvent.click(screen.getByTestId('drum-as-roll'));
    expect(sent).toEqual([{ do: 'setDrumKit', track: 'track-1', on: false }]);
  });

  it('marks a muted row so it reads as muted', () => {
    open({
      notes: [note('a', 0, 42)],
      drumLanes: [{ pitch: 42, name: '', muted: true, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-row-42').getAttribute('data-muted')).toBe('true');
  });

  it('⛔ draws each hit with its velocity as its height', () => {
    // ⛔ TASK-380A: Handscore's velocity bars — a soft hit short, a hard one tall.
    open({ notes: [note('a', 0, 36, 40), note('b', 240, 36, 127)] });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-hit-36-0').style.height).toBe('31%');
    expect(screen.getByTestId('drum-hit-36-1').style.height).toBe('100%');
  });
});

describe('⛔ TASK-380A — the step sequencer in the grid', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  /** Lays the rows out at 20 px a step and 26 px a row, top row first. */
  function layGridOut(pitches: readonly number[]): () => void {
    const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
    Object.defineProperty(document, 'elementFromPoint', {
      configurable: true,
      value: (x: number, y: number) =>
        screen.queryByTestId(
          `drum-cell-${pitches[Math.floor(y / 26)] ?? -1}-${Math.floor(x / 20)}`,
        ),
    });
    return () => {
      if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
      else Object.defineProperty(document, 'elementFromPoint', had);
    };
  }
  const at = (step: number, row: number) => ({ clientX: step * 20 + 10, clientY: row * 26 + 5 });

  it('⛔ a right-drag takes the hits in its box away, one edit', () => {
    open({
      notes: [note('hat', 240, 42), note('kick', 0, 36), note('kick-2', 960, 36)],
    });
    render(<DrumGrid />);
    // Rows: 42 on top, 36 under it.
    const restore = layGridOut([42, 36]);
    try {
      const pressed = screen.getByTestId('drum-cell-42-0');
      fireEvent.pointerDown(pressed, { button: 2, ...at(0, 0) });
      fireEvent.pointerMove(pressed, at(2, 1));
      // ⚠ Shown as going while it is held, sent only when it is let go.
      expect(screen.getByTestId('drum-cell-36-0').getAttribute('data-state')).toBe('erasing');
      expect(sent).toEqual([]);
      fireEvent.pointerUp(window);
    } finally {
      restore();
    }
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['hat', 'kick'] }]);
  });

  it('⛔ dragging the box back to where it began puts every hit back', () => {
    open({ notes: [note('kick', 0, 36), note('kick-2', 240, 36)] });
    render(<DrumGrid />);
    const restore = layGridOut([36]);
    try {
      const pressed = screen.getByTestId('drum-cell-36-0');
      fireEvent.pointerDown(pressed, { button: 2, ...at(0, 0) });
      fireEvent.pointerMove(pressed, at(1, 0));
      fireEvent.pointerMove(pressed, at(0, 0));
      fireEvent.pointerUp(window);
    } finally {
      restore();
    }
    expect(sent, 'a box dragged back still took hits').toEqual([]);
  });

  it('a right-click without a drag takes the one hit under it', () => {
    open({ notes: [note('kick', 0, 36), note('kick-2', 240, 36)] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-1'), { button: 2 });
    fireEvent.pointerUp(window);
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['kick-2'] }]);
  });

  it('⛔ marks a hit played early or late of its step', () => {
    open({ notes: [note('early', 230, 42), note('late', 490, 42), note('on', 960, 42)] });
    render(<DrumGrid />);
    // ⚠ Each in its NEAREST step: 230 is step 1's, 10 ticks early.
    expect(screen.getByTestId('drum-hit-42-1').dataset.off).toBe('early');
    expect(screen.getByTestId('drum-hit-42-2').dataset.off).toBe('late');
    expect(screen.getByTestId('drum-hit-42-4').dataset.off).toBeUndefined();
  });

  it("⛔ the velocity lane drags the selected row's velocities, one edit", () => {
    open({ notes: [note('kick', 0, 36, 100), note('snare', 0, 38, 90)] });
    render(<DrumGrid />);
    // ⚠ Choose the snare's row for the lane.
    fireEvent.click(screen.getByTestId('drum-name-38'));
    expect(screen.getByTestId('drum-name-38').getAttribute('aria-pressed')).toBe('true');
    const column = screen.getByTestId('drum-vel-0');
    column.getBoundingClientRect = () =>
      ({ top: 100, height: 40, left: 0, width: 20, bottom: 140, right: 20 }) as DOMRect;
    const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
    Object.defineProperty(document, 'elementFromPoint', {
      configurable: true,
      value: () => column,
    });
    try {
      fireEvent.pointerDown(column, { button: 0, clientX: 10, clientY: 130 });
      fireEvent.pointerMove(column, { clientX: 10, clientY: 110 });
      fireEvent.pointerUp(window);
    } finally {
      if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
      else Object.defineProperty(document, 'elementFromPoint', had);
    }
    expect(sent).toEqual([
      {
        do: 'setVelocities',
        source: 'pattern-1',
        velocities: [{ note: 'snare', velocity: velocityAt(100, 40, 110) }],
      },
    ]);
  });

  it('⛔ swing places an off-beat hit where the model swings it', () => {
    // ⚠ `drums::edit::step_tick`'s late part, pinned: the two must agree.
    expect([1, 16, 25].map((swing) => swingLate(swing, PPQ))).toEqual([5, 77, 120]);
    expect(swungStepTick(1, 240, 16, PPQ)).toBe(317);
    expect(swungStepTick(2, 240, 16, PPQ)).toBe(480);
    open({ notes: [note('hat', 317, 42)], swing: 16 });
    render(<DrumGrid />);
    // ⚠ On the swung grid, so in step 1 and not marked late.
    expect(screen.getByTestId('drum-hit-42-1').dataset.off).toBeUndefined();
    fireEvent.pointerDown(screen.getByTestId('drum-cell-42-3'), { button: 0 });
    // ⚠ TASK-387B: a paint is sent when the button comes up.
    fireEvent.pointerUp(window);
    expect((sent[0] as { notes: { startTick: number }[] }).notes[0]?.startTick).toBe(797);
  });

  it('⛔ turning Swing writes it once, when the knob comes to rest', () => {
    vi.useFakeTimers();
    try {
      open({ notes: [note('hat', 240, 42)] });
      render(<DrumGrid />);
      const knob = screen.getByTestId('drum-swing');
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      expect(sent).toEqual([]);
      vi.advanceTimersByTime(300);
      expect(sent).toEqual([{ do: 'setSwing', source: 'pattern-1', swing: 2 }]);
    } finally {
      vi.useRealTimers();
    }
  });

  // ⛔ R5-6, M3's closeout (2026-10-31). ▶ The rest compared the value
  // against the swing the knob was turned FROM, which is still the old one
  // while a write is out: turned up and back before the first answer came,
  // the way back was "no change" and was never sent — the pattern kept the
  // value the hand had left.
  it('⛔ Swing turned back to where it was while a write is out is written', async () => {
    vi.useFakeTimers();
    let answer: (value: unknown) => void = () => undefined;
    vi.mocked(callBackendResult).mockImplementationOnce((name, args) => {
      if (name === 'editor_edit') sent.push((args as { edit: unknown }).edit);
      return new Promise((resolve) => {
        answer = resolve as (value: unknown) => void;
      });
    });
    try {
      open({ notes: [note('hat', 240, 42)], swing: 10 });
      render(<DrumGrid />);
      const knob = screen.getByTestId('drum-swing');
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent).toEqual([{ do: 'setSwing', source: 'pattern-1', swing: 11 }]);
      // ⚠ Back to 10 while 11 is still out.
      fireEvent.keyDown(knob, { key: 'ArrowDown' });
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, 'the way back was taken for no change').toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 11 },
        { do: 'setSwing', source: 'pattern-1', swing: 10 },
      ]);
    } finally {
      await act(async () => {
        answer({ value: undefined, error: undefined });
        await Promise.resolve();
      });
      vi.useRealTimers();
    }
  });

  // ⛔ S5-2, M3's closeout. ▶ The unmount cleared the resting timer, so a
  // Swing turned within 250 ms of closing the editor was drawn and never sent.
  it('⛔ Swing turned just before the editor closes is written, not dropped', async () => {
    vi.useFakeTimers();
    try {
      open({ notes: [note('hat', 240, 42)] });
      const { unmount } = render(<DrumGrid />);
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'ArrowUp' });
      unmount();
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, 'the turn was lost with the editor').toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 1 },
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  // ⛔ F2P-2, M3's closeout round two (2026-10-31). ▶ The rest compared the
  // turn against the editor open WHEN IT RESTED: closed, there was no view and
  // "no swing" read as 0, so a turn down to 0 was "no change" and never sent.
  it('⛔ Swing turned to 0 just before the editor closes is written', async () => {
    vi.useFakeTimers();
    try {
      open({ notes: [note('hat', 240, 42)], swing: 20 });
      const { unmount } = render(<DrumGrid />);
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'Home' });
      act(() => useEditor.setState({ view: undefined }));
      unmount();
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, 'a closed editor read as swing 0').toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 0 },
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  // ⛔ F3P-1 (M3's closeout, round three). ▶ The resting turn was ONE slot for
  // every pattern, so a turn on clip B inside clip A's rest cleared A's timer
  // and A's swing was never written. The reviewer's probe, kept here.
  it('⛔ a Swing turn on clip A is written even when clip B is turned inside its rest', async () => {
    vi.useFakeTimers();
    try {
      open({ notes: [note('hat', 240, 42)], swing: 10 });
      render(<DrumGrid />);
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'ArrowUp' });
      act(() =>
        open({ sourceId: 'pattern-2', clip: 'clip-2', notes: [note('hat', 240, 42)], swing: 20 }),
      );
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'ArrowUp' });
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, 'clip A’s turn was dropped when clip B was turned').toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 11 },
        { do: 'setSwing', source: 'pattern-2', swing: 21 },
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  // ⛔ F2P-2. ▶ Another clip opened inside the rest was what the turn was
  // measured against — its swing, and the write still out for the FIRST clip.
  it('⛔ Swing turned on one clip is measured against that clip, never the next', async () => {
    vi.useFakeTimers();
    let answer: (value: unknown) => void = () => undefined;
    vi.mocked(callBackendResult).mockImplementationOnce((name, args) => {
      if (name === 'editor_edit') sent.push((args as { edit: unknown }).edit);
      return new Promise((resolve) => {
        answer = resolve as (value: unknown) => void;
      });
    });
    try {
      open({ notes: [note('hat', 240, 42)], swing: 10 });
      render(<DrumGrid />);
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'ArrowUp' });
      // ⚠ Another pattern, already at 11, opened before the knob rests.
      act(() => open({ sourceId: 'pattern-2', clip: 'clip-2', swing: 11 }));
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, 'measured against the clip open now').toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 11 },
      ]);
      // ⚠ pattern-1's write is still out at 11; pattern-2 turned 10 → 11.
      act(() => open({ sourceId: 'pattern-2', clip: 'clip-2', swing: 10 }));
      fireEvent.keyDown(screen.getByTestId('drum-swing'), { key: 'ArrowUp' });
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(sent, "one clip's write out was every clip's").toEqual([
        { do: 'setSwing', source: 'pattern-1', swing: 11 },
        { do: 'setSwing', source: 'pattern-2', swing: 11 },
      ]);
    } finally {
      await act(async () => {
        answer({ value: undefined, error: undefined });
        await Promise.resolve();
      });
      vi.useRealTimers();
    }
  });

  it('⛔ solos ONE voice, the rest of its lane kept', () => {
    open({
      notes: [note('a', 0, 38)],
      drumLanes: [{ pitch: 38, name: 'Crack', muted: false, chokeGroup: 2, soloed: false }],
    });
    render(<DrumGrid />);
    fireEvent.click(screen.getByTestId('drum-solo-38'));
    expect(sent).toEqual([
      {
        do: 'setDrumLane',
        track: 'track-1',
        pitch: 38,
        name: 'Crack',
        muted: false,
        chokeGroup: 2,
        soloed: true,
      },
    ]);
  });

  const MACHINE = {
    device: 'device-1',
    root: 36,
    pads: Array.from({ length: 16 }, (_, pad) => ({
      note: 36 + pad,
      sound: pad === 0 ? 'kick' : pad === 2 ? 'snare' : null,
      file: pad === 1 ? 'Rim 04.wav' : null,
      choke: pad === 6 ? 1 : 0,
    })),
  };

  it("⛔ names the rows by the drum machine's pads", () => {
    open({ notes: [note('a', 0, 36), note('b', 0, 37), note('c', 0, 38)], drumMachine: MACHINE });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-name-36').textContent).toBe('Kick');
    expect(screen.getByTestId('drum-name-37').textContent).toBe('Rim 04.wav');
    expect(screen.getByTestId('drum-name-38').textContent).toBe('Snare');
  });

  it("⛔ on a drum machine's pad, the choke picker writes the pad's Choke control", () => {
    open({ notes: [note('a', 0, 42)], drumMachine: MACHINE });
    render(<DrumGrid />);
    const picker = screen.getByTestId<HTMLSelectElement>('drum-choke-42');
    expect(picker.value, "the pad's own choke is not shown").toBe('1');
    fireEvent.change(picker, { target: { value: '7' } });
    expect(sent).toEqual([{ do: 'setPadChoke', track: 'track-1', pitch: 42, group: 7 }]);
  });

  it('the geometry of the box and the lane', () => {
    expect(boxOf({ row: 1, step: 3 }, { row: 0, step: 2 })).toHaveLength(4);
    expect(velocityAt(0, 100, 0)).toBe(127);
    expect(velocityAt(0, 100, 100)).toBe(1);
  });
});

/**
 * ⛔⛔ **M3's closeout round five (2026-10-31): the grid, from the keyboard and
 * the touch, and its right-drag** — the gaps the rack's steps had (R5C-6, R5C-8,
 * R5C-9), in the surface they were copied from.
 */
describe('⛔⛔ R5C-6 / R5C-8 / R5C-9 — the grid held to what a producer can do', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  // ⛔ R5C-6. ▶ A cell is a `<button aria-pressed>` that listened to the pointer
  // only; Enter and Space send a `click` (with `detail` 0) nothing heard.
  it('⛔⛔ a cell is played from the keyboard: Enter or Space places a hit, and clears one', () => {
    open({ notes: [note('kick-1', 480, 36)] });
    render(<DrumGrid />);
    const empty = screen.getByTestId('drum-cell-36-0');
    empty.focus();
    fireEvent.click(empty, { detail: 0 });
    expect(sent, '⛔⛔ Enter on a focused cell changed nothing').toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 0, lengthTicks: 240, pitch: 36, velocity: 100 }],
      },
    ]);
    fireEvent.click(screen.getByTestId('drum-cell-36-2'), { detail: 0 });
    expect(sent.at(-1)).toEqual({ do: 'removeNotes', source: 'pattern-1', notes: ['kick-1'] });
    // ⚠ A pointer's click (`detail` 1) is the pointer's: painted on its press.
    fireEvent.click(empty, { detail: 1 });
    expect(sent).toHaveLength(2);
  });

  // ⛔ R6C-6, M3's closeout round six (2026-10-31). ▶ Chromium activates a
  // focused `<button>` again on every repeat of a held Enter, and each one
  // placed a hit: two repeats before the re-read stacked two more notes on the
  // step. ⚠ jsdom makes no click of a key, so each press here makes the one
  // Chromium would: none when its keydown was refused.
  it('⛔⛔ a held Enter is ONE edit: the key’s repeats activate nothing', () => {
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    const cell = (): HTMLElement => screen.getByTestId('drum-cell-36-0');
    cell().focus();
    const press = (repeat: boolean): void => {
      if (fireEvent.keyDown(cell(), { key: 'Enter', repeat })) {
        fireEvent.click(cell(), { detail: 0 });
      }
    };
    press(false);
    press(true);
    press(true);
    expect(sent, '⛔⛔ a held Enter placed a hit again on every repeat').toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 0, lengthTicks: 240, pitch: 36, velocity: 100 }],
      },
    ]);
    // ⚠ A held Space activates on its keyup, once; its repeats are refused alike.
    expect(fireEvent.keyDown(cell(), { key: ' ', repeat: true })).toBe(false);
  });

  it('⛔⛔ the velocity lane is played from the keyboard: a named slider, arrows change it', () => {
    open({ notes: [note('kick', 0, 36, 100), note('snare', 0, 38, 90)] });
    render(<DrumGrid />);
    fireEvent.click(screen.getByTestId('drum-name-38'));
    const column = screen.getByTestId('drum-vel-0');
    fireEvent.keyDown(column, { key: 'ArrowDown' });
    fireEvent.keyDown(column, { key: 'ArrowDown', shiftKey: true });
    expect(sent, 'a held arrow wrote before it was let go').toEqual([]);
    fireEvent.keyUp(column, { key: 'ArrowDown' });
    expect(sent, '⛔⛔ arrow keys on the lane changed no velocity').toEqual([
      { do: 'setVelocities', source: 'pattern-1', velocities: [{ note: 'snare', velocity: 79 }] },
    ]);
    expect(column).toHaveAttribute('role', 'slider');
    expect(column).toHaveAttribute('tabindex', '0');
    expect(column).toHaveAttribute('aria-valuenow', '90');
    expect(column).toHaveAccessibleName('Velocity · Snare, step 1');
    expect(screen.getByTestId('drum-vel-1')).not.toHaveAttribute('tabindex');
  });

  // ⛔ R5C-8. ▶ `pointercancel` committed the gesture, so a touch the browser
  // took for a scroll flipped a cell.
  it('⛔⛔ a gesture the browser cancels changes nothing', () => {
    open({
      notes: [],
      drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null, soloed: false }],
    });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
    fireEvent.pointerCancel(window);
    expect(sent, '⛔⛔ a cancelled gesture placed a hit').toEqual([]);
    expect(screen.getByTestId('drum-cell-36-0').dataset.on).toBe('false');
  });

  // ⛔ R5C-9. ▶ The grid refused the menu only over its body: a right-drag let
  // go anywhere else opened WebView2's own (Back, Refresh, Print).
  it('⛔⛔ a right-drag let go outside the grid opens no menu of the browser’s own', () => {
    open({ notes: [note('kick-1', 0, 36)] });
    render(<DrumGrid />);
    const menu = (): MouseEvent => {
      const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
      document.body.dispatchEvent(event);
      return event;
    };
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 2 });
    expect(menu().defaultPrevented, '⛔⛔ a menu opened during the right-drag').toBe(true);
    fireEvent.pointerUp(window, { button: 2 });
    expect(menu().defaultPrevented, '⛔⛔ the release’s own menu opened').toBe(true);
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['kick-1'] }]);
    expect(menu().defaultPrevented, 'the menu stayed refused after the drag').toBe(false);
  });
});

describe('⛔ TASK-380B — the Drum Map', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  const MAP = {
    on: false,
    preset: 'generalMidi' as const,
    rows: [
      { note: 22, hits: 3, target: { type: 'notOnKit' as const }, changed: false },
      {
        note: 38,
        hits: 2,
        target: { type: 'piece' as const, piece: 'snare' as const },
        changed: false,
      },
    ],
    plays: [] as number[],
  };

  function openMap(over: Partial<typeof MAP> = {}): void {
    open({ notes: [note('a', 0, 22), note('b', 0, 38)], drumMap: { ...MAP, ...over } });
    render(<DrumGrid />);
    fireEvent.click(screen.getByTestId('drum-map-open'));
  }

  it('⛔ a row given a piece is the whole map, one edit', () => {
    openMap();
    fireEvent.change(screen.getByTestId('drum-map-target-22'), {
      target: { value: 'hatClosed' },
    });
    expect(sent).toEqual([
      {
        do: 'setDrumMap',
        track: 'track-1',
        map: {
          preset: 'generalMidi',
          rows: [{ note: 22, target: { type: 'piece', piece: 'hatClosed' } }],
        },
      },
    ]);
  });

  it('⛔ a preset keeps the rows the producer changed', () => {
    openMap({
      on: true,
      rows: [
        {
          note: 22,
          hits: 3,
          target: { type: 'piece', piece: 'hatOpen' } as never,
          changed: true,
        },
      ],
    });
    fireEvent.change(screen.getByTestId('drum-map-preset'), { target: { value: 'toontrack' } });
    expect(sent).toEqual([
      {
        do: 'setDrumMap',
        track: 'track-1',
        map: {
          preset: 'toontrack',
          rows: [{ note: 22, target: { type: 'piece', piece: 'hatOpen' } }],
        },
      },
    ]);
  });

  it('a changed row is reset to the preset, and the map switched off is none', () => {
    openMap({
      on: true,
      rows: [{ note: 22, hits: 3, target: { type: 'bassline' } as never, changed: true }],
    });
    fireEvent.click(screen.getByTestId('drum-map-reset-22'));
    fireEvent.click(screen.getByTestId('drum-map-on'));
    expect(sent).toEqual([
      { do: 'setDrumMap', track: 'track-1', map: { preset: 'generalMidi', rows: [] } },
      { do: 'setDrumMap', track: 'track-1', map: null },
    ]);
  });

  it('⛔ the grid draws the rows that are HEARD, and writes the note that sounds there', () => {
    // Toontrack's 22 is the closed hat: the imported hit is drawn on 42's row.
    const plays = Array.from({ length: 128 }, (_, at) => (at === 22 ? 42 : at));
    open({
      notes: [note('edge', 0, 22)],
      drumMap: { ...MAP, on: true, preset: 'toontrack', plays },
    });
    render(<DrumGrid />);
    expect(screen.queryByTestId('drum-row-22')).toBeNull();
    expect(screen.getByTestId('drum-hit-42-0')).toBeInTheDocument();
    fireEvent.pointerDown(screen.getByTestId('drum-cell-42-1'), { button: 0 });
    // ⚠ TASK-387B: a paint is sent when the button comes up.
    fireEvent.pointerUp(window);
    expect((sent[0] as { notes: { pitch: number }[] }).notes[0]?.pitch).toBe(42);
    // ⚠ A row whose own note is mapped away is written as the note mapped to it.
    const away = plays.map((to, at) => (at === 42 ? 46 : to));
    expect(rawFor(42, away)).toBe(22);
    expect(sounding(22, away)).toBe(42);
    expect(rawFor(42, [])).toBe(42);
  });
});

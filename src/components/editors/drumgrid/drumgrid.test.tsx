/**
 * ⛔ **The drum grid** — TASK-057, FR-021.
 *
 * ⚠ Two halves: the geometry, which is arithmetic, and the panel, which is what
 * a producer actually presses. Trap 8 says the second is the one that matters.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// ⚠ The real catalogue: a voice's name is asserted, and a stub answering with
// the key would make that assertion vacuous.
import '../../../i18n';

import type { EditorView } from '../../../bindings/EditorView';
import { DrumGrid } from './DrumGrid';
import { GM_NAMES, laneName, noteInCell, rowsOf, stepTick } from './layout';
import { resetEditorForTest, useEditor } from '../../../state/editor';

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
      clip: 'clip-1',
      sourceId: 'pattern-1',
      name: 'Beat',
      lengthTicks: PPQ * 4,
      windowStartTick: 0,
      windowLengthTicks: PPQ * 4,
      looping: false,
      resolved: [],
      ppq: PPQ,
      scale: { root: 0, kind: 'chromatic' },
      notes: [],
      ccLanes: [],
      truncated: false,
      track: 'track-1',
      drumKit: true,
      drumLanes: [],
      automation: [],
      automationMode: 'read',
      katas: [],
      ...over,
    },
    selection: [],
    problem: undefined,
    snap: 'sixteenth',
    folded: true,
  });
}

function note(id: string, startTick: number, pitch: number, velocity = 100) {
  return { id, startTick, lengthTicks: 240, pitch, velocity };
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
    const rows = rowsOf([], [{ pitch: 42, name: '', muted: true, chokeGroup: null }], true);
    expect(rows.map((row) => row.pitch)).toEqual([42]);
  });

  it('shows the whole drum range when it is not folded', () => {
    const rows = rowsOf([], [], false);
    expect(rows.length).toBe(Object.keys(GM_NAMES).length);
  });

  it("names a voice by the producer's name, then by the kit's, then by its number", () => {
    expect(laneName(36, { pitch: 36, name: 'Thump', muted: false, chokeGroup: null })).toBe(
      'Thump',
    );
    expect(laneName(36, { pitch: 36, name: '', muted: false, chokeGroup: null })).toBe('Kick');
    expect(laneName(36, undefined)).toBe('Kick');
    expect(laneName(99, undefined)).toBe('#99');
  });

  it('⛔ finds a note by the step it STARTS in, and only that one', () => {
    // ⛔ A note longer than a step belongs to the step it began in. Otherwise
    // one hit lights four cells and clearing any of them deletes it.
    const long = { ...note('a', 0, 36), lengthTicks: PPQ * 2 };
    expect(noteInCell([long], 36, 0, 240)?.id).toBe('a');
    expect(noteInCell([long], 36, 1, 240)).toBeUndefined();
    expect(noteInCell([long], 42, 0, 240)).toBeUndefined();
  });

  it('places a step where the step begins', () => {
    expect(stepTick(0, 240)).toBe(0);
    expect(stepTick(4, 240)).toBe(960);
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
    open({ notes: [], drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null }] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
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
    expect(sent).toEqual([{ do: 'removeNotes', source: 'pattern-1', notes: ['kick-1'] }]);
  });

  it('⛔ a sweep fills, decided by the FIRST cell', () => {
    // ⛔ A drag that toggled every cell it passed would leave a half-filled row
    // exactly as it was. The first cell decides, and the rest follow.
    open({ notes: [], drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null }] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
    fireEvent.pointerEnter(screen.getByTestId('drum-cell-36-1'));
    fireEvent.pointerEnter(screen.getByTestId('drum-cell-36-2'));
    expect(sent).toHaveLength(3);
    for (const each of sent) {
      expect((each as { do: string }).do).toBe('addNotes');
    }
  });

  it('a sweep touches each cell once, however many times the pointer crosses it', () => {
    open({ notes: [], drumLanes: [{ pitch: 36, name: '', muted: false, chokeGroup: null }] });
    render(<DrumGrid />);
    fireEvent.pointerDown(screen.getByTestId('drum-cell-36-0'), { button: 0 });
    fireEvent.pointerEnter(screen.getByTestId('drum-cell-36-1'));
    fireEvent.pointerEnter(screen.getByTestId('drum-cell-36-1'));
    expect(sent).toHaveLength(2);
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
      },
    ]);
  });

  it('unmutes a voice that is already muted', () => {
    open({
      notes: [note('a', 0, 42)],
      drumLanes: [{ pitch: 42, name: 'Hat', muted: true, chokeGroup: 1 }],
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
      drumLanes: [{ pitch: 46, name: '', muted: false, chokeGroup: 1 }],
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
      drumLanes: [{ pitch: 42, name: '', muted: true, chokeGroup: null }],
    });
    render(<DrumGrid />);
    expect(screen.getByTestId('drum-row-42').getAttribute('data-muted')).toBe('true');
  });

  it('⚠ shades a step by how hard it was struck', () => {
    // ⚠ Velocity per step, FR-021 — without a lane of its own.
    open({ notes: [note('a', 0, 36, 40), note('b', 240, 36, 127)] });
    render(<DrumGrid />);
    const soft = screen.getByTestId('drum-cell-36-0').style.opacity;
    const hard = screen.getByTestId('drum-cell-36-1').style.opacity;
    expect(Number(soft)).toBeLessThan(Number(hard));
  });
});

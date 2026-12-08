/**
 * ⛔⛔ **THE PIANO ROLL'S LAST GAPS AT FL STUDIO'S BAR** — TASK-437T (the owner, 2026-11-04,
 * before leaving: every gap of TASK-437R's table built now).
 *
 * Each of the table's *gap* rows, built and held here — parity of FUNCTION, never another
 * program's look or names:
 * - **the note's own numbers**: release velocity, Mod X and Mod Y lanes; slide and portamento
 *   flags (the engine's half is `playback::expression_plays`);
 * - **the note properties dialog**: every number of the chosen notes, typed (the kit's number
 *   field, `kit/numberfield.test.tsx`);
 * - **a time selection in the ruler**, and insert space, delete space and trim over it;
 * - **groups**: chosen, moved and deleted as one;
 * - **scrub**, **follow**, **the finer snaps** and **the song's markers** in the roll;
 * - **an LFO for a CC lane**.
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

const sent = vi.hoisted(() => [] as EditorEdit[]);
const { callBackend, sound, silence } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  sound: vi.fn((_from: unknown, _note: string) => {}),
  silence: vi.fn(() => {}),
}));

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

vi.mock('../../../state/commit', () => ({
  commitSeam: vi.fn((_command: string, args: { edit: EditorEdit }) => {
    sent.push(args.edit);
    return Promise.resolve(true);
  }),
}));

vi.mock('../../../state/audition', () => ({ sound, silence }));

const { Editor } = await import('../Editor');
const { PianoRoll } = await import('./PianoRoll');
const { RollRuler } = await import('./RollRuler');
const { CcLane } = await import('./CcLane');
const { VelocityLane } = await import('./VelocityLane');
const editor = await import('../../../state/editor');
const { resetEditorForTest, useEditor } = editor;
const { SUBTICKS_PER_TICK, useArrangement, useFollowPlayhead } =
  await import('../../../state/arrangement');
const { useMeterState } = await import('../../../state/meters');
const { GUTTER_WIDTH, ROW_HEIGHT, rowsOf } = await import('./layout');
const { paintRoll } = await import('./draw');

const A = fixtureNote({ id: 'a', startTick: 0, lengthTicks: 960, pitch: 60, velocity: 90 });
const B = fixtureNote({ id: 'b', startTick: 1_920, lengthTicks: 480, pitch: 64, velocity: 70 });
const C = fixtureNote({ id: 'c', startTick: 2_880, lengthTicks: 480, pitch: 67, velocity: 70 });

function open(
  notes: readonly EditorNote[] = [A, B, C],
  over: Partial<ReturnType<typeof useEditor.getState>> = {},
  view: Partial<EditorView> = {},
): void {
  act(() => {
    useEditor.setState({
      view: emptyClip({ notes: [...notes], ...view }),
      selection: [],
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      scrollY: 0,
      snap: 'quarter',
      folded: false,
      ...over,
    });
  });
}

/** Opens a toolbar menu by its test id and picks the item with this label. */
async function pick(menu: string, label: string): Promise<void> {
  fireEvent.click(screen.getByTestId(menu));
  await settle(() => {
    fireEvent.click(screen.getByRole('menuitem', { name: label }));
  });
}

beforeEach(() => {
  sent.length = 0;
  sound.mockClear();
  silence.mockClear();
  callBackend.mockClear();
  resetEditorForTest();
  useFollowPlayhead.setState({ following: true, suspended: false });
});

afterEach(() => {
  cleanup();
});

describe('⛔ release velocity, Mod X and Mod Y: lanes of their own, each sweep one edit', () => {
  it('Add a lane shows each; a sweep across the Mod X lane writes Mod X', async () => {
    open();
    render(<Editor />);
    await pick('roll-cc-picker', 'Show the release velocity lane');
    await pick('roll-cc-picker', 'Show the Mod X lane');
    await pick('roll-cc-picker', 'Show the Mod Y lane');
    expect(screen.getByTestId('roll-release-lane')).toBeTruthy();
    expect(screen.getByTestId('roll-mody-lane')).toBeTruthy();
    const lane = sized(screen.getByTestId('roll-modx-lane'), 100);
    await settle(() => {
      fireEvent.pointerDown(lane, { clientX: tickX(0) + 1, clientY: 0 });
      fireEvent.pointerUp(lane, { clientX: tickX(0) + 1, clientY: 0 });
    });
    expect(sent).toEqual([
      {
        do: 'setNoteValues',
        source: 'pattern-1',
        field: 'modX',
        values: [{ note: 'a', value: 127 }],
      },
    ]);
  });

  it('⛔ a note says its release, or MIDI 64 when it says none', () => {
    expect(editor.releaseOf(fixtureNote())).toBe(64);
    expect(editor.releaseOf(fixtureNote({ releaseVelocity: 12 }))).toBe(12);
  });

  it('⛔ slide and portamento: set for the chosen notes, and off again when all are', async () => {
    open([A, B], { selection: ['a', 'b'] });
    await settle(() => editor.toggleFlag('slide'));
    expect(sent.at(-1)).toEqual({
      do: 'setNoteValues',
      source: 'pattern-1',
      field: 'slide',
      values: [
        { note: 'a', value: 1 },
        { note: 'b', value: 1 },
      ],
    });
    open(
      [
        { ...A, portamento: true },
        { ...B, portamento: true },
      ],
      { selection: ['a', 'b'] },
    );
    await settle(() => editor.toggleFlag('portamento'));
    expect(sent.at(-1)).toMatchObject({
      field: 'portamento',
      values: [{ value: 0 }, { value: 0 }],
    });
  });

  it('⛔ a slide note and a portamento note are drawn marked', () => {
    const slid = canvasSpy();
    paintRoll(slid as unknown as CanvasRenderingContext2D, frameOf([{ ...A, slide: true }]));
    const glided = canvasSpy();
    paintRoll(glided as unknown as CanvasRenderingContext2D, frameOf([{ ...A, portamento: true }]));
    const plain = canvasSpy();
    paintRoll(plain as unknown as CanvasRenderingContext2D, frameOf([A]));
    expect(slid.lineTo.mock.calls.length).toBeGreaterThan(plain.lineTo.mock.calls.length);
    expect(glided.quadraticCurveTo.mock.calls.length).toBeGreaterThan(
      plain.quadraticCurveTo.mock.calls.length,
    );
  });
});

describe('⛔ the note properties dialog: every number of the chosen notes, typed', () => {
  it('opens from the toolbar, says what the notes share and what differs, and sets them all', async () => {
    open([A, B], { selection: ['a', 'b'] });
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-properties'));
    const dialog = screen.getByRole('dialog');
    expect(dialog.textContent).toContain('2');
    const velocity = screen.getByTestId<HTMLInputElement>('note-props-velocity');
    expect(velocity.value).toBe('');
    expect(velocity.placeholder).toBe('Mixed');
    expect(screen.getByTestId<HTMLInputElement>('note-props-chance').value).toBe('100');
    await settle(() => {
      fireEvent.change(velocity, { target: { value: '110' } });
      fireEvent.keyDown(velocity, { key: 'Enter' });
    });
    expect(sent.at(-1)).toEqual({
      do: 'setVelocities',
      source: 'pattern-1',
      velocities: [
        { note: 'a', velocity: 110 },
        { note: 'b', velocity: 110 },
      ],
    });
    await settle(() => {
      fireEvent.keyDown(screen.getByTestId('note-props-release'), { key: 'ArrowDown' });
    });
    expect(sent.at(-1)).toMatchObject({ do: 'setNoteValues', field: 'releaseVelocity' });
    await settle(() => {
      fireEvent.click(screen.getByTestId('note-props-slide'));
    });
    expect(sent.at(-1)).toMatchObject({ do: 'setNoteValues', field: 'slide' });
    // ⚠ The colour is shown as the menu counts it, one to sixteen.
    await settle(() => {
      const colour = screen.getByTestId('note-props-colour');
      fireEvent.change(colour, { target: { value: '4' } });
      fireEvent.keyDown(colour, { key: 'Enter' });
    });
    expect(sent.at(-1)).toMatchObject({ field: 'colour', values: [{ value: 3 }, { value: 3 }] });
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('a double-click on a note chooses it and opens its properties', () => {
    open([A, B]);
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    fireEvent.doubleClick(surface, { clientX: tickX(100), clientY: rowY(60) });
    expect(useEditor.getState().selection).toEqual(['a']);
    expect(useEditor.getState().propertiesOpen).toBe(true);
  });

  // ⛔ R3-6 (488.2): its notes gone under it (an undo of the paste that made them, a peer's
  // delete), the dialog drew nothing but stayed OPEN — and the next notes chosen brought it
  // back unasked, with no focus in it to hear `Esc` or `Tab`.
  it('⛔ closes when the notes it shows are gone, and never comes back unasked', () => {
    open([A, B], { selection: ['a'] });
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-properties'));
    expect(screen.getByRole('dialog')).toBeDefined();
    // ⚠ The note undone away: the view no longer holds it.
    act(() => {
      useEditor.setState({ view: emptyClip({ notes: [B] }) });
    });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(useEditor.getState().propertiesOpen).toBe(false);
    act(() => {
      editor.selectNotes(['b']);
    });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  // ⛔ R3-10 (488.2): the same, when the roll goes out from under it — the region closed or
  // detached, the rack's tab, the drum grid. `propertiesOpen` stayed true with nothing drawing
  // it, and the dialog came back unasked the next time the roll was drawn.
  it('⛔ closes when the roll it belongs to goes, and does not come back with it', () => {
    open([A, B], { selection: ['a'] });
    const first = render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-properties'));
    expect(screen.getByRole('dialog')).toBeDefined();
    first.unmount();
    expect(useEditor.getState().propertiesOpen).toBe(false);
    render(<Editor />);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('a start typed moves, a length resizes, a pitch transposes — each its own edit', async () => {
    open([A], { selection: ['a'] });
    await settle(() => editor.setChosenNumber('start', 480));
    await settle(() => editor.setChosenNumber('length', 0));
    await settle(() => editor.setChosenNumber('pitch', 72));
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'a', startTick: 480 }] },
      // ⚠ Never shorter than a tick.
      { do: 'setNoteLengths', source: 'pattern-1', lengths: [{ note: 'a', lengthTicks: 1 }] },
      { do: 'transposeNotes', source: 'pattern-1', pitches: [{ note: 'a', pitch: 72 }] },
    ]);
  });
});

describe('⛔ the time selection: chosen in the ruler, and insert space, delete space and trim', () => {
  it('Alt+drag in the ruler chooses a snapped time; Alt+click clears it', () => {
    open();
    render(<RollRuler />);
    const ruler = sized(screen.getByTestId('roll-ruler'));
    fireEvent.pointerDown(ruler, { button: 0, altKey: true, clientX: tickX(1_000), clientY: 5 });
    fireEvent.pointerMove(ruler, { button: 0, altKey: true, clientX: tickX(2_900), clientY: 5 });
    fireEvent.pointerUp(ruler, { button: 0, altKey: true, clientX: tickX(2_900), clientY: 5 });
    expect(useEditor.getState().timeSelection).toEqual({ from: 960, to: 2_880 });
    fireEvent.pointerDown(ruler, { button: 0, altKey: true, clientX: tickX(500), clientY: 5 });
    fireEvent.pointerUp(ruler, { button: 0, altKey: true, clientX: tickX(500), clientY: 5 });
    expect(useEditor.getState().timeSelection).toBeNull();
  });

  // ⛔ D40 (Apple US 9,443,501 B1, claims 10, 32 and 40, to 2035-05-13; TASK-1401.4): a time
  // selection's border, dragged, moves the selection and nothing else. No note is stretched,
  // moved or sent anywhere by the drag; only a command from the Edit menu acts over the time.
  it('⛔ dragging a border of the time selection never stretches or moves a note', () => {
    open([A, B, C], { timeSelection: { from: 960, to: 2_880 } });
    render(<RollRuler />);
    const ruler = sized(screen.getByTestId('roll-ruler'));
    // From the selection's right border, out past C and back in over B.
    fireEvent.pointerDown(ruler, { button: 0, altKey: true, clientX: tickX(2_880), clientY: 5 });
    fireEvent.pointerMove(ruler, { button: 0, altKey: true, clientX: tickX(3_840), clientY: 5 });
    fireEvent.pointerMove(ruler, { button: 0, altKey: true, clientX: tickX(1_920), clientY: 5 });
    fireEvent.pointerUp(ruler, { button: 0, altKey: true, clientX: tickX(1_920), clientY: 5 });
    expect(useEditor.getState().view?.notes).toEqual([A, B, C]);
    expect(sent).toEqual([]);
    expect(callBackend).not.toHaveBeenCalled();
  });

  it('the Edit menu acts over it — and its items are disabled without one', async () => {
    open();
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-edit'));
    expect(
      screen
        .getByRole('menuitem', { name: 'Insert space over the chosen time' })
        .getAttribute('aria-disabled'),
    ).toBe('true');
    fireEvent.click(screen.getByTestId('roll-edit'));
    act(() => {
      editor.setTimeSelection({ from: 2_880, to: 960 });
    });
    await pick('roll-edit', 'Insert space over the chosen time');
    await pick('roll-edit', 'Slice and insert space over the chosen time');
    await pick('roll-edit', 'Trim to the chosen time');
    await pick('roll-edit', 'Delete the chosen time');
    expect(sent).toEqual([
      { do: 'insertSpace', source: 'pattern-1', atTick: 960, lengthTicks: 1_920 },
      { do: 'insertSpace', source: 'pattern-1', atTick: 960, lengthTicks: 1_920, slice: true },
      { do: 'trimNotes', source: 'pattern-1', fromTick: 960, toTick: 2_880 },
      { do: 'deleteSpace', source: 'pattern-1', atTick: 960, lengthTicks: 1_920 },
    ]);
    // ⚠ The time it named is gone, so the selection goes with it.
    expect(useEditor.getState().timeSelection).toBeNull();
  });

  it('⛔ the chosen notes give the time; the roll washes it', () => {
    open([A, B], { selection: ['a', 'b'] });
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-edit'));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Choose the time of the chosen notes' }));
    expect(useEditor.getState().timeSelection).toEqual({ from: 0, to: 2_400 });
    const ctx = canvasSpy();
    paintRoll(
      ctx as unknown as CanvasRenderingContext2D,
      frameOf([], { timeSelection: { from: 0, to: 2_400 } }),
    );
    expect(ctx.fillRect.mock.calls.some(([x, , w]) => x === GUTTER_WIDTH && w === 240)).toBe(true);
  });
});

describe('⛔ groups: chosen, moved and deleted as one', () => {
  it('groups the chosen notes in the next free group, and ungroups them', async () => {
    open([{ ...A, group: 2 }, B, C], { selection: ['b', 'c'] });
    await settle(() => editor.groupSelection());
    expect(sent.at(-1)).toEqual({
      do: 'setNoteValues',
      source: 'pattern-1',
      field: 'group',
      values: [
        { note: 'b', value: 3 },
        { note: 'c', value: 3 },
      ],
    });
    open([{ ...A, group: 2 }, B], { selection: ['a'] });
    await settle(() => editor.ungroupSelection());
    expect(sent.at(-1)).toMatchObject({ field: 'group', values: [{ note: 'a', value: 0 }] });
  });

  it('a click on one note of a group chooses the group — and Delete takes it all', async () => {
    open([{ ...A, group: 1 }, B, { ...C, group: 1 }]);
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(100), clientY: rowY(60) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(100), clientY: rowY(60) });
    });
    expect([...useEditor.getState().selection].sort()).toEqual(['a', 'c']);
    await settle(() => {
      editor.runRollCommand({ kind: 'delete' });
    });
    expect(sent.at(-1)).toMatchObject({ do: 'removeNotes', notes: ['a', 'c'] });
  });
});

describe('⛔ scrub, follow, and the song markers in the roll', () => {
  it('a drag across the ruler sounds the note under it and moves the song there', () => {
    open();
    act(() => {
      useArrangement.setState({ clips: [{ ...clipAt(3_840) }] } as never);
    });
    render(<RollRuler />);
    const ruler = sized(screen.getByTestId('roll-ruler'));
    fireEvent.pointerDown(ruler, { button: 0, clientX: tickX(100), clientY: 5 });
    fireEvent.pointerMove(ruler, { button: 0, clientX: tickX(2_000), clientY: 5 });
    fireEvent.pointerUp(ruler, { button: 0, clientX: tickX(2_000), clientY: 5 });
    expect(sound.mock.calls.map(([, note]) => note)).toEqual(['a', 'b']);
    expect(silence).toHaveBeenCalled();
    // ⚠ On the song: the clip starts at bar two.
    const located = callBackend.mock.calls.filter(([command]) => command === 'transport_locate');
    expect(located.at(-1)?.[1]).toEqual({ subticks: (3_840 + 2_000) * 65_536 });
  });

  it("⛔ follow pages the roll to a playhead off its screen, and shares the arrangement's Follow", () => {
    expect(editor.followedScroll(500, 0, 1_000)).toBeNull();
    expect(editor.followedScroll(1_200, 0, 1_600)).toBeNull();
    expect(editor.followedScroll(2_000, 0, 1_600)).toBe(1_900);
    open();
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-follow'));
    expect(useFollowPlayhead.getState().following).toBe(false);
  });

  it("⛔ a marker put from the roll lands on the song, at the clip's place", async () => {
    open();
    act(() => {
      useArrangement.setState({ clips: [clipAt(3_840)], view: emptyView() } as never);
    });
    await settle(() => editor.addRollMarker(960, 'Hook'));
    expect(sent.at(-1)).toEqual({
      do: 'setMarkers',
      markers: [{ tick: 4_800, name: 'Hook', color: 0x00fb_bf24 }],
    });
    // ⚠ A rack part is on no timeline.
    open([A], {}, { clip: null });
    expect(await editor.addRollMarker(960, 'Hook')).toBe(false);
  });

  it('⛔ the markers are drawn through the roll', () => {
    const ctx = canvasSpy();
    paintRoll(
      ctx as unknown as CanvasRenderingContext2D,
      frameOf([], { markers: [{ tick: 960 }] }),
    );
    expect(ctx.moveTo.mock.calls.some(([x]) => x === tickX(960) + 0.5)).toBe(true);
  });

  // ⛔ R3-2 (488.2): the ruler moved the song's markers by `songOffset(view) ?? 0`, so a rack
  // part — on no timeline, which takes no marker and whose roll draws none — had every
  // marker of the song drawn over it, at ticks that mean nothing there.
  it('⛔ a rack part is on no timeline: its ruler draws none of the song’s markers', () => {
    const painted = paintedFrames();
    try {
      const drop = { ...emptyView(), markers: [{ tick: 960, name: 'Drop', color: 0 }] };
      act(() => {
        useArrangement.setState({ clips: [clipAt(0)], view: drop } as never);
      });
      open([A], {}, { clip: null });
      render(<RollRuler />);
      painted.measure(screen.getByTestId('roll-ruler'), 2_000, 24);
      painted.next();
      expect(painted.texts).not.toContain('Drop');

      // ⚠ The same marker over a placed clip's roll is drawn, named.
      cleanup();
      painted.texts.length = 0;
      open([A]);
      render(<RollRuler />);
      painted.measure(screen.getByTestId('roll-ruler'), 2_000, 24);
      painted.next();
      expect(painted.texts).toContain('Drop');
    } finally {
      painted.restore();
    }
  });

  // ⛔⛔ R3-4 (488.2): **the producer's scroll is theirs until the playhead comes back** — the
  // arrangement's own latch (`holdFollow`, its adversarial review's finding). The roll paged
  // back to the playhead on the very next frame, so with Follow on nobody could look at, or
  // edit, any other part of a pattern while it played.
  it('⛔ a scroll during playback keeps the view until the playhead comes back to it', () => {
    const painted = paintedFrames();
    const at = (tick: number, state: 'playing' | 'stopped' = 'playing'): void => {
      act(() => {
        useMeterState.setState({
          snapshot: { transport: { state, position: tick * SUBTICKS_PER_TICK } },
        } as never);
      });
    };
    try {
      act(() => {
        useArrangement.setState({ clips: [] } as never);
      });
      open([A], {}, { lengthTicks: 76_800, windowLengthTicks: 76_800 });
      at(40_000);
      render(<PianoRoll />);
      painted.measure(screen.getByTestId('pianoroll-canvas'), 2_000, 600);
      painted.next();
      // ⚠ Following: the roll paged to a playhead off its screen.
      const paged = useEditor.getState().scrollTicks;
      expect(paged).toBeGreaterThan(30_000);
      expect(paged).toBeLessThan(40_000);

      // The producer scrolls back to the start, the playhead still off it.
      act(() => {
        editor.scrollRollTicksBy(-paged);
      });
      painted.next();
      painted.next();
      expect(useEditor.getState().scrollTicks).toBe(0);

      // The playhead arriving in their view hands following back…
      at(5_000);
      painted.next();
      expect(useEditor.getState().scrollTicks).toBe(0);
      // …so leaving it again pages, as before.
      at(30_000);
      painted.next();
      expect(useEditor.getState().scrollTicks).toBeGreaterThan(25_000);

      // ⚠ A scroll while stopped holds nothing over to the next pass.
      at(30_000, 'stopped');
      act(() => {
        editor.scrollRollTicksBy(-useEditor.getState().scrollTicks);
      });
      painted.next();
      at(30_000);
      painted.next();
      expect(useEditor.getState().scrollTicks).toBeGreaterThan(25_000);
    } finally {
      painted.restore();
      act(() => {
        useMeterState.setState({ snapshot: null });
      });
    }
  });
});

describe('⛔ the finer snaps — and the two magnets', () => {
  it('a thirty-second, a sixteenth triplet and a sixth of a step', () => {
    open([], { snap: 'thirtysecond' });
    expect(editor.snapTicks()).toBe(120);
    open([], { snap: 'sixthBeat' });
    expect(editor.snapTicks()).toBe(160);
    open([], { snap: 'sixthStep' });
    expect(editor.snapTicks()).toBe(40);
  });

  it("events pull to another note's edge within the magnet, and the grid has the rest", () => {
    open([A, B], { snap: 'events' });
    // ⚠ 16 px at 0.1 px a tick is 160 ticks; past it, the zoom's grid (a 32nd, 12 px apart).
    expect(editor.snapTick(1_080)).toBe(960);
    expect(editor.snapTick(2_050)).toBe(1_920);
    expect(editor.snapTick(1_500)).toBe(1_560);
  });

  // ⛔⛔ R3-7 (488.2): **a dragged note lands ON the magnet** — its start on an edge, or its
  // end flush against one — and is never its own magnet: the arrangement's rule
  // (`landOnEvents`), which the roll's magnet is said to be. ▶ The roll pulled the POINTER
  // instead, and counted the dragged notes' own edges: a note grabbed by its middle landed
  // off every edge, by however far the press was from its start.
  it('⛔ a note dragged by its middle lands flush against another note’s edge', async () => {
    const left = fixtureNote({ id: 'l', startTick: 0, lengthTicks: 960, pitch: 60 });
    const right = fixtureNote({ id: 'r', startTick: 2_000, lengthTicks: 500, pitch: 64 });
    open([left, right], { snap: 'events' });
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    // Grabbed at tick 500, let go at 2 050: its end comes to 2 510, ten ticks past the
    // other's end — so it lands there, flush, and starts at 1 540.
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(500), clientY: rowY(60) });
      fireEvent.pointerMove(surface, { button: 0, clientX: tickX(1_200), clientY: rowY(60) });
      fireEvent.pointerMove(surface, { button: 0, clientX: tickX(2_050), clientY: rowY(60) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(2_050), clientY: rowY(60) });
    });
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'l', startTick: 1_540 }] },
    ]);
  });

  it("markers pull to the song's markers, moved to the clip", () => {
    open([], { snap: 'markers' });
    act(() => {
      useArrangement.setState({
        clips: [clipAt(3_840)],
        view: { ...emptyView(), markers: [{ tick: 3_840 + 1_000, name: 'Drop', color: 0 }] },
      } as never);
    });
    expect(editor.snapTick(1_100)).toBe(1_000);
  });
});

// ⛔⛔ R3-8 (488.2): **THE SNAP LANDS ON THE LINES THE GRID DRAWS.** TASK-437F made the grid the
// song's — its metre, moved to the clip's place — and left the snap counting 4/4 steps from the
// source's tick 0. In a 3/4 song, or in a clip not placed on the step, a note drawn, painted,
// pasted or rotated landed between the lines the roll drew for it.
describe('⛔ R3-8: the snap, the paint, the paste and the rotate keep to the grid drawn', () => {
  const WALTZ = { ...emptyView(), timeSigMap: [{ tick: 0, numerator: 3, denominator: 4 }] };

  function song(view: ReturnType<typeof emptyView>, clipStart = 0): void {
    act(() => {
      useArrangement.setState({ clips: [clipAt(clipStart)], view } as never);
    });
  }

  afterEach(() => {
    act(() => {
      useArrangement.setState({ clips: [], view: undefined } as never);
    });
  });

  it('in a 3/4 song, a step counts from each bar and the bar snap is the waltz’s bar', () => {
    song(WALTZ);
    open([], { snap: 'half' });
    // bar 2 starts at 2 880, and its half-note lines are 2 880 and 4 800
    expect(editor.snapTick(2_700)).toBe(2_880);
    expect(editor.snapTick(3_900)).toBe(4_800);
    open([], { snap: 'bar' });
    expect(editor.snapTick(3_000)).toBe(2_880);
    expect(editor.snapTick(4_400)).toBe(5_760);
  });

  it('in a clip placed on a beat, the bars are the song’s, moved to the clip', () => {
    // the clip starts on bar 1's second beat: the song's bar 2 is the source's 2 880
    song(emptyView(), 960);
    open([], { snap: 'bar' });
    expect(editor.snapTick(2_900)).toBe(2_880);
    expect(editor.snapTick(6_500)).toBe(6_720);
  });

  it('a click with the bar snap in 3/4 draws one waltz bar, from its line', async () => {
    song(WALTZ);
    open([], { snap: 'bar', tool: 'draw' });
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(3_000), clientY: rowY(64) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(3_000), clientY: rowY(64) });
    });
    expect(sent).toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 2_880, lengthTicks: 2_880, pitch: 64, velocity: 100 }],
      },
    ]);
  });

  it('a paint stroke fills the cells the grid draws, each to its next line', async () => {
    song(WALTZ);
    open([], { snap: 'half', tool: 'paint' });
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(100), clientY: rowY(64) });
      fireEvent.pointerMove(surface, { button: 0, clientX: tickX(5_000), clientY: rowY(64) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(5_000), clientY: rowY(64) });
    });
    expect(sent).toHaveLength(1);
    const notes = (sent[0] as { notes: { startTick: number; lengthTicks: number }[] }).notes;
    expect(notes.map((note) => [note.startTick, note.lengthTicks])).toEqual([
      [0, 1_920],
      [1_920, 960],
      [2_880, 1_920],
      [4_800, 960],
    ]);
  });

  it('a paste lands on the first bar line on screen, on the beat it was copied from', async () => {
    song(WALTZ);
    // ⚠ On bar 1's second beat.
    const beat = fixtureNote({ id: 'q', startTick: 960, lengthTicks: 480, pitch: 62 });
    open([beat], { selection: ['q'], scrollTicks: 100 });
    expect(editor.copySelection()).toBe(1);
    await settle(() => editor.pasteNotes());
    // the first bar line on screen is bar 2's, 2 880; its second beat is 3 840
    expect(sent.at(-1)).toMatchObject({ do: 'placeNotes', notes: [{ startTick: 3_840 }] });
  });

  it('a rotate wraps inside the bars the notes fill, as they are drawn', async () => {
    song(WALTZ);
    // bar 2 of a waltz, 2 880 to 5 760: its last beat rotated on by a quarter comes round
    const last = fixtureNote({ id: 'z', startTick: 4_800, lengthTicks: 960, pitch: 60 });
    const first = fixtureNote({ id: 'y', startTick: 2_880, lengthTicks: 960, pitch: 64 });
    open([first, last], { snap: 'quarter' });
    await settle(() => editor.rotateNotes(1));
    expect(sent).toEqual([
      {
        do: 'moveNotes',
        source: 'pattern-1',
        moves: [
          { note: 'y', startTick: 3_840 },
          { note: 'z', startTick: 2_880 },
        ],
      },
    ]);
  });

  it('⚠ the ruler numbers the song’s bars only — none for a bar before its start', () => {
    const painted = paintedFrames();
    try {
      song(emptyView());
      // ⚠ The clip at the song's start, its window from the source's bar 3: tick 0 of the
      // source sits two bars before the song.
      open([A], {}, { windowStartTick: 7_680 });
      render(<RollRuler />);
      painted.measure(screen.getByTestId('roll-ruler'), 2_000, 24);
      painted.next();
      expect(painted.texts).toEqual(['1', '2', '3', '4']);
    } finally {
      painted.restore();
    }
  });
});

// ⛔⛔ The verify pass's V-C (488.2): the drag, the nudge, One step and the click still had paths
// that measured the snap at the pointer, or a 4/4 bar, or a step from before the source's start.
describe('⛔ V-C: the drag, the nudge, One step and a click keep to the grid drawn', () => {
  const WALTZ = { ...emptyView(), timeSigMap: [{ tick: 0, numerator: 3, denominator: 4 }] };

  function song(view: ReturnType<typeof emptyView>, clipStart = 0): void {
    act(() => {
      useArrangement.setState({ clips: [clipAt(clipStart)], view } as never);
    });
  }

  afterEach(() => {
    act(() => {
      useArrangement.setState({ clips: [], view: undefined } as never);
    });
  });

  /** A grab drag of the note under `from` to `to`, at pitch `pitch`'s row. */
  async function dragNote(from: number, to: number, pitch: number): Promise<void> {
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(from), clientY: rowY(pitch) });
      fireEvent.pointerMove(surface, {
        button: 0,
        clientX: tickX((from + to) / 2),
        clientY: rowY(pitch),
      });
      fireEvent.pointerMove(surface, { button: 0, clientX: tickX(to), clientY: rowY(pitch) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(to), clientY: rowY(pitch) });
    });
  }

  // ⛔ VC-1: with no magnet in reach the drag fell back to `snapTick(to) - snapTick(from)` — the
  // POINTER snapped, to a magnet and to the dragged note's own edges, and no anchor for R3-8's
  // uneven cells. The arrangement's rule: the grabbed note's start lands on the grid drawn.
  it('VC-1: a drag in 3/4 with the half snap lands the note’s start on a drawn line', async () => {
    song(WALTZ);
    // the half's lines in a waltz: 0, 1 920, 2 880, 4 800
    const note = fixtureNote({ id: 'n', startTick: 0, lengthTicks: 1_920, pitch: 60 });
    open([note], { snap: 'half' });
    // grabbed at 1 000, dragged 2 000 on: its start comes to 2 000, nearest 1 920
    await dragNote(1_000, 3_000, 60);
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'n', startTick: 1_920 }] },
    ]);
  });

  it('VC-1: with a magnet snap and no magnet in reach, the start lands on the grid', async () => {
    // At 0.1 px a tick the Events snap's grid is 120 ticks and its reach 160.
    const left = fixtureNote({ id: 'l', startTick: 0, lengthTicks: 1_920, pitch: 60 });
    const right = fixtureNote({ id: 'r', startTick: 5_000, lengthTicks: 480, pitch: 64 });
    open([left, right], { snap: 'events' });
    // grabbed by its middle (960), let go at 4 960: its start comes to 4 000 and its end to
    // 5 920, neither in reach of an edge, so the grid: 3 960. (The pointer, pulled to the
    // other note's start at 5 000, made it 4 040: on no edge and off the grid.)
    await dragNote(960, 4_960, 60);
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'l', startTick: 3_960 }] },
    ]);
  });

  it('VC-1: a note is never its own magnet, even when nothing else is near', async () => {
    const short = fixtureNote({ id: 's', startTick: 0, lengthTicks: 240, pitch: 60 });
    open([short], { snap: 'events' });
    // grabbed at 120, its own start 120 ticks away: let go at 3 120, its start comes to 3 000
    await dragNote(120, 3_120, 60);
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 's', startTick: 3_000 }] },
    ]);
  });

  // ⛔ VC-4: the nudge and One step took a 4/4 bar for the bar snap in any metre.
  it('VC-4: with the bar snap in 3/4 the nudge moves a waltz bar, both ways', async () => {
    song(WALTZ);
    // on bar 3's line; each press starts from here (the view is not re-read)
    const note = fixtureNote({ id: 'n', startTick: 5_760, lengthTicks: 480, pitch: 60 });
    open([note], { snap: 'bar', selection: ['n'] });
    await settle(() => {
      editor.runRollCommand({ kind: 'nudge', steps: 1, lanes: 0, leap: false });
    });
    await settle(() => {
      editor.runRollCommand({ kind: 'nudge', steps: -1, lanes: 0, leap: false });
    });
    expect(sent).toEqual([
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'n', startTick: 8_640 }] },
      { do: 'moveNotes', source: 'pattern-1', moves: [{ note: 'n', startTick: 2_880 }] },
    ]);
  });

  it('VC-4: One step with the bar snap in 3/4 makes each note a waltz bar long', async () => {
    song(WALTZ);
    const note = fixtureNote({ id: 'n', startTick: 2_880, lengthTicks: 480, pitch: 60 });
    open([note], { snap: 'bar' });
    render(<Editor />);
    fireEvent.click(screen.getByTestId('roll-more'));
    await settle(() => {
      fireEvent.click(screen.getByTestId('roll-more-one-step'));
    });
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: [],
        transform: { do: 'fixLengths', ticks: 2_880 },
      },
    ]);
  });

  // ⛔ VC-5: a click with the bar snap in a clip placed mid-bar drew the whole bar from the
  // source's start — across the first bar line drawn. A paint stroke there already stopped at it.
  it('VC-5: a click by the source’s start in a clip on beat 2 draws to the first bar line', async () => {
    // 4/4, the clip on bar 1's second beat: the first bar line drawn is the source's 2 880
    song(emptyView(), 960);
    open([], { snap: 'bar', tool: 'draw' });
    render(<PianoRoll />);
    const surface = sized(screen.getByTestId('pianoroll-canvas'));
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(200), clientY: rowY(64) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(200), clientY: rowY(64) });
    });
    // …and a short draw-drag there, under a bar long, the same
    await settle(() => {
      fireEvent.pointerDown(surface, { button: 0, clientX: tickX(100), clientY: rowY(67) });
      fireEvent.pointerMove(surface, { button: 0, clientX: tickX(700), clientY: rowY(67) });
      fireEvent.pointerUp(surface, { button: 0, clientX: tickX(700), clientY: rowY(67) });
    });
    expect(sent).toEqual([
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 0, lengthTicks: 2_880, pitch: 64, velocity: 100 }],
      },
      {
        do: 'addNotes',
        source: 'pattern-1',
        notes: [{ startTick: 0, lengthTicks: 2_880, pitch: 67, velocity: 100 }],
      },
    ]);
  });
});

describe('⛔ an LFO for a CC lane: shape, rate and depth, written as points in one edit', () => {
  it('draws its wave', () => {
    const sine = editor.lfoPoints({ wave: 'sine', beats: 1, depth: 100 }, 0, 960, 960);
    expect(sine[0]?.value).toBe(64);
    expect(sine.find((point) => point.tick === 240)?.value).toBe(127);
    expect(sine.find((point) => point.tick === 720)?.value).toBe(0);
    const square = editor.lfoPoints({ wave: 'square', beats: 1, depth: 50 }, 0, 960, 960);
    expect(new Set(square.map((point) => point.value))).toEqual(new Set([95, 32]));
    const saw = editor.lfoPoints({ wave: 'saw', beats: 2, depth: 100 }, 0, 1_920, 960);
    expect(
      saw
        .slice(0, 32)
        .every((point, at, all) => at === 0 || point.value >= (all[at - 1]?.value ?? 0)),
    ).toBe(true);
  });

  it('⛔ TASK-679I: a note lane fills each bar with light, never a flat block, and caps it', () => {
    const painted = paintedFrames();
    try {
      open([A, B, C]);
      render(<VelocityLane />);
      const surface = document.querySelector<HTMLElement>('.wavelyne-roll-velocity');
      if (surface === null) throw new Error('no velocity lane');
      painted.measure(surface, 1_200, 80);
      painted.next();
      // ⚠ Past the gutter: the lane's own ground and border are flat fills of their own.
      const bars = painted.rects.filter(
        ({ at }) => (at[3] ?? 0) > 1 && (at[0] ?? 0) >= GUTTER_WIDTH,
      );
      expect(bars).toHaveLength(3);
      expect(bars.every(({ style }) => typeof style === 'object')).toBe(true);
      // ⚠ And a lit cap, one pixel tall, on each.
      const caps = painted.rects.filter(({ at }) => at[3] === 1 && (at[0] ?? 0) >= GUTTER_WIDTH);
      expect(caps).toHaveLength(3);
    } finally {
      painted.restore();
    }
  });

  it('⛔ TASK-679I: the lane is drawn in the fleet pen: filled with light under a lit line', () => {
    const painted = paintedFrames();
    try {
      open(
        [],
        {},
        {
          ccLanes: [
            {
              controller: 74,
              points: [
                { tick: 0, value: 10 },
                { tick: 1_200, value: 99 },
                { tick: 3_000, value: 20 },
              ],
            },
          ],
        },
      );
      render(<CcLane controller={74} />);
      const surface = document.querySelector<HTMLElement>('.wavelyne-roll-cc-surface');
      if (surface === null) throw new Error('no CC lane surface');
      painted.measure(surface, 1_200, 80);
      painted.next();
      expect(painted.fills.some((path) => path instanceof Path2D)).toBe(true);
      expect(painted.lit.some((path) => path instanceof Path2D)).toBe(true);
    } finally {
      painted.restore();
    }
  });

  it('the lane writes it over the time selection, its points outside kept, as one edit', async () => {
    open(
      [],
      {
        timeSelection: { from: 960, to: 1_920 },
        lfo: { wave: 'triangle', beats: 0.5, depth: 100 },
      },
      {
        ccLanes: [
          {
            controller: 74,
            points: [
              { tick: 0, value: 10 },
              { tick: 1_200, value: 99 },
              { tick: 3_000, value: 20 },
            ],
          },
        ],
      },
    );
    render(<CcLane controller={74} />);
    await settle(() => {
      fireEvent.click(screen.getByTestId('roll-cc-lfo-74'));
    });
    expect(sent).toHaveLength(1);
    const edit = sent[0] as {
      do: string;
      controller: number;
      points: { tick: number; value: number }[];
    };
    expect(edit.do).toBe('setCcLane');
    expect(edit.controller).toBe(74);
    expect(edit.points[0]).toEqual({ tick: 0, value: 10 });
    expect(edit.points.at(-1)).toEqual({ tick: 3_000, value: 20 });
    expect(edit.points.some((point) => point.tick === 1_200 && point.value === 99)).toBe(false);
    expect(
      edit.points.filter((point) => point.tick >= 960 && point.tick <= 1_920).length,
    ).toBeGreaterThan(10);
  });
});

// ── helpers ─────────────────────────────────────────────────────────────────────────────

function clipAt(startTick: number) {
  return {
    id: 'clip-1',
    trackId: 'track-1',
    startTick,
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
  };
}

/**
 * ⚠ jsdom lays nothing out and paints nothing: a box given a size (`prepareCanvas` reads
 * it), a 2D context that records the words drawn, and the animation frames run by hand.
 */
function paintedFrames() {
  const texts: string[] = [];
  /** The shapes filled and the kept paths stroked (the fleet pen's light and its lit lines). */
  const fills: unknown[] = [];
  const lit: unknown[] = [];
  /** Every rectangle filled, with the style it was filled with. */
  const rects: { style: unknown; at: number[] }[] = [];
  const store: Record<string | symbol, unknown> = {};
  const context = new Proxy(store, {
    get: (target, key) => {
      if (key in target) return target[key];
      if (key === 'fillText') return (text: string) => texts.push(text);
      if (key === 'fill') return (path?: unknown) => fills.push(path);
      if (key === 'fillRect') {
        return (...at: number[]) => rects.push({ style: target.fillStyle, at });
      }
      if (key === 'stroke') {
        return (path?: unknown) => {
          if (path !== undefined) lit.push(path);
        };
      }
      if (key === 'measureText') return () => ({ width: 10 });
      // ⚠ The fleet pen's light (TASK-679I) is a gradient with stops.
      if (key === 'createLinearGradient') return () => ({ addColorStop: () => {} });
      return () => {};
    },
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  });
  const drawn = vi
    .spyOn(HTMLCanvasElement.prototype, 'getContext')
    .mockImplementation((() => context) as unknown as HTMLCanvasElement['getContext']);
  let frames: FrameRequestCallback[] = [];
  const paced = vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    frames.push(run);
    return frames.length;
  });
  return {
    texts,
    fills,
    lit,
    rects,
    measure(element: HTMLElement, width: number, height: number): void {
      sized(element, height);
      Object.defineProperty(element, 'clientWidth', { configurable: true, value: width });
      Object.defineProperty(element, 'clientHeight', { configurable: true, value: height });
    },
    next(): void {
      const due = frames;
      frames = [];
      act(() => {
        for (const run of due) run(performance.now());
      });
    },
    restore(): void {
      drawn.mockRestore();
      paced.mockRestore();
    },
  };
}

function canvasSpy() {
  const noop = (..._at: number[]) => {};
  return {
    clearRect: vi.fn(noop),
    fillRect: vi.fn(noop),
    strokeRect: vi.fn(noop),
    fillText: vi.fn((_text: string, ..._at: number[]) => {}),
    beginPath: vi.fn(noop),
    moveTo: vi.fn(noop),
    lineTo: vi.fn(noop),
    quadraticCurveTo: vi.fn(noop),
    closePath: vi.fn(noop),
    stroke: vi.fn(noop),
    fill: vi.fn(noop),
    save: vi.fn(noop),
    restore: vi.fn(noop),
    setLineDash: vi.fn((_dash: number[]) => {}),
    measureText: vi.fn((_text: string) => ({ width: 10 })),
    fillStyle: '',
    strokeStyle: '',
    globalAlpha: 1,
    lineWidth: 1,
    font: '',
    textBaseline: '',
  };
}

function frameOf(
  notes: readonly EditorNote[],
  over: Partial<Parameters<typeof paintRoll>[1]> = {},
): Parameters<typeof paintRoll>[1] {
  const palette = new Proxy({}, { get: () => '#888' }) as Parameters<
    typeof paintRoll
  >[1]['palette'];
  return {
    layout: {
      rows: rowsOf({ root: 0, kind: 'major' }, false),
      rowHeight: ROW_HEIGHT,
      scrollY: 0,
      scrollTicks: 0,
      pixelsPerTick: PIXELS_PER_TICK,
    },
    palette,
    width: 2_000,
    height: 3_000,
    notes,
    ghosts: [],
    selection: new Set(),
    scale: { root: 0, kind: 'major' },
    lengthTicks: 3_840,
    ppq: 960,
    gridTicks: 960,
    signatures: [],
    offset: 0,
    grid: { bar: '#111', beat: '#222', step: '#333', shade: '#444', colours: [] } as never,
    marquee: null,
    windowStartTick: 0,
    windowLengthTicks: 3_840,
    ...over,
  };
}

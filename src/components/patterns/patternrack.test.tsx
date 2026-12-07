/**
 * ⛔⛔ **THE PATTERN RACK, DRIVEN** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
 * FL Studio and add as many different patterns as you want and rename the rows
 * in your patterns, and add as many rows to each pattern as you want"*, and
 * *"you should be able to edit each row in the pattern separately"*.
 *
 * # ⛔⛔ THE CASE THAT MATTERS MOST IS THAT IT IS REACHABLE AT ALL
 *
 * ⚠ **`RoomPanel` was written, tested and reachable by nobody** — its `Region`
 * passed no children, and the whole of Phase 9 was invisible while every unit
 * test stayed green. That is the FIFTEENTH recorded instance in this project of
 * a mechanism that is correct with nothing calling it. ▶ So
 * `the_rack_is_reachable_from_the_frame` renders the real `AppFrame` and looks
 * for the rack in it, which is the only kind of check that can see this.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackView } from '../../bindings/PatternRackView';

/** ⚠ A pattern's length, grid and swing (TASK-387B) — one bar of sixteenths. */
const SHAPE = {
  bars: 1,
  grid: 16,
  lengthTicks: 3840,
  stepTicks: 240,
  steps: 16,
  swing: 0,
  maxSteps: 256,
  barSteps: 16,
} as const;

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: { view: null as PatternRackView | null, error: undefined as string | undefined },
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(name === 'pattern_rack' ? reply.view : undefined);
  }),
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(
      reply.error === undefined ? { value: undefined } : { error: reply.error },
    );
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('react-i18next', () => ({
  // ⚠ Every key answers with itself, as it always has — **except**
  // `patterns.newName`, which is rendered. ▶ A name is the one thing *New
  // pattern* computes rather than looks up, and a `t` that answered the bare key
  // for it would make every generated name identical, which is precisely the
  // collision the case below exists to catch.
  useTranslation: () => ({
    t: (key: string, opts?: { readonly number?: number }) =>
      key === 'patterns.newName' ? `Pattern ${String(opts?.number)}` : key,
  }),
}));

const { PatternRack } = await import('./PatternRack');
const { resetPatternRackForTest, usePatternRack } = await import('../../state/patternrack');
const { useProject } = await import('../../state/project');

/** A rack with one pattern, two rows, and a spare track to add. */
function aRack(): PatternRackView {
  return {
    patterns: [
      {
        id: 'pattern-1',
        name: 'Verse',
        rows: [
          {
            track: 'track-drums',
            name: 'Drums',
            kind: 'midi',
            devices: 2,
            clip: 'clip-1',
            clipName: 'Drum part',
            // ⚠ A MIDI clip on a drum-kit track, so this row must open the
            // GRID rather than the roll — which is the routing the rack used to
            // get wrong for every row.
            clipContent: 'midi',
            drumKit: true,
            // ⚠ Three notes rising, so the strip has a SHAPE to draw and a
            // test can tell an upside-down one from a right-way-up one.
            sketch: [
              { at: 0, len: 0.25, pitch: 0 },
              { at: 0.25, len: 0.25, pitch: 0.5 },
              { at: 0.5, len: 0.5, pitch: 1 },
            ],
            choices: [
              { id: 'clip-1', name: 'Drum part' },
              { id: 'clip-2', name: 'Fill' },
            ],
            // ⚠ A MIDI row with material — the only one of the three that can
            // be placed on the timeline.
            source: 'source-drums',
            lengthTicks: 3840,
            // ⚠ A row from before parts: it plays its clip (TASK-387B keeps
            // that working), and the dropdown offers the clip's notes.
            part: null,
            parts: [{ id: 'source-drums', name: 'Drum part' }],
            steps: null,
            parked: false,
          },
          {
            track: 'track-vox',
            name: 'Vox',
            kind: 'audio',
            devices: 0,
            clip: 'clip-vox',
            clipName: 'Take 3',
            // ⚠ An AUDIO row. It must reach the waveform editor, never the
            // piano roll — see the routing case below.
            clipContent: 'audio',
            drumKit: false,
            // ⚠ Audio has no notes to sketch — the strip draws a block.
            sketch: [],
            choices: [
              { id: 'clip-vox', name: 'Take 3' },
              { id: 'clip-vox-2', name: 'Take 4' },
            ],
            // ⚠ Audio: a clip, and so a length, but no pattern to point at.
            source: null,
            lengthTicks: 3840,
            part: null,
            parts: [],
            steps: null,
            parked: false,
          },
          {
            track: 'track-bass',
            name: 'Bass',
            kind: 'midi',
            devices: 1,
            clip: null,
            clipName: null,
            // ⚠ An empty row: nothing to open, and `openRow` must refuse it.
            clipContent: null,
            drumKit: false,
            sketch: [],
            choices: [{ id: 'clip-3', name: 'Bass part' }],
            // ⚠ Empty: nothing to place, and nothing to measure.
            source: null,
            lengthTicks: null,
            part: null,
            parts: [],
            steps: null,
            parked: false,
          },
        ],
        bars: 1,
        grid: 16,
        lengthTicks: 3840,
        stepTicks: 240,
        steps: 16,
        swing: 0,
        maxSteps: 256,
        barSteps: 16,
      },
    ],
    tracks: [
      { id: 'track-drums', name: 'Drums', kind: 'midi' },
      { id: 'track-bass', name: 'Bass', kind: 'midi' },
      { id: 'track-vox', name: 'Vox', kind: 'audio' },
      // ⚠ The spare one. Every other track here is already a row, and *"only
      // tracks that are NOT already rows"* needs something left to offer.
      { id: 'track-keys', name: 'Keys', kind: 'midi' },
    ],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

/** What `pattern_rack_edit` was asked to do, if anything. */
function edited(): Record<string, unknown> | undefined {
  const ask = asks.find((one) => one.name === 'pattern_rack_edit');
  return ask?.args?.edit as Record<string, unknown> | undefined;
}

/**
 * The arrangement edit the rack sent, if any.
 *
 * ⚠ A **different** door from {@link edited}: the rack commits its own
 * gestures through `pattern_rack_edit`, but putting a pattern on the timeline is
 * an arrangement edit and must go through the arrangement's one door rather than
 * grow a second one inside the rack.
 */
function placed(): Record<string, unknown> | undefined {
  const ask = asks.find((one) => one.name === 'arrangement_edit');
  return ask?.args?.edit as Record<string, unknown> | undefined;
}

/** Renders the rack and waits for the first read to land. */
async function open(): Promise<void> {
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('pattern-rack')).toBeInTheDocument();
  });
}

describe('⛔ the pattern rack', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.view = aRack();
    reply.error = undefined;
    resetPatternRackForTest();
  });

  it('draws a row per row, with the TRACK’s name and device count', async () => {
    // ⛔ A row IS a track — its name and its chain are the track's, read from
    // the view rather than stored twice.
    await open();
    expect(screen.getByTestId('pattern-row-track-drums')).toBeInTheDocument();
    expect(screen.getByTestId('pattern-row-track-bass')).toBeInTheDocument();
    expect(screen.getByTestId('pattern-row-devices-track-drums').textContent).toContain('2');
  });

  it('⛔⛔ opening a row asks the EDITOR, not a second one of its own', async () => {
    // ⛔ *"Just as detailed as FL Studio or Ableton's editors"* is an argument
    // FOR reuse: the piano roll is already at that depth, so the row opens it.
    // ▶ A second, shallower editor drawn in this panel would be this codebase's
    // signature defect.
    await open();
    fireEvent.click(screen.getByTestId('pattern-row-open-track-drums'));
    await waitFor(() => {
      expect(asks.some((one) => one.name === 'editor_view')).toBe(true);
    });
    const ask = asks.find((one) => one.name === 'editor_view');
    // ⚠ **`ghostOf` rides along from B5-1**, and a clip OPENING always asks for
    // none: `OPENING` resets the choice, so sending the store's current value
    // would draw the previous clip's ghosts for one frame.
    expect(ask?.args).toEqual({ clip: 'clip-1', ghostOf: { of: 'none' } });
  });

  it('⛔⛔ a row SHOWS what it plays, not just what it is called', async () => {
    // ▶ Owner, 2026-09-16: the rack should read like Ableton's or FL Studio's.
    // What makes those readable is that a row shows its PART at a glance.
    await open();
    const strip = screen.getByTestId('pattern-strip-track-drums');
    const notes = strip.querySelectorAll('.wavelyne-pattern-strip-note');
    expect(notes).toHaveLength(3);

    // ⛔⛔ **THE HIGHEST NOTE IS AT THE TOP.** ⚠ `pitch` is 1 for the highest,
    // so it has to become a SMALL `top`. Using it as `top` directly — or as
    // `bottom` — draws every part upside down, which reads as a different
    // melody rather than as a bug.
    const tops = [...notes].map((note) => (note as HTMLElement).style.top);
    expect(tops).toEqual(['100%', '50%', '0%']);
  });

  it('⚠ an audio row draws a block with its name, not an empty strip', async () => {
    // ⛔ A 200px waveform that is not the audio editor's waveform would be a
    // second, worse answer to the same question. The real one is a
    // double-click away.
    await open();
    const strip = screen.getByTestId('pattern-strip-track-vox');
    expect(strip.querySelectorAll('.wavelyne-pattern-strip-note')).toHaveLength(0);
    expect(strip.textContent).toContain('Take 3');
  });

  it('⚠ an empty row says so rather than drawing nothing', async () => {
    await open();
    const strip = screen.getByTestId('pattern-strip-track-bass');
    expect(strip.getAttribute('data-empty')).toBe('true');
  });

  it('⛔⛔ an AUDIO row opens the waveform editor, not the piano roll', async () => {
    // ▶ **THE DEFECT THIS CATCHES SHIPPED.** The row's *Edit* button called
    // `openClip` — `state/editor.ts`' piano roll — for every row regardless of
    // what the row held. So an audio row opened a piano roll on a waveform and
    // a drum row opened the roll instead of the grid.
    //
    // ⚠ `components/editors/routing.ts` is the ONE place that decides, and its
    // header says why: a second surface that opens clips *"would then have to
    // make the same decision again and could make it differently"*. The rack
    // was that second surface.
    await open();
    asks.length = 0;
    fireEvent.click(screen.getByTestId('pattern-row-open-track-vox'));
    await waitFor(() => {
      expect(asks.some((one) => one.name === 'audio_editor_view')).toBe(true);
    });
    // ⛔ And it did NOT open a piano roll on a waveform.
    expect(asks.some((one) => one.name === 'editor_view')).toBe(false);
    expect(asks.find((one) => one.name === 'audio_editor_view')?.args).toMatchObject({
      clip: 'clip-vox',
    });
  });

  it('⚠ a row with nothing in it cannot be opened', async () => {
    // ▶ There is no material to open, and a button that does nothing is worse
    // than one that is not offered.
    await open();
    expect(screen.getByTestId('pattern-row-open-track-bass')).toBeDisabled();
  });

  it('adds a pattern through the one door', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.kind).toBe('addPattern');
  });

  /**
   * ⛔⛔ **THE NAME MUST NOT ALREADY BE TAKEN.**
   *
   * ▶ The count is not a fresh number. Over *Pattern 1 / 2 / 3* with
   * *Pattern 2* deleted, `patterns.length + 1` is **3** — so *New pattern*
   * minted a second *Pattern 3*, and the comment that stood beside it claimed
   * this shape was what prevented that.
   *
   * ⚠ It matters because the chooser lists patterns **by name**: two that
   * share one are indistinguishable in the only place a producer picks between
   * them.
   */
  it('⛔⛔ does not name a new pattern after one that already exists', async () => {
    reply.view = {
      ...aRack(),
      // Two patterns, numbered 1 and 3 — the shape left behind by deleting
      // the second of three.
      patterns: [
        { id: 'pattern-1', name: 'Pattern 1', rows: [], ...SHAPE },
        { id: 'pattern-3', name: 'Pattern 3', rows: [], ...SHAPE },
      ],
    };
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });

    const names = ['Pattern 1', 'Pattern 3'];
    expect(names).not.toContain(edited()?.name);
  });

  /**
   * ⛔ **Counts on from the highest number in use, never back into a gap.**
   *
   * ▶ The comment on `freshName` said so and the code did not: it started from
   * `patterns.length + 1`, so over *Pattern 1* and *Pattern 5* it minted
   * *Pattern 3* — a name a producer deleted, now on a different part.
   */
  it('⛔ names a new pattern after the highest number in use, not into a gap', async () => {
    reply.view = {
      ...aRack(),
      patterns: [
        { id: 'pattern-1', name: 'Pattern 1', rows: [], ...SHAPE },
        { id: 'pattern-5', name: 'Pattern 5', rows: [], ...SHAPE },
      ],
    };
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.name).toBe('Pattern 6');
  });

  /**
   * ⛔⛔ **THE RACK FOLLOWS THE PROJECT, NOT ONLY ITS OWN EDITS.**
   *
   * ▶ CR6: the rack was read once on mount and after its own edits — so an
   * undo, a redo, a peer's edit, a project opened or a track renamed in the
   * mixer left it drawing a project that no longer existed.
   */
  it('⛔⛔ re-reads when the project moves, and keeps the open pattern', async () => {
    await open();
    expect(screen.getByTestId('pattern-open')).toHaveValue('Verse');

    // Somebody else's edit: the pattern is renamed, and a new one lands FIRST —
    // so "keep the open one" cannot be passed by falling back to `patterns[0]`.
    const renamed = aRack();
    const verse = renamed.patterns[0];
    if (verse === undefined) throw new Error('the fixture lost its pattern');
    reply.view = {
      ...renamed,
      patterns: [
        { id: 'pattern-0', name: 'Intro', rows: [], ...SHAPE },
        { ...verse, name: 'Hook' },
      ],
    };
    asks.length = 0;

    act(() => {
      // ⚠ What every absorb does — undo, redo, a peer's operation, an open.
      useProject.setState({
        summary: {
          name: 'Untitled',
          path: null,
          dirty: true,
          readOnly: false,
          trackCount: 4,
          clipCount: 3,
          patternCount: 2,
          canUndo: true,
          canRedo: false,
          undoLabelKey: null,
          redoLabelKey: null,
          operations: 7,
          flushIntervalMs: 3000,
        },
      });
    });

    await waitFor(() => {
      expect(screen.getByTestId('pattern-open'), 'the rack was not re-read').toHaveValue('Hook');
    });
    expect(usePatternRack.getState().open).toBe('pattern-1');
  });

  /**
   * ⛔ **A row whose clip was deleted cannot offer to open it.** ▶ The view
   * still names the clip id and has no content for it, so *Edit* was live and
   * `openRow` returned early — a button that did nothing, with nothing saying
   * why.
   */
  it('⛔ a row whose clip is gone has no live Edit, and says why', async () => {
    const view = aRack();
    const verse = view.patterns[0];
    if (verse === undefined) throw new Error('the fixture lost its pattern');
    reply.view = {
      ...view,
      patterns: [
        {
          ...verse,
          rows: verse.rows.map((row) =>
            row.track === 'track-drums'
              ? {
                  ...row,
                  clip: 'clip-deleted',
                  clipName: null,
                  clipContent: null,
                  sketch: [],
                  source: null,
                  lengthTicks: null,
                }
              : row,
          ),
        },
      ],
    };
    await open();
    const edit = screen.getByTestId('pattern-row-open-track-drums');
    expect(edit, 'Edit is live over a clip that no longer exists').toBeDisabled();
    expect(edit).toHaveAttribute('title', 'patterns.clipGone');
  });

  /**
   * ⛔ C14 (488.2): **a row whose clip is PARKED in another arrangement has no
   * live Edit either, and says why.** ▶ The row plays and draws its clip (C11),
   * but the editor opens clips on the timeline only, so Edit answered *"there is
   * no such clip"*. ⚠ The row's double-click and its steps open through the same
   * `openRow`, so neither may reach the editor.
   */
  it('⛔ a row whose clip is parked in another arrangement has no live Edit, and says why', async () => {
    const view = aRack();
    const verse = view.patterns[0];
    if (verse === undefined) throw new Error('the fixture lost its pattern');
    reply.view = {
      ...view,
      patterns: [
        {
          ...verse,
          rows: verse.rows.map((row) =>
            row.track === 'track-drums' ? { ...row, parked: true } : row,
          ),
        },
      ],
    };
    await open();
    const edit = screen.getByTestId('pattern-row-open-track-drums');
    expect(edit, 'Edit is live over a clip parked in another arrangement').toBeDisabled();
    expect(edit).toHaveAttribute('title', 'patterns.clipParked');
    asks.length = 0;
    fireEvent.click(edit);
    fireEvent.doubleClick(screen.getByTestId('pattern-row-track-drums'));
    // ⚠ A row on the timeline still opens, with the plain title, and its open is
    // the point by which a parked row's open would have asked too.
    const vox = screen.getByTestId('pattern-row-open-track-vox');
    expect(vox).toBeEnabled();
    expect(vox).toHaveAttribute('title', 'patterns.edit');
    fireEvent.click(vox);
    await waitFor(() => {
      expect(asks.some((one) => one.name === 'audio_editor_view')).toBe(true);
    });
    await new Promise((settle) => setTimeout(settle, 0));
    expect(
      asks.filter((one) => one.name === 'editor_view'),
      'a parked row opened an editor',
    ).toEqual([]);
  });

  /**
   * ⛔ **An empty name is refused, not committed.** ▶ Rust takes any string it
   * is given, so `"   "` became a pattern with no name — a blank row in the only
   * list a producer picks patterns from.
   */
  it('⛔ refuses an empty name and keeps the old one', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const field = await screen.findByTestId('pattern-rename-field');
    fireEvent.change(field, { target: { value: '   ' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await Promise.resolve();
    expect(edited(), 'an empty name was committed').toBeUndefined();
    expect(screen.getByTestId('pattern-open')).toHaveValue('Verse');
  });

  it('⛔ caps the name at the field, and trims what it commits', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const field = await screen.findByTestId('pattern-rename-field');
    expect(field, 'the rename field has no length cap').toHaveAttribute('maxLength', '64');

    fireEvent.change(field, { target: { value: '  Chorus  ' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.name).toBe('Chorus');
  });

  /**
   * ⛔⛔ **THE GESTURE THAT DID NOT EXIST: GETTING A PATTERN ONTO THE
   * TIMELINE.**
   *
   * ▶ `ClipContent::Midi` has been a live reference since TASK-037A, and until
   * 2026-09-19 **nothing on the page could make a second placement of
   * anything** — `ArrangementEdit::PlacePattern` always minted a new empty
   * source. A producer could build a pattern in this rack and had no way to put
   * it in the song. ⚠ That is the signature defect of this codebase at feature
   * scale: a model that could do it, and no door.
   *
   * ⛔ **What is asserted is that the SOURCE travels.** An edit that arrived
   * with `source: null` would still place a clip, still look right on the
   * timeline, and be a copy — silently voiding the reuse.
   */
  it('⛔⛔ places a row’s pattern on the timeline, BY REFERENCE', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-row-place-track-drums'));
    await waitFor(() => {
      expect(placed()).toBeDefined();
    });

    expect(placed()).toMatchObject({
      do: 'placePattern',
      track: 'track-drums',
      // ⚠ The row’s OWN pattern, which is the whole point.
      source: 'source-drums',
      // ⚠ And its own length, rather than a guessed bar.
      lengthTicks: 3840,
      // ⚠ No engine in a unit test, so the playhead reads `null` and bar one
      // is the answer — see `placeRow`.
      startTick: 0,
    });
  });

  /**
   * ⚠ **A row with nothing to place cannot offer to place it.** ▶ An audio row
   * and an empty one both answer `source: null`, and a control that sends an
   * edit the model will refuse is a button that appears to do nothing.
   */
  it.each([
    ['an audio row', 'track-vox'],
    ['an empty row', 'track-bass'],
  ])('⚠ %s has nothing to place, and says so', async (_what, track) => {
    await open();
    expect(screen.getByTestId(`pattern-row-place-${track}`)).toBeDisabled();
  });

  it('adds a row, and offers only tracks that are NOT already rows', async () => {
    // ⚠ The model refuses a second row for one track, so offering one would be
    // a control whose only outcome is a refusal. ⛔ TASK-398C: the list is
    // the "+" key's now, at the bottom left.
    await open();
    fireEvent.click(screen.getByTestId('pattern-plus'));
    const offered = [
      ...screen.getByTestId('pattern-plus-tracks').querySelectorAll('[data-testid]'),
    ].map((choice) => choice.getAttribute('data-testid'));
    expect(offered).toEqual(['pattern-plus-track-track-keys']);

    fireEvent.click(screen.getByTestId('pattern-plus-track-track-keys'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'addRow',
      pattern: 'pattern-1',
      track: 'track-keys',
    });
  });

  it('removes a row through the one door', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-row-remove-track-bass'));
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'removeRow',
      pattern: 'pattern-1',
      track: 'track-bass',
    });
  });

  it('⛔⛔ a row can be GIVEN material — the control that did not exist', async () => {
    // ⛔ **`setRowClip` had a binding, a command, a `gesture` arm and validation
    // — and NO CALLER.** ▶ The signature defect of this codebase, written into
    // the feature meant to demonstrate the opposite: a producer added a row and
    // it said *"Nothing yet"* for ever. ⚠ This is the gate whose absence let
    // that ship.
    //
    // ⚠ TASK-387B: **an AUDIO row's** control now — a MIDI row chooses a PART
    // (the case after the next), because a MIDI row owns its notes from the
    // start. An audio row's material is still a clip on its track.
    await open();
    fireEvent.change(screen.getByTestId('pattern-row-clip-track-vox'), {
      target: { value: 'clip-vox-2' },
    });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'setRowClip',
      pattern: 'pattern-1',
      track: 'track-vox',
      clip: 'clip-vox-2',
    });
  });

  it('⚠ and EMPTIED again — the way back matters', async () => {
    // ▶ A producer who put the wrong part on a row needs to take it off, and a
    // control that can only fill is half a control.
    // ⚠ TASK-387B: an audio row's, as above.
    await open();
    fireEvent.change(screen.getByTestId('pattern-row-clip-track-vox'), {
      target: { value: '' },
    });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()?.clip).toBeNull();
  });

  it('⛔⛔ a MIDI row chooses its PART — links one, or takes a fresh one', async () => {
    // ⛔ TASK-387B: the dropdown stays, *to use another part instead* — a part
    // played on this track, or this track's row in another pattern (one part,
    // two patterns, one edit changes both) — or a fresh empty one.
    await open();
    const options = [
      ...screen.getByTestId('pattern-row-clip-track-drums').querySelectorAll('option'),
    ].map((option) => option.getAttribute('value'));
    expect(options).toEqual(['source-drums', '__fresh__']);
    fireEvent.change(screen.getByTestId('pattern-row-clip-track-drums'), {
      target: { value: '__fresh__' },
    });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'setRowPart',
      pattern: 'pattern-1',
      track: 'track-drums',
      part: null,
    });
  });

  it('⚠ a row is offered its OWN track’s material, and nothing else', async () => {
    // ⛔ A row is a track: the pattern chooses which of that instrument's parts
    // it plays. Offering another track's clips would let a producer point the
    // drums row at the bass part by accident.
    // ⚠ TASK-387B: an audio row's clips; a MIDI row's parts are the case above.
    await open();
    const options = [
      ...screen.getByTestId('pattern-row-clip-track-vox').querySelectorAll('option'),
    ].map((option) => option.getAttribute('value'));
    expect(options).toEqual(['', 'clip-vox', 'clip-vox-2']);
  });

  it('⚠ the first row cannot be moved up', async () => {
    await open();
    expect(screen.getByTestId('pattern-row-up-track-drums')).toBeDisabled();
    expect(screen.getByTestId('pattern-row-up-track-bass')).not.toBeDisabled();
  });

  /**
   * ⛔ **398.2 T5 — a name cut inside an emoji.** ▶ The cap counted UTF-16 units, so a name whose
   * 64th character is astral (one a peer or a file gave it: the field's own `maxLength` caps only
   * typing) was cut in half of it, a lone surrogate the IPC refuses. ⚠ Watched failing: the name
   * sent ended in `\uD83C`.
   */
  it('⛔ cuts a long name by characters, never inside one', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const field = await screen.findByTestId('pattern-rename-field');
    fireEvent.change(field, { target: { value: `${'a'.repeat(63)}🎹 Chorus` } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    const { name } = edited() as { name: string };
    expect(name).toBe(`${'a'.repeat(63)}🎹`);
    // ⚠ `encodeURIComponent` throws on a lone surrogate, as the IPC's UTF-8 does.
    expect(() => encodeURIComponent(name), 'a lone surrogate was sent').not.toThrow();
  });

  it('renames a pattern on Enter, and abandons it on Escape', async () => {
    await open();
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const field = await screen.findByTestId('pattern-rename-field');

    fireEvent.change(field, { target: { value: 'Chorus' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await waitFor(() => {
      expect(edited()).toBeDefined();
    });
    expect(edited()).toEqual({
      kind: 'renamePattern',
      pattern: 'pattern-1',
      name: 'Chorus',
    });

    // ⚠ And Escape writes nothing — a rename a producer changed their mind
    // about must not land.
    asks.length = 0;
    fireEvent.click(screen.getByTestId('pattern-rename'));
    const again = await screen.findByTestId('pattern-rename-field');
    fireEvent.change(again, { target: { value: 'Nope' } });
    fireEvent.keyDown(again, { key: 'Escape' });
    expect(edited()).toBeUndefined();
  });

  it('⛔ a refusal is SHOWN, because every one of them is a sentence', async () => {
    // ▶ *"That track is already a row of this pattern"* is not an error, it is
    // an answer — and swallowing it leaves a control that appears to do nothing.
    reply.error = 'that track is already a row of this pattern';
    await open();
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(screen.getByTestId('pattern-rack-problem')).toBeInTheDocument();
    });
    expect(screen.getByTestId('pattern-rack-problem').textContent).toContain('already a row');
  });

  describe('⛔ the four states, each drawn as itself', () => {
    it('reading — before the first answer', () => {
      // ⚠ The lesson TASK-142 recorded: a read in flight and a project with no
      // patterns are different answers and must not share a picture.
      render(<PatternRack />);
      expect(screen.getByTestId('pattern-rack-reading')).toBeInTheDocument();
    });

    it('empty — a project with no patterns says so, and offers the one gesture', async () => {
      reply.view = { ...aRack(), patterns: [] };
      await open();
      expect(screen.getByTestId('pattern-rack-empty')).toBeInTheDocument();
      expect(screen.getByTestId('pattern-add')).toBeInTheDocument();
    });

    it('a pattern with no rows says so rather than drawing an empty list', async () => {
      const view = aRack();
      const first = view.patterns[0];
      if (first === undefined) throw new Error('the fixture lost its pattern');
      reply.view = { ...view, patterns: [{ ...first, rows: [], ...SHAPE }] };
      await open();
      expect(screen.getByTestId('pattern-rows-empty')).toBeInTheDocument();
      expect(screen.queryByTestId('pattern-rows')).toBeNull();
    });

    it('populated — rows, and no empty state', async () => {
      await open();
      expect(screen.getByTestId('pattern-rows')).toBeInTheDocument();
      expect(screen.queryByTestId('pattern-rows-empty')).toBeNull();
      expect(screen.queryByTestId('pattern-rack-empty')).toBeNull();
    });
  });

  it('⛔ the open pattern is the PAGE’s, and is never committed', async () => {
    // ⚠ `state/across.ts`'s rule: a selection is not project content, it is not
    // in the `.wavelyne`, and a peer does not have one.
    await open();
    asks.length = 0;
    act(() => {
      usePatternRack.setState({ open: null });
    });
    expect(screen.getByTestId('pattern-rack-closed')).toBeInTheDocument();
    expect(asks.some((one) => one.name === 'pattern_rack_edit')).toBe(false);
  });
});

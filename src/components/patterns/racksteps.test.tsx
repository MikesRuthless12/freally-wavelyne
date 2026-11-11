/**
 * ⛔⛔ **THE PATTERN RACK, THE WAY FL STUDIO'S WORKS** — TASK-387B, driven.
 *
 * ▶ Owner, 2026-10-31: *"i can switch to them, but how can i edit them because
 * when i go to edit a Guitar or Place a Guitar the button does nothing"*; his
 * answers: drums **one step row per sound**, Place **the whole pattern AND per
 * row**, linked. ⚠ Each case is a gesture a producer makes, asserted at what
 * reaches the backend — the model's half is `patternrack.rs`'s own tests.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackView } from '../../bindings/PatternRackView';
import { idleSnapshot } from '../../test/snapshot';
import { fixtureNote } from '../../test/editor';
import { velocityAt } from '../editors/drumgrid/layout';

const { asks, reply, model } = vi.hoisted(() => {
  const reply = {
    view: null as PatternRackView | null,
    /** ⚠ While set, the next rack edit is held until it settles. */
    gate: null as Promise<void> | null,
    /** ⚠ Whether a steps edit is applied to `view`, as the model would. */
    applies: false,
  };
  let minted = 0;
  /** ⚠ `patternrack::steps`, in miniature: new notes get fresh ids, removed ones go. */
  const model = (edit: Record<string, unknown>): void => {
    if (!reply.applies || reply.view === null || edit.kind !== 'steps') return;
    const add = (edit.add ?? []) as { startTick: number; lengthTicks: number; pitch: number }[];
    const remove = new Set((edit.remove ?? []) as string[]);
    const velocities = (edit.velocities ?? []) as { note: string; velocity: number }[];
    reply.view = {
      ...reply.view,
      patterns: reply.view.patterns.map((pattern) =>
        pattern.id !== edit.pattern
          ? pattern
          : {
              ...pattern,
              rows: pattern.rows.map((row) => {
                if (row.track !== edit.track || row.steps === null) return row;
                const kept = row.steps.notes
                  .filter((note) => !remove.has(note.id))
                  .map((note) => ({
                    ...note,
                    velocity:
                      velocities.find((each) => each.note === note.id)?.velocity ?? note.velocity,
                  }));
                const made = add.map((note) => {
                  minted += 1;
                  return {
                    id: `n-${minted}`,
                    startTick: note.startTick,
                    lengthTicks: note.lengthTicks,
                    pitch: note.pitch,
                    velocity: 100,
                    chance: 100,
                    velocityDeviation: 0,
                    pan: 0,
                    fine: 0,
                  };
                });
                return { ...row, steps: { ...row.steps, notes: [...kept, ...made] } };
              }),
            },
      ),
    };
  };
  return {
    asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
    reply,
    model: Object.assign(model, {
      reset: () => {
        minted = 0;
      },
    }),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(name === 'pattern_rack' ? reply.view : undefined);
  }),
  callBackendResult: vi.fn(async (name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'pattern_rack_edit') {
      const gate = reply.gate;
      reply.gate = null;
      if (gate !== null) await gate;
      model((args?.edit ?? {}) as Record<string, unknown>);
    }
    // ⚠ A rack edit LANDS (a seam answer), so the rack re-reads and a step
    // switched on can be found and heard; everything else answers nothing.
    return { value: name === 'pattern_rack_edit' ? {} : undefined };
  }),
  hasBackend: vi.fn(() => true),
}));

// ⚠ The seam's answer is absorbed by nothing here: what is asserted is what the
// rack sent and what it asked to hear.
vi.mock('../../state/seam', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  absorb: vi.fn(),
}));

vi.mock('react-i18next', () => ({
  // ⚠ Every key answers with itself; a pad's kit sound answers its default.
  useTranslation: () => ({
    t: (key: string, opts?: { readonly defaultValue?: string }) => opts?.defaultValue ?? key,
  }),
}));

const { PatternRack } = await import('./PatternRack');
const { resetPatternRackForTest, usePatternRack } = await import('../../state/patternrack');
const { useMeterState } = await import('../../state/meters');

const BAR = 3840;

/** A row of the open pattern, with its steps. */
function aRow(over: Partial<PatternRackRow>): PatternRackRow {
  return {
    track: 'track-keys',
    name: 'Keys',
    kind: 'midi',
    devices: 1,
    clip: null,
    clipName: 'Verse',
    clipContent: null,
    sketch: [],
    drumKit: false,
    choices: [],
    source: 'part-keys',
    lengthTicks: BAR,
    part: 'part-keys',
    parts: [{ id: 'part-keys', name: 'Verse' }],
    parked: false,
    steps: {
      notes: [],
      truncated: false,
      note: 60,
      drumKit: false,
      lanes: [],
      machine: null,
      plays: [],
      swing: 0,
    },
    ...over,
  };
}

/** A drum-kit row whose instrument is the drum machine: sixteen pads from 36. */
function aDrumRow(): PatternRackRow {
  return aRow({
    track: 'track-drums',
    name: 'Drums',
    drumKit: true,
    source: 'part-drums',
    part: 'part-drums',
    parts: [{ id: 'part-drums', name: 'Verse' }],
    steps: {
      notes: [],
      truncated: false,
      note: 60,
      drumKit: true,
      lanes: [],
      machine: {
        device: 'device-1',
        root: 36,
        pads: Array.from({ length: 16 }, (_, pad) => ({
          note: 36 + pad,
          sound: pad === 0 ? 'kick' : null,
          file: null,
          choke: 0,
        })),
      },
      plays: [],
      swing: 0,
    },
  });
}

/** One pattern, open, with `rows`. */
function aRack(rows: PatternRackRow[]): PatternRackView {
  return {
    patterns: [
      {
        id: 'pattern-1',
        name: 'Verse',
        rows,
        bars: 1,
        grid: 16,
        lengthTicks: BAR,
        stepTicks: 240,
        steps: 16,
        swing: 0,
        maxSteps: 256,
        barSteps: 16,
      },
    ],
    tracks: rows.map((row) => ({ id: row.track, name: row.name, kind: row.kind })),
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

/** Every ask of one command, newest last. */
function asked(name: string): Record<string, unknown>[] {
  return asks.filter((one) => one.name === name).map((one) => one.args ?? {});
}

/** The rack edits sent, as their `edit`. */
function rackEdits(): Record<string, unknown>[] {
  return asked('pattern_rack_edit').map((args) => args.edit as Record<string, unknown>);
}

async function open(rows: PatternRackRow[]): Promise<void> {
  reply.view = aRack(rows);
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('pattern-rack')).toBeInTheDocument();
  });
}

/** Lays the steps of one sound out at 20 px a step, for `elementFromPoint`. */
const STEP_PX = 20;
function layOut(track: string, pitch: number): () => void {
  const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
  Object.defineProperty(document, 'elementFromPoint', {
    configurable: true,
    value: (x: number) =>
      screen.queryByTestId(`rack-step-${track}-${pitch}-${Math.floor(x / STEP_PX)}`),
  });
  return () => {
    if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
    else Object.defineProperty(document, 'elementFromPoint', had);
  };
}

/** A pointer over step `index`, delivered to `target` (a captured pointer's way). */
function over(target: HTMLElement, index: number): void {
  fireEvent.pointerMove(target, { clientX: index * STEP_PX + STEP_PX / 2, clientY: 5 });
}

describe('⛔⛔ TASK-387B — the rack the way FL Studio’s works', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.gate = null;
    reply.applies = false;
    model.reset();
    resetPatternRackForTest();
    useMeterState.setState({ snapshot: null });
  });
  afterEach(() => {
    useMeterState.setState({ snapshot: null });
  });

  it('⛔⛔ a new row’s Edit opens its PART at once — the owner’s dead button', async () => {
    await open([aRow({})]);
    const edit = screen.getByTestId('pattern-row-open-track-keys');
    expect(edit, '⛔ a row with a part could not be edited').not.toBeDisabled();
    fireEvent.click(edit);
    await waitFor(() => {
      expect(asked('editor_view')).toHaveLength(1);
    });
    expect(asked('editor_view')[0]).toMatchObject({
      part: { source: 'part-keys', track: 'track-keys' },
    });
  });

  it('⛔⛔ a new row’s Place puts its part at the playhead — by reference', async () => {
    await open([aRow({})]);
    const place = screen.getByTestId('pattern-row-place-track-keys');
    expect(place).not.toBeDisabled();
    fireEvent.click(place);
    await waitFor(() => {
      expect(asked('arrangement_edit')).toHaveLength(1);
    });
    expect(asked('arrangement_edit')[0]?.edit).toMatchObject({
      do: 'placePattern',
      track: 'track-keys',
      source: 'part-keys',
      lengthTicks: BAR,
    });
  });

  it('⛔⛔ a step clicked lands in the part — ONE edit, at the row’s note', async () => {
    await open([aRow({})]);
    const step = screen.getByTestId('rack-step-track-keys-60-4');
    fireEvent.pointerDown(step, { button: 0 });
    expect(step.dataset.on, 'the step is not drawn on while held').toBe('true');
    expect(rackEdits()).toEqual([]);
    fireEvent.pointerUp(window);
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    expect(rackEdits()[0]).toEqual({
      kind: 'steps',
      pattern: 'pattern-1',
      track: 'track-keys',
      add: [{ startTick: 960, lengthTicks: 240, pitch: 60, velocity: 100 }],
      remove: [],
      velocities: [],
    });
  });

  it('⛔⛔ a drag across steps paints them as ONE edit — one press of undo', async () => {
    await open([aRow({})]);
    const restore = layOut('track-keys', 60);
    try {
      const pressed = screen.getByTestId('rack-step-track-keys-60-0');
      fireEvent.pointerDown(pressed, { button: 0, clientX: STEP_PX / 2, clientY: 5 });
      over(pressed, 1);
      over(pressed, 2);
      over(pressed, 2);
      expect(rackEdits()).toEqual([]);
      fireEvent.pointerUp(window);
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      const add = (rackEdits()[0]?.add ?? []) as { startTick: number }[];
      expect(add.map((note) => note.startTick)).toEqual([0, 240, 480]);
    } finally {
      restore();
    }
  });

  it('⛔ a RIGHT-drag erases a run as ONE edit', async () => {
    const notes = [0, 240, 960].map((startTick, at) =>
      fixtureNote({ id: `n-${at}`, startTick, lengthTicks: 240, pitch: 60 }),
    );
    const row = aRow({});
    await open([{ ...row, steps: row.steps === null ? null : { ...row.steps, notes } }]);
    const restore = layOut('track-keys', 60);
    try {
      const pressed = screen.getByTestId('rack-step-track-keys-60-0');
      fireEvent.pointerDown(pressed, { button: 2, clientX: STEP_PX / 2, clientY: 5 });
      over(pressed, 1);
      over(pressed, 2);
      over(pressed, 3);
      over(pressed, 4);
      fireEvent.pointerUp(window);
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      expect(rackEdits()[0]).toMatchObject({ add: [], remove: ['n-0', 'n-1', 'n-2'] });
    } finally {
      restore();
    }
  });

  it('⛔⛔ a drum row opens out into ONE STEP ROW PER SOUND, named by its pads', async () => {
    await open([aDrumRow()]);
    for (let pad = 0; pad < 16; pad += 1) {
      expect(screen.getByTestId(`rack-voice-track-drums-${36 + pad}`)).toBeInTheDocument();
    }
    // ⚠ Named as the grid names them: pad 1 is the kit's kick.
    expect(screen.getByTestId('rack-name-track-drums-36').textContent).toBe('kick');
    // ⛔ A step on the snare's row writes the snare's note.
    fireEvent.pointerDown(screen.getByTestId('rack-step-track-drums-38-2'), { button: 0 });
    fireEvent.pointerUp(window);
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    expect(rackEdits()[0]?.add).toEqual([
      { startTick: 480, lengthTicks: 240, pitch: 38, velocity: 100 },
    ]);
    // ⚠ And it folds shut — the page's, never committed.
    const fold = screen.getByTestId('rack-fold-track-drums');
    expect(fold).toHaveAttribute('aria-expanded', 'true');
    fireEvent.click(fold);
    expect(screen.queryByTestId('rack-voice-track-drums-36')).toBeNull();
    expect(usePatternRack.getState().folded).toEqual(['pattern-1:track-drums']);
  });

  it('⛔ a double-click on a STEP does not open the editor; on the row it does', async () => {
    await open([aDrumRow()]);
    fireEvent.doubleClick(screen.getByTestId('rack-step-track-drums-36-0'));
    expect(asked('editor_view'), 'a double-click on a step opened the editor').toEqual([]);
    fireEvent.doubleClick(screen.getByTestId('pattern-row-track-drums'));
    await waitFor(() => {
      expect(asked('editor_view')).toHaveLength(1);
    });
    expect(asked('editor_view')[0]).toMatchObject({
      part: { source: 'part-drums', track: 'track-drums' },
    });
  });

  it('⛔⛔ PLACE PATTERN goes through the arrangement’s door, and shows it', async () => {
    await open([aRow({}), aDrumRow()]);
    fireEvent.click(screen.getByTestId('pattern-place-all'));
    await waitFor(() => {
      expect(asked('arrangement_edit')).toHaveLength(1);
    });
    expect(asked('arrangement_edit')[0]?.edit).toEqual({
      do: 'placeRackPattern',
      pattern: 'pattern-1',
      startTick: 0,
    });
    expect(rackEdits(), 'placed through a second door').toEqual([]);
  });

  it('⛔ the pattern’s length and step grid are one edit each', async () => {
    await open([aRow({})]);
    // ⛔ THE LAYOUT PASS (TASK-437I): the bars and the grid are dropdowns now.
    fireEvent.click(screen.getByTestId('pattern-bars'));
    fireEvent.click(
      within(screen.getByTestId('pattern-bars-list')).getByRole('option', { name: '4' }),
    );
    fireEvent.click(screen.getByTestId('pattern-grid'));
    fireEvent.click(
      within(screen.getByTestId('pattern-grid-list')).getByRole('option', { name: '1/8' }),
    );
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(2);
    });
    expect(rackEdits()).toEqual([
      { kind: 'setShape', pattern: 'pattern-1', bars: 4, grid: 16 },
      { kind: 'setShape', pattern: 'pattern-1', bars: 1, grid: 8 },
    ]);
    // ⚠ Sixteen bars of 1/32 is 512 steps a row: not offered.
    // ⚠ The dropdowns' options are read from their open lists (TASK-437I).
    fireEvent.click(screen.getByTestId('pattern-grid'));
    const thirtySeconds = within(screen.getByTestId('pattern-grid-list')).getByRole('option', {
      name: '1/32',
    });
    expect(thirtySeconds).not.toHaveAttribute('aria-disabled');
    fireEvent.keyDown(screen.getByTestId('pattern-grid-list'), { key: 'Escape' });
    fireEvent.click(screen.getByTestId('pattern-bars'));
    const sixteenBars = within(screen.getByTestId('pattern-bars-list')).getByRole('option', {
      name: '16',
    });
    expect(sixteenBars, 'sixteen bars of sixteenths is 256 — allowed').not.toHaveAttribute(
      'aria-disabled',
    );
  });

  it('⛔ New pattern takes the OPEN pattern’s rows', async () => {
    await open([aRow({})]);
    fireEvent.click(screen.getByTestId('pattern-add'));
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    expect(rackEdits()[0]).toMatchObject({ kind: 'addPattern', like: 'pattern-1' });
  });

  it('⛔ a melodic row’s step note is changeable', async () => {
    await open([aRow({})]);
    fireEvent.change(screen.getByTestId('rack-note-track-keys'), { target: { value: '48' } });
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    expect(rackEdits()[0]).toEqual({
      kind: 'setRowNote',
      pattern: 'pattern-1',
      track: 'track-keys',
      note: 48,
    });
  });

  it('⛔⛔ a step switched on PLAYS ITS SOUND — and never over the running song', async () => {
    await open([aRow({})]);
    // ⚠ The model's answer: the row's part now holds the new note.
    const lit = aRow({});
    reply.view = aRack([
      {
        ...lit,
        steps:
          lit.steps === null
            ? null
            : {
                ...lit.steps,
                notes: [fixtureNote({ id: 'fresh', startTick: 0, lengthTicks: 240, pitch: 60 })],
              },
      },
    ]);
    fireEvent.pointerDown(screen.getByTestId('rack-step-track-keys-60-0'), { button: 0 });
    fireEvent.pointerUp(window);
    await waitFor(() => {
      expect(asked('editor_note_on')).toHaveLength(1);
    });
    expect(asked('editor_note_on')[0]).toEqual({
      part: { source: 'part-keys', track: 'track-keys' },
      note: 'fresh',
    });

    // ⛔ With the transport rolling, the step is heard when the playhead gets
    // there — never as a second copy over the song. ⚠ The model has the new
    // note, so only the transport can be what keeps it quiet.
    asks.length = 0;
    reply.view = aRack([
      {
        ...lit,
        steps:
          lit.steps === null
            ? null
            : {
                ...lit.steps,
                notes: [
                  fixtureNote({ id: 'fresh', startTick: 0, lengthTicks: 240, pitch: 60 }),
                  fixtureNote({ id: 'fresh-2', startTick: 240, lengthTicks: 240, pitch: 60 }),
                ],
              },
      },
    ]);
    act(() => {
      useMeterState.setState({
        snapshot: idleSnapshot(
          {},
          {
            transport: { position: 0, state: 'playing', xruns: 0, seconds: 0, countIn: 0 },
          },
        ),
      });
    });
    fireEvent.pointerDown(screen.getByTestId('rack-step-track-keys-60-1'), { button: 0 });
    fireEvent.pointerUp(window);
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(asked('editor_note_on'), 'a step sounded over the playing song').toEqual([]);
  });

  it('⛔ the pattern’s Swing is written ONCE, when the knob rests — F3P-1’s rule', async () => {
    // ⛔ One resting write per pattern (`useResting`, the drum grid's since
    // F3P-1): a turn is drawn at once and written when the hand stops.
    await open([aRow({})]);
    vi.useFakeTimers();
    try {
      const knob = screen.getByTestId('pattern-swing');
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      expect(rackEdits(), 'a swing was written before the knob rested').toEqual([]);
      await act(async () => {
        vi.advanceTimersByTime(300);
        await Promise.resolve();
      });
      expect(rackEdits()).toEqual([{ kind: 'swing', pattern: 'pattern-1', swing: 2 }]);
    } finally {
      vi.useRealTimers();
    }
  });
});

/** A melodic row whose part holds `notes`, at its note 60. */
function aRowWith(notes: ReturnType<typeof fixtureNote>[]): PatternRackRow {
  const row = aRow({});
  return { ...row, steps: row.steps === null ? null : { ...row.steps, notes } };
}

/** The rule a stylesheet gives `selector`, comments and all. */
function ruleOf(sheet: string, selector: string): string {
  const source = readFileSync(join(__dirname, '..', '..', 'styles', sheet), 'utf8');
  const at = source.indexOf(`\n${selector} {`);
  return at < 0 ? '' : source.slice(at, source.indexOf('}', at));
}

describe('⛔⛔ M3’s closeout round five — the rack’s steps, held to what they draw', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.gate = null;
    reply.applies = true;
    model.reset();
    resetPatternRackForTest();
    useMeterState.setState({ snapshot: null });
  });

  /** Holds the next rack edit until the returned function lets it go. */
  function holdNextEdit(): () => void {
    let release: () => void = () => undefined;
    reply.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    return () => {
      release();
    };
  }

  /** A click: the press and the release. */
  function click(step: HTMLElement): void {
    fireEvent.pointerDown(step, { button: 0 });
    fireEvent.pointerUp(window);
  }

  // ⛔ R5C-5. ▶ On release the paint was forgotten and the step drawn from the
  // last read — so until the edit was read back, the step went dark again, and
  // the next press decided "fill" from that.
  it('⛔⛔ a step clicked stays lit until its edit is read back', async () => {
    await open([aRowWith([])]);
    const release = holdNextEdit();
    const step = screen.getByTestId('rack-step-track-keys-60-4');
    click(step);
    expect(step.dataset.on, '⛔⛔ the step went dark before its edit was read back').toBe('true');
    await act(async () => {
      release();
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByTestId('rack-step-track-keys-60-4').querySelector('span')).not.toBeNull();
    });
    expect(screen.getByTestId('rack-step-track-keys-60-4').dataset.on).toBe('true');
  });

  it('⛔⛔ a double-click on a step before the first edit lands is on, then off — never two notes', async () => {
    await open([aRowWith([])]);
    const release = holdNextEdit();
    const step = () => screen.getByTestId('rack-step-track-keys-60-4');
    click(step());
    // ⚠ The double-click's second press, the first edit still out.
    click(step());
    await act(async () => {
      release();
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(rackEdits().length).toBeGreaterThanOrEqual(2);
    });
    const adds = rackEdits().flatMap((edit) => (edit.add ?? []) as unknown[]);
    expect(adds, '⛔⛔ the second press of a double-click added the same step again').toHaveLength(
      1,
    );
    expect(rackEdits()[1], 'the second press did not take the first one’s note away').toMatchObject(
      {
        add: [],
        remove: ['n-1'],
      },
    );
    await waitFor(() => {
      expect(step().dataset.on).toBe('false');
    });
  });

  // ⛔ R5C-6. ▶ A step is a `<button aria-pressed>` that listened to the
  // pointer only; Enter and Space send a `click` (with `detail` 0) that
  // nothing heard.
  it('⛔⛔ a step is played from the keyboard: Enter or Space paints it, one edit', async () => {
    await open([aRowWith([])]);
    const step = screen.getByTestId('rack-step-track-keys-60-4');
    step.focus();
    fireEvent.click(step, { detail: 0 });
    await waitFor(() => {
      expect(rackEdits(), '⛔⛔ Enter on a focused step changed nothing').toHaveLength(1);
    });
    expect(rackEdits()[0]).toMatchObject({
      add: [{ startTick: 960, lengthTicks: 240, pitch: 60, velocity: 100 }],
      remove: [],
    });
    // ⚠ A pointer's click (`detail` 1) is the pointer's: painted on its press.
    fireEvent.click(step, { detail: 1 });
    await act(async () => {
      await Promise.resolve();
    });
    expect(rackEdits()).toHaveLength(1);
    // ⚠ And pressed again, it clears.
    await waitFor(() => {
      expect(screen.getByTestId('rack-step-track-keys-60-4').querySelector('span')).not.toBeNull();
    });
    fireEvent.click(screen.getByTestId('rack-step-track-keys-60-4'), { detail: 0 });
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(2);
    });
    expect(rackEdits()[1]).toMatchObject({ add: [], remove: ['n-1'] });
  });

  // ⛔ R6C-6, M3's closeout round six (2026-10-31). ▶ Chromium activates a
  // focused `<button>` again on every repeat of a held Enter, and R5C-6's
  // keyboard path took each one: one held key flipped the step on, off, on…
  // ⚠ jsdom makes no click of a key, so each press here makes the one Chromium
  // would: none when its keydown was refused.
  it('⛔⛔ a held Enter is ONE edit: the key’s repeats activate nothing', async () => {
    await open([aRowWith([])]);
    const step = (): HTMLElement => screen.getByTestId('rack-step-track-keys-60-4');
    step().focus();
    const press = (repeat: boolean): void => {
      if (fireEvent.keyDown(step(), { key: 'Enter', repeat })) {
        fireEvent.click(step(), { detail: 0 });
      }
    };
    press(false);
    press(true);
    press(true);
    await waitFor(() => {
      expect(step().querySelector('span')).not.toBeNull();
    });
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 20));
    });
    expect(rackEdits(), '⛔⛔ a held Enter edited the step again on every repeat').toHaveLength(1);
    expect(step().dataset.on).toBe('true');
    // ⚠ A held Space activates on its keyup, once; its repeats are refused alike.
    expect(fireEvent.keyDown(step(), { key: ' ', repeat: true })).toBe(false);
  });

  it('⛔⛔ the velocity lane is played from the keyboard: a named slider, arrows change it', async () => {
    await open([aRowWith([fixtureNote({ id: 'n-0', startTick: 0, lengthTicks: 240 })])]);
    fireEvent.click(screen.getByTestId('rack-name-track-keys-60'));
    const column = screen.getByTestId('rack-vel-track-keys-0');
    fireEvent.keyDown(column, { key: 'ArrowUp' });
    fireEvent.keyDown(column, { key: 'ArrowUp' });
    expect(rackEdits(), 'a held arrow wrote before it was let go').toEqual([]);
    fireEvent.keyUp(column, { key: 'ArrowUp' });
    await waitFor(() => {
      expect(rackEdits(), '⛔⛔ arrow keys on the lane changed no velocity').toHaveLength(1);
    });
    expect(rackEdits()[0]).toMatchObject({ velocities: [{ note: 'n-0', velocity: 102 }] });
    // ⚠ Reachable and said: in the tab order, a slider with a name and a value.
    expect(column).toHaveAttribute('role', 'slider');
    expect(column).toHaveAttribute('tabindex', '0');
    expect(column).toHaveAccessibleName('editor.stepVelocity');
    await waitFor(() => {
      expect(column).toHaveAttribute('aria-valuenow', '102');
    });
    // ⚠ A column with no hit has no velocity to change.
    expect(screen.getByTestId('rack-vel-track-keys-1')).not.toHaveAttribute('tabindex');
  });

  it('⚠ a drag on the lane is not cut short when the column it starts on takes the focus', async () => {
    await open([aRowWith([fixtureNote({ id: 'n-0', startTick: 0, lengthTicks: 240 })])]);
    fireEvent.click(screen.getByTestId('rack-name-track-keys-60'));
    const column = screen.getByTestId('rack-vel-track-keys-0');
    column.getBoundingClientRect = () =>
      ({ top: 100, height: 40, left: 0, width: 20, bottom: 140, right: 20 }) as DOMRect;
    const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
    Object.defineProperty(document, 'elementFromPoint', {
      configurable: true,
      value: () => column,
    });
    try {
      const lane = screen.getByTestId('rack-velocity-track-keys');
      fireEvent.pointerDown(lane, { button: 0, clientX: 10, clientY: 130 });
      // ⚠ The press moves the focus: whatever had it blurs, and a key comes up.
      fireEvent.blur(column);
      fireEvent.keyUp(column, { key: 'ArrowUp' });
      fireEvent.pointerMove(lane, { clientX: 10, clientY: 110 });
      fireEvent.pointerUp(window);
    } finally {
      if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
      else Object.defineProperty(document, 'elementFromPoint', had);
    }
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    expect(rackEdits()[0], '⛔⛔ the drag was written before the button came up').toMatchObject({
      velocities: [{ note: 'n-0', velocity: velocityAt(100, 40, 110) }],
    });
  });

  // ⛔ R5C-8. ▶ `pointercancel` — a touch the browser took for a scroll —
  // committed the gesture, so a scroll flipped a step.
  it('⛔⛔ a gesture the browser cancels changes nothing, and a touch on the steps is the rack’s', async () => {
    await open([aRowWith([])]);
    const step = screen.getByTestId('rack-step-track-keys-60-4');
    fireEvent.pointerDown(step, { button: 0 });
    fireEvent.pointerCancel(window);
    await act(async () => {
      await Promise.resolve();
    });
    expect(rackEdits(), '⛔⛔ a cancelled gesture flipped a step').toEqual([]);
    expect(step.dataset.on, 'the cancelled paint is still drawn').toBe('false');
    expect(ruleOf('arrangement.css', '.wavelyne-drums-steps')).toContain('touch-action: none');
  });

  // ⛔ R5C-9. ▶ The steps refused the menu only over themselves: a right-drag
  // let go anywhere else opened WebView2's own (Back, Refresh, Print).
  it('⛔⛔ a right-drag let go outside the steps opens no menu of the browser’s own', async () => {
    await open([aRowWith([fixtureNote({ id: 'n-0', startTick: 0, lengthTicks: 240 })])]);
    const menu = (): MouseEvent => {
      const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
      document.body.dispatchEvent(event);
      return event;
    };
    fireEvent.pointerDown(screen.getByTestId('rack-step-track-keys-60-0'), { button: 2 });
    expect(menu().defaultPrevented, '⛔⛔ a menu opened during the right-drag').toBe(true);
    fireEvent.pointerUp(window, { button: 2 });
    // ⚠ Windows sends the menu AFTER the button comes up.
    expect(menu().defaultPrevented, '⛔⛔ the release’s own menu opened').toBe(true);
    await waitFor(() => {
      expect(rackEdits()).toHaveLength(1);
    });
    // ⚠ And only that one: the next right-click elsewhere is the page's again.
    expect(menu().defaultPrevented, 'the menu stayed refused after the drag').toBe(false);
  });
});

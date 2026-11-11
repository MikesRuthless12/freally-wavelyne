/**
 * ⛔⛔ **THE PATTERN RACK, POLISHED THE WAY FL STUDIO'S CHANNEL RACK IS** —
 * TASK-398C, driven (owner, 2026-10-31: *"it needs to look better and more
 * polished like FL Studio's with the same way to add patterns with the "+"
 * button on the bottom left and the same way to change the number of steps,
 * and have the midi in the pattern so that you can see your midi"*; *"with the
 * ability to see the velocity's, etc."*; 2026-11-02: *the row's knobs ARE the
 * track's mixer pan and fader; the "+" makes a NEW MIDI track with the
 * instrument chosen in the browser, one undo step*).
 *
 * ⚠ Each case is a gesture a producer makes, asserted at what reaches the
 * backend — the model's half is `patternrack.rs`'s own `task_398c_*` tests.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackView } from '../../bindings/PatternRackView';
import { fixtureNote } from '../../test/editor';

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: {
    view: null as PatternRackView | null,
    /** ⚠ The view the rack reads once the next new row has landed. */
    after: null as PatternRackView | null,
    /** ⚠ The track the next new row answers that it made. */
    made: 'track-new',
    instruments: [] as DeviceRow[],
  },
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'pattern_rack') return Promise.resolve(reply.view);
    if (name === 'browser_place')
      return Promise.resolve(args?.place === 'instruments' ? reply.instruments : []);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'pattern_rack_new_row' && reply.after !== null) reply.view = reply.after;
    // ⛔ A new row answers the track it made beside the seam (`PatternRackNewRow`).
    if (name === 'pattern_rack_new_row')
      return Promise.resolve({ value: { track: reply.made, seam: { serial: 7 } } });
    // ⚠ An edit LANDS (a seam answer); a read through this door answers nothing.
    const edits = /^(pattern_rack_|mixer_|arrangement_edit)/u.test(name);
    return Promise.resolve({ value: edits ? {} : undefined });
  }),
  hasBackend: vi.fn(() => true),
}));

// ⚠ The seam's answer is absorbed by nothing here: what is asserted is what
// the rack sent.
vi.mock('../../state/seam', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  absorb: vi.fn(),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: { readonly defaultValue?: string }) => opts?.defaultValue ?? key,
  }),
}));

const { PatternRack } = await import('./PatternRack');
const { resetPatternRackForTest, usePatternRack } = await import('../../state/patternrack');
const { useMixer } = await import('../../state/mixer');
const { resetGraphLaneForTest } = await import('./graphLane');
const { absorb } = await import('../../state/seam');

const BAR = 3840;

/** A melodic row of the open pattern, with its steps. */
function aRow(over: Partial<PatternRackRow> = {}): PatternRackRow {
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

/** A melodic row whose part holds `notes`. */
function aRowWith(notes: ReturnType<typeof fixtureNote>[]): PatternRackRow {
  const row = aRow();
  return { ...row, steps: row.steps === null ? null : { ...row.steps, notes } };
}

/** One pattern of one bar of sixteenths, open, with `rows`. */
function aRack(rows: PatternRackRow[], extra: PatternRackView['tracks'] = []): PatternRackView {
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
    tracks: [...rows.map((row) => ({ id: row.track, name: row.name, kind: row.kind })), ...extra],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

/** The Keys track's mixer strip, and a group it could play into. */
function strips(over: Partial<ChannelStrip> = {}): ChannelStrip[] {
  const strip = (id: number, trackId: string, name: string, kind: string): ChannelStrip => ({
    id,
    trackId,
    parentId: null,
    name,
    kind,
    gainDb: 0,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: null,
    input: null,
    monitor: false,
    armed: false,
    notesFrom: null,
  });
  return [
    { ...strip(1, 'track-keys', 'Keys', 'midi'), ...over },
    strip(2, 'track-bus', 'Synth bus', 'group'),
  ];
}

/** Every ask of one command, newest last. */
function asked(name: string): Record<string, unknown>[] {
  return asks.filter((one) => one.name === name).map((one) => one.args ?? {});
}

/** The rack edits sent, as their `edit`. */
function rackEdits(): Record<string, unknown>[] {
  return asked('pattern_rack_edit').map((args) => args.edit as Record<string, unknown>);
}

async function open(rows: PatternRackRow[], over: Partial<ChannelStrip> = {}): Promise<void> {
  reply.view = aRack(rows);
  useMixer.setState({ strips: strips(over), loaded: true, selected: null });
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('pattern-rows')).toBeInTheDocument();
  });
}

beforeEach(() => {
  asks.length = 0;
  reply.after = null;
  reply.instruments = [];
  resetPatternRackForTest();
  resetGraphLaneForTest();
});

describe('⛔⛔ TASK-398C — the Pattern Rack, polished', () => {
  describe('@patterns.rows — compact rows, one line each', () => {
    it('⛔⛔ the row’s knobs, light and S ARE its track’s strip — one truth', async () => {
      await open([aRow()], { pan: -0.5, gainDb: -6, mute: true, solo: true });
      expect(screen.getByTestId('rack-pan-track-keys')).toHaveAttribute('aria-valuenow', '-0.5');
      expect(screen.getByTestId('rack-volume-track-keys')).toHaveAttribute('aria-valuenow', '-6');
      expect(screen.getByTestId('rack-on-track-keys'), 'muted: its light is out').toHaveAttribute(
        'aria-pressed',
        'false',
      );
      expect(screen.getByTestId('rack-solo-track-keys')).toHaveAttribute('aria-pressed', 'true');

      // ⛔ Each writes through the mixer's own door.
      fireEvent.click(screen.getByTestId('rack-on-track-keys'));
      fireEvent.keyDown(screen.getByTestId('rack-pan-track-keys'), { key: 'ArrowUp' });
      fireEvent.keyDown(screen.getByTestId('rack-volume-track-keys'), { key: 'ArrowUp' });
      fireEvent.click(screen.getByTestId('rack-solo-track-keys'));
      await waitFor(() => {
        expect(asked('mixer_press_solo')).toHaveLength(1);
      });
      await waitFor(() => {
        expect(asked('mixer_set_gain')).toHaveLength(1);
      });
      expect(asked('mixer_set_mute')[0]).toEqual({ track: 'track-keys', mute: false });
      expect(asked('mixer_set_pan')[0]?.track).toBe('track-keys');
      expect(Number(asked('mixer_set_pan')[0]?.pan)).toBeGreaterThan(-0.5);
      expect(asked('mixer_set_gain')[0]?.track).toBe('track-keys');
      expect(asked('mixer_press_solo')[0]).toEqual({ track: 'track-keys', additive: false });
      expect(rackEdits(), 'a second pan or level was kept on the row').toEqual([]);
    });

    it('⛔ a double-click on a knob is the knob’s, never the row’s; on the name it opens the row', async () => {
      await open([aRow()]);
      fireEvent.doubleClick(screen.getByTestId('rack-pan-track-keys'));
      fireEvent.doubleClick(screen.getByTestId('rack-on-track-keys'));
      fireEvent.doubleClick(screen.getByTestId('pattern-row-up-track-keys'));
      await act(async () => {
        await Promise.resolve();
      });
      expect(asked('editor_view'), 'a double-click on a control opened the editor').toEqual([]);
      fireEvent.doubleClick(screen.getByTestId('rack-row-name-track-keys'));
      await waitFor(() => {
        expect(asked('editor_view')).toHaveLength(1);
      });
    });

    it('⛔ the mixer moves the knob: a strip read again is drawn again', async () => {
      await open([aRow()]);
      act(() => {
        useMixer.setState({ strips: strips({ pan: 0.25 }) });
      });
      expect(screen.getByTestId('rack-pan-track-keys')).toHaveAttribute('aria-valuenow', '0.25');
    });

    it('⛔ where it plays into: the master or a group, changed through the arrangement’s door', async () => {
      await open([aRow()]);
      const route = screen.getByTestId('rack-route-track-keys');
      const offered = [...route.querySelectorAll('option')].map((option) => option.value);
      expect(offered, 'the master, and the groups').toEqual(['', 'track-bus']);
      fireEvent.change(route, { target: { value: 'track-bus' } });
      await waitFor(() => {
        expect(asked('arrangement_edit')).toHaveLength(1);
      });
      expect(asked('arrangement_edit')[0]?.edit).toEqual({
        do: 'setTrackParent',
        track: 'track-keys',
        parent: 'track-bus',
      });
    });

    it('⛔⛔ steps in groups of four, shaded in turn; a lit step as bright as its velocity', async () => {
      await open([
        aRowWith([
          fixtureNote({ id: 'loud', startTick: 0, lengthTicks: 240, velocity: 127 }),
          fixtureNote({ id: 'soft', startTick: 240, lengthTicks: 240, velocity: 32 }),
        ]),
      ]);
      const step = (at: number) => screen.getByTestId(`rack-step-track-keys-60-${at}`);
      expect([0, 3, 4, 7, 8, 12].map((at) => step(at).dataset.group)).toEqual([
        'a',
        'a',
        'b',
        'b',
        'a',
        'b',
      ]);
      const lit = (at: number) =>
        Number.parseInt(step(at).style.getPropertyValue('--rack-lit'), 10);
      expect(lit(0)).toBe(100);
      expect(lit(1), 'a soft step is dimmer than a loud one').toBeLessThan(lit(0));
      expect(step(2).style.getPropertyValue('--rack-lit'), 'an empty step is not lit').toBe('');
    });
  });

  describe('@patterns.step-count — the number of steps, from the rack', () => {
    it('⛔⛔ the steps past the end are drawn dimmed, to the next bar and one more', async () => {
      await open([aRow()]);
      expect(screen.getByTestId('rack-step-track-keys-60-15').dataset.past).toBeUndefined();
      expect(screen.getByTestId('rack-step-track-keys-60-16').dataset.past).toBe('true');
      expect(screen.getByTestId('rack-step-track-keys-60-31').dataset.past).toBe('true');
      expect(screen.queryByTestId('rack-step-track-keys-60-32')).toBeNull();
      // ⚠ A dimmed step is not a toggle: it lengthens.
      expect(screen.getByTestId('rack-step-track-keys-60-20')).not.toHaveAttribute('aria-pressed');
    });

    it('⛔⛔ a press on a dimmed step drags the length out — ONE edit, on release', async () => {
      await open([aRow()]);
      const dimmed = screen.getByTestId('rack-step-track-keys-60-19');
      fireEvent.pointerDown(dimmed, { button: 0 });
      expect(rackEdits(), 'the length was sent before the button came up').toEqual([]);
      expect(
        screen.getByTestId('rack-step-track-keys-60-19').dataset.past,
        'the length is drawn while held',
      ).toBeUndefined();
      fireEvent.pointerUp(window);
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      expect(rackEdits()[0]).toEqual({ kind: 'setSteps', pattern: 'pattern-1', steps: 20 });
    });

    it('⛔ the grip at the last step drags it in, through the steps under the pointer', async () => {
      await open([aRow()]);
      const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
      Object.defineProperty(document, 'elementFromPoint', {
        configurable: true,
        value: () => screen.getByTestId('rack-step-track-keys-60-11'),
      });
      try {
        fireEvent.pointerDown(screen.getByTestId('rack-grip-track-keys-60'), { button: 0 });
        fireEvent.pointerMove(screen.getByTestId('rack-voice-track-keys-60'), {
          clientX: 5,
          clientY: 5,
        });
        fireEvent.pointerUp(window);
      } finally {
        if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
        else Object.defineProperty(document, 'elementFromPoint', had);
      }
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      expect(rackEdits()[0], 'a grip press painted a step').toEqual({
        kind: 'setSteps',
        pattern: 'pattern-1',
        steps: 12,
      });
    });

    it('⛔ the keyboard: Enter on a dimmed step, and the bar’s Steps control', async () => {
      await open([aRow()]);
      fireEvent.click(screen.getByTestId('rack-step-track-keys-60-23'), { detail: 0 });
      fireEvent.click(screen.getByTestId('pattern-steps-less'));
      fireEvent.click(screen.getByTestId('pattern-steps-more'));
      const field = screen.getByTestId('pattern-steps');
      fireEvent.change(field, { target: { value: '12' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(4);
      });
      // ⚠ The dimmed step's edit waits its turn behind the steps' own queue.
      expect(rackEdits().map((edit) => edit.steps)).toEqual(
        expect.arrayContaining([24, 15, 17, 12]),
      );
      // ⚠ Held to the model's caps: no step fewer than one, none past the most.
      fireEvent.change(field, { target: { value: '999' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(5);
      });
      expect(rackEdits()[4]?.steps).toBe(256);
    });
  });

  describe('@patterns.midi-preview — the MIDI in the pattern', () => {
    const tune = [
      fixtureNote({ id: 'a', startTick: 0, lengthTicks: 960, pitch: 60 }),
      fixtureNote({ id: 'b', startTick: 960, lengthTicks: 480, pitch: 64 }),
      fixtureNote({ id: 'c', startTick: 1440, lengthTicks: 480, pitch: 67 }),
    ];

    it('⛔⛔ a melody written in the roll is drawn as its notes, not squeezed into steps', async () => {
      await open([aRowWith(tune)]);
      const preview = screen.getByTestId('rack-preview-track-keys');
      expect(preview.querySelectorAll('.wavelyne-pattern-preview-note')).toHaveLength(3);
      expect(
        screen.queryByTestId('rack-step-track-keys-60-0'),
        'steps drawn over a melody',
      ).toBeNull();
      // ⚠ The highest note at the top.
      const tops = [
        ...preview.querySelectorAll<HTMLElement>('.wavelyne-pattern-preview-note'),
      ].map((note) => note.style.top);
      expect(tops).toEqual(['100%', '42.857142857142854%', '0%']);
      expect(preview).toHaveAttribute('role', 'button');
      expect(preview).toHaveAttribute('tabindex', '0');
    });

    it('⛔⛔ a double-click on it opens the row in the editor; so does Enter', async () => {
      await open([aRowWith(tune)]);
      fireEvent.doubleClick(screen.getByTestId('rack-preview-track-keys'));
      await waitFor(() => {
        expect(asked('editor_view')).toHaveLength(1);
      });
      expect(asked('editor_view')[0]).toMatchObject({
        part: { source: 'part-keys', track: 'track-keys' },
      });
      fireEvent.keyDown(screen.getByTestId('rack-preview-track-keys'), { key: 'Enter' });
      await waitFor(() => {
        expect(asked('editor_view')).toHaveLength(2);
      });
    });

    it('⛔ a melody’s row name is no toggle: there are no steps for a graph to draw', async () => {
      await open([aRowWith(tune)]);
      const name = screen.getByTestId('rack-row-name-track-keys');
      expect(name, 'a toggle that would open nothing').not.toHaveAttribute('aria-pressed');
      expect(name.tagName).toBe('SPAN');
    });

    it('⚠ steps on the row’s note stay steps — the negative control', async () => {
      await open([aRowWith([fixtureNote({ id: 'a', startTick: 0, lengthTicks: 240, pitch: 60 })])]);
      expect(screen.queryByTestId('rack-preview-track-keys')).toBeNull();
      expect(screen.getByTestId('rack-step-track-keys-60-0').dataset.on).toBe('true');
    });
  });

  describe('@patterns.step-graph — each step’s values, in a graph under the selected row', () => {
    const two = [
      fixtureNote({ id: 'n-0', startTick: 0, lengthTicks: 240, pan: -40 }),
      fixtureNote({ id: 'n-1', startTick: 480, lengthTicks: 240, fine: 30 }),
    ];

    it('⛔⛔ the row’s name opens its graph; the lane is chosen above it', async () => {
      await open([aRowWith(two)]);
      expect(screen.queryByTestId('rack-velocity-track-keys')).toBeNull();
      const name = screen.getByTestId('rack-row-name-track-keys');
      expect(name).toHaveAttribute('aria-pressed', 'false');
      fireEvent.click(name);
      expect(name).toHaveAttribute('aria-pressed', 'true');
      expect(usePatternRack.getState().velocityOf).toEqual({ track: 'track-keys', pitch: 60 });
      const lanes = [...screen.getByTestId('rack-lane-track-keys').querySelectorAll('option')].map(
        (option) => option.value,
      );
      expect(lanes).toEqual(['velocity', 'pan', 'fine', 'chance', 'spread']);
      fireEvent.change(screen.getByTestId('rack-lane-track-keys'), { target: { value: 'pan' } });
      const column = screen.getByTestId('rack-vel-track-keys-0');
      expect(column).toHaveAttribute('aria-valuenow', '-40');
      expect(column).toHaveAttribute('aria-valuetext', 'L40');
      expect(column).toHaveAccessibleName('patterns.stepValue');
    });

    it('⛔⛔ a lane drawn from the keyboard is ONE edit of that value', async () => {
      await open([aRowWith(two)]);
      fireEvent.click(screen.getByTestId('rack-row-name-track-keys'));
      fireEvent.change(screen.getByTestId('rack-lane-track-keys'), { target: { value: 'fine' } });
      const column = screen.getByTestId('rack-vel-track-keys-2');
      fireEvent.keyDown(column, { key: 'ArrowUp', shiftKey: true });
      fireEvent.keyDown(column, { key: 'ArrowUp' });
      expect(rackEdits(), 'written before the key came up').toEqual([]);
      fireEvent.keyUp(column, { key: 'ArrowUp' });
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      expect(rackEdits()[0]).toEqual({
        kind: 'values',
        pattern: 'pattern-1',
        track: 'track-keys',
        lane: 'fine',
        values: [{ note: 'n-1', value: 41 }],
      });
    });

    it('⛔ a drag across the pan lane is one edit, each bar where the pointer put it', async () => {
      await open([aRowWith(two)]);
      fireEvent.click(screen.getByTestId('rack-row-name-track-keys'));
      fireEvent.change(screen.getByTestId('rack-lane-track-keys'), { target: { value: 'pan' } });
      const first = screen.getByTestId('rack-vel-track-keys-0');
      const second = screen.getByTestId('rack-vel-track-keys-2');
      for (const column of [first, second])
        column.getBoundingClientRect = () =>
          ({ top: 100, height: 40, left: 0, width: 20, bottom: 140, right: 20 }) as DOMRect;
      const had = Object.getOwnPropertyDescriptor(document, 'elementFromPoint');
      let under: HTMLElement = first;
      Object.defineProperty(document, 'elementFromPoint', {
        configurable: true,
        value: () => under,
      });
      try {
        const graph = screen.getByTestId('rack-velocity-track-keys');
        fireEvent.pointerDown(graph, { button: 0, clientX: 5, clientY: 100 });
        under = second;
        fireEvent.pointerMove(graph, { clientX: 45, clientY: 140 });
        fireEvent.pointerUp(window);
      } finally {
        if (had === undefined) Reflect.deleteProperty(document, 'elementFromPoint');
        else Object.defineProperty(document, 'elementFromPoint', had);
      }
      await waitFor(() => {
        expect(rackEdits()).toHaveLength(1);
      });
      expect(rackEdits()[0]).toMatchObject({
        kind: 'values',
        lane: 'pan',
        values: [
          { note: 'n-0', value: 100 },
          { note: 'n-1', value: -100 },
        ],
      });
    });
  });

  describe('@patterns.add-row — the "+" key at the bottom left', () => {
    const piano: DeviceRow = {
      typeId: 'factory.grand',
      name: 'Grand Piano',
      whatItIs: 'Keys',
      canHear: true,
      needsSample: false,
      domain: 'instrument',
      pitchMod: false,
      family: 'Keys',
      roles: ['melody'],
    };
    const reverb: DeviceRow = {
      ...piano,
      typeId: 'factory.room',
      name: 'Room',
      domain: 'audioEffect',
    };

    it('⛔⛔ an instrument chosen makes a new track, its instrument and its row — ONE command', async () => {
      reply.instruments = [piano, reverb];
      await open([aRow()]);
      const plus = screen.getByTestId('pattern-plus');
      expect(plus.closest('.wavelyne-pattern-foot'), 'the "+" is not at the foot').not.toBeNull();
      fireEvent.click(plus);
      expect(plus).toHaveAttribute('aria-expanded', 'true');
      await waitFor(() => {
        expect(screen.getByTestId('pattern-plus-instrument-factory.grand')).toBeInTheDocument();
      });
      expect(
        screen.queryByTestId('pattern-plus-instrument-factory.room'),
        'an effect was offered as an instrument',
      ).toBeNull();

      // ⛔ The re-read lists another track as well: the new one is the answer's, never a guess
      // from the difference between two lists.
      reply.after = aRack(
        [aRow()],
        [
          { id: 'track-other', name: 'Somebody else’s', kind: 'midi' },
          { id: 'track-new', name: 'Grand Piano', kind: 'midi' },
        ],
      );
      fireEvent.click(screen.getByTestId('pattern-plus-instrument-factory.grand'));
      await waitFor(() => {
        expect(asked('pattern_rack_new_row')).toHaveLength(1);
      });
      expect(asked('pattern_rack_new_row')[0]).toEqual({
        pattern: 'pattern-1',
        name: 'Grand Piano',
        uid: 'factory.grand',
      });
      expect(rackEdits(), 'the row was added in a second step').toEqual([]);
      // ⚠ The new track is selected, so the mixer and the Explorer land on it.
      await waitFor(() => {
        expect(useMixer.getState().selected).toBe('track-new');
      });
      // ⛔ And the seam that came with it landed, as every committing answer's does.
      expect(vi.mocked(absorb)).toHaveBeenCalledWith({ serial: 7 });
    });

    /**
     * ⛔ **398.2 T5 — a name cut inside an emoji.** ▶ `slice(0, 64)` counts UTF-16 units, so an
     * instrument whose 64th character is astral was sent with half of it: a lone surrogate the IPC
     * refuses. ⚠ Watched failing: the name ended in `\uD83C`.
     */
    it('⛔ cuts a long instrument name by characters, never inside one', async () => {
      const long = `${'a'.repeat(63)}🎹 Grand`;
      reply.instruments = [{ ...piano, name: long }];
      await open([aRow()]);
      fireEvent.click(screen.getByTestId('pattern-plus'));
      await waitFor(() => {
        expect(screen.getByTestId('pattern-plus-instrument-factory.grand')).toBeInTheDocument();
      });
      fireEvent.click(screen.getByTestId('pattern-plus-instrument-factory.grand'));
      await waitFor(() => {
        expect(asked('pattern_rack_new_row')).toHaveLength(1);
      });
      const name = String(asked('pattern_rack_new_row')[0]?.name);
      expect(name).toBe(`${'a'.repeat(63)}🎹`);
      expect([...name]).toHaveLength(64);
      // ⚠ `encodeURIComponent` throws on a lone surrogate, as the IPC's UTF-8 does.
      expect(() => encodeURIComponent(name), 'a lone surrogate was sent').not.toThrow();
    });

    it('⛔ typing narrows the instruments; Escape closes it and gives the key its focus', async () => {
      reply.instruments = [
        piano,
        { ...piano, typeId: 'factory.bass', name: 'Sub Bass', family: 'Bass' },
      ];
      await open([aRow()]);
      fireEvent.click(screen.getByTestId('pattern-plus'));
      await waitFor(() => {
        expect(screen.getByTestId('pattern-plus-instrument-factory.bass')).toBeInTheDocument();
      });
      fireEvent.change(screen.getByTestId('pattern-plus-search'), { target: { value: 'grand' } });
      expect(screen.queryByTestId('pattern-plus-instrument-factory.bass')).toBeNull();
      expect(screen.getByTestId('pattern-plus-instrument-factory.grand')).toBeInTheDocument();
      fireEvent.keyDown(screen.getByTestId('pattern-plus-search'), { key: 'Escape' });
      expect(screen.queryByTestId('pattern-plus-box')).toBeNull();
      expect(document.activeElement).toBe(screen.getByTestId('pattern-plus'));
    });
  });
});

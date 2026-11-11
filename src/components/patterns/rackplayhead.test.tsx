/**
 * ⛔⛔ **THE PLAYHEAD, INSIDE THE PATTERN** — TASK-387C (*"the playhead draws
 * inside the pattern in the rack"*).
 *
 * ▶ Driven the way the poller drives it — `publishSnapshot`, the one door every
 * meter reading comes through — and asserted at the DOM the stylesheet reads:
 * the rack's `data-playing` and `--rack-step`, and each step's own `--rack-cell`.
 */

import { act, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ListeningState } from '../../bindings/ListeningState';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackView } from '../../bindings/PatternRackView';
import type { Signals } from '../../lib/meterBridge';
import { idleSnapshot } from '../../test/snapshot';

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
  reply: {
    view: null as PatternRackView | null,
    /** ⚠ What Rust holds — the session's switch; `undefined` answers nothing. */
    listening: undefined as ListeningState | undefined,
    /** ⚠ While set, the next `transport_listening` answers once it settles. */
    listeningGate: null as Promise<void> | null,
  },
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'transport_listening') {
      const gate = reply.listeningGate;
      reply.listeningGate = null;
      return gate === null ? Promise.resolve(reply.listening) : gate.then(() => reply.listening);
    }
    return Promise.resolve(name === 'pattern_rack' ? reply.view : undefined);
  }),
  callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name !== 'transport_listen') return Promise.resolve({ value: undefined });
    // ⚠ Rust takes it: the answer is what it now holds.
    const pattern = (args?.pattern as string | null | undefined) ?? null;
    reply.listening = {
      mode: String(args?.mode),
      pattern,
      lengthTicks: 3840,
      movedTo: null,
    };
    return Promise.resolve({ value: reply.listening });
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const { PatternRack } = await import('./PatternRack');
const { openPattern, refreshPatternRack, resetPatternRackForTest, usePatternRack } =
  await import('../../state/patternrack');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { refreshListening, resetListeningForTest, useListening, watchListening } =
  await import('../../state/listening');

const BAR = 3840;
/** Subticks per tick — `state/arrangement.ts`'s. */
const PER = 65_536;

function aRow(): PatternRackRow {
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
  };
}

/** One pattern of `bars` bars, sixteen steps a bar. */
function aPattern(id: string, bars = 1): PatternRackView['patterns'][number] {
  return {
    id,
    name: id,
    rows: [{ ...aRow(), lengthTicks: bars * BAR }],
    bars,
    grid: 16,
    lengthTicks: bars * BAR,
    stepTicks: 240,
    steps: 16 * bars,
    swing: 0,
    maxSteps: 256,
    barSteps: 16,
  };
}

function aRack(bars = 1, others: readonly string[] = []): PatternRackView {
  return {
    patterns: [aPattern('pattern-1', bars), ...others.map((id) => aPattern(id))],
    tracks: [{ id: 'track-keys', name: 'Keys', kind: 'midi' }],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

/** The transport where the engine says it is — and the windows' counters with it. */
function heard(state: 'playing' | 'stopped', tick: number, signals: Partial<Signals> = {}): void {
  act(() => {
    publishSnapshot(
      idleSnapshot(signals, {
        transport: { position: tick * PER, state, xruns: 0, seconds: 0, countIn: 0 },
      }),
    );
  });
}

/** Every ask of one command, newest last. */
function asked(name: string): Record<string, unknown>[] {
  return asks.filter((one) => one.name === name).map((one) => one.args ?? {});
}

/** Rust in pattern mode, looping `pattern` of `bars` bars. */
function looping(pattern: string, bars = 1): ListeningState {
  return { mode: 'pattern', pattern, lengthTicks: bars * BAR, movedTo: null };
}

async function openRack(view: PatternRackView = aRack()): Promise<HTMLElement> {
  reply.view = view;
  render(<PatternRack />);
  await waitFor(() => {
    expect(screen.getByTestId('rack-steps-track-keys')).toBeInTheDocument();
  });
  return screen.getByTestId('pattern-rack');
}

describe('⛔⛔ TASK-387C — the playhead inside the pattern', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.listening = undefined;
    reply.listeningGate = null;
    resetPatternRackForTest();
    resetMetersForTest();
    resetListeningForTest();
  });
  afterEach(() => {
    resetMetersForTest();
    resetListeningForTest();
  });

  it('⛔ every step carries its own index, for the ring the rack names', async () => {
    await openRack();
    const cell = (at: number) =>
      screen.getByTestId(`rack-step-track-keys-60-${at}`).style.getPropertyValue('--rack-cell');
    expect(cell(0)).toBe('0');
    expect(cell(9)).toBe('9');
  });

  it('⛔⛔ in pattern mode, the step the playhead is in — wrapped by the pattern', async () => {
    useListening.setState({ mode: 'pattern', pattern: 'pattern-1' });
    const rack = await openRack();

    heard('playing', 5 * 240 + 100);
    expect(rack.dataset.playing).toBe('true');
    expect(rack.getAttribute('style')).toBe('--rack-step: 5');

    // ⚠ A reading a block past the wrap still lands inside the pattern.
    heard('playing', BAR + 3 * 240);
    expect(rack.getAttribute('style')).toBe('--rack-step: 3');
  });

  it('⛔ none in song mode, none stopped, none for another pattern', async () => {
    const rack = await openRack();
    heard('playing', 480);
    expect(rack.dataset.playing, 'song mode').toBe('false');

    act(() => {
      useListening.setState({ mode: 'pattern', pattern: 'pattern-1' });
    });
    heard('stopped', 720);
    expect(rack.dataset.playing, 'the transport stopped').toBe('false');

    act(() => {
      useListening.setState({ mode: 'pattern', pattern: 'pattern-other' });
    });
    heard('playing', 960);
    expect(rack.dataset.playing, 'another pattern is looping').toBe('false');
  });

  // ⛔ R5C-3, M3's closeout round five (2026-10-31). ▶ The ring wrapped by the
  // length the switch reported when it was thrown, so a pattern made longer —
  // Bars, an undo, a metre — wrapped back into bar one while the engine played
  // bar two.
  it('⛔⛔ the ring wraps at the pattern’s length NOW, after Bars made it longer', async () => {
    reply.listening = looping('pattern-1');
    await act(async () => {
      await refreshListening();
    });
    const rack = await openRack(aRack(1));
    // ⚠ Bars 1 → 2: the model and the engine loop two bars; the rack re-reads.
    reply.view = aRack(2);
    reply.listening = looping('pattern-1', 2);
    await act(async () => {
      await refreshPatternRack();
    });
    await waitFor(() => {
      expect(screen.getByTestId('rack-step-track-keys-60-31')).toBeInTheDocument();
    });
    // The engine is in bar two, its fourth step: the twentieth.
    heard('playing', BAR + 3 * 240);
    expect(rack.getAttribute('style'), '⛔⛔ the ring is drawn in bar one').toBe('--rack-step: 19');
  });

  // ⛔⛔ R5C-2, M3's closeout round five (2026-10-31). ▶ The switch was read, and
  // the open pattern followed, only by the transport bar's switch — and a rack
  // in a window of its own (`PanelWindow` → `contentFor('patterns')`) mounts
  // neither. So it drew no playhead, another pattern opened in it looped
  // nothing new, and the main window's press sent a pattern it never saw.
  describe('⛔⛔ a rack in a window of its own (R5C-2)', () => {
    it('⛔⛔ reads the switch as it opens, and draws the playhead', async () => {
      reply.listening = looping('pattern-1');
      const rack = await openRack();
      await waitFor(() => {
        expect(
          asked('transport_listening'),
          '⛔⛔ the rack never asked which side the switch is on',
        ).not.toHaveLength(0);
      });
      heard('playing', 5 * 240);
      expect(rack.dataset.playing, '⛔⛔ the rack draws no playhead').toBe('true');
      expect(rack.getAttribute('style')).toBe('--rack-step: 5');
    });

    it('⛔⛔ hears a switch thrown in ANOTHER window, on the snapshot’s counter', async () => {
      reply.listening = { mode: 'song', pattern: null, lengthTicks: 0, movedTo: null };
      const rack = await openRack();
      heard('playing', 5 * 240, { listen: 0 });
      expect(rack.dataset.playing).toBe('false');
      // ⚠ The main window throws it: Rust holds Pattern now, and says so by
      // moving the counter every window reads.
      reply.listening = looping('pattern-1');
      heard('playing', 5 * 240, { listen: 1 });
      await waitFor(() => {
        expect(useListening.getState().mode, '⛔⛔ the switch never reached this window').toBe(
          'pattern',
        );
      });
      heard('playing', 6 * 240, { listen: 1 });
      expect(rack.dataset.playing, '⛔⛔ no playhead after the switch').toBe('true');
    });

    it('⛔⛔ another pattern opened in it is the one that loops', async () => {
      reply.listening = looping('pattern-1');
      await openRack(aRack(1, ['pattern-2']));
      await waitFor(() => {
        expect(useListening.getState().mode).toBe('pattern');
      });
      act(() => {
        openPattern('pattern-2');
      });
      await waitFor(() => {
        expect(
          asked('transport_listen').at(-1),
          '⛔⛔ the pattern opened in the rack’s window does not loop',
        ).toEqual({ mode: 'pattern', pattern: 'pattern-2' });
      });
    });

    it('⛔⛔ a switch thrown elsewhere on a pattern it is not showing loops the one it shows', async () => {
      reply.listening = { mode: 'song', pattern: null, lengthTicks: 0, movedTo: null };
      await openRack(aRack(1, ['pattern-2']));
      act(() => {
        openPattern('pattern-2');
      });
      await waitFor(() => {
        expect(usePatternRack.getState().open).toBe('pattern-2');
      });
      heard('stopped', 0, { listen: 0 });
      // ⚠ The main window's press, with the pattern IT last had open.
      reply.listening = looping('pattern-1');
      heard('stopped', 0, { listen: 1 });
      await waitFor(() => {
        expect(
          asked('transport_listen').at(-1),
          '⛔⛔ the pattern on screen was not the one that loops',
        ).toEqual({ mode: 'pattern', pattern: 'pattern-2' });
      });
    });
  });

  // ⛔⛔ R6C-1, M3's closeout round six (2026-10-31). ▶ A rack opening — in a
  // window of its own, on a reload, docked back — switched what loops. Its
  // `open` starts `null`, the first read falls back to the first pattern, and
  // the follow took that fallback for a pattern the producer opened; the
  // window's first snapshot did the same, its "before" being the store's
  // default *Song*. Docked back, the main window drew the pattern it had open
  // before the rack left, while the one opened out there looped. ⚠ A rack that
  // opens shows the pattern that loops; only a pattern the PRODUCER opens is
  // followed.
  describe('⛔⛔ a rack that opens shows what loops, and never changes it (R6C-1)', () => {
    /** Three patterns; Rust loops the third. */
    const THREE = (): PatternRackView => aRack(1, ['pattern-2', 'pattern-3']);

    /** Every promise the rack's reads and the switch's left, through. */
    async function settled(): Promise<void> {
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 20));
      });
    }

    it('⛔⛔ a rack opening in a window of its own while pattern-3 loops throws nothing', async () => {
      reply.listening = looping('pattern-3');
      reply.view = THREE();
      render(<PatternRack />);
      // ⚠ The poller's first snapshot in this window, before anything is read.
      heard('playing', 0, { listen: 7 });
      await settled();
      expect(
        asked('transport_listen'),
        `⛔⛔ opening the rack switched the loop; it shows ${String(usePatternRack.getState().open)}`,
      ).toEqual([]);
    });

    it('⛔⛔ …nor does its first snapshot, read before the rack’s own read of the switch answers', async () => {
      reply.listening = looping('pattern-3');
      let answer: () => void = () => undefined;
      reply.listeningGate = new Promise<void>((resolve) => {
        answer = resolve;
      });
      // ⚠ The rack's patterns are read; its read of the switch is still out.
      await openRack(THREE());
      heard('playing', 0, { listen: 7 });
      await settled();
      expect(
        asked('transport_listen'),
        '⛔⛔ the window’s first snapshot switched the loop to the rack’s first pattern',
      ).toEqual([]);
      answer();
      await waitFor(() => {
        expect(usePatternRack.getState().open).toBe('pattern-3');
      });
      await settled();
      expect(asked('transport_listen')).toEqual([]);
    });

    it('⛔⛔ …and shows the pattern that loops', async () => {
      reply.listening = looping('pattern-3');
      await openRack(THREE());
      heard('playing', 0, { listen: 7 });
      await waitFor(() => {
        expect(
          usePatternRack.getState().open,
          '⛔⛔ the rack opened on a pattern that is not the one looping',
        ).toBe('pattern-3');
      });
      // ⚠ Its steps read with it: only the open pattern's rows carry them.
      expect(asked('pattern_rack').at(-1)).toEqual({ open: 'pattern-3' });
      heard('playing', 5 * 240);
      expect(screen.getByTestId('pattern-rack').dataset.playing, 'no playhead drawn').toBe('true');
    });

    it('⛔⛔ a rack docked back shows the pattern that loops, not the one it had before', async () => {
      // The main window: its rack had pattern-1 open before it left, and its
      // transport bar's watcher kept up with the switch all along.
      usePatternRack.setState({ view: THREE(), open: 'pattern-1' });
      reply.view = THREE();
      reply.listening = looping('pattern-1');
      const transportBar = watchListening();
      try {
        heard('playing', 0, { listen: 1 });
        // ⚠ Out there, pattern-3 was opened, and loops; the counter moved.
        reply.listening = looping('pattern-3');
        heard('playing', 0, { listen: 2 });
        await waitFor(() => {
          expect(useListening.getState().pattern).toBe('pattern-3');
        });
        asks.length = 0;
        // The rack docks back.
        render(<PatternRack />);
        await waitFor(() => {
          expect(
            usePatternRack.getState().open,
            '⛔⛔ the rack docked back draws a pattern that is not the one looping',
          ).toBe('pattern-3');
        });
        await settled();
        expect(asked('transport_listen'), '⛔⛔ docking the rack switched the loop').toEqual([]);
      } finally {
        transportBar();
      }
    });

    it('⚠ in song mode, a rack that opens opens no other pattern and throws nothing', async () => {
      reply.listening = { mode: 'song', pattern: null, lengthTicks: 0, movedTo: null };
      await openRack(THREE());
      heard('playing', 0, { listen: 7 });
      await settled();
      expect(usePatternRack.getState().open).toBe('pattern-1');
      expect(asked('transport_listen')).toEqual([]);
    });
  });
});

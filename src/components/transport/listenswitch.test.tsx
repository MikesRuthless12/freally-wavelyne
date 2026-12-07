/**
 * ⛔⛔ **PATTERN / SONG, DRIVEN** — TASK-387C, FL Studio's PAT/SONG switch.
 *
 * ▶ *"A Pattern / Song switch beside the transport. In Pattern mode, Play loops
 * the open pattern … Song mode is today's transport."* Each case is a press a
 * producer makes, asserted at what reaches Rust and what is drawn from Rust's
 * answer — the playing itself is `patternplay.rs`'s and the render test's.
 *
 * ⚠ **It is mounted through the real `TransportBar`**, because a switch that
 * exists and is reachable by nobody is this codebase's most recorded defect.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ListeningState } from '../../bindings/ListeningState';
import type { PatternRackView } from '../../bindings/PatternRackView';
import { idleSnapshot } from '../../test/snapshot';

const { asks, reply } = vi.hoisted(() => {
  // ⚠ What Rust holds — the session's switch.
  const listening: ListeningState = { mode: 'song', pattern: null, lengthTicks: 0, movedTo: null };
  return {
    asks: [] as { name: string; args: Record<string, unknown> | undefined }[],
    reply: {
      listening,
      rack: null as PatternRackView | null,
      refusal: undefined as string | undefined,
      /** ⚠ While set, the first `transport_listen` is held until it settles. */
      gate: null as Promise<void> | null,
    },
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name === 'transport_listening') return Promise.resolve(reply.listening);
    if (name === 'pattern_rack') return Promise.resolve(reply.rack);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn(async (name: string, args?: Record<string, unknown>) => {
    asks.push({ name, args });
    if (name !== 'transport_listen') return { value: undefined };
    const gate = reply.gate;
    reply.gate = null;
    if (gate !== null) await gate;
    if (reply.refusal !== undefined) return { error: reply.refusal };
    // ⚠ Rust takes it: the answer is what it now holds, and where it put the
    // playhead.
    const mode = String(args?.mode);
    const pattern = (args?.pattern as string | null | undefined) ?? null;
    reply.listening = {
      mode,
      pattern: mode === 'pattern' ? pattern : null,
      lengthTicks: mode === 'pattern' ? 3840 : 0,
      movedTo: mode === 'pattern' ? 0 : 7 * 3840 * 65_536,
    };
    return { value: reply.listening };
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const { TransportBar } = await import('./TransportBar');
const { refreshListening, resetListeningForTest, useListening } =
  await import('../../state/listening');
const { resetPatternRackForTest, openPattern } = await import('../../state/patternrack');
const { passStart, resetPassForTest } = await import('../../state/passmark');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');

/** The transport doing `state`, as the engine publishes it. */
function transport(state: 'playing' | 'stopped' | 'recording'): void {
  act(() => {
    publishSnapshot(
      idleSnapshot({}, { transport: { position: 0, state, xruns: 0, seconds: 0, countIn: 0 } }),
    );
  });
}

/** Two patterns, the first open once read. */
function aRack(): PatternRackView {
  const pattern = (id: string, name: string) => ({
    id,
    name,
    rows: [],
    bars: 1,
    grid: 16,
    lengthTicks: 3840,
    stepTicks: 240,
    steps: 16,
    swing: 0,
    maxSteps: 256,
    barSteps: 16,
  });
  return {
    patterns: [pattern('pattern-1', 'Verse'), pattern('pattern-2', 'Hook')],
    tracks: [],
    maxRows: 512,
    maxPatterns: 512,
    ppq: 960,
  };
}

function asked(name: string): Record<string, unknown>[] {
  return asks.filter((one) => one.name === name).map((one) => one.args ?? {});
}

describe('⛔⛔ TASK-387C — the Pattern / Song switch', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.listening = { mode: 'song', pattern: null, lengthTicks: 0, movedTo: null };
    reply.rack = aRack();
    reply.refusal = undefined;
    reply.gate = null;
    resetListeningForTest();
    resetPatternRackForTest();
    resetPassForTest();
    resetMetersForTest();
  });
  afterEach(() => {
    resetListeningForTest();
    resetMetersForTest();
  });

  it('⛔ sits beside the transport: a named group of two real buttons, Song on', () => {
    render(<TransportBar />);
    const group = screen.getByRole('group', { name: 'transport.listen.label' });
    expect(within(screen.getByTestId('transport')).getByTestId('transport-listen')).toBe(group);
    const pattern = within(group).getByRole('button', { name: 'transport.listen.pattern' });
    const song = within(group).getByRole('button', { name: 'transport.listen.song' });
    // ⚠ Keyboard-reachable: real buttons, in the tab order.
    expect(pattern.tagName).toBe('BUTTON');
    expect(pattern).not.toHaveAttribute('tabindex', '-1');
    expect(song).toHaveAttribute('aria-pressed', 'true');
    expect(pattern).toHaveAttribute('aria-pressed', 'false');
    // ⛔ The fleet's toggle look: the transport's toggles' class.
    expect(pattern).toHaveClass('wavelyne-transport-button');
    expect(pattern).toHaveAttribute('data-hint', 'hints.listenPattern');
    expect(song).toHaveAttribute('data-hint', 'hints.listenSong');
  });

  it('⛔⛔ is a segmented switch in a well, and the arrows move along it (TASK-437I)', () => {
    // ⚠ THE LAYOUT PASS: direction C's segmented switch — the pair side by side
    // in a recessed well, `aria-pressed` per cap (MASTER.md § 2), the arrows
    // moving between them, mirrored right to left; Enter or Space throws it.
    render(<TransportBar />);
    const group = screen.getByTestId('transport-listen');
    expect(group).toHaveClass('wavelyne-kit-well');
    const pattern = screen.getByTestId('transport-listen-pattern');
    const song = screen.getByTestId('transport-listen-song');
    pattern.focus();
    fireEvent.keyDown(pattern, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(song);
    fireEvent.keyDown(song, { key: 'ArrowLeft' });
    expect(document.activeElement).toBe(pattern);
    // ⚠ Moving is not throwing: nothing is sent until a press.
    expect(asked('transport_listen')).toEqual([]);
    document.documentElement.dir = 'rtl';
    try {
      fireEvent.keyDown(pattern, { key: 'ArrowLeft' });
      expect(document.activeElement).toBe(song);
    } finally {
      document.documentElement.dir = 'ltr';
    }
  });

  it('⛔⛔ Pattern sends the rack’s open pattern to Rust, and draws Rust’s answer', async () => {
    render(<TransportBar />);
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    await waitFor(() => {
      expect(screen.getByTestId('transport-listen-pattern')).toHaveAttribute(
        'aria-pressed',
        'true',
      );
    });
    // ⚠ This window had not read the rack: it is read first, so the switch is
    // never thrown onto nothing.
    expect(asked('pattern_rack')).not.toHaveLength(0);
    expect(asked('transport_listen').at(-1)).toEqual({ mode: 'pattern', pattern: 'pattern-1' });
    expect(screen.getByTestId('transport-listen-song')).toHaveAttribute('aria-pressed', 'false');
    // ⛔ The space bar's return point moved with the playhead.
    expect(passStart()).toBe(0);

    fireEvent.click(screen.getByTestId('transport-listen-song'));
    await waitFor(() => {
      expect(useListening.getState().mode).toBe('song');
    });
    expect(asked('transport_listen').at(-1)).toEqual({ mode: 'song', pattern: null });
    expect(passStart()).toBe(7 * 3840 * 65_536);
  });

  it('⛔⛔ is remembered for the session: a window that opens draws it where Rust holds it', async () => {
    reply.listening = { mode: 'pattern', pattern: 'pattern-2', lengthTicks: 3840, movedTo: null };
    render(<TransportBar />);
    await waitFor(() => {
      expect(screen.getByTestId('transport-listen-pattern')).toHaveAttribute(
        'aria-pressed',
        'true',
      );
    });
    expect(asked('transport_listening')).toHaveLength(1);
    // ⚠ Reading it threw nothing: no switch was sent.
    expect(asked('transport_listen')).toHaveLength(0);
  });

  it('⛔ another pattern opened while it says Pattern is the one that loops', async () => {
    render(<TransportBar />);
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    await waitFor(() => {
      expect(useListening.getState().pattern).toBe('pattern-1');
    });
    act(() => {
      openPattern('pattern-2');
    });
    await waitFor(() => {
      expect(asked('transport_listen').at(-1)).toEqual({ mode: 'pattern', pattern: 'pattern-2' });
    });
  });

  it('⚠ in song mode, opening a pattern throws nothing', async () => {
    render(<TransportBar />);
    act(() => {
      openPattern('pattern-2');
    });
    await waitFor(() => {
      expect(asked('pattern_rack')).not.toHaveLength(0);
    });
    expect(asked('transport_listen')).toHaveLength(0);
  });

  it('⛔ a refusal is said, and the switch stays where Rust has it', async () => {
    reply.refusal = 'Finish the take first: a take is being written into the song.';
    render(<TransportBar />);
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    expect(await screen.findByTestId('transport-listen-problem')).toHaveTextContent(
      'Finish the take first',
    );
    expect(screen.getByTestId('transport-listen-song')).toHaveAttribute('aria-pressed', 'true');
  });

  // ⛔ R5C-10, M3's closeout round five (2026-10-31). ▶ The refusal was cleared
  // only by a switch that took, so *"Finish the take first"* stayed up long
  // after the take was finished.
  it('⛔⛔ the refusal goes once the take is over', async () => {
    reply.refusal = 'Finish the take first: a take is being written into the song.';
    render(<TransportBar />);
    transport('recording');
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    await screen.findByTestId('transport-listen-problem');
    transport('recording');
    expect(screen.getByTestId('transport-listen-problem'), 'cleared while still recording').toBe(
      screen.getByRole('alert'),
    );
    transport('stopped');
    await waitFor(() => {
      expect(
        screen.queryByTestId('transport-listen-problem'),
        '⛔⛔ "finish the take first" outlived the take',
      ).toBeNull();
    });
  });

  it('⛔⛔ the refusal goes when the switch is read again', async () => {
    reply.refusal = 'Finish the take first: a take is being written into the song.';
    render(<TransportBar />);
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    await screen.findByTestId('transport-listen-problem');
    await act(async () => {
      await refreshListening();
    });
    expect(
      screen.queryByTestId('transport-listen-problem'),
      '⛔⛔ a refusal outlived the read that says where the switch is',
    ).toBeNull();
  });

  // ⛔ R5C-10. ▶ A press was compared with the side Rust last answered, so Song
  // pressed while a Pattern switch was still out was dropped as "already on".
  it('⛔⛔ the last press wins: Song pressed while a Pattern switch is out is sent', async () => {
    let release: () => void = () => undefined;
    reply.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    render(<TransportBar />);
    fireEvent.click(screen.getByTestId('transport-listen-pattern'));
    await waitFor(() => {
      expect(asked('transport_listen')).toHaveLength(1);
    });
    fireEvent.click(screen.getByTestId('transport-listen-song'));
    await act(async () => {
      release();
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(
        asked('transport_listen').at(-1),
        '⛔⛔ the second press was dropped while the first was out',
      ).toEqual({ mode: 'song', pattern: null });
    });
    await waitFor(() => {
      expect(screen.getByTestId('transport-listen-song')).toHaveAttribute('aria-pressed', 'true');
    });
    expect(useListening.getState().mode).toBe('song');
  });

  // ⛔ R6C-4, M3's closeout round six (2026-10-31). ▶ The follow measured the
  // side Rust last answered, not the side the newest press asked for: Song
  // pressed, then another pattern opened while it was out, threw the switch
  // back to Pattern — the producer's last press undone.
  it('⛔⛔ the last press wins over a follow: a pattern opened while Song is out keeps Song', async () => {
    reply.listening = { mode: 'pattern', pattern: 'pattern-1', lengthTicks: 3840, movedTo: null };
    render(<TransportBar />);
    await waitFor(() => {
      expect(useListening.getState().mode).toBe('pattern');
    });
    let release: () => void = () => undefined;
    reply.gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    fireEvent.click(screen.getByTestId('transport-listen-song'));
    act(() => {
      openPattern('pattern-2');
    });
    await act(async () => {
      release();
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    await waitFor(() => {
      expect(useListening.getState().asked).toBeNull();
    });
    expect(
      useListening.getState().mode,
      `⛔⛔ the producer’s last press (Song) was undone by a follow; sent ${JSON.stringify(asked('transport_listen'))}`,
    ).toBe('song');
    expect(asked('transport_listen').at(-1)).toEqual({ mode: 'song', pattern: null });
  });
});

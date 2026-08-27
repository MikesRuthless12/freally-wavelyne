/**
 * ⛔ **The arrangement's readout says where the playhead is.**
 *
 * Owner's requirement, 2026-08-26: *"for the time for the arrangement view, it
 * should state where the playhead marker actually is in arrangement view not
 * just 5:00 of 120 min"* — and *"for the end of the track and the 120 min.
 * total"*. It read `5:00 of 120 min` and nothing else, so a producer watching a
 * take go by had no number for where it was.
 */

import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { Readout } = await import('./Readout');
const { useMeterState } = await import('../../state/meters');
const { SUBTICKS_PER_TICK } = await import('../../state/arrangement');

const PPQ = 960;

function view(): ArrangementView {
  return {
    ppq: PPQ,
    tracks: [],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    tempoMap: [],
    lengthSeconds: 300,
    maxLengthMinutes: 120,
  } as unknown as ArrangementView;
}

/** Publishes a playhead the way the meter snapshot does. */
function playheadAt(tick: number, seconds: number): void {
  useMeterState.setState({
    snapshot: {
      overflowed: false,
      channels: [],
      transport: {
        position: tick * SUBTICKS_PER_TICK,
        state: 'playing',
        xruns: 0,
        seconds,
        countIn: 0,
      },
    },
  });
}

/**
 * ⚠ **A hand-driven animation frame.**
 *
 * The readout runs its own `requestAnimationFrame` loop on purpose — see
 * `Readout`. Fake timers cannot drive that: the loop re-registers itself, so an
 * advancing clock either runs it forever or leaves a timer behind that
 * `cancelAnimationFrame` is then blamed for clearing. This holds the one pending
 * callback and runs it when the test says so.
 */
let queued: FrameRequestCallback | null = null;

async function frame(): Promise<void> {
  await act(async () => {
    const run = queued;
    queued = null;
    run?.(0);
    await Promise.resolve();
  });
}

describe('the arrangement readout', () => {
  beforeEach(() => {
    queued = null;
    vi.stubGlobal('requestAnimationFrame', (fn: FrameRequestCallback) => {
      queued = fn;
      return 1;
    });
    vi.stubGlobal('cancelAnimationFrame', () => {
      queued = null;
    });
  });

  it('⛔ shows the playhead, the end of the track and the ceiling', async () => {
    // Two bars and one beat in, at 4/4 — bar 3, beat 2 — and 4.25 seconds.
    playheadAt(2 * 4 * PPQ + PPQ, 4.25);
    render(<Readout view={view()} />);
    await frame();

    const shown = screen.getByTestId('arrangement-length').textContent ?? '';
    expect(shown).toContain('3.2');
    // ⛔ Where it is…
    expect(shown).toContain('0:04.2');
    // …where the track ends…
    expect(shown).toContain('5:00.0');
    // …and the ceiling, which TASK-045A wants said rather than discovered.
    expect(shown).toContain('120');
  });

  it('⛔ follows the playhead without React re-rendering', async () => {
    playheadAt(0, 0);
    render(<Readout view={view()} />);
    await frame();
    const before = screen.getByTestId('arrangement-length').textContent ?? '';

    playheadAt(8 * 4 * PPQ, 64.5);
    await frame();
    const after = screen.getByTestId('arrangement-length').textContent ?? '';

    expect(after).not.toBe(before);
    expect(after).toContain('9.1');
    expect(after).toContain('1:04.5');
  });
});

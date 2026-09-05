/**
 * ⛔ **The arrangement's readout says where the playhead is.**
 *
 * Owner's requirement, 2026-08-26: *"for the time for the arrangement view, it
 * should state where the playhead marker actually is in arrangement view not
 * just 5:00 of 120 min"* — and *"for the end of the track and the 120 min.
 * total"*. It read `5:00 of 120 min` and nothing else, so a producer watching a
 * take go by had no number for where it was.
 *
 * ⚠ **These drive `publishSnapshot`, the path the poller drives.** Writing the
 * store directly would assert on a component that never heard anything, and
 * would go green the day the subscription broke.
 */

import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { MeterSnapshot } from '../../lib/meterBridge';

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const { Readout } = await import('./Readout');
const { publishSnapshot } = await import('../../state/meters');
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

/** A snapshot carrying the playhead at `tick`. */
function at(tick: number, seconds: number): MeterSnapshot {
  return {
    overflowed: false,
    signals: {
      seam: 0,
      attention: 0,
      panels: 0,
      dropSerial: 0,
      dropState: 0,
      dropX: 0,
      dropY: 0,
      convertState: 0,
      convertPermille: 0,
    },
    channels: [],
    transport: {
      position: tick * SUBTICKS_PER_TICK,
      state: 'playing',
      xruns: 0,
      seconds,
      countIn: 0,
    },
  };
}

/** Publishes a snapshot the way the poller does. */
function publish(snapshot: MeterSnapshot): void {
  act(() => {
    publishSnapshot(snapshot);
  });
}

describe('the arrangement readout', () => {
  it('⛔ shows the playhead, the end of the track and the ceiling', () => {
    render(<Readout view={view()} />);
    // Two bars and one beat in, at 4/4 — bar 3, beat 2 — and 4.25 seconds.
    publish(at(2 * 4 * PPQ + PPQ, 4.25));

    const shown = screen.getByTestId('arrangement-length').textContent ?? '';
    expect(shown).toContain('3.2');
    // ⛔ Where it is…
    expect(shown).toContain('0:04.2');
    // …where the track ends…
    expect(shown).toContain('5:00.0');
    // …and the ceiling, which TASK-045A wants said rather than discovered.
    expect(shown).toContain('120');
  });

  it('⛔ follows the playhead without React re-rendering', () => {
    render(<Readout view={view()} />);
    publish(at(0, 0));
    const before = screen.getByTestId('arrangement-length').textContent ?? '';

    publish(at(8 * 4 * PPQ, 64.5));
    const after = screen.getByTestId('arrangement-length').textContent ?? '';

    expect(after).not.toBe(before);
    expect(after).toContain('9.1');
    expect(after).toContain('1:04.5');
  });
});

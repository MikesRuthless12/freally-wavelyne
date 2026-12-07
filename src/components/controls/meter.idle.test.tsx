/**
 * ⛔⛔ **A SILENT METER ASKS FOR NO FRAMES** — TASK-679D (the owner,
 * 2026-11-14: *"fast and nimble, not slow and hogging the ram and cpu usage"*).
 *
 * ▶ Every meter ran its own `requestAnimationFrame` loop from mount to unmount:
 * a mixer of forty strips in silence asked for forty frames a frame, each one
 * stepping ballistics that had nothing to step. The ballistics bail out on an
 * unchanged state, so nothing re-rendered — but the loops alone keep the page
 * from ever idling. ⛔ Now a meter's loop stops once it is at the floor with
 * nothing lit and silence coming in, and starts again the moment the level
 * moves. ⚠ The fall and the peak hold run to the end first: a loop that
 * stopped while a peak was held would leave the marker lit for ever.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { FLOOR_DB, PEAK_HOLD_MS } from './ballistics';
import { Meter } from './Meter';

let pending: FrameRequestCallback[] = [];
let clock = 0;

/** Runs every frame asked for, `ms` after the last. */
function frame(ms = 16): void {
  clock += ms;
  const due = pending;
  pending = [];
  act(() => {
    for (const run of due) run(clock);
  });
}

beforeEach(() => {
  pending = [];
  clock = 1_000;
  vi.spyOn(performance, 'now').mockImplementation(() => clock);
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    pending.push(run);
    return pending.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe('⛔ a meter in silence', () => {
  it('⛔ asks for no frame once it is at rest', () => {
    render(<Meter label="Master" level={FLOOR_DB} testId="meter" />);
    frame();
    frame();
    expect(pending).toHaveLength(0);
  });

  it('⛔ starts again when the level moves, and shows it', () => {
    const { rerender } = render(<Meter label="Master" level={FLOOR_DB} testId="meter" />);
    frame();
    frame();
    rerender(<Meter label="Master" level={-6} testId="meter" />);
    expect(pending.length).toBeGreaterThan(0);
    frame();
    expect(screen.getByTestId('meter')).toHaveAttribute('aria-valuenow', '-6');
  });

  it('⚠ runs the fall and the peak hold to the end before it stops', () => {
    const { rerender } = render(<Meter label="Master" level={-6} testId="meter" />);
    frame();
    rerender(<Meter label="Master" level={FLOOR_DB} testId="meter" />);
    // The level is down in under a second; the peak is held past it.
    for (let at = 0; at < 70; at += 1) frame();
    expect(pending.length).toBeGreaterThan(0);
    const leds = () => [...screen.getByTestId('meter').querySelectorAll('[data-lit="true"]')];
    expect(leds().length).toBeGreaterThan(0);
    // …and once the hold and the marker's fall are over, nothing is lit and nothing is asked.
    for (let at = 0; at < (PEAK_HOLD_MS + 2_000) / 16; at += 1) frame();
    expect(leds()).toHaveLength(0);
    expect(pending).toHaveLength(0);
  });
});

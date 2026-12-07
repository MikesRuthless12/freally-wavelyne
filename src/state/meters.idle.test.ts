/**
 * ⛔⛔ **A QUIET SESSION READS THE METERS TEN TIMES A SECOND, NOT SIXTY** —
 * TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
 * ram and cpu usage"*).
 *
 * ▶ Every window read `meter://snapshot` on every animation frame for its whole
 * life: the transport stopped, every channel silent and nothing changing, still
 * sixty fetches a second per window — each one a request through WebView2 into
 * the application and back. ⛔ Now, once [[QUIET_FRAMES]] snapshots in a row
 * have said nothing new, the poller reads every [[IDLE_POLL_MS]] instead; the
 * first snapshot that says anything (a level, the transport, a counter, a drag)
 * and the first key or press in the window bring it back to frame rate at once.
 * ⚠ The engine's accumulators drain on read, so a peak that arrives while the
 * poller is slow is still the one the next read reports — late by at most
 * [[IDLE_POLL_MS]], never lost.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { MeterSnapshot } from '../lib/meterBridge';
import { idleSnapshot } from '../test/snapshot';

/** What the next read answers. */
let answer: MeterSnapshot = idleSnapshot();
const read = vi.fn(() => Promise.resolve(answer));

vi.mock('../lib/meterBridge', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  readMeters: () => read(),
}));

const { IDLE_POLL_MS, QUIET_FRAMES, resetMetersForTest, watchMeters } = await import('./meters');
const { resetPanelsForTest } = await import('./panels');

/** The frames asked for and not cancelled, by handle. */
const asked = new Map<number, FrameRequestCallback>();
let handle = 0;
/** ⚠ What is still asked for — a frame cancelled is not. */
const frames = {
  get length(): number {
    return asked.size;
  },
};

/**
 * ⚠ A frame is a display frame: the clock moves on 17 ms first, as a 60 Hz screen's does — the
 * pollers read at most sixty times a second (`lib/readClock.ts`), so frames run back to back with
 * no time passing would be one turn.
 */
async function frame(): Promise<void> {
  vi.setSystemTime(Date.now() + 17);
  const due = [...asked.values()];
  asked.clear();
  for (const run of due) run(0);
  await vi.advanceTimersByTimeAsync(0);
}

/** Lets `ms` pass on the clock, the slow poller's reads landing as they go. */
async function wait(ms: number): Promise<void> {
  await vi.advanceTimersByTimeAsync(ms);
}

function sounding(peak: number): MeterSnapshot {
  return idleSnapshot({}, { channels: [{ peak, rms: peak, frames: 128, clipped: false }] });
}

beforeEach(() => {
  vi.useFakeTimers();
  // ⚠ The pollers' clock is the fake one: frames and timers both move it.
  vi.spyOn(performance, 'now').mockImplementation(() => Date.now());
  answer = idleSnapshot();
  read.mockClear();
  asked.clear();
  resetPanelsForTest();
  resetMetersForTest();
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
    handle += 1;
    asked.set(handle, run);
    return handle;
  });
  vi.stubGlobal('cancelAnimationFrame', (cancelled: number) => {
    asked.delete(cancelled);
  });
});

afterEach(() => {
  resetMetersForTest();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** A poller that has seen enough quiet snapshots to slow down. */
async function quieted(): Promise<() => void> {
  const stop = watchMeters();
  for (let at = 0; at <= QUIET_FRAMES; at += 1) await frame();
  return stop;
}

describe('⛔ the meter poller in a quiet session', () => {
  it('⛔ stops asking for frames and reads every IDLE_POLL_MS', async () => {
    const stop = await quieted();
    expect(frames.length).toBe(0);
    read.mockClear();
    await wait(1_000);
    expect(read).toHaveBeenCalledTimes(Math.floor(1_000 / IDLE_POLL_MS));
    stop();
  });

  it('⛔ a level coming in brings it back to frame rate at once', async () => {
    const stop = await quieted();
    answer = sounding(0.5);
    await wait(IDLE_POLL_MS);
    expect(frames.length).toBeGreaterThan(0);
    stop();
  });

  it('⛔ the transport rolling never lets it slow', async () => {
    answer = idleSnapshot(
      {},
      { transport: { position: 0, state: 'playing', xruns: 0, seconds: 0, countIn: 0 } },
    );
    const stop = watchMeters();
    for (let at = 0; at < QUIET_FRAMES * 2; at += 1) await frame();
    expect(frames.length).toBeGreaterThan(0);
    stop();
  });

  it('⛔ a counter another window moved brings it back — an edit, a preference', async () => {
    const stop = await quieted();
    answer = idleSnapshot({ seam: 1 });
    await wait(IDLE_POLL_MS);
    expect(frames.length).toBeGreaterThan(0);
    stop();
  });

  it('⛔ a key or a press in the window wakes it before the next slow read', async () => {
    const stop = await quieted();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }));
    expect(frames.length).toBeGreaterThan(0);
    stop();
  });

  it('⚠ the last watcher gone, nothing is read at all', async () => {
    const stop = await quieted();
    stop();
    read.mockClear();
    await wait(1_000);
    expect(read).not.toHaveBeenCalled();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }));
    expect(frames.length).toBe(0);
  });
});

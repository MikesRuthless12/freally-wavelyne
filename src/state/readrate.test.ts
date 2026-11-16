/**
 * ⛔⛔ **THE METERS AND THE FACES ARE READ AT MOST SIXTY TIMES A SECOND, WHATEVER THE DISPLAY** —
 * TASK-679D (the release-window probe, 2026-11-14).
 *
 * ▶ Both pollers read once per animation frame while anything moves, and an animation frame is the
 * display's: on a 240 Hz screen the probe counted about 200 `meter://snapshot` and 160
 * `meter://faces` requests a second per window, where `state/meters.ts` was written for 60. Now
 * each read waits for its turn on a 60-a-second clock ([[readClock]]); the frames still come at the
 * display's rate, and what paints on them draws the last value. ⚠ A 60 Hz display still reads on
 * every frame, its jitter and all. Coverage id: `@perf.idle`.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as FaceBridge from '../lib/faceBridge';
import type { FacesSnapshot, FaceWant } from '../lib/faceBridge';
import type { MeterSnapshot } from '../lib/meterBridge';
import { idleSnapshot } from '../test/snapshot';

const read = vi.fn(() => Promise.resolve(sounding()));
vi.mock('../lib/meterBridge', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  readMeters: () => read(),
}));
const { readFaces } = vi.hoisted(() => ({
  readFaces: vi.fn((_wants: readonly FaceWant[]) => Promise.resolve<FacesSnapshot | null>(null)),
}));
vi.mock('../lib/faceBridge', async (actual) => ({
  ...(await actual<typeof FaceBridge>()),
  readFaces,
}));

const { resetMetersForTest, watchMeters } = await import('./meters');
const { resetFaces, showFace } = await import('./faces');
const { resetPanelsForTest } = await import('./panels');

const DEVICE = '00112233-4455-6677-8899-aabbccddeeff';

/** A level on a channel: news, so the poller stays at frame rate. */
function sounding(): MeterSnapshot {
  return idleSnapshot({}, { channels: [{ peak: 0.5, rms: 0.5, frames: 128, clipped: false }] });
}

let cursor = 0;
/** A face block above the floor: news too. */
function loudFace(): FacesSnapshot {
  cursor += 6;
  return {
    faces: [
      {
        device: DEVICE,
        cursor,
        entries: Array.from({ length: 6 }, () => ({
          frames: 128,
          levelIn: 0.5,
          levelOut: 0.5,
          reductionDb: 0,
        })),
        bandsIn: null,
        bandsOut: null,
        scope: [],
        sampleRate: 48_000,
        tempo: 120,
        beatsPerBar: 4,
        beatUnit: 4,
        correlation: null,
        lost: 0,
      },
    ],
    full: false,
  };
}

/** The frame clock, ms. */
let clock = 0;
const asked = new Map<number, FrameRequestCallback>();
let handle = 0;

/** One display frame at `hz`: the clock moves, the frames asked for run, their reads land. */
async function frame(hz: number): Promise<void> {
  clock += 1_000 / hz;
  // ⚠ The page's frame clock waits out a fast display's frames in between on a timer
  // (`lib/frameClock.ts`): the timers move with the display.
  vi.advanceTimersByTime(1_000 / hz);
  const due = [...asked.values()];
  asked.clear();
  for (const run of due) run(clock);
  for (let turn = 0; turn < 5; turn += 1) await Promise.resolve();
}

async function second(hz: number): Promise<void> {
  for (let at = 0; at < hz; at += 1) await frame(hz);
}

beforeEach(() => {
  clock = 1_000;
  cursor = 0;
  asked.clear();
  read.mockClear();
  readFaces.mockReset();
  readFaces.mockImplementation(() => Promise.resolve(loudFace()));
  resetPanelsForTest();
  resetMetersForTest();
  resetFaces();
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  vi.spyOn(performance, 'now').mockImplementation(() => clock);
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
  resetFaces();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe('⛔ the meters', () => {
  it('⛔ on a 240 Hz display: sixty reads a second, not two hundred and forty', async () => {
    const stop = watchMeters();
    await second(240);
    read.mockClear();
    await second(240);
    expect(read.mock.calls.length).toBeGreaterThanOrEqual(58);
    expect(read.mock.calls.length).toBeLessThanOrEqual(61);
    stop();
  });

  it('⚠ on a 60 Hz display: a read every frame, never one in two', async () => {
    const stop = watchMeters();
    await second(60);
    read.mockClear();
    await second(60);
    expect(read.mock.calls.length).toBeGreaterThanOrEqual(59);
    stop();
  });

  it('⚠ on a 144 Hz display: at most sixty', async () => {
    const stop = watchMeters();
    await second(144);
    read.mockClear();
    await second(144);
    expect(read.mock.calls.length).toBeLessThanOrEqual(61);
    expect(read.mock.calls.length).toBeGreaterThanOrEqual(45);
    stop();
  });
});

describe('⛔ the faces', () => {
  it('⛔ on a 240 Hz display: sixty reads a second, not two hundred and forty', async () => {
    const release = showFace(DEVICE, 0);
    await second(240);
    readFaces.mockClear();
    await second(240);
    expect(readFaces.mock.calls.length).toBeGreaterThanOrEqual(58);
    expect(readFaces.mock.calls.length).toBeLessThanOrEqual(61);
    release();
  });

  it('⚠ on a 60 Hz display: a read every frame', async () => {
    const release = showFace(DEVICE, 0);
    await second(60);
    readFaces.mockClear();
    await second(60);
    expect(readFaces.mock.calls.length).toBeGreaterThanOrEqual(59);
    release();
  });
});

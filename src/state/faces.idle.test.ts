/**
 * ⛔⛔ **A SILENT FACE IS READ TEN TIMES A SECOND, AND ITS HISTORY IS NOT COPIED ON EVERY POLL** —
 * TASK-679D (L2; the owner, 2026-11-14: *"fast and nimble, not slow and hogging the ram and cpu
 * usage"*).
 *
 * ▶ Every shown face was read at frame rate for as long as it was on screen, the transport
 * stopped and its device silent — sixty `meter://faces` requests a second — and each poll copied
 * the face's whole history (up to [[HISTORY_KEPT]] blocks) into a new array, whether or not any
 * face drew it. ⛔ Now, once [[QUIET_POLLS]] polls in a row have said nothing new (the transport
 * stopped, every block at the floor, no reduction, the spectrum settled), the poller reads every
 * [[IDLE_FACES_MS]]; a block above the floor, a transport that rolls, a key or press in the window
 * and a face newly shown bring it back to frame rate at once. And a face's history is appended in
 * place and handed out as an array only when a face reads it. Coverage id: `@perf.face-idle`.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as FaceBridge from '../lib/faceBridge';
import type { FaceEntry, FaceReading, FacesSnapshot, FaceWant } from '../lib/faceBridge';
import type { MeterSnapshot } from '../lib/meterBridge';
import { idleSnapshot } from '../test/snapshot';

/** What the next read answers. */
let answer: () => FacesSnapshot | null = () => null;
const { readFaces } = vi.hoisted(() => ({
  readFaces: vi.fn((_wants: readonly FaceWant[]) => Promise.resolve<FacesSnapshot | null>(null)),
}));
vi.mock('../lib/faceBridge', async (actual) => ({
  ...(await actual<typeof FaceBridge>()),
  readFaces,
}));

const faces = await import('./faces');
const { HISTORY_KEPT, IDLE_FACES_MS, QUIET_POLLS, historyCopiesForTest, publishFaces } = faces;
const { resetFaces, showFace, useFaces } = faces;
const { useMeterState } = await import('./meters');
const { resetPanelsForTest } = await import('./panels');

const DEVICE = '00112233-4455-6677-8899-aabbccddeeff';

/** Six blocks at `level` — a frame's worth at 128 frames and 48 kHz. */
function blocks(level: number, reduction = 0): FaceEntry[] {
  return Array.from({ length: 6 }, () => ({
    frames: 128,
    levelIn: level,
    levelOut: level,
    reductionDb: reduction,
  }));
}

let cursor = 0;
function reading(entries: FaceEntry[]): FacesSnapshot {
  cursor += entries.length;
  const face: FaceReading = {
    device: DEVICE,
    cursor,
    entries,
    bandsIn: null,
    bandsOut: null,
    scope: [],
    sampleRate: 48_000,
    tempo: 120,
    beatsPerBar: 4,
    beatUnit: 4,
    correlation: null,
    lost: 0,
  };
  return { faces: [face], full: false };
}

/** The frames asked for and not cancelled, by handle. */
const asked = new Map<number, FrameRequestCallback>();
let handle = 0;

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

async function frames(many: number): Promise<void> {
  for (let at = 0; at < many; at += 1) await frame();
}

function transport(state: 'stopped' | 'playing'): void {
  const snapshot: MeterSnapshot = idleSnapshot(
    {},
    { transport: { position: 0, state, xruns: 0, seconds: 0, countIn: 0 } },
  );
  useMeterState.setState({ snapshot });
}

beforeEach(() => {
  vi.useFakeTimers();
  // ⚠ The poller's clock is the fake one: frames and timers both move it.
  vi.spyOn(performance, 'now').mockImplementation(() => Date.now());
  cursor = 0;
  asked.clear();
  readFaces.mockReset();
  readFaces.mockImplementation(() => Promise.resolve(answer()));
  answer = () => reading(blocks(0));
  resetPanelsForTest();
  transport('stopped');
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
  resetFaces();
  useMeterState.setState({ snapshot: null });
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** Shows the face and lets it go quiet. */
async function quietFace(): Promise<() => void> {
  const release = showFace(DEVICE, 0);
  await frames(QUIET_POLLS + 5);
  return release;
}

describe('⛔ a silent face with the transport stopped', () => {
  it('⛔ is read ten times a second, not sixty, and asks for no frames', async () => {
    const release = await quietFace();
    expect(asked.size, 'no frame asked for once quiet').toBe(0);
    readFaces.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(readFaces.mock.calls.length).toBeGreaterThanOrEqual(9);
    expect(readFaces.mock.calls.length).toBeLessThanOrEqual(11);
    release();
  });

  it('⛔ a block above the floor brings it back to frame rate at once', async () => {
    const release = await quietFace();
    answer = () => reading(blocks(0.5));
    await vi.advanceTimersByTimeAsync(IDLE_FACES_MS);
    expect(asked.size, 'a frame asked for').toBe(1);
    readFaces.mockClear();
    await frames(10);
    expect(readFaces).toHaveBeenCalledTimes(10);
    release();
  });

  it('⛔ a reduction is news too, though both levels sit at the floor', async () => {
    const release = await quietFace();
    answer = () => reading(blocks(0, 3));
    await vi.advanceTimersByTimeAsync(IDLE_FACES_MS);
    expect(asked.size).toBe(1);
    release();
  });

  it('⛔ but a reduction that stays where it is is not: a gate held shut over silence rests', async () => {
    // ▶ Measured on the release build (2026-11-16): Wavelyne Gate's and Smart Gate's faces were
    // read sixty times a second and drawn 240, stopped and silent, for as long as they were open
    // — a shut gate reduces by its whole range, and any reduction at all was called news.
    answer = () => reading(blocks(0, 60));
    const release = await quietFace();
    expect(asked.size, 'no frame asked for once quiet').toBe(0);
    readFaces.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(readFaces.mock.calls.length).toBeLessThanOrEqual(11);
    // ⚠ And the gate opening is news again.
    answer = () => reading(blocks(0, 12));
    await vi.advanceTimersByTimeAsync(IDLE_FACES_MS);
    expect(asked.size).toBe(1);
    release();
  });

  it('⛔ a transport that rolls brings it back at the next read', async () => {
    const release = await quietFace();
    transport('playing');
    await vi.advanceTimersByTimeAsync(IDLE_FACES_MS);
    expect(asked.size).toBe(1);
    release();
  });

  it('⛔ a key or a press in the window brings it back at once', async () => {
    const release = await quietFace();
    window.dispatchEvent(new Event('pointerdown'));
    expect(asked.size).toBe(1);
    release();
  });

  it('⛔ a face newly shown brings it back at once', async () => {
    const release = await quietFace();
    const other = showFace('ffeeddcc-bbaa-9988-7766-554433221100', 0);
    expect(asked.size).toBe(1);
    other();
    release();
  });

  it('⚠ the last face going stops every read, the slow ones too', async () => {
    const release = await quietFace();
    release();
    readFaces.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    // ⚠ The release's own empty watch, and nothing after it.
    expect(readFaces.mock.calls.filter(([wants]) => wants.length > 0)).toHaveLength(0);
  });
});

describe('⛔ a face’s history', () => {
  it('⛔ is not copied on a poll that nobody reads', () => {
    const release = showFace(DEVICE, 0);
    const before = historyCopiesForTest();
    for (let at = 0; at < 600; at += 1) {
      publishFaces(reading(blocks(0.5)), at * 16, false);
    }
    // ⚠ Ten seconds of polls with a full history: the old fold copied it on every one.
    expect(historyCopiesForTest() - before).toBe(0);
    const face = useFaces.getState().faces[DEVICE];
    expect(face?.history).toHaveLength(HISTORY_KEPT);
    // ⚠ Read twice, made once.
    expect(face?.history).toBe(face?.history);
    expect(historyCopiesForTest() - before).toBe(1);
    release();
  });

  it('⛔ each poll’s face keeps the history it was folded with', () => {
    const release = showFace(DEVICE, 0);
    publishFaces(reading(blocks(0.25)), 0, false);
    const first = useFaces.getState().faces[DEVICE];
    publishFaces(reading(blocks(0.5)), 16, false);
    const second = useFaces.getState().faces[DEVICE];
    // ⚠ Read after the next poll landed: still its own six blocks.
    expect(first?.history).toHaveLength(6);
    expect(first?.history.every((entry) => entry.levelIn === 0.25)).toBe(true);
    expect(second?.history).toHaveLength(12);
    expect(second?.latest?.levelIn).toBe(0.5);
    release();
  });
});

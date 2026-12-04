/**
 * ⛔⛔ **THE TAKE'S LIVE SHAPE** — TASK-900 (the owner, 2026-11-16: *"ensure that
 * when you record a vocal take, that it shows the waveform as it is recording it,
 * not waiting until after the vocal take is done recording"*).
 *
 * ⚠ What is held here is the claim he made twice: the take's own peaks are on
 * the page BEFORE the take ends, whether or not the track monitors its input —
 * and the things that keep that cheap over a long take: only what is new is
 * asked for, nothing is asked for with nobody drawing it, and nothing is kept
 * once the take is on the track.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TakeShape } from '../bindings/TakeShape';

/** What the backend holds of the take: every pair so far, and how many are finished. */
const backend = {
  low: [] as number[],
  high: [] as number[],
  closed: 0,
  frames: 0,
  asked: [] as number[],
};

/** `record_shape`, as the recorder answers it. */
function answer(from: number): TakeShape {
  const start = Math.min(from, backend.closed);
  return {
    framesPerPeak: 512,
    sampleRate: 48_000,
    frames: backend.frames,
    startTick: 3_840,
    lengthTicks: Math.max(1, Math.round(backend.frames / 25)),
    closed: backend.closed,
    from: start,
    low: backend.low.slice(start),
    high: backend.high.slice(start),
    rms: [],
  };
}

const callBackend = vi.fn((name: string, args: { from: number }) => {
  if (name !== 'record_shape') return Promise.resolve(undefined);
  backend.asked.push(args.from);
  return Promise.resolve(answer(args.from));
});

vi.mock('../lib/backend', () => ({ callBackend, hasBackend: () => true }));

const {
  TAKE_SHAPE_POLL_MS,
  followTake,
  forgetTake,
  leaveTake,
  liveTake,
  liveTakeSerial,
  resetLiveTakeForTest,
  takeIn,
  watchLiveTake,
} = await import('./takeScope');

/** The recorder wrote `buckets` more whole buckets, and `open` frames of the next. */
function sing(buckets: number, open: number, level = 200): void {
  // ⚠ The bucket that was still filling is finished first, as the fold finishes it.
  backend.low.length = backend.closed;
  backend.high.length = backend.closed;
  for (let at = 0; at < buckets; at += 1) {
    backend.low.push(255 - level);
    backend.high.push(level);
  }
  backend.closed += buckets;
  if (open > 0) {
    backend.low.push(120);
    backend.high.push(136);
  }
  backend.frames = backend.closed * 512 + open;
}

/** Lets the reads that are due happen. */
async function pass(ms: number): Promise<void> {
  await vi.advanceTimersByTimeAsync(ms);
}

beforeEach(() => {
  vi.useFakeTimers();
  resetLiveTakeForTest();
  backend.low = [];
  backend.high = [];
  backend.closed = 0;
  backend.frames = 0;
  backend.asked = [];
  callBackend.mockClear();
});

afterEach(() => {
  resetLiveTakeForTest();
  vi.useRealTimers();
});

describe('⛔ the take, drawn as it is written', () => {
  it('⛔ holds the take’s own peaks before the take has ended', async () => {
    const release = watchLiveTake();
    followTake();
    sing(3, 100);
    await pass(TAKE_SHAPE_POLL_MS);
    const take = liveTake();
    // ⚠ Three whole buckets and the one still filling: a shape, with the take still open.
    expect(take?.high).toEqual([200, 200, 200, 136]);
    expect(take?.low).toEqual([55, 55, 55, 120]);
    expect(take?.frames).toBe(3 * 512 + 100);
    expect(take?.startTick).toBe(3_840);
    expect(take?.lengthTicks).toBeGreaterThan(0);
    release();
  });

  it('⛔ asks only for what is new, and the bucket that was filling is taken again', async () => {
    const release = watchLiveTake();
    followTake();
    sing(2, 300);
    await pass(TAKE_SHAPE_POLL_MS);
    expect(liveTake()?.high).toEqual([200, 200, 136]);
    sing(2, 0, 230);
    await pass(TAKE_SHAPE_POLL_MS);
    // ⚠ The open bucket's pair was provisional: the finished one stands in its place.
    expect(liveTake()?.high).toEqual([200, 200, 230, 230]);
    // ⛔ And the second read asked from the two that were finished, not from the start.
    expect(backend.asked.at(-1)).toBe(2);
    sing(1, 7, 240);
    await pass(TAKE_SHAPE_POLL_MS);
    expect(backend.asked.at(-1)).toBe(4);
    expect(liveTake()?.high).toEqual([200, 200, 230, 230, 240, 136]);
    release();
  });

  it('⚠ moves its serial with every read that brought something, for the canvas’s gate', async () => {
    const release = watchLiveTake();
    followTake();
    const before = liveTakeSerial();
    sing(1, 0);
    await pass(TAKE_SHAPE_POLL_MS);
    expect(liveTakeSerial()).toBeGreaterThan(before);
    release();
  });

  it('⛔ asks for nothing with nobody drawing it, and nothing before a take opens', async () => {
    followTake();
    sing(4, 0);
    await pass(TAKE_SHAPE_POLL_MS * 5);
    expect(callBackend).not.toHaveBeenCalled();
    forgetTake();
    const release = watchLiveTake();
    await pass(TAKE_SHAPE_POLL_MS * 5);
    // ⚠ Watched, and no take open: still nothing.
    expect(callBackend).not.toHaveBeenCalled();
    release();
  });

  it('⛔ keeps what it read when the take closes, takes the tail, and then asks no more', async () => {
    const release = watchLiveTake();
    followTake();
    sing(2, 0);
    await pass(TAKE_SHAPE_POLL_MS);
    // ⚠ Stop: the writer drains its tail after the press.
    leaveTake();
    sing(1, 40);
    await pass(400);
    expect(liveTake()?.high).toEqual([200, 200, 200, 136]);
    const asked = callBackend.mock.calls.length;
    await pass(TAKE_SHAPE_POLL_MS * 20);
    expect(callBackend.mock.calls.length).toBe(asked);
    release();
  });

  it('⛔ keeps nothing once the take is on the track', async () => {
    const release = watchLiveTake();
    followTake();
    sing(3, 0);
    await pass(TAKE_SHAPE_POLL_MS);
    expect(liveTake()).not.toBeNull();
    forgetTake();
    expect(liveTake()).toBeNull();
    release();
  });

  it('⛔ starts clean for a second take: none of the first is in it', async () => {
    const release = watchLiveTake();
    followTake();
    sing(3, 0, 250);
    await pass(TAKE_SHAPE_POLL_MS);
    // ⚠ The recorder empties its fold when the next take opens.
    backend.low = [];
    backend.high = [];
    backend.closed = 0;
    backend.frames = 0;
    followTake();
    expect(liveTake()).toBeNull();
    sing(1, 0, 140);
    await pass(TAKE_SHAPE_POLL_MS);
    expect(liveTake()?.high).toEqual([140]);
    expect(backend.asked.at(-1)).toBe(0);
    release();
  });

  it('⚠ drops an answer that belongs to a take since forgotten', async () => {
    const release = watchLiveTake();
    followTake();
    sing(2, 0);
    // The read is out; the take is forgotten before it comes back.
    const late = vi.advanceTimersByTimeAsync(0);
    forgetTake();
    await late;
    await pass(1);
    expect(liveTake()).toBeNull();
    release();
  });

  it('⚠ leaves out an answer that starts past what is held', () => {
    takeIn({ ...answer(0), from: 5, low: [1], high: [2], closed: 6 });
    expect(liveTake()).toBeNull();
  });
});

/**
 * ⛔⛔ **A LESSON'S ASK FOR THE LYRIC LANE, IN EVERY WINDOW** — TASK-402, 425.2 (F2R6).
 *
 * ▶ A making step that writes words asks for the lane, and the ask was a store of the window the
 * Lessons panel is in — so with the arrangement popped out into a window of its own, the ask
 * never reached the lane. ⚠ It crosses the way the producer's attention crosses
 * (`state/across.ts`): the ask is kept in Rust beside the attention (`lyric_lane_ask`), the
 * attention counter on the meter snapshot moves, and a window that sees it move reads the
 * attention back and takes an ask it has not taken.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useLyricCraft } from '../lyrics/craft';
import { idleSnapshot } from '../test/snapshot';

import {
  askForLyricLane,
  followLyricLaneAsks,
  resetLyricLaneAskForTest,
  useLyricLaneAsk,
} from './lyricLane';
import { publishSnapshot, resetMetersForTest } from './meters';

/** What Rust holds: the asks counted, and whether the last one wanted the flow grid. */
const held = { asked: 0, flow: false };

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>(undefined),
  ),
}));
vi.mock('../lib/backend', () => ({ callBackend, hasBackend: () => false }));

/** Rust's side, as the Rust half of F2R6 answers it. */
function answering(command: string, args?: Record<string, unknown>): Promise<unknown> {
  if (command === 'lyric_lane_ask') {
    held.asked += 1;
    held.flow = args?.flow === true;
    return Promise.resolve(held.asked);
  }
  if (command === 'attention') {
    return Promise.resolve({ selected: null, clip: null, lyricLane: { ...held } });
  }
  return Promise.resolve(undefined);
}

/** Another window asked: Rust counts it and moves the attention counter. */
let counter = 0;
function anotherWindowAsks(flow: boolean): void {
  held.asked += 1;
  held.flow = flow;
  counter += 1;
}

/** The snapshot every window reads, carrying the attention counter as it stands. */
async function frame(): Promise<void> {
  publishSnapshot(idleSnapshot({ attention: counter }));
  await vi.waitFor(() => {
    expect(callBackend.mock.calls.filter(([c]) => c === 'attention').length).toBeGreaterThan(0);
  });
  await Promise.resolve();
  await Promise.resolve();
}

beforeEach(() => {
  vi.stubGlobal(
    'requestAnimationFrame',
    vi.fn(() => 1),
  );
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  held.asked = 0;
  held.flow = false;
  counter = 0;
  callBackend.mockReset();
  callBackend.mockImplementation(answering);
  useLyricCraft.setState({ flow: false });
});

afterEach(() => {
  resetLyricLaneAskForTest();
  resetMetersForTest();
  vi.unstubAllGlobals();
});

describe('⛔⛔ the ask crosses windows (425.2, F2R6)', () => {
  it('⛔ shows the lane here, and tells every other window', () => {
    askForLyricLane(true);
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    expect(useLyricCraft.getState().flow).toBe(true);
    expect(callBackend).toHaveBeenCalledWith('lyric_lane_ask', { flow: true });
  });

  it('⛔⛔ another window’s ask shows the lane in this one — the flow grid with it', async () => {
    const stop = followLyricLaneAsks();
    await frame();
    expect(useLyricLaneAsk.getState().asked, 'nothing asked yet').toBe(0);

    anotherWindowAsks(true);
    callBackend.mockClear();
    await frame();
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    expect(useLyricCraft.getState().flow).toBe(true);

    // ⚠ The counter moving for anything else (a track selected) asks nothing new.
    counter += 1;
    callBackend.mockClear();
    await frame();
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    stop();
  });

  it('⚠ an ask made before this window was following is not a new one', async () => {
    anotherWindowAsks(false);
    anotherWindowAsks(false);
    const stop = followLyricLaneAsks();
    await frame();
    expect(useLyricLaneAsk.getState().asked).toBe(0);
    stop();
  });

  it('⚠ this window’s own ask, coming back from Rust, is not taken twice', async () => {
    const stop = followLyricLaneAsks();
    await frame();
    askForLyricLane();
    await Promise.resolve();
    await Promise.resolve();
    counter += 1;
    callBackend.mockClear();
    await frame();
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    stop();
  });

  it('⚠ with nothing behind the page (a browser), the ask still shows the lane here', async () => {
    callBackend.mockImplementation(() => Promise.resolve(undefined));
    const stop = followLyricLaneAsks();
    askForLyricLane();
    await frame();
    expect(useLyricLaneAsk.getState().asked).toBe(1);
    stop();
  });

  it('⚠ stops reading once the window stops following', async () => {
    const stop = followLyricLaneAsks();
    await frame();
    stop();
    anotherWindowAsks(false);
    callBackend.mockClear();
    publishSnapshot(idleSnapshot({ attention: counter }));
    await Promise.resolve();
    expect(callBackend).not.toHaveBeenCalledWith('attention');
    expect(useLyricLaneAsk.getState().asked).toBe(0);
  });
});

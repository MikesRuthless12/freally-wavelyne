/**
 * ⛔⛔ **A FRAME AT MOST SIXTY TIMES A SECOND, WHATEVER THE DISPLAY** — TASK-679D (the owner,
 * 2026-11-16, of his 240 Hz screen: *"60 fps everywhere"*). `lib/frameClock.ts`: what every
 * loop that draws asks for its next frame.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  FRAMES_PER_SECOND,
  cancelFrame,
  frameCap,
  requestFrame,
  resetFrameClockForTest,
  setFrameCap,
} from './frameClock';

/** A display that shows a frame every `interval` ms, on the fake clock. */
function display(interval: number): void {
  let handle = 0;
  const waiting = new Map<number, FrameRequestCallback>();
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
    handle += 1;
    waiting.set(handle, run);
    return handle;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    waiting.delete(id);
  });
  // ⚠ The display's own beat: every `interval`, whoever asked for a frame gets it.
  setInterval(() => {
    const due = [...waiting.values()];
    waiting.clear();
    for (const run of due) run(performance.now());
  }, interval);
}

/** A loop that asks for a frame every frame; answers when each one ran. */
function loop(): number[] {
  const ran: number[] = [];
  const tick = (): void => {
    ran.push(performance.now());
    requestFrame(tick);
  };
  requestFrame(tick);
  return ran;
}

/** The frames that ran in the second after the clock had time to learn the display. */
async function aSecondOf(ran: number[]): Promise<number[]> {
  await vi.advanceTimersByTimeAsync(1_000);
  const from = performance.now();
  await vi.advanceTimersByTimeAsync(1_000);
  return ran.filter((at) => at >= from);
}

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'Date', 'performance'],
  });
  resetFrameClockForTest();
});

afterEach(() => {
  resetFrameClockForTest();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('⛔ the frame clock', () => {
  // ⚠ The fake clock counts whole milliseconds, so the displays here are 250 Hz (a frame every
  // 4 ms), 62.5 Hz (16 ms) and 143 Hz (7 ms): the same three cases as 240, 60 and 144.
  it('⛔ gives about sixty frames a second on a 250 Hz display, evenly, and asks the display for no more', async () => {
    display(4);
    const ran = loop();
    const second = await aSecondOf(ran);
    // Every fourth frame of 250: 62.5 a second.
    expect(second.length).toBeGreaterThanOrEqual(60);
    expect(second.length).toBeLessThanOrEqual(64);
    // ⚠ Evenly: every gap is four of the display's frames, never three and never five.
    const gaps = second.slice(1).map((at, index) => at - (second[index] ?? at));
    expect(Math.min(...gaps)).toBe(16);
    expect(Math.max(...gaps)).toBe(16);
  });

  it('⛔ and wakes the page for those frames only, not for the three in four it skips', async () => {
    display(4);
    const asked = vi.fn();
    const real = globalThis.requestAnimationFrame;
    vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
      asked();
      return real(run);
    });
    loop();
    await vi.advanceTimersByTimeAsync(1_000);
    asked.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    // ⚠ Sixty-odd frames asked of the display in a second (and none for a measure, which is
    // every ten seconds), where a loop on every frame asks 250.
    expect(asked.mock.calls.length).toBeLessThanOrEqual(66);
  });

  it('⛔ gives every frame of a 62.5 Hz display, never one in two', async () => {
    display(16);
    const ran = loop();
    const second = await aSecondOf(ran);
    expect(second.length).toBeGreaterThanOrEqual(61);
    expect(second.length).toBeLessThanOrEqual(64);
  });

  it('⛔ and every second frame of a 143 Hz display: the even division nearest sixty', async () => {
    display(7);
    const ran = loop();
    const second = await aSecondOf(ran);
    expect(second.length).toBeGreaterThanOrEqual(69);
    expect(second.length).toBeLessThanOrEqual(73);
  });

  it('follows the display when the cap is taken off', async () => {
    display(4);
    setFrameCap(null);
    expect(frameCap()).toBeNull();
    const ran = loop();
    const second = await aSecondOf(ran);
    expect(second.length).toBeGreaterThanOrEqual(230);
  });

  it('runs every loop that asked on the same frame', async () => {
    display(4);
    const first = loop();
    const second = loop();
    await vi.advanceTimersByTimeAsync(500);
    expect(first.length).toBeGreaterThan(10);
    expect(second).toEqual(first);
  });

  it('a frame asked for and taken back never runs, and asks the display for nothing', async () => {
    display(16);
    const ran = vi.fn();
    const handle = requestFrame(ran);
    cancelFrame(handle);
    await vi.advanceTimersByTimeAsync(200);
    expect(ran).not.toHaveBeenCalled();
  });

  it('a frame asked for inside a frame runs on the next one, not the same', async () => {
    display(16);
    const order: string[] = [];
    requestFrame(() => {
      order.push('first');
      requestFrame(() => order.push('second'));
    });
    await vi.advanceTimersByTimeAsync(20);
    expect(order).toEqual(['first']);
    await vi.advanceTimersByTimeAsync(20);
    expect(order).toEqual(['first', 'second']);
  });

  it('hands each frame the time, and holds sixty as its cap by default', async () => {
    display(16);
    expect(FRAMES_PER_SECOND).toBe(60);
    expect(frameCap()).toBe(60);
    let at = -1;
    requestFrame((time) => {
      at = time;
    });
    await vi.advanceTimersByTimeAsync(40);
    expect(at).toBeGreaterThan(0);
  });

  it('⚠ a frame that throws does not stop the others', async () => {
    display(16);
    const ran = vi.fn();
    const said = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    requestFrame(() => {
      throw new Error('a face that broke');
    });
    requestFrame(ran);
    await vi.advanceTimersByTimeAsync(40);
    expect(ran).toHaveBeenCalledTimes(1);
    expect(said).toHaveBeenCalled();
    said.mockRestore();
  });
});

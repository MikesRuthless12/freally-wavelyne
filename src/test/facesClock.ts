/**
 * ⛔ **The faces' loop on a clock a test moves** — `state/faces.ts` reads on
 * animation frames and on timers, paced by `performance.now()` (`lib/readClock.ts`).
 * A test that wants to say "a second passes" needs all three on one clock.
 *
 * Call [[startFacesClock]] in `beforeEach` and [[stopFacesClock]] in `afterEach`;
 * [[pass]] lets time go by, the answers landing as it goes.
 */
import { act } from '@testing-library/react';
import { vi } from 'vitest';

/** Fake timers, the frame loop on them (a frame every 16 ms), and one clock for all. */
export function startFacesClock(): void {
  vi.useFakeTimers({
    toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'Date'],
  });
  // ⚠ The faces' clock (`lib/readClock.ts`) is the fake one too.
  vi.spyOn(performance, 'now').mockImplementation(() => Date.now());
  let handle = 0;
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
    handle += 1;
    setTimeout(() => {
      run(0);
    }, 16);
    return handle;
  });
  vi.stubGlobal('cancelAnimationFrame', () => undefined);
}

/** Back to the real clock. ⚠ Reset the faces (`resetFaces`) before this, so no tick is left. */
export function stopFacesClock(): void {
  vi.unstubAllGlobals();
  vi.useRealTimers();
}

/** Lets `ms` pass on the clock, the answers landing as they go. */
export async function pass(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

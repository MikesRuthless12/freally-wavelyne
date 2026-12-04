/**
 * ⛔⛔ **A READ AT MOST SIXTY TIMES A SECOND, WHATEVER THE DISPLAY** — TASK-679D (the release-window
 * probe, 2026-11-14).
 *
 * ▶ The meters and the faces read once per animation frame while anything moves, and an animation
 * frame is the display's: on a 240 Hz screen the probe counted about 200 `meter://snapshot` and
 * 160 `meter://faces` requests a second per window, each one a request through WebView2 into the
 * application and back, where the pollers were written for 60. ⚠ A frame still comes at the
 * display's rate, and whatever paints on it draws the last value; only the read waits its turn.
 *
 * ⚠ **On its own beat**: each read moves the next turn on by exactly one period, so a 60 Hz display
 * whose frames jitter a little early is never read one frame in two ([[EARLY_MS]]), and the
 * allowance never adds up to more than sixty a second. A reader that fell a whole period behind (a
 * slow frame, the window hidden) starts its beat again from now.
 */

/** ⛔ The most reads a poller makes in a second. */
export const READS_PER_SECOND = 60;

/** ⚠ How early a frame may come and still be its turn (ms): a display's own jitter. */
export const EARLY_MS = 3;

/** ⛔ One poller's turn to read. */
export interface ReadClock {
  /** ⛔ Whether this is a turn to read; answering yes takes it. */
  due(now?: number): boolean;
  /** ⚠ Forgets the beat, so the next ask is a turn. */
  reset(): void;
}

/** ⛔ A clock that gives at most `perSecond` turns a second. */
export function readClock(perSecond: number = READS_PER_SECOND): ReadClock {
  const period = 1_000 / perSecond;
  let next = Number.NEGATIVE_INFINITY;
  return {
    due(now = performance.now()) {
      if (now < next - EARLY_MS) return false;
      next = now - next > period ? now + period : next + period;
      return true;
    },
    reset() {
      next = Number.NEGATIVE_INFINITY;
    },
  };
}

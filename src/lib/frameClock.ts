/**
 * ⛔⛔ **A FRAME ABOUT SIXTY TIMES A SECOND, WHATEVER THE DISPLAY** — TASK-679D (the owner,
 * 2026-11-16, asked with the release build's first baseline in hand: *"60 fps everywhere"*).
 *
 * ▶ **Measured on his 240 Hz screen, a song playing:** 672 animation-frame callbacks and 229
 * style passes a second, the page's main thread 15 % busy, the renderer and the GPU process half
 * a core between them — to move needles and a playhead nobody can tell from sixty. An animation
 * frame is the display's, and every loop here asked for every one.
 *
 * This is what a loop asks instead: [[requestFrame]] in place of `requestAnimationFrame`,
 * [[cancelFrame]] in place of `cancelAnimationFrame`. One clock for the page:
 *
 * - on a display no faster than the cap (60, 75 Hz) it is the display's own frame, every one;
 * - on a faster one it is every second, third or fourth of them — the even division nearest the
 *   cap (120 → 60, 144 → 72, 165 → 55, 240 → 60, 360 → 60) — and **the frames in between are not
 *   asked for at all**: a timer waits them out, so the page does no work on them, where a loop
 *   that asked for every frame and skipped three in four would still wake for each;
 * - every loop that asked runs on the same frame, so the page draws once for all of them.
 *
 * ⚠ **The cap is a setting** (Settings ▸ Appearance ▸ Motion, `state/preferences.ts` ›
 * `frameRate`): *60 fps* by default, or the display's own rate for anyone who wants it
 * ([[setFrameCap]] with `null`).
 *
 * ⚠ **The display's rate is learned from the frames themselves** (no API says it): the first
 * few frames a loop asks for are the display's own, one after another, and the time between
 * them is its beat; every ten seconds a few more are, so a window dragged to another screen is
 * found out. ⚠ No frame is ever asked for only to measure. Until the first beat is learned the
 * display is taken for 60 Hz, which gives every frame — never too few.
 */

/** ⛔ The cap: how many frames a second a loop is given, at most (to the nearest even division). */
export const FRAMES_PER_SECOND = 60;

/** ⚠ How many of the display's frames in a row teach its beat. */
const LEARNING_FRAMES = 8;
/** ⚠ How long a beat is trusted (ms). */
const LEARN_EVERY_MS = 10_000;
/** ⚠ A display's frame is between these (ms): 500 Hz and 10 Hz. Anything else is not its beat. */
const SHORTEST_FRAME_MS = 2;
const LONGEST_FRAME_MS = 100;
/** ⚠ A display within this of the cap's period is given every frame (75 Hz for a cap of 60). */
const EVERY_FRAME_SHARE = 0.75;

let cap: number | null = FRAMES_PER_SECOND;
let pending = new Map<number, FrameRequestCallback>();
let handles = 0;
/** The display frame asked for, when one is. */
let asked: number | undefined;
/** The timer waiting out the display's frames in between, when one is. */
let waiting: ReturnType<typeof setTimeout> | undefined;
/** When the last frame ran (`performance.now()`). */
let lastRun = Number.NEGATIVE_INFINITY;
/** The display's own frame, in ms — learned; 60 Hz until then. */
let displayFrame = 1_000 / 60;
/** How many more of the display's own frames are wanted, one after another, to learn its beat. */
let learning = LEARNING_FRAMES;
let learnedAt = Number.NEGATIVE_INFINITY;
/** The times between the frames being learned from. */
let beats: number[] = [];
/** ⚠ Whether the frame on its way was asked for straight after the one before it. */
let consecutive = false;

/** ⛔ The cap now: frames a second, or `null` for the display's own rate. */
export function frameCap(): number | null {
  return cap;
}

/** ⛔ Sets the cap: frames a second, or `null` to follow the display. */
export function setFrameCap(perSecond: number | null): void {
  cap = perSecond !== null && perSecond > 0 ? perSecond : null;
}

/** ⚠ One more of the display's own frames, timed against the one before it. */
function learn(now: number): void {
  const beat = now - lastRun;
  // ⚠ Only two frames one straight after the other say what the display's beat is.
  if (!consecutive || beat < SHORTEST_FRAME_MS || beat > LONGEST_FRAME_MS) return;
  beats.push(beat);
  learning -= 1;
  if (learning > 0) return;
  beats.sort((a, b) => a - b);
  displayFrame = beats[beats.length >> 1] ?? displayFrame;
  beats = [];
  learnedAt = now;
}

/** The frame: every loop that asked runs, each once. */
function run(time: number): void {
  asked = undefined;
  const now = performance.now();
  if (learning > 0) learn(now);
  lastRun = now;
  const batch = pending;
  pending = new Map();
  for (const callback of batch.values()) {
    try {
      callback(time);
    } catch (error) {
      // ⚠ One loop that broke does not take the others' frame with it.
      console.error(error);
    }
  }
}

/** ⚠ Asks for the next frame, if any loop wants one and none is on its way. */
function schedule(): void {
  if (asked !== undefined || waiting !== undefined) return;
  const now = performance.now();
  if (learning === 0 && now - learnedAt > LEARN_EVERY_MS) learning = LEARNING_FRAMES;
  const period = cap === null ? 0 : 1_000 / cap;
  // ⛔ Every frame of the display: with no cap, on a display no faster than the cap, and for
  // the few frames its beat is learned from.
  if (cap === null || learning > 0 || displayFrame >= period * EVERY_FRAME_SHARE) {
    // ⚠ Straight after the last frame only if it was asked for within that frame's own beat.
    consecutive = now - lastRun <= LONGEST_FRAME_MS;
    asked = requestAnimationFrame(run);
    return;
  }
  // ⛔ A faster one: the frame `every` display frames after the last, and a timer through the
  // ones before it — fired half a display frame early, so the frame asked for is that one.
  consecutive = false;
  const every = Math.max(1, Math.round(period / displayFrame));
  const wait = lastRun + every * displayFrame - displayFrame / 2 - now;
  if (wait <= 1) {
    asked = requestAnimationFrame(run);
    return;
  }
  waiting = setTimeout(() => {
    waiting = undefined;
    if (pending.size > 0) asked = requestAnimationFrame(run);
  }, wait);
}

/**
 * ⛔ **Asks for the next frame**, as `requestAnimationFrame` does — at the cap's pace. Answers a
 * handle for [[cancelFrame]]. The callback gets the frame's time, and one asked for inside a
 * frame runs on the next.
 */
export function requestFrame(callback: FrameRequestCallback): number {
  handles += 1;
  pending.set(handles, callback);
  schedule();
  return handles;
}

/** ⛔ Takes a frame back. ⚠ With nobody left waiting, the display is asked for nothing. */
export function cancelFrame(handle: number): void {
  if (!pending.delete(handle) || pending.size > 0) return;
  if (asked !== undefined && typeof cancelAnimationFrame === 'function') {
    cancelAnimationFrame(asked);
  }
  if (waiting !== undefined) clearTimeout(waiting);
  asked = undefined;
  waiting = undefined;
}

/** ⚠ For tests: the clock as it starts — nothing asked, nothing learned, the cap at sixty. */
export function resetFrameClockForTest(): void {
  if (asked !== undefined && typeof cancelAnimationFrame === 'function') {
    cancelAnimationFrame(asked);
  }
  if (waiting !== undefined) clearTimeout(waiting);
  asked = undefined;
  waiting = undefined;
  pending = new Map();
  cap = FRAMES_PER_SECOND;
  lastRun = Number.NEGATIVE_INFINITY;
  displayFrame = 1_000 / 60;
  learning = LEARNING_FRAMES;
  learnedAt = Number.NEGATIVE_INFINITY;
  beats = [];
  consecutive = false;
}

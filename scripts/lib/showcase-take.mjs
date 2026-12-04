/**
 * ⛔ **A filmed take's clock, written once** (TASK-679B): the frames a
 * constant-rate video shows, the marks a promo's beat is laid on, and the part
 * of a finished clip its GIF is cut from.
 *
 * ▶ The camera (`showcase/director.ts`) films the real release window with
 * CDP's screencast, which sends a frame only when something on screen changed.
 * Each frame carries the time it was painted; the video holds each one until
 * the next one's time, so a still screen stays in the video for exactly as long
 * as it was on screen (Freally MIDI Master's camera, 2026-10-12).
 *
 * ▶ A promo take's `.json` (beside its `.webm`) holds its length and its marks
 * in seconds from the first frame: `drop`, where the beat drops, and `end`, the
 * end card. `scripts/promo.mjs` reads it with {@link readPromoTake} and lays the
 * beat on it (`scripts/lib/promo-score.mjs`).
 *
 * ⚠ Pure, so `scripts/showcase-take.test.mjs` holds it; types for the
 * TypeScript side in `showcase-take.d.mts`.
 */

/** A promo story's length, in seconds (TASK-679B: *"45–60 s each"*). */
export const PROMO_SECONDS = Object.freeze({ min: 45, max: 60 });

/**
 * ⛔ **The frame each tick of a constant-rate video shows**: for every tick from
 * the first frame's time up to `end`, the index of the newest frame painted by
 * then. A tick is `first + n / fps`, never a running sum, so a long take does
 * not drift.
 *
 * @param {readonly number[]} times each frame's time, in seconds, non-decreasing
 * @param {number} end where the video stops, in the same clock
 * @param {number} fps
 * @returns {number[]}
 */
export function frameIndices(times, end, fps) {
  if (times.length === 0) return [];
  const first = times[0];
  const ticks = Math.max(0, Math.ceil((end - first) * fps - 1e-9));
  const out = new Array(ticks);
  let index = 0;
  for (let n = 0; n < ticks; n++) {
    const t = first + n / fps;
    while (index + 1 < times.length && times[index + 1] <= t) index += 1;
    out[n] = index;
  }
  return out;
}

/**
 * The frames to look at a take by without playing it: one every `every`
 * seconds (`SHOWCASE_PEEK=1`), each `{ second, index }`.
 *
 * @param {readonly number[]} times
 * @param {number} end
 * @param {number} [every]
 */
export function peekFrames(times, end, every = 2) {
  if (times.length === 0) return [];
  const first = times[0];
  const out = [];
  let index = 0;
  for (let n = 0; n * every < end - first; n++) {
    const second = n * every;
    while (index + 1 < times.length && times[index + 1] - first <= second) index += 1;
    out.push({ second, index });
  }
  return out;
}

/**
 * A mark: `now` in seconds from the take's first frame.
 *
 * @param {number | undefined} first the first frame's time, or `undefined` before one came
 * @param {number} now
 * @param {string} name for the error
 */
export function markAt(first, now, name) {
  if (first === undefined) throw new Error(`mark ${name}: the camera has no frame yet`);
  return now - first;
}

/**
 * ⛔ **A take's clock, which can stop and go on**: frames are timed from the
 * first one kept, and while the camera is paused (an off-camera step in the
 * middle of a story — Freally MIDI Master's first run in its own window) the
 * frames that arrive are dropped and the time is cut out, so the take goes on
 * from where it stopped. Marks are read on the same clock.
 *
 * ▶ A frame's time is the compositor's (`metadata.timestamp`, seconds since the
 * epoch); `wall` is `Date.now() / 1000`. The two are the same clock, as MIDI
 * Master's camera relied on.
 */
export class TakeClock {
  /** @type {number | undefined} the first frame's time, on the take's clock */
  first = undefined;
  /** @type {number | null} when the pause began, or `null` while rolling */
  pausedAt = null;
  /** How much time has been cut out so far. */
  skipped = 0;

  /**
   * A frame painted at `at`: its time on the take's clock, or `null` when it
   * arrived while paused and is dropped.
   *
   * @param {number} at
   */
  frame(at) {
    if (this.pausedAt !== null) return null;
    const t = at - this.skipped;
    if (this.first === undefined) this.first = t;
    return t;
  }

  /** @param {number} wall */
  pause(wall) {
    if (this.pausedAt === null) this.pausedAt = wall;
  }

  /** @param {number} wall */
  resume(wall) {
    if (this.pausedAt === null) return;
    this.skipped += wall - this.pausedAt;
    this.pausedAt = null;
  }

  /** Now on the take's clock; a paused take reads where it stopped. @param {number} wall */
  now(wall) {
    return (this.pausedAt ?? wall) - this.skipped;
  }

  /** A mark, in seconds from the first frame kept. @param {number} wall @param {string} name */
  mark(wall, name) {
    return markAt(this.first, this.now(wall), name);
  }
}

/**
 * A JPEG's width and height, from its first start-of-frame marker, or `null`
 * where it has none. The camera sizes a take by its first frame, and fits a
 * frame of another size (another window) inside it.
 *
 * @param {Uint8Array} bytes
 * @returns {{ width: number, height: number } | null}
 */
export function jpegSize(bytes) {
  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
  let at = 2;
  while (at + 3 < bytes.length) {
    if (bytes[at] !== 0xff) return null;
    const marker = bytes[at + 1];
    // fill bytes, and the markers that carry no length
    if (marker === 0xff) {
      at += 1;
      continue;
    }
    if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) {
      at += 2;
      continue;
    }
    const length = (bytes[at + 2] << 8) | bytes[at + 3];
    const isFrame = marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker);
    if (isFrame) {
      if (at + 8 >= bytes.length) return null;
      return {
        height: (bytes[at + 5] << 8) | bytes[at + 6],
        width: (bytes[at + 7] << 8) | bytes[at + 8],
      };
    }
    if (marker === 0xda) return null; // the scan began with no frame header
    at += 2 + length;
  }
  return null;
}

/** A finite number, or `undefined`. */
const finite = (value) => (typeof value === 'number' && Number.isFinite(value) ? value : undefined);

/**
 * ⛔ **A promo take's length and marks, or a sentence saying what is wrong.**
 * `drop` must fall inside the take; `end`, where there is one, after the drop
 * and inside the take.
 *
 * @param {unknown} json the parsed `<take>.json`
 * @param {string} name the take, for the sentence
 * @returns {{ seconds: number, drop: number, end: number | null }}
 */
export function readPromoTake(json, name) {
  const take = /** @type {{ seconds?: unknown, marks?: Record<string, unknown> }} */ (json ?? {});
  const seconds = finite(take.seconds);
  if (seconds === undefined || seconds <= 0) {
    throw new Error(`${name}: the take has no length (its .json says ${String(take.seconds)})`);
  }
  const drop = finite(take.marks?.drop);
  if (drop === undefined || drop <= 0 || drop >= seconds) {
    throw new Error(
      `${name}: the drop must fall inside the ${seconds.toFixed(2)} s take ` +
        `(camera.mark('drop'); the .json says ${String(take.marks?.drop)})`,
    );
  }
  const said = take.marks?.end;
  if (said === undefined) return { seconds, drop, end: null };
  const end = finite(said);
  if (end === undefined || end <= drop || end > seconds) {
    throw new Error(
      `${name}: the end card must come after the drop (${drop.toFixed(2)} s) and inside the ` +
        `take (camera.mark('end'); the .json says ${String(said)})`,
    );
  }
  return { seconds, drop, end };
}

/**
 * Whether a promo's length is the story's (45–60 s): `null`, or why not.
 *
 * @param {string} name
 * @param {number} seconds
 */
export function promoLengthProblem(name, seconds) {
  if (seconds >= PROMO_SECONDS.min && seconds <= PROMO_SECONDS.max) return null;
  return (
    `${name} is ${seconds.toFixed(1)} s; a promo story is ` +
    `${PROMO_SECONDS.min}–${PROMO_SECONDS.max} s (TASK-679B)`
  );
}

/**
 * ⛔ **The part of a finished clip its GIF is cut from**: `length` seconds,
 * from `before` seconds ahead of the drop (MIDI Master's GIFs, 2026-11-14: 12 s
 * around the drop), held inside the clip.
 *
 * @param {{ seconds: number, drop: number }} take
 * @param {{ before?: number, length?: number }} [options]
 */
export function gifWindow({ seconds, drop }, { before = 2, length = 12 } = {}) {
  const start = Math.max(0, Math.min(drop - before, seconds - length));
  return { start, seconds: Math.min(length, seconds - Math.max(0, start)) };
}

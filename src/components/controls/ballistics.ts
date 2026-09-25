/**
 * Meter ballistics — the maths, with no React in it.
 *
 * ⚠ **Named `ballistics`, not `meter`.** `Meter.tsx` sits beside it, and on
 * Windows and macOS those two filenames are the same string: `import './meter'`
 * resolved to the component on this machine and would have resolved to this
 * file on Linux. An import that means a different module per platform is the
 * worst kind of cross-platform bug, and the only real fix is not to have two
 * files whose names differ only in case.
 *
 * `product-vision.md` § Motion & interaction principles: **instant attack,
 * 300 ms decay, 1.5 s peak hold**, on every meter in the product.
 *
 * ⛔ **Pure, and stepped by an explicit `now`.** A meter is the readout most
 * likely to be quietly wrong, and *"a readout that can lie will"* is Build
 * Philosophy §5. Ballistics buried in a `requestAnimationFrame` callback can
 * only be checked by looking at it; this can be driven a frame at a time by a
 * test with a clock it controls.
 *
 * ⚠ **Attack is instant and that is not an optimisation.** A meter that eases
 * upward under-reads a transient — exactly the moment a producer is looking at
 * it — and the number they are trying to see is the peak.
 */

/** Below this, a signal is silence as far as the meter is concerned. */
export const FLOOR_DB = -60;

/** Over this, the clip indicator latches. */
export const CLIP_DB = 0;

/**
 * How fast the needle falls, in dB per second.
 *
 * ⚠ "300 ms decay" is the industry's shorthand for **20 dB in 300 ms**, not for
 * "reaches silence in 300 ms" — a meter that fell 60 dB in 300 ms would flicker
 * so hard it could not be read.
 */
export const DECAY_DB_PER_SECOND = 20 / 0.3;

/** How long the peak marker stays put before it starts to fall. */
export const PEAK_HOLD_MS = 1500;

/** What a meter is showing. */
export interface MeterState {
  /** The falling level, in dBFS. */
  readonly level: number;
  /** The peak marker, in dBFS. */
  readonly peak: number;
  /** When the peak marker is free to start falling, in the caller's clock. */
  readonly peakHeldUntil: number;
  /** ⛔ Latched. It stays true until somebody clears it, which is the point. */
  readonly clipped: boolean;
}

/** A meter showing nothing. */
export const SILENT: MeterState = {
  level: FLOOR_DB,
  peak: FLOOR_DB,
  peakHeldUntil: 0,
  clipped: false,
};

/**
 * Advances the ballistics by one frame.
 *
 * @param state the previous frame
 * @param input the true level this frame, in dBFS
 * @param now a monotonic time in milliseconds
 * @param elapsed milliseconds since the previous frame
 */
export function advance(
  state: MeterState,
  input: number,
  now: number,
  elapsed: number,
): MeterState {
  const level = Math.max(FLOOR_DB, Math.min(input, CLIP_DB + 6));
  const decayed = state.level - (DECAY_DB_PER_SECOND * elapsed) / 1000;

  // ⛔ Instant on the way up, decayed on the way down.
  const nextLevel = Math.max(FLOOR_DB, Math.max(level, decayed));

  let peak = state.peak;
  let peakHeldUntil = state.peakHeldUntil;
  // ⚠ `>=` and not `>`, so a sustained tone at the marker keeps it held rather
  // than letting it creep down under a steady signal — but **not at the floor**,
  // where there is no peak to mark. Without that second clause a silent meter
  // re-arms its own hold every frame, so no two frames are ever equal and the
  // identity bail-out below can never fire.
  if (level >= state.peak && level > FLOOR_DB) {
    peak = level;
    peakHeldUntil = now + PEAK_HOLD_MS;
  } else if (now >= state.peakHeldUntil) {
    // ⚠ The marker falls at the same rate as the level once its hold expires,
    // so it never ends up *below* the level it is marking.
    peak = Math.max(nextLevel, state.peak - (DECAY_DB_PER_SECOND * elapsed) / 1000);
  }

  return same(state, {
    level: nextLevel,
    peak: Math.max(peak, FLOOR_DB),
    peakHeldUntil,
    // ⛔ Latching: once true it stays true. A clip that clears itself is a clip
    // nobody sees, and a producer who looked away has no way to know it
    // happened.
    clipped: state.clipped || input >= CLIP_DB,
  });
}

/**
 * The same ballistics with the smoothing taken out — one step, no decay.
 *
 * ⚠ **Reduced motion stops the smoothing, not the meter.** The needle shows
 * the value instead of easing toward it, and every other rule still holds: the
 * range is still clamped, the peak still rises, and the clip still latches.
 *
 * ⛔ **It lives here rather than in the component** for the reason the whole
 * module exists — stepped by an explicit clock, it can be driven a frame at a
 * time by a test. The same three rules written inside a `useEffect` are outside
 * `ballistics.test.ts`'s reach and free to drift from the ones above them.
 */
export function settle(state: MeterState, input: number, now: number): MeterState {
  const level = Math.max(FLOOR_DB, Math.min(input, CLIP_DB + 6));
  // ⚠ Same rule as `advance`: nothing to hold at the floor.
  const rising = level >= state.peak && level > FLOOR_DB;
  // ⛔ **And the hold runs out here too.** This raised the marker and nothing
  // ever let it down, so with reduced motion on the loudest moment of the
  // session stayed marked on every meter for good. ⚠ It STEPS to the level
  // rather than falling — there is no fall to animate, which is the point.
  const released = !rising && now >= state.peakHeldUntil;
  return same(state, {
    level,
    peak: rising || released ? level : state.peak,
    peakHeldUntil: rising ? now + PEAK_HOLD_MS : state.peakHeldUntil,
    clipped: state.clipped || input >= CLIP_DB,
  });
}

/**
 * Hands back the **previous** object when the frame changed nothing.
 *
 * ⚠ Not a micro-optimisation. A meter reading −∞ still gets a frame sixty
 * times a second for as long as it is mounted, and without this every one of
 * them is a fresh object, so React's identity bail-out never fires and a silent
 * mixer re-renders once per meter per frame for ever.
 */
function same(previous: MeterState, next: MeterState): MeterState {
  return previous.level === next.level &&
    previous.peak === next.peak &&
    previous.peakHeldUntil === next.peakHeldUntil &&
    previous.clipped === next.clipped
    ? previous
    : next;
}

/** Clears the latched clip indicator. */
export function clearClip(state: MeterState): MeterState {
  return { ...state, clipped: false };
}

/** Where a level sits on the meter, 0 at the floor and 1 at 0 dBFS. */
export function positionOf(db: number): number {
  return Math.max(0, Math.min(1, (db - FLOOR_DB) / (CLIP_DB - FLOOR_DB)));
}

/**
 * Which band a level is in — the ladder from `tokens.css`.
 *
 * ⛔ Not colour alone: the component draws a latching marker for `clip` as
 * well as changing the hue, because *"clipping latches a marker as well as
 * turning red"* is an accessibility commitment rather than a style.
 */
export function bandOf(db: number): 'low' | 'mid' | 'hot' {
  if (db >= -3) return 'hot';
  if (db >= -12) return 'mid';
  return 'low';
}

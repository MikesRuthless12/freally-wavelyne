/**
 * ⛔⛔ **THE VU METER'S MOVEMENT — the maths, with no React in it** (TASK-865; the
 * owner, 2026-11-14: *"view meters for built in"*).
 *
 * A VU meter is a moving-coil movement: a needle on a spring, driven by the
 * rectified signal. What makes it a VU meter and not a level bar is how that
 * needle moves, and the standard says how (IEC 60268-17, the old ANSI C16.5):
 * given a steady tone switched on at the reference level, the needle reaches
 * **99 % of its reading in 300 ms (±10 %)**, then swings **1 to 1.5 % past it**
 * and comes back. It falls the same way it rises.
 *
 * That is a second-order system, a little under critically damped, and it is
 * modelled as exactly that: `p″ + 2ζω·p′ + ω²·p = ω²·x`, where `p` is where the
 * needle is and `x` is where the signal says it should be. Two numbers fix it:
 *
 * - `ζ` = 0.8127, which is the damping whose overshoot is 1.25 %;
 * - `ω` = 13.512 rad/s, which is the speed at which that system first reaches
 *   99 % at 300 ms.
 *
 * ⛔ **It moves in AMPLITUDE, never in decibels.** A movement turns with the
 * current through it, so the needle's place is linear in the signal's amplitude
 * against the reference: 0 VU is 1, −20 VU is 0.1, no signal is 0. The printed
 * scale is laid out the same way (the playbook's `vu_meter.py`), which is why a
 * real one is cramped at the left and wide at the right.
 *
 * ⛔ **Stepped exactly, by an explicit clock** — `ballistics.ts`'s rule, for its
 * reason: *"a readout that can lie will"*. The step is the system's own closed
 * form over the time that passed (the input held), never an Euler step, so the
 * needle is in the same place after 300 ms at 30, 60 or 144 frames a second, or
 * one long frame after a window was hidden.
 *
 * ⚠ **The stops are real.** A needle rests on a peg at no signal and hits
 * another past +3 VU; it stops there and loses its speed, rather than winding up
 * behind the glass and coming back late.
 */

/** The damping: 1.25 % overshoot, the middle of the standard's 1 to 1.5 %. */
export const VU_DAMPING = 0.8127169864;

/** The natural frequency, in radians a second: 99 % at 300 ms with that damping. */
export const VU_RATE = 13.5119333334;

/** Where a VU needle is. */
export interface VuState {
  /** The needle's place: amplitude against 0 VU. `0` is the rest peg, `1` is 0 VU. */
  readonly at: number;
  /** How fast it is moving, per second. */
  readonly speed: number;
}

/** A needle on its rest peg. */
export const VU_REST: VuState = { at: 0, speed: 0 };

/** ⚠ Closer than this to where it is going, and slower than this, it has arrived. */
const ARRIVED = 1e-5;

/** A level held to what a needle can show: nothing below the rest peg, nothing past `peg`. */
function held(input: number, peg: number): number {
  // ⚠ `!(input > 0)`, so a `NaN` reading is no signal rather than a needle at `NaN`.
  if (!(input > 0)) return 0;
  return Math.min(input, peg);
}

/**
 * Advances the movement by `elapsed` milliseconds toward `input`.
 *
 * @param state where the needle was
 * @param input where the signal puts it: amplitude against 0 VU
 * @param elapsed milliseconds since `state`
 * @param peg the far stop, in the same amplitude (the art's last degree)
 */
export function advanceVu(state: VuState, input: number, elapsed: number, peg: number): VuState {
  const target = held(input, peg);
  const seconds = Math.max(0, elapsed) / 1000;
  // ⛔ Arrived: the very object back, so a caller's identity check ends its loop.
  if (Math.abs(state.at - target) < ARRIVED && Math.abs(state.speed) < ARRIVED) {
    return state.at === target && state.speed === 0 ? state : { at: target, speed: 0 };
  }
  if (seconds === 0) return state;

  // The closed form of the homogeneous system, about the target.
  const decay = VU_DAMPING * VU_RATE;
  const ring = VU_RATE * Math.sqrt(1 - VU_DAMPING * VU_DAMPING);
  const offset = state.at - target;
  const envelope = Math.exp(-decay * seconds);
  const cos = Math.cos(ring * seconds);
  const sin = Math.sin(ring * seconds);
  let at = target + envelope * (offset * cos + ((state.speed + decay * offset) / ring) * sin);
  let speed =
    envelope *
    (state.speed * cos - ((decay * state.speed + VU_RATE * VU_RATE * offset) / ring) * sin);

  // ⛔ The stops: the needle meets a peg and stays on it, its speed gone.
  if (at <= 0) {
    at = 0;
    if (speed < 0) speed = 0;
  } else if (at >= peg) {
    at = peg;
    if (speed > 0) speed = 0;
  }
  return { at, speed };
}

/**
 * The movement with the swing taken out: the needle on the reading.
 *
 * ⚠ **Reduced motion stops the smoothing, not the meter** (`ballistics.settle`'s
 * rule): the needle shows the value instead of swinging toward it.
 */
export function settleVu(state: VuState, input: number, peg: number): VuState {
  const target = held(input, peg);
  return state.at === target && state.speed === 0 ? state : { at: target, speed: 0 };
}

/**
 * ⛔ **Nothing left to animate** (TASK-679D's rule for every meter): the needle
 * is where the signal puts it and still, so no later frame can change it until
 * the signal does. A meter's loop stops here.
 */
export function vuArrived(state: VuState, input: number, peg: number): boolean {
  return state.at === held(input, peg) && state.speed === 0;
}

/**
 * ⛔ **A level as the needle's place**: its amplitude against 0 VU.
 *
 * `rms` is the engine's true RMS, linear, where a full-scale sine reads 0.7071.
 * `referenceDb` is the level 0 VU stands for, in dBFS, said the way a studio
 * says it: *0 VU = −18 dBFS* means a sine tone PEAKING at −18 dBFS reads 0 VU.
 * So the RMS is taken to the sine it is the RMS of (× √2) before it is weighed
 * against the reference.
 */
export function vuAmplitude(rms: number, referenceDb: number): number {
  if (!(rms > 0) || !Number.isFinite(referenceDb)) return 0;
  return (rms * Math.SQRT2) / 10 ** (referenceDb / 20);
}

/** The needle's place as a reading in VU: `1` is 0 VU. `-Infinity` on the rest peg. */
export function vuReading(at: number): number {
  return at > 0 ? 20 * Math.log10(at) : Number.NEGATIVE_INFINITY;
}

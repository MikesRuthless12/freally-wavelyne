/**
 * Critically damped springs (PRD FR-018 (4); roadmap TASK-040) — the wrist
 * follows its anchors at ω 18 rad/s (a finger moves by its own phases) — computed
 * **in closed form, as a function of time**: a spring chasing a target that
 * steps from value to value at known moments has an exact answer at any
 * moment, so nothing is integrated frame by frame.
 *
 * ⛔ **Time drives the stage** (the charter): the hands at a moment are the
 * same however that moment was reached — by playing, by a seek, at the loop's
 * end, on a slow frame — because no spring keeps a state between frames.
 */

import { lastAtOrBefore } from '../noteIndex';

/**
 * A target that holds `value` from `at` (ms) until the next step — chased at its own `omega`
 * (rad/s) if it has one, quicker than the spring's own where it must arrive sooner.
 */
export interface Step {
  at: number;
  value: number;
  omega?: number;
}

/**
 * `steps` stepping to `value` at `at` (chased at `omega`, if given) — unless it is already
 * there: a step that changes nothing moves no spring, and leaving it out keeps the walk in
 * [`springAt`] short.
 */
export function pushStep(steps: Step[], at: number, value: number, omega?: number): void {
  if (steps[steps.length - 1]?.value === value) return;
  steps.push(omega === undefined ? { at, value } : { at, value, omega });
}

/**
 * The ω (rad/s) that brings a critically damped spring 99 % of the way within `ms` (ωt = 6.64):
 * never slower than `omega`, never quicker than `most` — `most`, with no time at all.
 */
export function arrivingOmega(ms: number, omega: number, most = 60): number {
  return ms > 0 ? Math.min(most, Math.max(omega, 6.64 / (ms / 1000))) : most;
}

/** How long a spring at `omega` (rad/s) takes to come within 0.1 % of rest (ms). */
export const settleMs = (omega: number) => (9.23 / omega) * 1000;

/**
 * Where a critically damped spring at `omega` (rad/s) is at `t` (ms), chasing
 * `steps` (sorted by `at`; each at its own `omega` if it has one): at rest on
 * the first step's value before it, then following each step from wherever the
 * last left it. Steps more than a settling time apart start it at rest, so
 * only the recent ones are walked.
 */
export function springAt(steps: readonly Step[], t: number, omega: number): number {
  if (steps.length === 0) return 0;
  // The last step at or before t.
  const lo = lastAtOrBefore(steps, t, (step) => step.at);
  if (lo < 0) return steps[0]!.value;
  // Walk back to a step the spring had certainly settled before.
  const settle = settleMs(omega);
  let from = lo;
  while (from > 0 && steps[from]!.at - steps[from - 1]!.at < settle) from--;
  let x = from > 0 ? steps[from - 1]!.value : steps[0]!.value;
  let v = 0;
  for (let i = from; i <= lo; i++) {
    const end = i < lo ? steps[i + 1]!.at : t;
    const dt = (end - steps[i]!.at) / 1000;
    const target = steps[i]!.value;
    const w = steps[i]!.omega ?? omega;
    const e = x - target;
    const decay = Math.exp(-w * dt);
    const c = v + w * e;
    x = target + (e + c * dt) * decay;
    v = (c - w * (e + c * dt)) * decay;
  }
  return x;
}

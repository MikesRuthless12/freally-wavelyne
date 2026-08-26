/**
 * Linear amplitude to dBFS — **the maths, with no React in it.**
 *
 * ⚠ Its own file, not an export from `MeterBar.tsx`. Two reasons that point the
 * same way: a module that exports both a component and a constant breaks Fast
 * Refresh, and `ballistics.ts` next door already established that a meter's
 * arithmetic is worth being able to test without rendering anything.
 */

import { FLOOR_DB } from '../controls/ballistics';

/**
 * Linear amplitude to dBFS, floored.
 *
 * ⛔ `20 · log₁₀`, the **amplitude** form. `10 · log₁₀` is the power form and
 * using it halves every reading — a mix that looks 6 dB quieter than it is,
 * which reads as a conservative meter rather than as a bug and so never gets
 * investigated.
 *
 * ⚠ Zero, negatives and non-finite values all floor rather than returning
 * `-Infinity` or `NaN`. A `NaN` reaches the ballistics and every comparison
 * with it is false, so the meter would sit at silence for the rest of the
 * session and never recover.
 */
export function toDecibels(linear: number): number {
  if (!Number.isFinite(linear) || linear <= 0) return FLOOR_DB;
  return Math.max(FLOOR_DB, 20 * Math.log10(linear));
}

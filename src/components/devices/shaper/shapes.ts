/**
 * ⛔ **QUICK SHAPES** — TASK-654: a handful of starting curves, made here in code (THE FLAGSHIP
 * STANDARD, rule 5), each put on the shown curve as one undo step. ⚠ The factory library itself —
 * named curves per kind, matched to the reference's count — is TASK-653's; these are a start to
 * draw from, under plain names of ours.
 */

import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import type { ShaperSegment } from '../../../bindings/ShaperSegment';

/** A point, shaped by the segment that ends at it. */
function at(x: number, y: number, segment: ShaperSegment = 'curve', tension = 0): ShaperPoint {
  return { x, y, tension, segment };
}

/** ⛔ The shapes, in the menu's order. */
export const QUICK_SHAPES = {
  rampUp: [at(0, 0), at(1, 1)],
  rampDown: [at(0, 1), at(1, 0)],
  triangle: [at(0, 0), at(0.5, 1), at(1, 0)],
  square: [at(0, 1), at(0.5, 0, 'hold'), at(1, 1, 'hold')],
  /** Silent on the beat, back with a fast-then-slow bow. */
  pump: [at(0, 0), at(0.3, 1, 'curve', -0.7), at(1, 1)],
  /** Rising slowly, then fast. */
  swell: [at(0, 0), at(1, 1, 'curve', 0.7)],
  /** Eased up and down, a wave over the cycle. */
  wave: [at(0, 0.5), at(0.25, 1, 'sCurve'), at(0.75, 0, 'sCurve'), at(1, 0.5, 'sCurve')],
  /** Nine even steps up. */
  steps: [at(0, 0), at(1, 1, 'stairs')],
  /** Full all the way. */
  full: [at(0, 1), at(1, 1)],
} as const satisfies Record<string, readonly ShaperPoint[]>;

export type QuickShape = keyof typeof QUICK_SHAPES;

/** The shapes' ids, in the menu's order. */
export const QUICK_SHAPE_IDS = Object.keys(QUICK_SHAPES) as QuickShape[];

/**
 * ⛔⛔ **SHOW ME** — Phase M5, TASK-403 (Handscore's owner instructions 131–132, its TASK-376): a
 * step's exercise shown before it is played — the hand shot it is watched in, its speeds, the bar a
 * tick falls in, and the place in the step's text that goes with a place in the exercise (Read
 * Aloud follows the preview). The stage plays it; nothing is graded.
 *
 * ▶ Carried from Freally Handscore's `src/lessons/showMe.ts` at `7949472`. ⚠ The shot is the
 * stage's own (`src/stage/camera/order.ts`' `Shot`, carried in M3), and `REWIND_GRACE` the one
 * transport helper it read (`./time.ts`).
 */

import type { Hands } from '../bindings/score';
import type { Shot } from '../stage/camera/order';
import { sentenceStarts } from './readAloud';
import { REWIND_GRACE } from './time';

/** The speeds a preview plays at. */
export const SPEEDS = [0.5, 0.75, 1] as const;

/** The courses played on a guitar or a bass: watched at the fretting hand. */
const FRETTED = ['guitar', 'classicalguitar', 'bass'];

/**
 * The hand shot a preview is watched in: the drums' hands, a fretted instrument's fretting hand, a
 * keyboard's left hand where it plays alone — else its right.
 */
export function previewShot(course: string, hands: Hands): Shot {
  if (course === 'fingerdrumming' || course === 'drumkit') return 'hands';
  if (FRETTED.includes(course)) return 'frettingHand';
  return hands === 'left' ? 'leftHand' : 'rightHand';
}

/** The bar `tick` falls in: its index in `barTicks` (each bar's first tick). */
export function barAt(barTicks: readonly number[], tick: number): number {
  let at = 0;
  while (at + 1 < barTicks.length && (barTicks[at + 1] ?? Infinity) <= tick) at++;
  return at;
}

/**
 * Where Rewind (−1) or Fast-forward (+1) steps a preview from `tick`: a bar's first tick, round
 * the exercise `length` ticks long — back to this bar's start, or just past it the bar before,
 * as the transport's own bar step does with bars all one length (an upbeat is not).
 */
export function previewBarStep(
  barTicks: readonly number[],
  tick: number,
  length: number,
  direction: 1 | -1,
): number {
  const first = barTicks[0];
  if (first === undefined) return 0;
  const at = barAt(barTicks, tick);
  if (direction > 0) return barTicks[at + 1] ?? first;
  const here = barTicks[at] ?? first;
  const span = (barTicks[at + 1] ?? length) - here;
  if (tick - here >= span * REWIND_GRACE) return here;
  return barTicks[at - 1] ?? barTicks[barTicks.length - 1] ?? first;
}

/**
 * The stretch a preview loops, `[from, to)` in ticks: from its first bar's first tick to the
 * next bar's (the exercise's end after its last bar) — `null` when it loops none.
 */
export function loopSpan(
  barTicks: readonly number[],
  firstBar: number,
  loop: readonly [number, number] | null,
  length: number,
): [number, number] | null {
  if (!loop) return null;
  return [barTicks[loop[0] - firstBar] ?? 0, barTicks[loop[1] - firstBar + 1] ?? length];
}

/** The start of the sentence of `text` that holds character `at`. */
export function sentenceAt(text: string, at: number): number {
  return [...sentenceStarts(text)].reverse().find((s) => s <= at) ?? 0;
}

/**
 * The sentence of `text` that goes with `tick` of an exercise `length` ticks long: the text read
 * through as the exercise plays through — its start, a character offset.
 */
export function sentenceForTick(text: string, tick: number, length: number): number {
  const starts = sentenceStarts(text);
  if (length <= 0) return 0;
  const share = Math.min(1, Math.max(0, tick / length));
  return starts[Math.min(starts.length - 1, Math.floor(share * starts.length))] ?? 0;
}

/** The tempo `speed` plays an exercise at, whose own is `bpm`: held to the stage's range. */
export const speedBpm = (bpm: number, speed: number): number =>
  Math.min(300, Math.max(20, Math.round(bpm * speed)));

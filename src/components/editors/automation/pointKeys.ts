/**
 * ⛔⛔ **THE LANE FROM THE KEYBOARD** — TASK-1343 (1), *Accessibility, really good*.
 *
 * The lane is drawn on a canvas and was drawn only with the pointer, so a screen reader heard its
 * name and nothing else, and a producer without a mouse could not change it at all. Its keys:
 *
 * - **← →** the previous and next point; **Home**, **End** the first and last;
 * - **↑ ↓** the point's value by 1 % (**Shift**: 10 %), held within 0 … 100 %;
 * - **Delete**, **Backspace** take the point away.
 *
 * Each change is one edit (one undo step), and the point under the cursor is said as text.
 * ⚠ A key with Ctrl, Alt or Meta held is left to the rest of the app (undo, the shortcuts).
 */

import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import type { TimeSigMark } from '../../../bindings/TimeSigMark';
import { barBeatAt } from '../../../lib/bars';

/** One press on the lane: where the cursor goes, and the points if they changed. */
export interface PointKeyResult {
  readonly cursor: number | null;
  readonly points?: AutomationPoint[];
}

/** A small step and a large one, in the lane's 0 … 1. */
const STEP = 0.01;
const BIG_STEP = 0.1;

/**
 * What a key does to the lane, or `null` when the key is not the lane's (the event is then left
 * alone, for the app's own shortcuts).
 */
export function pointKey(
  key: string,
  modifiers: {
    readonly shift: boolean;
    readonly ctrl: boolean;
    readonly alt: boolean;
    readonly meta: boolean;
  },
  points: readonly AutomationPoint[],
  cursor: number | null,
): PointKeyResult | null {
  if (modifiers.ctrl || modifiers.alt || modifiers.meta) return null;
  const last = points.length - 1;
  if (last < 0) return null;
  const at = cursor === null ? null : Math.min(cursor, last);
  switch (key) {
    case 'ArrowRight':
      return { cursor: at === null ? 0 : Math.min(at + 1, last) };
    case 'ArrowLeft':
      return { cursor: at === null ? 0 : Math.max(at - 1, 0) };
    case 'Home':
      return { cursor: 0 };
    case 'End':
      return { cursor: last };
    case 'ArrowUp':
    case 'ArrowDown': {
      if (at === null) return { cursor: 0 };
      const step = (modifiers.shift ? BIG_STEP : STEP) * (key === 'ArrowUp' ? 1 : -1);
      return {
        cursor: at,
        points: points.map((point, index) =>
          index === at
            ? { ...point, value: Math.min(1, Math.max(0, round(point.value + step))) }
            : point,
        ),
      };
    }
    case 'Delete':
    case 'Backspace': {
      if (at === null) return null;
      const kept = points.filter((_, index) => index !== at);
      return { cursor: kept.length === 0 ? null : Math.min(at, kept.length - 1), points: kept };
    }
    default:
      return null;
  }
}

/** ⚠ A hundredth, so 0.5 + 0.01 is 0.51 and not 0.51000000000000001. */
function round(value: number): number {
  return Math.round(value * 1e6) / 1e6;
}

/** What the said line says, as a key and its words. */
export type PointSaid =
  | { readonly key: 'editor.pointSaid.none' }
  | {
      readonly key: 'editor.pointSaid.one';
      readonly params: {
        readonly index: number;
        readonly total: number;
        readonly bar: number;
        readonly beat: number;
        readonly value: number;
      };
    };

/** The point under the cursor in words: which of how many, its bar and beat on the song, its %. */
export function pointSaid(
  points: readonly AutomationPoint[],
  cursor: number | null,
  offset: number,
  ppq: number,
  signatures: readonly TimeSigMark[],
): PointSaid {
  const point = cursor === null ? undefined : points[cursor];
  if (cursor === null || point === undefined) return { key: 'editor.pointSaid.none' };
  const { bar, beat } = barBeatAt(point.tick + offset, ppq, signatures);
  return {
    key: 'editor.pointSaid.one',
    params: {
      index: cursor + 1,
      total: points.length,
      bar,
      beat,
      value: Math.round(point.value * 100),
    },
  };
}

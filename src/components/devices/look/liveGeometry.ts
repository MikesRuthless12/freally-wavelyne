/**
 * ⛔⛔ **WHERE THE SOUND NOW IS DRAWN, WORKED OUT** — TASK-679C: the geometry of the two live
 * pictures under a look face's display (`LivePictures.tsx`): a dynamics device's reduction over
 * the last seconds, and a stereo device's field. ⚠ No React: read by the pictures and asserted
 * without mounting anything.
 *
 * ⛔ Only what the engine measured as the device played: a column no block reached is not
 * drawn, a point that is not a number is left out, and silence draws nothing.
 */

import type { FaceEntry } from '../../../lib/faceBridge';
import { COLUMNS, LEVEL_FLOOR_DB, TRACE_SECONDS, columnsOf, dbfs } from '../liveReadings';

import type { Point } from './geometry';
import { QUIET_LEVEL, areaTo, lineThrough } from './shapeGeometry';

/** ⚠ The least the reduction scale reaches, dB: a device that takes 2 dB is not drawn as all of it. */
export const REDUCTION_LEAST_DB = 12;
/** Less taken off than this, dB, is nothing taken. */
const NOTHING_TAKEN_DB = 0.05;
/** ⚠ The most it reaches: past this the trace sits on the foot (the figure still says how much). */
export const REDUCTION_MOST_DB = 48;

/** ⛔ How far down the reduction scale reaches: the most taken, up to the next six, in bounds. */
export function reductionReach(mostDb: number): number {
  const most = Number.isFinite(mostDb) ? Math.max(0, mostDb) : 0;
  return Math.min(REDUCTION_MOST_DB, Math.max(REDUCTION_LEAST_DB, Math.ceil(most / 6 - 1e-9) * 6));
}

/** One row of the reduction scale: 0 dB at the top, each six (or twelve) under it. */
export interface ReductionRow {
  readonly y: number;
  readonly text: string;
  readonly zero: boolean;
}

/** A device's reduction over the newest seconds, as the picture draws it. */
export interface ReductionTrace {
  /** How far down the scale reaches, dB. */
  readonly reach: number;
  readonly rows: readonly ReductionRow[];
  /** The gain taken off, hanging from the top: its lit edge, and the light between it and 0 dB. */
  readonly line: string;
  readonly area: string;
  /** The level that went in, from the foot: the sound the reduction answers. */
  readonly level: string;
  /** The reduction now (the newest block's), dB taken off, or `null` with no block yet. */
  readonly nowDb: number | null;
  /** Where the newest point of the trace is, for the dot that says *now*. */
  readonly now: Point | null;
}

/**
 * ⛔⛔ **A dynamics device's reduction over the newest `TRACE_SECONDS`**, newest at the right:
 * each column the most taken off in its blocks (a transient between two columns is never
 * lost: `columnsOf`), drawn down from 0 dB at `top`; under it the level that went in, up from
 * the foot. ⚠ Empty lines with fewer than two columns reached: one block is a figure, not a
 * trace.
 */
export function reductionTrace(
  history: readonly FaceEntry[],
  sampleRate: number,
  x0: number,
  width: number,
  top: number,
  foot: number,
): ReductionTrace {
  const columns = columnsOf(history, sampleRate, TRACE_SECONDS, COLUMNS);
  const step = width / Math.max(1, COLUMNS - 1);
  let most = 0;
  for (const column of columns) {
    if (column !== null && Number.isFinite(column.reductionDb)) {
      most = Math.max(most, column.reductionDb);
    }
  }
  const reach = reductionReach(most);
  const yOf = (db: number): number =>
    top + (Math.min(Math.max(db, 0), reach) / reach) * (foot - top);
  const taken: Point[] = [];
  const went: Point[] = [];
  columns.forEach((column, at) => {
    if (column === null) return;
    // ⛔ **Silence is not a sound** (found by the release pass of 2026-11-17: at rest the engine
    // still reads its blocks, and the trace drew a flat line at 0 dB with a dot on it, a sound
    // where there was none). A column with nothing coming in and nothing taken off is left out;
    // a release's tail, still taking off after the sound has gone, is drawn.
    const heard = column.levelIn > QUIET_LEVEL || column.reductionDb > NOTHING_TAKEN_DB;
    if (!heard) return;
    const x = x0 + at * step;
    if (Number.isFinite(column.reductionDb)) taken.push({ x, y: yOf(column.reductionDb) });
    const level = dbfs(column.levelIn);
    if (Number.isFinite(level)) {
      const share = Math.min(1, Math.max(0, (level - LEVEL_FLOOR_DB) / -LEVEL_FLOOR_DB));
      went.push({ x, y: foot - share * (foot - top) });
    }
  });
  const rowStep = reach > 24 ? 12 : 6;
  const rows: ReductionRow[] = [];
  for (let db = 0; db <= reach + 1e-9; db += rowStep) {
    rows.push({ y: yOf(db), text: db === 0 ? '0' : `−${String(db)}`, zero: db === 0 });
  }
  const newest = history[history.length - 1];
  const last = taken[taken.length - 1];
  return {
    reach,
    rows,
    line: lineThrough(taken),
    area: areaTo(taken, top),
    level: areaTo(went, foot),
    nowDb: newest !== undefined && Number.isFinite(newest.reductionDb) ? newest.reductionDb : null,
    now: taken.length >= 2 && last !== undefined ? last : null,
  };
}

/** A stereo device's field, as the picture draws it. */
export interface FieldDots {
  /** Every point that is a number, as one path of dots: side across, mid up. */
  readonly dots: string;
  readonly count: number;
}

/**
 * ⛔ **A goniometer of what came out**, in a square of `size` whose centre is (`cx`, `cy`):
 * mid up, side across — a mono sound is one upright line, a wide one spreads, one side
 * inverted lies flat. ⚠ Scaled to its own loudest point (never under 0.05 of full scale), so a
 * quiet sound still shows its shape; a point that is not a number is left out, since one such
 * sample would make the scale, and every point with it, no number at all.
 */
export function fieldDots(
  scope: readonly (readonly [number, number])[],
  cx: number,
  cy: number,
  size: number,
): FieldDots {
  const real = scope.filter(([mid, side]) => Number.isFinite(mid) && Number.isFinite(side));
  let peak = 0.05;
  for (const [mid, side] of real) peak = Math.max(peak, Math.abs(mid), Math.abs(side));
  const half = (size / 2) * 0.92;
  const dots = real
    .map(
      ([mid, side]) =>
        `M${(cx + (side / peak) * half).toFixed(1)} ${(cy - (mid / peak) * half).toFixed(1)}h0`,
    )
    .join('');
  return { dots, count: real.length };
}

/** ⛔ Where a correlation sits on its scale: −1 at `from`, +1 at `to`, held inside. */
export function correlationX(value: number, from: number, to: number): number {
  const held = Number.isFinite(value) ? Math.min(1, Math.max(-1, value)) : 0;
  return from + ((held + 1) / 2) * (to - from);
}

/** A correlation as a figure, sign first: `+0.62`, `−0.20`, `0.00`. */
export function correlationText(value: number | null): string {
  if (value === null || !Number.isFinite(value)) return '—';
  const held = Math.min(1, Math.max(-1, value));
  const figure = Math.abs(held).toFixed(2);
  if (figure === '0.00') return figure;
  return `${held < 0 ? '−' : '+'}${figure}`;
}

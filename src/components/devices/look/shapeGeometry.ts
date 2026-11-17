/**
 * ⛔⛔ **WHERE A DEVICE'S OWN SHAPE IS DRAWN** — TASK-679C (the owner, 2026-11-16: *"now can you
 * have the rest of my stock plugins look that good?"*): the scales and paths of the three
 * pictures a stock effect declares and its engine measures (`shape_view`,
 * `wavelyne_app::shapeview`):
 *
 * - **a curve over frequency** — what the device does at each frequency, 20 Hz to 20 kHz on a
 *   logarithmic scale, the light between the curve and 0 dB;
 * - **a transfer** — what comes out against what goes in, the line of no change behind it;
 * - **its levels** — the settled level out against the level in, the line of no change behind it.
 *
 * ⚠ No React, so each rule is tested alone. ⛔ Every point drawn is a point the engine measured:
 * the pen is smoothed (`smoothThrough`), never the data; with no measurement, no path.
 */

import type { CurvePoint } from '../../../bindings/CurvePoint';
import type { LevelPoint } from '../../../bindings/LevelPoint';
import type { TransferPoint } from '../../../bindings/TransferPoint';

import { smoothThrough, spaced, type Point } from './geometry';

/** A mark on a scale: where it stands, what it says, and whether it keeps its words. */
export interface Mark {
  readonly x: number;
  readonly value: number;
  readonly text: string;
  readonly labelled: boolean;
}

/** A row across a plot: where it lies, what it says, and whether it is the line of no change. */
export interface Row {
  readonly y: number;
  readonly value: number;
  readonly text: string;
  readonly zero: boolean;
}

/** ⛔ The frequencies a curve is drawn over: what a producer hears. */
export const HZ_FROM = 20;
/** See [[HZ_FROM]]. */
export const HZ_TO = 20_000;

/** The frequencies a ruler names: 1, 2 and 5 of each decade. */
const HZ_MARKS: readonly number[] = [20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000];

/** A frequency as a ruler says it: `50 Hz`, `2 kHz`. */
export function hzText(hz: number): string {
  if (!Number.isFinite(hz)) return '—';
  return hz >= 1000 ? `${String(Math.round(hz / 100) / 10)} kHz` : `${String(Math.round(hz))} Hz`;
}

/** A signed figure as a scale says it: `+6`, `0`, `−12` (a true minus, never a hyphen). */
export function signedText(value: number, places = 0): string {
  const size = Math.abs(value).toFixed(places);
  if (Number(size) === 0) return '0';
  return `${value < 0 ? '−' : '+'}${size}`;
}

/** ⛔ **The frequency scale**: logarithmic, `HZ_FROM` at 0 and `HZ_TO` at `width`. */
export function hzScale(
  width: number,
  gap = 56,
): { readonly at: (hz: number) => number; readonly marks: readonly Mark[] } {
  const span = Math.log(HZ_TO / HZ_FROM);
  const at = (hz: number): number =>
    (Math.log(Math.min(Math.max(hz, HZ_FROM), HZ_TO) / HZ_FROM) / span) * width;
  // ⚠ The ruler's first and last marks stand at its ends, so they keep their words always.
  const marks = spaced(
    HZ_MARKS.map((hz) => ({ x: at(hz), value: hz, text: hzText(hz) })),
    width + gap,
    gap,
  );
  return { at, marks };
}

/** The step that puts at most `most` rows over `span`. */
function stepOver(span: number, steps: readonly number[], most: number): number {
  return steps.find((step) => span / step <= most) ?? steps[steps.length - 1] ?? 1;
}

/** Rows every `step` between `foot` and `top`, at `y`. */
function rowsOver(
  top: number,
  foot: number,
  step: number,
  y: (value: number) => number,
  places = 0,
): Row[] {
  const rows: Row[] = [];
  for (let value = Math.floor(top / step + 1e-9) * step; value >= foot - 1e-9; value -= step) {
    const exact = Math.round(value * 1e6) / 1e6;
    rows.push({ y: y(exact), value: exact, text: signedText(exact, places), zero: exact === 0 });
  }
  return rows;
}

/** A plot's level scale: its top and foot, where a value lies, and its rows. */
export interface LevelScale {
  readonly top: number;
  readonly foot: number;
  readonly y: (value: number) => number;
  readonly rows: readonly Row[];
}

/** A scale from `top` (at `pad`) to `foot` (at `height`), a value outside held to its edge. */
function scaleOf(
  top: number,
  foot: number,
  height: number,
  pad: number,
  steps: readonly number[],
  most: number,
  places = 0,
): LevelScale {
  const y = (value: number): number =>
    pad + ((top - Math.min(Math.max(value, foot), top)) / (top - foot)) * (height - pad);
  return { top, foot, y, rows: rowsOver(top, foot, stepOver(top - foot, steps, most), y, places) };
}

/** ⛔ How far below 0 dB a curve is followed: a filter's skirt past this is the plot's foot. */
export const CURVE_FLOOR_DB = -48;
/** How far above 0 dB a curve is followed. */
export const CURVE_CEILING_DB = 36;
/** ⛔ The room a curve's scale keeps past its highest and its lowest point, dB. */
export const CURVE_ROOM_DB = 3;

/**
 * ⛔ **A curve's decibel scale** — from the measurement: its top the curve's highest point
 * rounded up to six decibels (never under +6, so a flat curve has room above it), its foot the
 * lowest rounded down (never over −12). ⚠ 0 dB is always on it: the fill is drawn from that line.
 */
export function curveScale(
  points: readonly CurvePoint[],
  height: number,
  pad = 0,
  most = 5,
): LevelScale {
  let high = 0;
  let low = 0;
  for (const point of points) {
    if (!Number.isFinite(point.db)) continue;
    if (point.db > high) high = point.db;
    if (point.db < low) low = point.db;
  }
  // ⛔ Room past the curve both ways (`CURVE_ROOM_DB`): a curve lying ON the scale's last row
  // is drawn on the plot's own edge, under the ruler (Wavelyne Resynth answers a flat −12 dB:
  // on a scale that ended at −12 its line could not be seen, only its light).
  const top = Math.min(
    CURVE_CEILING_DB,
    Math.max(6, Math.ceil((high + CURVE_ROOM_DB) / 6 - 1e-9) * 6),
  );
  const foot = Math.max(
    CURVE_FLOOR_DB,
    Math.min(-12, Math.floor((low - CURVE_ROOM_DB) / 6 + 1e-9) * 6),
  );
  return scaleOf(top, foot, height, pad, [3, 6, 12, 24], most);
}

/** A curve's points on the plot: each measured frequency at its level. ⚠ None that is not a number. */
export function curvePoints(
  points: readonly CurvePoint[],
  x: (hz: number) => number,
  y: (db: number) => number,
): Point[] {
  return points
    .filter(
      (point) =>
        Number.isFinite(point.hz) &&
        Number.isFinite(point.db) &&
        point.hz >= HZ_FROM &&
        point.hz <= HZ_TO,
    )
    .map((point) => ({ x: x(point.hz), y: y(point.db) }));
}

/** ⛔ **A line through every point**: the lit top of a shape. Empty with fewer than two. */
export function lineThrough(points: readonly Point[]): string {
  const first = points[0];
  if (first === undefined || points.length < 2) return '';
  return `M${first.x.toFixed(1)} ${first.y.toFixed(1)}${smoothThrough(points)}`;
}

/**
 * ⛔ **The light between a line and a level** — the shape closed to `level` (0 dB under a curve,
 * the plot's foot under a level curve, the centre under a transfer). Empty with fewer than two
 * points.
 */
export function areaTo(points: readonly Point[], level: number): string {
  const first = points[0];
  const last = points[points.length - 1];
  if (first === undefined || last === undefined || points.length < 2) return '';
  const base = level.toFixed(1);
  return `M${first.x.toFixed(1)} ${base} L${first.x.toFixed(1)} ${first.y.toFixed(1)}${smoothThrough(points)} L${last.x.toFixed(1)} ${base} Z`;
}

/**
 * ⛔ **The light between a line and the line of no change** — the shape closed along `line`
 * (a straight line: what the device would draw if it changed nothing), so what is lit IS what
 * the device does: a compressor's wedge is the level it takes off, a saturator's the part of
 * the wave it bends. Empty with fewer than two points.
 */
export function areaBetween(points: readonly Point[], line: (x: number) => number): string {
  const first = points[0];
  const last = points[points.length - 1];
  if (first === undefined || last === undefined || points.length < 2) return '';
  return `M${first.x.toFixed(1)} ${line(first.x).toFixed(1)} L${first.x.toFixed(1)} ${first.y.toFixed(1)}${smoothThrough(points)} L${last.x.toFixed(1)} ${line(last.x).toFixed(1)} Z`;
}

/** The straight line through `from` and `to`, as a height at each `x`. */
export function lineAt(from: Point, to: Point): (x: number) => number {
  const slope = to.x === from.x ? 0 : (to.y - from.y) / (to.x - from.x);
  return (x) => from.y + (x - from.x) * slope;
}

/**
 * ⛔ **How far a transfer reaches**, each way — the largest sample in (across) and the largest
 * out (up), neither under 1: a device that adds gain is not cropped, and a nearly clean one is
 * not magnified until its own arithmetic fills the plot.
 *
 * ⚠ **Each scale its own reach.** One reach for both squeezed a device that adds gain into the
 * plot's middle third (Wavelyne Saturator's wave out reaches 2.3 for a wave in of 1: its curve
 * was drawn 40 % of the screen wide, the rest empty). The line of no change is drawn where it
 * lies on the two scales, as steep or as shallow as they make it.
 */
export function transferReach(points: readonly TransferPoint[]): {
  readonly input: number;
  readonly output: number;
} {
  let input = 1;
  let output = 1;
  for (const point of points) {
    if (Number.isFinite(point.input)) input = Math.max(input, Math.abs(point.input));
    if (Number.isFinite(point.output)) output = Math.max(output, Math.abs(point.output));
  }
  return { input, output };
}

/** A transfer's two scales: what goes in across (± its reach), what comes out up (± its own). */
export function transferScales(
  points: readonly TransferPoint[],
  width: number,
  height: number,
  pad = 0,
): {
  /** How far the scale across reaches: the largest sample in, never under 1. */
  readonly reach: number;
  readonly x: (input: number) => number;
  readonly out: LevelScale;
  readonly marks: readonly Mark[];
} {
  const { input: reach, output: up } = transferReach(points);
  const x = (input: number): number =>
    ((Math.min(Math.max(input, -reach), reach) / reach + 1) / 2) * width;
  const out = scaleOf(up, -up, height, pad, [0.25, 0.5, 1, 2, 4], 4, up > 2 ? 0 : 1);
  const step = stepOver(2 * reach, [0.25, 0.5, 1, 2, 4], Math.max(2, Math.floor(width / 96)));
  const places = step < 1 ? (step < 0.5 ? 2 : 1) : 0;
  const marks: { x: number; value: number; text: string }[] = [];
  for (let value = -Math.floor(reach / step) * step; value <= reach + 1e-9; value += step) {
    const exact = Math.round(value * 1e6) / 1e6;
    marks.push({ x: x(exact), value: exact, text: signedText(exact, places) });
  }
  return { reach, x, out, marks: spaced(marks, width + 40, 40) };
}

/** A transfer's points on the plot, in the order measured (rising input). */
export function transferPoints(
  points: readonly TransferPoint[],
  x: (input: number) => number,
  y: (output: number) => number,
): Point[] {
  return points
    .filter((point) => Number.isFinite(point.input) && Number.isFinite(point.output))
    .map((point) => ({ x: x(point.input), y: y(point.output) }));
}

/**
 * ⛔ **How far a transfer leaves the line of no change**, as a figure: the largest difference
 * between what came out and what went in. A shape alone is no reading.
 */
export function transferDeparture(points: readonly TransferPoint[]): number {
  return points.reduce(
    (worst, point) =>
      Number.isFinite(point.input) && Number.isFinite(point.output)
        ? Math.max(worst, Math.abs(point.output - point.input))
        : worst,
    0,
  );
}

/**
 * ⛔ **A level curve's scales** — the level in across and the level out up, in dBFS, both from
 * the quietest tone measured to 0 (or the loudest level out, rounded up to six, where the device
 * adds gain). One scale both ways, so the line of no change is the plot's diagonal.
 */
export function levelScales(
  points: readonly LevelPoint[],
  width: number,
  height: number,
  pad = 0,
): {
  readonly x: (inputDb: number) => number;
  readonly out: LevelScale;
  readonly marks: readonly Mark[];
  readonly from: number;
  readonly to: number;
} {
  let from = 0;
  let to = 0;
  for (const point of points) {
    if (Number.isFinite(point.inputDb)) from = Math.min(from, point.inputDb);
    if (Number.isFinite(point.outputDb)) to = Math.max(to, point.outputDb);
    if (Number.isFinite(point.inputDb)) to = Math.max(to, point.inputDb);
  }
  from = Math.min(-12, Math.floor(from / 6 + 1e-9) * 6);
  // ⚠ `+ 0`: a ceiling of a hair under nought is negative zero, and a scale's top is 0, not −0.
  to = Math.ceil(to / 6 - 1e-9) * 6 + 0;
  const x = (inputDb: number): number =>
    ((Math.min(Math.max(inputDb, from), to) - from) / (to - from)) * width;
  const out = scaleOf(to, from, height, pad, [6, 12, 20, 24], 4);
  const step = stepOver(to - from, [6, 12, 20, 24], Math.max(2, Math.floor(width / 88)));
  const marks: { x: number; value: number; text: string }[] = [];
  for (let value = Math.floor(to / step + 1e-9) * step; value >= from - 1e-9; value -= step) {
    const exact = Math.round(value * 1e6) / 1e6;
    marks.unshift({ x: x(exact), value: exact, text: signedText(exact) });
  }
  return { x, out, marks: spaced(marks, width + 40, 40), from, to };
}

/** ⚠ Below this (−60 dBFS) a level is silence to every picture, as it is to every meter. */
export const QUIET_LEVEL = 0.001;

/** A linear level as dBFS; silence is `-Infinity`. */
export function levelDb(linear: number): number {
  return linear > 0 && Number.isFinite(linear) ? 20 * Math.log10(linear) : -Infinity;
}

/**
 * ⛔ A live figure's place up a plot, held inside it: a level past the scale's end sits on that
 * end, and silence (no finite place at all) at the foot. ⚠ A dot drawn off its plot, or at no
 * place, is a reading nobody can see.
 */
export function heldIn(y: number, top: number, foot: number): number {
  return Number.isFinite(y) ? Math.min(foot, Math.max(top, y)) : foot;
}

/** ⛔ How far down a live spectrum is drawn, dBFS: the engine's own floor for a band. */
export const SPECTRUM_FLOOR_DB = -96;

/**
 * ⛔ **The sound playing now, as a shape behind a curve** — the engine's own bands (`dbfs`, one
 * a third of an octave, each at `centreHz(band)`), from 0 dBFS at `top` to the floor at `foot`.
 * ⚠ Its own scale: a curve says what the device DOES in decibels of change, the spectrum what
 * is sounding in dBFS; they share the frequency scale, which is what lets one be read against
 * the other. Empty with nothing sounding.
 */
export function spectrumArea(
  dbfs: readonly number[],
  centreHz: (band: number) => number,
  x: (hz: number) => number,
  top: number,
  foot: number,
): string {
  const points: Point[] = [];
  let heard = false;
  dbfs.forEach((db, band) => {
    const hz = centreHz(band);
    if (hz < HZ_FROM || hz > HZ_TO || !Number.isFinite(db)) return;
    if (db > SPECTRUM_FLOOR_DB) heard = true;
    const share = Math.min(1, Math.max(0, db / SPECTRUM_FLOOR_DB));
    points.push({ x: x(hz), y: top + share * (foot - top) });
  });
  return heard ? areaTo(points, foot) : '';
}

/** A level curve's points on the plot, in rising level in. */
export function levelPoints(
  points: readonly LevelPoint[],
  x: (inputDb: number) => number,
  y: (outputDb: number) => number,
): Point[] {
  return points
    .filter((point) => Number.isFinite(point.inputDb) && Number.isFinite(point.outputDb))
    .map((point) => ({ x: x(point.inputDb), y: y(point.outputDb) }));
}

/**
 * ⛔ **The most a level curve takes off**, and at which level in: the largest drop of the level
 * out under the level in, dB. `null` where it takes nothing off anywhere (an expander's curve
 * read the other way is its own figure: the largest drop is still what the picture shows).
 */
export function levelDrop(
  points: readonly LevelPoint[],
): { readonly db: number; readonly atDb: number } | null {
  let worst: { db: number; atDb: number } | null = null;
  for (const point of points) {
    if (!Number.isFinite(point.inputDb) || !Number.isFinite(point.outputDb)) continue;
    const drop = point.inputDb - point.outputDb;
    if (drop > 0.05 && (worst === null || drop > worst.db)) {
      worst = { db: drop, atDb: point.inputDb };
    }
  }
  return worst;
}

/**
 * ⛔ **A curve's peak**: its highest point — how much, and where. `null` for a flat curve (it
 * rises and falls by under a tenth of a decibel: there is no peak to name).
 *
 * ⚠ The HIGHEST point, as an engineer means the word, never the furthest from 0 dB: the first
 * photographs named an amp's roll-off (*Peak −38.3 dB at 20 kHz*), a place its response is
 * lowest. A cabinet's peak is its presence lift; a low-pass filter's its pass band.
 */
export function curvePeak(
  points: readonly CurvePoint[],
): { readonly db: number; readonly hz: number } | null {
  let peak: { db: number; hz: number } | null = null;
  let low = Infinity;
  for (const point of points) {
    if (!Number.isFinite(point.db) || point.hz < HZ_FROM || point.hz > HZ_TO) continue;
    if (point.db < low) low = point.db;
    if (peak === null || point.db > peak.db) peak = { db: point.db, hz: point.hz };
  }
  return peak !== null && peak.db - low >= 0.1 ? peak : null;
}

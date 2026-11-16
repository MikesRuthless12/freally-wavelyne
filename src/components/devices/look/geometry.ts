/**
 * ⛔⛔ **WHERE A TIME DEVICE'S PICTURE IS DRAWN** — TASK-679C: the axes, ticks and paths of
 * Wavelyne Reverb's tail and walls and Wavelyne Delay's echoes, from the engine's own answer to
 * a hit (`time_view`, `wavelyne_app::lookview`). ⚠ No React, so each rule is tested alone.
 *
 * ⛔ Every mark is a measurement: an energy the device put out in a band at a time, an echo it
 * repeated, a wall it reflected from. Nothing here invents a shape; with no view, nothing is drawn.
 */

import type { BandsView } from '../../../bindings/BandsView';
import type { EchoView } from '../../../bindings/EchoView';
import type { TimeView } from '../../../bindings/TimeView';

/** The bands, as each `BandsView` holds them and a picture draws them, back to front. */
export const BANDS = ['low', 'mid', 'high'] as const;
export type Band = (typeof BANDS)[number];

/** ⛔ How far a picture reaches below its loudest moment, dB. */
export const RANGE_DB = 66;

/** A drawn point. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** A tick on the time ruler. */
export interface Tick {
  readonly x: number;
  readonly seconds: number;
  /** Shown, or a tick too close to its neighbour's words to carry its own. */
  readonly labelled: boolean;
}

/** ⛔ **A time axis**: where each second is drawn, and its ticks. */
export interface TimeAxis {
  readonly x: (seconds: number) => number;
  /** Where the early window ends on screen (the walls left of it), or `null` for one window. */
  readonly split: number | null;
  /** The early window's length, seconds (0 with no split). */
  readonly earlyS: number;
  readonly ticks: readonly Tick[];
}

/** A number as a ruler says it: `50 ms`, `1.5 s`. */
export function timeText(seconds: number): string {
  if (!Number.isFinite(seconds)) return '—';
  if (seconds === 0) return '0';
  if (Math.abs(seconds) < 1) return `${String(Math.round(seconds * 1000))} ms`;
  // ⚠ As many places as the figure has, to two: a ruler stepping in quarters read 1.25 s as
  // "1.3 s" and 1.75 s as "1.8 s" — two ticks named for places they do not stand.
  const places = Number.isInteger(seconds)
    ? 0
    : seconds >= 10
      ? 0
      : Number.isInteger(Math.round(seconds * 1000) / 100)
        ? 1
        : 2;
  return `${seconds.toFixed(places)} s`;
}

/** A readout's seconds: three figures, `ms` under a second. */
export function readoutTime(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return '—';
  if (seconds < 1) return `${String(Math.round(seconds * 1000))} ms`;
  return `${seconds.toFixed(seconds < 10 ? 2 : 1)} s`;
}

/** A linear level as dBFS, one place: `−18.2 dB`, or a dash for silence. */
export function peakText(linear: number | null): string {
  if (linear === null || !Number.isFinite(linear) || linear <= 1e-6) return '—';
  const db = 20 * Math.log10(linear);
  return `${db < 0 ? '−' : ''}${Math.abs(db).toFixed(1)} dB`;
}

/** Decibels as a readout: `−4.2 dB`. */
export function dbText(db: number | null): string {
  if (db === null || !Number.isFinite(db)) return '—';
  return `${db < 0 ? '−' : ''}${Math.abs(db).toFixed(1)} dB`;
}

/** The nicest step that puts at most `most` ticks over `span`. */
export function niceStep(span: number, most: number): number {
  const steps = [0.005, 0.01, 0.02, 0.025, 0.05, 0.1, 0.2, 0.25, 0.5, 1, 2, 2.5, 5, 10];
  return steps.find((step) => span / step <= most) ?? steps[steps.length - 1] ?? 1;
}

/**
 * ⛔ **Labels that do not touch.** Each tick keeps its words only if they would stand `gap` px
 * clear of the last labelled one's; the ruler's last word never runs off its end.
 */
export function spaced<Mark extends { readonly x: number }>(
  ticks: readonly Mark[],
  width: number,
  gap: number,
): (Mark & { labelled: boolean })[] {
  let last = -Infinity;
  return ticks.map((tick) => {
    const labelled = tick.x - last >= gap && tick.x <= width - gap / 2;
    if (labelled) last = tick.x;
    return { ...tick, labelled };
  });
}

/** Ticks every `step` from `from` to `to`, drawn at `x`. */
function ticksOver(from: number, to: number, step: number, x: (s: number) => number) {
  const out: { x: number; seconds: number }[] = [];
  for (let at = Math.ceil(from / step - 1e-9) * step; at <= to + 1e-9; at += step) {
    out.push({ x: x(at), seconds: Math.round(at * 1e6) / 1e6 });
  }
  return out;
}

/** The early window a reverb's walls are drawn in: past its last wall, in fifties of a ms. */
export function earlyWindow(view: TimeView): number {
  const last = view.early.reduce((most, tap) => Math.max(most, tap.atS), 0);
  return Math.min(view.fineS, Math.max(0.08, Math.ceil((last + 0.02) / 0.05) * 0.05));
}

/**
 * ⛔⛔ **A reverb's time axis**: its walls, while it has any, magnified in the first `share` of
 * the width; its tail after, to the span. One linear window when there are no walls.
 */
export function reverbAxis(view: TimeView, width: number, share = 0.3, gap = 44): TimeAxis {
  if (view.early.length === 0 || view.spanS <= earlyWindow(view) * 1.5) {
    return linearAxis(view.spanS, width, gap);
  }
  const earlyS = earlyWindow(view);
  const split = width * share;
  const x = (s: number) =>
    s <= earlyS
      ? (Math.max(s, 0) / earlyS) * split
      : split + ((Math.min(s, view.spanS) - earlyS) / (view.spanS - earlyS)) * (width - split);
  const early = ticksOver(0, earlyS, niceStep(earlyS, Math.max(2, Math.floor(split / 56))), x);
  const late = ticksOver(
    earlyS,
    view.spanS,
    niceStep(view.spanS - earlyS, Math.max(2, Math.floor((width - split) / 64))),
    x,
  ).filter((tick) => tick.seconds > earlyS + 1e-9);
  return { x, split, earlyS, ticks: spaced([...early, ...late], width, gap) };
}

/**
 * ⛔ **One linear window over `spanS` seconds** — a delay's echoes, a reverb with no walls, an
 * instrument's note. Written once: the three were the same four lines.
 */
export function linearAxis(spanS: number, width: number, gap = 44): TimeAxis {
  const span = spanS > 0 ? spanS : 1;
  const x = (s: number) => (Math.min(Math.max(s, 0), span) / span) * width;
  const step = niceStep(span, Math.max(2, Math.floor(width / 64)));
  return {
    x,
    split: null,
    earlyS: 0,
    ticks: spaced(ticksOver(0, span, step, x), width, gap),
  };
}

/** ⛔ **A delay's time axis**: one linear window over the span. */
export function delayAxis(view: TimeView, width: number, gap = 44): TimeAxis {
  return linearAxis(view.spanS, width, gap);
}

/** The loudest of a set of bands, dB. */
function loudestOf(sets: readonly BandsView[]): number {
  let most = -Infinity;
  for (const set of sets) {
    for (const band of BANDS) for (const db of set[band]) if (db > most) most = db;
  }
  return most;
}

/**
 * ⛔ **The level axis a picture is drawn on** — its top the loudest moment rounded up to six
 * decibels, its foot [`RANGE_DB`] below. ⚠ The same for the early and late windows, so the
 * walls and the tail are read against one another.
 */
export function levelTop(view: TimeView): number {
  const loudest = Math.max(
    loudestOf(view.coarse),
    loudestOf(view.fine),
    ...view.early.map((tap) => tap.db),
    ...view.echoes.map((echo) => echo.db),
  );
  return Number.isFinite(loudest) ? Math.ceil(loudest / 6) * 6 : 0;
}

/** A level at `db` on a plot `height` tall whose top is `top`. */
export function yOf(db: number, top: number, height: number, pad = 0): number {
  const share = (top - db) / RANGE_DB;
  return pad + Math.min(Math.max(share, 0), 1) * (height - pad);
}

/**
 * ⛔ **A smooth curve through every point** — monotone cubic interpolation (Fritsch–Carlson),
 * written as the Bézier segments that follow the first point. ⚠ It passes through each measured
 * point and never rises above or falls below two neighbours between them, so the curve says
 * nothing the engine's bins do not: the smoothing is of the pen, never of the data.
 */
export function smoothThrough(points: readonly Point[]): string {
  const count = points.length;
  if (count < 2) return '';
  const at = (index: number): Point => points[index] ?? { x: 0, y: 0 };
  const run: number[] = [];
  const slope: number[] = [];
  for (let index = 0; index < count - 1; index += 1) {
    const dx = at(index + 1).x - at(index).x;
    run.push(dx);
    slope.push(dx === 0 ? 0 : (at(index + 1).y - at(index).y) / dx);
  }
  const rise = (index: number): number => slope[index] ?? 0;
  // ⚠ Each point's tangent: flat where the curve turns (a peak stays a peak), else the mean.
  const tangent: number[] = points.map((_, index) => {
    if (index === 0) return rise(0);
    if (index === count - 1) return rise(count - 2);
    return rise(index - 1) * rise(index) <= 0 ? 0 : (rise(index - 1) + rise(index)) / 2;
  });
  // ⛔ The limiter that keeps each span monotone: no overshoot between two points.
  for (let index = 0; index < count - 1; index += 1) {
    const here = rise(index);
    if (here === 0) {
      tangent[index] = 0;
      tangent[index + 1] = 0;
      continue;
    }
    const first = (tangent[index] ?? 0) / here;
    const second = (tangent[index + 1] ?? 0) / here;
    const size = first * first + second * second;
    if (size > 9) {
      const scale = 3 / Math.sqrt(size);
      tangent[index] = scale * first * here;
      tangent[index + 1] = scale * second * here;
    }
  }
  let out = '';
  for (let index = 0; index < count - 1; index += 1) {
    const from = at(index);
    const to = at(index + 1);
    const third = (run[index] ?? 0) / 3;
    const c1 = { x: from.x + third, y: from.y + (tangent[index] ?? 0) * third };
    const c2 = { x: to.x - third, y: to.y - (tangent[index + 1] ?? 0) * third };
    out += ` C${c1.x.toFixed(1)} ${c1.y.toFixed(1)} ${c2.x.toFixed(1)} ${c2.y.toFixed(1)} ${to.x.toFixed(1)} ${to.y.toFixed(1)}`;
  }
  return out;
}

/** A band's bins as points: each bin at its middle, at its level. */
function binPoints(
  values: readonly number[],
  from: number,
  to: number,
  x: (seconds: number) => number,
  top: number,
  height: number,
  pad: number,
): Point[] {
  const width = (to - from) / values.length;
  return values.map((db, at) => ({
    x: x(from + (at + 0.5) * width),
    y: yOf(db, top, height, pad),
  }));
}

/**
 * ⛔ **One band's energy as a filled shape** — each bin at its middle, a smooth curve through
 * them ([[smoothThrough]]), the foot of the plot closing it. `from` and `to` the seconds the bins
 * span; `x` the axis. Empty when the band never rises above the plot's foot.
 */
export function bandArea(
  values: readonly number[],
  from: number,
  to: number,
  x: (seconds: number) => number,
  top: number,
  height: number,
  pad = 0,
): string {
  if (values.length === 0 || values.every((db) => db <= top - RANGE_DB)) return '';
  const points = binPoints(values, from, to, x, top, height, pad);
  const first = points[0];
  const last = points[points.length - 1];
  if (first === undefined || last === undefined) return '';
  const foot = height.toFixed(1);
  return `M${x(from).toFixed(1)} ${foot} L${x(from).toFixed(1)} ${first.y.toFixed(1)} L${first.x.toFixed(1)} ${first.y.toFixed(1)}${smoothThrough(points)} L${x(to).toFixed(1)} ${last.y.toFixed(1)} L${x(to).toFixed(1)} ${foot} Z`;
}

/** The same band as a line along its top, for the stroke over its fill. */
export function bandLine(
  values: readonly number[],
  from: number,
  to: number,
  x: (seconds: number) => number,
  top: number,
  height: number,
  pad = 0,
): string {
  if (values.length === 0 || values.every((db) => db <= top - RANGE_DB)) return '';
  const points = binPoints(values, from, to, x, top, height, pad);
  const first = points[0];
  if (first === undefined) return '';
  return `M${first.x.toFixed(1)} ${first.y.toFixed(1)}${smoothThrough(points)}`;
}

/**
 * ⛔ **A decay read through a wider window, after its loudest bin** — each later bin the mean
 * of itself and `reach` bins either side, in decibels, nearer ones weighted more.
 *
 * ▶ A reverb's tail is noise-like: the energy in one short bin wobbles a few decibels around the
 * decay it is falling along, and how much it wobbles is set by how short the bin is — not by
 * anything the reverb does. Drawn bin by bin, the line shook. Read through a window `reach` bins
 * wider it is the same measurement of the same answer, steadier.
 *
 * ⚠ **Only after the loudest bin**, so the attack and the peak are drawn exactly as measured:
 * a wider window there would round the strike off and draw it lower than it is.
 *
 * ⛔ **In decibels, because a tail falls along a straight line in decibels.** The mean of the
 * decibels either side of a bin IS that line at the bin, so a steady fall is drawn exactly where
 * it was measured. A mean of ENERGIES stands above a falling line (the louder side outweighs the
 * quieter): it drew a short tail a decibel high — caught by this function's own test.
 */
export function steadied(values: readonly number[], reach: number): readonly number[] {
  if (reach <= 0 || values.length < 3) return values;
  const peak = values.indexOf(Math.max(...values));
  return values.map((db, at) => {
    if (at <= peak) return db;
    // ⚠ Never reaching back over the peak: the fall is steadied with the fall's own bins.
    const span = Math.min(reach, at - peak - 1, values.length - 1 - at);
    if (span <= 0) return db;
    let sum = 0;
    let weights = 0;
    for (let step = -span; step <= span; step += 1) {
      const weight = span + 1 - Math.abs(step);
      sum += (values[at + step] ?? db) * weight;
      weights += weight;
    }
    return sum / weights;
  });
}

/** The bins of `values` (spanning `from` to `to`) that fall within `start` to `end`, and their own span. */
export function binsWithin(
  values: readonly number[],
  from: number,
  to: number,
  start: number,
  end: number,
): { readonly values: readonly number[]; readonly from: number; readonly to: number } {
  const count = values.length;
  if (count === 0 || to <= from) return { values: [], from: start, to: start };
  const width = (to - from) / count;
  const first = Math.max(0, Math.floor((start - from) / width + 1e-9));
  const last = Math.min(count, Math.ceil((end - from) / width - 1e-9));
  return { values: values.slice(first, last), from: from + first * width, to: from + last * width };
}

/**
 * ⛔ **Two sides as one** — each bin's energy the mean of the left's and the right's, dB. A
 * reverb's tail is drawn once; its walls keep their sides.
 */
export function bothSides(sides: readonly BandsView[]): Readonly<Record<Band, readonly number[]>> {
  const mean = (band: Band): readonly number[] => {
    const left = sides[0]?.[band] ?? [];
    const right = sides[1]?.[band] ?? left;
    return left.map((db, at) => {
      const other = right[at] ?? db;
      return 10 * Math.log10((10 ** (db / 10) + 10 ** (other / 10)) / 2);
    });
  };
  return { low: mean('low'), mid: mean('mid'), high: mean('high') };
}

/**
 * ⛔ **The fall of one side's echoes** — a line through the tips of `side`'s stems, in time order,
 * so the feedback's decay reads as a shape. Empty with fewer than two echoes that reach anywhere.
 */
export function fallLine(drawn: readonly Stem[], side: number, half: number): string {
  const tips = fallTips(drawn, side, half);
  if (tips.length < 2) return '';
  return tips
    .map((tip, at) => `${at === 0 ? 'M' : 'L'}${tip.x.toFixed(1)} ${tip.y.toFixed(1)}`)
    .join(' ');
}

/** A side's echo tips in time order: where each echo reaches. */
function fallTips(drawn: readonly Stem[], side: number, half: number): Point[] {
  return drawn
    .filter((stem) => stem.side === side && stem.reach > 0.5)
    .sort((a, b) => a.x - b.x)
    .map((stem) => ({ x: stem.x, y: side === 0 ? half - stem.reach : half + stem.reach }));
}

/**
 * ⛔ **The fall of a side's echoes as a shape** — the wedge between its echoes' tips and the
 * centre line: the feedback's decay as an area, under the stems. ⚠ Only the echoes' own tips:
 * nothing is drawn before the first echo or after the last, and nothing for fewer than two.
 */
export function fallArea(drawn: readonly Stem[], side: number, half: number): string {
  const tips = fallTips(drawn, side, half);
  const first = tips[0];
  const last = tips[tips.length - 1];
  if (tips.length < 2 || first === undefined || last === undefined) return '';
  const edge = tips.map((tip) => `L${tip.x.toFixed(1)} ${tip.y.toFixed(1)}`).join(' ');
  return `M${first.x.toFixed(1)} ${half.toFixed(1)} ${edge} L${last.x.toFixed(1)} ${half.toFixed(1)} Z`;
}

/** ⛔ **An echo's stem, in its three bands** — each band's share of its height. */
export interface Stem {
  readonly x: number;
  readonly side: number;
  /** How far it reaches from the centre line, px. */
  readonly reach: number;
  /** Each band's part of the reach, low first (nearest the line). */
  readonly parts: Readonly<Record<Band, number>>;
  readonly echo: EchoView;
}

/**
 * ⛔⛔ **A delay's echoes as stems** — the left line's up from the centre, the right's down, each as
 * long as it is loud and split into its three bands by their energy, so an echo darkened by the
 * filter in the loop loses its top part.
 */
export function stems(view: TimeView, x: (seconds: number) => number, half: number): Stem[] {
  const top = levelTop(view);
  return view.echoes.map((echo) => {
    const reach = half - yOf(echo.db, top, half);
    // ⚠ `yOf` with no pad: a stem's reach is the whole half below its own top.
    const energies = BANDS.map((_, at) => 10 ** ((echo.bandsDb[at] ?? -200) / 10));
    const total = energies.reduce((sum, each) => sum + each, 0);
    const share = (at: number) => (total > 0 ? (energies[at] ?? 0) / total : 1 / 3);
    return {
      x: x(echo.atS),
      side: echo.side,
      reach,
      parts: { low: reach * share(0), mid: reach * share(1), high: reach * share(2) },
      echo,
    };
  });
}

/** A meter cell's height and the gap above it, px. */
export const METER_CELL = 4;
/** See [[METER_CELL]]. */
export const METER_GAP = 2;

/** How many cells a meter `height` tall holds, and how many of them `db` lights. */
export function meterCells(height: number, db: number | null): { count: number; lit: number } {
  const count = Math.max(1, Math.floor((height + METER_GAP) / (METER_CELL + METER_GAP)));
  const share = db === null || !Number.isFinite(db) ? 0 : Math.min(1, Math.max(0, (db + 60) / 60));
  // ⚠ Any sound at all lights the first cell: a quiet tail is not shown as silence.
  return { count, lit: share <= 0 ? 0 : Math.max(1, Math.round(share * count)) };
}

/**
 * ⛔ **Where a card's corner label stands**: the foot, unless the drawing ends there — then the
 * top. `endY` is where the drawing's last point is; a label over a line reads as neither.
 */
export function cornerY(endY: number, height: number): number {
  return endY > height * 0.55 ? 12 : height - 4;
}

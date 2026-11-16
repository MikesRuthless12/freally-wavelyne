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
  const fixed = Number.isInteger(seconds)
    ? seconds.toFixed(0)
    : seconds.toFixed(seconds < 10 ? 1 : 0);
  return `${fixed} s`;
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
function spaced(ticks: readonly { x: number; seconds: number }[], width: number, gap: number) {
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
 * ⛔ **One band's energy as a filled shape** — each bin at its middle, the foot of the plot
 * closing it. `from` and `to` the seconds the bins span; `x` the axis. Empty when the band never
 * rises above the plot's foot.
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
  const width = (to - from) / values.length;
  const points = values.map((db, at) => ({
    x: x(from + (at + 0.5) * width),
    y: yOf(db, top, height, pad),
  }));
  const first = points[0];
  const last = points[points.length - 1];
  if (first === undefined || last === undefined) return '';
  const line = points.map((point) => `L${point.x.toFixed(1)} ${point.y.toFixed(1)}`).join(' ');
  return `M${x(from).toFixed(1)} ${height.toFixed(1)} L${x(from).toFixed(1)} ${first.y.toFixed(1)} ${line} L${x(to).toFixed(1)} ${last.y.toFixed(1)} L${x(to).toFixed(1)} ${height.toFixed(1)} Z`;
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
  const width = (to - from) / values.length;
  return values
    .map((db, at) => {
      const px = x(from + (at + 0.5) * width).toFixed(1);
      return `${at === 0 ? 'M' : 'L'}${px} ${yOf(db, top, height, pad).toFixed(1)}`;
    })
    .join(' ');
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
  const tips = drawn
    .filter((stem) => stem.side === side && stem.reach > 0.5)
    .sort((a, b) => a.x - b.x)
    .map((stem) => ({ x: stem.x, y: side === 0 ? half - stem.reach : half + stem.reach }));
  if (tips.length < 2) return '';
  return tips
    .map((tip, at) => `${at === 0 ? 'M' : 'L'}${tip.x.toFixed(1)} ${tip.y.toFixed(1)}`)
    .join(' ');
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

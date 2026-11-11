/**
 * Bars, beats and the snap grid — **tick arithmetic, and no tempo anywhere in
 * it.**
 *
 * ⛔ **This is not a second copy of `wavelyne_project::timeline`.** That module
 * answers *how many seconds is this tick*, which needs the tempo map. This one
 * answers *which bar is this tick*, which needs only the time-signature map: a
 * bar is `numerator × (4 / denominator) × ppq` ticks whatever the tempo is
 * doing. Two different questions, two different inputs, no overlap to drift.
 *
 * ⚠ **It is on the front end because the ruler redraws sixty times a second.**
 * Every bar line and every grid line on screen is one of these calls, and a
 * round trip per line is not a slow ruler, it is no ruler. Seconds, which do
 * need the tempo map, are computed once in Rust and arrive with the view.
 */

import type { TimeSigMark } from '../bindings/TimeSigMark';

/**
 * What a time signature is worth, when a project carries none at all — and
 * what the piano roll snaps against, because a pattern has no metre of its own.
 */
export const FOUR_FOUR: TimeSigMark = { tick: 0, numerator: 4, denominator: 4 };

/** The signature in force at a tick. */
export function signatureAt(tick: number, map: readonly TimeSigMark[]): TimeSigMark {
  let found = map.length > 0 ? map[0] : undefined;
  for (const mark of map) {
    if (Number(mark.tick) > tick) break;
    found = mark;
  }
  return found ?? FOUR_FOUR;
}

/**
 * How many ticks one bar of a signature lasts.
 *
 * ⚠ Guarded against a zero numerator or denominator, both of which a project
 * file can carry: a bar of zero ticks is a `for` loop that never advances, and
 * the ruler would hang the window rather than draw wrongly.
 */
export function ticksPerBar(signature: TimeSigMark, ppq: number): number {
  const numerator = Math.max(1, signature.numerator);
  const denominator = Math.max(1, signature.denominator);
  return Math.max(1, Math.round((ppq * 4 * numerator) / denominator));
}

/** How many ticks one beat of a signature lasts. */
export function ticksPerBeat(signature: TimeSigMark, ppq: number): number {
  return Math.max(1, Math.round((ppq * 4) / Math.max(1, signature.denominator)));
}

/** Where a bar starts, and which bar it is. */
export interface BarLine {
  /** The tick it falls on. */
  readonly tick: number;
  /** ⚠ Counted **from one**. Bar 0 is an off-by-one waiting to reach a ruler. */
  readonly bar: number;
}

/**
 * ⛔ **Every bar line between two ticks**, walking the signature map.
 *
 * ⚠ **Bounded by `limit`, and that is not a nicety.** The number of bars in a
 * window is `span / ticksPerBar`, and at the smallest zoom over a two-hour
 * project that is thousands — most of them a pixel apart, none of them
 * readable. Past the bound the caller draws a coarser grid. Without it, a zoom
 * gesture that produced a tiny pixels-per-tick would try to push a hundred
 * thousand lines through a canvas in one frame.
 */
export function barsBetween(
  from: number,
  to: number,
  ppq: number,
  map: readonly TimeSigMark[],
  limit = 4096,
): BarLine[] {
  const lines: BarLine[] = [];
  if (to <= from || ppq <= 0) return lines;

  // ⚠ The walk starts at tick zero rather than at `from`, because "which bar is
  // this" is only answerable by counting from the beginning through every
  // signature change. It skips forward in whole bars, so a window two hours in
  // costs arithmetic rather than iteration.
  let tick = 0;
  let bar = 1;
  let at = 0;

  while (tick < to && lines.length < limit) {
    const signature = map[at] ?? FOUR_FOUR;
    const next = map[at + 1];
    const spanEnd = next === undefined ? to : Math.min(Number(next.tick), to);
    const perBar = ticksPerBar(signature, ppq);

    if (tick < from) {
      // Skip whole bars up to the window in one step.
      const skip = Math.floor((Math.min(from, spanEnd) - tick) / perBar);
      if (skip > 0) {
        tick += skip * perBar;
        bar += skip;
      }
    }

    while (tick < spanEnd && lines.length < limit) {
      if (tick >= from) lines.push({ tick, bar });
      tick += perBar;
      bar += 1;
    }

    if (next !== undefined && tick >= Number(next.tick)) {
      at += 1;
      // ⚠ A signature change that does not fall on a bar line starts a new bar
      // where it lands, which is what every DAW does and what a producer means
      // by putting a 7/8 bar in the middle of a 4/4 section.
      tick = Math.max(tick, Number(next.tick));
    } else if (next !== undefined && spanEnd === Number(next.tick)) {
      at += 1;
      tick = Number(next.tick);
    } else if (next === undefined) {
      break;
    }
  }
  return lines;
}

/** Which bar and beat a tick falls on, both counted from one. */
export function barBeatAt(
  tick: number,
  ppq: number,
  map: readonly TimeSigMark[],
): { bar: number; beat: number } {
  if (ppq <= 0 || tick < 0) return { bar: 1, beat: 1 };
  let at = 0;
  let cursor = 0;
  let bar = 1;

  while (at < map.length) {
    const signature = map[at] ?? FOUR_FOUR;
    const next = map[at + 1];
    const end = next === undefined ? Number.MAX_SAFE_INTEGER : Number(next.tick);
    const perBar = ticksPerBar(signature, ppq);

    if (tick < end) {
      const into = tick - cursor;
      const bars = Math.floor(into / perBar);
      const remainder = into - bars * perBar;
      const perBeat = ticksPerBeat(signature, ppq);
      return { bar: bar + bars, beat: Math.floor(remainder / perBeat) + 1 };
    }
    const bars = Math.ceil((end - cursor) / perBar);
    bar += bars;
    cursor += bars * perBar;
    at += 1;
  }
  const perBar = ticksPerBar(FOUR_FOUR, ppq);
  const bars = Math.floor(Math.max(0, tick - cursor) / perBar);
  const perBeat = ticksPerBeat(FOUR_FOUR, ppq);
  return {
    bar: bar + bars,
    beat: Math.floor((Math.max(0, tick - cursor) - bars * perBar) / perBeat) + 1,
  };
}

/**
 * ⛔ **The snap grid.**
 *
 * ⚠ *Adaptive* is the one that matters and the one every producer leaves on: it
 * follows the zoom, so the grid is always the finest division that is still
 * further apart than [`ADAPTIVE_MIN_PIXELS`] on screen. A fixed 1/16 grid is
 * useless zoomed out (every drag lands on a division you cannot see) and
 * useless zoomed in (the grid is coarser than the edit).
 */
export const SNAP_MODES = [
  'adaptive',
  'bar',
  'half',
  'quarter',
  'eighth',
  'sixteenth',
  'triplet',
  // ⛔ TASK-437S, FL Studio's finer snaps by function: a thirty-second, and the sixth of a step
  // (a sixteenth in six); and *events* — the other clips' edges (`state/arrangement.ts`'s
  // `snapTick`), which counts as the adaptive grid wherever a regular step is wanted. ⚠ One
  // table for the arrangement and the roll; appended, so a saved token keeps its meaning.
  'thirtysecond',
  'sixthStep',
  'events',
  'off',
] as const;

export type SnapMode = (typeof SNAP_MODES)[number];

/**
 * How far apart two grid lines must be on screen before the adaptive grid will
 * use that division.
 *
 * ⚠ Below about this, two lines are indistinguishable and snapping to one of
 * them is a coin toss the producer cannot see the result of until playback.
 */
export const ADAPTIVE_MIN_PIXELS = 12;

/** How many ticks one snap division is, at a zoom and a signature. */
export function snapTicks(
  mode: SnapMode,
  signature: TimeSigMark,
  ppq: number,
  pixelsPerTick: number,
): number {
  const bar = ticksPerBar(signature, ppq);
  const beat = ticksPerBeat(signature, ppq);
  switch (mode) {
    case 'off':
      return 0;
    case 'bar':
      return bar;
    case 'half':
      return Math.max(1, Math.round(beat * 2));
    case 'quarter':
      return beat;
    case 'eighth':
      return Math.max(1, Math.round(beat / 2));
    case 'sixteenth':
      return Math.max(1, Math.round(beat / 4));
    case 'triplet':
      return Math.max(1, Math.round(beat / 3));
    case 'thirtysecond':
      return Math.max(1, Math.round(beat / 8));
    case 'sixthStep':
      return Math.max(1, Math.round(beat / 24));
    case 'events':
    case 'adaptive':
    default: {
      // ⚠ Coarsest first: the loop takes the FIRST division that is still wide
      // enough, which is the finest one that is legible — the divisions are
      // walked from coarse to fine and the last passing one wins.
      const candidates = [bar, beat * 2, beat, beat / 2, beat / 4, beat / 8];
      let chosen = bar;
      for (const candidate of candidates) {
        if (candidate * pixelsPerTick >= ADAPTIVE_MIN_PIXELS) chosen = candidate;
      }
      return Math.max(1, Math.round(chosen));
    }
  }
}

/** A tick, moved to the nearest grid line. ⚠ `grid` of zero snaps nothing. */
export function snapTo(tick: number, grid: number): number {
  if (grid <= 0) return Math.max(0, Math.round(tick));
  return Math.max(0, Math.round(tick / grid) * grid);
}

/**
 * ⛔ **A tick snapped to a grid counted from `from`, not from zero.**
 *
 * ⛔ **A bar line in a 6/8 section is counted from where the 6/8 STARTS.**
 * Snapping to a multiple of the grid from tick 0 only agrees with the ruler while
 * every signature divides the distance to the change — and 4/4 to 6/8 at bar 33
 * does not, so a producer saw bar lines drawn in one place and clips land between
 * them. The ruler gets its bars from Rust, which counts them properly.
 *
 * ⚠ Here rather than written out twice: the store snaps the committed tick and
 * the canvas snaps the preview, and the two agreeing by construction is the
 * point — two matching formulas is one edit away from not matching.
 */
export function snapWithin(tick: number, grid: number, from: number): number {
  if (tick <= from) return from;
  return from + snapTo(tick - from, grid);
}

/** A tick, moved to the grid line at or before it. */
export function snapDown(tick: number, grid: number): number {
  if (grid <= 0) return Math.max(0, Math.round(tick));
  return Math.max(0, Math.floor(tick / grid) * grid);
}

/**
 * A duration in seconds, as `m:ss.t`.
 *
 * ⚠ The seconds themselves come from Rust, over the tempo map. This only
 * formats them — see the module comment for why the conversion is not here.
 */
export function formatSeconds(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00.0';
  const whole = Math.floor(seconds);
  const minutes = Math.floor(whole / 60);
  const rest = whole % 60;
  const tenths = Math.floor((seconds - whole) * 10);
  return `${minutes}:${String(rest).padStart(2, '0')}.${tenths}`;
}

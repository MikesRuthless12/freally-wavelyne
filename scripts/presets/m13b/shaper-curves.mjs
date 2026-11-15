/**
 * ⛔⛔ **Wavelyne Shaper's curves, drawn here in its own block format** — the JSON its
 * `load_state` reads (`crates/wavelyne-dsp/src/devices/shaper/state.rs`, version 1), so the gate
 * renders exactly what a user loads.
 *
 * A curve is up to 64 points across one cycle (`x` 0 → 1, `y` 0 → 1); each segment is shaped by
 * the point it runs to (`curve.rs`): a bow by its tension (`curve`), an S (`sCurve`), a hold then
 * a jump (`hold`), a power law (`power`), stairs (`stairs`, `smoothStairs`), a pulse train
 * (`pulse`), cosine swells (`wave`) or a half-sine arc (`halfSine`). Two points at one `x` are a
 * jump; three are refused. ⛔ This file refuses everything the device would (`Curve::from_points`)
 * before a preset is written, so a library never ships a block its device turns away.
 *
 * Every shape here is a few points of ours, drawn for a job — none is anybody else's curve.
 */

/** The kinds' ids, in the device's block order (`controls::KIND_IDS`). */
export const KINDS = [
  'volume',
  'pan',
  'width',
  'filter',
  'time',
  'noise',
  'crush',
  'drive',
  'pitch',
  'comb',
  'reverb',
];
/** The most points one curve holds (`curve::MAX_POINTS`). */
const MAX_POINTS = 64;

/** ⛔ One point: where, how high, and how the segment ending here runs. */
export const P = (x, y, segment = 'curve', tension = 0) => ({ x, y, tension, segment });
/** A held segment: the level before held, then a jump to `y` at `x`. */
export const H = (x, y) => P(x, y, 'hold');

const SEGMENTS = new Set([
  'curve',
  'sCurve',
  'hold',
  'power',
  'stairs',
  'smoothStairs',
  'pulse',
  'wave',
  'halfSine',
]);

/** ⛔ **The device's own refusals** (`Curve::from_points`), as a list of what is wrong. */
export function faultsOf(points) {
  const faults = [];
  if (points.length === 0 || points.length > MAX_POINTS) faults.push(`${points.length} points`);
  points.forEach((p, i) => {
    for (const [what, v, lo, hi] of [
      ['x', p.x, 0, 1],
      ['y', p.y, 0, 1],
      ['tension', p.tension, -1, 1],
    ])
      if (!Number.isFinite(v) || v < lo || v > hi) faults.push(`point ${i}: ${what} ${v}`);
    if (!SEGMENTS.has(p.segment)) faults.push(`point ${i}: segment ${p.segment}`);
    if (i > 0 && p.x < points[i - 1].x) faults.push(`point ${i}: x falls`);
    if (i > 1 && points[i - 2].x === p.x) faults.push(`point ${i}: three points at one x`);
  });
  return faults;
}

/** A number as the block writes it: four places is far finer than any table cell. */
const tidy = (v) => Math.round(v * 1e4) / 1e4;

/** A curve, checked, its numbers tidied. */
export function curve(points) {
  const tidied = points.map((p) => ({
    ...p,
    x: tidy(p.x),
    y: tidy(p.y),
    tension: tidy(p.tension),
  }));
  const faults = faultsOf(tidied);
  if (faults.length > 0) throw new Error(`a curve the Shaper would refuse: ${faults.join('; ')}`);
  return tidied;
}

/**
 * ⛔⛔ **A state block**: `curves` maps a kind's id to its lanes — `{ a, b }`, each one curve
 * (every band plays it) or a list of up to three (low, mid, high; `null` plays the band below's);
 * `order`, when given, is the chain first to last. Bytes, ready for `row`'s `base64`.
 */
export function block({ curves = {}, order = null } = {}) {
  const lanes = (held) => {
    if (held === undefined || held === null) return [];
    const bands = Array.isArray(held) && Array.isArray(held[0] ?? null) ? held : [held];
    if (bands.length > 3) throw new Error('a lane has three bands at most');
    return bands.map((points) => (points ? { points: curve(points) } : null));
  };
  const json = { version: 1 };
  if (order) {
    if (new Set(order).size !== order.length || order.some((k) => !KINDS.includes(k)))
      throw new Error(`an order the Shaper would refuse: ${order}`);
    json.order = order;
  }
  json.curves = {};
  for (const [kind, { a, b }] of Object.entries(curves)) {
    if (!KINDS.includes(kind)) throw new Error(`no kind ${kind}`);
    json.curves[kind] = { a: lanes(a), b: lanes(b) };
  }
  return Buffer.from(JSON.stringify(json), 'utf8');
}

// ─────────────────────────────────────────────────────────────────────────────
// The shapes — each a few points of ours
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ **A step pattern as a held curve**: `pattern` a string of steps (`x` open, `-` closed, a
 * digit 1–9 a level of that many tenths), each open step held for `duty` of its step; runs of
 * open steps at full duty merge into one. A gate, a chop, a rhythm of levels.
 */
export function steps(pattern, duty = 1, floor = 0) {
  const cells = [...pattern].map((c) => {
    if (c === 'x') return 1;
    if (c === '-') return floor;
    const n = Number(c);
    if (!Number.isInteger(n)) throw new Error(`a step pattern's cell ${c}`);
    return n / 10;
  });
  const n = cells.length;
  // Breakpoints of a level held from each x to the next.
  const breaks = [];
  cells.forEach((level, k) => {
    const start = k / n;
    const open = level > floor;
    if (open && duty < 1) {
      breaks.push([start, level], [start + duty / n, floor]);
    } else {
      breaks.push([start, level]);
    }
  });
  // Merge equal neighbours.
  const merged = breaks.filter((b, i) => i === 0 || b[1] !== breaks[i - 1][1]);
  const points = merged.map(([x, y]) => H(x, y));
  // ⚠ The last level held to the cycle's end (no jump there: the next cycle starts its own).
  if (points[points.length - 1].x < 1) points.push(H(1, merged[merged.length - 1][1]));
  return points;
}

/** ⛔ A pump: down to `floor` on the beat, back by `back` of the cycle along a bow of `bend`. */
export const pump = (back = 0.5, bend = -0.6, floor = 0) =>
  back >= 1
    ? [P(0, floor), P(1, 1, 'curve', bend)]
    : [P(0, floor), P(back, 1, 'curve', bend), P(1, 1)];

/** A pump that keeps the hit's first instant (`keep` of the cycle), then ducks. */
export const clickPump = (keep = 0.03, back = 0.5, bend = -0.5, floor = 0) => [
  P(0, 1),
  P(keep, 1),
  P(keep, floor),
  P(back, 1, 'curve', bend),
  P(1, 1),
];

/** `count` pumps in one cycle (a pump on every beat of a bar, say). */
export function pumps(count, back = 0.5, bend = -0.6, floor = 0) {
  const points = [];
  for (let k = 0; k < count; k += 1) {
    const at = k / count;
    points.push(P(at, floor), P(at + back / count, 1, 'curve', bend));
  }
  points.push(P(1, 1));
  return points;
}

/** A sine-like swing between `low` and `high`, starting in the middle and rising. */
export const sine = (low = 0, high = 1) => {
  const mid = (low + high) / 2;
  return [P(0, mid), P(0.25, high, 'sCurve'), P(0.75, low, 'sCurve'), P(1, mid, 'sCurve')];
};
/** A swell and fall: `low` at the ends, `high` in the middle, eased. */
export const swell = (low = 0, high = 1) => [
  P(0, low),
  P(0.5, high, 'sCurve'),
  P(1, low, 'sCurve'),
];
/** A triangle: `low` at the ends, `high` in the middle, straight. */
export const triangle = (low = 0, high = 1) => [P(0, low), P(0.5, high), P(1, low)];
/** A ramp from `from` to `to` along a bow of `bend`. */
export const ramp = (from, to, bend = 0) => [P(0, from), P(1, to, 'curve', bend)];
/** A ramp along a power law (`tension` −1 → 1 is a power ⅛ → 8). */
export const powerRamp = (from, to, tension) => [P(0, from), P(1, to, 'power', tension)];
/** A square: `high` for the first `duty` of the cycle, `low` after. */
export const square = (low = 0, high = 1, duty = 0.5) => [H(0, high), H(duty, low), H(1, high)];
/** Stairs from `from` to `to` in `count` steps (2 → 16). */
export const stairs = (from, to, count, smooth = false) => [
  P(0, from),
  P(1, to, smooth ? 'smoothStairs' : 'stairs', ((count - 2) / 14) * 2 - 1),
];
/** `count` cosine swells (1 → 8) from `from` to `to`. */
export const waves = (from, to, count) => [P(0, from), P(1, to, 'wave', ((count - 1) / 7) * 2 - 1)];
/** A level line. */
export const flat = (y) => [P(0, y), P(1, y)];
/** A random walk of `count` points between `low` and `high`, eased between them (seeded). */
export function wander(next, count, low = 0, high = 1, segment = 'sCurve') {
  const points = [P(0, low + (high - low) * next())];
  for (let k = 1; k < count; k += 1)
    points.push(P(k / count, low + (high - low) * next(), segment));
  points.push(P(1, points[0].y, segment));
  return points;
}
/** Random held levels, `count` of them across the cycle (seeded): a sample-and-hold. */
export function held(next, count, low = 0, high = 1) {
  const points = [];
  for (let k = 0; k < count; k += 1) points.push(H(k / count, low + (high - low) * next()));
  points.push(H(1, points[0].y));
  return points;
}

// The time shaper's shapes, for its range the cycle (`shapes.rs`): the top reads now, the bottom
// reads a whole range back.

/** ⛔ A tape stop across the cycle: the read falls behind as x²/2 and stops on the cycle's end. */
export const tapeStop = () => [P(0, 1), P(1, 0.5, 'power', 1 / 3)];
/** A tape-style slow-down to `speed` across the cycle, catching up at its end. */
export const slowDown = (speed) => [P(0, 1), P(1, speed)];
/** A stutter: the cycle's first `1/slices` played `slices` times. */
export const stutter = (slices) => [P(0, 1), P(1, 0, 'stairs', ((slices - 2) / 14) * 2 - 1)];
/** Backwards for the second half: the first half reversed. */
export const backwards = () => [P(0, 1), P(0.5, 1), P(1, 0)];
/** Played straight, then stopped dead for the last `share` of the cycle (a tape stop at its end). */
export const stopAtEnd = (share = 0.25) => [
  P(0, 1),
  P(1 - share, 1),
  P(1, 1 - share / 2, 'power', 1 / 3),
];

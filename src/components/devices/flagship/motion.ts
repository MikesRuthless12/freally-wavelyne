/**
 * ⛔⛔ **THE MODULATION BLOCK'S ARITHMETIC, WITH NO REACT IN IT** — TASK-654: the rhythm's
 * pattern, the sixteen steps and the drawn cycle that Wavelyne Phaser and Wavelyne Filter share
 * (`wavelyne_dsp::devices::motion`, read by the device's `load_state`), as their faces read and
 * edit them.
 *
 * ⛔ **Each read here is the engine's own rule**, so the face draws what the device plays:
 * - an empty pattern fires every slot; a slot past what was drawn repeats the drawing;
 * - the slots run a bar's worth of the grid times the bars, at most [[MAX_SLOTS]];
 * - empty steps are the default stair ([[DEFAULT_STEPS]]); past the drawn ones, the drawing
 *   repeats;
 * - an empty drawn cycle is a sine; a drawn one is its points joined by each one's law, bent by
 *   the crate's one curve model (`envelopes/shape.ts`' `bent`, the runtime's `contour::bent`).
 *
 * ⚠ The limits are the engine's (`MotionState::is_sound`): the backend refuses a block past them
 * whole, so an edit here never builds one.
 */

import { bent } from '../envelopes/shape';

/** ⛔ The most slots a pattern holds (eight bars of sixteenths): `motion::MAX_SLOTS`. */
export const MAX_SLOTS = 128;
/** ⛔ The most steps: `motion::MAX_STEPS`. */
export const MAX_STEPS = 16;
/** ⛔ The most drawn points: `motion::MAX_POINTS`. */
export const MAX_POINTS = 32;

/**
 * ⛔ The stair the steps play before any is drawn — `motion::DEFAULT_STEPS`, value for value
 * (pinned by `motion.test.ts`).
 */
export const DEFAULT_STEPS: readonly number[] = [
  -1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0, 0.75, 0.5, 0.25, 0.0, -0.25, -0.5, -0.75,
];

/** ⛔ A grid step in quarter notes, by the Grid selector's index — `motion::GRID_BEATS`. */
export const GRID_BEATS: readonly number[] = [1, 0.5, 0.25, 0.125, 1 / 3, 1 / 6];

/** How a drawn segment bends on its way to its point — `motion::Law`, as its JSON names it. */
export const LAWS = [
  'linear',
  'sine',
  'exponential',
  'symmetrical',
  'reverseExponential',
  'step',
] as const;
export type Law = (typeof LAWS)[number];

export interface MotionStep {
  /** `-1 ..= 1`. */
  readonly value: number;
  /** ⛔ A fresh seeded value each pass. */
  readonly random?: boolean;
}

export interface DrawnPoint {
  /** Where in the cycle, `0 ..< 1`. */
  readonly x: number;
  /** How high, `-1 ..= 1`. */
  readonly y: number;
  /** How the segment arriving here bends. */
  readonly law?: Law;
}

/** ⛔ The device's block, every field optional — `{}` is the defaults it plays. */
export interface MotionBlock {
  readonly pattern?: readonly boolean[];
  readonly steps?: readonly MotionStep[];
  readonly drawn?: readonly DrawnPoint[];
}

/** `value` held to `low ..= high`. */
function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value));
}

/**
 * ⛔ **How many slots the pattern runs**: a bar's worth of the grid (in quarter notes, from the
 * meter) times the bars, at most [[MAX_SLOTS]] — `Motion::fires`.
 */
export function slotCount(grid: number, bars: number, beatsPerBar = 4, beatUnit = 4): number {
  const quarters = beatUnit > 0 ? (Math.max(1, beatsPerBar) * 4) / beatUnit : 4;
  const beats = Math.max(GRID_BEATS[grid] ?? 0.5, 1 / 64);
  const perBar = Math.max(1, Math.round(quarters / beats));
  return Math.min(perBar * Math.max(1, Math.round(bars)), MAX_SLOTS);
}

/** ⛔ Whether slot `at` fires: empty fires every one; past the drawing, the drawing repeats. */
export function fires(block: MotionBlock, at: number): boolean {
  const pattern = block.pattern ?? [];
  if (pattern.length === 0) return true;
  return pattern[at % pattern.length] ?? true;
}

/** ⛔ The pattern with slot `at` switched, written out over all `count` slots. */
export function withSlot(block: MotionBlock, count: number, at: number): MotionBlock {
  const pattern = Array.from({ length: Math.min(count, MAX_SLOTS) }, (_, slot) =>
    slot === at ? !fires(block, slot) : fires(block, slot),
  );
  return { ...block, pattern };
}

/** ⛔ The step at `at`: drawn, or the default stair — `Motion::step_at`. */
export function stepAt(block: MotionBlock, at: number): MotionStep {
  const steps = block.steps ?? [];
  if (steps.length === 0) return { value: DEFAULT_STEPS[at % MAX_STEPS] ?? 0, random: false };
  return steps[at % steps.length] ?? { value: 0 };
}

/** ⛔ Every one of the sixteen steps written out, step `at` changed by `edit`. */
export function withStep(
  block: MotionBlock,
  at: number,
  edit: (step: MotionStep) => MotionStep,
): MotionBlock {
  const steps = Array.from({ length: MAX_STEPS }, (_, index) => {
    const step = stepAt(block, index);
    const next = index === at ? edit(step) : step;
    return { value: clamp(next.value, -1, 1), random: next.random === true };
  });
  return { ...block, steps };
}

/** The bend each law takes — `Motion::drawn_value`'s table. */
function bendOf(law: Law | undefined): { bend: 'tension' | 'sCurve' | 'step'; tension: number } {
  switch (law) {
    case 'sine':
      return { bend: 'sCurve', tension: 1 };
    case 'symmetrical':
      return { bend: 'sCurve', tension: 0 };
    case 'exponential':
      return { bend: 'tension', tension: 0.6 };
    case 'reverseExponential':
      return { bend: 'tension', tension: -0.6 };
    case 'step':
      return { bend: 'step', tension: 0 };
    case 'linear':
    case undefined:
    default:
      return { bend: 'tension', tension: 0 };
  }
}

/** ⛔ **The drawn cycle at `turns`** (`0 ..< 1`) — `Motion::drawn_value`. */
export function drawnAt(block: MotionBlock, turns: number): number {
  const points = block.drawn ?? [];
  if (points.length === 0) return Math.sin(2 * Math.PI * turns);
  const only = points[0];
  if (points.length === 1 || only === undefined) return only?.y ?? 0;
  let index = points.length - 1;
  points.forEach((point, at) => {
    if (point.x <= turns) index = at;
  });
  const start = points[index] ?? only;
  const next = index + 1 < points.length ? points[index + 1] : undefined;
  const end = next ?? only;
  const length = next !== undefined ? next.x - start.x : 1 - start.x + only.x;
  const travelled = turns >= start.x ? turns - start.x : turns + 1 - start.x;
  const x = length > 0 ? clamp(travelled / length, 0, 1) : 1;
  return start.y + (end.y - start.y) * bent(bendOf(end.law), x);
}

/** ⛔ The cycle a producer starts drawing from: the sine the empty block plays, as four points. */
export const STARTING_POINTS: readonly DrawnPoint[] = [
  { x: 0, y: 0, law: 'linear' },
  { x: 0.25, y: 1, law: 'sine' },
  { x: 0.5, y: 0, law: 'sine' },
  { x: 0.75, y: -1, law: 'sine' },
];

/** The points as drawn, or the starting four when none are. */
export function pointsOf(block: MotionBlock): readonly DrawnPoint[] {
  const drawn = block.drawn ?? [];
  return drawn.length > 0 ? drawn : STARTING_POINTS;
}

/** The narrowest gap kept between two points' places, so their order never ties. */
const GAP = 1 / 256;

/**
 * ⛔ **Point `at` moved** to `x`, `y` — kept between its neighbours (the engine refuses points out
 * of order) and inside the cycle.
 */
export function withPointMoved(block: MotionBlock, at: number, x: number, y: number): MotionBlock {
  const points = [...pointsOf(block)];
  const before = points[at - 1];
  const after = points[at + 1];
  const low = before === undefined ? 0 : before.x + GAP;
  const high = after === undefined ? 1 - GAP : after.x - GAP;
  const point = points[at];
  if (point === undefined || low > high) return { ...block, drawn: points };
  points[at] = { ...point, x: clamp(x, low, high), y: clamp(y, -1, 1) };
  return { ...block, drawn: points };
}

/** ⛔ A point added at `x`, `y` (in order), or `null` when the cycle is full or the place taken. */
export function withPointAdded(block: MotionBlock, x: number, y: number): MotionBlock | null {
  const points = [...pointsOf(block)];
  if (points.length >= MAX_POINTS) return null;
  const place = clamp(x, 0, 1 - GAP);
  if (points.some((point) => Math.abs(point.x - place) < GAP)) return null;
  const point: DrawnPoint = { x: place, y: clamp(y, -1, 1), law: 'linear' };
  const drawn = [...points, point].sort((a, b) => a.x - b.x);
  return { ...block, drawn };
}

/** ⛔ Point `at` taken away, or `null` for the last one (a cycle needs a point). */
export function withPointRemoved(block: MotionBlock, at: number): MotionBlock | null {
  const points = pointsOf(block);
  if (points.length <= 1) return null;
  return { ...block, drawn: points.filter((_, index) => index !== at) };
}

/** Point `at` with its arriving segment bent by `law`. */
export function withPointLaw(block: MotionBlock, at: number, law: Law): MotionBlock {
  const points = pointsOf(block).map((point, index) => (index === at ? { ...point, law } : point));
  return { ...block, drawn: points };
}

/** ⛔ Where a new point goes from the keyboard: the middle of the widest gap, on the curve. */
export function widestGap(block: MotionBlock): { x: number; y: number } {
  const points = pointsOf(block);
  let best = { x: 0.5, width: -1 };
  points.forEach((point, at) => {
    const next = points[at + 1];
    const end = next === undefined ? 1 + (points[0]?.x ?? 0) : next.x;
    const width = end - point.x;
    if (width > best.width) best = { x: (point.x + width / 2) % 1, width };
  });
  return { x: best.x, y: drawnAt({ drawn: points }, best.x) };
}

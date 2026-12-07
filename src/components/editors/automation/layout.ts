/**
 * ⛔ **The automation lane's geometry and its four tools** — TASK-058, FR-021.
 *
 * ⛔ **No React, no canvas, no store.** Every rule is arithmetic over its
 * arguments, so each is assertable without mounting anything — and each is a
 * place where a drawn curve ends up somewhere other than where it was drawn.
 */

import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import { tickToX } from '../pianoroll/layout';

/** How close a press must be to a point to grab it, in pixels. */
export const GRAB = 7;

/** What a pointer does on an automation lane. ⚠ FR-021 names all four. */
export type AutoTool = 'draw' | 'pencil' | 'line' | 'curve';

/** Where the lane is showing, horizontally. */
export interface AutoLayout {
  /** The leftmost tick drawn. */
  readonly scrollTicks: number;
  /**
   * ⛔ **How wide one tick is, in pixels — the ROLL's number.**
   *
   * ⚠ It was `shownTicks` and the panel set it to the whole clip, which is
   * what made the lane disagree with the notes above it. See [[tickToX]].
   */
  readonly pixelsPerTick: number;
  /** How wide it is, in CSS pixels. */
  readonly width: number;
  /** How tall it is. */
  readonly height: number;
}

/**
 * ⛔ **Where a tick lands, and which tick sits under a pixel — the ROLL's
 * answers, re-exported rather than wrapped.**
 *
 * ⛔ **A lane under a piano roll shares its timeline or it is lying.** This
 * used to divide by the lane's own `shownTicks`, and the panel hardcoded that
 * to the whole clip — so the moment a producer scrolled or zoomed the roll, the
 * curve stopped lining up with the notes it belongs under. Build Philosophy §5:
 * one function answers *where is tick T on this editor's timeline*, and it is
 * the roll's. Found by the Phase Gate 5 review.
 */
export { tickToX, xToTick } from '../pianoroll/layout';

/**
 * ⛔⛔ **Where the open clip sits: what turns a SOURCE tick into a TIMELINE
 * one** — CRA3.
 *
 * ▶ The roll draws in ticks from the start of the clip's PATTERN; a track's
 * automation lives in ticks from the start of the SONG. The panel drew and
 * committed lane points on the roll's axis as they were, so a clip at bar 9 put
 * the point a producer drew over it at bar 1.
 */
export interface ClipPlace {
  /** Where the clip starts on the timeline. */
  readonly clipStartTick: number;
  /** Where the clip's window over its source begins. */
  readonly windowStartTick: number;
}

/** A timeline tick, on the roll's source axis. ⚠ May be negative: off-left. */
export function sourceTick(tick: number, place: ClipPlace): number {
  return tick - place.clipStartTick + place.windowStartTick;
}

/**
 * A source-axis tick, on the timeline. ⚠ May be negative — before the song
 * starts; [[onTimeline]] decides what a stroke there leaves.
 */
export function timelineTick(tick: number, place: ClipPlace): number {
  return Math.round(tick - place.windowStartTick + place.clipStartTick);
}

/** A lane's points as the roll's axis draws them. */
export function onSourceAxis(
  points: readonly AutomationPoint[],
  place: ClipPlace,
): AutomationPoint[] {
  return points.map((point) => ({ ...point, tick: sourceTick(point.tick, place) }));
}

/**
 * ⛔⛔ **Points drawn on the roll's axis, as the track stores them** — one per
 * tick, and none before the song.
 *
 * ▶ Review of 2026-09-25: a clip at bar 1 whose window was trimmed shows, on
 * the roll's axis, material that lies BEFORE tick 0. Every point drawn there
 * was clamped to tick 0 — several values at one tick, and a line whose start
 * was moved without its value. ⛔ The stroke is now CUT at tick 0: what lies
 * before it goes, and where a segment crosses tick 0, tick 0 takes the value
 * the segment has there. ⚠ One point per tick, the later winning, so no path
 * can hand the track two values at one instant.
 */
export function onTimeline(
  points: readonly AutomationPoint[],
  place: ClipPlace,
): AutomationPoint[] {
  const placed = points
    .map((point) => ({ ...point, tick: timelineTick(point.tick, place) }))
    .sort((a, b) => a.tick - b.tick);
  const firstInside = placed.findIndex((point) => point.tick >= 0);
  if (firstInside === -1) return [];
  const inside = placed.slice(firstInside);
  const before = placed[firstInside - 1];
  const after = inside[0];
  const kept: AutomationPoint[] = [];
  if (before !== undefined && after !== undefined && after.tick > 0) {
    const value =
      before.value + ((after.value - before.value) * -before.tick) / (after.tick - before.tick);
    kept.push({ tick: 0, value, curve: before.curve });
  }
  for (const point of inside) {
    if (kept.at(-1)?.tick === point.tick) kept[kept.length - 1] = point;
    else kept.push(point);
  }
  return kept;
}

/**
 * ⛔⛔ **Where the drum grid's steps are, measured** — review of 2026-09-25.
 *
 * ▶ The `fit` lane under the grid spread the pattern across its WHOLE width.
 * The steps do not start at the lane's left edge (a voice column comes first),
 * they scroll on their own, and they span whole steps rather than the
 * pattern's length — so a point drawn under step 1 landed about 15 % in.
 * ⚠ So the lane asks the grid where its first and last cells ARE, in the same
 * client pixels as its own box, and draws on that.
 */
export interface StepsBox {
  /** The first cell's left edge, in client pixels. */
  readonly firstLeft: number;
  /** The last cell's left edge. */
  readonly lastLeft: number;
  /** One cell's width — the pitch when there is only one. */
  readonly cellWidth: number;
  /** How many cells the row has. */
  readonly count: number;
  /** How many ticks one step is. */
  readonly stepTicks: number;
}

/** The lane's axis laid over the steps, for a lane whose box starts at `laneLeft`. */
export function onSteps(
  steps: StepsBox,
  laneLeft: number,
  width: number,
  height: number,
): AutoLayout {
  const pitch =
    steps.count > 1 ? (steps.lastLeft - steps.firstLeft) / (steps.count - 1) : steps.cellWidth;
  const pixelsPerTick = Math.max(pitch, 1e-6) / Math.max(1, steps.stepTicks);
  // ⚠ Tick 0 sits at the first cell's left edge: a negative scroll is how the
  // roll's own `tickToX` says "the axis begins this far in".
  return {
    scrollTicks: -(steps.firstLeft - laneLeft) / pixelsPerTick,
    pixelsPerTick,
    width,
    height,
  };
}

/** Where a value lands, in pixels from the top. ⚠ 1.0 is the TOP. */
export function valueToY(value: number, layout: AutoLayout): number {
  return layout.height - Math.min(1, Math.max(0, value)) * (layout.height - 4) - 2;
}

/** Which value sits at a pixel. */
export function yToValue(y: number, layout: AutoLayout): number {
  const inner = Math.max(1, layout.height - 4);
  return Math.min(1, Math.max(0, (layout.height - 2 - y) / inner));
}

/**
 * ⛔ **Which point a press has hold of**, or `undefined` for the surface.
 *
 * ⚠ The nearest within [[GRAB]] pixels **in both directions** — a lane is short
 * and a curve can double back, so a horizontal-only test grabs the wrong point
 * whenever two are near the same tick.
 */
export function pointAt(
  points: readonly AutomationPoint[],
  x: number,
  y: number,
  layout: AutoLayout,
): number | undefined {
  let best: number | undefined;
  let closest = GRAB * GRAB;
  points.forEach((point, at) => {
    const dx = tickToX(point.tick, layout) - x;
    const dy = valueToY(point.value, layout) - y;
    const away = dx * dx + dy * dy;
    if (away <= closest) {
      closest = away;
      best = at;
    }
  });
  return best;
}

/**
 * ⛔ **What a tool leaves behind after a gesture from `from` to `to`.**
 *
 * ⛔ **One function for all four**, so a tool cannot quietly grow its own idea
 * of what a point is. Each takes the same span and answers the same shape.
 *
 * - `draw` — freehand: what the pointer traced, quantised by `tracedTick`.
 * - `pencil` — steps: one flat point per grid step, which is how a producer
 *   writes a stepped filter sweep.
 * - `line` — two points and nothing between them.
 * - `curve` — two points, and the FIRST carries a bend.
 */
export function applyTool(
  existing: readonly AutomationPoint[],
  tool: AutoTool,
  traced: ReadonlyMap<number, number>,
  from: { readonly tick: number; readonly value: number },
  to: { readonly tick: number; readonly value: number },
  grid: number,
  bend: number,
): AutomationPoint[] {
  const made = new Map<number, { value: number; curve: number }>();

  if (tool === 'draw') {
    for (const [tick, value] of traced) made.set(tick, { value, curve: 0 });
  } else if (tool === 'pencil') {
    const step = Math.max(1, grid);
    const first = Math.min(from.tick, to.tick);
    const last = Math.max(from.tick, to.tick);
    // ⚠ Anchored to the GRID rather than to where the press landed, so two
    // sweeps over the same bars leave points at the same ticks.
    for (let tick = Math.floor(first / step) * step; tick <= last; tick += step) {
      made.set(Math.max(0, tick), { value: to.value, curve: 0 });
    }
  } else {
    const [first, second] = from.tick <= to.tick ? [from, to] : [to, from];
    made.set(first.tick, { value: first.value, curve: tool === 'curve' ? bend : 0 });
    made.set(second.tick, { value: second.value, curve: 0 });
  }

  // ⛔ **What the gesture covered is REPLACED, not added to.** Drawing over a
  // curve must leave the new shape, not the old one crossed by the new one.
  const low = Math.min(from.tick, to.tick);
  const high = Math.max(from.tick, to.tick);
  const kept = existing.filter((point) => point.tick < low || point.tick > high);

  const merged = new Map<number, { value: number; curve: number }>();
  for (const point of kept) merged.set(point.tick, { value: point.value, curve: point.curve });
  for (const [tick, made_] of made) merged.set(tick, made_);

  return [...merged.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([tick, held]) => ({ tick, value: held.value, curve: held.curve }));
}

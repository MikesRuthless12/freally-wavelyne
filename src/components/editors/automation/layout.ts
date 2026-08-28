/**
 * ⛔ **The automation lane's geometry and its four tools** — TASK-058, FR-021.
 *
 * ⛔ **No React, no canvas, no store.** Every rule is arithmetic over its
 * arguments, so each is assertable without mounting anything — and each is a
 * place where a drawn curve ends up somewhere other than where it was drawn.
 */

import type { AutomationPoint } from '../../../bindings/AutomationPoint';
import { tickToX as rollTickToX, xToTick as rollXToTick, type TimeAxis } from '../pianoroll/layout';

/** How far apart two freehand points may be, in ticks. */
export const RESOLUTION = 30;

/** How close a press must be to a point to grab it, in pixels. */
export const GRAB = 7;

/** What a pointer does on an automation lane. ⚠ FR-021 names all four. */
export type AutoTool = 'draw' | 'pencil' | 'line' | 'curve';

/** Where the lane is showing, horizontally. */
export interface AutoLayout {
  /** The leftmost tick drawn. */
  readonly scrollTicks: number;
  /** How many ticks the lane covers. */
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
 * ⛔ **Where a tick lands, in pixels from the left — the ROLL's answer.**
 *
 * ⛔ **A lane under a piano roll shares its timeline or it is lying.** This
 * used to divide by the lane's own `shownTicks`, and the panel hardcoded that
 * to the whole clip — so the moment a producer scrolled or zoomed the roll, the
 * curve stopped lining up with the notes it belongs under. Build Philosophy §5:
 * one function answers *where is tick T on this editor's timeline*, and it is
 * the roll's. Found by the Phase Gate 5 review.
 */
export function tickToX(tick: number, layout: TimeAxis): number {
  return rollTickToX(tick, layout);
}

/** Which tick sits under a pixel. ⚠ The roll's answer, inverted. */
export function xToTick(x: number, layout: TimeAxis): number {
  return rollXToTick(x, layout);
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
 * - `draw` — freehand: what the pointer traced, quantised to [[RESOLUTION]].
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

/** Quantises a traced tick. ⚠ So a slow sweep does not write a point per pixel. */
export function tracedTick(tick: number): number {
  return Math.max(0, Math.round(tick / RESOLUTION) * RESOLUTION);
}

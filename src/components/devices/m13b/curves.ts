/**
 * ⛔ **A space's two curves on the page's axes** — TASK-654: how long each frequency rings (a
 * log time axis) and what the tone stages do there (decibels), across the panel's one frequency
 * axis (`xOfHz`, 20 Hz–20 kHz). ⚠ No React, so the geometry is tested alone.
 */

import type { SpaceView } from '../../../bindings/SpaceView';

import { xOfHz } from '../liveReadings';

/** The plots, in their own units. */
export const PLOT_WIDTH = 320;
export const DECAY_HEIGHT = 72;
export const TONE_HEIGHT = 48;
/** ⚠ The shortest decay the axis shows, s — the axis is logarithmic from here. */
const SHORTEST_S = 0.1;
/** The decay axis's tops, s: the first that holds the longest decay drawn. */
const DECAY_TOPS = [1, 2, 5, 10, 20, 50, 100] as const;
/** The tone axis's reaches, ±dB: the first that holds the deepest move. */
const TONE_REACHES = [6, 12, 24, 48] as const;
/** ⛔ The frequencies the picture's words name (its accessible description). */
export const SPOKEN_HZ = [100, 1_000, 10_000] as const;

/** The decay axis's top for `view`: the longest finite decay, rounded up to a step. */
export function decayTop(view: SpaceView): number {
  const longest = Math.max(
    0,
    ...view.decayS.filter((seconds): seconds is number => seconds !== null),
  );
  return DECAY_TOPS.find((top) => top >= longest) ?? 100;
}

/** The tone axis's reach for `view`: ±dB. */
export function toneReach(view: SpaceView): number {
  const deepest = Math.max(0, ...view.toneDb.map((db) => Math.abs(db)));
  return TONE_REACHES.find((reach) => reach >= deepest) ?? 48;
}

/** Where a decay sits down the decay plot, `top` at the top: log, clamped to the box. */
export function yOfSeconds(seconds: number, top: number): number {
  const travel = Math.log(Math.max(seconds, SHORTEST_S) / SHORTEST_S) / Math.log(top / SHORTEST_S);
  return DECAY_HEIGHT * (1 - Math.min(1, Math.max(0, travel)));
}

/** Where a level sits down the tone plot, ±`reach` dB, 0 dB in the middle. */
export function yOfTone(db: number, reach: number): number {
  const travel = Math.min(1, Math.max(-1, db / reach));
  return (TONE_HEIGHT / 2) * (1 - travel);
}

/** A path through `points`, each `[x, y]`; a `null` y breaks the line. */
function pathOf(points: readonly (readonly [number, number | null])[]): string {
  let path = '';
  let pen = false;
  for (const [x, y] of points) {
    if (y === null) {
      pen = false;
      continue;
    }
    path += `${pen ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)} `;
    pen = true;
  }
  return path.trim();
}

/** ⛔ The decay curve: where every frequency rings to, finite decays only. */
export function decayPath(view: SpaceView): string {
  const top = decayTop(view);
  return pathOf(
    view.hz.map((hz, at) => {
      const seconds = view.decayS[at] ?? null;
      return [xOfHz(hz, PLOT_WIDTH), seconds === null ? null : yOfSeconds(seconds, top)];
    }),
  );
}

/** ⛔ The stretches that never decay, drawn along the top of the box. */
export function heldPath(view: SpaceView): string {
  return pathOf(
    view.hz.map((hz, at) => [xOfHz(hz, PLOT_WIDTH), view.decayS[at] === null ? 0 : null]),
  );
}

/** ⛔ The tone curve. */
export function tonePath(view: SpaceView): string {
  const reach = toneReach(view);
  return pathOf(
    view.hz.map((hz, at) => [xOfHz(hz, PLOT_WIDTH), yOfTone(view.toneDb[at] ?? 0, reach)]),
  );
}

/** The point of `view` nearest `hz`. */
export function nearest(view: SpaceView, hz: number): number {
  let best = 0;
  view.hz.forEach((each, at) => {
    if (Math.abs(Math.log(each / hz)) < Math.abs(Math.log((view.hz[best] ?? 1) / hz))) best = at;
  });
  return best;
}

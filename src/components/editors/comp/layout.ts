/**
 * ⛔ **Take lanes and the swipe** — TASK-059, FR-021.
 *
 * ⛔ **No React, no canvas, no store.** Arithmetic over arguments, so every rule
 * is assertable without mounting anything.
 */

import type { ArrangementClip } from '../../../bindings/ArrangementClip';
import type { CompRegion } from '../../../bindings/CompRegion';

/** How tall one take lane draws, in pixels. */
export const LANE_HEIGHT = 44;

/**
 * ⛔ **Which lanes to draw**, from the clips that are actually there.
 *
 * ⛔ **Derived here rather than sent.** Counting the lanes in use on the backend
 * means walking every clip on the track, and `two_hundred_tracks` measured that
 * at 119 ms against a 16 ms frame. The front end is already holding the clips it
 * draws, so it counts what it has.
 *
 * ⚠ **Always at least one**, so a track with no takes still shows the row a
 * producer would record into — an empty list would be a panel with nothing in it
 * and no way to tell whether that was right.
 */
export function lanesOf(clips: readonly ArrangementClip[], track: string): number {
  const most = clips
    .filter((clip) => clip.trackId === track)
    .reduce((high, clip) => Math.max(high, clip.takeLane + 1), 0);
  return Math.max(1, most);
}

/** The clips on one take lane of one track. */
export function clipsOn(
  clips: readonly ArrangementClip[],
  track: string,
  lane: number,
): ArrangementClip[] {
  return clips.filter((clip) => clip.trackId === track && clip.takeLane === lane);
}

/**
 * ⛔ **Which lane is heard at a tick** — the front end's read of the comp.
 *
 * ⚠ **The same rule as `takes::comp_at`**, and the same `None`: a span nobody
 * has comped plays whatever is there in the ordinary way, which is not the same
 * as choosing lane 0. A drawing that decided differently would be a picture of a
 * mix nobody is hearing — § 5.
 */
export function chosenAt(comp: readonly CompRegion[], tick: number): number | undefined {
  // ⚠ A walk rather than a binary search: what a panel holds is the regions in
  // its own window, which is tens rather than thousands.
  const found = comp.find((region) => region.fromTick <= tick && tick < region.toTick);
  return found?.lane;
}

/** A span of the timeline, in ticks, whichever way it was dragged. */
export interface Span {
  readonly fromTick: number;
  readonly toTick: number;
}

/** The span between two ticks, ordered. ⚠ `undefined` when it holds nothing. */
export function spanBetween(a: number, b: number): Span | undefined {
  const from = Math.max(0, Math.round(Math.min(a, b)));
  const to = Math.max(0, Math.round(Math.max(a, b)));
  return to > from ? { fromTick: from, toTick: to } : undefined;
}

/**
 * The camera's easing: how far a move has gone, and its curve from rest to
 * rest. (A sheet up close was a camera move here once; since TASK-378 it is
 * read flat in the sheet reader, and the camera stays where the view put it.)
 */

/** How far a move begun at `start`, `ms` long, has gone at `now` (0–1); a move of no length is done. */
export const progressAt = (now: number, start: number, ms: number) =>
  ms <= 0 ? 1 : Math.min(1, Math.max(0, (now - start) / ms));

/** Ease in and out, with no jolt at either end. */
export const smootherstep = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);

/**
 * ⛔ **THE VOICE'S TRACE, AS A LIST** — TASK-654, TASK-679D: the last seconds of the pitch heard
 * and the pitch sung, one point a poll, oldest first. Apart from the face, so its one rule is
 * tested alone.
 */

/** How many readings the trace holds: six seconds. */
export const TRACE_LENGTH = 120;

/** One poll of the voice: the note heard and the note sung, or nothing where it is not voiced. */
export interface Point {
  readonly heard: number | null;
  readonly sung: number | null;
}

/**
 * ⛔ **The trace with one more point on it — or the same trace, when there is nothing to
 * scroll** (TASK-679D). A trace that is already `point` from end to end draws the same picture
 * with one more of it, and a trace of nothing but silence draws nothing however long it is; so
 * neither is changed, and a voice at rest draws its face once, not twenty times a second.
 *
 * ⚠ The same ARRAY is answered then, which is what React reads as "nothing changed".
 */
export function traceAfter(before: readonly Point[], point: Point): readonly Point[] {
  const still = before.every((each) => each.heard === point.heard && each.sung === point.sung);
  const silent = point.heard === null && point.sung === null;
  if (still && (silent || before.length === TRACE_LENGTH)) return before;
  return [...before, point].slice(-TRACE_LENGTH);
}

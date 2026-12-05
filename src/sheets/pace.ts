/**
 * ⛔ **How fast a page turns** (PRD FR-116) — Phase M4, TASK-391/394: half a page in 400 ms at
 * the one pace (*Quick* went with Settings ▸ Speed, TASK-1344), and a cut at Reduce (Freally Handscore's `TURN_MS`, and
 * its `StageView`'s rule).
 *
 * ⚠ **Its own module, and no VexFlow in it**: the stage's view and the Sheets panel set the pace
 * before the engraver has loaded (`highlight.ts` re-exports [`TURN_MS`]).
 */

/** How long half a page takes to turn at the normal pace (PRD FR-116). */
export const TURN_MS = 400;

/** The motion a page turns by: the one pace, or Reduce (reduced motion). ⛔ No *Quick* since TASK-1344. */
export type TurnMotion = 'normal' | 'reduce';

/** How long half a page takes to turn at `motion`'s pace; 0 is a cut. */
export const turnMs = (motion: TurnMotion) => (motion === 'reduce' ? 0 : TURN_MS);

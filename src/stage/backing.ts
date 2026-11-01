/**
 * ⛔⛔ **BACKING IS THE PROJECT'S OWN SOLO** — Phase M3, TASK-374 (Freally Handscore's FR-063,
 * its Open Question 18).
 *
 * ▶ Handscore's Backing, off, left the parts the guitar did not play silent; on, they sounded.
 * Wavelyne's song is the project, and what sounds is the mixer's to say, so Backing is the solo
 * the mixer shows: **off is the followed track soloed alone**, on is the other tracks heard with
 * it. One operation of the mixer's own (`state/mixer.ts`: one operation, one undo), never a
 * second, hidden mute of the stage's — so the mixer, the arrangement and the stage can never
 * disagree about what is heard. ⚠ So its default is whatever the project says, where Handscore's
 * was off: opening the stage never solos a track.
 */

import { pressSolo, soloAlone } from '../state/mixer';

/** ⛔ Whether Backing is on: anything but the followed track soloed alone. */
export function backingOn(soloed: readonly string[], trackId: string): boolean {
  return !(soloed.length === 1 && soloed[0] === trackId);
}

/**
 * ⛔ **Backing turned `on` or off for `trackId`**, by the mixer's own solo. On: the followed
 * track's lone solo pressed away. Off: the followed track soloed alone (`soloAlone`) — ⛔ ONE
 * operation whatever was soloed (S1-1, the M3 review). ⚠ Not a press: where it is soloed beside
 * others already a press lets it go and clears every solo, so this took two — two undo steps, and
 * a failed second press left nothing soloed at all.
 */
export async function setBacking(
  soloed: readonly string[],
  trackId: string,
  on: boolean,
): Promise<void> {
  if (on === backingOn(soloed, trackId)) return;
  await (on ? pressSolo(trackId, false) : soloAlone(trackId));
}

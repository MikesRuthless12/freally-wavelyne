/**
 * ⛔⛔ **HANDSCORE'S STORES, MOUNTED BESIDE WAVELYNE'S** — TASK-352.
 *
 * Handscore's `App.tsx` started its stores when its page opened: it asked who
 * it was talking to, the stage polled the clock, and the song followed the
 * arrangement. ⛔ **In Phase M2, one ask and one follow start**:
 *
 * - `app_info`, asked once ([`readAppInfo`]) — one round trip at launch, never
 *   a feed;
 * - ⛔ the hit-readiness grade (TASK-364), asked only while its panel is open
 *   ([`followGrade`]) — mounting it asks nothing.
 *
 * ⛔⛔ **And the two feeds wait for their reader** — M2's `/simplify`,
 * 2026-10-30. ▶ They started here with nothing on the page reading them: the
 * transport feed asked `transport_get` for every project change — the
 * session's serial moves with every fader frame — and the song followed each
 * answer with `arrangement_get`, every placed note of four tracks across the
 * seam, for a store no view drew. ⚠ They stay as they are, unstarted, for
 * Phase M3's stage, which reads the clock every frame and the song beside it:
 *
 * - the transport ([`followTransport`] into [`scoreClock`]) — the playhead from
 *   Wavelyne's meter snapshot, and `transport_get` for the tempo, the loop
 *   and the arrangement's id (one clock: TASK-366);
 * - the song ([`followSong`]), asked again whenever that id moves.
 *
 * ⛔ **TASK-372 starts the transport's from the stage's own mount**
 * (`stage/follow.ts`' `watchStage`), counted the way `watchMeters` is, so a
 * stage that is not on screen asks nothing. ⚠ The song's still waits: the
 * stage follows ONE track, through `stage_get`, not `arrangement_get`'s four.
 *
 * ⛔ **Started once, by the application window** (`main.tsx`): a detached
 * panel's window draws no score view, and a second feed would ask the bridge
 * twice for every change.
 *
 * ⚠ The stores themselves are module-level zustand stores, like Wavelyne's
 * (`state/*.ts`); mounting is only starting their feeds, and the returned
 * function stops them.
 */

import { readAppInfo } from './state/app';
import { followGrade } from './state/grade';

/** Starts Handscore's stores that Phase M2 reads; the returned function stops them. */
export function mountScore(): () => void {
  void readAppInfo();
  return followGrade();
}

/**
 * ⛔ **ONE CLOCK FEED, SHARED** — Phase M4's `/simplify` (EFF#2).
 *
 * The stage (`stage/follow.ts`' `watchStage`) and the sheets (`sheets/data.ts`' watches) each need
 * the transport fed into [`scoreClock`] while they show. Each started its own `followTransport`, so
 * with both on screen every meter snapshot was reported to the clock twice and `transport_get` asked
 * twice. Now each takes a counted share: the first share starts the one feed, the last stops it.
 */

import { followTransport, scoreClock } from './transport';

let shares = 0;
let stopFeed: (() => void) | null = null;

/** ⛔ **A share of the one feed into `scoreClock`**; call what it returns to give it back (once). */
export function shareScoreClock(): () => void {
  shares += 1;
  if (shares === 1) stopFeed = followTransport(scoreClock);
  let given = false;
  return () => {
    if (given) return;
    given = true;
    shares -= 1;
    if (shares === 0) {
      stopFeed?.();
      stopFeed = null;
    }
  };
}

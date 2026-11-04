/**
 * ⛔ **Two of Handscore's transport helpers the lessons read** — Phase M5 (Freally Handscore's
 * `src/components/Transport/time.ts` at `7949472`, these two only). ⚠ Handscore's transport bar
 * did not come: Wavelyne's is its own. What the reader bar's clock and Show me's bar step need
 * of it came here, unchanged.
 */

/** How far into a bar Rewind still goes back to the bar before (a share of the bar). */
export const REWIND_GRACE = 0.15;

/** `ms` as m:ss. */
export function clockTime(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

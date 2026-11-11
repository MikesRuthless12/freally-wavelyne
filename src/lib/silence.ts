/**
 * ⛔ **WHEN AN INPUT HEARS NOTHING, AND WHY IT MAY** — the listening tap's rule (Handscore's PRD
 * FR-157), shared by the Lessons' listening dialog (`lessons/listen/PrivacyNote.tsx`) and Retro
 * Record (`retro/RetroRecord.tsx`).
 *
 * ⚠ A module of its own, so Retro Record — in the window from cold start — reaches the rule
 * without the Lessons' listening store (`score/state/listen.ts`), which loads with its panel
 * (`components/lessons/lazy.test.ts`).
 */

/** How long exact zeros last before the page says why it may hear nothing (ms, PRD FR-157). */
export const SILENT_MS = 1500;

/** The system the page runs on, as the silence's hint names it. */
export function systemOf(userAgent: string): 'windows' | 'mac' | 'linux' {
  if (/Windows/i.test(userAgent)) return 'windows';
  if (/Mac OS X|Macintosh/i.test(userAgent)) return 'mac';
  return 'linux';
}

/**
 * ⛔⛔ **The producer's own Reduce, read by the splash window.**
 *
 * ▶ The splash is its own window and its own bundle (`entry.tsx`) and never
 * loaded the preferences, so Settings ▸ Appearance ▸ Reduced motion ▸
 * *Reduce* — which promises that either switch, the producer's or the
 * system's, stops every animation — still played the looping logo for 3.9 s
 * at the producer who had chosen it (DoD review, 2026-10-09).
 *
 * ⚠ **One field, read here, rather than `state/preferences`.** That module
 * brings zustand, the room's limits, the locale list and a reader for every
 * setting in the product — kilobytes in front of the first frame of a cold
 * start, to answer one yes-or-no. So this reads the stored document where
 * that module keeps it and parses exactly `motion.reduce`, by its rule: only
 * `'reduce'` is Reduce, and anything else, or nothing, leaves the system in
 * charge. ⛔ `splash.reduce.test.tsx` holds the parser to `parsePreferences`
 * and the key to the one that module writes, so the two copies cannot drift.
 */

import { callBackend, hasBackend } from '../lib/backend';

/** Where the browser build keeps the preferences — `state/preferences.ts`'s own key. */
const BROWSER_KEY = 'freally-wavelyne.preferences';

/** Does a stored preferences document say *Reduce*? `false` for none, or for garbage. */
export function reducesIn(text: string | null | undefined): boolean {
  if (typeof text !== 'string') return false;
  try {
    const stored: unknown = JSON.parse(text);
    if (typeof stored !== 'object' || stored === null || Array.isArray(stored)) return false;
    const motion: unknown = (stored as Record<string, unknown>).motion;
    if (typeof motion !== 'object' || motion === null || Array.isArray(motion)) return false;
    return (motion as Record<string, unknown>).reduce === 'reduce';
  } catch {
    return false;
  }
}

/**
 * Has the producer chosen *Reduce*?
 *
 * ⚠ Never rejects: `callBackend` answers `undefined` for a command that
 * failed, and a browser that refuses storage is answered here — either way the
 * splash plays as the system says, which is what it did before it asked.
 */
export async function producerReduces(): Promise<boolean> {
  if (hasBackend()) return reducesIn(await callBackend<string | null>('preferences_read'));
  try {
    return reducesIn(localStorage.getItem(BROWSER_KEY));
  } catch {
    return false;
  }
}

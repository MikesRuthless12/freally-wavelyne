/**
 * ⛔ **A new track's name** — the one rule the mixer's *Add track* and the Track
 * menu's *New track* share.
 *
 * ▶ Both named a track by COUNT — `Track {{number}}` with `number` one past how
 * many tracks there were. Delete Track 2 of three and the next one added was a
 * second "Track 3": two strips a producer cannot tell apart out loud, which is
 * the whole reason a new track gets a name at all.
 *
 * ⛔ **The highest number in use, plus one** — never a freed one. A number handed
 * back is a name a producer remembers as belonging to a different part.
 *
 * ⚠ Pure, and outside the component, so both callers use the same rule and a
 * test can hold it without rendering a rack.
 */

import type { TFunction } from 'i18next';

/** A character no track name will ever contain, standing in for the number. */
const SLOT = '\u{E000}';

/** Escapes a string for use inside a regular expression. */
function literal(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');
}

/**
 * The name for a track added now, given the names the session already has.
 *
 * ⚠ **Read through the LOCALISED template** — `Spur 3` in German, `トラック 3` in
 * Japanese — so the number is found wherever the language puts it. A name in
 * another language is somebody's own name, and does not count.
 */
export function freshTrackName(t: TFunction, names: readonly string[]): string {
  const [before = '', after = ''] = t('mixer.newTrack', { number: SLOT }).split(SLOT);
  const pattern = new RegExp(`^${literal(before)}(\\d+)${literal(after)}$`, 'u');
  let highest = 0;
  for (const name of names) {
    const match = pattern.exec(name);
    if (match !== null) highest = Math.max(highest, Number(match[1]));
  }
  return t('mixer.newTrack', { number: highest + 1 });
}

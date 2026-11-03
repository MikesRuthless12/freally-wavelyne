/**
 * ⛔ **Turning a typed line into sung syllables.**
 *
 * ▶ § F-14 wants the syllable under the playhead lit as it passes. An enhanced
 * `.lrc` carries syllable stamps and needs none of this; a line the producer
 * typed, or a plain `.txt` they imported, has nothing but words — and until this
 * existed those lines could only ever highlight whole, which is most of the
 * feature missing.
 *
 * ⛔ **The producer marks the boundaries, not a hyphenation algorithm.**
 * `LyricEdit::SplitSyllables` says why in its own words: syllabification is
 * language-dependent, there is no library for it in this tree, and this product
 * ships in eighteen locales, so guessing would be wrong in most of them. A
 * hyphen typed into the line is the marking — `Hel-lo dark-ness` — and it is
 * exactly as good in Japanese as in English because the person singing it put it
 * there.
 *
 * ⛔⛔ **And `_` holds a syllable over one more note** — TASK-395, Freally
 * Handscore's mark (FR-091): `lamb_` is one syllable sung across two notes.
 * Like the hyphen it is markup and is removed; unlike a syllable it takes no
 * tick of its own. ⚠ The count of pieces here is the count of SUNG syllables
 * the score's fit reads (`wavelyne_score::lyrics::marked`, holds left out), so
 * the ticks `lyrics_craft` places for a line (`LyricLineCraft::place`) are one
 * per piece: `marks.test.ts` holds the two to one count. A line's trailing `/`
 * (a rapper's bar line) is dropped, as the fit drops it.
 *
 * ⚠ **A word boundary is a syllable boundary too**, so a line with no hyphens at
 * all still splits — per word. That is a real improvement over highlighting the
 * whole line and it means the control is never a no-op on a line somebody
 * imported.
 *
 * ⛔ **The marks never reach a vocalist.** `PrompterView`'s `Words` draws the
 * syllable pieces when a line has any and ignores `line.text` entirely, so the
 * markup lives in the sheet and the prompter shows `Hello darkness`.
 */

import type { LyricSyllable } from '../../bindings/LyricSyllable';
import { marks } from '../../lyrics/marks';

/** One sung syllable as typed: its text (with the space after it) and its holds. */
export interface Part {
  /** What the prompter draws, the space after a word riding along. */
  text: string;
  /** How many notes more it is held over (`_` after it). */
  holds: number;
}

/**
 * ⛔ **Splits a line's words at hyphens, holds and spaces** — `lyrics/marks.ts`,
 * the one page-side reading of the marks.
 *
 * ⚠ **Whitespace rides with the syllable in front of it.** The renderer
 * concatenates the pieces with nothing between them, so a space dropped here is
 * a space missing on a second monitor two metres away: `Hel` + `lo ` + `dark`
 * reads `Hello dark`, while `Hel` + `lo` + `dark` reads `Hellodark`.
 *
 * ⚠ A hyphen and a hold are boundaries and are **removed**; a space is a
 * boundary and is **kept**. That asymmetry is the whole rule.
 */
export function parts(text: string): Part[] {
  return marks(text).map((mark) => ({ text: mark.text, holds: mark.holds }));
}

/** ⛔ **The pieces a line's syllables draw** — `parts`' texts. */
export function pieces(text: string): string[] {
  return parts(text).map((part) => part.text);
}

/** How many notes more each syllable is held over, in order. */
export function holds(text: string): number[] {
  return parts(text).map((part) => part.holds);
}

/**
 * ⛔ **Spreads a line's syllables evenly across the span it occupies** — for a
 * line with no notes under it (an audio vocal's).
 *
 * ⚠ **Evenly, and that is a stated approximation rather than a claim about
 * singing.** Nobody sings evenly. But the alternative is asking a producer to
 * place every syllable by hand before they hear anything, and an even split that
 * is then nudged is how every prompter that people actually use starts. ⛔ It is
 * never presented as a measurement. ⚠ A held syllable takes the slots of the
 * notes it holds, so `lamb_` lasts twice as long as `had`.
 *
 * Returns `[]` when the line cannot be split into more than one piece — there is
 * no such thing as a one-syllable split, and an edit that changes nothing should
 * not become an undo step.
 *
 * ⚠ The first syllable always lands exactly on `startTick`, so the line lights
 * the instant it begins; the last lands strictly before `endTick`, so a syllable
 * can never be lit after its own line has ended.
 */
export function syllablesFor(text: string, startTick: number, endTick: number): LyricSyllable[] {
  const read = parts(text);
  if (read.length < 2) return [];
  const span = endTick - startTick;
  // ⚠ A zero-or-negative span cannot be divided. It should not happen — a line's
  // end is exclusive and always after its start — but a sheet can be hand-edited
  // and this must not emit syllables that all sit on one tick.
  if (span <= 0) return [];
  const slots = read.reduce((sum, part) => sum + 1 + part.holds, 0);
  let slot = 0;
  return read.map((part) => {
    const tick = startTick + Math.round((slot * span) / slots);
    slot += 1 + part.holds;
    return { tick, text: part.text };
  });
}

/**
 * ⛔⛔ **A line's syllables on the ticks `lyrics_craft` placed them at** — one
 * per piece, each its note's onset (`LyricLineCraft::place`). ⚠ `[]` when the
 * two counts differ, which they never should: a split that guessed would put
 * the words on the wrong notes.
 */
export function syllablesOn(text: string, place: readonly number[]): LyricSyllable[] {
  const read = pieces(text);
  if (read.length === 0 || read.length !== place.length) return [];
  return read.map((piece, index) => ({ tick: place[index] ?? 0, text: piece }));
}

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
 * ⚠ **A word boundary is a syllable boundary too**, so a line with no hyphens at
 * all still splits — per word. That is a real improvement over highlighting the
 * whole line and it means the control is never a no-op on a line somebody
 * imported.
 *
 * ⛔ **The hyphens never reach a vocalist.** `PrompterView`'s `Words` draws the
 * syllable pieces when a line has any and ignores `line.text` entirely, so the
 * markup lives in the sheet and the prompter shows `Hello darkness`.
 */

import type { LyricSyllable } from '../../bindings/LyricSyllable';

/**
 * ⛔ **Splits a line's words at hyphens and spaces.**
 *
 * ⚠ **Whitespace rides with the syllable in front of it.** The renderer
 * concatenates the pieces with nothing between them, so a space dropped here is
 * a space missing on a second monitor two metres away: `Hel` + `lo ` + `dark`
 * reads `Hello dark`, while `Hel` + `lo` + `dark` reads `Hellodark`.
 *
 * ⚠ A hyphen is a boundary and is **removed**; a space is a boundary and is
 * **kept**. That asymmetry is the whole rule.
 */
export function pieces(text: string): string[] {
  const out: string[] = [];
  let current = '';
  for (const char of text) {
    if (char === '-') {
      // ⛔ The hyphen itself is markup and never survives into a syllable.
      if (current.trim() !== '') out.push(current);
      current = '';
      continue;
    }
    current += char;
    if (/\s/.test(char)) {
      if (current.trim() !== '') out.push(current);
      current = '';
    }
  }
  if (current.trim() !== '') out.push(current);
  return out;
}

/**
 * ⛔ **Spreads a line's syllables evenly across the span it occupies.**
 *
 * ⚠ **Evenly, and that is a stated approximation rather than a claim about
 * singing.** Nobody sings evenly. But the alternative is asking a producer to
 * place every syllable by hand before they hear anything, and an even split that
 * is then nudged is how every prompter that people actually use starts. ⛔ It is
 * never presented as a measurement.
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
  const parts = pieces(text);
  if (parts.length < 2) return [];
  const span = endTick - startTick;
  // ⚠ A zero-or-negative span cannot be divided. It should not happen — a line's
  // end is exclusive and always after its start — but a sheet can be hand-edited
  // and this must not emit syllables that all sit on one tick.
  if (span <= 0) return [];
  return parts.map((piece, index) => ({
    tick: startTick + Math.round((index * span) / parts.length),
    text: piece,
  }));
}

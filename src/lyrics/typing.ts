/**
 * ⛔ **Typing a lyric line with the dictionary** — TASK-395, FR-109 (Freally
 * Handscore's FR-092, owner instruction 93), ported from Handscore at
 * `7949472`, as a phone keyboard does it: the rest of the likeliest word shown
 * after the caret (Tab takes it), a strip of the word as typed — its ✓ keeps it
 * — and its suggestions, and a misspelled word corrected as it is finished,
 * unless it was kept; a Backspace right after puts it back.
 *
 * A word is the letters before the caret back to the last space, its syllable
 * marks (`-`, `_`) set aside: `Ma-r` is "Mar". ⛔ **A word with marks is offered
 * completions and suggestions but never corrected by itself** — its marks are
 * the producer's syllables, and a correction that moved them would put the
 * words on the wrong notes.
 *
 * ⛔ **Never surprising mid-word**: nothing here changes the text while a word
 * is being typed. A correction happens only as a finisher ends the word, and
 * the next Backspace takes it back (`undo`).
 */

import { WORD, inCase, type Dictionary } from './dictionary';

/** The keys that finish a word, and what each writes. */
export const FINISHERS: Readonly<Record<string, string>> = {
  ' ': ' ',
  Enter: '\n',
  ',': ',',
  '.': '.',
  '!': '!',
  '?': '?',
  ';': ';',
  ':': ':',
  '/': '/',
};

/** The word being typed: where it starts, what was typed, its letters, and whether it has marks. */
export interface Typed {
  start: number;
  typed: string;
  letters: string;
  marked: boolean;
}

/** Whether `c` is whitespace. */
const blank = (c: string | undefined) => c !== undefined && /\s/.test(c);

/** The word the caret ends, if the caret ends one. */
export function wordBefore(text: string, caret: number): Typed | null {
  let start = caret;
  while (start > 0 && !blank(text[start - 1])) start--;
  const typed = text.slice(start, caret);
  const letters = typed.replace(/[-_]/g, '');
  if (!letters || !WORD.test(letters)) return null;
  return { start, typed, letters, marked: letters !== typed };
}

/** Whether the caret ends its line (nothing after it on the line). */
const atLineEnd = (text: string, caret: number) => caret === text.length || text[caret] === '\n';

/** The rest of the likeliest word, to show after the caret: none until two letters. */
export function ghostFor(words: Dictionary, text: string, caret: number): string {
  const word = wordBefore(text, caret);
  if (!word || word.letters.length < 2 || !atLineEnd(text, caret)) return '';
  // The strip's own question (three), so the two share one answer.
  const best = words.complete(word.letters, 3)[0];
  if (best === undefined || !best.toLowerCase().startsWith(word.letters.toLowerCase())) return '';
  return inCase(word.letters, best).slice(word.letters.length);
}

/**
 * The strip: the word as typed and what is offered for it — the words it may
 * be becoming and, if it is misspelled, its corrections, the most written
 * first.
 */
export function offersFor(
  words: Dictionary,
  kept: ReadonlySet<string>,
  text: string,
  caret: number,
): { word: string; offers: string[] } | null {
  const word = wordBefore(text, caret);
  if (!word) return null;
  const known = words.has(word.letters) || kept.has(word.letters.toLowerCase());
  // Each list in its own order, merged by whichever head is written more.
  const becoming = words.complete(word.letters, 3).map((w) => inCase(word.letters, w));
  const fixes = known ? [] : words.corrections(word.letters, 3);
  const offers: string[] = [];
  while (offers.length < 3 && (becoming.length > 0 || fixes.length > 0)) {
    const [nextBecoming] = becoming;
    const [nextFix] = fixes;
    const next =
      nextFix === undefined ||
      (nextBecoming !== undefined && words.frequency(nextBecoming) > words.frequency(nextFix))
        ? becoming.shift()
        : fixes.shift();
    if (next !== undefined && !offers.includes(next)) offers.push(next);
  }
  return offers.length > 0 ? { word: word.letters, offers } : null;
}

/** Put `choice` in place of the word the caret ends; the text and where the caret goes. */
export function take(text: string, caret: number, choice: string): { text: string; caret: number } {
  const word = wordBefore(text, caret);
  if (!word) return { text, caret };
  return {
    text: text.slice(0, word.start) + choice + text.slice(caret),
    caret: word.start + choice.length,
  };
}

/** A correction just made, which a Backspace right after takes back. */
export interface Fix {
  at: number;
  from: string;
  to: string;
  /** What finished the word. */
  finisher: string;
}

/**
 * Finish the word the caret ends with `finisher`, correcting it if it is
 * misspelled, unmarked, not kept and the dictionary is sure — or `null` to let
 * the key type as it would.
 */
export function finish(
  words: Dictionary,
  kept: ReadonlySet<string>,
  text: string,
  caret: number,
  finisher: string,
): { text: string; caret: number; fix: Fix } | null {
  const word = wordBefore(text, caret);
  if (!word || word.marked || kept.has(word.letters.toLowerCase())) return null;
  const to = words.autocorrect(word.letters);
  if (to === null) return null;
  return {
    text: text.slice(0, word.start) + to + finisher + text.slice(caret),
    caret: word.start + to.length + finisher.length,
    fix: { at: word.start, from: word.letters, to, finisher },
  };
}

/** A Backspace right after a correction: the word as it was typed, the finisher gone. */
export function undo(
  text: string,
  caret: number,
  fix: Fix,
): { text: string; caret: number } | null {
  const end = fix.at + fix.to.length + fix.finisher.length;
  if (caret !== end || text.slice(fix.at, end) !== fix.to + fix.finisher) return null;
  return {
    text: text.slice(0, fix.at) + fix.from + text.slice(end),
    caret: fix.at + fix.from.length,
  };
}

/**
 * ⛔⛔ **A TYPED LYRIC LINE, READ BY ITS MARKS** — TASK-395, FR-109 (Freally
 * Handscore's FR-091).
 *
 * `-` between a word's syllables, `_` holding the syllable before it over one
 * more note, spaces between words, and a line's trailing `/` (a rapper's bar
 * line) dropped. ⛔ **The one page-side reading of the marks**: the lane's split
 * (`components/lyrics/syllables.ts`), the sheets' words under the notes
 * ([`fitLines`](./fit.ts)) and the stress marks all count syllables here, and
 * the count is the score's (`wavelyne_score::lyrics::marked`, the fit's own
 * tokens) — so the ticks `lyrics_craft` places for a line are one per mark.
 * `marks.test.ts` holds the two to the same lines.
 */

/** One sung syllable as typed. */
export interface Mark {
  /** What the prompter draws: the syllable, the space after a word riding along. */
  text: string;
  /** The syllable alone, its marks and spaces taken off. */
  syllable: string;
  /** It begins a word. */
  wordStart: boolean;
  /** Another syllable of its word follows (a hyphen after it, or across the line's end). */
  hyphen: boolean;
  /** How many notes more it is held over (`_` after it). */
  holds: number;
}

/** Whether `char` is whitespace. */
const blank = (char: string) => /\s/.test(char);

/** The line as the marks read it: its end trimmed and a rapper's bar line dropped. */
function body(text: string): string {
  const line = text.trimEnd();
  return line.endsWith('/') ? line.slice(0, -1).trimEnd() : line;
}

/**
 * ⛔ **A line's sung syllables, in order.**
 *
 * ⚠ **Whitespace rides with the syllable in front of it** — the prompter joins
 * the pieces with nothing between them. ⚠ A mark and a space are both
 * boundaries; the marks are removed and the space is kept. ⚠ A hold before any
 * syllable holds nothing.
 */
export function marks(text: string): Mark[] {
  const line = body(text);
  const out: Mark[] = [];
  let current = '';
  // ⚠ A line opening with a mark goes on from the line before (`-ry`).
  let wordStart = !(line.startsWith('-') || line.startsWith('_'));
  const push = () => {
    if (current.trim() !== '') {
      out.push({ text: current, syllable: current.trim(), wordStart, hyphen: false, holds: 0 });
      wordStart = blank(current.at(-1) ?? '');
    }
    current = '';
  };
  for (const char of line) {
    if (char === '-' || char === '_') {
      push();
      const last = out.at(-1);
      // ⛔ A hold holds the syllable before it, a space between or not (`so. _`).
      if (char === '_' && last !== undefined) last.holds += 1;
      // A syllable a mark ends goes on into the next — unless a space follows.
      if (last !== undefined && !blank(last.text.at(-1) ?? '')) wordStart = false;
      continue;
    }
    if (blank(char) && current.trim() === '') {
      // ⚠ A space after a mark rides on the syllable the mark ended, and ends its word.
      const last = out.at(-1);
      if (last !== undefined && !blank(last.text.at(-1) ?? '')) last.text += char;
      current = '';
      wordStart = true;
      continue;
    }
    current += char;
    if (blank(char)) push();
  }
  push();
  // ⛔ A syllable whose word goes on: the next one in the line does not start a word.
  out.forEach((mark, index) => {
    const next = out[index + 1];
    mark.hyphen = next !== undefined ? !next.wordStart : line.endsWith('-');
  });
  return out;
}

/**
 * ⛔⛔ **The Lyric Lane's lines under a track's notes** — the sheets' words (owner instructions 92
 * and 99; PRD FR-091, FR-109; Phase M4, TASK-391).
 *
 * The Lyric Lane is the one home of the words (owner, 2026-11-02, TASK-390), and each of its lines
 * has its own span and may carry its syllables' stamps. [`fitLines`] puts them under a track's
 * notes, a syllable an onset — the top note where notes stack — by the one page-side reading of
 * the marks (`marks.ts`): `-` between a word's syllables, `_` holding one over the next note.
 *
 * Carried from Freally Handscore's `src/lyrics/fit.ts` at `7949472`. ⚠ Its line-to-a-bar fit
 * (`fitLyrics`, held to the core by the goldens) and its own tokeniser went with its input path
 * (Phase M4's /simplify, ALT#2 and SIMP#3): nothing here reads a line any other way than the lane.
 */

import type { Placed, PlayedNote } from '../bindings/score';
import { PPQ } from '../score/state/transport';

import { marks } from './marks';

interface Onset {
  tick: number;
  noteId: number;
  end: number;
}

/** A part's onsets in time: where notes start together, and their top note. */
function onsets(notes: readonly PlayedNote[]): Onset[] {
  const sorted = [...notes].sort(
    (a, b) => a.startTick - b.startTick || b.pitch - a.pitch || a.id - b.id,
  );
  const out: Onset[] = [];
  for (const n of sorted) {
    if (out.at(-1)?.tick === n.startTick) continue;
    out.push({ tick: n.startTick, noteId: n.id, end: n.startTick + Math.max(1, n.lenTicks) });
  }
  return out;
}

/** A line of the Lyric Lane (`wavelyne_project::lyrics::LyricLine`, the page's `LyricLine`). */
export interface LaneLine {
  startTick: number;
  endTick: number;
  text: string;
  syllables: readonly { tick: number; text: string }[];
}

/**
 * How early a stamped syllable may be and still be its note's: a 64th. ⚠ A word stamped by ear
 * (an `.lrc`'s) lands a hair before the note it is sung on.
 */
const STAMP_SLACK = PPQ / 16;

/** The most syllables one lane line places: the lane's own bound (`MAX_SYLLABLES_PER_LINE`). */
const MAX_LINE_SYLLABLES = 256;

/**
 * ⛔⛔ **The Lyric Lane's lines under a track's notes** (Wavelyne's TASK-391) — the sheets' words.
 * Each line's syllables go on the onsets inside its own span (the top note where notes stack),
 * in order, one onset each:
 *
 * - **a line with stamps** (its `syllables`: the lane's, an `.lrc`'s word stamps): each on the
 *   first onset free at or after its stamp — a 64th early allowed — and before the next stamp;
 *   a stamp with none is not placed. Its word is told from the line's text: a syllable the text
 *   shows after a space begins one, and one the next continues gets its hyphen;
 * - **a line of text alone**: its words by the marks (`marks.ts`, the lane's own reading) — `-`
 *   between a word's syllables, `_` holding one over the next note — a syllable an onset; a hold
 *   before any syllable of the line holds nothing; what does not fit is left off.
 *
 * `line` is each syllable's line, by its place in `lines`.
 */
export function fitLines(lines: readonly LaneLine[], notes: readonly PlayedNote[]): Placed[] {
  const all = onsets(notes);
  const placed: Placed[] = [];
  lines.forEach((line, index) => {
    const here = all.filter((o) => o.tick >= line.startTick && o.tick < line.endTick);
    if (line.syllables.length > 0) {
      stamped(line, here, index, placed);
      return;
    }
    // Each syllable, then a hold (`null`) for each note it is held over.
    const wanted = marks(line.text)
      .flatMap((mark) => [mark, ...Array<null>(mark.holds).fill(null)])
      .slice(0, MAX_LINE_SYLLABLES);
    wanted.slice(0, here.length).forEach((token, j) => {
      const onset = here[j]!;
      if (token === null) {
        // A hold always follows its syllable, just placed: sung on over this note.
        const last = placed.at(-1)!;
        last.endTick = onset.end;
        last.held = true;
        return;
      }
      placed.push({
        text: token.syllable,
        noteId: onset.noteId,
        tick: onset.tick,
        endTick: onset.end,
        wordStart: token.wordStart,
        hyphen: token.hyphen,
        held: false,
        line: index,
      });
    });
    // ⚠ A word cut off by the line's last onset ends there: no hyphen to nothing.
    const last = placed.at(-1);
    if (last && last.line === index && wanted.length > here.length) last.hyphen = false;
  });
  return placed;
}

/**
 * A stamped line's syllables on `here`'s onsets, their words read from its text.
 *
 * ⛔ **And its holds** (TASK-395): a line the lane split from its marks has one stamp per mark
 * (`marks.ts`, the count `lyrics_craft` places), so each `_` holds its syllable on over the next
 * free onsets before the next stamp — `held`, the extender under the notes — and those notes take
 * no word. ⚠ This always set `held: false`: every split line lost its holds on the sheet.
 */
function stamped(line: LaneLine, here: readonly Onset[], index: number, out: Placed[]): void {
  const stamps = line.syllables.slice(0, MAX_LINE_SYLLABLES);
  const read = marks(line.text);
  // ⚠ Only where the stamps are the line's own marks: an `.lrc`'s pieces carry no holds.
  const holds = read.length === line.syllables.length ? read.map((mark) => mark.holds) : [];
  const text = line.text.toLowerCase();
  let cursor = 0;
  const words = stamps.map((syllable, i) => {
    const at = text.indexOf(syllable.text.trim().toLowerCase(), cursor);
    if (at < 0) return true;
    const begins = i === 0 || /\s/.test(line.text.slice(cursor, at));
    cursor = at + syllable.text.trim().length;
    return begins;
  });
  let free = 0;
  stamps.forEach((syllable, i) => {
    const until = stamps[i + 1]?.tick ?? line.endTick;
    while (free < here.length && here[free]!.tick < syllable.tick - STAMP_SLACK) free += 1;
    const onset = here[free];
    if (!onset || onset.tick >= Math.max(until, syllable.tick + 1)) return;
    free += 1;
    let endTick = onset.end;
    let held = false;
    for (let h = 0; h < (holds[i] ?? 0); h++) {
      const next = here[free];
      if (!next || next.tick >= until) break;
      endTick = next.end;
      held = true;
      free += 1;
    }
    out.push({
      text: syllable.text.trim(),
      noteId: onset.noteId,
      tick: onset.tick,
      endTick,
      wordStart: words[i]!,
      hyphen: i + 1 < stamps.length && !words[i + 1]!,
      held,
      line: index,
    });
  });
}

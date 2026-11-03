/**
 * Engraving (PRD FR-026, FR-074; owner instruction 58): one part as printed
 * sheet music, by rule from its notes — never AI — on a page in Freally
 * Flipcopy's printed look: the song's title in the dot-matrix print, the part
 * under it, `PAGE n/N` at the top right, toner-dark notes on white paper.
 *
 * VexFlow draws the notation: a clef per part (Melody and Counter treble,
 * Bassline bass, Chords a grand staff), the key signature (`keysig.ts`), the
 * time signature, four bars a system, beams by beat, stems by register,
 * accidentals per measure, ties and triplets. A part longer than a page runs
 * on to the next page.
 *
 * A part a guitar plays (PRD FR-061) is the treble clef an octave above its sound over its TAB,
 * the frets from the plan (`tab.ts`), a chord diagram where its chord changes.
 *
 * Words (owner instruction 92) sit under their staff, a syllable centred
 * under its note, hyphens between a word's syllables and a line after one held
 * over more notes (`src/lyrics/fit.ts` places them).
 *
 * The full score (owner instruction 104) is the same page with every part's
 * staves in each system — Melody, Counter, Chords (braced) and Bass — one
 * line down the system's left, bar lines through it, each part named at the
 * first system and shortened after.
 *
 * A song's sheet (PRD FR-116) knows its sections: each starts a system, under a
 * boxed rehearsal mark after a double bar line; a section the part sits out
 * whole is one multi-measure rest with its count; a section that would start
 * on a page's last system starts the next page. Without sections (the loop, a
 * classic) the page is as it always was.
 *
 * It returns the element map (PRD § 3 Indexes): where each note's heads are,
 * on which page, and where each measure's beats fall — what the highlights
 * and the playhead draw from (`highlight.ts`).
 *
 * # ⛔⛔ In Freally Wavelyne — Phase M4, TASK-391 (PRD FR-105)
 *
 * Carried from Freally Handscore's `src/sheets/engrave.ts` at `7949472`, and set on Wavelyne's
 * input alone ([`SheetMusic`], `track.ts`). ⚠ Handscore's own input path — its arrangement read
 * part by part, its fixed staff gaps and ragged last line, its import's page turn — was deleted in
 * M4's `/simplify` (ALT#2): no product code reached it, and every engraving change was made twice.
 *
 * - **Any MIDI track, any number of them** ([`SheetMusic`]'s `lines`): a sheet is a track, and the
 *   score every track, each staff its own however many play one part's kind ([`SheetLine`]).
 * - ⛔ **The metre map and the key map** ([`SheetTime`], `metre.ts`): each bar its own metre and
 *   key; the time signature printed where the metre changes, and the key signature — the old one
 *   cancelled — where the key does.
 * - **Treble, bass or grand staff from the track's range** ([`staffByRange`]).
 * - ⛔ **Multi-measure rests for any run of bars every staff rests through**, not only a section
 *   sat out whole — and never across a change of metre or key, which an engraver prints on the bar
 *   it comes in.
 * - **Where each column stands** (`Engraved.columns`): a bar or a multi-measure rest, its metre,
 *   its key, its page and its rehearsal mark — what a section navigator reads.
 * - ⛔ **Staves spaced by what they hold** ([`measure`], `ink.ts`; the PDF's eye check, 2026-11-02:
 *   a drum staff's hi-hats climbed into the staff above, their beams over it). The music is drawn
 *   once where nothing is kept, each staff far from the next, and every staff's ink measured over
 *   and under its lines — notes, stems, beams, ledger lines, ties, marks, a guitar's diagrams and
 *   its TAB's strums, the drums' sticking; then each staff stands at least [`INK_CLEAR`] under the
 *   ink of the one above, each system under the one before, the first under the page's header.
 *   The words go under their staff's lowest ink. The fixed gaps ([`plainLayout`]) are the least.
 *   ⚠ The reach is kept by the music it was measured for (`SheetInput.musicKey`, EFF#5): the same
 *   music in another theme or language is not measured again.
 * - ⛔ **A last line never narrower than its bars need** ([`systemsOf`]; the same eye check: a
 *   last line of four bars set in 40% of the page, the heads colliding). A last line holding as
 *   many bars as the line above (or a full line's four) is justified like it; one holding fewer
 *   sets each bar at the line above's spacing — on a one-line sheet, at the spacing a full line
 *   gives the same bars. Never VexFlow's least, where the heads touch.
 * - ⛔ **Engraved a step at a time** ([`engraving`], EFF#6): its setting out, its measuring, then
 *   each page — so a sheet engraved at idle moments never blocks the page for the whole song.
 */

import { Flow } from 'vexflow/bravura';
import type {
  Formatter as VFFormatter,
  RenderContext,
  StaveNote as VFStaveNote,
} from 'vexflow/bravura';

import type { PartKind, Placed, PlayedNote } from '../bindings/score';
import { lastAtOrBefore } from '../lib/sorted';
import { PPQ } from '../score/state/transport';
import { canDotDraw, drawDotText, dotTextWidth } from './dotFont';
import { vexPitch, type KeySignature } from './keysig';
import { drumKey, drumVoices, markedKey, type KitMark } from './drums';
import type { BarLine, SheetSection, Sig } from './metre';
import { playheadX } from './measures';
import { PAGE_H, PAGE_W } from './page';
import { quantize, type Measure, type NotationEvent } from './quantize';
import { DIAGRAM_ROOM } from './chordDiagram';
import { ASCENT, DESCENT, inkContext } from './ink';
import {
  TAB_GAP,
  TabWriter,
  fingerHeads,
  fretStaff,
  tabContext,
  tabHeight,
  tabNote,
  type FretStaff,
  type Fretted,
  type TabMark,
} from './tab';

export type { SheetSection } from './metre';

/** The page in VexFlow's units: A4 portrait (1 : 1.414) — `page.ts`'s, which the stage reads. */
export { PAGE_H, PAGE_W } from './page';
const MARGIN = 36;
/**
 * The notation's size on the page: a staff about 7 mm tall on A4, as printed
 * music is (VexFlow's own staff is twice that at this page width).
 */
export const MUSIC_SCALE = 0.62;
/**
 * A full score's: about 5.6 mm, as scores print their staves smaller — every
 * part's onsets share each bar's width, and the generation's bars should fit a
 * page or two.
 */
export const SCORE_SCALE = 0.5;
const BARS_PER_SYSTEM = 4;
/** A one-line staff: treble, bass, or a grand staff split at middle C. */
export type LineStaff = 'treble' | 'bass' | 'grand';

/**
 * ⛔ **A track's staff from its range** (Wavelyne's TASK-391): the treble when nine notes in ten
 * sit at G3 or above — two ledger lines under the staff at most — the bass when nine in ten sit
 * at F4 or below, and a grand staff split at middle C for a track that spans both (a keyboard's
 * two hands, a pad's wide chords). ⚠ Not Handscore's import rule (its middle note), which set a
 * keyboard part from C2 to C6 on one treble staff of ledger lines (deleted with its input, ALT#2).
 */
export function staffByRange(notes: readonly PlayedNote[]): LineStaff {
  if (notes.length === 0) return 'treble';
  const pitches = notes.map((n) => n.pitch).sort((x, y) => x - y);
  const at = (q: number) => pitches[Math.min(pitches.length - 1, Math.floor(q * pitches.length))]!;
  if (at(0.1) >= 55) return 'treble';
  if (at(0.9) <= 65) return 'bass';
  return 'grand';
}

const FIRST_SYSTEM_Y = 104;
const FOOT = 28;
/** Where the page's header ends (its rule's foot, page units): the first staff's ink stays under it. */
const HEADER_FOOT = 89;
/** A rehearsal mark's size and how far above its staff it sits (notation units). */
const MARK_SIZE = 14;
const MARK_Y = 4;
/** The narrowest a multi-measure rest is set. */
const MM_REST_WIDTH = 150;

/** What a staff prints: a part, or the Drums (PRD FR-140). */
export type StaffPart = PartKind | 'drums';

/** A sheet: one part's, the drums', or the full score of them all (owner instruction 104). */
export type SheetKind = StaffPart | 'score';

/**
 * ⛔ **One line of music a sheet sets** (Wavelyne's TASK-391): a track, on its staff or
 * staves.
 */
export interface SheetLine {
  /** Which line it is: its staves are grouped, braced and named by it (a track's id). */
  id: string;
  /** How it is set: a part's rules (a guitar's Chords get diagrams), or the drums'. */
  kind: StaffPart;
  notes: PlayedNote[];
  /** Its staff: the treble, the bass, a grand staff — or the drum staff. A fretted line is its
   * clef over its TAB whatever this says. */
  staff: LineStaff | 'drums';
  /** Its name in a score's left margin, in full at the first system and short after. */
  name?: string;
  short?: string;
  /** The fretting plan it is set over its TAB by (PRD FR-061). */
  fretted?: Fretted | undefined;
  /** The words sung to it, each on its note. */
  lyrics?: Placed[] | undefined;
  /** The drums' sticking by note (R, L, RF, LF), under the drum staff. */
  sticking?: Map<number, string> | undefined;
  /** The kit's marks by note (FR-154). */
  marks?: Map<number, KitMark> | undefined;
}

/** ⛔ **The time a sheet is set in** (`metre.ts`): its bars, each its metre, and each bar's key. */
export interface SheetTime {
  bars: readonly BarLine[];
  /** One a bar: the key it is written in. */
  keys: readonly KeySignature[];
  /** The ticks its bars span. */
  loopTicks: number;
}

/** ⛔ **What an Wavelyne sheet sets**: its lines and its time. */
export interface SheetMusic {
  lines: SheetLine[];
  time: SheetTime;
}

/** What a sheet prints. */
export interface SheetInput {
  /** The song's title: the project's name. */
  title: string;
  /** The sheet's name (a track's, the score's), in the producer's language. */
  partName: string;
  kind: SheetKind;
  /** `PAGE n/N`, in the producer's language. */
  pageLabel: (page: number, pages: number) => string;
  /** A line under the sheet's name (key, tempo, metre). */
  detail: string;
  colours: SheetColours;
  /** A song's sections, in order (PRD FR-116). */
  sections?: SheetSection[] | undefined;
  /** A lead sheet's chord symbols over its top staff (PRD FR-131), each by its tick. */
  symbols?: [number, string][] | undefined;
  /** ⛔ Its lines and its time (`track.ts`). */
  music: SheetMusic;
  /**
   * ⛔ The full score's note ids (`track.ts`' `scoreInput`): track `trackId`'s note `id` is engraved
   * — its heads, its TAB number, its words — as `id + noteOffsets.get(trackId)`, so no two tracks'
   * notes share an id. Absent on every other sheet: its ids are its track's own.
   */
  noteOffsets?: ReadonlyMap<string, number>;
  /**
   * ⛔ What the music, its sections and its symbols were made from — the caller's revisions
   * (`components/sheets/engraving.ts`: the entry's): the measuring pass's reach is kept by it
   * (M4's `/simplify`, EFF#5), so the same music in another theme or language, its colours and
   * words all that changed, is not measured again. Absent: measured every time.
   */
  musicKey?: string;
}

export interface SheetColours {
  paper: string;
  ink: string;
}

/** A note head on a page, in the page's units. */
export interface HeadBox {
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A measure on a page: its span of ticks, its staves' top and bottom, and its beats' x. */
export interface MeasureBox {
  page: number;
  start: number;
  end: number;
  top: number;
  bottom: number;
  /** `(tick, x)` from the measure's first note to its end, rising. */
  points: [number, number][];
}

/** A sung syllable on a page (page units), and when it is sung. */
export interface SyllableBox {
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  tick: number;
  endTick: number;
  /** The notes it is sung on: its onset's, and those it is held over. */
  ids: number[];
}

/**
 * ⛔ **What a sheet set across its systems, left to right** (Wavelyne's TASK-391): a bar, or a
 * multi-measure rest of `bars` — its first bar (from 0) and tick, its metre and key, its page,
 * and its rehearsal mark.
 */
export interface ColumnBox {
  bar: number;
  bars: number;
  start: number;
  sig: [number, number];
  /** VexFlow's key (`Eb`). */
  key: string;
  page: number;
  mark?: string;
}

export interface Engraved {
  pages: number;
  heads: Map<number, HeadBox[]>;
  measures: MeasureBox[];
  syllables: SyllableBox[];
  /**
   * Where a page's top half ends (page units), for the half-page turn (FR-116): a
   * measure below it is in the bottom half, every head of it below too. 0 when a page
   * holds one system.
   */
  split: number;
  /** Each fretted note's number on the TAB (FR-061): its string (0 the lowest) and fret. */
  tabs: Map<number, TabMark>;
  /** ⛔ Each column as set (Wavelyne's TASK-391). */
  columns: ColumnBox[];
}

/**
 * One staff of a part: its part, its clef, its own quantised measures, and its words by note —
 * or the drums': the hands' measures, the feet's beside them, and the sticking by note.
 */
interface Staff {
  /** The line it sets (`SheetLine.id`): a grand staff's two, a guitar's staff and TAB, share it. */
  line: string;
  part: StaffPart;
  clef: 'treble' | 'bass' | 'percussion' | 'tab';
  measures: Measure[];
  feet?: Measure[];
  lyrics?: Map<number, Placed>;
  sticking?: Map<number, string>;
  /** The kit's marks by note (FR-154). */
  marks?: Map<number, KitMark>;
  /** A guitar's staff and its TAB: the plan they are set from (FR-061). */
  fretted?: FretStaff;
  /** The line's notes: whose syllables it holds. */
  notes: PlayedNote[];
  /** The line's own names, where it brings them (Wavelyne's tracks). */
  names?: [string, string];
}

/** A staff's voices: its own, or a drum staff's two — the hands' stems up, the feet's down. */
function voicesOf(staff: Staff): { measures: Measure[]; stem?: 1 | -1 }[] {
  return staff.feet
    ? [
        { measures: staff.measures, stem: 1 },
        { measures: staff.feet, stem: -1 },
      ]
    : [{ measures: staff.measures }];
}

/**
 * ⛔ A line's staves over `time`: one, a grand staff split at middle C, the drum staff — or, as a
 * guitar plays it (`fretted`, FR-061), a staff written an octave above its sound over its TAB.
 */
export function stavesFor(line: SheetLine, time: SheetTime): Staff[] {
  const { bars, loopTicks } = time;
  const base = { line: line.id, part: line.kind, notes: line.notes };
  if (line.staff === 'drums') {
    const { hands, feet } = drumVoices(line.notes, { bars, loopTicks });
    return [{ ...base, clef: 'percussion', measures: hands, feet }];
  }
  const fretted = line.fretted;
  if (fretted) {
    // Written an octave above its sound: a guitar's treble clef, a bass's bass clef.
    const written = line.notes.map((n) => ({ ...n, pitch: n.pitch + 12 }));
    const measures = quantize(written, bars, loopTicks);
    const plan = fretStaff(measures, fretted);
    return [
      { ...base, clef: fretted.bass ? 'bass' : 'treble', measures, fretted: plan },
      { ...base, clef: 'tab', measures, fretted: plan },
    ];
  }
  if (line.staff === 'grand') {
    return [
      {
        ...base,
        clef: 'treble',
        measures: quantize(
          line.notes.filter((n) => n.pitch >= 60),
          bars,
          loopTicks,
        ),
      },
      {
        ...base,
        clef: 'bass',
        measures: quantize(
          line.notes.filter((n) => n.pitch < 60),
          bars,
          loopTicks,
        ),
      },
    ];
  }
  return [{ ...base, clef: line.staff, measures: quantize(line.notes, bars, loopTicks) }];
}

/** A line's staves, its words, sticking and marks on them, and its names. */
function lineStaves(line: SheetLine, time: SheetTime): Staff[] {
  const out = stavesFor(line, time);
  const names: [string, string] | undefined =
    line.name === undefined ? undefined : [line.name, line.short ?? line.name];
  for (const staff of out) {
    if (names) staff.names = names;
    if (staff.part === 'drums') {
      if (line.sticking?.size) staff.sticking = line.sticking;
      if (line.marks?.size) staff.marks = line.marks;
      continue;
    }
    if (staff.clef === 'tab') continue;
    if (line.lyrics?.length) staff.lyrics = new Map(line.lyrics.map((p) => [p.noteId, p]));
  }
  return out;
}

/** From one staff's top to the next's: a score's more, for its ledger lines between parts. */
const staffGap = (count: number) => (count > 2 ? 88 : 80);

/** Room under a staff for its words; their baseline under its bottom line, their size, a letter's width. */
const LYRIC_ROOM = 34;
const LYRIC_BELOW = 30;
const LYRIC_SIZE = 12;
const LYRIC_LETTER = 6.4;
/** The least room between two syllables. */
const LYRIC_SPACE = 8;
const wordWidth = (text: string) => text.length * LYRIC_LETTER;
/**
 * The drums' sticking: its size, a letter's width, and its baselines under the staff — the
 * hands' on a line, the feet's (stems down to there) on the next.
 */
const STICK_SIZE = 9;
const STICK_LETTER = 5.6;
const STICK_HANDS = 26;
const STICK_FEET = 36;
/** A chord symbol's size, and its baseline over its staff's top line. */
const SYMBOL_SIZE = 13;
const SYMBOL_ABOVE = 14;

/** The room under a staff for its words or its sticking. */
const under = (staff: Staff) => (staff.lyrics || staff.sticking ? LYRIC_ROOM : 0);

/** The room over a guitar's staff for its chord diagrams (FR-061), where it has any. */
const over = (staff: Staff) =>
  staff.clef !== 'tab' && staff.fretted?.diagrams.size ? DIAGRAM_ROOM : 0;

/**
 * Each staff's top within its system: the gap between staves (a guitar's TAB further down), room
 * under one with words and over one with chord diagrams.
 */
function staffTops(parts: Staff[]): number[] {
  const gap = staffGap(parts.length);
  let y = 0;
  return parts.map((staff, s) => {
    y += over(staff);
    const top = y;
    y += (parts[s + 1]?.clef === 'tab' ? TAB_GAP : gap) + under(staff);
    return top;
  });
}

/** How tall one system is: a staff, a grand staff, a score's, a guitar's — and their words. */
function systemHeight(parts: Staff[]): number {
  const last = parts.length - 1;
  const lastStaff = parts[last]!;
  const words = under(lastStaff);
  if (parts.length === 1) return 100 + words;
  const lastHeight =
    lastStaff.clef === 'tab' && lastStaff.fretted
      ? tabHeight(lastStaff.fretted.plan.strings)
      : staffGap(parts.length);
  return staffTops(parts)[last]! + lastHeight + 10 + words;
}

/** Where a sheet's staves stand in each system, and how tall a system is (notation units). */
interface Layout {
  /** Each staff's top — its stave's `y` — within its system. */
  tops: number[];
  /** From one system's top to the next's. */
  height: number;
  /** Each staff's words: their baseline under its bottom line. */
  words: number[];
}

/**
 * ⛔ The least the staves stand apart ([`fitted`]'s floor, Handscore's own gaps): a fixed gap from
 * staff to staff (more for words, a TAB, diagrams), the words at one depth.
 */
const plainLayout = (parts: Staff[]): Layout => ({
  tops: staffTops(parts),
  height: systemHeight(parts),
  words: parts.map(() => LYRIC_BELOW),
});

/** ⛔ The least room between one staff's ink and the next's (notation units: under a staff space). */
export const INK_CLEAR = 8;
/** The least room between a staff's lowest ink and the tops of its words' letters. */
const LYRIC_CLEAR = 3;
/** A word's letters over and under its baseline (`LYRIC_SIZE` pt: `ink.ts`' own reckoning). */
const LYRIC_ASCENT = ((LYRIC_SIZE * 4) / 3) * ASCENT;
const LYRIC_DESCENT = ((LYRIC_SIZE * 4) / 3) * DESCENT;
/** How far apart the measuring pass stands its staves: far past any ink a staff spreads. */
const APART = 10_000;

/** How high and low a staff's ink reaches, from its stave's `y` (none drawn: ±∞). */
interface Reach {
  high: number;
  low: number;
}

/** A staff's top and bottom lines, from its stave's `y`. */
function linesOf(staff: Staff): [number, number] {
  const stave =
    staff.clef === 'tab'
      ? new Flow.TabStave(0, 0, 10, { num_lines: staff.fretted!.plan.strings })
      : new Flow.Stave(0, 0, 10);
  return [stave.getYForLine(0), bottomLine(stave)];
}

/**
 * ⛔ **The staves spaced by what they hold** (Wavelyne's): each staff at least [`INK_CLEAR`] under
 * the ink of the staff above — a drum staff's hi-hats and their beams, a guitar's low notes over
 * the TAB's strums, the words — each system under the last's ink, the first staff's under the
 * page's header; its words under its lowest ink. `plain`'s gaps are the least.
 */
function fitted(parts: Staff[], plain: Layout, reach: Reach[], scale: number): Layout {
  const lines = parts.map(linesOf);
  const over = parts.map((_, s) => Math.max(0, lines[s]![0] - reach[s]!.high));
  const notes = parts.map((_, s) => Math.max(0, reach[s]!.low - lines[s]![1]));
  // The words under the staff's lowest ink, never higher than the least layout sets them.
  const words = parts.map((staff, s) =>
    staff.lyrics ? Math.max(LYRIC_BELOW, notes[s]! + LYRIC_CLEAR + LYRIC_ASCENT) : LYRIC_BELOW,
  );
  const under = parts.map((staff, s) =>
    staff.lyrics ? Math.max(notes[s]!, words[s]! + LYRIC_DESCENT) : notes[s]!,
  );
  /** From staff `s`'s top down to the foot of its ink, and from the top of its ink. */
  const foot = (s: number) => lines[s]![1] + under[s]! + INK_CLEAR;
  const head = (s: number) => lines[s]![0] - over[s]!;
  const tops = [plain.tops[0]!];
  for (let s = 1; s < parts.length; s++) {
    const before = tops[s - 1]!;
    tops.push(
      Math.max(before + plain.tops[s]! - plain.tops[s - 1]!, before + foot(s - 1) - head(s)),
    );
  }
  // The first staff's ink under the page's header.
  const lower = Math.max(
    0,
    HEADER_FOOT / scale + INK_CLEAR - (FIRST_SYSTEM_Y / scale + tops[0]! + head(0)),
  );
  const placed = tops.map((top) => top + lower);
  const last = parts.length - 1;
  const height = Math.max(
    plain.height + placed[last]! - plain.tops[last]!,
    placed[last]! + foot(last) - placed[0]! - head(0),
  );
  return { tops: placed, height, words };
}

/** The names' size, and a sans-serif letter's width at it (an estimate the same on any backend). */
const NAME_SIZE = 12;
const NAME_LETTER = 7.4;

/** A staff's name in a score: its line's own, in full or short (none for a line without). */
const nameOf = (staff: Staff, short: boolean): string | undefined => staff.names?.[short ? 1 : 0];

/** Room at a score's system's left for its parts' names: full at the first, short after. */
function nameRoom(input: SheetInput, parts: Staff[], system: number): number {
  if (input.kind !== 'score') return 0;
  const names = parts.map((staff) => nameOf(staff, system > 0));
  if (names.some((name) => name === undefined)) return 0;
  const longest = Math.max(...names.map((name) => name!.length));
  return longest * NAME_LETTER + 26;
}

/** Systems `height` tall that fit on a page, at notation scale `scale`. */
const perPage = (height: number, scale: number) =>
  Math.max(1, Math.floor((PAGE_H - FIRST_SYSTEM_Y - FOOT) / scale / height));

/** Sharps or flats in each VexFlow key: what a system's opening takes in width. */
const ACCIDENTALS: Record<string, number> = {
  C: 0,
  G: 1,
  D: 2,
  A: 3,
  E: 4,
  B: 5,
  'F#': 6,
  'C#': 7,
  F: 1,
  Bb: 2,
  Eb: 3,
  Ab: 4,
  Db: 5,
  Gb: 6,
  Cb: 7,
};

/** A bar's breathing room either side of its notes. */
const BAR_PADDING = 22;
/** A time signature's width, at a system's opening or on the bar the metre changes on. */
const TIME_SIG_ROOM = 26;

/** A metre as VexFlow writes it: `7/8`. */
const metreOf = (sig: Sig) => `${sig[0]}/${sig[1]}`;

/** Whether bar `m`'s metre is printed: the first bar's, and any bar the metre changes on. */
const metreShown = (time: SheetTime, m: number) =>
  m === 0 || metreOf(time.bars[m]!.sig) !== metreOf(time.bars[m - 1]!.sig);

/** Whether the key changes on bar `m`. */
const keyChanges = (time: SheetTime, m: number) =>
  m > 0 && time.keys[m]!.vexKey !== time.keys[m - 1]!.vexKey;

/**
 * Each staff's words' least width in each bar (syllables side by side): one sweep over its words
 * (M4's `/simplify`, EFF#12), never every word for every bar.
 */
function wordRoom(staff: Staff): number[] | null {
  if (!staff.lyrics) return null;
  const out = staff.measures.map(() => 0);
  for (const p of staff.lyrics.values()) {
    const m = lastAtOrBefore(staff.measures, p.tick, (bar) => bar.start);
    const bar = staff.measures[m];
    if (bar && p.tick < bar.start + bar.length) out[m]! += wordWidth(p.text) + LYRIC_SPACE;
  }
  return out;
}

/** The narrowest each bar's notes can be set, every staff together. */
function minWidths(parts: Staff[], time: SheetTime): number[] {
  const room = parts.map(wordRoom);
  return parts[0]!.measures.map((_, m) => {
    const [num, den] = time.bars[m]!.sig;
    const sig = time.keys[m]!;
    const groups = parts.map((staff) =>
      voicesOf(staff).map(({ measures, stem }) =>
        new Flow.Voice({ num_beats: num, beat_value: den })
          .setMode(Flow.Voice.Mode.SOFT)
          .addTickables(
            measures[m]!.events.map((e) =>
              staff.clef === 'tab' ? tabNote(e, staff.fretted!) : staffNote(e, staff, sig, stem),
            ),
          ),
      ),
    );
    const voices = groups.flat();
    const pitched = groups
      .filter((_, s) => parts[s]!.clef !== 'percussion' && parts[s]!.clef !== 'tab')
      .flat();
    if (pitched.length) Flow.Accidental.applyAccidentals(pitched, sig.vexKey);
    const formatter = new Flow.Formatter();
    for (const group of groups) formatter.joinVoices(group);
    // A bar with words is at least as wide as its syllables side by side.
    const words = room.map((widths) => widths?.[m] ?? 0);
    return Math.max(formatter.preCalculateMinTotalWidth(voices), ...words);
  });
}

/**
 * What a sheet sets across its systems, left to right: a bar, or a section the
 * part sits out whole as one multi-measure rest (`bars` > 1) — with the
 * rehearsal mark over a section's first, and a double bar line closing a
 * section another follows (PRD FR-116).
 */
interface Column {
  /** Its first measure. */
  m: number;
  bars: number;
  mark?: string;
  double?: boolean;
}

/** Whether every staff rests through bar `m`. */
const silentBar = (parts: Staff[], m: number) =>
  parts.every((staff) => staff.measures[m]!.events.every((e) => !e.keys.length));

/**
 * Bars `from` to `to` that every staff rests through, as multi-measure rests — ⛔ broken where
 * the metre or the key changes, which is printed on its own bar; a run of one is its bar.
 */
function restColumns(from: number, to: number, time: SheetTime): Column[] {
  const out: Column[] = [];
  let first = from;
  for (let m = from + 1; m <= to; m++) {
    if (m === to || metreShown(time, m) || keyChanges(time, m)) {
      if (m - first >= 2) out.push({ m: first, bars: m - first });
      else for (let b = first; b < m; b++) out.push({ m: b, bars: 1 });
      first = m;
    }
  }
  return out;
}

/** `parts`' columns: a bar each, but for a run of bars every staff rests through. */
function columnsOf(parts: Staff[], sections: SheetSection[], time: SheetTime): Column[] {
  const count = parts[0]!.measures.length;
  const out: Column[] = [];
  /** Bars `from` to `to` as columns: a bar each, or a silent run's rest. */
  const plain = (from: number, to: number) => {
    let m = from;
    while (m < to) {
      if (!silentBar(parts, m)) {
        out.push({ m, bars: 1 });
        m++;
        continue;
      }
      let end = m;
      while (end < to && silentBar(parts, end)) end++;
      out.push(...restColumns(m, end, time));
      m = end;
    }
  };
  let m = 0;
  for (const section of sections) {
    const start = Math.min(section.startBar, count);
    if (start > m) plain(m, start);
    m = Math.max(m, start);
    const end = Math.min(count, section.startBar + section.bars);
    const first = out.length;
    const silent =
      end - m >= 2 &&
      parts.every((staff) =>
        staff.measures.slice(m, end).every((bar) => bar.events.every((e) => !e.keys.length)),
      );
    if (silent) {
      out.push(...restColumns(m, end, time));
      m = end;
    } else if (end > m) {
      plain(m, end);
      m = end;
    }
    if (out.length > first) out[first]!.mark = section.label;
  }
  if (m < count) plain(m, count);
  for (let c = 1; c < out.length; c++) if (out[c]!.mark !== undefined) out[c - 1]!.double = true;
  return out;
}

/**
 * The systems: up to four bars each (PRD FR-026), fewer where the bars' notes
 * would not fit or a section starts (`breaks`) — and each bar's width, its
 * share of the line by how much it holds. `opening(c)` is column `c`'s room for
 * a system's clef, key and metre; `change(c)` its room for a metre or key that
 * changes on it inside a system.
 *
 * ⛔ The last line: never a bar narrower than its line above would set it (Handscore's kept a
 * short one ragged, at VexFlow's least, where heads touch): a last line holding as many bars as
 * that line (or four) is justified like the others; one holding fewer takes that line's spacing,
 * its bars as wide as the same bars there — with no line above, the spacing a full line gives them.
 */
function systemsOf(
  min: number[],
  opening: (column: number) => number,
  change: (column: number) => number,
  room: (system: number) => number,
  scale: number,
  breaks: (column: number) => boolean,
): { first: number; widths: number[] }[] {
  const line = (PAGE_W - 2 * MARGIN) / scale;
  const out: { first: number; widths: number[] }[] = [];
  /** The line before: its bars, and its bars' widths over their least. */
  let before: { count: number; stretch: number } | null = null;
  let first = 0;
  while (first < min.length) {
    const inner = line - room(out.length);
    let count = 0;
    let need = opening(first);
    while (
      first + count < min.length &&
      count < BARS_PER_SYSTEM &&
      (count === 0 ||
        (need + min[first + count]! + change(first + count) + BAR_PADDING <= inner &&
          !breaks(first + count)))
    ) {
      need += min[first + count]! + BAR_PADDING + (count === 0 ? 0 : change(first + count));
      count++;
    }
    const last = first + count >= min.length;
    const held = min.slice(first, first + count).reduce((sum, w) => sum + w + BAR_PADDING, 0);
    let spare = Math.max(0, inner - need);
    if (last && count < BARS_PER_SYSTEM && (before === null || count < before.count)) {
      // ⛔ Fewer bars than the line above: each at its spacing — or, alone, a full line's.
      const bar = held / count;
      const full = Math.min(
        BARS_PER_SYSTEM,
        Math.max(count, Math.floor((inner - opening(first)) / bar)),
      );
      const stretch = before?.stretch ?? Math.max(1, (inner - opening(first)) / (full * bar));
      spare = Math.min(spare, held * (stretch - 1));
    }
    before = { count, stretch: (held + spare) / held };
    const widths = min
      .slice(first, first + count)
      .map(
        (w, i) =>
          w +
          BAR_PADDING +
          (spare * (w + BAR_PADDING)) / held +
          (i === 0 ? opening(first) : change(first + i)),
      );
    out.push({ first, widths });
    first += count;
  }
  return out;
}

/** The page's paper and its header, drawn with VexFlow's context. */
function header(ctx: RenderContext, input: SheetInput, page: number, pages: number): void {
  const { ink, paper } = input.colours;
  ctx.save();
  ctx.setFillStyle(paper);
  ctx.fillRect(0, 0, PAGE_W, PAGE_H);
  ctx.setFillStyle(ink);
  const title = input.title.toUpperCase();
  const big = { dot: 2.2, gap: 0.65 };
  const small = { dot: 1.1, gap: 0.35 };
  const x = MARGIN + 4;
  const top = 26;
  // The dot print where it can draw the words; the page's own font where it cannot.
  const dots = (text: string, at: number, y: number, s: typeof big) => {
    if (canDotDraw(text)) {
      drawDotText(
        {
          fillRect: (a: number, b: number, c: number, d: number) => ctx.fillRect(a, b, c, d),
        } as unknown as CanvasRenderingContext2D,
        text,
        at,
        y,
        s,
        () => 0.5,
      );
    } else {
      ctx.setFont('sans-serif', (s.dot + s.gap) * 7 * 1.15, 'bold');
      ctx.fillText(text, at, y + (s.dot + s.gap) * 7);
    }
  };
  dots(title, x, top, big);
  const marker = input.pageLabel(page + 1, pages).toUpperCase();
  const markerWidth = canDotDraw(marker) ? dotTextWidth(marker, small) : marker.length * 7;
  dots(marker, PAGE_W - MARGIN - 4 - markerWidth, top, small);
  ctx.setFont('sans-serif', 11, 'bold');
  ctx.fillText(input.partName, x, top + 40);
  ctx.setFont('sans-serif', 9, 'normal');
  ctx.fillText(input.detail, x, top + 54);
  ctx.fillRect(MARGIN, top + 62, PAGE_W - 2 * MARGIN, 0.8);
  ctx.restore();
}

/**
 * Draw the notation at its printed size from here on: a scaled group on SVG
 * (VexFlow's own `scale` would rescale the header too), a scaled context on a
 * canvas. Returns how to end it.
 */
function beginMusic(ctx: RenderContext, scale: number): () => void {
  const group = ctx.openGroup('music') as unknown;
  if (group instanceof Element) {
    group.setAttribute('transform', `scale(${scale})`);
    return () => ctx.closeGroup();
  }
  ctx.save();
  ctx.scale(scale, scale);
  return () => ctx.restore();
}

/** A drum voice's rests: the hands' high, the feet's low (FR-140). */
const DRUM_REST: Record<1 | -1, string> = { 1: 'e/5', [-1]: 'e/4' };

/** The kit's mark on a head: the first of its notes' (FR-154). */
const markOf = (key: { ids: number[] }, marks: Map<number, KitMark> | undefined) => {
  if (!marks) return undefined;
  for (const id of key.ids) {
    const mark = marks.get(id);
    if (mark) return mark;
  }
  return undefined;
};

/**
 * One event as VexFlow's note: on a drum staff, each piece's place and head, its voice's stem —
 * and, while the kit plays, its marks (FR-154): a rimshot's slashed head, a cross-stick's circled
 * x, a ghost note in brackets, an accent its mark.
 */
export function staveNote(
  event: NotationEvent,
  clef: Staff['clef'],
  sig: KeySignature,
  stem?: 1 | -1,
  marks?: Map<number, KitMark>,
): VFStaveNote {
  const rest = event.keys.length === 0;
  const drums = clef === 'percussion';
  const keys = rest
    ? [drums ? DRUM_REST[stem ?? 1] : clef === 'treble' ? 'b/4' : 'd/3']
    : event.keys.map((k) =>
        drums ? markedKey(drumKey(k.pitch).key, markOf(k, marks)) : vexPitch(k.pitch, sig),
      );
  // ⚠ `align_center` only where it is set: VexFlow reads an absent field, never `undefined`.
  const note = new Flow.StaveNote({
    keys,
    duration: `${event.value}${rest ? 'r' : ''}`,
    clef,
    ...(stem ? { stem_direction: stem } : { auto_stem: true }),
    // A whole bar's rest sits in the middle of its bar.
    ...(rest && event.value === 'w' ? { align_center: true } : {}),
  });
  if (event.dots) Flow.Dot.buildAndAttach([note], { all: true });
  if (drums && event.keys.some((k) => drumKey(k.pitch).open))
    note.addModifier(new Flow.Articulation('ah').setPosition(Flow.Modifier.Position.ABOVE), 0);
  if (drums && marks && !rest) {
    event.keys.forEach((k, i) => {
      if (!markOf(k, marks)?.ghost) return;
      note.addModifier(new Flow.Parenthesis(Flow.Modifier.Position.LEFT), i);
      note.addModifier(new Flow.Parenthesis(Flow.Modifier.Position.RIGHT), i);
    });
    if (event.keys.some((k) => markOf(k, marks)?.accent)) {
      const side = stem === -1 ? Flow.Modifier.Position.BELOW : Flow.Modifier.Position.ABOVE;
      note.addModifier(new Flow.Articulation('a>').setPosition(side), 0);
    }
  }
  return note;
}

/** A staff's note for `event` — a guitar's with its fretting fingers by the heads (FR-061). */
function staffNote(
  event: NotationEvent,
  staff: Staff,
  sig: KeySignature,
  stem?: 1 | -1,
): VFStaveNote {
  const note = staveNote(event, staff.clef, sig, stem, staff.marks);
  if (staff.fretted) fingerHeads(note, event, staff.fretted);
  return note;
}

/** A staff's bottom line: its fifth, or a TAB's last. */
const bottomLine = (stave: InstanceType<typeof Flow.Stave>) =>
  stave.getYForLine(stave.getNumLines() - 1);

/** Each metre's beam groups, asked of VexFlow once. */
function beamGroups(): (sig: Sig) => ReturnType<typeof Flow.Beam.getDefaultBeamGroups> {
  const known = new Map<string, ReturnType<typeof Flow.Beam.getDefaultBeamGroups>>();
  return (sig) => {
    const name = metreOf(sig);
    let groups = known.get(name);
    if (!groups) {
      groups = Flow.Beam.getDefaultBeamGroups(name);
      known.set(name, groups);
    }
    return groups;
  };
}

/** One pass of `engrave` over every system. */
interface Pass {
  /** The context page `page` is drawn on. */
  context: (page: number) => RenderContext;
  /** Where the staves stand. */
  layout: Layout;
  /** Each system's page and its place down it. */
  place: (system: number) => { page: number; slot: number };
  /**
   * ⛔ The measuring pass: the music alone — no paper, no header, no names, no system-long lines,
   * no words (they are set under what it finds) — and nothing it maps is kept, nor worked out
   * (M4's `/simplify`, EFF#5): no heads, no TAB numbers, no columns, no measures' points.
   */
  measuring: boolean;
}

/** What a pass maps (the pages' pass; the measuring pass maps nothing). */
type Drawn = Pick<Engraved, 'heads' | 'measures' | 'syllables' | 'tabs' | 'columns'>;

/** A step-by-step engraving run to its end at once. */
function run<T>(steps: Generator<void, T>): T {
  for (;;) {
    const step = steps.next();
    if (step.done) return step.value;
  }
}

/**
 * ⛔ The measuring pass's reach, by the music it was measured for (`SheetInput.musicKey`, EFF#5),
 * the newest last: the most kept is [`MOST_REACHES`].
 */
const reaches = new Map<string, Reach[]>();
const MOST_REACHES = 32;

/** `notes`' places ordered by their start (a tie by their place), kept for each list of notes. */
const byStart = new WeakMap<readonly PlayedNote[], number[]>();

/**
 * The notes of `notes` struck from `from` up to `to` — a syllable's: its onset's and those it is
 * held over — in `notes`' own order. ⛔ A search, never a scan of every note (EFF#12).
 */
function struckFrom(notes: readonly PlayedNote[], from: number, to: number): number[] {
  let order = byStart.get(notes);
  if (!order) {
    order = notes
      .map((_, i) => i)
      .sort((a, b) => notes[a]!.startTick - notes[b]!.startTick || a - b);
    byStart.set(notes, order);
  }
  // ⚠ Ticks are whole: the first at or after `from` is the one after the last before it.
  const out: number[] = [];
  for (
    let k = lastAtOrBefore(order, from - 1, (i) => notes[i]!.startTick) + 1;
    k < order.length && notes[order[k]!]!.startTick < to;
    k++
  )
    out.push(order[k]!);
  return out.sort((a, b) => a - b).map((i) => notes[i]!.id);
}

/**
 * Engrave `input` onto `pages` contexts (`context(page)` gives each page's,
 * already sized to `PAGE_W × PAGE_H` units). Every page is drawn.
 */
export function engrave(input: SheetInput, context: (page: number) => RenderContext): Engraved {
  return run(engraving(input, context));
}

/**
 * ⛔ **`engrave`, a step at a time** (M4's `/simplify`, EFF#6): it stops after setting out the
 * systems, after measuring their ink, and after each page — the Sheets panel's desk engraves a
 * whole song at idle moments a step each, never one long task (`components/sheets/engraving.ts`).
 */
export function* engraving(
  input: SheetInput,
  context: (page: number) => RenderContext,
): Generator<void, Engraved> {
  const { time } = input.music;
  const score = input.kind === 'score';
  const parts = input.music.lines.flatMap((line) => lineStaves(line, time));
  if (parts.length === 0) {
    // ⚠ Nothing to set: one bar of rest on the treble, so a sheet is never a blank page.
    parts.push(...lineStaves({ id: '', kind: 'melody', notes: [], staff: 'treble' }, time));
  }
  const fretted = parts.some((staff) => staff.clef === 'tab');
  const scale = score ? SCORE_SCALE : MUSIC_SCALE;
  const margin = MARGIN / scale;
  const room = (system: number) => nameRoom(input, parts, system);
  const columns = columnsOf(parts, input.sections ?? [], time);
  const min = minWidths(parts, time);
  const keyRoom = (key: KeySignature) => 9 * (ACCIDENTALS[key.vexKey] ?? 0);
  const systems = systemsOf(
    columns.map((c) => (c.bars > 1 ? MM_REST_WIDTH : min[c.m]!)),
    (c) => {
      const m = columns[c]!.m;
      return 34 + keyRoom(time.keys[m]!) + (metreShown(time, m) ? TIME_SIG_ROOM : 0);
    },
    (c) => {
      const m = columns[c]!.m;
      if (m === 0) return 0;
      const metre = metreShown(time, m) ? TIME_SIG_ROOM : 0;
      const key = keyChanges(time, m)
        ? keyRoom(time.keys[m]!) + keyRoom(time.keys[m - 1]!) + 10
        : 0;
      return metre + key;
    },
    room,
    scale,
    (c) => columns[c]!.mark !== undefined,
  );
  yield;
  // The half-page turn's line and the pages, once the systems are placed (`draw` reads them).
  let half = 0;
  let split = 0;
  let pages = 1;
  // Page units from the notation's.
  const u = (v: number) => v * scale;

  /** ⛔ One pass over every system: the measuring pass's, or the pages' (a step a page). */
  function* draw(pass: Pass): Generator<void, Drawn> {
    const { layout, measuring } = pass;
    const heads = new Map<number, HeadBox[]>();
    const tabs = new Map<number, TabMark>();
    // A TAB's numbers, slurs, strums and diagrams, written on from measure to measure.
    const writers = parts.map((staff) =>
      staff.clef === 'tab' && staff.fretted ? new TabWriter(staff.fretted) : null,
    );
    const syllables: SyllableBox[] = [];
    const measures: MeasureBox[] = [];
    const set: ColumnBox[] = [];
    const groupsOf = beamGroups();
    // Ties waiting for the next note of their staff, and those already halved at a system's end.
    const open: (VFStaveNote | null)[] = parts.map(() => null);
    const crossing: boolean[] = parts.map(() => false);
    let lastPage = -1;
    // The next chord symbol to print (a lead sheet's).
    let symbol = 0;
    let ctx = pass.context(0);
    // How to end the page's scaled notation (a holder: it is set inside the loop).
    const ending: { end: (() => void) | null } = { end: null };

    for (const [system, { first, widths }] of systems.entries()) {
      const { page, slot } = pass.place(system);
      /** Note `id`'s head (or TAB number) at `box`, for the highlight. */
      const head = (id: number, box: HeadBox) => {
        const list = heads.get(id) ?? [];
        list.push(box);
        heads.set(id, list);
        if (half && slot >= half) split = Math.min(split, box.y);
      };
      if (page !== lastPage) {
        // ⛔ A page done: the next is the next step.
        if (lastPage >= 0 && !measuring) yield;
        ending.end?.();
        ctx = pass.context(page);
        if (fretted) tabContext(ctx, input.colours.paper);
        if (!measuring) header(ctx, input, page, pages);
        ending.end = beginMusic(ctx, scale);
        ctx.setFillStyle(input.colours.ink);
        ctx.setStrokeStyle(input.colours.ink);
        lastPage = page;
      }
      const y = FIRST_SYSTEM_Y / scale + slot * layout.height;
      // The syllables this system writes, for their hyphens and lines once it is set.
      const written: Written[] = [];
      const firstMeasure = measures.length;
      let x = margin + room(system);
      widths.forEach((width, offset) => {
        const col = columns[first + offset]!;
        const m = col.m;
        const opens = offset === 0;
        const bar = time.bars[m]!;
        const sig = time.keys[m]!;
        const [num, den] = bar.sig;
        if (!measuring) {
          set.push({
            bar: m,
            bars: col.bars,
            start: bar.start,
            sig: [num, den],
            key: sig.vexKey,
            page,
            ...(col.mark === undefined ? {} : { mark: col.mark }),
          });
        }
        const column = parts.map((staff, s) => {
          const stave =
            staff.clef === 'tab'
              ? new Flow.TabStave(x, y + layout.tops[s]!, width, {
                  num_lines: staff.fretted!.plan.strings,
                })
              : new Flow.Stave(x, y + layout.tops[s]!, width);
          if (opens) {
            // A guitar's or a bass's staff sounds an octave under its notes: the "8" under its
            // clef (FR-061).
            if (staff.clef !== 'tab' && staff.fretted) stave.addClef(staff.clef, 'default', '8vb');
            else stave.addClef(staff.clef);
          }
          // A drum staff has no key (FR-140), nor a TAB.
          const pitched = staff.clef !== 'percussion' && staff.clef !== 'tab';
          if (opens && pitched) stave.addKeySignature(sig.vexKey);
          // ⛔ A key that changes inside a system: the new one, the old cancelled (TASK-391).
          else if (pitched && keyChanges(time, m))
            stave.addKeySignature(sig.vexKey, time.keys[m - 1]!.vexKey);
          // ⛔ The metre where it changes, the first bar's included (TASK-391).
          if (metreShown(time, m)) stave.addTimeSignature(metreOf(bar.sig));
          // The mark over the system's opening, as engravers set it, not over its first note.
          if (s === 0 && col.mark !== undefined)
            stave.setSection(col.mark, MARK_Y, stave.getX() - stave.getNoteStartX(), MARK_SIZE);
          if (col.double) stave.setEndBarType(Flow.Barline.type.DOUBLE);
          stave.setContext(ctx).draw();
          return stave;
        });
        const last = column.length - 1;
        const lastStave = column[last]!;
        // ⚠ Never measured: a system's own lines run from its top staff to its last.
        if (last > 0 && opens && !measuring) {
          // A grand staff's brace — the chords' — then one line down the system.
          parts.forEach((staff, s) => {
            const next = parts[s + 1];
            if (s < last && next && next.line === staff.line && next.clef !== 'tab') {
              new Flow.StaveConnector(column[s]!, column[s + 1]!)
                .setType('brace')
                .setContext(ctx)
                .draw();
            }
          });
          new Flow.StaveConnector(column[0]!, lastStave)
            .setType('singleLeft')
            .setContext(ctx)
            .draw();
        }
        if (last > 0 && !measuring) {
          // The bar line through the whole system.
          new Flow.StaveConnector(column[0]!, lastStave)
            .setType(col.double ? 'thinDouble' : 'singleRight')
            .setContext(ctx)
            .draw();
        }
        if (score && opens && !measuring) staffNames(ctx, parts, column, system, margin);
        if (col.bars > 1) {
          // A section sat out: one rest across the bar, its count over it, the playhead across.
          const start = Math.max(...column.map((stave) => stave.getNoteStartX()));
          column.forEach((stave, s) => {
            if (parts[s]!.clef === 'tab') return;
            new Flow.MultiMeasureRest(col.bars, { number_of_measures: col.bars })
              .setStave(stave)
              .setContext(ctx)
              .draw();
          });
          if (!measuring) {
            const from = parts[0]!.measures[m]!.start;
            const lastBar = parts[0]!.measures[m + col.bars - 1]!;
            const to = lastBar.start + lastBar.length;
            measures.push({
              page,
              start: from,
              end: to,
              top: u(column[0]!.getYForLine(0) - 8),
              bottom: u(bottomLine(lastStave) + 8),
              points: [
                [from, u(start)],
                [to, u(x + width - 4)],
              ],
            });
          }
          open.fill(null);
          x += width;
          return;
        }

        // The measure's voices — a drum staff's two on its one stave — formatted together so
        // the staves line up.
        const voices = parts.flatMap((staff, s) =>
          staff.clef === 'tab'
            ? []
            : voicesOf(staff).map(({ measures, stem }) => {
                const events = measures[m]!.events;
                const notes = events.map((e) => staffNote(e, staff, sig, stem));
                const voice = new Flow.Voice({ num_beats: num, beat_value: den })
                  .setMode(Flow.Voice.Mode.SOFT)
                  .addTickables(notes);
                return { voice, notes, events, stave: column[s]!, s, stem };
              }),
        );
        // A guitar's TAB (FR-061): its numbers in step with the staff over it.
        const tabVoices = parts.flatMap((staff, s) => {
          if (staff.clef !== 'tab') return [];
          const events = staff.measures[m]!.events;
          const notes = events.map((e) => tabNote(e, staff.fretted!));
          const voice = new Flow.Voice({ num_beats: num, beat_value: den })
            .setMode(Flow.Voice.Mode.SOFT)
            .addTickables(notes);
          return [{ voice, notes, events, stave: column[s]!, s }];
        });
        const pitched = voices.filter((v) => parts[v.s]!.clef !== 'percussion');
        if (pitched.length)
          Flow.Accidental.applyAccidentals(
            pitched.map((v) => v.voice),
            sig.vexKey,
          );
        const formatter: VFFormatter = new Flow.Formatter();
        const all = [...voices, ...tabVoices];
        parts.forEach((_, s) =>
          formatter.joinVoices(all.filter((v) => v.s === s).map((v) => v.voice)),
        );
        const start = Math.max(...all.map((v) => v.stave.getNoteStartX()));
        for (const v of all) v.stave.setNoteStartX(start);
        formatter.format(
          all.map((v) => v.voice),
          x + width - start - 10,
        );
        const beatGroups = groupsOf(bar.sig);
        for (const v of voices) {
          // A drum voice's beams keep its stems' way (FR-140).
          const beams = Flow.Beam.generateBeams(
            v.notes.filter((_, i) => !v.events[i]!.triplet),
            { groups: beatGroups, maintain_stem_directions: v.stem !== undefined },
          );
          // Triplets: a beat's worth bracketed, its eighths beamed when all are notes.
          const tuplets: InstanceType<typeof Flow.Tuplet>[] = [];
          let run: { note: VFStaveNote; event: NotationEvent }[] = [];
          let runTicks = 0;
          v.events.forEach((e, i) => {
            if (!e.triplet) return;
            run.push({ note: v.notes[i]!, event: e });
            runTicks += e.dur;
            if (runTicks < PPQ) return;
            const notes = run.map((r) => r.note);
            tuplets.push(new Flow.Tuplet(notes, { num_notes: 3, notes_occupied: 2 }));
            if (
              run.length > 1 &&
              run.every((r) => r.event.value === '8' && r.event.keys.length > 0)
            ) {
              beams.push(new Flow.Beam(notes));
            }
            run = [];
            runTicks = 0;
          });
          v.voice.draw(ctx, v.stave);
          for (const beam of beams) beam.setContext(ctx).draw();
          for (const tuplet of tuplets) tuplet.setContext(ctx).draw();
        }

        // Ties, and the element map.
        voices.forEach((v) => {
          const s = v.s;
          const staff = parts[s]!;
          v.events.forEach((e, i) => {
            const note = v.notes[i]!;
            if (e.keys.length === 0) {
              open[s] = null;
              return;
            }
            const tiedFrom = open[s];
            if (tiedFrom) {
              const indices = e.keys.map((_, k) => k);
              // From the system before: the tie's second half, from this system's start.
              new Flow.StaveTie({
                first_note: crossing[s] ? null : tiedFrom,
                last_note: note,
                first_indices: indices,
                last_indices: indices,
              })
                .setContext(ctx)
                .draw();
            }
            crossing[s] = false;
            open[s] = e.tie ? note : null;
            const props = note.getKeyProps();
            const headX = note.getNoteHeadBeginX();
            const headW = note.getGlyphWidth();
            if (!measuring) {
              e.keys.forEach((key, k) => {
                const headY = v.stave.getYForNote(props[k]!.line);
                for (const id of key.ids)
                  head(id, { page, x: u(headX - 2), y: u(headY - 6), w: u(headW + 4), h: u(12) });
              });
            }
            // The drums' hand and finger, under the staff below the note (FR-140).
            const stick = staff.sticking;
            const told = stick && e.keys.flatMap((key) => key.ids).map((id) => stick.get(id));
            const said = told?.find((label) => label !== undefined);
            if (said) {
              ctx.save();
              ctx.setFont('sans-serif', STICK_SIZE, 'bold');
              ctx.fillText(
                said,
                headX + headW / 2 - (said.length * STICK_LETTER) / 2,
                v.stave.getYForLine(4) + (v.stem === -1 ? STICK_FEET : STICK_HANDS),
              );
              ctx.restore();
            }
            // A brush's sweep (FR-154): a line on from its head to the voice's next note.
            const swept = e.keys.findIndex((key) => markOf(key, staff.marks)?.sweep);
            if (swept >= 0) {
              const y = v.stave.getYForNote(props[swept]!.line);
              const next = v.notes[i + 1];
              const from = headX + headW + 2;
              const to = next ? next.getNoteHeadBeginX() - 3 : v.stave.getNoteEndX() - 4;
              ctx.openGroup('sweep');
              ctx.save();
              ctx.setLineWidth(1.2);
              ctx.beginPath();
              ctx.moveTo(from, y);
              ctx.lineTo(Math.max(from + 6, to), y);
              ctx.stroke();
              ctx.restore();
              ctx.closeGroup();
            }
            // ⚠ Never measured: the words are set under what the measuring pass finds.
            if (measuring || !staff.lyrics) return;
            // The syllable sung on this note, where it begins (not on a tied continuation).
            const sung = e.keys
              .flatMap((key) => key.ids)
              .map((id) => staff.lyrics?.get(id))
              .find((p) => p && p.tick === e.tick);
            if (sung) {
              const width = wordWidth(sung.text);
              const centre = headX + headW / 2;
              const base = v.stave.getYForLine(4) + layout.words[s]!;
              // Centred under its note, unless that would touch the syllable before.
              const before = written.filter((w) => w.staff === s).at(-1);
              const left = Math.max(
                centre - width / 2,
                before ? before.right + LYRIC_SPACE / 2 : -Infinity,
              );
              ctx.save();
              ctx.setFont('serif', LYRIC_SIZE, 'normal');
              ctx.fillText(sung.text, left, base);
              ctx.restore();
              written.push({ placed: sung, staff: s, left, right: left + width, base });
              syllables.push({
                page,
                x: u(left - 1),
                y: u(base - LYRIC_SIZE),
                w: u(width + 2),
                h: u(LYRIC_SIZE + 4),
                text: sung.text,
                tick: sung.tick,
                endTick: sung.endTick,
                ids: struckFrom(staff.notes, sung.tick, sung.endTick),
              });
            }
          });
        });
        // The TAB, after its staff: each number lit with its head, under the same note's id.
        for (const t of tabVoices) {
          t.voice.draw(ctx, t.stave);
          writers[t.s]!.draw(
            ctx,
            t.notes,
            t.events,
            t.stave,
            column[t.s - 1]!,
            system,
            measuring
              ? () => undefined
              : (id, at, box) => {
                  head(id, { page, x: u(box.x), y: u(box.y), w: u(box.w), h: u(box.h) });
                  tabs.set(id, at);
                },
          );
        }
        const lead = voices[0]!;
        const measure = parts[0]!.measures[m]!;
        // Every staff's notes, by tick: the playhead passes each where it stands. ⚠ Not worked
        // out while measuring: a chord symbol's height is all that pass reads of it.
        const points: [number, number][] = [[measure.start, start]];
        if (!measuring) {
          const marks = new Map<number, number>();
          for (const v of voices) {
            v.events.forEach((e, i) => {
              if (e.tick > measure.start) marks.set(e.tick, v.notes[i]!.getAbsoluteX());
            });
          }
          for (const [tick, at] of [...marks.entries()].sort((p, q) => p[0] - q[0]))
            points.push([tick, at]);
        }
        // A lead sheet's chord symbols, each over where it is struck (they come in order).
        const symbols = input.symbols ?? [];
        while (symbols[symbol] && symbols[symbol]![0] < measure.start) symbol += 1;
        for (
          ;
          symbols[symbol] && symbols[symbol]![0] < measure.start + measure.length;
          symbol += 1
        ) {
          const [tick, name] = symbols[symbol]!;
          let p = 0;
          while (p + 1 < points.length && points[p + 1]![0] <= tick) p += 1;
          ctx.save();
          ctx.setFont('serif', SYMBOL_SIZE, 'bold');
          ctx.fillText(name, points[p]![1], lead.stave.getYForLine(0) - SYMBOL_ABOVE);
          ctx.restore();
        }
        if (!measuring) {
          // The bar's end: past its last note, at its bar line.
          points.push([
            measure.start + measure.length,
            Math.max(x + width - 4, points[points.length - 1]![1] + 4),
          ]);
          measures.push({
            page,
            start: measure.start,
            end: measure.start + measure.length,
            top: u(lead.stave.getYForLine(0) - 8),
            bottom: u(bottomLine(lastStave) + 8),
            points: points.map(([tick, at]) => [tick, u(at)] as [number, number]),
          });
        }
        x += width;
      });
      // A tie running on into the next system: its first half, to this system's end, as
      // engravers halve it (the next system may be on the next page).
      open.forEach((note, s) => {
        if (!note || system === systems.length - 1) return;
        const indices = note.getKeys().map((_, k) => k);
        new Flow.StaveTie({ first_note: note, first_indices: indices, last_indices: indices })
          .setContext(ctx)
          .draw();
        crossing[s] = true;
      });
      if (!measuring) joinWords(ctx, written, measures.slice(firstMeasure), x, scale);
    }
    ending.end?.();
    return { heads, measures, syllables, tabs, columns: set };
  }

  /**
   * ⛔ **The measuring pass**: every system drawn where nothing is kept — the music alone, each
   * staff [`APART`] from the next — and how far each staff's ink reaches over and under its stave.
   */
  const measure = (): Reach[] => {
    const reach: Reach[] = parts.map(() => ({ high: Infinity, low: -Infinity }));
    const top = FIRST_SYSTEM_Y / scale;
    const ink = new Flow.CanvasContext(
      inkContext((y) => {
        const s = Math.floor((y - top + APART / 2) / APART);
        const at = reach[s];
        if (!at) return;
        const within = y - top - s * APART;
        at.high = Math.min(at.high, within);
        at.low = Math.max(at.low, within);
      }),
    );
    run(
      draw({
        context: () => ink,
        layout: { tops: parts.map((_, s) => s * APART), height: 0, words: [] },
        place: () => ({ page: 0, slot: 0 }),
        measuring: true,
      }),
    );
    return reach;
  };

  // ⛔ Measured once for the music (EFF#5): another theme or language reads the reach kept.
  const kept = input.musicKey === undefined ? undefined : reaches.get(input.musicKey);
  let reach = kept?.length === parts.length ? kept : undefined;
  if (reach === undefined) {
    reach = measure();
    if (input.musicKey !== undefined) {
      reaches.delete(input.musicKey);
      reaches.set(input.musicKey, reach);
      for (const old of reaches.keys()) {
        if (reaches.size <= MOST_REACHES) break;
        reaches.delete(old);
      }
    }
    yield;
  }
  const layout = fitted(parts, plainLayout(parts), reach, scale);
  const onPage = perPage(layout.height, scale);
  // Each system's page and place down it: a section that would start on a page's last
  // system starts the next page (FR-116).
  const places: { page: number; slot: number }[] = [];
  let at = { page: 0, slot: 0 };
  for (const { first } of systems) {
    const late = onPage > 1 && at.slot === onPage - 1 && first > 0 && columns[first]!.mark;
    if (at.slot === onPage || late) at = { page: at.page + 1, slot: 0 };
    places.push({ ...at });
    at.slot++;
  }
  pages = at.page + 1;
  half = onPage > 1 ? Math.ceil(onPage / 2) : 0;
  // Under the top half's systems — raised over any head of the bottom half's reaching above it on
  // ledger lines (`head`), so the early turn never hides a note of the system being played.
  split = half ? FIRST_SYSTEM_Y + half * layout.height * scale : 0;
  const drawn = yield* draw({
    context,
    layout,
    place: (system) => places[system]!,
    measuring: false,
  });
  return { pages, split, ...drawn };
}

/** A syllable a system wrote: its staff, and where it stands (notation units). */
interface Written {
  placed: Placed;
  staff: number;
  left: number;
  right: number;
  base: number;
}

/**
 * A system's hyphens and lines: a hyphen between a word's syllables (after the
 * last, at a line's end, when the word goes on), and a line from a syllable held
 * over more notes to where it stops — engravers' extender, after a word's end.
 */
function joinWords(
  ctx: RenderContext,
  written: Written[],
  measures: MeasureBox[],
  end: number,
  scale: number,
): void {
  ctx.save();
  ctx.setFont('serif', LYRIC_SIZE, 'normal');
  written.forEach((w, i) => {
    const next = written.slice(i + 1).find((n) => n.staff === w.staff);
    if (w.placed.hyphen) {
      if (!next) ctx.fillText('-', w.right + 3, w.base);
      else if (next.left - w.right > LYRIC_LETTER) {
        ctx.fillText('-', (w.right + next.left) / 2 - LYRIC_LETTER / 3, w.base);
      }
    } else if (w.placed.held) {
      const stop = measures.find((m) => w.placed.endTick > m.start && w.placed.endTick <= m.end);
      const reach = stop ? playheadX(stop, w.placed.endTick) / scale : end;
      const to = Math.min(reach, next ? next.left - 4 : end - 4);
      if (to - w.right > 4) ctx.fillRect(w.right + 2, w.base + 1, to - w.right - 2, 0.9);
    }
  });
  ctx.restore();
}

/**
 * A score system's part names, at the page's margin and centred on each
 * part's own staves (a grand staff's two together): in full at the first
 * system, short after.
 */
function staffNames(
  ctx: RenderContext,
  parts: Staff[],
  column: InstanceType<typeof Flow.Stave>[],
  system: number,
  margin: number,
): void {
  if (parts.some((staff) => nameOf(staff, system > 0) === undefined)) return;
  ctx.save();
  ctx.setFont('sans-serif', NAME_SIZE, system === 0 ? 'bold' : 'normal');
  parts.forEach((staff, s) => {
    if (s > 0 && parts[s - 1]!.line === staff.line) return;
    let end = s;
    while (end + 1 < parts.length && parts[end + 1]!.line === staff.line) end++;
    const middle = (column[s]!.getYForLine(0) + column[end]!.getYForLine(4)) / 2;
    const text = nameOf(staff, system > 0)!;
    ctx.fillText(text, margin, middle + 4);
  });
  ctx.restore();
}

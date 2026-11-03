/**
 * ⛔⛔ **A MIDI TRACK'S SHEET, AND A SCORE OF THEM — Wavelyne's own** — Phase M4, TASK-391,
 * TASK-392 (PRD FR-105, FR-106, § 8.11).
 *
 * What `sheets_get` answers (`src/score/lib/bridge-types.ts`' `TrackSheet`, `SongMaps`) made into
 * what the engraver sets (`engrave.ts`' `SheetInput`):
 *
 * - **a track's sheet** ([`trackInput`]): its line on the staff its range asks for
 *   (`staffByRange`) — or, a guitar's or a bass's, its clef 8vb over its TAB, the frets the
 *   stage's own plan — or the drum staff with its R / L / RF / LF sticking and the kit's marks;
 *   its words, the Lyric Lane's, under its notes (`lyrics/fit.ts`' `fitLines`);
 * - **the full score** ([`scoreInput`]): every track given, in the arrangement's order, each its
 *   own staff or staves and its own name, ⚠ the drums at the foot as scores stack them;
 * - **a lead sheet** ([`leadInput`]): a melody with its words, and over it the chord symbols of
 *   the track that plays the chords (Handscore's `symbols`, PRD FR-131).
 *
 * Every sheet is set **in the song's time** ([`timeFor`]): its bars from the metre map, each in
 * the key the key map gives it, from bar 1 to the bar its last note ends in — a score's to its
 * last track's — with a rehearsal mark at each section the markers open, and every run of bars
 * all its staves rest through as one multi-measure rest. Titled with the project's name, *page
 * n of N* at each page's top.
 *
 * ⛔ **Read only** (owner, 2026-11-02): nothing here writes; a sheet is a view of its track.
 */

import type { TFunction } from 'i18next';

import type { PlayedNote } from '../bindings/score';
import { fitLines } from '../lyrics/fit';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { kitMarks, kitSticking } from './drums';
import {
  staffByRange,
  type SheetColours,
  type SheetInput,
  type SheetLine,
  type SheetTime,
  type StaffPart,
} from './engrave';
import { rootName, scaleName } from './keysig';
import { barsOf, keysOf, sectionsOf, spanOf } from './metre';
import type { Fretted } from './tab';

/** One track's sheet as the store holds it: its id and what `sheets_get` sent. */
export interface TrackOf {
  trackId: string;
  sheet: TrackSheet;
}

/** The words every Wavelyne sheet prints, in the producer's language ([`sheetWords`]). */
export interface SheetWords {
  /** `PAGE n/N`. */
  pageLabel: (page: number, pages: number) => string;
  /** The line under the sheet's name: the opening key, tempo and metre. */
  detail: (maps: SongMaps) => string;
  /** A project with no name's title. */
  untitled: string;
  /** The full score's name. */
  score: string;
  /** A lead sheet's name. */
  lead: string;
}

/** How a sheet is set besides its music. */
export interface SheetOptions {
  /** The fretting fingers by a guitar's heads (the stage's finger numbers). */
  fingering?: boolean;
}

/** ⛔ The words, from the score namespace (`sheets.*`, `scale.*`): Handscore's own keys. */
export function sheetWords(t: TFunction): SheetWords {
  return {
    pageLabel: (n, total) => t('score:sheets.page', { n, total }),
    detail: (maps) => {
      const key = maps.keys[0];
      const metre = maps.metres[0];
      return t('score:sheets.detail', {
        key: rootName(key?.root ?? 0),
        scale: scaleName(t, key?.scale ?? 'major'),
        bpm: Math.round(maps.tempos[0]?.bpm ?? 120),
        meter: `${metre?.numerator ?? 4}/${metre?.denominator ?? 4}`,
      });
    },
    untitled: t('score:sheets.untitledSong'),
    score: t('score:sheets.score'),
    lead: t('score:sheets.lead'),
  };
}

/** The tick the last of `notes` ends on (1 with none). */
function endOf(lists: readonly (readonly PlayedNote[])[]): number {
  let end = 1;
  for (const notes of lists)
    for (const n of notes) end = Math.max(end, n.startTick + Math.max(1, n.lenTicks));
  return end;
}

/**
 * ⛔ **The time a sheet is set in**: the bars of the song's metre map from bar 1 to the one the
 * last of `notes` ends in, each in the key the key map gives it.
 */
export function timeFor(maps: SongMaps, ...notes: (readonly PlayedNote[])[]): SheetTime {
  const bars = barsOf(maps.metres, endOf(notes));
  return { bars, keys: keysOf(maps.keys, bars), loopTicks: spanOf(bars) };
}

/** A guitar's or a bass's plan as the TAB is set from it (FR-061); none for the rest. */
export function frettedOf(sheet: TrackSheet, fingering = false): Fretted | undefined {
  if ((sheet.family !== 'guitar' && sheet.family !== 'bass') || sheet.frets.length === 0)
    return undefined;
  return {
    frets: new Map(sheet.frets.map((f) => [f.noteId, f])),
    strokes: sheet.strokes,
    strings: sheet.fretted?.tuning.length ?? sheet.strings,
    fingering,
    bass: sheet.family === 'bass',
  };
}

/** What a track is set as: a drum kit's drums, else the part its stand plays it as. */
const kindOf = (sheet: TrackSheet): StaffPart =>
  sheet.family === 'drums' ? 'drums' : (sheet.plays ?? 'melody');

/** A track's name shortened for a score's later systems. */
const shortName = (name: string) => (name.length <= 6 ? name : `${name.slice(0, 5)}.`);

/** ⛔ **A track as one line of a sheet**: its staff, its plan, its words or its sticking. */
export function lineOf({ trackId, sheet }: TrackOf, options: SheetOptions = {}): SheetLine {
  const kind = kindOf(sheet);
  const line: SheetLine = {
    id: trackId,
    kind,
    notes: sheet.notes,
    staff: kind === 'drums' ? 'drums' : staffByRange(sheet.notes),
    name: sheet.name,
    short: shortName(sheet.name),
  };
  if (kind === 'drums') {
    if (sheet.kit) {
      line.sticking = kitSticking(sheet.kit);
      line.marks = kitMarks(sheet.kit);
    }
    return line;
  }
  const fretted = frettedOf(sheet, options.fingering ?? false);
  if (fretted) line.fretted = fretted;
  const words = sheet.lyrics ? fitLines(sheet.lyrics.lines, sheet.notes) : [];
  if (words.length) line.lyrics = words;
  return line;
}

/** The title every sheet of the song prints: the project's name. */
const titleOf = (maps: SongMaps, words: SheetWords) => maps.title.trim() || words.untitled;

/** What every sheet of the song shares. */
function common(
  maps: SongMaps,
  words: SheetWords,
  colours: SheetColours,
  time: SheetTime,
): Pick<SheetInput, 'title' | 'pageLabel' | 'detail' | 'colours' | 'sections'> {
  return {
    title: titleOf(maps, words),
    pageLabel: words.pageLabel,
    detail: words.detail(maps),
    colours,
    sections: sectionsOf(maps.markers, time.bars),
  };
}

/** ⛔ **One track's sheet** (TASK-391, TASK-392). */
export function trackInput(
  track: TrackOf,
  maps: SongMaps,
  words: SheetWords,
  colours: SheetColours,
  options: SheetOptions = {},
): SheetInput {
  const line = lineOf(track, options);
  const time = timeFor(maps, line.notes);
  return {
    ...common(maps, words, colours, time),
    partName: track.sheet.name,
    kind: line.kind,
    music: { lines: [line], time },
  };
}

/** `sheet` with every note id it names moved on by `by`: its notes, its frets and strokes, its kit's. */
function shifted(sheet: TrackSheet, by: number): TrackSheet {
  if (by === 0) return sheet;
  const id = (noteId: number) => noteId + by;
  return {
    ...sheet,
    notes: sheet.notes.map((note) => ({ ...note, id: id(note.id) })),
    frets: sheet.frets.map((fret) => ({ ...fret, noteId: id(fret.noteId) })),
    strokes: sheet.strokes.map((stroke) =>
      stroke.notes === undefined ? stroke : { ...stroke, notes: stroke.notes.map(id) },
    ),
    kit:
      sheet.kit === null
        ? null
        : {
            ...sheet.kit,
            events: sheet.kit.events.map((event) => ({
              ...event,
              noteId: id(event.noteId),
              layered: event.layered.map(id),
            })),
            notOnKit: sheet.kit.notOnKit.map(id),
            unplayable: sheet.kit.unplayable.map(id),
          },
  };
}

/**
 * ⛔ **Each track's note-id offset in the full score**: the first keeps its ids; each after it
 * starts past the highest id of the ones before — `sheets_get` numbers every track's notes from 0,
 * and a score keys its heads by id alone (`Engraved.heads`).
 */
function scoreOffsets(tracks: readonly TrackOf[]): Map<string, number> {
  const out = new Map<string, number>();
  let next = 0;
  for (const { trackId, sheet } of tracks) {
    let lowest = Infinity;
    let highest = -1;
    for (const note of sheet.notes) {
      lowest = Math.min(lowest, note.id);
      highest = Math.max(highest, note.id);
    }
    const by = sheet.notes.length === 0 ? 0 : Math.max(0, next - lowest);
    if (sheet.notes.length > 0) next = highest + by + 1;
    out.set(trackId, by);
  }
  return out;
}

/**
 * ⛔ **The full score of `tracks`**, in the order given — the arrangement's — each its own staff
 * or staves and named; the drums at the foot, as scores stack them.
 *
 * ⛔ **Its note ids are its own** (`SheetInput.noteOffsets`): each track's moved past the tracks'
 * before it in the order given — every place its sheet names a note with them — so a head lit is
 * one track's note, never every track's note of that number. A caller lighting the score adds
 * each track's offset to its ids (the reader's `soundingLines`).
 */
export function scoreInput(
  tracks: readonly TrackOf[],
  maps: SongMaps,
  words: SheetWords,
  colours: SheetColours,
  options: SheetOptions = {},
): SheetInput {
  const offsets = scoreOffsets(tracks);
  const lines = tracks.map(({ trackId, sheet }) =>
    lineOf({ trackId, sheet: shifted(sheet, offsets.get(trackId) ?? 0) }, options),
  );
  const ordered = [
    ...lines.filter((line) => line.kind !== 'drums'),
    ...lines.filter((line) => line.kind === 'drums'),
  ];
  const time = timeFor(maps, ...ordered.map((line) => line.notes));
  return {
    ...common(maps, words, colours, time),
    partName: words.score,
    kind: 'score',
    music: { lines: ordered, time },
    noteOffsets: offsets,
  };
}

/**
 * ⛔ **A lead sheet** (Handscore's PRD FR-131): `melody` on its staff with its words, and over it
 * the chord symbols of `chords` — the track that plays them, named for the key by the bridge
 * (`TrackSheet.symbols`) — or, with none, the melody's own.
 */
export function leadInput(
  melody: TrackOf,
  chords: TrackOf | null,
  maps: SongMaps,
  words: SheetWords,
  colours: SheetColours,
): SheetInput {
  const line = lineOf({ ...melody, sheet: { ...melody.sheet, frets: [] } });
  // ⚠ A lead sheet is a staff: never a TAB, never the drums'.
  if (line.kind === 'drums') line.staff = 'treble';
  const time = timeFor(maps, line.notes);
  return {
    ...common(maps, words, colours, time),
    partName: `${words.lead} · ${melody.sheet.name}`,
    kind: line.kind === 'drums' ? 'melody' : line.kind,
    symbols: (chords ?? melody).sheet.symbols,
    music: {
      lines: [{ ...line, kind: line.kind === 'drums' ? 'melody' : line.kind }],
      time,
    },
  };
}

/** ⛔ The tracks that get a sheet: every one that holds a note, in the order given (owner, 2026-11-02). */
export const withNotes = (tracks: readonly TrackOf[]): TrackOf[] =>
  tracks.filter((track) => track.sheet.notes.length > 0);

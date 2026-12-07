/**
 * ⛔⛔ **THE NOTES SOUNDING AT A TICK, AS THE SHEETS LIGHT THEM** — Phase M4, TASK-394 (PRD FR-108:
 * *the note lit at a tick is the one sounding*).
 *
 * ⛔ **The stage's rule itself** (`src/stage/sounding.ts`' `soundingOf` and `litTicks`, the
 * plugin's schedule's), the sheet's tracks adapted into it (M4's `/simplify`, ALT#11): every track
 * heard — ⛔ the mixer's own answer (`ChannelStrip.audible`, Rust's solo rule: mute wins, and while
 * any track is soloed only the soloed ones are) — each note from its start up to, not including,
 * its end; a drum hit lit for a sixteenth at least. `sounding.test.ts` holds the reader's answer to
 * the stage's at every tick.
 *
 * ⚠ **Read every frame the reader draws**, so it is a search, not a walk: each track's notes are
 * sorted once by their start, and a tick looks back from the last note started only as far as the
 * longest note could still be sounding.
 */

import { litTicks, soundingOf, type SoundingLine as Line } from '../../stage/sounding';
import type { TrackOf } from '../../sheets/track';

/** One track's notes as the highlight reads them: the stage's line, and whose. */
export interface SoundingLine extends Line {
  readonly trackId: string;
  /** The longest any of its notes is lit: how far back a tick looks. */
  readonly longest: number;
}

/**
 * Each of a sheet's tracks, ready to be asked what sounds — ⛔ its note ids as the sheet engraved
 * them: a full score's moved on by each track's `offsets` (`SheetInput.noteOffsets`, the engraver's
 * `scoreInput`), every other sheet's its track's own.
 */
export function soundingLines(
  tracks: readonly TrackOf[],
  offsets?: ReadonlyMap<string, number>,
): SoundingLine[] {
  return tracks.map(({ trackId, sheet }) => {
    const drums = sheet.family === 'drums';
    const by = offsets?.get(trackId) ?? 0;
    const notes = (
      by === 0 ? [...sheet.notes] : sheet.notes.map((n) => ({ ...n, id: n.id + by }))
    ).sort((a, b) => a.startTick - b.startTick || a.id - b.id);
    const longest = notes.reduce((most, note) => Math.max(most, litTicks(note, drums)), 0);
    return { trackId, notes, drums, longest };
  });
}

/**
 * ⛔ **The ids sounding at `tick`** on the tracks `heard` says the mixer hears (a track it has no
 * strip for is heard).
 */
export const soundingAtTick = (
  lines: readonly SoundingLine[],
  tick: number,
  heard: (trackId: string) => boolean,
): Set<number> =>
  soundingOf(
    lines.filter((line) => heard(line.trackId)),
    tick,
  );

/**
 * ⛔⛔ **A sheet's notes by the tag the engine plays them under** — step 4 (the owner's "Follow the
 * played notes", 2026-12-06; `src/lib/notesBridge.ts`). Each track's sheet says each of its notes'
 * tags as `[tick, pitch, tag]` (`TrackSheet.tags`); here they are paired with the notes the sheet
 * engraved — ⛔ by their identity in the score (their own tick and pitch), never by a playhead —
 * under the ids the sheet engraved them by (a full score's moved on by `offsets`).
 */
export interface TaggedNote {
  readonly id: number;
  /** Where the note stands in the score: its line, its page and its section are found by it. */
  readonly tick: number;
  readonly trackId: string;
}

export function taggedNotes(
  tracks: readonly TrackOf[],
  offsets?: ReadonlyMap<string, number>,
): ReadonlyMap<number, TaggedNote> {
  const out = new Map<number, TaggedNote>();
  for (const { trackId, sheet } of tracks) {
    const by = offsets?.get(trackId) ?? 0;
    const tagAt = new Map<string, number>();
    for (const [tick, pitch, tag] of sheet.tags ?? []) tagAt.set(`${tick}:${pitch}`, tag);
    for (const note of sheet.notes) {
      const tag = tagAt.get(`${note.startTick}:${note.pitch}`);
      if (tag !== undefined) out.set(tag, { id: note.id + by, tick: note.startTick, trackId });
    }
  }
  return out;
}

/**
 * ⛔⛔ **What the engine is playing, as this sheet's notes**: the ids sounding on a track the mixer
 * lets be heard (`heard`), and the note of this sheet started most recently (`started`, last first
 * — [`startedSince`]), or `last` when none of this sheet's started since.
 */
export function playedOn(
  tagged: ReadonlyMap<number, TaggedNote>,
  playing: ReadonlySet<number>,
  started: readonly number[],
  last: TaggedNote | null,
  heard: (trackId: string) => boolean,
): { sounding: Set<number>; last: TaggedNote | null } {
  const sounding = new Set<number>();
  for (const tag of playing) {
    const note = tagged.get(tag);
    if (note !== undefined && heard(note.trackId)) sounding.add(note.id);
  }
  let newest = last;
  // ⚠ At the start of a run its first reading is only where the counts stand: the reader then
  // stands at the furthest note sounding, if one of this sheet's is.
  if (newest === null) {
    for (const tag of playing) {
      const note = tagged.get(tag);
      if (note !== undefined && heard(note.trackId) && (newest === null || note.tick > newest.tick))
        newest = note;
    }
  }
  for (const tag of started) {
    const note = tagged.get(tag);
    if (note !== undefined && heard(note.trackId)) {
      if (newest === null || newest.id !== note.id) newest = note;
      break;
    }
  }
  return { sounding, last: newest };
}

/** What [`standAt`] reads of an engraving: where each note's head is, and where each measure is. */
export interface Paper {
  readonly heads: ReadonlyMap<number, readonly { readonly page: number }[]>;
  readonly measures: readonly { readonly page: number; readonly start: number }[];
}

/** ⛔ Each page's last note, by its place in the score: the page turns once that has started. */
export function pageEnds(tagged: ReadonlyMap<number, TaggedNote>, paper: Paper): Map<number, number> {
  const ends = new Map<number, number>();
  for (const note of tagged.values()) {
    const page = paper.heads.get(note.id)?.[0]?.page;
    if (page !== undefined) ends.set(page, Math.max(ends.get(page) ?? 0, note.tick));
  }
  return ends;
}

/**
 * ⛔⛔ **Where the reader stands for the last note played** — its place in the score, or, once it
 * is its page's last note, the next page's first measure: *"turns the page when the page's last
 * note has been played"* (the owner's choice, 2026-12-06). A place in the score, never a time.
 */
export function standAt(paper: Paper, ends: ReadonlyMap<number, number>, note: TaggedNote | null): number {
  if (note === null) return 0;
  const page = paper.heads.get(note.id)?.[0]?.page;
  if (page === undefined || note.tick < (ends.get(page) ?? Infinity)) return note.tick;
  return paper.measures.find((each) => each.page === page + 1)?.start ?? note.tick;
}

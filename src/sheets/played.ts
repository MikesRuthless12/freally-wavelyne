/**
 * ⛔⛔ **FOLLOWING THE NOTES THE ENGINE PLAYS** — step 4 of the owner's choices of 2026-12-06
 * (*"Follow the played notes"*, *"Underline the note"*; Avid US 7,790,975 B2;
 * `docs/legal/decisions-2026-12-06.md` § 2): the rules the Sheets reader and the stage's stand share.
 * A sheet's notes are found by the tag the engine plays them under (`src/lib/notesBridge.ts`),
 * and the page stands at the score position of the last one — never a tick from a clock.
 *
 * ⚠ No VexFlow: the stage and the reader import it statically.
 */

/** A note of a sheet, by the tag the engine plays it under. */
export interface TaggedNote {
  readonly id: number;
  /** Where the note stands in the score: its line, its page and its section are found by it. */
  readonly tick: number;
  readonly trackId: string;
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
export function pageEnds(
  tagged: ReadonlyMap<number, TaggedNote>,
  paper: Paper,
): Map<number, number> {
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
export function standAt(
  paper: Paper,
  ends: ReadonlyMap<number, number>,
  note: TaggedNote | null,
): number {
  if (note === null) return 0;
  const page = paper.heads.get(note.id)?.[0]?.page;
  if (page === undefined || note.tick < (ends.get(page) ?? Infinity)) return note.tick;
  return paper.measures.find((each) => each.page === page + 1)?.start ?? note.tick;
}

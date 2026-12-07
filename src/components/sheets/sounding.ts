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
import type { TaggedNote } from '../../sheets/played';

export { pageEnds, playedOn, standAt, type Paper, type TaggedNote } from '../../sheets/played';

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

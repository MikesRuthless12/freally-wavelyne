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

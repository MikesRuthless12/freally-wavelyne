/**
 * ⛔⛔ **WHAT THE SHEETS PANEL SHOWS, IN THE TRAY'S ORDER** — Phase M4, TASK-393/394 (PRD § 8.11,
 * FR-107, FR-108).
 *
 * The owner's answers (2026-11-02, TASK-390): **every MIDI track that holds a note gets a sheet, in
 * the arrangement's order, no cap**; the full score holds them all; the reader's keys 1–9 open
 * the first nine sheets **in the tray's order, the full score first**. So the tray's order is the
 * full score, then each track as `sheets_get` lists it (`src/sheets/data.ts`) — a track past the
 * bound too, whose chip says why (*Error: a track that cannot be engraved names why*).
 *
 * And a **lead sheet** (TASK-395, the Lyric Lane's *Lead sheet* key): a track's melody, its words
 * under it, chord symbols over it — its own, or the first track's in the arrangement that strikes
 * chords, named on the reader. Not a chip: it is opened from the lane, never numbered.
 *
 * ⛔ **No VexFlow here** (`src/sheets/lazy.test.ts`): only types from the engraver's modules. The
 * tracks here keep `sheets_get`'s note ids; a full score's own are the engraver's (`scoreInput`).
 */

import type { StageTooMany, TrackSheet } from '../../score/lib/bridge-types';
import type { SheetsData, SheetTrack } from '../../sheets/data';
import type { TrackOf } from '../../sheets/track';

/** What a sheet of the panel is. */
export type SheetKind = 'score' | 'track' | 'lead';

/** One sheet the panel can show: the full score, a track's sheet, or a track's lead sheet. */
export interface SheetEntry {
  /** `score`, the track's id, or `lead:` and the track's id — the reader's name for it. */
  readonly id: string;
  readonly kind: SheetKind;
  /** The track it is (`null` for the score). */
  readonly trackId: string | null;
  /**
   * ⛔ What it is engraved from — the song's maps and every track it sets, each by the revision
   * `sheets_get` gave it: a new one, a new engraving; the same, the one already made.
   */
  readonly revision: string;
  /** The tracks it sets, in order, their notes numbered as `sheets_get` numbers them. */
  readonly tracks: readonly TrackOf[];
  /** A lead sheet's chords: the track they come from, or `null` for the melody's own. */
  readonly chords: TrackOf | null;
  /** Past the bound: why there is no sheet (the chip and the reader say so). */
  readonly tooMany: StageTooMany | null;
  /** ⚠ A lead sheet asked of a track with no notes to set: nothing engraves, the reader says why. */
  readonly noNotes?: true;
}

/** The lead sheet's id for `trackId`. */
export const leadId = (trackId: string) => `lead:${trackId}`;

/** The track a lead sheet's id names, or `null` for any other id. */
export const leadTrackOf = (id: string): string | null =>
  id.startsWith('lead:') ? id.slice('lead:'.length) : null;

/** A track of `sheets_get`'s that has its sheet. */
type HeldTrack = SheetTrack & { sheet: TrackSheet };

/** The tracks of `data` that have a sheet, in its order, each with its revision. */
const held = (data: SheetsData): HeldTrack[] =>
  data.tracks.filter((track): track is HeldTrack => track.sheet !== null);

/** A held track as the engraver takes it. */
const engraved = ({ trackId, sheet }: HeldTrack): TrackOf => ({ trackId, sheet });

/**
 * ⛔ **The tray's sheets, in its order**: the full score (while any track has a sheet), then every
 * track `sheets_get` lists, in the arrangement's order — one past the bound among them.
 */
export function trayEntries(data: SheetsData): SheetEntry[] {
  const song = data.song?.revision ?? '';
  const sheets = held(data);
  const out: SheetEntry[] = [];
  if (sheets.length > 0) {
    out.push({
      id: 'score',
      kind: 'score',
      trackId: null,
      revision: `score|${song}|${sheets.map((track) => `${track.trackId}:${track.revision}`).join(',')}`,
      tracks: sheets.map(engraved),
      chords: null,
      tooMany: null,
    });
  }
  for (const track of data.tracks) {
    out.push({
      id: track.trackId,
      kind: 'track',
      trackId: track.trackId,
      revision: `track|${song}|${track.trackId}:${track.revision}`,
      tracks: track.sheet === null ? [] : [{ trackId: track.trackId, sheet: track.sheet }],
      chords: null,
      tooMany: track.tooMany,
    });
  }
  return out;
}

/**
 * ⛔ **`trackId`'s lead sheet** (TASK-395): its melody with the Lyric Lane's words, and over it the
 * chord symbols it strikes itself — or, striking none, the first other track's in the
 * arrangement's order that does. ⚠ A track with no notes (an audio vocal, an empty MIDI track) has
 * none to set, and says so (`noNotes`); one past the bound says why (`tooMany`).
 */
export function leadEntry(data: SheetsData, trackId: string): SheetEntry {
  const song = data.song?.revision ?? '';
  const found = data.tracks.find((track) => track.trackId === trackId);
  const base = { id: leadId(trackId), kind: 'lead' as const, trackId, chords: null };
  if (found === undefined) {
    const none = { ...base, revision: `lead|${song}|${trackId}`, tracks: [], tooMany: null };
    // ⚠ Before the first answer nothing is known yet: not "no notes", only not here yet.
    return data.song === null ? none : { ...none, noNotes: true };
  }
  if (found.sheet === null) {
    return { ...base, revision: `lead|${song}|${trackId}`, tracks: [], tooMany: found.tooMany };
  }
  const melody: TrackOf = { trackId, sheet: found.sheet };
  const chords =
    found.sheet.symbols.length > 0
      ? undefined
      : held(data).find((other) => other.trackId !== trackId && other.sheet.symbols.length > 0);
  return {
    ...base,
    revision: `lead|${song}|${trackId}:${found.revision}|${
      chords === undefined ? '' : `${chords.trackId}:${chords.revision}`
    }`,
    tracks: [melody],
    chords: chords === undefined ? null : engraved(chords),
    tooMany: null,
  };
}

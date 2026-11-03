/**
 * ⛔⛔ **THE STAGE'S MUSIC DESK: THE SHEET OF THE TRACK IT PLAYS** — Phase M4, TASK-391
 * (`src/stage/LEFT-FOR-M4.md` steps 1–3; the owner, 2026-11-02: *the stage's music desk shows the
 * same sheets*).
 *
 * In Freally Handscore the desk stood the score and every part of the one song. Wavelyne's stage
 * plays ONE MIDI track (`stage_get`, TASK-372), so its desk stands that track's sheet — engraved
 * by the same rules as the Sheets panel's (`track.ts`), in the song's time, with its words — ⛔
 * **from the song the stage plays**: its notes, numbered as the stage numbers them, so the head
 * lit is always the note the stage's hands are playing; a guitar's TAB from the very plan the
 * hands play, whatever instrument the stage's header chose; and the drums' sticking from the
 * kit's plan, or — on the pads, with finger numbers on — each hit's hand and finger (Handscore's
 * FR-140).
 */

import type { LyricTrack } from '../bindings/LyricTrack';
import type { Arrangement, HandPlan } from '../bindings/score';
import type { SongMaps, TrackSheet } from '../score/lib/bridge-types';
import { isBassId } from '../stage/guitars/ids';
import { sticking } from './drums';
import type { SheetInput, SheetKind } from './engrave';
import type { PaperLook } from './look';
import { trackInput, type SheetWords } from './track';

/** What stands for the track, as the desk reads it: a piano, a guitar or a bass, or the drums. */
export type DeskStand =
  | { kind: 'piano' }
  | { kind: 'guitar'; asset: string; strings: number }
  | { kind: 'pads' }
  | { kind: 'kit' };

/** The followed track's song (`stage_get`'s), and what the desk prints beside it. */
export interface DeskSong {
  arrangement: Arrangement;
  handPlan: HandPlan;
}

/** ⛔ **The stage's song as a track's sheet** — the notes and the plan the stage plays. */
export function deskSheet(
  song: DeskSong,
  stand: DeskStand,
  name: string,
  lyrics: LyricTrack | null,
): TrackSheet {
  const a = song.arrangement;
  const drums = stand.kind === 'pads' || stand.kind === 'kit';
  const part = a.parts[0];
  const fretted = stand.kind === 'guitar';
  return {
    name,
    // A bass's sheet is the bass clef over its TAB.
    family: drums ? 'drums' : fretted ? (isBassId(stand.asset) ? 'bass' : 'guitar') : 'keys',
    plays: drums ? null : (part?.kind ?? 'melody'),
    strings: fretted ? stand.strings : 0,
    notes: drums ? (a.drums?.notes ?? []) : (part?.notes ?? []),
    fretted: null,
    frets: fretted ? song.handPlan.frets : [],
    strokes: fretted ? song.handPlan.strokes : [],
    kit: drums ? (song.handPlan.kit ?? null) : null,
    symbols: [],
    lyrics,
  };
}

/**
 * ⛔ **The desk's sheet**: the stage's song set as its track's sheet, its kind the desk's key.
 * `fingering`: the stage's finger numbers — the fretting fingers by a guitar's heads, and on the
 * pads each hit's hand and finger.
 */
export function deskInput(
  trackId: string,
  sheet: TrackSheet,
  song: DeskSong,
  stand: DeskStand,
  maps: SongMaps,
  words: SheetWords,
  look: PaperLook,
  fingering: boolean,
): { kind: SheetKind; input: SheetInput } {
  const track = { trackId, sheet };
  const input = trackInput(track, maps, words, look, { fingering });
  const [line] = input.music.lines;
  if (line && stand.kind === 'pads' && fingering && song.handPlan.pads.length) {
    // ⛔ On the pads, each hit's hand and finger (`R2`, `L1`), as Handscore's desk printed them.
    line.sticking = sticking(song.handPlan.pads);
  }
  return { kind: line?.kind ?? 'melody', input };
}

/**
 * ⛔ **What the desk's sheet is made from, by revision** (M4's `/simplify`, EFF#17) — never its
 * notes written out: the revisions the bridge already named each input by.
 */
export interface DeskMade {
  /** The stage's song (`stage_get`'s revision: the track's notes and plan, what stands for it). */
  song: string;
  /** The track's sheet as `sheets_get` named it (its words with it); `null` with none held. */
  sheet: string | null;
  /** The song's maps (`sheets_get`'s song revision). */
  maps: string;
  /** The track's name, what stands, the paper, the language and the finger numbers. */
  name: string;
  stand: DeskStand;
  look: PaperLook;
  language: string;
  fingering: boolean;
}

/** ⛔ What the desk was engraved from: a new key, a new engraving (a fader is none). */
export const deskKey = (made: DeskMade): string =>
  JSON.stringify([
    made.song,
    made.sheet,
    made.maps,
    made.name,
    made.stand,
    made.look,
    made.language,
    made.fingering,
  ]);

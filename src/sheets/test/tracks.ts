/**
 * ⛔ **The sheets' tests on Wavelyne's own input** (Phase M4 /simplify, ALT#2): what `sheets_get`
 * answers (`TrackSheet`, `SongMaps`) made into a sheet as the app makes it (`track.ts`), and engraved
 * to SVG pages as the PDF engraves it (`engraver.ts`' `engraveSvg`).
 *
 * Freally Handscore's fixtures — its styles' generations, its classics, its song — stay the music
 * the tests set: [`tracksOf`] reads one of its arrangements as the tracks and maps a project with
 * those parts would send (each part a track named for its kind, the drums a kit, the sections its
 * markers, its words one Lyric Lane line a bar).
 */

import type { Arrangement, PlayedNote } from '../../bindings/score';
import type { LyricTrack } from '../../bindings/LyricTrack';
import type { SongMaps, TrackSheet } from '../../score/lib/bridge-types';
import type { SheetSection } from '../metre';
import type { SheetWords, TrackOf } from '../track';

/** A sheet's words in English, as the tests read them. */
export const WORDS: SheetWords = {
  pageLabel: (n, total) => `PAGE ${n}/${total}`,
  detail: () => 'C major',
  untitled: 'Untitled',
  score: 'Full score',
  lead: 'Lead sheet',
};

/** White paper, toner ink: what the snapshots were engraved in. */
/* eslint-disable no-restricted-syntax -- a printed page's paper and toner, as the tests print it */
export const COLOURS = { paper: '#ffffff', ink: '#1b1a17' };
/* eslint-enable no-restricted-syntax */

/** A project's maps: 4/4 in C major at 120 BPM from bar 1, unless `more` says otherwise. */
export function mapsOf(more: Partial<SongMaps> = {}): SongMaps {
  return {
    ppq: 960,
    title: 'T',
    tempos: [{ tick: 0, bpm: 120, curve: 'instant' }],
    metres: [{ tick: 0, numerator: 4, denominator: 4 }],
    keys: [{ tick: 0, root: 0, scale: 'major' }],
    markers: [],
    ...more,
  };
}

/** A keyboard track's sheet of `notes`, played as its Melody, unless `more` says otherwise. */
export function keysSheet(notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet {
  return {
    name: 'Keys',
    family: 'keys',
    plays: 'melody',
    strings: 0,
    notes,
    fretted: null,
    frets: [],
    strokes: [],
    kit: null,
    symbols: [],
    lyrics: null,
    ...more,
  };
}

/** A drum track's sheet of `notes`, with no kit plan unless `more` gives one. */
export const drumSheet = (notes: PlayedNote[], more: Partial<TrackSheet> = {}): TrackSheet =>
  keysSheet(notes, { name: 'drums', family: 'drums', plays: null, ...more });

/** Rust's `str::lines`: split at newlines, a final one ending the last line, `\r` dropped. */
const linesOf = (text: string): string[] => {
  if (text === '') return [];
  const out = text.split('\n').map((l) => (l.endsWith('\r') ? l.slice(0, -1) : l));
  if (text.endsWith('\n')) out.pop();
  return out;
};

/** `text` as a Lyric Lane sheet for `trackId`: Handscore's line to a bar, each line its bar's span. */
export function laneOf(text: string, bar: number, trackId: string): LyricTrack {
  return {
    id: `words-${trackId}`,
    linkedTrackId: trackId,
    name: 'Words',
    lines: linesOf(text).map((line, i) => ({
      startTick: i * bar,
      endTick: (i + 1) * bar,
      text: line,
      syllables: [],
    })),
  };
}

/**
 * ⛔ **Handscore's arrangement as Wavelyne's tracks and maps**: each part a keyboard track named for
 * its kind and played as it, its words (where it has them) its Lyric Lane sheet; the drums a drum
 * track; its metre, key and tempo from bar 1; `sections` as markers on their first bars.
 */
export function tracksOf(
  a: Arrangement,
  title = 'T',
  sections: readonly SheetSection[] = [],
): { tracks: TrackOf[]; maps: SongMaps; bar: number } {
  const bar = a.loopTicks / a.bars;
  const tracks: TrackOf[] = a.parts.map((part) => {
    const words = a.lyrics.find((l) => l.part === part.kind);
    return {
      trackId: part.kind,
      sheet: keysSheet(part.notes, {
        name: part.kind,
        plays: part.kind,
        lyrics: words ? laneOf(words.text, bar, part.kind) : null,
      }),
    };
  });
  if (a.drums?.notes.length) tracks.push({ trackId: 'drums', sheet: drumSheet(a.drums.notes) });
  const maps = mapsOf({
    title,
    tempos: [{ tick: 0, bpm: a.bpm, curve: 'instant' }],
    metres: [{ tick: 0, numerator: a.timeSig[0], denominator: a.timeSig[1] }],
    keys: [{ tick: 0, root: a.keyRoot, scale: a.scale }],
    markers: sections.map((s, color) => ({ tick: s.startBar * bar, name: s.label, color })),
  });
  return { tracks, maps, bar };
}

/** Track `trackId` of `tracks`. */
export const trackOf = (tracks: readonly TrackOf[], trackId: string): TrackOf =>
  tracks.find((t) => t.trackId === trackId)!;

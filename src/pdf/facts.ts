/**
 * ⛔ **WHAT THE COVER SAYS: THE SONG'S FACTS, FROM THE SHEETS' OWN DATA** — Phase M4, TASK-396
 * (PRD FR-110: *a cover page (key, tempo, bars, note counts)*).
 *
 * Read from exactly what the sheets are set from (`sheets_get`'s `SongMaps` and tracks, the
 * score's bars), so the cover and the pages behind it cannot disagree:
 *
 * - **the key**, each mark of the key map with the bar it starts in; **the tempo** and **the time
 *   signature** the same way — the opening one, then each change and its bar;
 * - **the bars**: the full score's, bar 1 to the bar the last note ends in;
 * - **the notes**: the song's, and each track's (a kit's hits count as its notes), in the
 *   arrangement's order; a track past the sheets' bound is said, never dropped in silence.
 *
 * ⚠ **No VexFlow here**: the bars arrive as the engraver set them (its `SheetTime`).
 */

import type { TFunction } from 'i18next';

import type { Scale } from '../bindings/score';
import type { SongMaps, StageTooMany } from '../score/lib/bridge-types';
import { keyName } from '../sheets/keysig';
import { barIndexAt } from '../sheets/metre';
import type { CoverSection } from './cover';

/** ⛔ A key as the cover says it — `D Major` — in the sheets' one spelling (`keysig.ts`). */
export { keyName };

/** A bar of the sheets, as the engraver set it: where it starts and how long it is. */
export interface Bar {
  start: number;
  length: number;
}

/** One track the cover counts: its name and its notes, or — past the bound — how far past. */
export type CountedTrack =
  | { name: string; notes: number; tooMany?: undefined }
  | { name?: undefined; notes?: undefined; tooMany: StageTooMany };

/** What a value is from: bar 1, or the bar a change starts in. */
export interface FromBar<T> {
  bar: number;
  value: T;
}

/** The cover's facts. */
export interface CoverFacts {
  keys: FromBar<{ root: number; scale: Scale }>[];
  tempos: FromBar<number>[];
  metres: FromBar<[number, number]>[];
  bars: number;
  notes: number;
  tracks: CountedTrack[];
}

/**
 * ⛔ **The bar (from 1) `tick` falls in**; past the last bar, `null` — a change after the music
 * ends changes nothing printed.
 */
export function barAt(bars: readonly Bar[], tick: number): number | null {
  const last = bars[bars.length - 1];
  return last && tick < last.start + last.length ? barIndexAt(bars, tick) + 1 : null;
}

/** ⛔ Each mark from the bar it starts in: the first at bar 1, a later one where it falls. */
function fromBars<M extends { tick: number }, T>(
  marks: readonly M[],
  bars: readonly Bar[],
  value: (mark: M) => T,
  same: (a: T, b: T) => boolean,
): FromBar<T>[] {
  const out: FromBar<T>[] = [];
  for (const mark of [...marks].sort((a, b) => a.tick - b.tick)) {
    const bar = out.length === 0 ? 1 : barAt(bars, mark.tick);
    if (bar === null) continue;
    const next = { bar, value: value(mark) };
    const last = out[out.length - 1];
    // ⚠ Two marks in one bar: the later stands; the same value again is no change.
    if (last && last.bar === bar) out[out.length - 1] = next;
    else if (!last || !same(last.value, next.value)) out.push(next);
  }
  return out;
}

/** ⛔ **The cover's facts**, from the song's maps, its tracks (in order) and the score's bars. */
export function factsOf(
  maps: SongMaps,
  tracks: readonly CountedTrack[],
  bars: readonly Bar[],
): CoverFacts {
  return {
    keys: fromBars(
      maps.keys,
      bars,
      (k) => ({ root: ((k.root % 12) + 12) % 12, scale: k.scale }),
      (a, b) => a.root === b.root && a.scale === b.scale,
    ),
    tempos: fromBars(
      maps.tempos,
      bars,
      (t) => Math.round(t.bpm * 100) / 100,
      (a, b) => a === b,
    ),
    metres: fromBars(
      maps.metres,
      bars,
      (m): [number, number] => [m.numerator, m.denominator],
      (a, b) => a[0] === b[0] && a[1] === b[1],
    ),
    bars: bars.length,
    notes: tracks.reduce((sum, track) => sum + (track.notes ?? 0), 0),
    tracks: [...tracks],
  };
}

/**
 * ⛔ **The cover's sections**, in the producer's language: the song (key, tempo, time
 * signature, bars, notes) and the notes per track. `count` writes a number as the language
 * writes it.
 */
export function coverSections(
  facts: CoverFacts,
  t: TFunction,
  count: (n: number) => string,
): CoverSection[] {
  /** The opening value, then each change from its bar. */
  const changes = <T>(marks: FromBar<T>[], say: (value: T) => string) =>
    marks
      .map(({ bar, value }, i) =>
        i === 0 ? say(value) : t('score:pdf.fromBar', { value: say(value), bar: count(bar) }),
      )
      .join('; ');
  const key = (mark: { root: number; scale: Scale }) => keyName(t, mark);
  const song: [string, string][] = [
    [t('score:pdf.keyScale'), changes(facts.keys, key) || key({ root: 0, scale: 'major' })],
    [t('score:pdf.tempo'), changes(facts.tempos, (bpm) => `${count(bpm)} BPM`) || '120 BPM'],
    [t('score:pdf.meter'), changes(facts.metres, ([n, d]) => `${n}/${d}`) || '4/4'],
    [t('score:pdf.bars'), count(facts.bars)],
    [t('score:pdf.notes'), count(facts.notes)],
  ];
  const tracks = facts.tracks.map((track): [string, string] =>
    track.tooMany
      ? [
          '',
          t('score:pdf.leftOut', {
            notes: count(track.tooMany.notes),
            most: count(track.tooMany.most),
          }),
        ]
      : [track.name, count(track.notes)],
  );
  return [
    { heading: t('score:pdf.song'), rows: song },
    { heading: t('score:pdf.perTrack'), rows: tracks },
  ];
}

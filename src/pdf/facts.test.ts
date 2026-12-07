/**
 * ⛔ **The cover's facts** (TASK-396): the key, the tempo and the time signature with each change
 * from its bar, the bars, the notes and each track's — read from the sheets' own maps and bars,
 * so the cover and the pages behind it cannot disagree.
 */

import { describe, expect, it } from 'vitest';

import i18n from '../i18n';
import type { SongMaps } from '../score/lib/bridge-types';
import { barsOf } from '../sheets/metre';
import { barAt, coverSections, factsOf, type CountedTrack } from './facts';

const t = i18n.t.bind(i18n);
const count = (n: number) => new Intl.NumberFormat('en').format(n);

/** A 4/4 → 7/8 → 3/4 song, as TASK-391 engraves it bar for bar. */
const MAPS: SongMaps = {
  ppq: 960,
  title: 'Odd',
  tempos: [
    { tick: 0, bpm: 120, curve: 'instant' },
    { tick: 0, bpm: 110, curve: 'instant' },
    { tick: 4 * 3840, bpm: 110, curve: 'instant' },
    { tick: 4 * 3840 + 2 * 3360, bpm: 92.5, curve: 'linear' },
  ],
  metres: [
    { tick: 0, numerator: 4, denominator: 4 },
    { tick: 4 * 3840, numerator: 7, denominator: 8 },
    { tick: 4 * 3840 + 4 * 3360, numerator: 3, denominator: 4 },
  ],
  keys: [
    { tick: 0, root: 9, scale: 'natural_minor' },
    { tick: 4 * 3840, root: 0, scale: 'major' },
  ],
  markers: [],
};
const END = 4 * 3840 + 4 * 3360 + 4 * 2880;
const BARS = barsOf(MAPS.metres, END);

describe('the cover’s facts', () => {
  it('finds the bar a tick falls in, and none past the music', () => {
    expect(BARS).toHaveLength(12);
    expect(barAt(BARS, 0)).toBe(1);
    expect(barAt(BARS, 3839)).toBe(1);
    expect(barAt(BARS, 3840)).toBe(2);
    expect(barAt(BARS, 4 * 3840)).toBe(5);
    expect(barAt(BARS, 4 * 3840 + 3360)).toBe(6);
    expect(barAt(BARS, END - 1)).toBe(12);
    expect(barAt(BARS, END)).toBeNull();
    expect(barAt([], 0)).toBeNull();
  });

  it('says each map’s opening value, then each change from its bar', () => {
    const tracks: CountedTrack[] = [
      { name: 'Lead', notes: 40 },
      { tooMany: { notes: 9000, most: 4096 } },
      { name: 'Kit', notes: 1200 },
    ];
    const facts = factsOf(MAPS, tracks, BARS);
    // ⚠ Two marks on one tick: the later stands; the same value again is no change.
    expect(facts.tempos).toEqual([
      { bar: 1, value: 110 },
      { bar: 7, value: 92.5 },
    ]);
    expect(facts.metres).toEqual([
      { bar: 1, value: [4, 4] },
      { bar: 5, value: [7, 8] },
      { bar: 9, value: [3, 4] },
    ]);
    expect(facts.keys).toEqual([
      { bar: 1, value: { root: 9, scale: 'natural_minor' } },
      { bar: 5, value: { root: 0, scale: 'major' } },
    ]);
    expect(facts.bars).toBe(12);
    expect(facts.notes).toBe(1240);

    const [song, perTrack] = coverSections(facts, t, count);
    expect(song!.heading).toBe('The song');
    expect(Object.fromEntries(song!.rows)).toEqual({
      'Key and scale': 'A Natural minor; C Major from bar 5',
      Tempo: '110 BPM; 92.5 BPM from bar 7',
      'Time signature': '4/4; 7/8 from bar 5; 3/4 from bar 9',
      Bars: '12',
      Notes: '1,240',
    });
    expect(perTrack!.heading).toBe('Notes per track');
    expect(perTrack!.rows).toEqual([
      ['Lead', '40'],
      ['', 'A track left out: more notes than a sheet holds (9,000; at most 4,096)'],
      ['Kit', '1,200'],
    ]);
  });

  it('writes numbers and bars as the language does', async () => {
    await i18n.changeLanguage('de');
    try {
      const facts = factsOf(MAPS, [{ name: 'Lead', notes: 12345 }], BARS);
      const de = (n: number) => new Intl.NumberFormat('de').format(n);
      const rows = Object.fromEntries(coverSections(facts, i18n.t.bind(i18n), de)[0]!.rows);
      expect(rows.Takte).toBe('12');
      expect(rows.Noten).toBe('12.345');
      expect(rows.Tempo).toBe('110 BPM; 92,5 BPM ab Takt 7');
    } finally {
      await i18n.changeLanguage('en');
    }
  });
});

/**
 * ⛔ **What the Lyric Lane's checks say, in words** — TASK-395. The rhyme's
 * kind, the fit and a block's title, and the flow grid's pocket and width:
 * Handscore's own sentences (`score:` keys), each key written out so the
 * catalogues' gate reads it.
 */

import type { TFunction } from 'i18next';

import type { LyricLine } from '../../bindings/LyricLine';
import type { LyricLineCraft } from '../../bindings/LyricLineCraft';
import type { LyricRhyme } from '../../bindings/LyricRhyme';
import type { LyricSection } from '../../bindings/LyricSection';

/** A rhyme's kind, in Handscore's own words for it — each key written out, so the catalogues' gate reads it. */
export function rhymeName(t: TFunction, kind: LyricRhyme): string {
  switch (kind) {
    case 'perfect':
      return t('score:songTools.rhyme.perfect');
    case 'family':
      return t('score:songTools.rhyme.family');
    case 'additive':
      return t('score:songTools.rhyme.additive');
    case 'subtractive':
      return t('score:songTools.rhyme.subtractive');
    case 'assonance':
      return t('score:songTools.rhyme.assonance');
    case 'consonance':
      return t('score:songTools.rhyme.consonance');
    default: {
      const unreached: never = kind;
      return unreached;
    }
  }
}

/** The fit, in a sentence: Handscore's own words for it. */
export function fitSentence(t: TFunction, craft: LyricLineCraft): string | undefined {
  const fit = craft.fit;
  if (fit === null) return undefined;
  switch (fit.kind) {
    case 'fits':
      return t('score:lyrics.fits');
    case 'long':
      return t('score:lyrics.long', { n: fit.by });
    case 'free':
      return t('score:lyrics.free', { n: fit.notes });
    default: {
      const unreached: never = fit;
      return unreached;
    }
  }
}

/** Everything the checks say of a line, for its title. */
export function checksTitle(
  t: TFunction,
  line: LyricLine,
  craft: LyricLineCraft | undefined,
  section: LyricSection | undefined,
  index: number,
): string {
  if (craft === undefined) return line.text;
  const said = [line.text];
  const fit = fitSentence(t, craft);
  if (fit !== undefined) said.push(`${craft.asks}/${craft.notes} · ${fit}`);
  if (craft.fit !== null && !craft.fitted && craft.place.length > 0)
    said.push(t('lyrics.notFitted'));
  for (const word of craft.broken) said.push(t('score:lyrics.broken', { word, n: index + 1 }));
  if (craft.rhyme !== null) said.push(rhymeName(t, craft.rhyme.kind));
  if (section !== undefined && section.first === index && section.scheme !== '')
    said.push(t('score:songTools.scheme', { scheme: section.scheme }));
  if (craft.common.length > 0)
    said.push(t('score:songTools.commonTitle', { phrases: craft.common.join(' · ') }));
  return said.join('\n');
}

/** A lean this close to the grid is on it (ms) — Handscore's. */
const ON_GRID_MS = 0.5;

/** The sixteenths in a bar of `meter`. */
export function cellsPerBar(meter: readonly [number, number]): number {
  const [beats, beat] = meter;
  return Math.max(1, Math.round((beats * 16) / Math.max(1, beat)));
}

/** A pocket said as Handscore's grid says it: on it, or how far behind or ahead and how far off. */
export function pocketText(t: TFunction, lean: number, off: number): string {
  return Math.abs(lean) < ON_GRID_MS
    ? t('score:songTools.pocketOn')
    : t(lean > 0 ? 'score:songTools.pocketBehind' : 'score:songTools.pocketAhead', {
        ms: Math.round(Math.abs(lean)),
        off: Math.round(off),
      });
}

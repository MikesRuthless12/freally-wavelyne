/**
 * ⛔ **FIND SIMILAR'S REASONS, IN WORDS** — TASK-484 (FR-031: *reason text derived from measured
 * parameters, never guessed*).
 *
 * ▶ The engine carries what it MEASURED (`SimilarReason`: a gain in dB, an offset in ms, a
 * pitch in semitones …); the words are the page's, one literal key per reason so the locale
 * gate sees every one. ⚠ The switch is exhaustive — a reason the engine gains and this does not
 * say is a type error, not a row that shows a key.
 */

import type { TFunction } from 'i18next';

import type { SimilarReason } from '../../bindings/SimilarReason';
import type { SimilarRefusal } from '../../bindings/SimilarRefusal';
import type { SimilarTier } from '../../bindings/SimilarTier';

/** ⚠ One formatter a language and a precision, made once: a results table asks for hundreds. */
const formatters = new Map<string, Intl.NumberFormat>();

/** A number as the producer's language writes it, to at most `digits` decimals. */
export function figure(value: number, locale: string, digits = 0): string {
  const key = `${locale}|${String(digits)}`;
  let format = formatters.get(key);
  if (format === undefined) {
    format = new Intl.NumberFormat(locale, { maximumFractionDigits: digits });
    formatters.set(key, format);
  }
  return format.format(value);
}

/** A signed number: `+2`, `−1.5` (a true minus sign). */
function signed(value: number, locale: string, digits = 0): string {
  const sign = value > 0 ? '+' : value < 0 ? '−' : '';
  return `${sign}${figure(Math.abs(value), locale, digits)}`;
}

/** ⛔ **One reason, said.** */
export function reasonText(t: TFunction, reason: SimilarReason, locale: string): string {
  switch (reason.kind) {
    case 'byteIdentical':
      return t('similar.reason.byteIdentical');
    case 'sameAudio':
      return t('similar.reason.sameAudio');
    case 'sameSound':
      return t('similar.reason.sameSound');
    case 'gain':
      return t('similar.reason.gain', { db: signed(reason.db, locale, 1) });
    case 'polarity':
      return t('similar.reason.polarity');
    case 'offset':
      return reason.ms >= 0
        ? t('similar.reason.later', { ms: figure(reason.ms, locale) })
        : t('similar.reason.earlier', { ms: figure(-reason.ms, locale) });
    case 'trimmed':
      return t('similar.reason.trimmed', { percent: figure(reason.kept * 100, locale) });
    case 'channels':
      if (reason.count === 1) return t('similar.reason.mono');
      if (reason.count === 2) return t('similar.reason.stereo');
      return t('similar.reason.channels', { number: figure(reason.count, locale) });
    case 'rate':
      return t('similar.reason.rate', { hz: figure(reason.hz, locale) });
    case 'bits':
      return reason.float
        ? t('similar.reason.float')
        : t('similar.reason.bits', { bits: figure(reason.bits, locale) });
    case 'pitched':
      return t('similar.reason.pitched', { semitones: signed(reason.semitones, locale, 1) });
    case 'stretched':
      return reason.percent >= 0
        ? t('similar.reason.longer', { percent: figure(reason.percent, locale) })
        : t('similar.reason.shorter', { percent: figure(-reason.percent, locale) });
    case 'equalised':
      return t('similar.reason.equalised', { db: figure(reason.db, locale, 1) });
    case 'landmarks':
      return t('similar.reason.landmarks', { percent: figure(reason.percent, locale) });
    case 'identicalNotes':
      return t('similar.reason.identicalNotes');
    case 'tempo':
      return t('similar.reason.tempo', { bpm: figure(reason.bpm, locale) });
    case 'sameRhythm':
      return t('similar.reason.sameRhythm', {
        matched: figure(reason.matched, locale),
        onsets: figure(reason.onsets, locale),
      });
    case 'rotated':
      return t('similar.reason.rotated', { steps: figure(reason.steps, locale) });
    case 'doubleTime':
      return t('similar.reason.doubleTime');
    case 'halfTime':
      return t('similar.reason.halfTime');
    case 'transposed':
      return t('similar.reason.transposed', { semitones: signed(reason.semitones, locale) });
    case 'otherNotes':
      return t('similar.reason.otherNotes');
    default: {
      const never: never = reason;
      return String(never);
    }
  }
}

/** ⛔ **Every reason of a row, in one line.** */
export function reasonsText(
  t: TFunction,
  reasons: readonly SimilarReason[],
  locale: string,
): string {
  return reasons.map((reason) => reasonText(t, reason, locale)).join(', ');
}

/** ⛔ **Why a reference was refused, said.** */
export function refusedText(t: TFunction, refused: SimilarRefusal): string {
  switch (refused) {
    case 'notKnown':
      return t('similar.refused.notKnown');
    case 'unreadable':
      return t('similar.refused.unreadable');
    case 'silent':
      return t('similar.refused.silent');
    case 'empty':
      return t('similar.refused.empty');
    default: {
      const never: never = refused;
      return String(never);
    }
  }
}

/** ⛔ **The tier, said.** */
export function tierText(t: TFunction, tier: SimilarTier): string {
  switch (tier) {
    case 'exact':
      return t('similar.tier.exact');
    case 'nearExact':
      return t('similar.tier.nearExact');
    case 'similar':
      return t('similar.tier.similar');
    case 'pitched':
      return t('similar.tier.pitched');
    case 'rhythm':
      return t('similar.tier.rhythm');
    default: {
      const never: never = tier;
      return String(never);
    }
  }
}

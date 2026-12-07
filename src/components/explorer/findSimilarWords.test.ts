/**
 * ⛔ TASK-484 — every reason Find Similar can give is a sentence, in every language: no key
 * shows through, and a measured number is in it.
 */

import { describe, expect, it } from 'vitest';

import i18n from '../../i18n';
import { LOCALE_CODES } from '../../i18n/locales';
import type { SimilarReason } from '../../bindings/SimilarReason';
import type { SimilarRefusal } from '../../bindings/SimilarRefusal';
import type { SimilarTier } from '../../bindings/SimilarTier';

import { reasonText, refusedText, tierText } from './findSimilarWords';

/** One of every reason, and each of a reason's branches. */
const EVERY: readonly SimilarReason[] = [
  { kind: 'byteIdentical' },
  { kind: 'sameAudio' },
  { kind: 'sameSound' },
  { kind: 'gain', db: -6.5 },
  { kind: 'polarity' },
  { kind: 'offset', ms: 120 },
  { kind: 'offset', ms: -40 },
  { kind: 'trimmed', kept: 0.82 },
  { kind: 'channels', count: 1 },
  { kind: 'channels', count: 2 },
  { kind: 'channels', count: 6 },
  { kind: 'rate', hz: 48_000 },
  { kind: 'bits', bits: 24, float: false },
  { kind: 'bits', bits: 32, float: true },
  { kind: 'pitched', semitones: 2 },
  { kind: 'stretched', percent: 10 },
  { kind: 'stretched', percent: -8 },
  { kind: 'equalised', db: 4.5 },
  { kind: 'landmarks', percent: 64 },
  { kind: 'identicalNotes' },
  { kind: 'tempo', bpm: 140 },
  { kind: 'sameRhythm', matched: 14, onsets: 16 },
  { kind: 'rotated', steps: 4 },
  { kind: 'doubleTime' },
  { kind: 'halfTime' },
  { kind: 'transposed', semitones: -3 },
  { kind: 'otherNotes' },
];

const TIERS: readonly SimilarTier[] = ['exact', 'nearExact', 'similar', 'pitched', 'rhythm'];

const REFUSALS: readonly SimilarRefusal[] = ['notKnown', 'unreadable', 'silent', 'empty'];

describe('⛔ Find Similar says every reason in words', () => {
  it('in English, with the measured figure in it', () => {
    const t = i18n.getFixedT('en');
    expect(reasonText(t, { kind: 'gain', db: -6.5 }, 'en')).toBe('level −6.5 dB');
    expect(reasonText(t, { kind: 'offset', ms: -40 }, 'en')).toBe('starts 40 ms earlier');
    expect(reasonText(t, { kind: 'sameRhythm', matched: 14, onsets: 16 }, 'en')).toBe(
      'same rhythm, 14 of 16 onsets',
    );
    expect(reasonText(t, { kind: 'transposed', semitones: -3 }, 'en')).toBe(
      'transposed −3 semitones',
    );
    expect(reasonText(t, { kind: 'equalised', db: 4.5 }, 'en')).toBe(
      'tone changed by up to 4.5 dB',
    );
  });

  it('in every language, never a key showing through', () => {
    for (const code of LOCALE_CODES) {
      const t = i18n.getFixedT(code);
      for (const reason of EVERY) {
        const text = reasonText(t, reason, code);
        expect(text, `${code} · ${reason.kind}`).not.toMatch(/similar\./);
        expect(text.trim().length, `${code} · ${reason.kind}`).toBeGreaterThan(0);
      }
      for (const tier of TIERS) {
        expect(tierText(t, tier), `${code} · ${tier}`).not.toMatch(/similar\./);
      }
      for (const refused of REFUSALS) {
        expect(refusedText(t, refused), `${code} · ${refused}`).not.toMatch(/similar\./);
      }
    }
  });
});

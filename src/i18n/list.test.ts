/**
 * ⛔ `listOf` — one phrase in the reader's language, from a formatter kept per
 * language (M2's `/simplify`, 2026-10-30).
 */

import { describe, expect, it } from 'vitest';

import { listOf } from './list';

describe('listOf', () => {
  it('joins names the way each language does', () => {
    expect(listOf(['melody', 'chords', 'bass'], 'en')).toBe('melody, chords, and bass');
    expect(listOf(['mélodie', 'accords', 'basse'], 'fr')).toBe('mélodie, accords et basse');
    expect(listOf(['Hook'], 'en')).toBe('Hook');
    expect(listOf([], 'en')).toBe('');
  });

  it('answers the same again from the formatter it kept', () => {
    const first = listOf(['a', 'b'], 'de');
    expect(listOf(['a', 'b'], 'de')).toBe(first);
    expect(listOf(['a', 'b'], 'en')).not.toBe(first);
  });
});

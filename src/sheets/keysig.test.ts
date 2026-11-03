import { describe, expect, it } from 'vitest';

import { keySignature, vexPitch } from './keysig';

describe('key signatures (PRD FR-026)', () => {
  it('writes a mode in its parent major', () => {
    expect(keySignature(2, 'dorian').vexKey).toBe('C');
    expect(keySignature(9, 'natural_minor').vexKey).toBe('C');
    expect(keySignature(0, 'natural_minor').vexKey).toBe('Eb');
    expect(keySignature(7, 'mixolydian').vexKey).toBe('C');
    expect(keySignature(4, 'phrygian').vexKey).toBe('C');
  });

  it('writes harmonic and melodic minor in the natural minor, and the rest in C', () => {
    expect(keySignature(9, 'harmonic_minor').vexKey).toBe('C');
    expect(keySignature(4, 'melodic_minor').vexKey).toBe('G');
    expect(keySignature(3, 'whole_tone').vexKey).toBe('C');
    expect(keySignature(5, 'hirajoshi').vexKey).toBe('C');
  });

  it('spells black keys as the key does', () => {
    const eFlat = keySignature(3, 'major');
    expect(vexPitch(63, eFlat)).toBe('eb/4');
    const e = keySignature(4, 'major');
    expect(vexPitch(66, e)).toBe('f#/4');
    expect(vexPitch(60, e)).toBe('c/4');
    expect(vexPitch(21, e)).toBe('a/0');
  });
});

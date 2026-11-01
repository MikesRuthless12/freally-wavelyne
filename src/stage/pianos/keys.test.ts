import { describe, expect, it } from 'vitest';

import {
  HIGHEST,
  KEYBOARD_WIDTH,
  LOWEST,
  WHITE_COUNT,
  WHITE_PITCH,
  isBlack,
  keyName,
  keyboard,
  place,
} from './keys';

const close = (a: number, b: number) => Math.abs(a - b) < 1e-9;

describe('the 88-key keyboard (PRD § 9)', () => {
  it('runs A0 to C8: 52 whites and 36 blacks, 1.222 m wide', () => {
    const keys = keyboard();
    expect(keys).toHaveLength(88);
    expect(keys[0]!.pitch).toBe(LOWEST);
    expect(keys.at(-1)!.pitch).toBe(HIGHEST);
    expect(WHITE_COUNT).toBe(52);
    expect(keys.filter((k) => k.black)).toHaveLength(36);
    expect(KEYBOARD_WIDTH).toBeCloseTo(1.222, 6);
  });

  it('is centred on x = 0, A0 and C8 a half pitch in from each edge', () => {
    expect(close(place(LOWEST).x, -KEYBOARD_WIDTH / 2 + WHITE_PITCH / 2)).toBe(true);
    expect(close(place(HIGHEST).x, KEYBOARD_WIDTH / 2 - WHITE_PITCH / 2)).toBe(true);
  });

  it('puts every white one pitch from the next, in order', () => {
    const whites = keyboard().filter((k) => !k.black);
    whites.forEach((key, i) => {
      expect(key.whiteIndex).toBe(i);
      if (i > 0) expect(key.x - whites[i - 1]!.x).toBeCloseTo(WHITE_PITCH, 9);
    });
  });

  it('seats the blacks on equal slots: C♯ 0.9 w and F♯ 0.857 w from their group', () => {
    const cLeft = place(60).x - WHITE_PITCH / 2;
    const fLeft = place(65).x - WHITE_PITCH / 2;
    expect((place(61).x - cLeft) / WHITE_PITCH).toBeCloseTo(0.9, 9);
    expect((place(63).x - cLeft) / WHITE_PITCH).toBeCloseTo(2.1, 9);
    expect((place(66).x - fLeft) / WHITE_PITCH).toBeCloseTo(0.857, 9);
    expect((place(68).x - fLeft) / WHITE_PITCH).toBeCloseTo(2.0, 9);
    expect((place(70).x - fLeft) / WHITE_PITCH).toBeCloseTo(3.143, 9);
  });

  it('names keys as MIDI Master does: 60 is C4', () => {
    expect(keyName(60)).toBe('C4');
    expect(keyName(21)).toBe('A0');
    expect(keyName(108)).toBe('C8');
    expect(keyName(61)).toBe('C♯4');
    expect(isBlack(61)).toBe(true);
  });

  it('refuses a key the piano does not have', () => {
    expect(() => place(20)).toThrow(RangeError);
    expect(() => place(109)).toThrow(RangeError);
    expect(() => place(60.5)).toThrow(RangeError);
  });
});

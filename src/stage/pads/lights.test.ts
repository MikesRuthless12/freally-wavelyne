import { describe, expect, it } from 'vitest';

import {
  brightness,
  FADE_MS,
  glow,
  guide,
  GUIDE,
  level,
  PAD_PIECES,
  pieceOf,
  pieceToken,
  RISE_MS,
  SOFTEST,
  wrong,
  WRONG_MS,
} from './lights';

describe('the pad lights (PRD FR-137)', () => {
  it('gives each kit piece its own colour', () => {
    expect(pieceOf(36)).toBe('kick');
    expect(pieceOf(38)).toBe('snare');
    expect(pieceOf(39)).toBe('clap');
    expect(pieceOf(37)).toBe('clap');
    expect(pieceOf(42)).toBe('closedHat');
    expect(pieceOf(46)).toBe('openHat');
    expect(pieceOf(44)).toBe('openHat');
    expect(pieceOf(45)).toBe('tom');
    expect(pieceOf(49)).toBe('cymbal');
    expect(pieceOf(51)).toBe('cymbal');
    expect(pieceOf(56)).toBe('perc');
    const tokens = PAD_PIECES.map(pieceToken);
    expect(new Set(tokens).size).toBe(PAD_PIECES.length);
    expect(pieceToken('closedHat')).toBe('--pad-closed-hat');
  });

  it('lights a hit by its velocity: a quarter at the softest, full at 127', () => {
    expect(brightness(1)).toBe(SOFTEST);
    expect(brightness(127)).toBe(1);
    expect(brightness(64)).toBeGreaterThan(SOFTEST);
    expect(brightness(64)).toBeLessThan(1);
  });

  it('rises in about 40 ms and fades over about 300', () => {
    expect(glow(-1)).toBe(0);
    expect(glow(0)).toBe(0);
    expect(glow(RISE_MS / 2)).toBeCloseTo(0.5);
    expect(glow(RISE_MS)).toBe(1);
    expect(glow(RISE_MS + FADE_MS / 2)).toBeGreaterThan(0);
    expect(glow(RISE_MS + FADE_MS / 2)).toBeLessThan(0.5);
    expect(glow(RISE_MS + FADE_MS)).toBe(0);
    // Always down after the rise.
    for (let t = RISE_MS; t < RISE_MS + FADE_MS; t += 10)
      expect(glow(t + 10)).toBeLessThan(glow(t));
  });

  it('with Reduce motion, keeps the colour while the hit sounds and drops the rise and fade', () => {
    const hit = { at: 1000, lenMs: 120, velocity: 127 };
    expect(level([hit], 1000, true)).toBe(1);
    expect(level([hit], 1119, true)).toBe(1);
    expect(level([hit], 1121, true)).toBe(0);
    expect(level([hit], 1000, false)).toBe(0);
    expect(level([hit], 1000 + RISE_MS, false)).toBe(1);
  });

  it('glows a due pad faintly from a beat before until it is hit, and flashes a wrong one', () => {
    const beat = 500;
    expect(guide(1400, 2000, beat, false)).toBe(0);
    expect(guide(1500, 2000, beat, false)).toBe(GUIDE);
    expect(guide(2000, 2000, beat, false)).toBe(GUIDE);
    expect(guide(1800, 2000, beat, true)).toBe(0);
    expect(wrong(100, 100)).toBe(1);
    expect(wrong(100 + WRONG_MS - 1, 100)).toBe(1);
    expect(wrong(100 + WRONG_MS, 100)).toBe(0);
  });
});

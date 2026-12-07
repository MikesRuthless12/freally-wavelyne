import { describe, expect, it } from 'vitest';

import { NoteIndex } from './noteIndex';
import { RELEASE_MS, RESTRIKE_GAP_MS, attackMs, pressAt } from './pianos/keys';

const FRAME = 1000 / 60;

describe('key motion (PRD FR-011)', () => {
  it('attacks in 12–20 ms, quicker the harder the note', () => {
    expect(attackMs(1)).toBeCloseTo(20 - 8 / 127, 6);
    expect(attackMs(127)).toBe(12);
    expect(attackMs(100)).toBeLessThan(attackMs(40));
  });

  it('is down one frame after the note starts and up three frames after it ends', () => {
    for (const velocity of [1, 40, 100, 127]) {
      const note = { start: 1000, end: 1500, velocity };
      expect(pressAt(note, 1000 - 1)).toBe(0);
      // Down: the softest attack (20 ms) is a little longer than a frame, so ≥ 90 %.
      expect(pressAt(note, 1000 + FRAME), `velocity ${velocity}`).toBeGreaterThan(0.9);
      expect(pressAt(note, 1500 + 3 * FRAME)).toBe(0);
      expect(3 * FRAME).toBeGreaterThan(RELEASE_MS);
    }
  });

  it('a note shorter than its attack lifts from where it got to, never jumping down first', () => {
    const note = { start: 0, end: 5, velocity: 1 };
    const atEnd = pressAt(note, 5);
    expect(atEnd).toBeGreaterThan(0);
    expect(atEnd).toBeLessThan(1);
    expect(pressAt(note, 6)).toBeLessThan(atEnd);
  });
});

describe('the note index', () => {
  const index = new NoteIndex([
    { pitch: 60, start: 0, end: 400, velocity: 90 },
    { pitch: 64, start: 100, end: 300, velocity: 90 },
    { pitch: 60, start: 410, end: 800, velocity: 90 },
  ]);

  it('answers which keys sound at a time', () => {
    expect(index.sounding(50)).toEqual([60]);
    expect(index.sounding(200)).toEqual([60, 64]);
    expect(index.sounding(350)).toEqual([60]);
    expect(index.sounding(900)).toEqual([]);
  });

  it('brings a repeated note’s predecessor up early, so the repeat is seen', () => {
    // The first C4 would end 10 ms before the second; it is cut to leave 25 ms.
    expect(index.noteAt(60, 100)!.end).toBe(410 - RESTRIKE_GAP_MS);
    expect(index.press(60, 409)).toBeLessThan(index.press(60, 380));
    expect(index.press(60, 410 + FRAME)).toBeGreaterThan(0.95);
  });

  it('holds a live note until it is released', () => {
    const live = new NoteIndex();
    live.add({ pitch: 48, start: 0, end: Infinity, velocity: 64 });
    expect(live.press(48, 10_000)).toBe(1);
    live.release(48, 10_000);
    expect(live.press(48, 10_000 + 3 * FRAME)).toBe(0);
  });
});

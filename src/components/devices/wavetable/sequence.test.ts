/**
 * ⛔ **THE SEQUENCER'S EDITS, AS DATA** — TASK-674: a trigger step cycles rest, note and tie; a
 * clip cell is on where a note starts in its sixteenth, and a press turns it on or off without
 * touching any other note; a note holds through the cells its length covers, is lengthened and
 * shortened without running into the next note or past the clip, and its velocity is its own.
 */
import { describe, expect, it } from 'vitest';

import type { ClipNoteView } from '../../../bindings/ClipNoteView';
import {
  SIXTEENTH,
  cellOf,
  covering,
  nextTrigger,
  noteAt,
  resized,
  spanOf,
  toggled,
  velocityAt,
  withVelocity,
} from './clipGrid';

const NOTE: ClipNoteView = { start: 0, length: SIXTEENTH, pitch: 60, velocity: 100 };

describe('a trigger step', () => {
  it('cycles rest, note, tie, rest', () => {
    expect([0, 1, 2].map(nextTrigger)).toEqual([1, 2, 0]);
  });
});

describe('a clip cell', () => {
  it('is on where a note starts in its sixteenth, at its pitch', () => {
    const notes = [NOTE, { ...NOTE, start: SIXTEENTH * 4 + 5, pitch: 64 }];
    expect(noteAt(notes, 0, 60)).toBe(true);
    expect(noteAt(notes, 4, 64)).toBe(true);
    expect(noteAt(notes, 4, 60)).toBe(false);
    expect(noteAt(notes, 1, 60)).toBe(false);
  });

  it('turns on a sixteenth at full length, and off without touching the others', () => {
    const on = toggled([NOTE], 2, 67);
    expect(on).toEqual([
      NOTE,
      { start: SIXTEENTH * 2, length: SIXTEENTH, pitch: 67, velocity: 100 },
    ]);
    expect(toggled(on, 2, 67)).toEqual([NOTE]);
    expect(toggled([NOTE], 0, 60)).toEqual([]);
  });
});

describe('a clip note’s length and velocity (TASK-674)', () => {
  const LONG: ClipNoteView = {
    start: SIXTEENTH * 2,
    length: SIXTEENTH * 3,
    pitch: 60,
    velocity: 90,
  };

  it('holds through the cells its length covers', () => {
    expect([1, 2, 3, 4, 5].map((column) => cellOf([LONG], column, 60))).toEqual([
      'off',
      'start',
      'held',
      'held',
      'off',
    ]);
    expect(covering([LONG], 4, 60)).toBe(LONG);
    expect(spanOf(LONG)).toBe(3);
  });

  it('takes the note out from any cell it sounds in', () => {
    expect(toggled([LONG], 3, 60)).toEqual([]);
  });

  it('starts a new note at the length asked, cut short by the next note and the clip’s end', () => {
    expect(toggled([LONG], 0, 60, 4, SIXTEENTH * 16)).toEqual([
      LONG,
      { start: 0, length: SIXTEENTH * 2, pitch: 60, velocity: 100 },
    ]);
    expect(toggled([], 14, 62, 4, SIXTEENTH * 16)[0]?.length).toBe(SIXTEENTH * 2);
  });

  it('is lengthened and shortened, never into the next note or past the clip', () => {
    const next: ClipNoteView = { ...LONG, start: SIXTEENTH * 8 };
    expect(resized([LONG, next], LONG, 2, SIXTEENTH * 16)[0]?.length).toBe(SIXTEENTH * 2);
    expect(resized([LONG, next], LONG, 20, SIXTEENTH * 16)[0]?.length).toBe(SIXTEENTH * 6);
    expect(resized([LONG], LONG, 0, SIXTEENTH * 16)[0]?.length).toBe(SIXTEENTH);
    expect(resized([LONG], LONG, 40, SIXTEENTH * 10)[0]?.length).toBe(SIXTEENTH * 8);
  });

  it('reads and sets the velocity of the notes starting in a column', () => {
    const chord = [LONG, { ...LONG, pitch: 64, velocity: 110 }, { ...LONG, start: 0 }];
    expect(velocityAt(chord, 2)).toBe(110);
    expect(velocityAt(chord, 5)).toBeUndefined();
    const set = withVelocity(chord, 2, 300);
    expect(set.map((note) => note.velocity)).toEqual([127, 127, 90]);
    expect(withVelocity(chord, 2, 0)[0]?.velocity).toBe(1);
  });
});

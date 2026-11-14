/**
 * ⛔ **THE SEQUENCER'S EDITS, AS DATA** — TASK-674: a trigger step cycles rest, note and tie; a
 * clip cell is on where a note starts in its sixteenth, and a press turns it on or off without
 * touching any other note.
 */
import { describe, expect, it } from 'vitest';

import type { ClipNoteView } from '../../../bindings/ClipNoteView';
import { SIXTEENTH, nextTrigger, noteAt, toggled } from './Sequence';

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

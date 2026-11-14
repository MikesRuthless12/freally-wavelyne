/**
 * ⛔ **The sequencer's edits, as data** (TASK-674): a trigger step's next state, and a clip's
 * cells on a grid of sixteenths. ⚠ No React here: `sequence.test.ts` reads it directly.
 */

import type { ClipNoteView } from '../../../bindings/ClipNoteView';

/** Ticks a beat, and a sixteenth's. */
export const TICKS_PER_BEAT = 96;
export const SIXTEENTH = TICKS_PER_BEAT / 4;
/** ⛔ The next state of a trigger step: rest → note → tie → rest. */
export function nextTrigger(value: number): number {
  return (value + 1) % 3;
}

/** ⛔ Whether a clip has a note starting in sixteenth `column` on `pitch`. */
export function noteAt(notes: readonly ClipNoteView[], column: number, pitch: number): boolean {
  return notes.some(
    (note) =>
      note.pitch === pitch &&
      note.start >= column * SIXTEENTH &&
      note.start < (column + 1) * SIXTEENTH,
  );
}

/** ⛔ A clip's notes with the cell at `column` and `pitch` turned on or off. */
export function toggled(
  notes: readonly ClipNoteView[],
  column: number,
  pitch: number,
): ClipNoteView[] {
  if (noteAt(notes, column, pitch)) {
    return notes.filter(
      (note) =>
        !(
          note.pitch === pitch &&
          note.start >= column * SIXTEENTH &&
          note.start < (column + 1) * SIXTEENTH
        ),
    );
  }
  return [...notes, { start: column * SIXTEENTH, length: SIXTEENTH, pitch, velocity: 100 }];
}

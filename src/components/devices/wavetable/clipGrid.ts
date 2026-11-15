/**
 * ⛔ **The sequencer's edits, as data** (TASK-674): a trigger step's next state, and a clip's
 * notes on a grid of sixteenths — each note starting in a cell and held through the cells its
 * length covers, its velocity its own. ⚠ No React here: `sequence.test.ts` reads it directly.
 */

import type { ClipNoteView } from '../../../bindings/ClipNoteView';

/** Ticks a beat, and a sixteenth's. */
export const TICKS_PER_BEAT = 96;
export const SIXTEENTH = TICKS_PER_BEAT / 4;
/** A new note's velocity. */
export const NEW_VELOCITY = 100;

/** ⛔ The next state of a trigger step: rest → note → tie → rest. */
export function nextTrigger(value: number): number {
  return (value + 1) % 3;
}

/** Whether `note` starts in sixteenth `column`. */
function startsIn(note: ClipNoteView, column: number): boolean {
  return note.start >= column * SIXTEENTH && note.start < (column + 1) * SIXTEENTH;
}

/** ⛔ Whether a clip has a note starting in sixteenth `column` on `pitch`. */
export function noteAt(notes: readonly ClipNoteView[], column: number, pitch: number): boolean {
  return notes.some((note) => note.pitch === pitch && startsIn(note, column));
}

/** ⛔ The note sounding in cell (`column`, `pitch`): starting there or held through it. */
export function covering(
  notes: readonly ClipNoteView[],
  column: number,
  pitch: number,
): ClipNoteView | undefined {
  const from = column * SIXTEENTH;
  const to = from + SIXTEENTH;
  return notes.find(
    (note) => note.pitch === pitch && note.start < to && note.start + note.length > from,
  );
}

/** What a cell shows: no note, a note's start, or a note held through it. */
export type Cell = 'off' | 'start' | 'held';

/** ⛔ A cell's state. */
export function cellOf(notes: readonly ClipNoteView[], column: number, pitch: number): Cell {
  const note = covering(notes, column, pitch);
  if (note === undefined) return 'off';
  return startsIn(note, column) ? 'start' : 'held';
}

/** The furthest a note starting at `start` on `pitch` may reach: the clip's end, or the next note
 * on its pitch. */
function room(
  notes: readonly ClipNoteView[],
  start: number,
  pitch: number,
  clipLength: number,
  except?: ClipNoteView,
): number {
  return notes
    .filter((note) => note !== except && note.pitch === pitch && note.start > start)
    .reduce((end, note) => Math.min(end, note.start), clipLength);
}

/**
 * ⛔ A clip's notes with the cell at `column` and `pitch` pressed: the note sounding there taken
 * out, or a new one started there `sixteenths` long — cut short at the clip's end and at the next
 * note on its pitch.
 */
export function toggled(
  notes: readonly ClipNoteView[],
  column: number,
  pitch: number,
  sixteenths = 1,
  clipLength = Number.POSITIVE_INFINITY,
): ClipNoteView[] {
  const sounding = covering(notes, column, pitch);
  if (sounding !== undefined) return notes.filter((note) => note !== sounding);
  const start = column * SIXTEENTH;
  const length = Math.max(
    1,
    Math.min(Math.max(1, sixteenths) * SIXTEENTH, room(notes, start, pitch, clipLength) - start),
  );
  return [...notes, { start, length, pitch, velocity: NEW_VELOCITY }];
}

/**
 * ⛔ `note` made `sixteenths` long (at least one), never past the clip's end or into the next
 * note on its pitch. Every other note is as it was.
 */
export function resized(
  notes: readonly ClipNoteView[],
  note: ClipNoteView,
  sixteenths: number,
  clipLength: number,
): ClipNoteView[] {
  const most = room(notes, note.start, note.pitch, clipLength, note) - note.start;
  const length = Math.max(1, Math.min(Math.max(1, Math.round(sixteenths)) * SIXTEENTH, most));
  return notes.map((each) => (each === note ? { ...each, length } : each));
}

/** ⛔ How many sixteenths a note covers, rounded up. */
export function spanOf(note: ClipNoteView): number {
  return Math.max(1, Math.ceil(note.length / SIXTEENTH));
}

/** ⛔ The velocity of the notes starting in `column` — the loudest — or `undefined` for none. */
export function velocityAt(notes: readonly ClipNoteView[], column: number): number | undefined {
  const here = notes.filter((note) => startsIn(note, column));
  return here.length === 0 ? undefined : Math.max(...here.map((note) => note.velocity));
}

/** ⛔ Every note starting in `column` at `velocity` (held to 1–127). */
export function withVelocity(
  notes: readonly ClipNoteView[],
  column: number,
  velocity: number,
): ClipNoteView[] {
  const held = Math.max(1, Math.min(127, Math.round(velocity)));
  return notes.map((note) => (startsIn(note, column) ? { ...note, velocity: held } : note));
}

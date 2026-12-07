/**
 * ⛔ **The user's chords, as the editor counts them** — TASK-448. The limits are the device's
 * (`wavelyne_app::chordglide`: six notes, three octaves either way, 32 characters a name); the
 * grid offers the three octaves a chord is built in.
 */

/** The most notes a user's chord has (`chordglide::MAX_NOTES`). */
export const MAX_NOTES = 6;
/** How many slots the library has (*User 1* to *User 8*). */
export const SLOTS = 8;
/** The longest name (`chordglide::MAX_NAME`). */
export const MAX_NAME = 32;

/** ⛔ The grid's three rows, in semitones from the root: below, the root's octave, above. */
export const NOTE_ROWS: readonly (readonly number[])[] = [
  Array.from({ length: 12 }, (_, at) => at - 12),
  Array.from({ length: 12 }, (_, at) => at),
  Array.from({ length: 12 }, (_, at) => at + 12),
];

/** A note's place from the root, signed: `+7`, `0`, `−5`. */
export function noteName(semitones: number): string {
  if (semitones > 0) return `+${String(semitones)}`;
  if (semitones < 0) return `−${String(-semitones)}`;
  return '0';
}

/** ⛔ A note toggled in or out of `intervals` — low to high, six at most. */
export function toggled(intervals: readonly number[], semitones: number): number[] {
  if (intervals.includes(semitones)) return intervals.filter((one) => one !== semitones);
  if (intervals.length >= MAX_NOTES) return [...intervals];
  return [...intervals, semitones].sort((a, b) => a - b);
}

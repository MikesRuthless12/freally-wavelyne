/**
 * ⛔⛔ **The pad controller's Learn** — TASK-380C (Freally Handscore's FR-138).
 *
 * Sixteen prompts, pad 1 to 16 from the bottom-left: each asks for a strike,
 * and the note the controller sends is that pad's. ⛔ A note already given to
 * another pad is asked for again (two pads on one note would be one pad).
 * ⛔ Esc cancels, and nothing is kept. The sixteenth strike finishes, and the
 * map is written to `midi.json` with the port (`midi_input_pads`).
 *
 * ⚠ **What is struck is read off the backend's counter** (`midi_last_struck`:
 * how many notes the controller has struck, and the last), never off the
 * notes as they play — so every strike counts once, however short, and a
 * strike made before Learn began is not taken for pad 1.
 *
 * ⛔ No React, no store, no backend: a fold over strikes, so every rule is
 * asserted without mounting anything.
 */

/** How many pads a controller has: four rows of four. */
export const PADS = 16;

/** What the controller last struck — `midiin::MidiStruck`. */
export interface Struck {
  /** How many notes it has struck, ever (wraps). */
  readonly count: number;
  /** The last of them. */
  readonly note: number;
}

/**
 * ⚠ What the prompt says first: the pad is asked for again because its strike
 * was a note another pad has (`taken`), or two strikes landed inside one
 * reading (`twice`); or the pad before took the last of two notes, the third
 * time in a row (`double`, F2P-6) — or `null`, nothing to say.
 */
export type Again = 'taken' | 'twice' | 'double' | null;

/**
 * ⛔ How many readings in a row of two strikes at once make the pad asked for
 * take the last note heard (F2P-6) — a controller that sends two notes per pad.
 */
export const DOUBLES = 3;

/** ⛔ A Learn in progress. */
export interface Learning {
  /** The notes given so far, pad 1 first. */
  readonly notes: readonly number[];
  /** The counter as last read: a strike is a change in it. */
  readonly seen: number;
  /** ⚠ The last reading kept nothing: ask again, and why. */
  readonly again: Again;
  /** ⚠ Readings in a row, for the pad asked now, that each moved the counter by more than one. */
  readonly doubles: number;
}

/** ⚠ The counter's width: `midiin::last_struck` counts in the stamp's top 24 bits. */
const COUNT_WRAP = 0x100_0000;

/** What a strike made of a Learn: still asking, or the sixteen notes. */
export type Learned =
  | { readonly kind: 'asking'; readonly learning: Learning }
  | { readonly kind: 'done'; readonly notes: readonly number[] };

/** ⛔ A Learn begun, at the counter as it stands — a strike from before is not pad 1's. */
export function begin(now: Struck): Learning {
  return { notes: [], seen: now.count, again: null, doubles: 0 };
}

/** The pad asked for now, counting from 1. */
export function asking(learning: Learning): number {
  return learning.notes.length + 1;
}

/**
 * ⛔⛔ **One reading of the counter.** No change: nothing struck. A note
 * another pad has: asked for again. Else it is this pad's, and the sixteenth
 * finishes.
 *
 * ⛔ **More than one strike since the last reading: asked for again, nothing
 * kept** — R5-5, M3's closeout (2026-10-31). ▶ The counter carries only the
 * last note, so two pads struck inside one 40 ms reading gave the second's
 * note to the pad asked for and lost the first: the map one pad out from
 * there on, with nothing to say so. ⚠ Counted modulo the counter's width, so
 * its wrap is one strike.
 */
export function heard(learning: Learning, now: Struck): Learned {
  if (now.count === learning.seen) return { kind: 'asking', learning };
  const seen = now.count;
  const strikes = (((now.count - learning.seen) % COUNT_WRAP) + COUNT_WRAP) % COUNT_WRAP;
  // ⛔⛔ **…unless it is the third time in a row** — F2P-6, M3's closeout round
  // two (2026-10-31; decided by the main session). ▶ A controller that sends
  // two notes for every strike moved the counter by two every time, and the pad
  // was asked for again for ever: Learn could never finish on it. ⚠ So the
  // third such reading in a row for one pad keeps the last note heard, and the
  // prompt says the controller sends two notes per pad.
  const doubles = strikes > 1 ? learning.doubles + 1 : 0;
  if (doubles > 0 && doubles < DOUBLES)
    return { kind: 'asking', learning: { ...learning, seen, again: 'twice', doubles } };
  if (learning.notes.includes(now.note))
    return { kind: 'asking', learning: { ...learning, seen, again: 'taken', doubles: 0 } };
  const notes = [...learning.notes, now.note];
  if (notes.length >= PADS) return { kind: 'done', notes };
  return {
    kind: 'asking',
    learning: { notes, seen, again: doubles >= DOUBLES ? 'double' : null, doubles: 0 },
  };
}

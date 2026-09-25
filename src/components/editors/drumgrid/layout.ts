/**
 * ⛔ **Where everything sits in the drum grid** — TASK-057, FR-021.
 *
 * ⛔ **A drum grid is a piano roll with two differences**: its rows are the kit's
 * voices rather than every pitch, and its cells are steps rather than free
 * positions. Everything else — the notes, the gestures, the undo granularity —
 * is the roll's, and that is the roadmap's requirement rather than a convenience.
 *
 * ⛔ **No React, no canvas, no store.** Arithmetic over arguments, so every rule
 * is assertable without mounting anything.
 */

import type { EditorDrumLane } from '../../../bindings/EditorDrumLane';
import type { EditorNote } from '../../../bindings/EditorNote';

/** How tall one voice's row is, in pixels. */
export const LANE_HEIGHT = 26;

/**
 * ⛔ **The General MIDI drum names, for the voices a producer actually uses.**
 *
 * ⚠ **Not all 47.** These are the ones on every drum machine's face, and a lane
 * the list does not name shows its pitch — which is what a manual calls it. A
 * table of every GM percussion name would be forty-seven strings in eighteen
 * catalogues for rows most kits never have.
 *
 * ⚠ English, and deliberately NOT translated: these are the names printed on the
 * hardware, and a producer looking for "Rimshot" in a Polish session is looking
 * for the word on their drum machine.
 */
export const GM_NAMES: Readonly<Record<number, string>> = {
  35: 'Kick 2',
  36: 'Kick',
  37: 'Rimshot',
  38: 'Snare',
  39: 'Clap',
  40: 'Snare 2',
  41: 'Tom Lo',
  42: 'Hat Closed',
  43: 'Tom Lo 2',
  44: 'Hat Pedal',
  45: 'Tom Mid',
  46: 'Hat Open',
  47: 'Tom Mid 2',
  48: 'Tom Hi',
  49: 'Crash',
  50: 'Tom Hi 2',
  51: 'Ride',
  52: 'China',
  53: 'Ride Bell',
  54: 'Tambourine',
  55: 'Splash',
  56: 'Cowbell',
  57: 'Crash 2',
  59: 'Ride 2',
  60: 'Bongo Hi',
  61: 'Bongo Lo',
  62: 'Conga Hi',
  63: 'Conga Open',
  64: 'Conga Lo',
  69: 'Cabasa',
  70: 'Maracas',
  75: 'Claves',
  76: 'Woodblock',
};

/** What to call one voice. ⚠ The producer's name wins over everything. */
export function laneName(pitch: number, lane: EditorDrumLane | undefined): string {
  if (lane !== undefined && lane.name !== '') return lane.name;
  return GM_NAMES[pitch] ?? `#${pitch}`;
}

/** One row of the grid. */
export interface DrumRow {
  readonly pitch: number;
  readonly lane: EditorDrumLane | undefined;
}

/**
 * ⛔ **Which voices the grid shows** — FR-021's *note folding*, carried here from
 * TASK-055.
 *
 * ⛔ **Every voice that has a note, plus every voice the producer has named,
 * muted or choked.** Not "all 128": a grid of 128 empty rows is one a producer
 * has to scroll through to find the four they are using. And not "notes only":
 * a lane that has been muted must stay on screen, or muting it makes the control
 * that unmutes it disappear.
 *
 * ⚠ `folded: false` shows the whole General MIDI range as well, so a voice with
 * nothing in it yet can still be drawn on.
 */
export function rowsOf(
  notes: readonly EditorNote[],
  lanes: readonly EditorDrumLane[],
  folded: boolean,
): DrumRow[] {
  const wanted = new Set<number>();
  for (const note of notes) wanted.add(note.pitch);
  for (const lane of lanes) wanted.add(lane.pitch);
  if (!folded) for (const pitch of Object.keys(GM_NAMES)) wanted.add(Number(pitch));

  const byPitch = new Map(lanes.map((lane) => [lane.pitch, lane]));
  // ⚠ **Descending**, like the piano roll: the highest voice at the top, so a
  // producer moving between the two surfaces reads them the same way.
  return [...wanted].sort((a, b) => b - a).map((pitch) => ({ pitch, lane: byPitch.get(pitch) }));
}

/**
 * ⛔ **How many ticks one step of the grid is** — the snap, or a sixteenth when
 * the snap is off. ⚠ One answer, asked by the grid AND by the automation lane
 * under it, so the two cannot draw different steps.
 */
export function stepTicksFor(snapped: number, ppq: number): number {
  return Math.max(1, snapped || ppq / 4);
}

/**
 * ⛔ **How many steps the grid draws** — whole steps, at least one. ⚠ So the
 * grid spans `stepCount · step` ticks, which is longer than the pattern when
 * the pattern is not a whole number of steps; the lane under it spans the same.
 */
export function stepCount(lengthTicks: number, step: number): number {
  return Math.max(1, Math.ceil(lengthTicks / Math.max(1, step)));
}

/** Which step a tick falls in. */
export function stepOf(tick: number, step: number): number {
  return step <= 0 ? 0 : Math.floor(tick / step);
}

/** Where a step starts, in ticks. */
export function stepTick(index: number, step: number): number {
  return index * step;
}

/** What names one cell of the grid — its voice and its step. */
export function cellKey(pitch: number, index: number): string {
  return `${pitch}:${index}`;
}

/**
 * ⛔ **The note under every cell**, keyed by [[cellKey]].
 *
 * ⚠ A note counts as being in a step if it STARTS in it. A note longer than one
 * step belongs to the step it began in and nowhere else — otherwise one hit
 * would light four cells and clearing any of them would delete it.
 *
 * ⚠ **Where two notes start in one cell, the FIRST is the cell's**, in the
 * order the notes arrive — the one a producer's click clears first.
 *
 * ⚠ **One pass, built once per set of notes.** Asking the notes cell by cell
 * was a scan of the whole pattern for every step of every voice on every
 * render.
 */
export function notesByCell(
  notes: readonly EditorNote[],
  step: number,
): ReadonlyMap<string, EditorNote> {
  const cells = new Map<string, EditorNote>();
  for (const note of notes) {
    const key = cellKey(note.pitch, stepOf(note.startTick, step));
    if (!cells.has(key)) cells.set(key, note);
  }
  return cells;
}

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
import type { EditorDrumMachine } from '../../../bindings/EditorDrumMachine';
import type { EditorNote } from '../../../bindings/EditorNote';
import type { EditorPad } from '../../../bindings/EditorPad';
import type { NewNote } from '../../../bindings/NewNote';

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
  machine: EditorDrumMachine | null = null,
  plays: readonly number[] = [],
): DrumRow[] {
  const wanted = new Set<number>();
  // ⛔ TASK-380B: a note's row is the one it SOUNDS on, through the Drum Map.
  for (const note of notes) wanted.add(sounding(note.pitch, plays));
  for (const lane of lanes) wanted.add(lane.pitch);
  if (!folded) for (const pitch of Object.keys(GM_NAMES)) wanted.add(Number(pitch));
  // ⚠ TASK-380A: unfolded, a drum machine's sixteen pads are rows too, so an
  // empty pad can be drawn on.
  if (!folded && machine !== null) for (const pad of machine.pads) wanted.add(pad.note);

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

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ TASK-380A — the step sequencer folded into the grid
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The most swing, in whole percent past straight: 75 % (`source::MAX_SWING`). */
export const MAX_SWING = 25;

/**
 * ⛔⛔ **How late an off-beat sixteenth sits at `swing`** (whole percent past
 * straight), in ticks — `wavelyne_score::drums::edit::step_tick`'s late part,
 * rounded as its `f32` is, so the grid puts a hit exactly where the model's
 * swing moved it. ⚠ A pinned table in the tests holds the two together.
 */
export function swingLate(swing: number, ppq: number): number {
  const amount = Math.fround(Math.min(MAX_SWING, Math.max(0, swing)) / 50);
  return Math.round(Math.fround(amount * Math.floor(ppq / 4)));
}

/**
 * ⛔ **Where a straight tick sits once swung**: an off-beat sixteenth (the
 * second of each pair) moves [[swingLate]] later; every other tick stays.
 */
export function swungTick(tick: number, swing: number, ppq: number): number {
  const sixteenth = Math.floor(ppq / 4);
  if (sixteenth <= 0 || swing <= 0) return tick;
  return tick % (2 * sixteenth) === sixteenth ? tick + swingLate(swing, ppq) : tick;
}

/** Where a step of the grid starts with the swing — [[stepTick]], swung. */
export function swungStepTick(index: number, step: number, swing: number, ppq: number): number {
  return swungTick(stepTick(index, step), swing, ppq);
}

/** ⛔ A hit in its step: the note, and how many ticks off the step it was played. */
export interface CellHit {
  readonly note: EditorNote;
  /** ⚠ Negative early, positive late, zero on the grid. */
  readonly off: number;
}

/**
 * ⛔⛔ **Each hit in its NEAREST step**, keyed by [[cellKey]] — Handscore's
 * `cellsOf`, on Wavelyne's steps.
 *
 * ⚠ **Nearest, not "the step it starts in"**, because a hit played a little
 * early of a step belongs to it (and is marked early), not to the one before.
 * A hit just before the pattern's end on its downbeat is the first step's.
 * ⚠ Two hits in one step: the FIRST, in the order the notes arrive. ⚠ One
 * pass over the notes, built once per set of them.
 */
export function hitsByCell(
  notes: readonly EditorNote[],
  step: number,
  steps: number,
  swing: number,
  ppq: number,
  plays: readonly number[] = [],
): ReadonlyMap<string, CellHit> {
  const cells = new Map<string, CellHit>();
  for (const note of notes) {
    const near = stepOf(note.startTick, step);
    let best = near;
    let gap = Number.POSITIVE_INFINITY;
    for (const index of [near - 1, near, near + 1]) {
      if (index < 0) continue;
      const distance = Math.abs(swungStepTick(index, step, swing, ppq) - note.startTick);
      if (distance < gap) {
        gap = distance;
        best = index;
      }
    }
    const key = cellKey(sounding(note.pitch, plays), best % Math.max(1, steps));
    if (cells.has(key)) continue;
    cells.set(key, { note, off: note.startTick - swungStepTick(best, step, swing, ppq) });
  }
  return cells;
}

/** A place on the grid: a row, by index, and a step. */
export interface Cell {
  readonly row: number;
  readonly step: number;
}

/** ⛔ The cells of the box from `a` to `b`, both corners in — the right-drag's erase. */
export function boxOf(a: Cell, b: Cell): Cell[] {
  const cells: Cell[] = [];
  for (let row = Math.min(a.row, b.row); row <= Math.max(a.row, b.row); row++)
    for (let step = Math.min(a.step, b.step); step <= Math.max(a.step, b.step); step++)
      cells.push({ row, step });
  return cells;
}

/**
 * ⛔ **The velocity a point in the velocity lane's column means**: 127 at its
 * top, 1 at its foot — Handscore's lane, measured off the column itself.
 */
export function velocityAt(top: number, height: number, clientY: number): number {
  if (height <= 0) return 1;
  const share = 1 - (clientY - top) / height;
  return Math.min(127, Math.max(1, Math.round(share * 127)));
}

/**
 * ⛔ **The velocity a key moves a hit's bar to** — R5C-6, M3's closeout round
 * five (2026-10-31): a lane column is a slider from the keyboard too. Up and
 * Right raise it by one, Down and Left lower it (by ten with Shift); Page Up
 * and Page Down by ten; Home and End go to the foot and the top. `null` for
 * any other key, which is left alone.
 */
export function velocityKey(key: string, shift: boolean, velocity: number): number | null {
  const by = shift ? 10 : 1;
  const moves: Readonly<Record<string, number>> = {
    ArrowUp: velocity + by,
    ArrowRight: velocity + by,
    ArrowDown: velocity - by,
    ArrowLeft: velocity - by,
    PageUp: velocity + 10,
    PageDown: velocity - 10,
    Home: 1,
    End: 127,
  };
  const next = moves[key];
  return next === undefined ? null : Math.min(127, Math.max(1, next));
}

/**
 * ⛔⛔ **What a note of the pattern sounds as** — TASK-380B: the track's Drum
 * Map (`EditorDrumMap.plays`, the model's own table), or the note itself when
 * there is none. ⚠ The grid draws the rows that are HEARD, so a lane's mute,
 * solo and choke — which playback asks of the sounding pitch — are the row's.
 */
export function sounding(pitch: number, plays: readonly number[]): number {
  return plays[pitch] ?? pitch;
}

/**
 * ⛔ **The note to write for a hit drawn in a row** — TASK-380B: the row's own
 * note when it sounds there, else the first of the pattern's notes the map
 * sends to it (an imported 22 for the closed hat's row). ⚠ A row nothing maps
 * to and whose own note is mapped away is written as its own note, and heard
 * where the map sends it.
 */
export function rawFor(pitch: number, plays: readonly number[]): number {
  if (plays.length === 0 || plays[pitch] === pitch) return pitch;
  const found = plays.indexOf(pitch);
  return found < 0 ? pitch : found;
}

/** ⛔ **The drum machine's pad for a pitch**, when its track has one. */
export function padOf(machine: EditorDrumMachine | null, pitch: number) {
  return machine?.pads.find((pad) => pad.note === pitch);
}

/**
 * ⛔ **What a voice is called** — the producer's name, else the pad's file or
 * its kit sound (in the producer's language), else the General MIDI name.
 *
 * ⚠ **One answer for the grid and the rack** (TASK-387B), so a sound is called
 * the same thing in both. `t` is handed in, so this stays arithmetic over
 * arguments like everything else here.
 */
export function voiceName(
  pitch: number,
  lane: EditorDrumLane | undefined,
  pad: EditorPad | undefined,
  t: (key: string, options: { defaultValue: string }) => string,
): string {
  if (lane !== undefined && lane.name !== '') return lane.name;
  if (pad?.file != null) return pad.file;
  if (pad?.sound != null) return t(`score:drums.sound.${pad.sound}`, { defaultValue: pad.sound });
  return laneName(pitch, lane);
}

/**
 * ⚠ **A kit with no drum machine still has sounds to click** — kick, snare,
 * closed and open hat.
 */
const CORE_KIT: readonly number[] = [36, 38, 42, 46];

/**
 * ⛔⛔ **THE SOUNDS A DRUM ROW OF THE RACK OPENS OUT INTO** — TASK-387B (owner,
 * 2026-10-31: *"one step row per sound"*).
 *
 * ⚠ The grid's folded rows ([[rowsOf]]: every voice with a hit or a touched
 * lane), plus EVERY pad of the track's drum machine — a pad nothing has played
 * yet is a sound a producer clicks in the rack, as an FL channel is. Highest
 * first, as the grid draws.
 *
 * ⛔ **With no machine, the [[CORE_KIT]] always** — R5C-7, M3's closeout round
 * five (2026-10-31). ▶ It was given only to a row with nothing in it, so the
 * first kick placed took the snare and both hats away: the very rows a
 * producer clicks next.
 */
export function rackVoices(
  notes: readonly EditorNote[],
  lanes: readonly EditorDrumLane[],
  machine: EditorDrumMachine | null,
  plays: readonly number[] = [],
): DrumRow[] {
  const rows = rowsOf(notes, lanes, true, machine, plays);
  const wanted = new Set(rows.map((row) => row.pitch));
  for (const pad of machine?.pads ?? []) wanted.add(pad.note);
  if (machine === null) for (const pitch of CORE_KIT) wanted.add(pitch);
  const byPitch = new Map(lanes.map((lane) => [lane.pitch, lane]));
  return [...wanted].sort((a, b) => b - a).map((pitch) => ({ pitch, lane: byPitch.get(pitch) }));
}

/** ⛔ **A cell a paint passed over** — its voice (the pitch it SOUNDS on) and its step. */
export interface Swept {
  readonly pitch: number;
  readonly step: number;
}

/** ⛔ **Where a paint writes**: the grid's step, its swing and the track's Drum Map. */
export interface PaintGrid {
  /** Ticks per step. */
  readonly step: number;
  /** The part's swing, whole percent past straight. */
  readonly swing: number;
  readonly ppq: number;
  /** What each note sounds as (`EditorDrumMap.plays`), or empty. */
  readonly plays: readonly number[];
  /** The velocity a new hit is struck at. */
  readonly velocity: number;
}

/** ⛔ **The one edit a finished paint makes**: notes to add, or note ids to take away. */
export interface Painted {
  readonly add: NewNote[];
  readonly remove: string[];
}

/**
 * ⛔⛔ **A PAINT, LET GO: ONE EDIT** — TASK-387B, the drum grid's and the rack's.
 *
 * ▶ The grid sent an `addNotes` per cell as the pointer crossed it, so a drag
 * across eight steps was eight presses of undo — while its own header said *"one
 * gesture"*. ⚠ A paint now collects the cells it passes and is sent once, when
 * the button comes up: every empty cell filled (adding), or every hit taken away
 * (clearing) — the first cell decided which, as before.
 *
 * ⚠ A cell is written where the swing puts its step ([[swungStepTick]]) and as
 * the note that SOUNDS on its row through the Drum Map ([[rawFor]]). ⚠ Each cell
 * once, however often the pointer crossed it.
 */
export function paintOf(
  swept: readonly Swept[],
  adding: boolean,
  cells: ReadonlyMap<string, CellHit>,
  grid: PaintGrid,
): Painted {
  const add: NewNote[] = [];
  const remove: string[] = [];
  const seen = new Set<string>();
  for (const cell of swept) {
    const key = cellKey(cell.pitch, cell.step);
    if (seen.has(key)) continue;
    seen.add(key);
    const hit = cells.get(key);
    if (adding && hit === undefined) {
      add.push({
        startTick: swungStepTick(cell.step, grid.step, grid.swing, grid.ppq),
        lengthTicks: grid.step,
        pitch: rawFor(cell.pitch, grid.plays),
        velocity: grid.velocity,
      });
    }
    if (!adding && hit !== undefined && !remove.includes(hit.note.id)) remove.push(hit.note.id);
  }
  return { add, remove };
}

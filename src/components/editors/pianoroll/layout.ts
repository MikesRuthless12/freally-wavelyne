/**
 * ⛔ **Where a note is on the piano roll** — TASK-055, FR-021.
 *
 * ⚠ **Pure functions over numbers.** No canvas, no React, no store. Everything
 * the roll draws and everything it hits is computed here, so the whole geometry
 * is testable without rendering a pixel — which is what let the arrangement's
 * equivalent catch a 57-second query and a banding bug that no screenshot
 * would have shown.
 *
 * ⛔ **Two coordinate systems, and keeping them apart is the point.** Ticks and
 * pitches are the MODEL; x and y are the surface. Nothing outside this file
 * converts between them.
 */

import type { EditorNote } from '../../../bindings/EditorNote';
import type { Scale } from '../../../bindings/Scale';

import { overlaps } from '../gestures';

/** The lowest and highest MIDI pitch there is. */
export const MIN_PITCH = 0;
export const MAX_PITCH = 127;

/** How tall one pitch row is, in CSS pixels, before zoom. */
// ⛔ TASK-437D (the owner: *"it's piano roll is too small"*): 14 → 18 px by default.
export const ROW_HEIGHT = 18;

/** The shortest and tallest a row may be zoomed to. */
export const MIN_ROW_HEIGHT = 4;
export const MAX_ROW_HEIGHT = 40;

/**
 * How wide the keyboard gutter is.
 *
 * ⚠ Wide enough for `C-1` through `G9` — a three-character name plus its
 * octave — because a gutter that clips the note name is a gutter a producer
 * has to count rows on.
 */
export const GUTTER_WIDTH = 44;

/**
 * ⛔ **Which pitches the roll draws, in order from the TOP.**
 *
 * ⚠ **Descending**, because a piano roll runs high at the top and low at the
 * bottom — every one of them, everywhere, and a producer's hand knows it.
 * `gestures/commands` says `moveUp` is `lanes: -1` for exactly this reason.
 *
 * ⛔ **Folding is a different LIST, not a filter on the drawing.** When notes
 * are folded to a scale the roll draws one row per pitch that belongs, so a row
 * index is an index into this — never a semitone. A drawing that skipped rows
 * instead would leave the gaps a fold exists to close.
 */
export function rowsOf(scale: Scale, folded: boolean): number[] {
  if (!folded) {
    const all: number[] = [];
    for (let pitch = MAX_PITCH; pitch >= MIN_PITCH; pitch -= 1) all.push(pitch);
    return all;
  }
  const kept: number[] = [];
  for (let pitch = MAX_PITCH; pitch >= MIN_PITCH; pitch -= 1) {
    if (inScale(pitch, scale)) kept.push(pitch);
  }
  return kept;
}

/**
 * Whether a pitch belongs to a scale.
 *
 * ⚠ **The same arithmetic as Rust's `Scale::contains`**, and it has to be: the
 * roll dims what the model would call out of key, and two answers would draw a
 * key the project does not agree with. ⛔ Asserted against Rust's own answer in
 * `pianoroll.test.ts`.
 */
export function inScale(pitch: number, scale: Scale): boolean {
  const degree = ((((pitch % 12) - (scale.root % 12)) % 12) + 12) % 12;
  return INTERVALS[scale.kind].includes(degree);
}

/** The semitones above the root that belong to each kind. ⚠ Mirrors `ScaleKind::intervals`. */
const INTERVALS: Record<Scale['kind'], readonly number[]> = {
  major: [0, 2, 4, 5, 7, 9, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  harmonicMinor: [0, 2, 3, 5, 7, 8, 11],
  melodicMinor: [0, 2, 3, 5, 7, 9, 11],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  lydian: [0, 2, 4, 6, 7, 9, 11],
  mixolydian: [0, 2, 4, 5, 7, 9, 10],
  locrian: [0, 1, 3, 5, 6, 8, 10],
  pentatonicMajor: [0, 2, 4, 7, 9],
  pentatonicMinor: [0, 3, 5, 7, 10],
  blues: [0, 3, 5, 6, 7, 10],
  chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};

/** The black keys, by pitch class. ⚠ What the gutter shades and the grid bands. */
const BLACK = [1, 3, 6, 8, 10];

/** Whether a pitch is a black key. */
export function isBlack(pitch: number): boolean {
  return BLACK.includes(((pitch % 12) + 12) % 12);
}

/** How the roll is currently laid out. */
export interface RollLayout {
  /** The pitches drawn, top to bottom. */
  readonly rows: readonly number[];
  /** How tall each row is. */
  readonly rowHeight: number;
  /** How far the roll is scrolled down, in pixels. */
  readonly scrollY: number;
  /** The leftmost tick drawn. */
  readonly scrollTicks: number;
  /** How wide one tick is. */
  readonly pixelsPerTick: number;
}

/**
 * ⛔ **The editor's timeline, and everything drawn on it shares this.**
 *
 * ⛔ **One axis, because a lane under the roll must line up with it.** The
 * automation lane had its own — a whole clip stretched across its width — so it
 * agreed with the notes above it only while nobody scrolled. Build Philosophy
 * §5: one function answers *where is tick T*, and everything that draws on this
 * timeline takes this.
 */
export interface TimeAxis {
  /** The leftmost tick drawn. */
  readonly scrollTicks: number;
  /** How wide one tick is, in pixels. */
  readonly pixelsPerTick: number;
}

/** Where a tick falls, in surface pixels from the gutter's right edge. */
export function tickToX(tick: number, layout: TimeAxis): number {
  return (tick - layout.scrollTicks) * layout.pixelsPerTick;
}

/** Which tick a surface x is over. */
export function xToTick(x: number, layout: TimeAxis): number {
  return layout.scrollTicks + x / Math.max(layout.pixelsPerTick, 1e-9);
}

/**
 * ⛔ **Each pitch's row, by pitch**, built once per `rows` list — `-1` where the
 * pitch is not drawn.
 *
 * ⚠ **Keyed on the list itself**, so it cannot disagree with it: the roll's
 * layout memo rebuilds `rows` only when the scale or the fold changes, and a
 * new list is a new table. ▶ `rows.indexOf` here was 128 comparisons per note
 * per frame, for every note and every ghost the roll painted.
 */
const ROW_INDEX = new WeakMap<readonly number[], Int16Array>();

/**
 * Which row a pitch is drawn on, counted from the top, or `-1` when it is not
 * drawn at all. ⚠ Constant time — see [[ROW_INDEX]].
 */
export function rowOf(pitch: number, rows: readonly number[]): number {
  let index = ROW_INDEX.get(rows);
  if (index === undefined) {
    index = new Int16Array(MAX_PITCH + 1).fill(-1);
    // ⚠ Backwards, so a pitch listed twice keeps its FIRST row — the answer
    // `indexOf` gave. `rowsOf` never lists one twice; a hand-built list might.
    for (let row = rows.length - 1; row >= 0; row -= 1) {
      const drawn = rows[row];
      if (drawn !== undefined && drawn >= MIN_PITCH && drawn <= MAX_PITCH) index[drawn] = row;
    }
    ROW_INDEX.set(rows, index);
  }
  // ⚠ A typed array answers `undefined` for anything that is not one of its
  // indices — a negative, a fraction, past 127 — which is a pitch not drawn.
  return index[pitch] ?? -1;
}

/**
 * Where a pitch's row starts, in surface pixels from the top.
 *
 * ⚠ `null` when the pitch is not drawn at all — which happens whenever notes
 * are FOLDED to a scale and the note is out of key. ⛔ A caller that drew it at
 * row zero instead would put every accidental on the top line.
 */
export function pitchToY(pitch: number, layout: RollLayout): number | null {
  const row = rowOf(pitch, layout.rows);
  if (row === -1) return null;
  return row * layout.rowHeight - layout.scrollY;
}

/** Which pitch a surface y is over, or `null` past the ends. */
export function yToPitch(y: number, layout: RollLayout): number | null {
  const row = Math.floor((y + layout.scrollY) / Math.max(layout.rowHeight, 1));
  return layout.rows[row] ?? null;
}

/** How tall the whole roll is, in pixels. */
export function rollHeight(layout: RollLayout): number {
  return layout.rows.length * layout.rowHeight;
}

/** What a pointer is over. */
export interface NoteHit {
  readonly note: EditorNote;
  /** ⛔ `start`/`end` are the EDGES, which resize rather than move. */
  readonly part: 'body' | 'start' | 'end';
}

/**
 * How near an edge a pointer must be to grab it, in pixels.
 *
 * ⚠ Six, and it does not scale with zoom: a grab target measured in ticks
 * becomes unclickable when zoomed out and swallows the whole note when zoomed
 * in. The arrangement learned this at TASK-048.
 */
export const EDGE_GRAB = 6;

/**
 * What is under the pointer.
 *
 * ⚠ **The LAST match wins**, because notes are drawn in order and the last one
 * drawn is the one on top. A hit-test that returned the first would let a
 * producer grab a note they cannot see.
 */
export function hitTest(
  notes: readonly EditorNote[],
  x: number,
  y: number,
  layout: RollLayout,
): NoteHit | null {
  const pitch = yToPitch(y, layout);
  if (pitch === null) return null;

  let found: NoteHit | null = null;
  for (const note of notes) {
    if (note.pitch !== pitch) continue;
    const left = tickToX(note.startTick, layout);
    const right = tickToX(note.startTick + note.lengthTicks, layout);
    if (x < left || x > right) continue;
    // ⚠ A note narrower than two grab targets is all body: otherwise a short
    // note could only ever be resized, never moved.
    const room = right - left;
    const edge = Math.min(EDGE_GRAB, room / 3);
    const part = x <= left + edge ? 'start' : x >= right - edge ? 'end' : 'body';
    found = { note, part };
  }
  return found;
}

/** A rectangle in surface pixels. */
export interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/**
 * Where a note is drawn. ⚠ `null` when its pitch is not on screen at all.
 *
 * ⚠ **It takes only the three fields it reads**, so a `EditorGhost` — which has
 * no `id` and no velocity ceiling — can be laid out by the same function. ▶ The
 * ghosts began with their own copy of this arithmetic, and a ghost drawn a pixel
 * off its note is exactly the *"drawing that says something false"* the feature
 * exists to avoid.
 */
export function noteBox(
  note: Pick<EditorNote, 'startTick' | 'lengthTicks' | 'pitch'>,
  layout: RollLayout,
): Box | null {
  const y = pitchToY(note.pitch, layout);
  if (y === null) return null;
  const x = tickToX(note.startTick, layout);
  return {
    x,
    y,
    // ⚠ At least two pixels: a note shorter than the zoom can express still has
    // to be visible, or a producer cannot find the one they need to lengthen.
    width: Math.max(2, note.lengthTicks * layout.pixelsPerTick),
    height: layout.rowHeight,
  };
}

/**
 * Which notes a marquee caught.
 *
 * ⚠ **`overlaps` from the shared gesture layer**, where touching counts — a
 * marquee that only caught what it fully contained would miss every note longer
 * than the sweep.
 */
export function notesInBox(notes: readonly EditorNote[], box: Box, layout: RollLayout): string[] {
  const caught: string[] = [];
  for (const note of notes) {
    const at = noteBox(note, layout);
    if (at !== null && overlaps(at, box)) caught.push(note.id);
  }
  return caught;
}

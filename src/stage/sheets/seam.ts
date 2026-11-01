/**
 * ⛔⛔ **THE SHEETS' SEAM: WHAT THE PAPER ON THE STAGE READS OF AN ENGRAVED SHEET** —
 * Phase M3, TASK-371. ▶ `LEFT-FOR-M4.md` says what is on the other side.
 *
 * In Freally Handscore the paper on the desk (`paper.ts`' `SheetsLayer`) imported two numbers and
 * a type from the engraver (`src/sheets/engrave.ts`) and two types from the highlighter
 * (`src/sheets/highlight.ts`). Both are Phase M4's, and the engraver is VexFlow's: ⛔ **neither
 * came in M3**, and nothing on the stage engraves. So the paper reads them here instead — the
 * numbers as Handscore's engraver set them at `7949472`, the types as the contract its
 * `SheetView` class keeps.
 *
 * ⛔ **Until M4 the stage stands no paper**: a sheet comes only from `Stage.setSheetBuilder`, and
 * nothing calls it (`StageView` does not), so `SheetsLayer` holds no sheet and draws nothing —
 * the desk, the stand and the lid stand bare, and the cameras frame them as Handscore framed a
 * song with no sheets.
 *
 * ⚠ **For M4**: import these from the engraver and the highlighter as Handscore did, and delete
 * this file. `SheetView` is structural on purpose — M4's real class is held to it by `tsc` the
 * moment it is handed to `setSheetBuilder`, so a member renamed on either side fails the build.
 */

import type { PartKind } from '../../bindings/score';

/** A page's size in the engraver's units (`sheets/engrave.ts`): A4's proportions. */
export const PAGE_W = 600;
export const PAGE_H = Math.round(PAGE_W * 1.414);

/** A part with a staff of its own (`sheets/engrave.ts`): the four parts and the drums. */
export type StaffPart = PartKind | 'drums';

/** A sheet on the desk (`sheets/engrave.ts`): a part's, or the full score. */
export type SheetKind = StaffPart | 'score';

/** A rectangle: on a page in its units, or on its canvas in pixels (`sheets/highlight.ts`). */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * ⛔ **An engraved sheet, lit by the music** — what `SheetsLayer` and the stage read of
 * Handscore's `SheetView` (`sheets/highlight.ts`), and nothing more.
 */
export interface SheetView {
  /** The canvas the paper's texture is made from: the page or pages shown now. */
  readonly live: HTMLCanvasElement;
  /** How long half a page takes to turn (FR-116): the motion setting's pace, 0 at Reduce. */
  setTurnMs(ms: number): void;
  /** A page is half-way through its turn. */
  readonly turning: boolean;
  /** The page each band of the sheet shows now, top to bottom. */
  shown(): number[];
  /** Whether the playhead is painted into the page (off: the stage draws it over the paper). */
  paintsPlayhead(on: boolean): void;
  /** Where the playhead stands now, in page units, or `null` while it is off the paper. */
  playheadAt(): Rect | null;
  readonly playheadColour: string;
  /** The canvas pixels changed since last asked: their rectangles, or `'all'`. */
  takeChanged(): Rect[] | 'all';
  /** The note ids lit now. */
  highlighted(): number[];
  /** The syllables lit now. */
  litWords(): string[];
  /** Light the sheet for `tick` and the notes `sounding` at it; `true` if anything changed. */
  draw(tick: number, sounding: Set<number>, now?: number): boolean;
}

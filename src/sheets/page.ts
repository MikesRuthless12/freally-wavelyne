/**
 * ⛔ **A sheet's page, in the engraver's units** — Phase M4, TASK-391: A4's proportions (1 : 1.414),
 * 600 units wide, as Freally Handscore's engraver set it (`engrave.ts` re-exports these).
 *
 * ⚠ **Its own module, and no VexFlow in it**: the stage's paper (`src/stage/sheets/paper.ts`)
 * sizes its desk from these two numbers, and the stage's chunk must not bring the engraver with
 * it — the engraver comes through its own door (`open.ts`) when a sheet is engraved.
 */

/** The page's width, in the engraver's units. */
export const PAGE_W = 600;
/** The page's height: A4 portrait. */
export const PAGE_H = Math.round(PAGE_W * 1.414);

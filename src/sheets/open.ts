/**
 * ⛔⛔ **THE ONE DOOR TO VEXFLOW: THE ENGRAVER LOADED WHEN A SHEET IS FIRST WANTED** — Phase M4,
 * TASK-391, TASK-397. Mirrors the stage's (`src/stage/open.ts`).
 *
 * VexFlow (its Bravura entry) and the sheets' engraver are a chunk of their own, fetched the first
 * time a sheet is engraved — the Sheets panel opened, the stage's desk given a song — and never
 * before: Wavelyne's cold start pays nothing for them. ⛔ **This dynamic `import()` is the only way
 * in**: every other module reaches the engraver as types alone, which the build erases.
 * `lazy.test.ts` walks the static imports from `main.tsx` and fails on the first that reaches
 * `vexflow` or the engraver.
 *
 * ⚠ Asked once: a second sheet, or the same one opened again, shares the first load. A load that
 * failed (the chunk could not be read) is not kept, so the next asking tries again.
 */

import { loadOnce } from '../lib/loadOnce';
import type * as EngraverModule from './engraver';

/** What the door opens onto: the engraver's module (`API.md`). */
export type SheetsModule = typeof EngraverModule;

/** The engraver's module, loaded the first time it is asked for (`lib/loadOnce.ts`). */
export const loadSheets: () => Promise<SheetsModule> = loadOnce(() => import('./engraver'));

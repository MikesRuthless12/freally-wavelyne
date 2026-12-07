/**
 * The four pianos' names — ⛔ **without three** (Phase M3, TASK-372).
 *
 * ▶ Handscore's `pianos/load.ts` held them beside the loader, which imports three. The stage's
 * follow (`../follow.ts`) names a piano before anything has loaded, so the names moved here, as
 * `webgl2Available` moved to `../webgl.ts` (TASK-371); `load.ts` re-exports them unchanged.
 */

/** The four pianos, in the picker's order (`scripts/build-models.mjs`'s MODELS). */
export const PIANOS = ['grand', 'acoustic', 'upright', 'honkytonk'] as const;
export type PianoId = (typeof PIANOS)[number];

/** Whether an instrument's asset (`InstrumentInfo.asset`) is one of the pianos the stage has. */
export const isPiano = (asset: string): asset is PianoId =>
  (PIANOS as readonly string[]).includes(asset);

/**
 * ⛔ **Each piano by its instrument's own name** — the stage header's piano picker (TASK-373).
 *
 * ⚠ MIDI Master's names for the factory library's four (`wavelyne-score`'s
 * `InstrumentId::display_name`: *"a readout that can lie will"*), and — as every instrument's name
 * in the browser — never translated: it is the instrument's name, not a sentence about it.
 */
export const PIANO_NAMES: Readonly<Record<PianoId, string>> = {
  grand: 'Grand Piano',
  acoustic: 'Acoustic Piano',
  upright: 'Upright Piano',
  honkytonk: 'Honky-Tonk Piano',
};

/**
 * The four pianos' names — ⛔ **without three** (Phase M3, TASK-372).
 *
 * ▶ Handscore's `pianos/load.ts` held them beside the loader, which imports three. The stage's
 * follow (`../follow.ts`) names a piano before anything has loaded, so the names moved here, as
 * `webgl2Available` moved to `../webgl.ts` (TASK-371); `load.ts` re-exports them unchanged.
 */

/**
 * The keyboards, in the picker's order (`scripts/build-models.mjs`'s MODELS): the four pianos,
 * then the keyboards of the stage's other families (Phase M14.2) — ⛔ the synth, every synth
 * sound's (TASK-951).
 */
export const PIANOS = [
  'grand',
  'acoustic',
  'upright',
  'honkytonk',
  'epiano',
  'wurlitzer',
  'clavinet',
  'harpsichord',
  'celesta',
  'toypiano',
  'organ',
  'churchorgan',
  'harmonium',
  'synth',
] as const;
/** The picker's families of them: the pianos, the keys, the organs, the synths (TASK-951, 952). */
export const ACOUSTIC_PIANOS = ['grand', 'acoustic', 'upright', 'honkytonk'] as const;
export const KEYS = [
  'epiano',
  'wurlitzer',
  'clavinet',
  'harpsichord',
  'celesta',
  'toypiano',
] as const;
export const ORGANS = ['organ', 'churchorgan', 'harmonium'] as const;
export const SYNTHS = ['synth'] as const;
export type PianoId = (typeof PIANOS)[number];

/**
 * ⛔ The keys each keyboard has, lowest and highest (TASK-951): the 88, or a shorter
 * keyboard's own — each key where the 88 put it (`keys.ts`' `place`), so the layout, the hands
 * and the names hold. `wavelyne-score`'s `hands::plan::keys_of` is the same table.
 */
export const KEYS_OF: Readonly<Record<PianoId, readonly [number, number]>> = {
  grand: [21, 108],
  acoustic: [21, 108],
  upright: [21, 108],
  honkytonk: [21, 108],
  epiano: [28, 100],
  wurlitzer: [33, 96],
  clavinet: [29, 88],
  harpsichord: [29, 89],
  celesta: [36, 96],
  toypiano: [48, 84],
  organ: [36, 96],
  churchorgan: [36, 96],
  harmonium: [29, 89],
  synth: [36, 96],
};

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
  epiano: 'Tine Electric Piano',
  wurlitzer: 'Reed Electric Piano',
  clavinet: 'Clav',
  harpsichord: 'Harpsichord',
  celesta: 'Celesta',
  toypiano: 'Toy Piano',
  organ: 'Organ',
  churchorgan: 'Church Organ',
  harmonium: 'Harmonium',
  // ⚠ The stage's own name, not one sound's: every synth sound stands on it (TASK-951).
  synth: 'Synth',
};

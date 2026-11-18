/**
 * ⛔ The touched families' models — ⛔ **without three** (as `pianos/ids.ts`): the stage's follow
 * names one before anything has loaded (Phase M14.2, TASK-950).
 */

/** The mallets (TASK-956), in the picker's order. */
export const MALLET_MODELS = ['marimba', 'xylophone', 'vibraphone', 'glockenspiel'] as const;
/** The brass (TASK-959), in the picker's order. */
export const BRASS_MODELS = ['trumpet', 'trombone', 'frenchhorn', 'tuba'] as const;
export type TouchModelId = (typeof MALLET_MODELS)[number] | (typeof BRASS_MODELS)[number];

/** Every touched model the stage has. */
export const TOUCH_MODELS: readonly TouchModelId[] = [...MALLET_MODELS, ...BRASS_MODELS];

/** Whether a stand's model (`StageStand.model`) is one the stage has. */
export const isTouchModel = (id: string): id is TouchModelId =>
  (TOUCH_MODELS as readonly string[]).includes(id);

/**
 * ⛔ Each by its instrument's own name — MIDI Master's (`wavelyne-score`'s
 * `InstrumentId::display_name`), never translated: it is the instrument's name.
 */
export const TOUCH_NAMES: Readonly<Record<TouchModelId, string>> = {
  marimba: 'Marimba',
  xylophone: 'Xylophone',
  vibraphone: 'Vibraphone',
  glockenspiel: 'Glockenspiel',
  trumpet: 'Trumpet',
  trombone: 'Trombone',
  frenchhorn: 'French Horn',
  tuba: 'Tuba',
};

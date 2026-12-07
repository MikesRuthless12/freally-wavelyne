/**
 * ⛔ **The stage's settings, as types** — Phase M3, TASK-371.
 *
 * ▶ Carried from Freally Handscore's `src/state/prefs.ts` at `7949472`, **its
 * two types only**: the stage's key labels and quality presets
 * (`src/stage/pianos/labels.ts`, `src/stage/Stage.ts`) — each with its list,
 * in the stage header's order, which the header offers and the preferences
 * document reads back against.
 *
 * ⚠ Handscore's store (each choice kept in `localStorage` under keys of its
 * own, read back at launch) did not come. The choices live in Wavelyne's own
 * preferences document (`state/preferences.ts`): the key labels and finger
 * numbers since TASK-373 (`Preferences.stage`, set in the stage's header by
 * `src/stage/settings.ts`), the quality since TASK-377.
 */

/** Settings → Key labels (FR-012), in the picker's order (Handscore's Settings: all, white, off). */
export const KEY_LABELS = ['all', 'white', 'off'] as const;
export type KeyLabels = (typeof KEY_LABELS)[number];

/** Settings → Quality (FR-013): Auto's probe first, then the presets from the best down. */
export const QUALITY_PREFS = ['auto', 'high', 'medium', 'low'] as const;
export type QualityPref = (typeof QUALITY_PREFS)[number];

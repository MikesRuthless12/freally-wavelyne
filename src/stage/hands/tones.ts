/**
 * ⛔ **The hands' six skin tones** (Handscore's PRD § 8 Settings, roadmap TASK-038), as names alone
 * — Phase M3, TASK-377: the stage's header and the preferences document (`state/preferences.ts`)
 * read them before the stage's code, and three with it, has loaded (`lazy.test.ts`). The skins
 * themselves are `rig.ts`', which re-exports these.
 */

/** The six skin tones: 1 the fairest … 6 the darkest. */
export const TONES = [1, 2, 3, 4, 5, 6] as const;
export type Tone = (typeof TONES)[number];
/** Handscore's default: the middle of the six. */
export const DEFAULT_TONE: Tone = 3;

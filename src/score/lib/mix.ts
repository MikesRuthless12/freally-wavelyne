/**
 * ⛔ **Who is heard, as Handscore's page decides it** — Phase M3, TASK-371.
 *
 * ▶ Carried from Freally Handscore's `src/lib/mix.ts` at `7949472`, **this one
 * function only**: the stage asks it which parts sound (`src/stage/sounding.ts`)
 * and the kit's mock plan which drums are played (`score/test/ipc-mock-kit.ts`).
 * ⚠ The rest of that file was Handscore's own mixer — the fader's law along its
 * printed track, the strip's knobs, a solo press — and Wavelyne's mixer is its
 * own (`src/components/mixer`), so none of it came.
 */

import type { ArrangementPart } from '../../bindings/score';

/** Whether `part` is heard (`Arrangement::heard`): mute wins over solo. */
export function heard(
  parts: readonly ArrangementPart[],
  part: Pick<ArrangementPart, 'muted' | 'solo'>,
  drumsSolo = false,
): boolean {
  return !part.muted && (part.solo || !(drumsSolo || parts.some((p) => p.solo)));
}

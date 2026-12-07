/**
 * ⛔⛔ **THE SHOTS, IN V'S ORDER — WITHOUT THREE** — Phase M3, TASK-377 (Handscore's PRD FR-030,
 * owner instructions 20, 135 and 137).
 *
 * Every stand's camera is **Front, Top and Side** — the standard three, in the order `V` steps
 * through them — and then its own **hand shots**, the close cameras that follow a hand as it plays:
 * a piano's left and right hand, a guitar's fretting and picking hand, the pads' hands, the kit's
 * hands and feet.
 *
 * ▶ Carried out of `shots.ts` and `handShots.ts` (Handscore's `src/scene/camera`), which re-export
 * them, so the stage's header and `V` / `Shift+V` (`views.ts`, `lib/shortcuts.ts`) can read them
 * before the stage's code has loaded. ⛔ **No three here** (`lazy.test.ts`): these are names, and
 * the poses that frame them stay behind `open.ts`'s door.
 */

import type { View } from '../../bindings/score';

/** A camera shot: the core's `View`. */
export type Shot = View;

/** The standard three, every stand's, in the order V steps through them (owner instruction 20). */
export const SHOTS: readonly Shot[] = ['front', 'top', 'side'];

/** The shots that follow a hand. */
export const HAND_SHOTS = [
  'leftHand',
  'rightHand',
  'frettingHand',
  'pickingHand',
  'hands',
  'feet',
] as const satisfies readonly Shot[];

export type HandShot = (typeof HAND_SHOTS)[number];

export const isHandShot = (shot: Shot): shot is HandShot =>
  (HAND_SHOTS as readonly Shot[]).includes(shot);

/** What stands on the stage (the hand shots are framed for each). */
export type HandStand = 'piano' | 'guitar' | 'pads' | 'kit' | 'touch';

/** The hand shots each stand has, after its Front, Top and Side, in V's order. */
export const HAND_SHOTS_OF: Record<HandStand, readonly HandShot[]> = {
  piano: ['leftHand', 'rightHand'],
  guitar: ['frettingHand', 'pickingHand'],
  pads: ['hands'],
  kit: ['hands', 'feet'],
  // ⛔ The touched families (Phase M14.2): both hands, as at the pads.
  touch: ['hands'],
};

/** ⛔ The shots on `stand`, in V's order: the standard three, then its hand shots. */
export function shotsOf(stand: HandStand): readonly Shot[] {
  return [...SHOTS, ...HAND_SHOTS_OF[stand]];
}

/**
 * ⛔ The shot `view` is on `stand`: itself where the stand has it, else Front — a hand shot of
 * another stand (the kit's feet with a piano standing) is never framed on one that has no such hand.
 */
export function shotOn(stand: HandStand, view: Shot): Shot {
  return shotsOf(stand).includes(view) ? view : 'front';
}

/** The shot `by` steps on from `view` on `stand` (`V` 1, `Shift+V` −1), round and round. */
export function stepShot(stand: HandStand, view: Shot, by: 1 | -1): Shot {
  const shots = shotsOf(stand);
  const at = shots.indexOf(shotOn(stand, view));
  return shots[(at + by + shots.length) % shots.length]!;
}

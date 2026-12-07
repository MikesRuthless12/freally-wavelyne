/**
 * ⛔⛔ **THE STAGE'S CAMERA: WHICH SHOT, AND V / SHIFT+V** — Phase M3, TASK-377 (Freally Handscore's
 * PRD FR-030, its `state/stage.ts`' `view`, `setView` and `stepView`).
 *
 * The view the stage is in or gliding to — Front, Top, Side or a hand shot (`camera/order.ts`) —
 * chosen in the stage's header (`StagePanel.tsx`) or stepped by `V` and `Shift+V` while the stage
 * has the focus (`lib/shortcuts.ts`' scope, dispatched by `lib/useShortcuts.ts`), and drawn by
 * `StageView` (a 1.4 s glide, a cut under reduced motion).
 *
 * - ⛔ **Of what stands**: the shots step round the stand `StageView` draws ([`setStand`], what the
 *   bridge stood for the followed track), and a hand shot another stand has is that stand's Front
 *   (`shotOn`) — the kit's feet with a piano standing frame the piano, never a hand that is not
 *   there. ⚠ The view itself is kept as asked, so a track followed again on its kit is seen from
 *   its feet again.
 * - ⚠ **Session state**, as the followed track is: Handscore kept the view with its project's
 *   session; Wavelyne's stage is a view of the project, and where its camera stands is not the
 *   song's.
 *
 * ⛔ **No three here** (`lazy.test.ts`): names alone.
 */

import { create } from 'zustand';

import { shotOn, stepShot, type HandStand, type Shot } from './camera/order';
import type { StageInstrument } from './input';

interface StageShot {
  /** The view asked for: `StageView` frames it on what stands (`shotOn`). */
  readonly view: Shot;
  /** What `StageView` stands now, whose shots `V` steps round. */
  readonly stand: HandStand;
}

const AT_REST: StageShot = { view: 'front', stand: 'piano' };

export const useStageShot = create<StageShot>(() => AT_REST);

/** What stands, as the shots are framed for it: the piano at rest before anything is told. */
export function standOf(instrument: StageInstrument | null | undefined): HandStand {
  return instrument?.kind ?? 'piano';
}

/** `StageView`'s: what it stands now (the piano at rest, a guitar, the pads or the kit). */
export function setStand(stand: HandStand): void {
  if (useStageShot.getState().stand !== stand) useStageShot.setState({ stand });
}

/** The view the header chose. */
export function setView(view: Shot): void {
  useStageShot.setState({ view });
}

/** ⛔ `V` (1) or `Shift+V` (−1): the next shot of what stands, or the one before, round and round. */
export function stepView(by: 1 | -1): void {
  const { stand, view } = useStageShot.getState();
  setView(stepShot(stand, view, by));
}

/** The view as the stage frames it on what stands now (the header shows this). */
export function useShownView(instrument: StageInstrument | null | undefined): Shot {
  const view = useStageShot((state) => state.view);
  return shotOn(standOf(instrument), view);
}

/** ⚠ For the tests, which share one module between cases. */
export function resetViewsForTest(): void {
  useStageShot.setState(AT_REST);
}

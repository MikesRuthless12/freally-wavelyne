/**
 * ⛔ **The stage on screen, for what draws it elsewhere** — Phase M3, TASK-372.
 *
 * The arrangement's ruler shows the stage at the tick under the pointer (`Preview.tsx`, Handscore's
 * transport preview): it asks the one stage the window has to draw that moment small. `StageView`
 * puts its stage here once it stands and takes it away as it goes, so the preview draws only
 * while the stage panel is open — and ⛔ **never loads three**: this module knows the stage as a
 * type alone (`lazy.test.ts`), and with nothing here the preview draws nothing.
 */

import { create } from 'zustand';

// ⚠ A type only, erased from the build.
import type { Stage } from './Stage';

/** What the preview asks of the stage: `Stage`'s own method, named so a test can stand one in. */
export type Previewing = Pick<Stage, 'previewTick'>;

interface LiveStage {
  /** The stage on screen, or `null`: the panel is closed, or its stage has not stood yet. */
  readonly stage: Previewing | null;
}

export const useLiveStage = create<LiveStage>(() => ({ stage: null }));

/** `StageView`'s: its stage is on screen (or, `null`, no longer). */
export function setLiveStage(stage: Previewing | null): void {
  useLiveStage.setState({ stage });
}

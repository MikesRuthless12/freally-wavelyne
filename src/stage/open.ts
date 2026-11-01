/**
 * ⛔⛔ **THE ONE DOOR TO THREE: THE STAGE LOADED WHEN IT FIRST OPENS** — Phase M3, TASK-371.
 *
 * three.js and the stage's 22 thousand lines are a chunk of their own, fetched the first time a
 * stage is shown and never before: Wavelyne's cold start (under 3 s, the roadmap's) pays nothing
 * for a view the producer may never open. ⛔ **This dynamic `import()` is the only way in** —
 * every other module reaches the stage's code as types alone, which the build erases.
 * `lazy.test.ts` walks the static imports from `main.tsx` and from `StageView.tsx` and fails on
 * the first that reaches `three` or `Stage.ts`.
 *
 * ⚠ Asked once: a second view, or the same one opened again, shares the first load. A load that
 * failed (the chunk could not be read) is not kept, so the next opening tries again.
 */

import type * as StageModuleType from './Stage';

/** What the door opens onto: the stage's module. */
export type StageModule = typeof StageModuleType;

let loading: Promise<StageModule> | null = null;

/** The stage's module, loaded the first time it is asked for. */
export function loadStage(): Promise<StageModule> {
  if (loading === null) {
    const pending = import('./Stage');
    loading = pending;
    pending.catch(() => {
      if (loading === pending) loading = null;
    });
  }
  return loading;
}

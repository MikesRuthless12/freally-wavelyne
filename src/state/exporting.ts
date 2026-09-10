/**
 * ⛔ **What Settings ▸ Export can offer, and what a bounce in flight reports.**
 *
 * ▶ TASK-097A. ⚠ **The options come from Rust and are never typed here** — see
 * `wavelyne_app::exporting`. A picker with its own copy of the rate list will
 * offer a rate the engine refuses, and the failure arrives at the end of a
 * bounce rather than in the menu.
 */

import { create } from 'zustand';

import type { Bouncing } from '../bindings/Bouncing';
import type { Options } from '../bindings/Options';
import { callBackend } from '../lib/backend';

interface ExportStore {
  /** The lists to draw. ⚠ Empty until asked for. */
  readonly options: Options;
  /**
   * ⛔ **What a bounce is doing**, or `null` when none is running.
   *
   * ⚠ `null` is not the same as a bounce at zero: one draws nothing, the other
   * draws an empty bar — the same distinction the indexer makes.
   */
  readonly bouncing: Bouncing | null;
}

const EMPTY: Options = { formats: [], rates: [], depths: [] };

export const useExportOptions = create<ExportStore>(() => ({
  options: EMPTY,
  bouncing: null,
}));

/** ⚠ Asked for once — the lists are compiled in. */
export async function refreshExportOptions(): Promise<void> {
  const options = await callBackend<Options>('export_options', {});
  if (options !== undefined) useExportOptions.setState({ options });
}

/** ⚠ Progress arrives per file from the backend. */
export function absorbBouncing(progress: Bouncing | null): void {
  useExportOptions.setState({ bouncing: progress });
}

/**
 * ⛔⛔ **HOW FAR THROUGH THE WHOLE JOB — AND IT IS NOT `file / files`.**
 *
 * ▶ TASK-097A: *"per-file progress AND overall progress when writing stems,
 * because 'file 7 of 24' is the number a producer actually wants."*
 *
 * ⚠ **The finished files PLUS the fraction of this one.** `file / files` alone
 * jumps in steps, reads as stuck for the whole of a long stem, and shows 1/24
 * done the instant the first one *starts* — an overall bar that is ahead of the
 * truth from its first frame.
 *
 * ⚠ **The same arithmetic as `Bouncing::overall_fraction` in Rust**, and
 * `the two agree` in `exportsection.test.tsx` drives the same cases through
 * both so they cannot drift.
 */
export function overallFraction(progress: Bouncing): number {
  if (progress.files === 0) return 1;
  const finished = Math.max(progress.file - 1, 0);
  return (finished + fileFraction(progress)) / progress.files;
}

/** How far through the current file, `0…1`. ⚠ An empty file is done. */
export function fileFraction(progress: Bouncing): number {
  if (progress.total === 0) return 1;
  return progress.done / progress.total;
}

/** ⚠ For a test that needs the store not to leak between cases. */
export function resetExportForTest(): void {
  useExportOptions.setState({ options: EMPTY, bouncing: null });
}

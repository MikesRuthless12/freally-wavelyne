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
import type { MeterSnapshot } from '../lib/meterBridge';

import { onSnapshot } from './meters';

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

/**
 * ⛔⛔ **ONE SNAPSHOT'S WORTH OF EXPORT PROGRESS** — TASK-097A.
 *
 * ⚠ **This function had ZERO callers for two phases**, and so did the whole
 * mechanism behind it: nothing in Rust ever built a `Bouncing`, nothing carried
 * one across the seam, and nothing drew one. It is this project's signature
 * defect — a mechanism that outlived its only caller — sitting in the front
 * end with its own passing unit tests. ▶ It has a caller now, and the caller is
 * [[watchExporting]].
 *
 * ⛔ **The figures ride the meter snapshot**, because `app.emit` reaches nobody
 * in this product: no capability is granted, and a push channel was built here
 * once, unit-tested green, and did nothing at all in the shipped application.
 * See the closing note in `lib/backend.ts`.
 *
 * ⚠ **`file` is 1-based, so `0` is the off state** rather than the first file.
 * A zero-based courier would make *"no export"* and *"writing the first stem"*
 * the same value on the wire.
 */
export function absorbBouncing(snapshot: MeterSnapshot): void {
  const { exportFile, exportFiles, exportPermille } = snapshot.signals;
  const running = exportFile > 0 && exportFiles > 0;
  const next: Bouncing | null = running
    ? { file: exportFile, files: exportFiles, permille: exportPermille }
    : null;

  // ⚠ **Only when it changed.** This runs at frame rate, and an unconditional
  // `setState` is sixty store writes and sixty listener sweeps a second for
  // three numbers that move a handful of times. ▶ The rule `state/drop.ts` and
  // `state/convert.ts` both follow on this channel.
  const held = useExportOptions.getState().bouncing;
  if (held === null && next === null) return;
  if (
    held !== null &&
    next !== null &&
    held.file === next.file &&
    held.files === next.files &&
    held.permille === next.permille
  ) {
    return;
  }
  useExportOptions.setState({ bouncing: next });
}

/** ⛔ **Connects this window's export bar to the backend.** Returns a disconnect. */
export function watchExporting(): () => void {
  return onSnapshot(absorbBouncing);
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

/** How far through the current file, `0…1`. */
export function fileFraction(progress: Bouncing): number {
  return Math.min(Math.max(progress.permille, 0), 1000) / 1000;
}

/** ⚠ For a test that needs the store not to leak between cases. */
export function resetExportForTest(): void {
  useExportOptions.setState({ options: EMPTY, bouncing: null });
}

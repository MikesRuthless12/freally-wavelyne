/**
 * ⛔⛔ **THE FINAL CHECK WINDOW'S SEAM** — Phase M6 (TASK-417–419). One function
 * per command of `src-tauri/src/finalcheck.rs`, typed by the bindings the Rust
 * generates, so the page and the backend cannot disagree about a shape.
 *
 * ⛔ **The page never names a path**: a folder, a file to check and a report's
 * destination are the producer's answers to the operating system's dialogs,
 * asked by the backend; a master is named by its destination's id.
 */

import { callBackendResult, hasBackend, type BackendResult } from '../lib/backend';

import type { FinalCheckOpen } from '../bindings/FinalCheckOpen';
import type { FinalCheckState } from '../bindings/FinalCheckState';
import type { HearAsView } from '../bindings/HearAsView';
import type { MastersReport } from '../bindings/MastersReport';
import type { MasterTarget } from '../bindings/MasterTarget';
import type { MixReport } from '../bindings/MixReport';
import type { SpecReport } from '../bindings/SpecReport';
import type { SpecSource } from '../bindings/SpecSource';
import type { SpecTable } from '../bindings/SpecTable';
import type { SpecTargets } from '../bindings/SpecTargets';
import type { StaircaseSettings } from '../bindings/StaircaseSettings';
import type { StaircaseView } from '../bindings/StaircaseView';

/** Everything the window opens with. */
export function openFinalCheck(): Promise<BackendResult<FinalCheckOpen>> {
  return callBackendResult<FinalCheckOpen>('finalcheck_open');
}

/** ⛔ TASK-417: the masters the producer sets, remembered (numbers they type, never a platform). */
export function saveMasterTargets(
  targets: readonly MasterTarget[],
): Promise<BackendResult<FinalCheckState>> {
  return callBackendResult<FinalCheckState>('finalcheck_targets', { targets: [...targets] });
}

/** TASK-417: one master per master set; `null` when the folder picker was cancelled. */
export function makeMasters(): Promise<BackendResult<MastersReport | null>> {
  return callBackendResult<MastersReport | null>('finalcheck_masters');
}

/** ⛔ TASK-420: *Mix it for me* — every unlocked part's cards, each from its own part; one undo. */
export function mixItForMe(): Promise<BackendResult<MixReport>> {
  return callBackendResult<MixReport>('finalcheck_mix_it');
}

/** ⛔ *Land the master* — the whole mix on the producer's first master; its own press, one undo. */
export function landMaster(): Promise<BackendResult<MixReport>> {
  return callBackendResult<MixReport>('finalcheck_land_master');
}

/** TASK-418: hear the monitor as a speaker — monitoring only. */
export function setHearAs(view: HearAsView): Promise<BackendResult<HearAsView>> {
  return callBackendResult<HearAsView>('finalcheck_hear_as', { view });
}

/** TASK-419: the Loudness Staircase of the session's mix. */
export function measureStaircase(
  settings: StaircaseSettings,
): Promise<BackendResult<StaircaseView>> {
  return callBackendResult<StaircaseView>('finalcheck_staircase', { settings });
}

/** TASK-419: the producer's edited Spec Gate targets, kept on this machine. */
export function saveSpecTargets(table: SpecTable): Promise<BackendResult<SpecTargets>> {
  return callBackendResult<SpecTargets>('finalcheck_spec_targets_save', { table });
}

/** TASK-419: back to the shipped targets. */
export function resetSpecTargets(): Promise<BackendResult<SpecTargets>> {
  return callBackendResult<SpecTargets>('finalcheck_spec_targets_reset');
}

/** TASK-419: a file measured against a target; `null` when the file picker was cancelled. */
export function checkSpec(
  source: SpecSource,
  target: string,
): Promise<BackendResult<SpecReport | null>> {
  return callBackendResult<SpecReport | null>('finalcheck_spec_check', { source, target });
}

/** What a report is saved as. */
export type ReportKind = 'html' | 'json' | 'pdf';

/**
 * ⛔ TASK-419: **a report's bytes, saved where the producer chooses** — the raw
 * body and nothing else, its kind and a suggested name in two headers (never a
 * path). `null` when the save dialog was cancelled.
 */
export async function saveReport(
  kind: ReportKind,
  bytes: Uint8Array,
  name: string,
): Promise<BackendResult<string | null>> {
  if (!hasBackend()) return {};
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const value = await invoke<string | null>('finalcheck_report_save', bytes, {
      // ⚠ A header carries ASCII alone: the name crosses percent-encoded.
      headers: { 'x-report-kind': kind, 'x-report-name': encodeURIComponent(name) },
    });
    return { value };
  } catch (reason) {
    return { error: typeof reason === 'string' ? reason : String(reason) };
  }
}

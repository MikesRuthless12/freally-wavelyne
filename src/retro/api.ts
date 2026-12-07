/**
 * ⛔⛔ **WAVELYNE RETRO RECORD'S SEAM** — TASK-481–483. One function per command of
 * `src-tauri/src/retro.rs`, typed by the bindings the Rust generates, so the page and the backend
 * cannot disagree about a status, a setting or a save.
 *
 * ⛔ **The page never names a path and never receives a sample.** It asks for a status, the
 * waveform's peaks and a save; the file a save wrote is told by its name alone. A refusal is a
 * catalogue key (`retro.*`), said in the producer's language by `refusalOf`.
 */

import { callBackendResult, type BackendResult } from '../lib/backend';

import type { RetroSaveAnswer } from '../bindings/RetroSaveAnswer';
import type { RetroSaveAsk } from '../bindings/RetroSaveAsk';
import type { RetroSettings } from '../bindings/RetroSettings';
import type { RetroStatus } from '../bindings/RetroStatus';
import type { RetroTrayLabels } from '../bindings/RetroTrayLabels';
import type { RetroWave } from '../bindings/RetroWave';

/** ⛔ The local time's offset from UTC, in minutes east — a saved file is named in local time. */
function offsetMinutes(): number {
  return -new Date().getTimezoneOffset();
}

/** What the panel and the indicator are told. */
export function retroStatus(): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_status');
}

/** New settings (the global hotkey and the tray are `retroTriggers`'). */
export function retroSet(settings: RetroSettings): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_set', { settings });
}

/** ⛔ Capture on or off — the press. */
export function retroCapture(on: boolean): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_capture', { on, offsetMinutes: offsetMinutes() });
}

/** ⛔ The panic wipe: everything held zeroed and released. */
export function retroWipe(): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_wipe');
}

/** The gate: the next three seconds are the room. */
export function retroCalibrate(): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_calibrate');
}

/** The foot-switch learns the next controller pressed. */
export function retroLearn(on: boolean): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_learn', { on });
}

/** The waveform of everything held, in `columns`. */
export function retroWave(columns: number): Promise<BackendResult<RetroWave>> {
  return callBackendResult<RetroWave>('retro_wave', { columns });
}

/** ⛔ A save. */
export function retroSave(ask: RetroSaveAsk): Promise<BackendResult<RetroSaveAnswer>> {
  return callBackendResult<RetroSaveAnswer>('retro_save', { ask, offsetMinutes: offsetMinutes() });
}

/** ⛔ The opt-in triggers: the global hotkey on `chord`, and the tray in the page's words. */
export function retroTriggers(
  hotkey: boolean,
  tray: boolean,
  chord: string,
  labels: RetroTrayLabels,
): Promise<BackendResult<RetroStatus>> {
  return callBackendResult<RetroStatus>('retro_triggers', { hotkey, tray, chord, labels });
}

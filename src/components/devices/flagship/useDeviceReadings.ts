/**
 * ⛔⛔ **A SHOWN DEVICE'S OWN READINGS, READ WHILE ITS FACE IS** — TASK-654.
 *
 * `StockDevice::readings` hands up to eight numbers whose meaning the device's face knows; the
 * audio thread copies them after each block of a device whose face is shown
 * (`wavelyne_audio::faces`), and `device_readings` reads them (`wavelyne_app::facereadings`). This
 * holds the device shown for as long as the face is mounted (`showFace`, reference-counted with
 * the panel's own picture) and reads every [[READ_EVERY_MS]] while they change (once a second
 * while they do not, never in a hidden window: `state/faceAsk.ts`), as Wavelyne Sub's face reads
 * its view. ⚠ `null` until the engine has answered — and always with no engine (a browser, a test):
 * a face draws nothing from it then, never a resting value that looks live.
 *
 * ⚠ Generic: any face whose device hands readings can use it, and decode its own.
 */

import { useEffect } from 'react';

import { showFace } from '../../../state/faces';
import { useDeviceReadings as useShownReadings } from '../faceReadings';

/** How often the readings are read while shown and changing, ms. */
export const READ_EVERY_MS = 100;

export function useDeviceReadings(device: string): readonly number[] | null {
  // ⚠ Shown for as long as this face is — the engine copies a device's readings only then.
  useEffect(() => showFace(device, 0), [device]);
  // ⛔ TASK-679D: the one ask every face shares (`state/faceAsk.ts`), never a timer of its own.
  return useShownReadings(device, READ_EVERY_MS);
}

/** ⛔ A reading by its place, or `null` when there is none (or it is not a number). */
export function readingAt(values: readonly number[] | null, at: number): number | null {
  const value = values?.[at];
  return value === undefined || !Number.isFinite(value) ? null : value;
}

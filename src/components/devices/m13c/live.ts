/**
 * ⛔ **THE THREE FACES, LIVE** — TASK-654: the device's own readings and the face bank's levels.
 */

import { useLiveFace } from '../../../state/faces';
import { useDeviceReadings } from '../faceReadings';

/** ⛔ What a face reads live: the device's own readings, and its levels in and out (linear). */
export interface Live {
  readonly readings: readonly number[] | null;
  readonly levelIn: number | null;
  readonly levelOut: number | null;
}

/**
 * ⛔⛔ **THE DEVICE, LIVE, WHILE ITS FACE IS ON SCREEN**: shown to the engine (the face bank copies
 * its sound and its readings only while a face asks — `useLiveFace`), its own readings over
 * `device_readings`, its levels from the bank's newest block. ⚠ `null` until the engine answers.
 */
export function useLive(device: string): Live {
  const live = useLiveFace(device, 0);
  const readings = useDeviceReadings(device);
  const latest = live?.latest ?? null;
  return {
    readings,
    levelIn: latest?.levelIn ?? null,
    levelOut: latest?.levelOut ?? null,
  };
}

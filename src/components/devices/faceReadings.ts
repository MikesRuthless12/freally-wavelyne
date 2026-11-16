/**
 * ⛔⛔ **A SHOWN DEVICE'S OWN READINGS** — TASK-635 (Phase M12's faces): up to eight numbers
 * whose meaning the device's face knows (`StockDevice::readings`), copied by the audio thread
 * after each block of a shown device and read here over `device_readings`. And the one way a
 * face writes a level. ⚠ Apart from the components, so each is tested alone.
 */

import { useMemo } from 'react';

import { useAnswer } from '../../state/faceAsk';

/** ⛔ How often a shown face reads its device's own readings, in milliseconds. */
export const READINGS_POLL_MS = 100;

/**
 * ⛔⛔ **THE DEVICE'S OWN READINGS, LIVE** — `device_readings` while the face is mounted and its
 * window awake, asked through `state/faceAsk.ts` (TASK-679D): every `everyMs` while they change,
 * once a second while they do not, one ask for however many faces show the device, and a face
 * drawn again only when they differ. `null` until the engine answers, with no engine, and while
 * the device's face is not shown: the face then draws nothing from them. ⚠ A value the engine
 * could not make a number of arrives as `NaN`, which every face draws as nothing.
 */
export function useDeviceReadings(
  device: string | undefined,
  everyMs: number = READINGS_POLL_MS,
): readonly number[] | null {
  const answer = useAnswer<readonly (number | null)[]>(
    'device_readings',
    device === undefined ? null : { device },
    everyMs,
  );
  return useMemo(
    () =>
      answer === null
        ? null
        : answer.map((value) => (typeof value === 'number' ? value : Number.NaN)),
    [answer],
  );
}

/** One reading by its slot, or `null` for none (no readings yet, or not a number). */
export function readingAt(readings: readonly number[] | null, slot: number): number | null {
  const value = readings?.[slot];
  return value === undefined || Number.isNaN(value) ? null : value;
}

/** ⚠ At or under this a level is silence, drawn as `−∞`. */
export const SILENT_DB = -119;

/**
 * ⛔ **Decibels as a face shows them** — tabular, one decimal, a true minus; `signed` puts a plus
 * on a lift. `null` for a reading that is not a number, which a face shows as nothing.
 */
export function dbText(db: number | null | undefined, signed = false): string | null {
  if (db === undefined || db === null || Number.isNaN(db)) return null;
  if (db <= SILENT_DB) return '−∞';
  if (!Number.isFinite(db)) return '+∞ dB';
  const rounded = Math.round(db * 10) / 10;
  const sign = rounded < 0 ? '−' : signed && rounded > 0 ? '+' : '';
  return `${sign}${Math.abs(rounded).toFixed(1)} dB`;
}

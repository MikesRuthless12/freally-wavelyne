/**
 * ⛔⛔ **A SHOWN DEVICE'S OWN READINGS, AND HOW A FACE SAYS THEM** — TASK-654.
 *
 * Up to eight numbers each device hands its face (`StockDevice::readings`), copied by the audio
 * thread after each block of a shown device and read over the generic `device_readings`. ⛔ Each
 * read from the place the device writes it ([`READINGS`], held against the Rust side's own names
 * by the faces' fixture); `null` until the engine has measured something, and the face then draws
 * nothing from them — never a resting figure.
 */

import { pitchName } from '../../../lib/notes';
import { readingAt, useDeviceReadings } from '../faceReadings';

/** ⛔ How often a shown face reads its device's readings, in milliseconds. */
export const READINGS_POLL_MS = 100;

/**
 * ⛔ **Where each device's readings sit** — `wavelyne_dsp::devices::m13b_readings`, carried to the
 * page by the faces' fixture (`controls.fixture.json`), which `m13b.test.tsx` holds these to.
 */
export const READINGS = {
  voice_changer: {
    heardHz: 0,
    sungHz: 1,
    shift: 2,
    formant: 3,
    voiced: 4,
    key: 5,
    latencyMs: 6,
    note: 7,
  },
  reverb: { rt60: 0, early: 1, dynamicsDb: 2, gate: 3, inPeak: 4, outPeak: 5, mode: 6, era: 7 },
  plate: { rt60: 0, inPeak: 1, outPeak: 2, pull: 3, hold: 4 },
  room: { inPeak: 0, outPeak: 1, inClip: 2, outClip: 3, rt60: 4 },
} as const;

/**
 * ⛔⛔ **THE DEVICE'S OWN READINGS, LIVE** — `device_readings` while the face is mounted and its
 * window awake: the one reader every face shares (`../faceReadings`, TASK-679D), at `every` ms
 * while they change. `null` until the engine answers, with no engine, and while the device's
 * face is not shown. ⚠ A value the engine could not make a number of is `NaN`, which every face
 * draws as nothing.
 */
export function useReadings(
  device: string,
  every: number = READINGS_POLL_MS,
): readonly number[] | null {
  return useDeviceReadings(device, every);
}

/** ⛔ The reading in `slot`, or `null` — the one copy, `../faceReadings`. */
export { readingAt };

/** ⚠ At or under this a level is silence, drawn as `−∞`. */
const SILENT_DB = -119;
/** The true minus a figure is written with. */
const MINUS = '−';

function signed(value: number, decimals: number, plus: boolean): string {
  const rounded = Number(value.toFixed(decimals));
  const sign = rounded < 0 ? MINUS : plus && rounded > 0 ? '+' : '';
  return `${sign}${Math.abs(rounded).toFixed(decimals)}`;
}

/** ⛔ A peak (linear) as decibels: `−6.0 dB`, `−∞` for silence; `null` for no reading. */
export function peakText(peak: number | null): string | null {
  if (peak === null) return null;
  const db = peak > 0 ? 20 * Math.log10(peak) : -Infinity;
  if (!(db > SILENT_DB)) return `${MINUS}∞`;
  return `${signed(db, 1, true)} dB`;
}

/** Decibels as a face shows them: `−3.5 dB`. */
export function dbText(db: number | null, plus = false): string | null {
  if (db === null) return null;
  if (!(db > SILENT_DB)) return `${MINUS}∞`;
  return `${signed(db, 1, plus)} dB`;
}

/** ⛔ A decay: `1.84 s`, `12.3 s`; `∞` for one that never ends. */
export function secondsText(seconds: number | null): string | null {
  if (seconds === null) return null;
  if (!Number.isFinite(seconds) || seconds > 9_999) return '∞';
  return `${seconds.toFixed(seconds < 10 ? 2 : 1)} s`;
}

/** Semitones with their sign: `+7.0 st`. */
export function semitonesText(semitones: number | null): string | null {
  return semitones === null ? null : `${signed(semitones, 1, true)} st`;
}

/** Milliseconds: `13.4 ms`. */
export function msText(ms: number | null): string | null {
  return ms === null ? null : `${ms.toFixed(1)} ms`;
}

/** A share, `0 ..= 1`, as a percentage: `42 %`. */
export function shareText(share: number | null): string | null {
  return share === null ? null : `${String(Math.round(share * 100))} %`;
}

/** ⛔ A MIDI note with its fraction as a name and its cents off: `A3 −12¢`, `C5`. */
export function noteText(note: number | null): string | null {
  if (note === null || note < 0) return null;
  const nearest = Math.round(note);
  const cents = Math.round((note - nearest) * 100);
  return `${pitchName(nearest)}${cents === 0 ? '' : ` ${signed(cents, 0, true)}¢`}`;
}

/** Hertz as a MIDI note with its fraction, or `null` for none (0 Hz is no pitch). */
export function noteOfHz(hz: number | null): number | null {
  return hz === null || !(hz > 0) ? null : 69 + 12 * Math.log2(hz / 440);
}

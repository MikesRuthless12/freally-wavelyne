/**
 * ⛔⛔ **WHERE EACH LIVE READING SITS, AND HOW A FACE SAYS IT** — TASK-654: Wavelyne Pitch Delay's,
 * Lo-Fi's and Stutter's readings (`StockDevice::readings`, read over `device_readings` while the
 * face is shown). ⚠ Each place is the Rust side's own name (`pitch_delay_reading`,
 * `lo_fi_reading`, `stutter_face::reading`), held against them by `controls.fixture.json`.
 *
 * ⛔ A reading that has not arrived is `null`, and a face draws nothing from it — never a resting
 * picture. ⚠ Data and formatting only: no React here.
 */

import { readingAt } from '../faceReadings';

/** ⛔ Wavelyne Pitch Delay's: what the engine is doing now, after the morph, shapes and sync. */
export const PITCH_DELAY = {
  delayMs: 0,
  pitchSt: 1,
  feedback: 2,
  morphX: 3,
  morphY: 4,
  gate: 5,
  spliceMs: 6,
  voices: 7,
} as const;

/** ⛔ Wavelyne Lo-Fi's: each module's movement now, the record's speed and the drift's head. */
export const LO_FI = {
  surface: 0,
  drift: 1,
  grit: 2,
  crush: 3,
  ambience: 4,
  loss: 5,
  platter: 6,
  head: 7,
} as const;

/** ⛔ Wavelyne Stutter's: the step and the pattern playing, how many lanes, whether it is placed. */
export const STUTTER = {
  step: 0,
  lanesPlaying: 1,
  pattern: 2,
  placed: 3,
} as const;

/** ⛔ The most grains Pitch Delay sounds at once — its voice ring's LEDs, one a grain. */
export const VOICE_RING = 32;

/** One reading by its place, or `null`. */
export function at(readings: readonly number[] | null, slot: number): number | null {
  return readingAt(readings, slot);
}

/** A true minus, the way every readout here writes one. */
function signed(value: number, digits: number, plus = true): string {
  const rounded = Number(value.toFixed(digits));
  const sign = rounded < 0 ? '−' : plus && rounded > 0 ? '+' : '';
  return `${sign}${Math.abs(rounded).toFixed(digits)}`;
}

/** Milliseconds as a readout: whole below a second's tenth, `1.25 s` from a second up. */
export function msText(ms: number | null): string {
  if (ms === null) return '—';
  return ms >= 1_000 ? `${(ms / 1_000).toFixed(2)} s` : `${ms.toFixed(ms < 100 ? 1 : 0)} ms`;
}

/** Semitones as a readout, signed. */
export function stText(st: number | null): string {
  return st === null ? '—' : `${signed(st, Number.isInteger(st) ? 0 : 1)} st`;
}

/** A percentage as a readout. */
export function percentText(value: number | null, plus = false): string {
  return value === null ? '—' : `${signed(value, 0, plus)} %`;
}

/** A linear peak as decibels, `−∞` at silence. */
export function peakDb(linear: number | null | undefined): string {
  if (linear === null || linear === undefined || !Number.isFinite(linear)) return '—';
  if (linear <= 1e-6) return '−∞';
  return `${signed(20 * Math.log10(linear), 1, false)} dB`;
}

/**
 * ⛔ **The repeats a pitch delay makes**, from what the engine is doing now: each lands one delay
 * after the last, a feedback quieter, and moved in pitch again (each repeat is the last one moved
 * once more — the device's own rule). Up to `most`, and none quieter than −60 dB.
 */
export function repeatsOf(
  delayMs: number,
  pitchSt: number,
  feedback: number,
  most = 8,
): { readonly ms: number; readonly level: number; readonly st: number }[] {
  const gain = Math.min(Math.max(feedback / 100, 0), 1);
  const out: { ms: number; level: number; st: number }[] = [];
  let level = 1;
  for (let n = 1; n <= most && level >= 0.001; n += 1) {
    out.push({ ms: delayMs * n, level, st: pitchSt * n });
    level *= gain;
  }
  return out;
}

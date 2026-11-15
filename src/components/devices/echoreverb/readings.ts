/**
 * ⛔⛔ **WAVELYNE ECHO REVERB'S OWN READINGS, AND HOW ITS FACE SAYS THEM** — TASK-654.
 *
 * Eight numbers the device hands its face after each block (`StockDevice::readings`), copied by
 * the audio thread while the face is shown (`wavelyne_audio::faces`) and read over the generic
 * `device_readings`: the Delay and the pre-delay as they play (a synced one at the session's
 * tempo), the decay the network is asked for (endless as infinity), how far Freeze has arrived,
 * and how much each four of the sixteen lines holds now. ⛔ Each read from the place the device
 * writes it ([`READINGS`], held against the Rust side's own names by `controls.fixture.json`);
 * `null` until the engine has measured something, and the face then draws nothing from them.
 */

import { useEffect, useState } from 'react';

import { callBackend } from '../../../lib/backend';
import { showFace } from '../../../state/faces';
import { isPanelAwake } from '../../../state/panels';

/** ⛔ How often a shown face reads its device's readings, in milliseconds. */
export const READINGS_POLL_MS = 100;

/**
 * ⛔ **Where each reading sits** — `wavelyne_dsp::devices::echo_reverb_reading`, carried to the
 * page by the face's fixture, which `echoreverb.test.tsx` holds these to.
 */
export const READINGS = {
  delayMs: 0,
  predelayMs: 1,
  decayS: 2,
  freeze: 3,
  energy: 4,
} as const;

/** ⛔ The network's lines, and how many each energy reading covers. */
export const LINES = 16;
export const GROUP = 4;
/** How many energy readings there are: one for each four lines. */
export const GROUPS = LINES / GROUP;

/** ⚠ Two readings the same, so a face that hears nothing new is not drawn again. */
function same(a: readonly number[] | null, b: readonly number[] | null): boolean {
  if (a === null || b === null) return a === b;
  return a.length === b.length && a.every((value, at) => Object.is(value, b[at]));
}

/**
 * ⛔⛔ **THE DEVICE'S OWN READINGS, LIVE** — `device_readings`, every `every` ms while the face is
 * mounted and its window awake; the face held shown for as long (the engine copies a device's
 * readings only then). `null` until the engine answers, with no engine, and for a device that
 * reports none. ⚠ A value the engine could not make a number of arrives as `null`, read here as
 * `NaN`, which the face draws as nothing.
 */
export function useEchoReadings(
  device: string,
  every: number = READINGS_POLL_MS,
): readonly number[] | null {
  const [readings, setReadings] = useState<readonly number[] | null>(null);
  useEffect(() => {
    setReadings(null);
    let current = true;
    let asking = false;
    const release = showFace(device, 0);
    const read = () => {
      if (asking || !isPanelAwake()) return;
      asking = true;
      void callBackend<readonly (number | null)[] | null>('device_readings', { device }).then(
        (next) => {
          asking = false;
          if (!current || next === undefined) return;
          const values =
            next === null
              ? null
              : next.map((value) => (typeof value === 'number' ? value : Number.NaN));
          setReadings((before) => (same(before, values) ? before : values));
        },
      );
    };
    read();
    const timer = setInterval(read, every);
    return () => {
      current = false;
      clearInterval(timer);
      release();
    };
  }, [device, every]);
  return readings;
}

/** One reading by its slot, or `null` for none (no readings yet, or not a number). */
export function readingAt(readings: readonly number[] | null, slot: number): number | null {
  const value = readings?.[slot];
  return value === undefined || Number.isNaN(value) ? null : value;
}

/** ⛔ Each four lines' energy (linear RMS), lines 1–4 first; `null` before any reading. */
export function energies(readings: readonly number[] | null): readonly (number | null)[] | null {
  if (readings === null) return null;
  return Array.from({ length: GROUPS }, (_, group) =>
    readingAt(readings, READINGS.energy + group),
  );
}

/** ⚠ At or under this a level is silence, drawn as `−∞`. */
export const SILENT_DB = -119;
/** ⛔ The energy meters' floor, dB: below it a meter is empty. */
export const METER_FLOOR_DB = -72;
/** The true minus a figure is written with. */
const MINUS = '−';

function signed(value: number, decimals: number): string {
  const rounded = Number(value.toFixed(decimals));
  return `${rounded < 0 ? MINUS : ''}${Math.abs(rounded).toFixed(decimals)}`;
}

/** A level (linear) in decibels, or `−Infinity` for silence. */
export function dbOf(level: number): number {
  return level > 0 ? 20 * Math.log10(level) : -Infinity;
}

/** ⛔ A level (linear) as decibels: `−6.0 dB`, `−∞` for silence; `null` for no reading. */
export function levelText(level: number | null): string | null {
  if (level === null) return null;
  const db = dbOf(level);
  if (!(db > SILENT_DB)) return `${MINUS}∞`;
  return `${signed(db, 1)} dB`;
}

/** ⛔ A meter's fill, `0 ..= 1`, from a level (linear): the floor empty, 0 dBFS full. */
export function meterFill(level: number | null): number {
  if (level === null) return 0;
  const db = dbOf(level);
  if (!(db > METER_FLOOR_DB)) return 0;
  return Math.min(1, (db - METER_FLOOR_DB) / -METER_FLOOR_DB);
}

/** ⛔ A time as a face shows it: `375 ms`, `1.50 s`; `null` for no reading. */
export function timeText(ms: number | null): string | null {
  if (ms === null || !Number.isFinite(ms)) return null;
  if (ms < 1_000) return `${String(Math.round(ms))} ms`;
  return `${(ms / 1_000).toFixed(2)} s`;
}

/** ⛔ A decay: `1.84 s`, `12.3 s`; `∞` for one that never ends; `null` for no reading. */
export function decayText(seconds: number | null): string | null {
  if (seconds === null) return null;
  if (!Number.isFinite(seconds) || seconds > 9_999) return '∞';
  return `${seconds.toFixed(seconds < 10 ? 2 : 1)} s`;
}

/** A share, `0 ..= 1`, as a percentage: `42 %`. */
export function shareText(share: number | null): string | null {
  return share === null ? null : `${String(Math.round(share * 100))} %`;
}

/** ⛔ Frozen — Freeze arrived (the reading at its top), latched or held. */
export function isFrozen(readings: readonly number[] | null): boolean {
  const freeze = readingAt(readings, READINGS.freeze);
  return freeze !== null && freeze >= 0.999;
}

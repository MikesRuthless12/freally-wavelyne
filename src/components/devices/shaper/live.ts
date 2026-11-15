/**
 * ⛔⛔ **WAVELYNE SHAPER'S OWN READINGS, LIVE** — TASK-654.
 *
 * The shaper hands eight numbers after each block (`wavelyne_dsp::devices::shaper::reading`); the
 * audio thread copies them for a device whose face is shown (`wavelyne_audio::faces`), and the
 * generic `device_readings` reads them. This holds the device shown while the face is mounted and
 * reads them at about the screen's pace, keeping a short history for the face's scope.
 *
 * ⚠ `null` until the engine has answered — and always with no engine (a browser, a test without
 * one): the face draws nothing from it then, never a resting value that looks live.
 */

import { useEffect, useState } from 'react';
import { create } from 'zustand';

import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import { callBackend } from '../../../lib/backend';
import { showFace } from '../../../state/faces';

/** ⛔ Where each reading sits — `shaper::reading`. */
export const READING = {
  /** The first shaper on in the chain: where in its cycle it is, 0 → 1. */
  position: 0,
  /** The volume's gain, linear. */
  volume: 1,
  /** The pan's place, −1 → 1. */
  pan: 2,
  /** The filter's cutoff, Hz. */
  cutoff: 3,
  /** The width, 0 → 2. */
  width: 4,
  /** The time shaper's lane A, 0 → 1. */
  time: 5,
  /** 1 when a restart landed in the last block. */
  trigger: 6,
  /** The bank slot last loaded (−1: none). */
  bank: 7,
} as const;

/** How often the readings are read while shown, ms. */
export const READ_EVERY_MS = 50;
/** ⚠ How many readings the scope keeps: about three seconds. */
export const SCOPE_KEPT = 60;

/** ⛔ The live readings and their recent past. */
export interface ShaperLive {
  /** The latest eight, as the device wrote them. */
  readonly now: readonly number[];
  /** The latest few, oldest first. */
  readonly past: readonly (readonly number[])[];
}

export function useShaperReadings(device: string): ShaperLive | null {
  const [live, setLive] = useState<ShaperLive | null>(null);
  useEffect(() => {
    let current = true;
    let asking = false;
    // ⚠ Shown for as long as this face is — the engine copies a device's readings only then.
    const release = showFace(device, 0);
    const read = () => {
      if (asking) return;
      asking = true;
      void callBackend<number[] | null>('device_readings', { device }).then((next) => {
        asking = false;
        if (!current || next === undefined || next === null) return;
        setLive((held) => ({
          now: next,
          past: [...(held?.past ?? []), next].slice(-SCOPE_KEPT),
        }));
      });
    };
    read();
    const timer = setInterval(read, READ_EVERY_MS);
    return () => {
      current = false;
      clearInterval(timer);
      release();
      setLive(null);
    };
  }, [device]);
  return live;
}

/** ⛔ A reading by its place, or `null` when there is none (or it is not a number). */
export function readingAt(values: readonly number[] | null | undefined, at: number): number | null {
  const value = values?.[at];
  return value === undefined || !Number.isFinite(value) ? null : value;
}

/** ⛔ **The curve clipboard** — one curve, copied from any shaper, lane, band or slot. */
export const useCurveClipboard = create<{ readonly points: readonly ShaperPoint[] | null }>(
  () => ({ points: null }),
);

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

import { useEffect } from 'react';
import { create } from 'zustand';

import type { ShaperPoint } from '../../../bindings/ShaperPoint';
import { watchAnswer } from '../../../state/faceAsk';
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

/**
 * ⛔ **Every shown shaper's readings, by device** — a store, so only what draws a reading (the
 * playhead, the live strip, the bank's lit slot) is drawn again twenty times a second, never the
 * whole face with its knobs.
 */
export const useShaperLive = create<{ readonly byDevice: Readonly<Record<string, ShaperLive>> }>(
  () => ({ byDevice: {} }),
);

/** The store with `device`'s readings set, or taken away. */
function hold(device: string, live: ShaperLive | null): void {
  useShaperLive.setState((state) => {
    const byDevice = { ...state.byDevice };
    if (live === null) delete byDevice[device];
    else byDevice[device] = live;
    return { byDevice };
  });
}

/** ⚠ When each device's readings last landed (`performance.now()`), for the scope's gaps. */
const landedAt = new Map<string, number>();

/**
 * ⛔ **The scope's past with one more answer on it.** The scope is a strip of time, one point
 * each [[READ_EVERY_MS]]. ⛔ TASK-679D: a still session is asked once a second, not twenty times,
 * so an answer can land a second after the last; the points between are the last reading again
 * (it was not changing, or the ask would have been back at its rate), and the strip stays a strip
 * of time.
 */
export function scopeAfter(
  held: ShaperLive | undefined,
  next: readonly number[],
  elapsedMs: number,
): readonly (readonly number[])[] {
  if (held === undefined) return [next];
  const missed = Math.min(SCOPE_KEPT, Math.max(0, Math.round(elapsedMs / READ_EVERY_MS) - 1));
  const gap = Array.from({ length: missed }, () => held.now);
  return [...held.past, ...gap, next].slice(-SCOPE_KEPT);
}

/**
 * ⛔ **Reads `device`'s readings while the face is mounted** into [[useShaperLive]]. ⚠ Subscribes
 * to nothing itself, so the face that mounts it is not drawn again by it.
 *
 * ⛔ TASK-679D: asked through `state/faceAsk.ts` (the one ask every face shares), every
 * [[READ_EVERY_MS]] while the readings change and once a second while they do not, never in a
 * hidden window. It hears each answer, the same or not: the scope is a trace of time.
 */
export function useShaperReadings(device: string): void {
  useEffect(() => {
    // ⚠ Shown for as long as this face is — the engine copies a device's readings only then.
    const release = showFace(device, 0);
    const stop = watchAnswer<number[]>(
      'device_readings',
      { device },
      READ_EVERY_MS,
      (next) => {
        if (next === null) return;
        const now = performance.now();
        const held = useShaperLive.getState().byDevice[device];
        const past = scopeAfter(held, next, now - (landedAt.get(device) ?? now));
        landedAt.set(device, now);
        hold(device, { now: next, past });
      },
      { each: true },
    );
    return () => {
      stop();
      release();
      landedAt.delete(device);
      hold(device, null);
    };
  }, [device]);
}

/** ⛔ `device`'s readings and their past, or `null` before the engine has answered. */
export function useShaperLiveOf(device: string): ShaperLive | null {
  return useShaperLive((state) => state.byDevice[device] ?? null);
}

/** ⛔ One of `device`'s readings, or `null` — drawn again only when it changes. */
export function useReading(device: string, at: number): number | null {
  return useShaperLive((state) => readingAt(state.byDevice[device]?.now, at));
}

/** ⛔ A reading by its place, or `null` when there is none (or it is not a number). */
export function readingAt(values: readonly number[] | null | undefined, at: number): number | null {
  const value = values?.[at];
  return value === undefined || !Number.isFinite(value) ? null : value;
}

/** ⛔ **The curve clipboard** — one curve, copied from any shaper, lane, band or slot. */
export const useCurveClipboard = create<{ readonly points: readonly ShaperPoint[] | null }>(() => ({
  points: null,
}));

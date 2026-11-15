/**
 * ⛔ **THE FLAGSHIP FACES' LIVE READS AND THEIR DRAWING ARITHMETIC** — TASK-635.
 *
 * - [[usePolled]]: a face's own view command (`eq_view`, `compressor_view` …) asked every few
 *   frames while the face is mounted — the way Wavelyne Sub's `sub_view` is — and only the
 *   newest answer lands.
 * - The plots' arithmetic: a spectrum or curve of N points across the drawn axis (20 Hz–20 kHz,
 *   log, the panel's own), a level down a box, a path through them. ⚠ No DSP here: every value
 *   drawn arrives from the engine.
 */

import { useEffect, useRef, useState } from 'react';

import { callBackend } from '../../../lib/backend';
import { pitchName } from '../../../lib/notes';
import { AXIS_HIGH_HZ, AXIS_LOW_HZ } from '../liveReadings';

/** How often a face's view is asked while shown, ms. */
export const POLL_MS = 100;

/**
 * ⛔ **A face's view, asked now and every `everyMs` while mounted** — `null` until the first
 * answer, and whenever the backend answers nothing (a face not shown, no engine). `args` `null`
 * asks nothing. ⚠ Re-asked at once when `args` changes (its JSON is the key).
 */
export function usePolled<T>(
  command: string,
  args: Record<string, unknown> | null,
  everyMs: number = POLL_MS,
): T | null {
  const [view, setView] = useState<T | null>(null);
  const ticket = useRef(0);
  const key = args === null ? null : JSON.stringify(args);
  useEffect(() => {
    if (key === null) {
      setView(null);
      return undefined;
    }
    const asked = JSON.parse(key) as Record<string, unknown>;
    let current = true;
    const read = () => {
      ticket.current += 1;
      const mine = ticket.current;
      void callBackend<T | null>(command, asked).then((answer) => {
        if (current && mine === ticket.current) setView(answer ?? null);
      });
    };
    read();
    const timer = setInterval(read, everyMs);
    return () => {
      current = false;
      clearInterval(timer);
    };
  }, [command, key, everyMs]);
  return view;
}

/** ⛔ Where point `at` of `count` sits across a box `width` wide (the drawn axis, log). */
export function xAt(at: number, count: number, width: number): number {
  return count <= 1 ? 0 : (at / (count - 1)) * width;
}

/** ⛔ The inverse of `xOfHz` — a position across a box back to a frequency on the drawn axis. */
export function hzAt(x: number, width: number): number {
  const travel = Math.min(1, Math.max(0, width <= 0 ? 0 : x / width));
  return AXIS_LOW_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ) ** travel;
}

/**
 * ⛔ Where `db` sits down a box `height` tall reaching from `top` dB at its top to `bottom` at its
 * foot. ⚠ A value that is not a number sits on the foot — never `NaN` in a path, which a webview
 * refuses whole.
 */
export function yAt(db: number, top: number, bottom: number, height: number): number {
  const travel = (top - db) / (top - bottom);
  if (!Number.isFinite(travel)) return height;
  return Math.min(1, Math.max(0, travel)) * height;
}

/** The inverse of [[yAt]]. */
export function dbAt(y: number, top: number, bottom: number, height: number): number {
  const travel = Math.min(1, Math.max(0, height <= 0 ? 0 : y / height));
  return top - travel * (top - bottom);
}

/** ⛔ A line through `values`, one per point across `width`, each placed down by `y`. */
export function linePath(
  values: readonly number[],
  width: number,
  y: (value: number) => number,
): string {
  return values
    .map(
      (value, at) =>
        `${at === 0 ? 'M' : 'L'}${xAt(at, values.length, width).toFixed(1)} ${y(value).toFixed(1)}`,
    )
    .join(' ');
}

/** ⛔ The same line closed down to `base` (a y), for a filled area. */
export function areaPath(
  values: readonly number[],
  width: number,
  y: (value: number) => number,
  base: number,
): string {
  if (values.length === 0) return '';
  return `M0 ${base.toFixed(1)} ${linePath(values, width, y).replace(/^M/, 'L')} L${width.toFixed(1)} ${base.toFixed(1)} Z`;
}

/** A level as a display strip shows it: `−∞` for silence and the meters' floor. */
export function dbText(db: number | null | undefined, unit = 'dB', digits = 1): string {
  if (db === null || db === undefined || !Number.isFinite(db) || db <= -119) return '−∞';
  return `${db.toFixed(digits)} ${unit}`;
}

/** The reduction now as a strip writes it — an amount taken off, shown below zero. */
export function reductionText(db: number | null): string {
  return db === null ? '—' : dbText(-Math.abs(db));
}

/** Hertz as a producer writes it: `63 Hz`, `1.25 kHz`. */
export function hzText(hz: number): string {
  if (!Number.isFinite(hz) || hz <= 0) return '—';
  if (hz >= 1_000) return `${(hz / 1_000).toFixed(hz >= 10_000 ? 1 : 2)} kHz`;
  return `${hz.toFixed(hz < 100 ? 1 : 0)} Hz`;
}

/**
 * ⛔ **The note nearest a frequency**, and how far off it is in cents — on twelve equal steps
 * from A4 = 440 Hz, the EQ's own piano (`wavelyne_dsp::eqfit::note_of`), middle C as C4.
 */
export function noteOf(hz: number): { readonly midi: number; readonly cents: number } | null {
  if (!Number.isFinite(hz) || hz <= 0) return null;
  const exact = 69 + 12 * Math.log2(hz / 440);
  const midi = Math.round(exact);
  return { midi, cents: Math.round((exact - midi) * 100) };
}

/** The frequency of MIDI note `midi`, A4 = 440 Hz. */
export function noteHz(midi: number): number {
  return 440 * 2 ** ((midi - 69) / 12);
}

/** A frequency with its note: `3.15 kHz · G7 −28 ct`. */
export function hzNoteText(hz: number): string {
  const note = noteOf(hz);
  if (note === null) return '—';
  const cents =
    note.cents === 0 ? '' : ` ${note.cents > 0 ? '+' : '−'}${String(Math.abs(note.cents))} ct`;
  return `${hzText(hz)} · ${pitchName(note.midi)}${cents}`;
}

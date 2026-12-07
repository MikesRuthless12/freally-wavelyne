/**
 * ⛔ **The performance meter's compact line, as figures** — TASK-638: what each
 * figure reads from a reading, and how the line shortens. ⚠ Apart from
 * `PerfMeter.tsx` so that file exports only its component (fast refresh), and
 * so `Titlebar.test.tsx` can name the levels it steps through.
 */

import type { PerfReading } from '../../bindings/PerfReading';
import type { PerfRead } from '../../state/preferences';
import { audioShares, kilohertz } from '../../state/perf';

/**
 * ⛔ **How the line shortens**, longest first:
 *
 * - `full` — the drawing, as approved;
 * - `short` — RAM's *of 16 GB* goes (the bar still says how full the machine is);
 * - `compact` — the buffer, and the machine's CPU and RAM go (the bars keep them);
 * - `tight` — and the rate.
 */
export const LEVELS = ['full', 'short', 'compact', 'tight'] as const;
export type Level = (typeof LEVELS)[number];

/** ⛔ How much room the bar must keep spare beside the meter, in px. */
export const SPARE_PX = 24;

/** The level after `level`, or `tight` — the shortest — itself. */
export function shorter(level: Level): Level {
  return LEVELS[LEVELS.indexOf(level) + 1] ?? 'tight';
}

/** ⛔ The compact line's figures, from a reading. */
export interface LineFigures {
  /** The rate, in kHz, written for the page's language. */
  readonly rate: string | null;
  /** The buffer as it arrives, in frames. */
  readonly buffer: number | null;
  /** The audio thread: the share the figure shows, the peak's, and the late blocks. */
  readonly audio: { share: number; peak: number; late: number } | null;
  /** Wavelyne's CPU, 0 to 1 of the machine. */
  readonly cpuApp: number | null;
  /** The machine's CPU, 0 to 1. */
  readonly cpuMachine: number | null;
  /** Wavelyne's memory, in bytes. */
  readonly ramApp: number | null;
  /** The machine's memory in use, in bytes. */
  readonly ramUsed: number | null;
  /** The machine's installed memory, in bytes. */
  readonly ramTotal: number | null;
  /** The machine's in use against its installed, 0 to 1 — the RAM bar. */
  readonly ramShare: number | null;
}

/**
 * ⛔ **What the line shows, the mean or the peak** — the detail's first row.
 * The audio thread's peak is the longest block of the second; ⛔ the peak of
 * CPU and RAM is the highest second of the last minute, the graphs' window.
 */
export function figuresOf(
  reading: PerfReading | null,
  reads: PerfRead,
  locale: string,
): LineFigures {
  const shares = audioShares(reading);
  const history = reading?.history;
  const highest = (series: readonly number[] | undefined, now: number | undefined) =>
    reads === 'peak' && series !== undefined && series.length > 0
      ? Math.max(...series, now ?? 0)
      : now;
  const memory = reading?.memory;
  const total = memory?.total ?? 0;
  const appBytes =
    reads === 'peak' && history !== undefined && history.ramApp.length > 0 && total > 0
      ? Math.max(...history.ramApp) * total
      : memory?.app;
  const usedBytes =
    reads === 'peak' && history !== undefined && history.ramUsed.length > 0 && total > 0
      ? Math.max(...history.ramUsed) * total
      : memory?.used;
  return {
    rate:
      reading?.audio !== null && reading?.audio !== undefined
        ? kilohertz(locale, reading.audio.sampleRate)
        : null,
    buffer: reading?.audio?.load?.frames ?? null,
    audio:
      shares === null
        ? null
        : {
            share: reads === 'peak' ? shares.peak : shares.mean,
            peak: shares.peak,
            late: shares.late,
          },
    cpuApp: highest(history?.cpuApp, reading?.cpu.app) ?? null,
    cpuMachine: highest(history?.cpuMachine, reading?.cpu.machine) ?? null,
    ramApp: appBytes ?? null,
    ramUsed: usedBytes ?? null,
    ramTotal: total > 0 ? total : null,
    ramShare: usedBytes === undefined || total <= 0 ? null : usedBytes / total,
  };
}

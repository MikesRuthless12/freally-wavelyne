/**
 * ⛔⛔ **THE PERFORMANCE METER'S READING** — TASK-638, the titlebar's meter.
 *
 * ⚠ **Once a second, like the engine's own status** (`state/audio.ts`): the
 * backend's worker reads the machine and the engine once a second
 * (`src-tauri/src/perf.rs`) and this asks for its last reading. ⛔ The asking is
 * what keeps that worker reading — a meter Settings hid asks for nothing, and
 * costs nothing.
 *
 * ⛔ **The ▾ detail arms the engine's per-track timing while it is open, and
 * only then** (the owner's answer to TASK-620) — `setDetail`.
 *
 * ⚠ Everything here is figures and words; the drawing is
 * `components/titlebar/PerfMeter.tsx`.
 */

import { create } from 'zustand';

import type { PerfReading } from '../bindings/PerfReading';
import { callBackend } from '../lib/backend';
import { isPanelAwake } from './panels';

interface Store {
  /** `null` until the first reading answers, and outside Tauri for ever. */
  readonly reading: PerfReading | null;
  /** ⛔ Whether the ▾ detail is open — the timing armed. */
  readonly detail: boolean;
}

export const usePerf = create<Store>(() => ({ reading: null, detail: false }));

/** How often the meter asks. */
const POLL_MS = 1_000;

let timer: ReturnType<typeof setInterval> | undefined;
let watchers = 0;

async function read(): Promise<void> {
  const reading = await callBackend<PerfReading | null>('perf_reading');
  if (reading !== undefined && reading !== null) usePerf.setState({ reading });
}

/**
 * Starts asking once a second until the returned function is called.
 *
 * ⚠ Reference-counted, as `watchAudio` is, so the compact readout and the
 * detail share one poll.
 */
export function watchPerf(): () => void {
  watchers += 1;
  if (timer === undefined) {
    void read();
    // ⛔ TASK-679D (L6): nothing asked while this window is out of sight.
    timer = setInterval(() => {
      if (isPanelAwake()) void read();
    }, POLL_MS);
  }
  return () => {
    watchers -= 1;
    if (watchers <= 0 && timer !== undefined) {
      clearInterval(timer);
      timer = undefined;
      watchers = 0;
    }
  };
}

/**
 * ⛔⛔ **THE ▾ DETAIL OPENED OR CLOSED** — arms or disarms the engine's
 * per-track timing. ⚠ A detail closed by its window going away is disarmed by
 * the backend once the asking stops.
 */
export async function setDetail(open: boolean): Promise<void> {
  usePerf.setState({ detail: open });
  await callBackend('perf_detail', { open });
  if (open) await read();
}

// ── The figures, worked out once for the readout, the hints and the detail ──

/** A share from 0 to 1, as the page's language writes a percentage. */
export function percent(locale: string, share: number): string {
  return new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 }).format(
    Number.isFinite(share) ? Math.max(0, share) : 0,
  );
}

/** Milliseconds, from microseconds, in the page's language. */
export function millis(locale: string, us: number): string {
  return new Intl.NumberFormat(locale, {
    style: 'unit',
    unit: 'millisecond',
    unitDisplay: 'short',
    maximumFractionDigits: us < 10_000 ? 2 : 1,
  }).format(us / 1_000);
}

/** ⛔ A rate in kilohertz, its trailing zero dropped: *48*, *44.1*, *96*. */
export function kilohertz(locale: string, rate: number): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(rate / 1_000);
}

/**
 * ⛔ Bytes as gigabytes, to a tenth at most — a bare number (`1.4`) or with its unit (`16 GB`),
 * as the approved drawing writes them: *RAM 1.4 / 9.8 of 16 GB*.
 */
export function gigabytes(locale: string, bytes: number, unit = false): string {
  const gb = bytes / 1024 ** 3;
  return new Intl.NumberFormat(locale, {
    ...(unit ? { style: 'unit' as const, unit: 'gigabyte', unitDisplay: 'short' as const } : {}),
    maximumFractionDigits: gb >= 100 ? 0 : 1,
  }).format(gb);
}

/** ⛔ Bytes as the page's own unit, megabytes under a gigabyte — the detail's processes. */
export function memory(locale: string, bytes: number): string {
  if (bytes >= 1024 ** 3) return gigabytes(locale, bytes, true);
  return new Intl.NumberFormat(locale, {
    style: 'unit',
    unit: 'megabyte',
    unitDisplay: 'short',
    maximumFractionDigits: 0,
  }).format(bytes / 1024 ** 2);
}

/**
 * ⛔ **How many of a bar's four segments a share lights** — the approved drawing's
 * *▮▯▯▯* after *3 %*: any load lights one, and each quarter begun lights the next.
 */
export function segments(share: number): number {
  if (!Number.isFinite(share) || share <= 0) return 0;
  return Math.min(4, Math.ceil(share * 4));
}

/** ⛔ **The audio figure's tone**: red once a block was late, amber near the line. */
export type Tone = 'calm' | 'near' | 'late';

/** ⚠ Where *near the line* begins: three quarters of the block. */
export const NEAR_THE_LINE = 0.75;

export function audioTone(share: number, late: number): Tone {
  if (late > 0) return 'late';
  return share >= NEAR_THE_LINE ? 'near' : 'calm';
}

/** ⛔ The audio thread's figures from a reading — the mean's or the peak's share. */
export function audioShares(reading: PerfReading | null): {
  readonly mean: number;
  readonly peak: number;
  readonly late: number;
} | null {
  const load = reading?.audio?.load;
  if (load === undefined || load === null || load.budgetUs <= 0) return null;
  return {
    mean: load.meanUs / load.budgetUs,
    peak: load.peakUs / load.budgetUs,
    late: load.late,
  };
}

/** ⚠ Tests only. */
export function resetPerfForTest(): void {
  usePerf.setState({ reading: null, detail: false });
  if (timer !== undefined) clearInterval(timer);
  timer = undefined;
  watchers = 0;
}

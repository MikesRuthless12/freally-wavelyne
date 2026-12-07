/**
 * ⛔ **The readings behind the live faces** — TASK-414 (FR-122): what each
 * face asks the engine for, and the arithmetic that turns a poll into marks —
 * a spectrum on the curve's axis, a trace's columns, a tail's fitted fall.
 * ⚠ Apart from the components in `LiveFace.tsx`, so each is tested alone.
 */

import type { Visual } from '../../bindings/Visual';
import { NEED_SPECTRUM, NEED_STEREO, bandCentreHz, type FaceEntry } from '../../lib/faceBridge';
import { areaTo, lineThrough } from '../../plot-kit/core/plot';

/** ⛔ What each kind of face asks the engine for, or `null` for one never live. */
export function needsOf(visual: Visual): number | null {
  switch (visual) {
    case 'eqCurve':
    case 'spectrum':
      return NEED_SPECTRUM;
    case 'stereoField':
      return NEED_STEREO;
    case 'gainReduction':
    case 'transferCurve':
    case 'scope':
      return 0;
    case 'envelope':
    case 'none':
    default:
      return null;
  }
}

/**
 * ⛔ **The band a dynamics device works on**, from its own controls — a
 * `frequency` and a `width` in octaves (the de-esser's), or `null` for a device
 * with no frequency control. ⚠ From the parameter ids, as `bandsOf` reads an
 * EQ's: a table of which device has a band would be wrong the day one gained
 * one. A missing width is an octave.
 */
export function bandOf(
  params: readonly { readonly id: string; readonly value: number }[] | undefined,
): { low: number; high: number } | null {
  const centre = params?.find((param) => param.id === 'frequency')?.value;
  if (centre === undefined || !(centre > 0)) return null;
  const width = params?.find((param) => param.id === 'width')?.value ?? 1;
  const half = 2 ** (Math.max(0, width) / 2);
  return { low: centre / half, high: centre * half };
}

/** A linear level in dBFS. */
export function dbfs(level: number): number {
  return 20 * Math.log10(Math.max(level, 1e-6));
}

/** ⚠ Below this (−60 dBFS) a level is silence to every face here. */
export const QUIET = 0.001;

/** The bottom of a spectrum's box, in dBFS. */
export const SPECTRUM_FLOOR_DB = -96;
/** The bottom of a level box, in dBFS. */
export const LEVEL_FLOOR_DB = -60;
/**
 * ⛔ How far a gain reduction reads, in dB — the needle's reach and its trace's
 * (`DeviceFace`'s bar, `LiveFace`'s `GainTrace`). ⚠ Fixed, so two look alike.
 */
export const REDUCTION_REACH_DB = 24;
/** How much a trace shows, in seconds. */
export const TRACE_SECONDS = 3;
/** How many columns a trace is drawn in, whatever its blocks. */
export const COLUMNS = 240;

/**
 * ⛔ **The frequency axis, one for every box that draws one** — the bottom.
 * ⚠ `wavelyne_dsp::fft::AXIS_LOW_HZ`: `DeviceCurve`'s curve and the live
 * spectrum under it are drawn on it, so the two are one picture.
 */
export const AXIS_LOW_HZ = 20;
/** And the top. ⚠ `wavelyne_dsp::fft::AXIS_HIGH_HZ`. */
export const AXIS_HIGH_HZ = 20_000;

/** ⛔ Where a frequency sits across a box `width` wide, on [[AXIS_LOW_HZ]] … [[AXIS_HIGH_HZ]]. */
export function xOfHz(hz: number, width: number): number {
  const travel = Math.log(hz / AXIS_LOW_HZ) / Math.log(AXIS_HIGH_HZ / AXIS_LOW_HZ);
  return Math.min(1, Math.max(0, travel)) * width;
}

/** ⛔ A live spectrum: dBFS by 1/6-octave band, what went in and what came out. */
export interface Spectrum {
  readonly in: readonly number[];
  readonly out: readonly number[];
}

/**
 * Where a level in dBFS sits down a box `height` tall reaching `floor`.
 * ⛔ 425.2: **a level that is not a number sits on the floor** — nothing
 * measured there — never `NaN` in a path, which the webview refuses whole (the
 * picture vanishes and the console logs an error).
 */
export function yOfDb(db: number, floor: number, height: number): number {
  const travel = db / floor;
  if (Number.isNaN(travel)) return height;
  return Math.min(1, Math.max(0, travel)) * height;
}

/**
 * ⛔ **A spectrum as a line and the area under it**, on `DeviceCurve`'s
 * frequency axis and a dBFS axis from 0 at the top to [[SPECTRUM_FLOOR_DB]].
 */
export function spectrumPaths(
  bands: readonly number[],
  width: number,
  height: number,
): { line: string; area: string } {
  // ⛔ TASK-679I: the display's pen, a monotone curve through every band (the fleet kit's), which
  // passes through each measured band and never overshoots between two: smoothed, never invented.
  const placed = bands.map((db, band) => ({
    x: xOfHz(bandCentreHz(band), width),
    y: yOfDb(db, SPECTRUM_FLOOR_DB, height),
  }));
  const only = placed[0];
  if (only === undefined) return { line: '', area: '' };
  if (placed.length === 1) {
    const at = `${only.x.toFixed(1)} ${only.y.toFixed(1)}`;
    return { line: `M${at}`, area: `M${only.x.toFixed(1)} ${String(height)} L${at} Z` };
  }
  return { line: lineThrough(placed), area: areaTo(placed, height) };
}

/**
 * The loudest band of a spectrum, as `{ hz, db }`. ⚠ A band that is not a
 * number is not a candidate (425.2): first, it beat every band after it.
 */
export function loudestBand(bands: readonly number[]): { hz: number; db: number } | null {
  let at = -1;
  for (let band = 0; band < bands.length; band += 1) {
    const db = bands[band] ?? Number.NaN;
    if (Number.isNaN(db)) continue;
    if (at < 0 || db > (bands[at] ?? -Infinity)) at = band;
  }
  return at < 0 ? null : { hz: bandCentreHz(at), db: bands[at] ?? SPECTRUM_FLOOR_DB };
}

/**
 * ⛔ **The newest `seconds` of a face's history, in `columns` columns** — each
 * the loudest of its blocks, so a transient between two columns is never lost.
 * Oldest column first; a column no block reached is `null`.
 */
export function columnsOf(
  history: readonly FaceEntry[],
  sampleRate: number,
  seconds: number,
  columns: number,
): ({ levelIn: number; levelOut: number; reductionDb: number } | null)[] {
  const out: ({ levelIn: number; levelOut: number; reductionDb: number } | null)[] = Array.from(
    { length: columns },
    () => null,
  );
  if (sampleRate <= 0 || seconds <= 0) return out;
  let age = 0;
  for (let index = history.length - 1; index >= 0; index -= 1) {
    const entry = history[index];
    if (entry === undefined) break;
    const column = columns - 1 - Math.floor((age / seconds) * columns);
    if (column < 0) break;
    const held = out[column] ?? null;
    out[column] =
      held === null
        ? { levelIn: entry.levelIn, levelOut: entry.levelOut, reductionDb: entry.reductionDb }
        : {
            levelIn: Math.max(held.levelIn, entry.levelIn),
            levelOut: Math.max(held.levelOut, entry.levelOut),
            reductionDb: Math.max(held.reductionDb, entry.reductionDb),
          };
    age += entry.frames / sampleRate;
  }
  return out;
}

/** A polyline through the columns that hold a value. */
export function pathThrough(values: readonly (number | null)[], width: number): string {
  const step = width / Math.max(1, values.length - 1);
  let path = '';
  values.forEach((value, at) => {
    if (value === null) return;
    path += `${path === '' ? 'M' : 'L'}${(at * step).toFixed(1)} ${value.toFixed(1)} `;
  });
  return path.trim();
}

/**
 * ⛔⛔ **A tail's fall, fitted to the blocks that fell** — or `null`.
 *
 * The newest run of blocks with nothing going in (under −60 dBFS) and the
 * output still sounding: a least-squares line through the output's level
 * against time. ⚠ Only a run of at least 100 ms that falls at least 10 dB is
 * read — anything less is a guess, and a guess is not drawn.
 */
export function tailOf(
  history: readonly FaceEntry[],
  sampleRate: number,
): { rate: number; seconds: number } | null {
  if (sampleRate <= 0) return null;
  const run: { t: number; db: number }[] = [];
  let t = 0;
  // ⚠ The sums and the extremes are taken as the run is gathered: one pass.
  let sumT = 0;
  let sumDb = 0;
  let loudest = -Infinity;
  let quietest = Infinity;
  for (let index = history.length - 1; index >= 0; index -= 1) {
    const entry = history[index];
    if (entry === undefined || entry.levelIn > QUIET) break;
    if (entry.levelOut > QUIET) {
      const db = dbfs(entry.levelOut);
      run.push({ t: -t, db });
      sumT += -t;
      sumDb += db;
      loudest = Math.max(loudest, db);
      quietest = Math.min(quietest, db);
    }
    t += entry.frames / sampleRate;
  }
  if (run.length < 8 || t < 0.1) return null;
  const meanT = sumT / run.length;
  const meanDb = sumDb / run.length;
  let over = 0;
  let under = 0;
  for (const point of run) {
    over += (point.t - meanT) * (point.db - meanDb);
    under += (point.t - meanT) ** 2;
  }
  if (under === 0) return null;
  const slope = over / under;
  if (slope > -1 || loudest - quietest < 10) return null;
  return { rate: -slope, seconds: 60 / -slope };
}

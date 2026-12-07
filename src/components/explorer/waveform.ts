/**
 * Turning the peaks `preview_shape` returns into something drawable.
 *
 * ⚠ **Ported from Freally MIDI Master's `Explorer/waveform.ts`**, deliberately
 * unchanged in its arithmetic: the owner asked for Wavelyne's browser to be like
 * FMM's, and two implementations of one drawing is how two products that are
 * supposed to look alike stop looking alike.
 *
 * ⚠ A leaf module rather than a function beside the component, for the reason
 * FMM's records: it is pure arithmetic with no React in it, so it can be tested
 * directly — and a component file that also exports helpers costs Fast Refresh.
 */

import { waveLayers, type WaveLayers } from '../../plot-kit/core/plot';

/** The drawing box the peaks are mapped into. Unitless — the SVG scales. */
export const VIEW_W = 800;
export const VIEW_H = 100;
/** Leaves a hairline of margin so a full-scale sample is not clipped flat. */
const AMPLITUDE = 48;

/**
 * The peaks as one filled outline: the maxima left-to-right, then the minima
 * back again.
 *
 * ⚠ **Both bounds, which is why the backend returns a pair.** A single
 * amplitude per column draws a half-waveform that reads as a DC-offset
 * recording rather than as audio — `PreviewShape`'s own test asserts both
 * halves survive, and drawing only one of them here is what would have made
 * that test prove nothing.
 *
 * ⚠ **Clamped to −1…1.** The peaks come out of a decoder, and a clipped or
 * float-format file really can exceed full scale; unclamped it draws outside
 * the box and the SVG crops the loudest part of the sample flat.
 */
export function outlineOf(low: readonly number[], high: readonly number[]): string {
  const columns = Math.min(low.length, high.length);
  if (columns === 0) return '';
  const x = (index: number) => (index * VIEW_W) / Math.max(1, columns - 1);
  const y = (amplitude: number) => VIEW_H / 2 - Math.max(-1, Math.min(1, amplitude)) * AMPLITUDE;

  const tops: string[] = [];
  const bottoms: string[] = [];
  for (let index = 0; index < columns; index += 1) {
    tops.push(`${x(index).toFixed(2)},${y(high[index] ?? 0).toFixed(2)}`);
  }
  for (let index = columns - 1; index >= 0; index -= 1) {
    bottoms.push(`${x(index).toFixed(2)},${y(low[index] ?? 0).toFixed(2)}`);
  }
  return `M${tops.join('L')}L${bottoms.join('L')}Z`;
}

/**
 * ⛔ **The peaks in depth** (TASK-679I; the owner, 2026-11-16: *"the waveforms need to look
 * ultra-realistic too though not just filled in lines"*): the fleet's pen, `waveLayers`, in the
 * same box `outlineOf` draws in. The band between each column's extremes, the loudness inside
 * it (`rms`, where the engine measured it), and the band's two edges as lines.
 *
 * ⚠ No layers for fewer than two columns, which the pen cannot draw a band through: the strip
 * then draws the outline, as it did.
 */
export function waveOf(
  low: readonly number[],
  high: readonly number[],
  rms?: readonly number[],
): WaveLayers {
  const columns = Math.min(low.length, high.length);
  return waveLayers(
    high.slice(0, columns),
    low.slice(0, columns),
    0,
    VIEW_W,
    VIEW_H / 2,
    AMPLITUDE,
    {
      body: rms !== undefined && rms.length === columns ? rms : null,
    },
  );
}

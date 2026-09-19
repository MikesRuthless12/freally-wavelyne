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
 * ⛔⛔ **RE-EXPORTED, NOT RE-IMPLEMENTED.**
 *
 * ▶ There were two `formatSeconds` in this tree, under the same name and the
 * same `m:ss.t` contract, and they disagreed. This one did `rest.toFixed(1)`,
 * which ROUNDS the seconds field: at 59.96s the preview player's clock read
 * **`0:60.0`**, and at 119.96s it read `1:60.0`. `lib/bars.ts` floors the tenth
 * and gives `0:59.9`.
 *
 * ⚠ Two test files asserted the same contract against the two different
 * implementations, so neither suite could see the divergence — which is exactly
 * why the duplicate survived. Found by `/simplify`, 2026-09-16.
 *
 * ⚠ Kept as a re-export rather than changing every import: the explorer's
 * modules are what they are, and moving the name would be a wider edit than the
 * defect warrants.
 */
export { formatSeconds } from '../../lib/bars';

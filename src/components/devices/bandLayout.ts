/**
 * ⛔ **Where a band-split device's bands lie, from its own controls** — TASK-635: Wavelyne
 * Multiband's split and floating bands, Wavelyne Transient Shaper's split ones. The band's
 * edges are CONTROLS and are drawn as controls (`BandMap`); the gain each one takes is the
 * device's own reading. ⚠ Apart from the faces, so each rule is tested alone.
 */

import { AXIS_HIGH_HZ, AXIS_LOW_HZ } from './liveReadings';
import type { MapBand } from './faceParts';

/** ⛔ `Wavelyne Multiband`'s Up and Down mode: three bands at fixed corners (`UP_AND_DOWN_CORNERS`). */
export const UP_AND_DOWN_CORNERS = [88, 2_500] as const;

/** The most bands Wavelyne Multiband holds (`MAX_BANDS`). */
export const MULTIBAND_MAX = 6;

/** A band's state, by its selector's index (`MULTIBAND_STATES`). */
const STATES = ['normal', 'mute', 'solo', 'bypass'] as const;

/**
 * ⛔ **How wide a bell of quality `q` is**, in octaves — the usual relation, so a floating band
 * is drawn over the width it works on.
 */
export function octavesOf(q: number): number {
  const quality = Math.max(0.05, q);
  return (2 / Math.LN2) * Math.asinh(1 / (2 * quality));
}

/**
 * ⛔⛔ **Wavelyne Multiband's bands as its controls lay them** — the engine's rule
 * (`Engine::plan_for`): the bands in use run low to high; a floating band is a bell at its own
 * frequency and leaves its corner to the split bands around it, the corner between two split
 * bands being the one just under the higher of them (`crossover_<n>`, under band `n + 1`). In
 * the Up and Down mode, three split bands at [[UP_AND_DOWN_CORNERS]] and nothing floats.
 * `gains` is each band's reading, or `null` before the engine has measured one.
 */
export function multibandBands(
  value: (id: string, fallback: number) => number,
  gains: readonly (number | null)[] | null,
  name: (band: number) => string,
): MapBand[] {
  const upAndDown = Math.round(value('mode', 0)) === 1;
  const count = upAndDown ? 3 : Math.min(MULTIBAND_MAX, Math.max(1, Math.round(value('bands', 4))));
  const corner = (slot: number) =>
    upAndDown
      ? (UP_AND_DOWN_CORNERS[slot - 1] ?? AXIS_HIGH_HZ)
      : value(`crossover_${String(slot)}`, AXIS_HIGH_HZ);
  const floating = (slot: number) =>
    !upAndDown && value(`band${String(slot + 1)}_floating`, 0) >= 1;
  const splits = Array.from({ length: count }, (_, slot) => slot).filter((slot) => !floating(slot));
  return Array.from({ length: count }, (_, slot) => {
    const state = STATES[Math.round(value(`band${String(slot + 1)}_state`, 0))] ?? 'normal';
    const gainDb = gains?.[slot] ?? null;
    const label = name(slot);
    if (floating(slot)) {
      const centre = value(`band${String(slot + 1)}_frequency`, 1_000);
      const half = 2 ** (octavesOf(value(`band${String(slot + 1)}_q`, 1)) / 2);
      return { label, low: centre / half, high: centre * half, floating: true, gainDb, state };
    }
    const place = splits.indexOf(slot);
    const next = splits[place + 1];
    return {
      label,
      low: place === 0 ? AXIS_LOW_HZ : corner(slot),
      high: next === undefined ? AXIS_HIGH_HZ : corner(next),
      gainDb,
      state,
    };
  });
}

/**
 * ⛔ **Wavelyne Transient Shaper's bands** — `bands` split bands at `crossover_1` … `crossover_3`,
 * each on or off by its own switch. ⚠ It reports one gain (the wideband one, or band 1's), so no
 * band carries a reading here.
 */
export function shaperBands(
  value: (id: string, fallback: number) => number,
  name: (band: number) => string,
): MapBand[] {
  const count = Math.min(4, Math.max(1, Math.round(value('bands', 1))));
  return Array.from({ length: count }, (_, slot) => ({
    label: name(slot),
    low: slot === 0 ? AXIS_LOW_HZ : value(`crossover_${String(slot)}`, AXIS_LOW_HZ),
    high: slot === count - 1 ? AXIS_HIGH_HZ : value(`crossover_${String(slot + 1)}`, AXIS_HIGH_HZ),
    gainDb: null,
    state: value(`band${String(slot + 1)}_active`, 1) >= 1 ? 'normal' : 'off',
  }));
}

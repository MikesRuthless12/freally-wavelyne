/**
 * ⛔⛔ **The strip's seven effects, defined once** — drawn by the mixer strip's
 * knob grid and, for Room, Echo, Heat and Pitch Mod, by the sound rack above the
 * piano roll's keyboard (owner, 2026-10-10: one control, two views). One table,
 * so the two can never disagree about a range, a step or a reading.
 */

import type { StripFxField } from '../../bindings/StripFxField';

const decibels = (value: number, fine: boolean): string =>
  `${value > 0 ? '+' : ''}${value.toFixed(fine ? 2 : 1)} dB`;
const percent = (value: number): string => `${Math.round(value * 100)}%`;

export interface StripFxKnob {
  readonly field: StripFxField;
  readonly label: 'low' | 'mid' | 'high' | 'room' | 'echo' | 'heat' | 'pitchMod';
  readonly min: number;
  readonly max: number;
  readonly step: number;
  readonly format: (value: number, fine: boolean) => string;
}

/**
 * ⛔⛔ **Freally Flipcopy's knob grid, in its order** (owner, 2026-10-06): Low,
 * Mid and High (±18 dB, centred), then Room, Echo, Heat and Pitch Mod (0 to
 * 100%). The ranges are the engine's (`StripFxField::range`), which refuses
 * anything past them; every default is zero, and zero is that stage switched
 * out.
 */
export const STRIP_FX: readonly StripFxKnob[] = [
  { field: 'eqLowDb', label: 'low', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'eqMidDb', label: 'mid', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'eqHighDb', label: 'high', min: -18, max: 18, step: 0.1, format: decibels },
  { field: 'room', label: 'room', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'echo', label: 'echo', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'heat', label: 'heat', min: 0, max: 1, step: 0.01, format: percent },
  { field: 'pitchMod', label: 'pitchMod', min: 0, max: 1, step: 0.01, format: percent },
];

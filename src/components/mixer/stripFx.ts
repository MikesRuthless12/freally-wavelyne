/**
 * ⛔⛔ **The strip's knobs, defined once** — drawn by the mixer strip's knob
 * grid and, for Room, Echo, Heat and Pitch Mod, by the sound rack above the
 * piano roll's keyboard (owner, 2026-10-10: one control, two views). One table,
 * so the two can never disagree about a range, a step or a reading.
 *
 * ⛔⛔ **And Freally Handscore's two since TASK-423** (FR-130, the owner's
 * answer of 2026-11-04: *"all of them"*): **Granular** joins the grid, and the
 * **strip compressor** has its own row under it — its switch, its
 * gain-reduction light, then threshold, ratio, attack, release and makeup.
 */

import type { StripFxField } from '../../bindings/StripFxField';

const decibels = (value: number, fine: boolean): string =>
  `${value > 0 ? '+' : ''}${value.toFixed(fine ? 2 : 1)} dB`;
const percent = (value: number): string => `${Math.round(value * 100)}%`;
const milliseconds = (value: number, fine: boolean): string =>
  value < 10 || fine ? `${value.toFixed(value < 1 ? 2 : 1)} ms` : `${Math.round(value)} ms`;
const ratio = (value: number): string => `${value.toFixed(1)}:1`;

export interface StripFxKnob {
  readonly field: StripFxField;
  readonly label:
    | 'low'
    | 'mid'
    | 'high'
    | 'room'
    | 'echo'
    | 'heat'
    | 'pitchMod'
    | 'granular'
    | 'threshold'
    | 'ratio'
    | 'attack'
    | 'release'
    | 'makeup'
    | 'tame';
  readonly min: number;
  readonly max: number;
  readonly step: number;
  /** Where a double-click puts it — the engine's default. */
  readonly rest: number;
  readonly format: (value: number, fine: boolean) => string;
}

/**
 * ⛔⛔ **Freally Flipcopy's knob grid, in its order** (owner, 2026-10-06): Low,
 * Mid and High (±18 dB, centred), then Room, Echo, Heat and Pitch Mod (0 to
 * 100%) — and Handscore's Granular (0 to 100%, TASK-423), after them as it runs
 * after them. The ranges are the engine's (`StripFxField::range`), which
 * refuses anything past them; every default is zero, and zero is that stage
 * switched out.
 */
export const STRIP_FX: readonly StripFxKnob[] = [
  { field: 'eqLowDb', label: 'low', min: -18, max: 18, step: 0.1, rest: 0, format: decibels },
  { field: 'eqMidDb', label: 'mid', min: -18, max: 18, step: 0.1, rest: 0, format: decibels },
  { field: 'eqHighDb', label: 'high', min: -18, max: 18, step: 0.1, rest: 0, format: decibels },
  { field: 'room', label: 'room', min: 0, max: 1, step: 0.01, rest: 0, format: percent },
  { field: 'echo', label: 'echo', min: 0, max: 1, step: 0.01, rest: 0, format: percent },
  { field: 'heat', label: 'heat', min: 0, max: 1, step: 0.01, rest: 0, format: percent },
  { field: 'pitchMod', label: 'pitchMod', min: 0, max: 1, step: 0.01, rest: 0, format: percent },
  { field: 'granular', label: 'granular', min: 0, max: 1, step: 0.01, rest: 0, format: percent },
];

/** ⛔ The master's one knob: Granular, as Handscore's master had it (TASK-423). */
export const MASTER_FX: readonly StripFxKnob[] = STRIP_FX.filter(
  (knob) => knob.field === 'granular',
);

/**
 * ⛔⛔ **The strip compressor's settings, in Handscore's row order** —
 * threshold, ratio, attack, release and makeup (TASK-423). The ranges are the
 * engine's; each rests where the engine starts it (−18 dB, 4:1, 10 ms, 150 ms,
 * 0 dB), and none of them is heard until the compressor's switch is on.
 */
export const COMPRESSOR_FX: readonly StripFxKnob[] = [
  {
    field: 'compressorThresholdDb',
    label: 'threshold',
    min: -60,
    max: 0,
    step: 0.1,
    rest: -18,
    format: decibels,
  },
  { field: 'compressorRatio', label: 'ratio', min: 1, max: 20, step: 0.1, rest: 4, format: ratio },
  {
    field: 'compressorAttackMs',
    label: 'attack',
    min: 0.05,
    max: 300,
    step: 0.05,
    rest: 10,
    format: milliseconds,
  },
  {
    field: 'compressorReleaseMs',
    label: 'release',
    min: 5,
    max: 3000,
    step: 1,
    rest: 150,
    format: milliseconds,
  },
  {
    field: 'compressorMakeupDb',
    label: 'makeup',
    min: -12,
    max: 24,
    step: 0.1,
    rest: 0,
    format: decibels,
  },
];

/**
 * ⛔⛔ **What the strip's Heat is made of** (TASK-864, the owner's *"tape, tube,
 * soft, clip for built-in"*, 2026-11-14), in the engine's order
 * (`wavelyne_dsp::strip::Character`): the strip's own drive, `Wavelyne Tape`'s
 * machine, `Wavelyne Tube Saturator`'s stage, the shared shaper's soft knee and
 * `Wavelyne Clipper`'s curve. The strip keeps the choice as its place in this
 * list (`heatCharacter`), saved and undone like every knob.
 */
export const HEAT_CHARACTERS = ['heat', 'tape', 'tube', 'soft', 'clip'] as const;

/**
 * ⛔ **The place in a list of `count` a strip's value names** — the engine's
 * rule for every choice the strip keeps as a number: rounded, and held to the
 * list, so a value from a file or a lane always names one that is there.
 */
const choiceAt = (value: number | undefined, count: number): number => {
  const index = Math.round(value ?? 0);
  if (!Number.isFinite(index)) return 0;
  return Math.min(Math.max(index, 0), count - 1);
};

/** ⛔ The place in {@link HEAT_CHARACTERS} a strip's value names. */
export const heatCharacterAt = (value: number | undefined): number =>
  choiceAt(value, HEAT_CHARACTERS.length);

/**
 * ⛔⛔ **What the strip compressor is compressing** (TASK-867, the owner's *"comp
 * has general, vocal, guitar, bass, synthesizer, drums"*, 2026-11-14), in the
 * engine's order (`wavelyne_dsp::strip::Source`). General is the strip
 * compressor as it always was; each of the others is one of `Wavelyne
 * Compressor`'s styles: how the level is heard, how the attack and the release
 * follow their knobs, the knee, how much of the ratio, and where the detector
 * is high-passed. The strip keeps the choice as its place in this list
 * (`compressorSource`), saved and undone like every knob.
 */
// ⛔ Named by how the compressor behaves, never by an instrument (Landr US 9,304,988 B2 claim 3;
// the owner's choice of 2026-12-05 night, `docs/legal/decisions-2026-12-05.md` § 14).
export const COMPRESSOR_SOURCES = [
  'general',
  'levelling',
  'optical',
  'slowOptical',
  'clean',
  'fast',
] as const;

/** ⛔ The place in {@link COMPRESSOR_SOURCES} a strip's value names. */
export const compressorSourceAt = (value: number | undefined): number =>
  choiceAt(value, COMPRESSOR_SOURCES.length);

/**
 * ⛔⛔ **Tame** (TASK-867, the owner's *"tame - resonator for harsh
 * frequencies"*): how much of a ringing resonance `Wavelyne Resonance`'s own
 * engine takes off, last on the strip. Zero is off, and where it rests. ⚠ Not
 * one of the compressor's: it works whether the compressor is on or not.
 */
export const TAME_FX: StripFxKnob = {
  field: 'tame',
  label: 'tame',
  min: 0,
  max: 1,
  step: 0.01,
  rest: 0,
  format: percent,
};

/** ⛔ Whether a compressor switch value reads on — the engine's rule: a half or more. */
export const compressorIsOn = (value: number | undefined): boolean => (value ?? 0) >= 0.5;

/**
 * ⛔ **Whether the light is lit** — the compressor on and taking at least half a
 * decibel off (Handscore's LED). ⚠ Never colour alone: its value is a meter's
 * and its title says it.
 */
export const reductionLit = (on: boolean, reduction: number): boolean => on && reduction >= 0.5;

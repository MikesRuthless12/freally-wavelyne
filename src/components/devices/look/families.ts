/**
 * ⛔⛔ **WHICH FAMILY A DEVICE IS IN, AND SO ITS ACCENT** — TASK-679C (the look samples).
 *
 * One accent per device family (`--family-*` in `tokens.css`, both themes): a face's picture is
 * drawn in it and its card carries it on its top edge, so a reverb reads as a reverb across the
 * rack before a word is read. ⚠ An accent is never a control's colour: the knobs keep the fleet's
 * green, the toggles their four looks.
 *
 * ⚠ No React, so the table is tested alone. A stock device not named here takes its domain's
 * family (an instrument, a note device), and any other the utility's.
 */

export type Family =
  'space' | 'time' | 'dynamics' | 'tone' | 'colour' | 'motion' | 'instrument' | 'note' | 'utility';

/** Every family, in the order a legend lists them. */
export const FAMILIES: readonly Family[] = [
  'space',
  'time',
  'dynamics',
  'tone',
  'colour',
  'motion',
  'instrument',
  'note',
  'utility',
];

const BY_TYPE: Readonly<Record<string, Family>> = {
  // Space: the reverbs, the rooms, the washes.
  reverb: 'space',
  plate: 'space',
  room: 'space',
  spring: 'space',
  echo_reverb: 'space',
  reverse_reverb: 'space',
  granular_wash: 'space',
  // Time: the delays, the echoes, the stutter.
  delay: 'time',
  tape_echo: 'time',
  pitch_delay: 'time',
  ducking_delay: 'time',
  dispersion_delay: 'time',
  stutter: 'time',
  // Dynamics.
  compressor: 'dynamics',
  bus_compressor: 'dynamics',
  section_compressor: 'dynamics',
  limiter: 'dynamics',
  gate: 'dynamics',
  smart_gate: 'dynamics',
  multiband: 'dynamics',
  de_esser: 'dynamics',
  ducker: 'dynamics',
  transient_shaper: 'dynamics',
  transient_split: 'dynamics',
  kick_carve: 'dynamics',
  // Tone: the EQs and filters.
  eq: 'tone',
  program_eq: 'tone',
  channel_strip: 'tone',
  filter: 'tone',
  resonance: 'tone',
  resonator: 'tone',
  frequency_carve: 'tone',
  noise_reduction: 'tone',
  // Colour: drive, tape, amps, lo-fi.
  drive: 'colour',
  saturator: 'colour',
  tube_saturator: 'colour',
  clipper: 'colour',
  wavefolder: 'colour',
  tape: 'colour',
  lo_fi: 'colour',
  amp_head: 'colour',
  guitar_amp: 'colour',
  cabinet: 'colour',
  radio: 'colour',
  shaper: 'colour',
  // Motion: modulation and voice.
  chorus: 'motion',
  flanger: 'motion',
  phaser: 'motion',
  doubler: 'motion',
  voice_changer: 'motion',
  harmony: 'motion',
  midi_modulator: 'motion',
  resynth: 'motion',
  chain_morph: 'motion',
  // Utility: width, sub, gain.
  utility: 'utility',
  width: 'utility',
  sub: 'utility',
  bass_unison: 'utility',
};

/**
 * ⛔ **A device's family** — by its type, else by what it consumes and produces (`domain`:
 * `instrument`, `note`), else the utility's. `undefined` for a hosted plugin (no type).
 */
export function familyOf(typeId: string | undefined, domain?: string): Family | undefined {
  if (typeId === undefined) return undefined;
  const named = BY_TYPE[typeId];
  if (named !== undefined) return named;
  if (domain === 'instrument') return 'instrument';
  if (domain === 'note') return 'note';
  return 'utility';
}

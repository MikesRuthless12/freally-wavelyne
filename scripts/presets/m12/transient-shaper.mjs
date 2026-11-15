/**
 * ⛔ **Wavelyne Transient Shaper's factory library** — 25 presets, its primary reference's count
 * (⚠ provisional in the register). Composed by what is being shaped — a kick, a snare, toms, the
 * kit, the room, a loop, bass, guitar, piano, a vocal — and how: attack brought out or softened,
 * sustain lengthened or cut, in up to four bands, or spectrally (each frequency's own transient).
 *
 * ⚠ The output is the level match's; the clip guard stays on (its default), so a sharpened
 * attack never clips.
 */

import { knob, row } from './row.mjs';

const ATTACK_SHAPE = { sharp: 1, ramp: 2, soft: 3 };
const SUSTAIN_SHAPE = { linear: 1, curve: 2, soft: 3 };

const ATTACK = knob('Attack', 'attack');
const SUSTAIN = knob('Sustain', 'sustain');
const MIX = knob('Mix', 'mix');
const SENSITIVITY = knob('Sensitivity', 'attack_sensitivity');
const LOW = knob('Low Attack', 'band1_attack');
const HIGH = knob('High Attack', 'band2_attack');

const t = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);
/** Split in `bands` at `crossovers`, each band's attack (dB). */
const banded = (crossovers, attacks, extra = {}) => {
  const set = { bands: attacks.length, ...extra };
  crossovers.forEach((hz, at) => {
    set[`crossover_${at + 1}`] = hz;
  });
  attacks.forEach((db, at) => {
    set[`band${at + 1}_attack`] = db;
  });
  return set;
};

const presets = [
  t('Kick Front Snap', 'kick', 'edm', 'punchy', [ATTACK, SUSTAIN], {
    attack: 8,
    sustain: -4,
    fast_time: 2,
  }),
  t('Kick Long Boom', 'kick', 'hip-hop', 'boomy', [SUSTAIN], {
    attack: 2,
    sustain: 7,
    slow_time: 250,
  }),
  t('Snare Crack Sharpened', 'snare', 'rock', 'cracking', [ATTACK], {
    attack: 9,
    sustain: -2,
    attack_shape: ATTACK_SHAPE.sharp,
  }),
  t('Snare Body Ring Longer', 'snare', 'indie', 'roomy', [SUSTAIN], {
    attack: -2,
    sustain: 8,
    sustain_shape: SUSTAIN_SHAPE.curve,
    sustain_time: 400,
  }),
  t('Toms Tight And Dry', 'toms', 'funk', 'dry', [SUSTAIN], {
    attack: 3,
    sustain: -10,
    slow_time: 80,
  }),
  t('Kit Punch All Round', 'drum bus', 'rock', 'punchy', [ATTACK, SUSTAIN], {
    attack: 6,
    sustain: 0,
    fast_time: 3,
  }),
  t('Kit Softened Edges', 'drum bus', 'jazz', 'soft', [ATTACK], {
    attack: -8,
    sustain: 2,
    attack_shape: ATTACK_SHAPE.soft,
  }),
  t('Room Bloom', 'room', 'ambient', 'roomy', [SUSTAIN], {
    attack: -4,
    sustain: 10,
    slow_time: 300,
    sustain_shape: SUSTAIN_SHAPE.soft,
  }),
  t('Room Tightened', 'room', 'pop', 'tight', [SUSTAIN], {
    attack: 0,
    sustain: -12,
    slow_time: 60,
  }),
  t('Loop Smack', 'drum loop', 'hip-hop', 'smacking', [ATTACK, MIX], {
    attack: 12,
    sustain: -3,
    mix: 70,
    attack_shape: ATTACK_SHAPE.sharp,
  }),
  t('Loop Dusty Rounded', 'drum loop', 'lo-fi', 'dusty', [ATTACK], {
    attack: -10,
    sustain: 4,
    attack_shape: ATTACK_SHAPE.ramp,
    attack_time: 60,
  }),
  t('Low Weight High Click', 'drum bus', 'house', 'defined', [LOW, HIGH], banded([150], [5, 9])),
  t('Lows Soft Highs Snappy', 'drum bus', 'pop', 'crisp', [LOW, HIGH], banded([200], [-6, 8])),
  t(
    'Three Band Kit Shaper',
    'drum bus',
    'metal',
    'aggressive',
    [LOW, HIGH],
    banded([120, 2_000], [6, -3, 9]),
  ),
  t(
    'Four Band Even Punch',
    'drum bus',
    'edm',
    'punchy',
    [LOW, HIGH],
    banded([100, 800, 5_000], [4, 3, 3, 4]),
  ),
  t('Spectral Click Lift', 'spectral', 'edm', 'clicky', [ATTACK, SENSITIVITY], {
    mode: 1,
    attack: 8,
    sustain: 0,
    precision: 70,
  }),
  t('Spectral Smear Softener', 'spectral', 'ambient', 'smooth', [ATTACK], {
    mode: 1,
    attack: -9,
    sustain: 3,
    window_size: 2,
  }),
  t('Spectral Tail Cutter', 'spectral', 'pop', 'tight', [SUSTAIN], {
    mode: 1,
    attack: 0,
    sustain: -10,
    recovery_tilt: 40,
  }),
  t('Bass Pluck Definition', 'bass', 'funk', 'defined', [ATTACK], {
    attack: 7,
    sustain: -2,
    sidechain_hpf: 80,
    fast_time: 4,
  }),
  t('Bass Sustain Fill', 'bass', 'soul', 'full', [SUSTAIN], {
    attack: 0,
    sustain: 6,
    slow_time: 300,
  }),
  t('Acoustic Pick Forward', 'acoustic guitar', 'folk', 'detailed', [ATTACK], {
    attack: 6,
    sustain: -1,
    sidechain_hpf: 200,
  }),
  t('Piano Hammer Softened', 'piano', 'classical', 'gentle', [ATTACK], {
    attack: -6,
    sustain: 2,
    attack_shape: ATTACK_SHAPE.soft,
  }),
  t('Vocal Consonants Forward', 'vocal', 'pop', 'clear', [ATTACK, SENSITIVITY], {
    attack: 5,
    sustain: 0,
    attack_sensitivity: 60,
    sidechain_hpf: 300,
  }),
  t('Parallel Snap Blend', 'drum bus', 'rock', 'punchy', [MIX], {
    attack: 15,
    sustain: -6,
    mix: 40,
    attack_shape: ATTACK_SHAPE.sharp,
  }),

  t('Snare Sharp Attack Short Tail', 'snare', 'pop', 'tight', [ATTACK, SUSTAIN], {
    attack: 12,
    sustain: -8,
    attack_shape: ATTACK_SHAPE.sharp,
  }),
];

export default {
  device: 'transient_shaper',
  category: 'drums',
  note: "Wavelyne Transient Shaper's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets,
};

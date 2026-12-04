/**
 * ⛔ **Wavelyne Tube Saturator's factory library** — its primary reference's count, 11 (the
 * register's `radiator` row, counted from the maker's own preset archive: ten named presets and a
 * default). One preset for each job a two-stage valve channel is opened for: a voice warmed or
 * pushed, a drum bus and a snare driven, a bass given weight, keys given bloom, a synth lead and a
 * clean guitar broken up, a mix bus and a master given heat, and the whole channel run hot and
 * hissing for a lo-fi part. Each is heard through the source its job is for.
 *
 * ⚠ Choice controls are set by their index: oversampling 4× 0, 8× 1, 16× 2; stages One 0, Two 1;
 * input type Line 0, Mic 1; circuit noise Off 0, Hiss 1.
 */

import { knob, row } from './row.mjs';

const DRIVE = knob('Drive', 'drive');
const SECOND = knob('Second Stage', 'second_stage');
const BASS = knob('Bass', 'bass');
const TREBLE = knob('Treble', 'treble');
const TILT = knob('Tone', 'tone_tilt');
const SAG = knob('Sag', 'sag');
const BIAS = knob('Bias', 'bias');
const MIX = knob('Mix', 'mix');

/** ⛔ The device's controls and their ranges (`registry.rs`, `TUBE_SATURATOR_PARAMS`). */
const CONTROLS = new Map([
  ['drive', [-12, 36]],
  ['bias', [-1, 1]],
  ['tone_tilt', [-12, 12]],
  ['sag', [0, 100]],
  ['oversample', [0, 2]],
  ['mix', [0, 100]],
  ['output', [-24, 12]],
  ['stages', [0, 1]],
  ['second_stage', [-12, 24]],
  ['input_type', [0, 1]],
  ['circuit_noise', [0, 1]],
  ['bass', [-10, 10]],
  ['treble', [-10, 10]],
]);

export default {
  device: 'tube_saturator',
  category: 'mix',
  count: 11,
  controls: CONTROLS,
  dry: { mix: 0 },
  note: "Wavelyne Tube Saturator's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: [
    row(
      'Vocal Warm Valve Channel',
      'vocal',
      ['vocal', 'lead vocal'],
      ['pop', 'soul'],
      'warm',
      [DRIVE, TREBLE, MIX],
      {
        drive: 9,
        bias: 0.15,
        second_stage: 2,
        bass: -1.5,
        treble: 2,
      },
    ),
    row(
      'Vocal Mic Pre Glow',
      'vocal',
      ['vocal', 'preamp'],
      ['r&b', 'jazz'],
      ['vintage', 'airy'],
      [DRIVE, TREBLE, MIX],
      {
        input_type: 1,
        drive: 2,
        second_stage: -2,
        treble: 3.5,
        circuit_noise: 1,
      },
    ),
    row(
      'Drum Bus Valve Push',
      'drums',
      ['drums', 'drum bus'],
      ['rock', 'funk'],
      'punchy',
      [DRIVE, SAG, MIX],
      {
        drive: 15,
        second_stage: 4,
        sag: 45,
        bass: 2.5,
        mix: 70,
      },
    ),
    row(
      'Snare Valve Crack',
      'drums',
      ['drums', 'snare'],
      ['rock', 'indie'],
      'cracking',
      [DRIVE, BIAS, MIX],
      {
        drive: 21,
        bias: 0.35,
        treble: 4,
        bass: -3,
        mix: 55,
      },
    ),
    row(
      'Bass Valve Weight',
      'bass',
      ['bass', 'bass guitar'],
      ['soul', 'funk'],
      'round',
      [DRIVE, BASS, TREBLE],
      {
        drive: 13,
        sag: 35,
        bass: 4,
        treble: -3,
        second_stage: 3,
      },
    ),
    row(
      'Piano Valve Bloom',
      'keys',
      ['keys', 'piano'],
      ['jazz', 'pop'],
      'bloomy',
      [DRIVE, SECOND, TILT],
      {
        drive: 10,
        second_stage: 7,
        treble: -2,
        tone_tilt: -2,
        sag: 30,
      },
    ),
    row(
      'Synth Lead Single Stage Bite',
      'keys',
      ['synth', 'lead'],
      ['edm', 'synthwave'],
      'biting',
      [DRIVE, BIAS, TREBLE],
      {
        stages: 0,
        drive: 25,
        bias: 0.45,
        treble: 5,
        bass: -2,
      },
    ),
    row(
      'Clean Guitar Valve Breakup',
      'guitar',
      ['guitar', 'electric guitar'],
      ['blues', 'rock'],
      'crunchy',
      [DRIVE, SECOND, SAG],
      {
        drive: 24,
        second_stage: 10,
        output: -12,
        sag: 65,
        bass: -3,
        treble: 3,
      },
    ),
    row(
      'Mix Bus Two Stage Heat',
      'mix',
      ['mix bus', 'bus'],
      ['pop', 'hip-hop'],
      'warm',
      [DRIVE, SECOND, MIX],
      {
        drive: 7,
        second_stage: 3,
        sag: 20,
        mix: 60,
      },
    ),
    row(
      'Master Valve Sheen',
      'master',
      ['master', 'mastering'],
      ['pop', 'edm'],
      'polished',
      [DRIVE, TREBLE, MIX],
      {
        stages: 0,
        drive: 3,
        treble: 1.5,
        bass: 0.5,
        mix: 50,
      },
    ),
    row(
      'Lo-Fi Hiss And Heat',
      'vocal',
      ['vocal', 'lo-fi'],
      ['lo-fi', 'indie'],
      ['dusty', 'hissy'],
      [DRIVE, TILT, MIX],
      {
        input_type: 1,
        circuit_noise: 1,
        drive: 28,
        second_stage: 6,
        tone_tilt: -6,
        bass: -5,
        treble: -4,
        sag: 70,
      },
    ),
  ],
};

/**
 * ⛔ **Wavelyne Chorus's factory library** — its primary reference's count, 19 (the register's
 * `microshift` row, counted from the maker's own archive; the doubler's and the space modulator's
 * rows are other devices' bars). Families from the device's five modes and from the four uses a
 * modulation library is browsed by: **subtle** (a part widened without being heard to move),
 * **wide**, **vintage** (the bucket-brigade and the dimension ensemble) and **extreme** (the
 * diffused and fed-back washes). Rendered through the stereo phrase (a pad, a pluck and drums).
 *
 * ⚠ No output control: every preset is composed to sit within the gate's window as it is (its
 * mix and feedback set for that), so the table names no level.
 *
 * ⚠ Choice controls are set by their index: voices "1" 0 … "6" 5; stages 1024 0, 2048 1, 4096 2;
 * mode Chorus 0, Doubler 1, Ensemble 2, Diffuse 3, Lush 4; doubler style Warm 0, Clear 1,
 * Loose 2; the ensemble's four buttons Off 0, On 1 (the first on by default).
 */

import { knob, row } from './row.mjs';

const RATE = knob('Rate', 'rate');
const DEPTH = knob('Depth', 'depth');
const WIDTH = knob('Width', 'width');
const MIX = knob('Mix', 'mix');
const DETUNE = knob('Detune', 'detune');
const FEEDBACK = knob('Feedback', 'feedback');
const TONE = knob('Tone', 'tone');

export default {
  device: 'chorus',
  category: 'stereo',
  count: 19,
  note: "Wavelyne Chorus's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: null,
  presets: [
    // ── Vintage: the bucket brigade ──────────────────────────────────────────────────────
    row('Two Voice Classic', ['chorus', 'guitar'], 'pop', 'classic', [RATE, DEPTH, MIX], {
      voices: 1,
      rate: 0.7,
      depth: 2.2,
      mix: 26,
      low_cut: 50,
      width: 150,
    }),
    row('Dark Bucket Chorus', ['chorus', 'keys'], 'soul', 'vintage', [RATE, DEPTH, MIX], {
      voices: 2,
      stages: 2,
      rate: 0.45,
      depth: 3,
      clock_noise: -72,
      low_cut: 70,
      mix: 26,
      width: 140,
    }),
    row('Fast Warble', ['chorus', 'keys'], 'indie', 'warbly', [RATE, DEPTH, MIX], {
      voices: 0,
      rate: 4.5,
      depth: 1.1,
      spread: 0,
      mix: 24,
      low_cut: 50,
    }),
    row('Six Voice Thick', ['chorus', 'synth'], 'edm', 'thick', [RATE, DEPTH, FEEDBACK, MIX], {
      voices: 5,
      rate: 0.9,
      depth: 3.5,
      feedback: 30,
      spread: 150,
      mix: 30,
      low_cut: 50,
      width: 160,
    }),
    // ── Subtle and wide ─────────────────────────────────────────────────────────────────
    row('Slow Wide Pad', ['chorus', 'pad'], 'ambient', 'wide', [RATE, WIDTH, MIX], {
      voices: 3,
      rate: 0.18,
      depth: 4.5,
      width: 190,
      spread: 180,
      mix: 48,
      low_cut: 60,
    }),
    row('Bass Safe Chorus', ['chorus', 'bass'], 'funk', 'focused', [RATE, DEPTH, MIX], {
      voices: 1,
      rate: 0.8,
      depth: 1.8,
      low_cut: 200,
      width: 100,
      mix: 24,
    }),
    // ── The doubler: pitch, not a swept delay ───────────────────────────────────────────
    row('Doubler Warm Tight', ['doubler', 'vocal'], 'pop', 'tight', [DETUNE, WIDTH, MIX], {
      mode: 1,
      doubler_style: 0,
      detune: 6,
      mix: 26,
      width: 190,
    }),
    row('Doubler Clear Wide', ['doubler', 'guitar'], 'rock', 'wide', [DETUNE, WIDTH, MIX], {
      mode: 1,
      doubler_style: 1,
      detune: 12,
      width: 200,
      mix: 27,
    }),
    row(
      'Doubler Loose Drift',
      ['doubler', 'synth'],
      'synthwave',
      'drifting',
      [DETUNE, WIDTH, MIX],
      {
        mode: 1,
        doubler_style: 2,
        detune: 20,
        drift: 180,
        mix: 26,
        width: 200,
      },
    ),
    row('Doubler Slapped Pair', ['doubler', 'vocal'], 'rock', 'roomy', [DETUNE, MIX, TONE], {
      mode: 1,
      doubler_style: 1,
      detune: 8,
      up_delay: 18,
      down_delay: 31,
      tone: 7000,
      mix: 25,
      width: 190,
    }),
    // ── The dimension ensemble's buttons ─────────────────────────────────────────────────
    row('Ensemble Button One', ['ensemble', 'keys'], 'pop', 'subtle', [MIX, WIDTH], {
      mode: 2,
      mix: 50,
    }),
    row('Ensemble Button Two', ['ensemble', 'guitar'], 'indie', 'airy', [MIX, WIDTH], {
      mode: 2,
      ensemble_1: 0,
      ensemble_2: 1,
      mix: 50,
    }),
    row('Ensemble Button Three', ['ensemble', 'synth'], 'synthwave', 'animated', [MIX, WIDTH], {
      mode: 2,
      ensemble_1: 0,
      ensemble_3: 1,
      mix: 50,
    }),
    row('Ensemble Button Four', ['ensemble', 'pad'], 'ambient', 'deep', [MIX, WIDTH], {
      mode: 2,
      ensemble_1: 0,
      ensemble_4: 1,
      mix: 55,
    }),
    row('Ensemble All Buttons', ['ensemble', 'strings'], 'cinematic', 'lush', [MIX, WIDTH], {
      mode: 2,
      ensemble_2: 1,
      ensemble_3: 1,
      ensemble_4: 1,
      mix: 60,
    }),
    // ── Extreme: diffused and fed back ───────────────────────────────────────────────────
    row('Diffuse Haze', ['diffuse', 'pad'], 'ambient', 'hazy', [RATE, DEPTH, MIX], {
      mode: 3,
      voices: 2,
      rate: 0.35,
      depth: 3,
      mix: 32,
      low_cut: 50,
      width: 170,
    }),
    row('Diffuse Glass Keys', ['diffuse', 'keys'], 'lo-fi', 'glassy', [RATE, TONE, MIX], {
      mode: 3,
      voices: 1,
      rate: 1.3,
      depth: 1.6,
      low_cut: 150,
      tone: 9000,
      mix: 25,
      width: 170,
    }),
    row('Lush Bloom', ['lush', 'pad'], 'cinematic', 'blooming', [FEEDBACK, DEPTH, MIX], {
      mode: 4,
      voices: 3,
      rate: 0.3,
      depth: 3.5,
      feedback: 50,
      mix: 34,
      low_cut: 50,
      width: 160,
    }),
    row('Lush Deep Space', ['lush', 'synth'], 'ambient', 'spacious', [FEEDBACK, RATE, MIX], {
      mode: 4,
      voices: 5,
      rate: 0.12,
      depth: 6,
      feedback: 70,
      width: 180,
      mix: 50,
      low_cut: 60,
    }),
  ],
};

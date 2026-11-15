/**
 * ⛔ **Wavelyne Bus Compressor's factory library** — 50 presets, its primary reference's count
 * (⚠ provisional in the register: the maker publishes "dozens", so 50 is the bar until the owner
 * counts the plugin's own browser). Composed by the bus it sits on: drums, the mix, the master
 * (its mastering mode, peak and RMS released apart), parallel blends, instrument and vocal groups,
 * pumping, and the mid or the side alone.
 *
 * ⚠ The output is the level match's. The fade (a timed fade in or out) is never set: a preset is
 * a sound, not an automation.
 */

import { knob, row } from './row.mjs';

const RATIO = { two: 0, four: 1, ten: 2 };
const RELEASE = { fastest: 0, fast: 1, medium: 2, slow: 3, auto: 4 };
const SHAPE = { lowShelf: 1, highShelf: 2, bell: 3, loudness: 4 };
const TARGET = { mono: 1, mid: 2, side: 3 };

const THRESHOLD = knob('Threshold', 'threshold');
const ATTACK = knob('Attack', 'attack');
const MIX = knob('Mix', 'mix');
const KEY_CUT = knob('Key Low Cut', 'sidechain_hpf');
const RMS = knob('Body Release', 'rms_release');

/** A bus setting: threshold, ratio, attack (ms), release, then anything else. */
const bus = (threshold, ratio, attack, release, extra = {}) => ({
  threshold,
  ratio: RATIO[ratio],
  attack,
  release: RELEASE[release],
  ...extra,
});
/** The mastering mode: its own ratio, the peak stage `offset` dB over the body's threshold. */
const mastering = (threshold, ratio, offset, peak, rms, extra = {}) => ({
  mode: 1,
  threshold,
  mastering_ratio: ratio,
  peak_offset: offset,
  peak_release: peak,
  rms_release: rms,
  ...extra,
});

const b = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  // ── Drum bus ──────────────────────────────────────────────────────────────────────────────
  b(
    'Drums Glued Punch',
    'drum bus',
    'rock',
    'punchy',
    [THRESHOLD, ATTACK],
    bus(-26, 'four', 10, 'fast', {
      makeup: 3,
    }),
  ),
  b(
    'Drums Slam Ten',
    'drum bus',
    'hip-hop',
    'slammed',
    [THRESHOLD],
    bus(-26, 'ten', 3, 'fastest', {
      makeup: 7,
    }),
  ),
  b(
    'Drums Breathing Room',
    'drum bus',
    'indie',
    'breathing',
    [THRESHOLD],
    bus(-28, 'four', 30, 'medium', {
      makeup: 4,
      analogue: 1,
    }),
  ),
  b(
    'Drums Kick Untouched',
    'drum bus',
    'house',
    'clean',
    [KEY_CUT],
    bus(-27, 'four', 1, 'fast', {
      sidechain_hpf: 200,
      makeup: 3,
    }),
  ),
  b(
    'Drums Fast Snap',
    'drum bus',
    'funk',
    'snappy',
    [ATTACK],
    bus(-27, 'four', 0.3, 'fastest', {
      makeup: 4,
      knee: 2,
    }),
  ),
  b(
    'Drums Big Room Sustain',
    'drum bus',
    'cinematic',
    'huge',
    [THRESHOLD],
    bus(-25, 'ten', 10, 'slow', {
      makeup: 8,
      low_colour: 1,
    }),
  ),
  b(
    'Drums Crisp Top',
    'drum bus',
    'pop',
    'crisp',
    [THRESHOLD],
    bus(-26, 'four', 3, 'auto', {
      makeup: 3,
      high_colour: 1,
    }),
  ),
  b(
    'Drums Hip-Hop Knock',
    'drum bus',
    'hip-hop',
    'knocking',
    [ATTACK],
    bus(-28, 'four', 30, 'fast', {
      makeup: 4,
      sidechain_hpf: 60,
      analogue: 1,
    }),
  ),
  b(
    'Drums Feedback Smooth',
    'drum bus',
    'soul',
    'smooth',
    [THRESHOLD],
    bus(-27, 'two', 10, 'medium', {
      topology: 1,
      makeup: 3,
    }),
  ),
  // ── Mix bus ───────────────────────────────────────────────────────────────────────────────
  b(
    'Mix Two dB Of Glue',
    'mix bus',
    'pop',
    'glued',
    [THRESHOLD],
    bus(-22, 'two', 30, 'auto', {
      makeup: 2,
    }),
  ),
  b(
    'Mix Four To One Classic',
    'mix bus',
    'rock',
    'glued',
    [THRESHOLD],
    bus(-24, 'four', 10, 'auto', {
      makeup: 3,
      analogue: 1,
    }),
  ),
  b(
    'Mix Bass Free Glue',
    'mix bus',
    'hip-hop',
    'clean',
    [KEY_CUT],
    bus(-26, 'four', 10, 'auto', {
      sidechain_hpf: 150,
      sidechain_slope: 0,
      makeup: 3,
    }),
  ),
  b(
    'Mix Warm Colour',
    'mix bus',
    'soul',
    'warm',
    [THRESHOLD],
    bus(-24, 'two', 10, 'medium', {
      makeup: 2,
      analogue: 1,
      low_colour: 1,
    }),
  ),
  b(
    'Mix Bright Colour',
    'mix bus',
    'pop',
    'bright',
    [THRESHOLD],
    bus(-24, 'two', 3, 'auto', {
      makeup: 2,
      analogue: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Mix Rock Energy',
    'mix bus',
    'rock',
    'energetic',
    [THRESHOLD],
    bus(-28, 'four', 3, 'fast', {
      makeup: 5,
      analogue: 1,
    }),
  ),
  // ── Mastering mode ────────────────────────────────────────────────────────────────────────
  // ── Parallel ──────────────────────────────────────────────────────────────────────────────
  b(
    'Parallel Drums Thick',
    'drum bus',
    'rock',
    'thick',
    [MIX],
    bus(-30, 'ten', 0.3, 'fastest', {
      makeup: 12,
      mix: 40,
    }),
  ),
  b(
    'Parallel Smash Coloured',
    'drum bus',
    'industrial',
    'crushed',
    [MIX],
    bus(-36, 'ten', 0.1, 'fastest', {
      makeup: 16,
      mix: 30,
      analogue: 1,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
  // ── Instrument and vocal groups ───────────────────────────────────────────────────────────
  b(
    'Vocal Bus Blend',
    'vocal bus',
    'pop',
    'blended',
    [THRESHOLD],
    bus(-27, 'two', 10, 'auto', {
      makeup: 3,
      sidechain_hpf: 120,
    }),
  ),
  b(
    'Guitar Bus Wall',
    'guitar bus',
    'metal',
    'dense',
    [THRESHOLD],
    bus(-28, 'four', 10, 'fast', {
      makeup: 4,
      analogue: 1,
    }),
  ),
  b(
    'Synth Bus Pump Lite',
    'synth bus',
    'house',
    'bouncy',
    [THRESHOLD],
    bus(-27, 'four', 3, 'fast', {
      makeup: 3,
      knee: 3,
    }),
  ),
  b(
    'Bass Bus Locked',
    'bass bus',
    'funk',
    'locked',
    [THRESHOLD],
    bus(-27, 'four', 10, 'fast', {
      makeup: 3,
      low_colour: 1,
    }),
  ),
  // ── Pumping and character ─────────────────────────────────────────────────────────────────
  b(
    'Pump Kick Breath',
    'pumping',
    'house',
    'pumping',
    [THRESHOLD],
    bus(-26, 'ten', 0.1, 'fast', {
      makeup: 8,
    }),
  ),
  b(
    'Pump Long Swell',
    'pumping',
    'edm',
    'swelling',
    [THRESHOLD],
    bus(-28, 'ten', 1, 'slow', {
      makeup: 10,
      attack: 0.3,
    }),
  ),
  b(
    'Coloured Feedback Squash',
    'effect',
    'lo-fi',
    'saturated',
    [THRESHOLD],
    bus(-26, 'ten', 3, 'medium', {
      topology: 1,
      makeup: 8,
      analogue: 1,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Mono Detector Steady Image',
    'mix bus',
    'pop',
    'steady',
    [knob('Stereo Detect', 'stereo_sensitivity')],
    bus(-26, 'four', 10, 'auto', {
      target: TARGET.mono,
      makeup: 3,
    }),
  ),
  // ── Mid and side ──────────────────────────────────────────────────────────────────────────
  b(
    'Centre Only Glue',
    'mid/side',
    'pop',
    'focused',
    [THRESHOLD],
    bus(-26, 'four', 10, 'auto', {
      target: TARGET.mid,
      makeup: 2,
    }),
  ),

  // ── More buses, by ratio, colour and shape ────────────────────────────────────────────────
  b(
    'Drum Bus Ten To One Colour',
    'drum bus',
    'rock',
    'coloured',
    [THRESHOLD],
    bus(-24, 'ten', 3, 'fast', {
      makeup: 6,
      analogue: 1,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Drum Bus Two To One Air',
    'drum bus',
    'pop',
    'open',
    [THRESHOLD],
    bus(-26, 'two', 10, 'auto', {
      makeup: 2,
      high_colour: 1,
    }),
  ),
  b(
    'Mix Four To One Fast Analogue',
    'mix bus',
    'rock',
    'driven',
    [ATTACK],
    bus(-26, 'four', 0.3, 'fastest', {
      makeup: 4,
      analogue: 1,
    }),
  ),
  b(
    'Mix Two To One Feedback Warm',
    'mix bus',
    'soul',
    'warm',
    [THRESHOLD],
    bus(-28, 'two', 10, 'medium', {
      topology: 1,
      makeup: 2,
      low_colour: 1,
    }),
  ),
  b(
    'Master Low Shelf Heavy',
    'mastering',
    'hip-hop',
    'deep',
    [knob('Shape', 'ratio_shape_amount')],
    mastering(-28, 3, 6, 40, 500, {
      ratio_shape: SHAPE.lowShelf,
      ratio_shape_amount: 100,
      makeup: 2,
    }),
  ),
  b(
    'Mono Detector Pump',
    'pumping',
    'house',
    'pumping',
    [THRESHOLD],
    bus(-28, 'ten', 0.3, 'fast', {
      target: TARGET.mono,
      makeup: 6,
    }),
  ),
  b(
    'Left Right Detect Wide',
    'mix bus',
    'pop',
    'wide',
    [knob('Stereo Detect', 'stereo_sensitivity')],
    bus(-26, 'four', 10, 'auto', {
      stereo_sensitivity: 0,
      makeup: 3,
    }),
  ),

  b(
    'Mix Four To One Air And Weight',
    'mix bus',
    'pop',
    'polished',
    [THRESHOLD],
    bus(-27, 'four', 10, 'auto', {
      makeup: 3,
      analogue: 1,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Mix Two To One Weight',
    'mix bus',
    'hip-hop',
    'heavy',
    [THRESHOLD],
    bus(-26, 'two', 30, 'medium', {
      makeup: 2,
      low_colour: 1,
    }),
  ),
  b(
    'Drums Ten To One Air',
    'drum bus',
    'pop',
    'crisp',
    [THRESHOLD],
    bus(-26, 'ten', 1, 'fast', {
      makeup: 5,
      high_colour: 1,
    }),
  ),
  b(
    'Drums Four To One Weight Slow',
    'drum bus',
    'soul',
    'heavy',
    [THRESHOLD],
    bus(-27, 'four', 30, 'slow', {
      makeup: 4,
      low_colour: 1,
      analogue: 1,
    }),
  ),
  b(
    'Sides Ten To One Coloured',
    'mid/side',
    'rock',
    'coloured',
    [THRESHOLD],
    bus(-34, 'ten', 1, 'fast', {
      target: TARGET.side,
      makeup: 2,
      analogue: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Centre Ten To One Pump',
    'mid/side',
    'edm',
    'pumping',
    [THRESHOLD],
    bus(-28, 'ten', 0.3, 'fast', {
      target: TARGET.mid,
      makeup: 5,
    }),
  ),
  b(
    'Parallel Air Smash',
    'drum bus',
    'pop',
    'bright',
    [MIX],
    bus(-34, 'ten', 0.1, 'fastest', {
      makeup: 14,
      mix: 30,
      high_colour: 1,
    }),
  ),
  b(
    'Parallel Weight Smash',
    'drum bus',
    'hip-hop',
    'heavy',
    [MIX],
    bus(-34, 'ten', 0.1, 'fastest', {
      makeup: 14,
      mix: 30,
      low_colour: 1,
    }),
  ),
  b(
    'Mastering Analogue Body',
    'mastering',
    'rock',
    'warm',
    [RMS],
    mastering(-28, 3, 4, 30, 600, {
      makeup: 3,
      analogue: 1,
      low_colour: 1,
    }),
  ),
  b(
    'Mastering Analogue Air',
    'mastering',
    'pop',
    'bright',
    [RMS],
    mastering(-28, 3, 4, 30, 600, {
      makeup: 3,
      analogue: 1,
      high_colour: 1,
    }),
  ),

  b(
    'Drums Two To One Slow Weight',
    'drum bus',
    'soul',
    'heavy',
    [THRESHOLD],
    bus(-28, 'two', 30, 'slow', {
      makeup: 2,
      low_colour: 1,
    }),
  ),
  b(
    'Drums Four To One Fastest Air',
    'drum bus',
    'edm',
    'crisp',
    [THRESHOLD],
    bus(-27, 'four', 0.1, 'fastest', {
      makeup: 4,
      analogue: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Mix Ten To One Auto Colour',
    'mix bus',
    'rock',
    'coloured',
    [THRESHOLD],
    bus(-26, 'ten', 10, 'auto', {
      makeup: 5,
      analogue: 1,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
  b(
    'Mix Two To One Fastest',
    'mix bus',
    'house',
    'tight',
    [THRESHOLD],
    bus(-28, 'two', 0.1, 'fastest', { makeup: 2 }),
  ),
  b(
    'Mix Four To One Medium Air',
    'mix bus',
    'pop',
    'bright',
    [THRESHOLD],
    bus(-27, 'four', 3, 'medium', {
      makeup: 3,
      high_colour: 1,
    }),
  ),
  b(
    'Sides Four To One Weight',
    'mid/side',
    'indie',
    'wide',
    [THRESHOLD],
    bus(-32, 'four', 10, 'medium', {
      target: TARGET.side,
      makeup: 1,
      low_colour: 1,
    }),
  ),
  b(
    'Parallel Mix Air And Weight',
    'mix bus',
    'pop',
    'lifted',
    [MIX],
    bus(-32, 'ten', 0.3, 'fast', {
      makeup: 11,
      mix: 35,
      low_colour: 1,
      high_colour: 1,
    }),
  ),
];

export default {
  device: 'bus_compressor',
  category: 'mix',
  note: "Wavelyne Bus Compressor's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -18, max: 18 },
  presets,
};

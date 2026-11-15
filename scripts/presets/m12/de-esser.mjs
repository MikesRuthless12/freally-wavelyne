/**
 * ⛔ **Wavelyne De-Esser's factory library** — 9 presets, the count of its primary reference's
 * (TASK-602's register). Composed by the voice and the job: a natural lead, a bright voice, a
 * deep one, a hard rapped "s", the whole band ducked, the air band alone, the cleanest
 * (lookahead, linear-phase split, oversampled), a stack of backing vocals, and a spoken voice —
 * on the voice detection (each "s" known by the vowels around it, design-around D4) where a
 * single voice is sung, on the level where it is not.
 *
 * ⚠ It has no output control, and needs none: taking the s's down moves a voice's loudness by
 * well under a decibel.
 */

import { knob, row } from './row.mjs';

const MODE = { split: 0, wide: 1, highs: 2 };
const DETECTION = { level: 0, voice: 1 };

const THRESHOLD = knob('Threshold', 'threshold');
const RANGE = knob('Range', 'range');
const FREQUENCY = knob('Frequency', 'frequency');
const SENSE = knob('Voice Sense', 'shape_sense');
const MIX = knob('Mix', 'mix');

const d = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  d('Lead Vocal Natural S', 'vocal', 'pop', 'natural', [THRESHOLD, RANGE], {
    detection: DETECTION.voice,
    threshold: -30,
    range: 8,
    frequency: 6_500,
    width: 1.5,
  }),
  d('Bright Voice Hiss Tamed', 'vocal', 'r&b', 'smooth', [THRESHOLD, FREQUENCY], {
    detection: DETECTION.voice,
    threshold: -34,
    range: 10,
    frequency: 8_000,
    width: 1.2,
    shape_sense: 75,
  }),
  d('Deep Voice Sh Softened', 'vocal', 'soul', 'warm', [THRESHOLD, FREQUENCY], {
    detection: DETECTION.voice,
    threshold: -32,
    range: 8,
    frequency: 4_500,
    width: 1.8,
  }),
  d('Rap Vocal Hard S', 'vocal', 'hip-hop', 'controlled', [THRESHOLD, RANGE], {
    detection: DETECTION.level,
    threshold: -38,
    range: 14,
    frequency: 6_000,
    width: 1.4,
    attack: 0.5,
    release: 40,
  }),
  d('Whole Voice Ducked', 'vocal', 'folk', 'gentle', [THRESHOLD, RANGE], {
    detection: DETECTION.voice,
    mode: MODE.wide,
    threshold: -32,
    range: 6,
    frequency: 6_500,
  }),
  d('Air Band Tamer', 'vocal', 'pop', 'silky', [FREQUENCY, RANGE], {
    detection: DETECTION.level,
    mode: MODE.highs,
    detect_shape: 1,
    threshold: -42,
    range: 7,
    frequency: 10_000,
    release: 90,
  }),
  d('Clean Lookahead Split', 'vocal', 'jazz', 'transparent', [THRESHOLD, SENSE], {
    detection: DETECTION.voice,
    threshold: -30,
    range: 9,
    frequency: 7_000,
    lookahead: 5,
    split_phase: 1,
    oversampling: 1,
  }),
  d('Backing Stack Heavy', 'backing vocals', 'pop', 'tucked', [THRESHOLD, RANGE], {
    detection: DETECTION.level,
    threshold: -42,
    range: 16,
    frequency: 7_000,
    width: 2.2,
    release: 80,
  }),
  d('Spoken Voice Gentle Esses', 'spoken voice', 'podcast', 'gentle', [RANGE, MIX], {
    detection: DETECTION.voice,
    threshold: -28,
    range: 5,
    frequency: 5_500,
    width: 1.6,
    full_band: 30,
    release: 100,
  }),
];

export default {
  device: 'de_esser',
  category: 'vocal',
  note: "Wavelyne De-Esser's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: null,
  presets,
};

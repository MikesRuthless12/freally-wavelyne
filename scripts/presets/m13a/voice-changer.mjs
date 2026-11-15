/**
 * ⛔ **Wavelyne Voice Changer's factory library** — its primary reference's count, 12 (the
 * register's `alterboy` row, counted). Four families: **pitch up**, **pitch down**, **formant
 * character** (the throat made smaller or larger, alone or with the pitch, or both moved together
 * as a sample sped up or slowed down), and the **hard-tuned and robot** voices (Snap to Scale and
 * Monotone). Rendered through the vocal phrase, a sung line in A minor.
 *
 * ⚠ Choice controls are set by their index: mode Shift 0, Snap to Scale 1, Monotone 2; formant
 * link Off 0, On 1; root C 0 … A 9 … B 11; scale Major 0, Natural Minor 1, Harmonic Minor 2,
 * Dorian 3, Phrygian 4, Major Pentatonic 5, Minor Pentatonic 6, Chromatic 7. Monotone's note is
 * the C an octave above middle C moved by Pitch.
 */

import { knob, row } from './row.mjs';

const PITCH = knob('Pitch', 'pitch');
const FORMANT = knob('Formant', 'formant');
const DRIVE = knob('Drive', 'drive');
const MIX = knob('Mix', 'mix');
const OUT = knob('Output', 'output');

export default {
  device: 'voice_changer',
  category: 'vocal',
  count: 12,
  note: "Wavelyne Voice Changer's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: [
    // ── Pitch up and down, the throat kept ──────────────────────────────────────────────
    row('Octave Up Clean', ['pitch up', 'vocal'], 'pop', 'bright', [PITCH, FORMANT, MIX], {
      pitch: 12,
    }),
    row('Octave Down Deep', ['pitch down', 'vocal'], 'hip-hop', 'dark', [PITCH, FORMANT, MIX], {
      pitch: -12,
    }),
    row('Fifth Up Harmony', ['pitch up', 'harmony'], 'pop', 'layered', [PITCH, MIX], {
      pitch: 7,
      mix: 50,
    }),
    row('Fourth Down Double', ['pitch down', 'harmony'], 'soul', 'thick', [PITCH, MIX], {
      pitch: -5,
      mix: 45,
    }),
    // ── Formant character ───────────────────────────────────────────────────────────────
    row('Little Voice', ['formant', 'vocal'], 'pop', 'small', [PITCH, FORMANT, MIX], {
      pitch: 6,
      formant: 4,
    }),
    row('Giant Voice', ['formant', 'vocal'], 'cinematic', 'huge', [PITCH, FORMANT, MIX], {
      pitch: -7,
      formant: -5,
    }),
    row('Throat Smaller', ['formant', 'vocal'], 'r&b', 'airy', [FORMANT, MIX], { formant: 3.5 }),
    row('Throat Larger', ['formant', 'vocal'], 'r&b', 'chesty', [FORMANT, MIX], { formant: -3.5 }),
    row('Sped Up Sample', ['formant', 'sample'], 'hip-hop', 'sped up', [PITCH, MIX], {
      pitch: 4,
      formant_link: 1,
    }),
    // ── Hard-tuned and robot ────────────────────────────────────────────────────────────
    row('Hard Snap A Minor', ['snap', 'vocal'], 'trap', 'hard-tuned', [PITCH, MIX], {
      mode: 1,
      root: 9,
      scale: 1,
    }),
    row('Robot One Note', ['robot', 'vocal'], 'electronic', 'robotic', [PITCH, DRIVE, MIX], {
      mode: 2,
      pitch: -15,
      drive: 20,
    }),
    row(
      'Robot Low Growl',
      ['robot', 'vocal'],
      'industrial',
      'gritty',
      [PITCH, FORMANT, DRIVE, OUT],
      {
        mode: 2,
        pitch: -24,
        formant: -3,
        drive: 60,
      },
    ),
  ],
};

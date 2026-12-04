/**
 * ⛔ **Wavelyne Drive's factory library** — its primary reference's count, 47 (the register's
 * `decapitator` row, counted from the maker's own preset archive: 46 in six folders and a
 * default). The secondary reference (`sausage`) publishes no count.
 *
 * Composed by circuit and by the source it is put on, the way a drive is reached for:
 *
 * - **The transistor pair** — the device as it always was — at each diode's own knee (silicon,
 *   germanium, LED, none), its crossover dead band and its starved supply;
 * - **the valve tape-machine preamp**, **the console iron**, **the germanium channel**, **the
 *   warm valve** (a triode, even harmonics) and **the edge valve** (a pentode, odd ones), each on
 *   drums, bass, a voice, keys, a guitar and a mix;
 * - **the fatten**, a compressor at moderate settings and a heavy distortion at the top;
 * - **filtered drives** — a telephone, a radio, a bass whose top alone is driven — where the low
 *   and high cuts (now before and after the drive) shape what distorts.
 *
 * Each is heard through the source its job is for.
 *
 * ⛔ **Taken out, heard by the gate as another** (49 were composed; `HEARD_AS_COPIES` below):
 * the library is at its count without them, so neither was recomposed.
 *
 * ⚠ Choice controls are set by their index: diode Silicon 0, Germanium 1, LED 2, None 3;
 * oversampling 4× 0, 8× 1, 16× 2; circuit Transistor Pair 0, Valve Preamp 1, Console Iron 2,
 * Germanium Channel 3, Valve Warm 4, Valve Edge 5, Fatten 6; boost, low bump, steep and auto gain
 * Off 0, On 1. ⚠ The diode and the crossover act on the transistor pair only.
 */

import { without } from '../m13b/row.mjs';

import { knob, row } from './row.mjs';

const DRIVE = knob('Drive', 'drive');
const TONE = knob('Tone', 'tilt');
const MIX = knob('Mix', 'mix');
const LOW_CUT = knob('Low Cut', 'low_cut');
const HIGH_CUT = knob('High Cut', 'high_cut');
const SAG = knob('Sag', 'sag');
const BIAS = knob('Bias', 'bias');
const DEAD = knob('Crossover', 'crossover');

/** ⛔ The device's controls and their ranges (`registry.rs`, `DRIVE_PARAMS`). */
const CONTROLS = new Map([
  ['drive', [-12, 36]],
  ['bias', [-1, 1]],
  ['diode', [0, 3]],
  ['crossover', [0, 100]],
  ['sag', [0, 100]],
  ['tilt', [-12, 12]],
  ['low_cut', [20, 1000]],
  ['oversample', [0, 2]],
  ['mix', [0, 100]],
  ['output', [-24, 12]],
  ['circuit', [0, 6]],
  ['boost', [0, 1]],
  ['low_bump', [0, 1]],
  ['high_cut', [1000, 20000]],
  ['steep', [0, 1]],
  ['auto_gain', [0, 1]],
]);

/** The circuits, by the selector's position. */
const PAIR = 0;
const PREAMP = 1;
const IRON = 2;
const GERMANIUM = 3;
const WARM = 4;
const EDGE = 5;
const FATTEN = 6;

/**
 * ⛔ **Heard by the gate as another, taken out** — each with the preset it rendered as
 * (`[name, heard as]`).
 */
const HEARD_AS_COPIES = [
  // The fatten's compressor evens out what goes in, so on the mix the source barely shows.
  ['Fatten Bass Thick', 'Fatten Drum Bus'],
  // The same circuit, drive and tilt on the mix, whichever source it was written for.
  ['Germanium Channel Bass Mids', 'Germanium Channel Snare Bite'],
];

export default {
  device: 'drive',
  category: 'mix',
  count: 47,
  controls: CONTROLS,
  dry: { mix: 0 },
  note: "Wavelyne Drive's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: without(
    [
      // ── The transistor pair, at each diode's knee ─────────────────────────────────────────────
      row(
        'Silicon Clip Drum Bus',
        'drums',
        ['drums', 'drum bus'],
        ['rock', 'hip-hop'],
        'clipped',
        [DRIVE, TONE, MIX],
        {
          circuit: PAIR,
          diode: 0,
          drive: 16,
          mix: 75,
        },
      ),
      row(
        'Germanium Soft Bass Drive',
        'bass',
        ['bass', 'bass guitar'],
        ['funk', 'soul'],
        'soft',
        [DRIVE, TONE, MIX],
        {
          circuit: PAIR,
          diode: 1,
          drive: 12,
          tilt: -2,
        },
      ),
      row(
        'LED Hard Edge Guitar',
        'guitar',
        ['guitar', 'electric guitar'],
        ['rock', 'punk'],
        'aggressive',
        [DRIVE, TONE, SAG],
        {
          circuit: PAIR,
          diode: 2,
          drive: 24,
          tilt: 2,
          low_cut: 90,
          output: -12,
        },
      ),
      row(
        'Crossover Gate Grit',
        'drums',
        ['drums', 'fx'],
        ['industrial', 'electronic'],
        ['gated', 'broken'],
        [DEAD, DRIVE, MIX],
        {
          circuit: PAIR,
          diode: 3,
          crossover: 85,
          drive: 10,
          mix: 60,
        },
      ),
      row(
        'Starved Supply Synth',
        'keys',
        ['synth', 'lead'],
        ['electronic', 'synthwave'],
        'sputtering',
        [SAG, DRIVE, MIX],
        {
          circuit: PAIR,
          diode: 0,
          sag: 95,
          drive: 20,
          bias: 0.3,
        },
      ),
      row(
        'Transistor Fuzz Lead',
        'guitar',
        ['guitar', 'lead'],
        ['garage', 'rock'],
        'fuzzy',
        [DRIVE, BIAS, HIGH_CUT],
        {
          circuit: PAIR,
          diode: 1,
          drive: 32,
          bias: 0.5,
          high_cut: 7000,
        },
      ),
      row(
        'Germanium Vocal Fur',
        'vocal',
        ['vocal', 'lead vocal'],
        ['indie', 'alternative'],
        'furry',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: PAIR,
          diode: 1,
          drive: 10,
          high_cut: 8000,
          low_cut: 150,
          mix: 70,
        },
      ),
      // ── The valve tape-machine preamp ─────────────────────────────────────────────────────────
      row(
        'Valve Preamp Vocal Warmth',
        'vocal',
        ['vocal', 'lead vocal'],
        ['pop', 'soul'],
        'warm',
        [DRIVE, TONE, MIX],
        {
          circuit: PREAMP,
          drive: 9,
          mix: 65,
          low_cut: 80,
        },
      ),
      row(
        'Valve Preamp Drum Smash',
        'drums',
        ['drums', 'drum bus'],
        ['hip-hop', 'rock'],
        'smashed',
        [DRIVE, TONE, MIX],
        {
          circuit: PREAMP,
          drive: 24,
          tilt: 1,
          mix: 45,
        },
      ),
      row(
        'Valve Preamp Bass Fur',
        'bass',
        ['bass', 'bass guitar'],
        ['rock', 'indie'],
        'furry',
        [DRIVE, LOW_CUT, MIX],
        {
          circuit: PREAMP,
          drive: 16,
          low_cut: 45,
          tilt: 2,
        },
      ),
      row(
        'Valve Preamp Keys Haze',
        'keys',
        ['keys', 'electric piano'],
        ['lo-fi', 'soul'],
        'hazy',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: PREAMP,
          drive: 18,
          high_cut: 5500,
          tilt: -3,
        },
      ),
      row(
        'Valve Preamp Boosted Lead',
        'guitar',
        ['guitar', 'lead'],
        ['blues', 'rock'],
        'singing',
        [DRIVE, TONE, HIGH_CUT],
        {
          circuit: PREAMP,
          boost: 1,
          drive: 6,
          high_cut: 8000,
          low_cut: 100,
        },
      ),
      row(
        'Valve Preamp Mix Push',
        'mix',
        ['mix bus', 'bus'],
        ['pop', 'rock'],
        'pushed',
        [DRIVE, MIX, TONE],
        {
          circuit: PREAMP,
          drive: 8,
          mix: 35,
        },
      ),
      // ── The console iron ──────────────────────────────────────────────────────────────────────
      row(
        'Console Iron Drum Bus',
        'drums',
        ['drums', 'drum bus'],
        ['rock', 'funk'],
        'thick',
        [DRIVE, TONE, MIX],
        {
          circuit: IRON,
          drive: 12,
          mix: 80,
        },
      ),
      row(
        'Console Iron Bass Weight',
        'bass',
        ['bass', 'bass guitar'],
        ['soul', 'r&b'],
        'weighty',
        [DRIVE, LOW_CUT, MIX],
        {
          circuit: IRON,
          drive: 13,
          low_cut: 38,
          low_bump: 1,
        },
      ),
      row(
        'Console Iron Mix Bus',
        'mix',
        ['mix bus', 'bus'],
        ['pop', 'hip-hop'],
        'glued',
        [DRIVE, TONE, MIX],
        {
          circuit: IRON,
          drive: 7,
          tilt: 0.5,
        },
      ),
      row(
        'Console Iron Vocal Body',
        'vocal',
        ['vocal', 'lead vocal'],
        ['rock', 'country'],
        'full',
        [DRIVE, TONE, MIX],
        {
          circuit: IRON,
          drive: 11,
          tilt: -2,
          low_cut: 110,
        },
      ),
      row(
        'Console Iron Kick Weight',
        'drums',
        ['drums', 'kick'],
        ['hip-hop', 'trap'],
        'heavy',
        [DRIVE, LOW_CUT, TONE],
        {
          circuit: IRON,
          drive: 15,
          low_cut: 42,
          low_bump: 1,
          tilt: -4,
        },
      ),
      row(
        'Console Iron Piano Grain',
        'keys',
        ['keys', 'piano'],
        ['jazz', 'soul'],
        'grainy',
        [DRIVE, TONE, MIX],
        {
          circuit: IRON,
          drive: 16,
          tilt: -1,
          mix: 55,
        },
      ),
      // ── The germanium channel ─────────────────────────────────────────────────────────────────
      row(
        'Germanium Channel Snare Bite',
        'drums',
        ['drums', 'snare'],
        ['rock', 'indie'],
        'biting',
        [DRIVE, TONE, MIX],
        {
          circuit: GERMANIUM,
          drive: 18,
          tilt: 3,
          mix: 70,
        },
      ),
      row(
        'Germanium Channel Vocal Grit',
        'vocal',
        ['vocal', 'lead vocal'],
        ['rock', 'alternative'],
        'gritty',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: GERMANIUM,
          drive: 16,
          high_cut: 9000,
          low_cut: 120,
        },
      ),
      row(
        'Germanium Channel Guitar Crunch',
        'guitar',
        ['guitar', 'electric guitar'],
        ['rock', 'blues'],
        'crunchy',
        [DRIVE, TONE, LOW_CUT],
        {
          circuit: GERMANIUM,
          drive: 24,
          low_cut: 110,
          tilt: 1,
        },
      ),
      row(
        'Germanium Channel Keys Bark',
        'keys',
        ['keys', 'organ'],
        ['rock', 'gospel'],
        'barking',
        [DRIVE, TONE, MIX],
        {
          circuit: GERMANIUM,
          drive: 20,
          tilt: 2.5,
        },
      ),
      row(
        'Germanium Channel Bass Mids',
        'bass',
        ['bass', 'bass guitar'],
        ['rock', 'punk'],
        'midrange',
        [DRIVE, TONE, MIX],
        {
          circuit: GERMANIUM,
          drive: 20,
          tilt: 5,
          mix: 65,
        },
      ),
      // ── The warm valve: a triode, even harmonics ──────────────────────────────────────────────
      row(
        'Warm Valve Vocal Glow',
        'vocal',
        ['vocal', 'lead vocal'],
        ['soul', 'r&b'],
        'glowing',
        [DRIVE, BIAS, MIX],
        {
          circuit: WARM,
          drive: 12,
          bias: 0.2,
          mix: 60,
        },
      ),
      row(
        'Warm Valve Bass Round',
        'bass',
        ['bass', 'synth bass'],
        ['hip-hop', 'r&b'],
        'round',
        [DRIVE, BIAS, TONE],
        {
          circuit: WARM,
          drive: 16,
          tilt: -2,
        },
      ),
      row(
        'Warm Valve Drum Room',
        'drums',
        ['drums', 'room'],
        ['rock', 'indie'],
        'roomy',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: WARM,
          drive: 22,
          high_cut: 6500,
          sag: 55,
        },
      ),
      row(
        'Warm Valve Keys Bloom',
        'keys',
        ['keys', 'piano'],
        ['pop', 'ballad'],
        'bloomy',
        [DRIVE, BIAS, TONE],
        {
          circuit: WARM,
          drive: 14,
          tilt: -2.5,
          bias: 0.25,
        },
      ),
      row(
        'Warm Valve Mix Glow',
        'mix',
        ['mix bus', 'bus'],
        ['soul', 'pop'],
        'warm',
        [DRIVE, MIX, BIAS],
        {
          circuit: WARM,
          drive: 10,
          mix: 50,
        },
      ),
      // ── The edge valve: a pentode, odd harmonics ──────────────────────────────────────────────
      row(
        'Edge Valve Guitar Crunch',
        'guitar',
        ['guitar', 'electric guitar'],
        ['rock', 'indie'],
        'crunchy',
        [DRIVE, TONE, LOW_CUT],
        {
          circuit: EDGE,
          drive: 14,
          low_cut: 90,
        },
      ),
      row(
        'Edge Valve Lead Boost',
        'guitar',
        ['guitar', 'lead'],
        ['rock', 'metal'],
        'searing',
        [DRIVE, HIGH_CUT, TONE],
        {
          circuit: EDGE,
          boost: 1,
          drive: 4,
          high_cut: 6000,
          steep: 1,
          low_cut: 120,
        },
      ),
      row(
        'Edge Valve Vocal Attitude',
        'vocal',
        ['vocal', 'lead vocal'],
        ['rock', 'punk'],
        'attitude',
        [DRIVE, TONE, MIX],
        {
          circuit: EDGE,
          drive: 16,
          tilt: 2,
          mix: 40,
        },
      ),
      row(
        'Edge Valve Snare Snap',
        'drums',
        ['drums', 'snare'],
        ['pop', 'rock'],
        'snappy',
        [DRIVE, TONE, MIX],
        {
          circuit: EDGE,
          drive: 20,
          low_cut: 160,
          mix: 50,
        },
      ),
      row(
        'Edge Valve Synth Bite',
        'keys',
        ['synth', 'lead'],
        ['edm', 'electro'],
        'biting',
        [DRIVE, TONE, HIGH_CUT],
        {
          circuit: EDGE,
          drive: 18,
          tilt: 3,
          high_cut: 11000,
        },
      ),
      // ── The fatten ────────────────────────────────────────────────────────────────────────────
      row(
        'Fatten Drum Bus',
        'drums',
        ['drums', 'drum bus'],
        ['edm', 'hip-hop'],
        'fat',
        [DRIVE, TONE, MIX],
        {
          circuit: FATTEN,
          drive: 12,
        },
      ),
      row(
        'Fatten Bass Thick',
        'bass',
        ['bass', 'synth bass'],
        ['edm', 'dubstep'],
        'thick',
        [DRIVE, TONE, MIX],
        {
          circuit: FATTEN,
          drive: 16,
          tilt: 1.5,
        },
      ),
      row(
        'Fatten Mix Loud',
        'mix',
        ['mix bus', 'bus'],
        ['edm', 'pop'],
        'loud',
        [DRIVE, MIX, TONE],
        {
          circuit: FATTEN,
          drive: 6,
          mix: 70,
        },
      ),
      row(
        'Fatten Full Destruction',
        'drums',
        ['drums', 'fx'],
        ['industrial', 'hardstyle'],
        'destroyed',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: FATTEN,
          boost: 1,
          drive: 12,
          high_cut: 9000,
        },
      ),
      row(
        'Fatten Vocal Dense',
        'vocal',
        ['vocal', 'rap vocal'],
        ['hip-hop', 'trap'],
        'dense',
        [DRIVE, MIX, TONE],
        {
          circuit: FATTEN,
          drive: 10,
          mix: 50,
          low_cut: 100,
        },
      ),
      row(
        'Fatten Synth Wall',
        'keys',
        ['synth', 'pad'],
        ['edm', 'trance'],
        'wall',
        [DRIVE, TONE, MIX],
        {
          circuit: FATTEN,
          drive: 22,
          tilt: -1,
        },
      ),
      // ── Filtered drives: the cuts decide what distorts ────────────────────────────────────────
      row(
        'Telephone Squeeze',
        'vocal',
        ['vocal', 'fx'],
        ['hip-hop', 'alternative'],
        'telephone',
        [DRIVE, LOW_CUT, HIGH_CUT],
        {
          circuit: GERMANIUM,
          drive: 20,
          low_cut: 650,
          high_cut: 3400,
          steep: 1,
        },
      ),
      row(
        'Old Radio Drive',
        'mix',
        ['mix bus', 'fx'],
        ['lo-fi', 'jazz'],
        'vintage',
        [DRIVE, LOW_CUT, HIGH_CUT],
        {
          circuit: PAIR,
          diode: 1,
          drive: 14,
          low_cut: 320,
          high_cut: 4500,
          steep: 1,
        },
      ),
      row(
        'Bass Top Only Grit',
        'bass',
        ['bass', 'bass guitar'],
        ['rock', 'metal'],
        'growling',
        [DRIVE, LOW_CUT, MIX],
        {
          circuit: EDGE,
          drive: 22,
          low_cut: 260,
          mix: 50,
        },
      ),
      row(
        'Dark Tape Push',
        'mix',
        ['mix bus', 'lo-fi'],
        ['lo-fi', 'hip-hop'],
        'dark',
        [DRIVE, HIGH_CUT, MIX],
        {
          circuit: PREAMP,
          drive: 12,
          high_cut: 4800,
          tilt: -2,
        },
      ),
      row(
        'Boosted Iron Rhythm',
        'guitar',
        ['guitar', 'rhythm guitar'],
        ['rock', 'stoner'],
        'heavy',
        [DRIVE, TONE, LOW_CUT],
        {
          circuit: IRON,
          boost: 1,
          drive: 10,
          low_cut: 80,
          tilt: -1,
          output: -12,
        },
      ),
      row(
        'Kick Drive And Bump',
        'drums',
        ['drums', 'kick'],
        ['techno', 'house'],
        'driven',
        [DRIVE, LOW_CUT, MIX],
        {
          circuit: PAIR,
          diode: 0,
          drive: 12,
          low_cut: 55,
          low_bump: 1,
          high_cut: 8000,
        },
      ),
      row(
        'Bright Cymbal Sizzle',
        'drums',
        ['drums', 'overheads'],
        ['indie', 'rock'],
        'sizzling',
        [DRIVE, TONE, MIX],
        {
          circuit: EDGE,
          drive: 14,
          tilt: 8,
          low_cut: 400,
          mix: 40,
        },
      ),
      row(
        'Parallel Drum Crush',
        'drums',
        ['drums', 'drum bus'],
        ['hip-hop', 'funk'],
        'parallel',
        [DRIVE, MIX, HIGH_CUT],
        {
          circuit: FATTEN,
          boost: 1,
          drive: 20,
          mix: 30,
          high_cut: 12000,
        },
      ),
      row(
        'Matched Valve Sweep',
        'mix',
        ['mix bus', 'bus'],
        ['any', 'pop'],
        'matched',
        [DRIVE, MIX, TONE],
        {
          circuit: WARM,
          drive: 18,
          auto_gain: 1,
          mix: 70,
        },
      ),
    ],
    HEARD_AS_COPIES,
  ),
};

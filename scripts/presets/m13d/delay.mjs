/**
 * ⛔ **Wavelyne Delay's factory library** — its primary reference's count, 117 (the register's
 * `timeless` row, counted from the maker's own factory archive; the secondary references,
 * `h-series`, `valhalla-rpd`, `ni-fx` and `eventide`, set no bar).
 *
 * Composed for the jobs a clean, tempo-synced delay has, each heard through the phrase it is for
 * (`phrase`), on every part of the device:
 *
 * - **slapbacks** and **synced echoes** for the voice, the guitar, keys, synths and drums: two
 *   lines in stereo, mid and side or mono, offset, ping-ponged, crossed and fed in series;
 * - **long echoes** and **echoes into a space** (the diffusers, the smear);
 * - **the six filters in the feedback**: resonant low-, high- and band-pass in their styles,
 *   bells, shelves and notches, in series, in parallel (a vowel) or a line each, swept by the
 *   matrix's LFOs, a follower or an envelope;
 * - **the modulation matrix**: chorused, vibrato and wobbling repeats, an echo that blooms when
 *   the input stops, a pan and a width that move, and macros that move several knobs at once;
 * - **the taps**: up to sixty-four, spread, tapered, chopped, smeared and toned, and patterns of
 *   our own drawn in them — carried as the device's state (`delayState`), as are drawn LFO steps;
 * - **pitch in the loop** (rising and falling spirals, a fifth, mirrored lines), **drive and
 *   lo-fi**, and **the dynamics** (pumping and gated echoes).
 *
 * ⚠ Output is the whole output's level, after the mix, so every preset is matched to its phrase's
 * dry loudness (Phase M13a's `leveled`, half a unit either side).
 *
 * ⚠ A synced LFO in the Free mode is locked to the transport's position, and the gate's renderer
 * rolls the transport without moving it (`crate::testing::render_stereo`), so it would stand still
 * there: every LFO here runs at a rate in hertz, which the gate hears as a user does.
 *
 * ⚠ Choice controls are set by their index. Sync, Line 2 Sync, Chop Sync: Free 0, 1/16 1, 1/8T 2,
 * 1/8 3, 1/4T 4, 1/4 5, 1/2 6, 1/1 7, 1/64T 8, 1/64 9, 1/32T 10, 1/64D 11, 1/32 12, 1/16T 13,
 * 1/32D 14, 1/16D 15, 1/8D 16, 1/2T 17, 1/4D 18, 1/2D 19. Channels: Stereo 0, Mid/Side 1, Mono 2.
 * Feedback Routing: Own 0, Crossed 1, Mixed 2, Mixed Stable 3, Series 4, Ping-Pong Left 5,
 * Ping-Pong Right 6. Polarity: Normal 0, Line 1 Inverted 1, Line 2 Inverted 2, Both 3. Filter
 * Placement: Echoes 0, Feedback Only 1. Filter Routing: Serial 0, Parallel 1, Per Channel 2.
 * Filter Type: Off 0, Low Pass 1, High Pass 2, Band Pass 3, Bell 4, Low Shelf 5, High Shelf 6,
 * Notch 7. Filter Style: Clean 0, Smooth 1, Warm 2, Sharp 3, Hollow 4, Thick 5, Gritty 6,
 * Biting 7, Round 8, Scream 9, Glass 10. Slope: 6 0, 12 1, 24 2. Pitch Placement: Loop 0,
 * After 1. Chop Shape: Triangle 0, Saw 1, Ramp 2, Square 3, Random 4, Swell 5, Gate 6. Tap
 * Feedback: Last Tap 0, All Taps 1. Matrix sources: LFO 1–4 are 1–4, Envelope 1–2 5–6,
 * Follower 1–2 7–8, MIDI 1–2 9–10, Macro 1–6 11–16. Switches Off 0, On 1.
 */

import { DELAY, DELAY_TARGETS } from './controls.mjs';
import { delayState, knob, row, without } from './row.mjs';

const MIX = knob('Mix', 'mix');
const FEEDBACK = knob('Feedback', 'feedback');
const TIME = knob('Time', 'time');
const HIGH = knob('High Cut', 'high_cut');
const LOW = knob('Low Cut', 'low_cut');
const DUCK = knob('Duck', 'duck');
const DIFFUSE = knob('Diffusion', 'diffusion');
const WIDTH = knob('Width', 'width');
const OFFSET = knob('Time Offset', 'time_offset');
const SWING = knob('Sync Offset', 'sync_offset');
const CUTOFF = knob('Filter', 'filter1_cutoff');
const RESO = knob('Resonance', 'filter1_q');
const DRIVE = knob('Drive', 'drive');
const LOFI = knob('Lo-Fi', 'lo_fi');
const PITCH = knob('Pitch', 'pitch');
const DYNAMICS = knob('Dynamics', 'dynamics');
const TAPS = knob('Taps', 'taps');
const SPREAD = knob('Spread', 'spread');
const TAPER = knob('Taper', 'taper');
const CHOP = knob('Chop', 'chop');
const SMEAR = knob('Smear', 'smear');
const TONE = knob('Tone', 'tone');
const SIZE = knob('Size', 'diffusion_size');
const DEPTH = knob('Depth', 'mod1_amount');
const RATE = knob('Rate', 'lfo1_rate');
const MACRO1 = (label) => knob(label, 'macro1');

const S = {
  free: 0,
  n16: 1,
  n8t: 2,
  n8: 3,
  n4t: 4,
  n4: 5,
  n2: 6,
  bar: 7,
  n32: 12,
  n16t: 13,
  n16d: 15,
  n8d: 16,
  n2t: 17,
  n4d: 18,
  n2d: 19,
};
const LP = 1;
const HP = 2;
const BP = 3;
const BELL = 4;
const LOW_SHELF = 5;
const HIGH_SHELF = 6;
const NOTCH = 7;
const SOURCE = {
  lfo1: 1,
  lfo2: 2,
  lfo3: 3,
  lfo4: 4,
  env1: 5,
  env2: 6,
  follower1: 7,
  follower2: 8,
  macro1: 11,
};

/** ⛔ A filter's controls: `n` (1–6), its type, and the rest by name. */
function filter(n, type, { style = 0, cutoff, gain, q, slope, stereo } = {}) {
  const at = (field) => `filter${n}_${field}`;
  return {
    [at('type')]: type,
    ...(style ? { [at('style')]: style } : {}),
    ...(cutoff !== undefined ? { [at('cutoff')]: cutoff } : {}),
    ...(gain !== undefined ? { [at('gain')]: gain } : {}),
    ...(q !== undefined ? { [at('q')]: q } : {}),
    ...(slope !== undefined ? { [at('slope')]: slope } : {}),
    ...(stereo !== undefined ? { [at('stereo')]: stereo } : {}),
  };
}

/** ⛔ A matrix slot: `n` (1–50) from `source` onto the target named `target`, by `amount` %. */
function slot(n, source, target, amount) {
  const index = DELAY_TARGETS.indexOf(target);
  if (index < 0) throw new Error(`the Delay has no target ${target}`);
  return {
    [`mod${n}_source`]: SOURCE[source],
    [`mod${n}_target`]: index,
    [`mod${n}_amount`]: amount,
  };
}

/** ⛔ LFO `n` free-running at `hz` (never synced in the Free mode: see the note above). */
function lfo(n, hz, { smooth, curve, phase, steps } = {}) {
  return {
    [`lfo${n}_rate`]: hz,
    ...(smooth !== undefined ? { [`lfo${n}_smooth`]: smooth } : {}),
    ...(curve !== undefined ? { [`lfo${n}_curve`]: curve } : {}),
    ...(phase !== undefined ? { [`lfo${n}_phase`]: phase } : {}),
    ...(steps !== undefined ? { [`lfo${n}_steps`]: steps } : {}),
  };
}

/**
 * A preset; `phrase` its job's source (none: the library's, or the drum phrase for a preset whose
 * type is drums), `state` its drawn data.
 */
const d = (name, kind, genre, character, macros, set, phrase = null, state = null) =>
  row(name, kind, genre, character, macros, set, {
    phrase: phrase ?? ([kind].flat().includes('drums') ? 'drums' : null),
    state,
  });

// ── Slapbacks ───────────────────────────────────────────────────────────────────────────────
const SLAPS = [
  d(
    'Clean Vocal Slap',
    ['slapback', 'vocal'],
    ['rock', 'country'],
    'clean',
    [MIX, TIME, HIGH],
    { time: 85, feedback: 0, mix: 22, low_cut: 200, high_cut: 9000 },
    'vocal',
  ),
  d(
    'Rockabilly Slap',
    ['slapback', 'guitar'],
    ['rockabilly', 'country'],
    'driven',
    [MIX, TIME, DRIVE],
    { time: 120, feedback: 18, mix: 30, high_cut: 5000, drive: 6 },
    'guitar',
  ),
  d(
    'Wide Slap Double',
    ['double', 'vocal'],
    ['pop', 'indie'],
    'wide',
    [MIX, OFFSET, TIME],
    { time: 24, time_offset: 160, feedback: 0, mix: 32, low_cut: 150, high_cut: 12000 },
    'vocal',
  ),
  d(
    'Snare Slap Room',
    ['slapback', 'drums'],
    ['rock', 'indie'],
    'roomy',
    [MIX, TIME, DIFFUSE],
    { time: 62, feedback: 12, mix: 24, low_cut: 300, diffusion: 30 },
    'drums',
  ),
  d(
    'Mono Guitar Slap',
    ['slapback', 'guitar'],
    ['blues', 'rock'],
    'focused',
    [MIX, TIME, FEEDBACK],
    { channels: 2, time: 105, feedback: 10, mix: 28, low_cut: 150, high_cut: 6000 },
    'guitar',
  ),
  d(
    'Dark Keys Slap',
    ['slapback', 'keys'],
    ['soul', 'gospel'],
    'dark',
    [MIX, TIME, HIGH],
    { time: 110, feedback: 15, mix: 30, high_cut: 2400 },
    'keys',
  ),
  d(
    'Bright Synth Slap',
    ['slapback', 'synth'],
    ['synthpop', 'edm'],
    'bright',
    [MIX, TIME, LOW],
    { time: 90, feedback: 10, mix: 28, low_cut: 700, high_cut: 16000 },
    'stereo',
  ),
  d('Lo Fi Drum Slap', ['slapback', 'drums'], ['lo-fi', 'boom bap'], 'crunchy', [MIX, LOFI, TIME], {
    time: 75,
    feedback: 15,
    mix: 26,
    lo_fi: 45,
    high_cut: 6000,
  }),
  d(
    'Rap Vocal Slap',
    ['slapback', 'vocal'],
    ['hip-hop', 'trap'],
    'tight',
    [MIX, TIME, LOW],
    { time: 60, feedback: 0, mix: 18, low_cut: 500, high_cut: 7000, width: 160, time_offset: 140 },
    'vocal',
  ),
];

// ── Synced echoes ───────────────────────────────────────────────────────────────────────────
const SYNCED = [
  d(
    'Quarter Vocal Echo',
    ['quarter', 'vocal'],
    ['pop', 'rock'],
    'clean',
    [MIX, FEEDBACK, DUCK],
    { sync: S.n4, feedback: 30, mix: 22, duck: 8, low_cut: 250, high_cut: 6000 },
    'vocal',
  ),
  d(
    'Dotted Vocal Ping Pong',
    ['dotted', 'vocal'],
    ['pop', 'edm'],
    'bouncing',
    [MIX, FEEDBACK, DUCK],
    { sync: S.n8d, routing: 5, feedback: 32, mix: 22, duck: 6, low_cut: 250, high_cut: 7000 },
    'vocal',
  ),
  d(
    'Eighth Vocal Ping Pong',
    ['ping-pong', 'vocal'],
    ['dance', 'pop'],
    'lively',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8, routing: 6, feedback: 38, mix: 20, low_cut: 300, high_cut: 5500 },
    'vocal',
  ),
  d(
    'Half Note Ducked Vocal',
    ['throw', 'vocal'],
    ['ballad', 'r&b'],
    'ducked',
    [MIX, FEEDBACK, DUCK],
    {
      sync: S.n2,
      feedback: 42,
      mix: 30,
      duck: 14,
      duck_release: 400,
      low_cut: 300,
      high_cut: 5000,
    },
    'vocal',
  ),
  d(
    'Mid Side Vocal Echo',
    ['stereo', 'vocal'],
    ['indie', 'alternative'],
    'spacious',
    [MIX, FEEDBACK, OFFSET],
    {
      channels: 1,
      sync: S.n4,
      time_offset: 150,
      feedback: 30,
      mix: 26,
      low_cut: 200,
      high_cut: 6000,
    },
    'vocal',
  ),
  d(
    'Dotted Guitar Clean',
    ['dotted', 'guitar'],
    ['rock', 'worship'],
    'clean',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8d, feedback: 45, mix: 32, low_cut: 150, high_cut: 7000 },
    'guitar',
  ),
  d(
    'Quarter And Dotted Guitar',
    ['dual', 'guitar'],
    ['rock', 'post-rock'],
    'interlocking',
    [MIX, FEEDBACK, WIDTH],
    { link: 0, sync: S.n4, sync2: S.n8d, feedback: 40, mix: 30, low_cut: 150, high_cut: 6500 },
    'guitar',
  ),
  d(
    'Triplet Guitar Echo',
    ['triplet', 'guitar'],
    ['blues', 'country'],
    'rolling',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n4t, feedback: 35, mix: 28, low_cut: 150, high_cut: 5000 },
    'guitar',
  ),
  d(
    'Guitar Ping Pong Quarters',
    ['ping-pong', 'guitar'],
    ['indie', 'pop'],
    'wide',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n4, routing: 5, feedback: 45, mix: 30, low_cut: 200, high_cut: 6000 },
    'guitar',
  ),
  d(
    'Eighth Keys Ping Pong',
    ['ping-pong', 'keys'],
    ['pop', 'soul'],
    'bouncing',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8, routing: 5, feedback: 40, mix: 26, low_cut: 200, high_cut: 7000 },
    'keys',
  ),
  d(
    'Triplet Keys Wide',
    ['triplet', 'keys'],
    ['neo-soul', 'jazz'],
    'wide',
    [MIX, FEEDBACK, OFFSET],
    { sync: S.n8t, time_offset: 150, feedback: 40, mix: 26, low_cut: 150 },
    'keys',
  ),
  d(
    'Dotted Keys Swing',
    ['dotted', 'keys'],
    ['r&b', 'gospel'],
    'swung',
    [MIX, FEEDBACK, SWING],
    { sync: S.n8d, sync_offset: 115, feedback: 35, mix: 26, low_cut: 200, high_cut: 6000 },
    'keys',
  ),
  d(
    'Sixteenth Synth Echo',
    ['sixteenths', 'synth'],
    ['trance', 'techno'],
    'driving',
    [MIX, FEEDBACK, WIDTH],
    {
      sync: S.n16,
      feedback: 55,
      mix: 26,
      width: 150,
      low_cut: 300,
      high_cut: 9000,
      time_offset: 200,
    },
    'stereo',
  ),
  d(
    'Swung Synth Eighths',
    ['swing', 'synth'],
    ['house', 'garage'],
    'swung',
    [MIX, FEEDBACK, SWING],
    { sync: S.n8, sync_offset: 133, feedback: 40, mix: 26, low_cut: 250 },
    'stereo',
  ),
  d(
    'Dotted Ping Pong Synth',
    ['ping-pong', 'synth'],
    ['edm', 'synthwave'],
    'bouncing',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8d, routing: 6, feedback: 50, mix: 28, low_cut: 250, high_cut: 9000 },
    'stereo',
  ),
  d(
    'Snare Quarter Throw',
    ['throw', 'drums'],
    ['pop', 'hip-hop'],
    'punchy',
    [MIX, FEEDBACK, LOW],
    { sync: S.n4, feedback: 35, mix: 22, low_cut: 400, high_cut: 6000 },
    'drums',
  ),
  d(
    'Hat Sixteenths Echo',
    ['sixteenths', 'drums'],
    ['house', 'techno'],
    'airy',
    [MIX, FEEDBACK, LOW],
    {
      sync: S.n16,
      feedback: 30,
      mix: 20,
      low_cut: 2000,
      high_cut: 14000,
      width: 170,
      time_offset: 150,
    },
  ),
  d('Clap Dotted Throw', ['dotted', 'drums'], ['house', 'pop'], 'wide', [MIX, FEEDBACK, HIGH], {
    sync: S.n8d,
    routing: 5,
    feedback: 40,
    mix: 24,
    low_cut: 500,
    high_cut: 7000,
  }),
  d(
    'Triplet Drum Echo',
    ['triplet', 'drums'],
    ['trap', 'drill'],
    'rolling',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8t, feedback: 30, mix: 22, low_cut: 350, high_cut: 8000 },
  ),
  d(
    'Crossed Lines Keys',
    ['crossed', 'keys'],
    ['ambient', 'jazz'],
    'crossing',
    [MIX, FEEDBACK, OFFSET],
    {
      sync: S.n4,
      time_offset: 75,
      routing: 1,
      feedback: 45,
      mix: 26,
      low_cut: 200,
      high_cut: 6000,
    },
    'keys',
  ),
  d(
    'Series Lines Guitar',
    ['series', 'guitar'],
    ['post-rock', 'ambient'],
    'cascading',
    [MIX, FEEDBACK, OFFSET],
    {
      sync: S.n8,
      time_offset: 300,
      routing: 4,
      feedback: 40,
      mix: 30,
      low_cut: 200,
      high_cut: 5500,
    },
    'guitar',
  ),
  d(
    'Mixed Lines Synth',
    ['mixed', 'synth'],
    ['electronica', 'idm'],
    'dense',
    [MIX, FEEDBACK, OFFSET],
    {
      sync: S.n8,
      time_offset: 125,
      routing: 3,
      feedback: 60,
      mix: 26,
      low_cut: 300,
      high_cut: 7000,
    },
    'stereo',
  ),
  d(
    'Unbalanced Ping Pong',
    ['ping-pong', 'synth'],
    ['pop', 'edm'],
    'lopsided',
    [MIX, FEEDBACK, knob('Feedback Balance', 'feedback_balance')],
    { sync: S.n8, routing: 5, feedback: 50, feedback_balance: -50, mix: 28, low_cut: 250 },
    'stereo',
  ),
  d(
    'Inverted Wide Echo',
    ['wide', 'mix'],
    ['ambient', 'pop'],
    'wide',
    [MIX, FEEDBACK, WIDTH],
    {
      sync: S.n8d,
      time_offset: 110,
      polarity: 2,
      feedback: 35,
      mix: 18,
      width: 180,
      low_cut: 300,
      high_cut: 7000,
    },
    'mix',
  ),
  d(
    'Cross Fed Pad',
    ['crossed', 'pad'],
    ['ambient', 'cinematic'],
    'blooming',
    [MIX, FEEDBACK, knob('Cross Feedback', 'cross_feedback')],
    {
      sync: S.n4d,
      time_offset: 133,
      cross_feedback: 45,
      feedback: 60,
      mix: 30,
      low_cut: 250,
      high_cut: 6000,
    },
    'stereo',
  ),
  d(
    'Bass Dub Echo',
    ['dub', 'bass'],
    ['dub', 'reggae'],
    'deep',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n8d, feedback: 45, mix: 24, low_cut: 60, high_cut: 1500 },
    'bass',
  ),
];

// ── Long echoes and spaces ──────────────────────────────────────────────────────────────────
const LONG = [
  d(
    'Half Bar Ambient Guitar',
    ['long', 'guitar'],
    ['ambient', 'post-rock'],
    'vast',
    [MIX, FEEDBACK, DIFFUSE],
    {
      sync: S.n2,
      time_offset: 150,
      feedback: 65,
      mix: 34,
      diffusion: 40,
      low_cut: 200,
      high_cut: 5000,
    },
    'guitar',
  ),
  d(
    'Whole Bar Drift',
    ['long', 'pad'],
    ['ambient', 'drone'],
    'drifting',
    [MIX, FEEDBACK, DIFFUSE],
    { sync: S.bar, feedback: 70, mix: 32, diffusion: 50, low_cut: 300, high_cut: 4000, width: 170 },
    'stereo',
  ),
  d(
    'Dotted Half Vocal Trail',
    ['long', 'vocal'],
    ['ballad', 'cinematic'],
    'trailing',
    [MIX, FEEDBACK, DUCK],
    { sync: S.n2d, feedback: 55, mix: 26, duck: 10, low_cut: 350, high_cut: 4500 },
    'vocal',
  ),
  d(
    'Endless Pad Echo',
    ['long', 'pad'],
    ['ambient', 'drone'],
    'endless',
    [MIX, FEEDBACK, HIGH],
    {
      sync: S.n4d,
      time_offset: 133,
      feedback: 92,
      mix: 36,
      diffusion: 35,
      low_cut: 400,
      high_cut: 3500,
    },
    'stereo',
  ),
  d(
    'Long Dark Keys',
    ['long', 'keys'],
    ['cinematic', 'neo-classical'],
    'dark',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n2, feedback: 60, mix: 28, low_cut: 150, high_cut: 1800 },
    'keys',
  ),
  d(
    'Free Long Throw',
    ['long', 'vocal'],
    ['experimental', 'ambient'],
    'distant',
    [MIX, FEEDBACK, TIME],
    { time: 1300, time_offset: 117, feedback: 50, mix: 30, duck: 8, low_cut: 400, high_cut: 4000 },
    'vocal',
  ),
  d(
    'Cathedral Echoes',
    ['space', 'vocal'],
    ['choir', 'cinematic'],
    'vast',
    [MIX, DIFFUSE, SIZE],
    {
      sync: S.n4,
      feedback: 70,
      mix: 30,
      diffusion: 85,
      diffusion_size: 90,
      low_cut: 250,
      high_cut: 5000,
    },
    'vocal',
  ),
  d('Small Diffused Echo', ['space', 'drums'], ['indie', 'pop'], 'roomy', [MIX, DIFFUSE, SIZE], {
    time: 70,
    feedback: 55,
    mix: 22,
    diffusion: 80,
    diffusion_size: 25,
    low_cut: 300,
    high_cut: 8000,
  }),
  d(
    'Echo Into Hall',
    ['space', 'guitar'],
    ['ambient', 'shoegaze'],
    'washy',
    [MIX, DIFFUSE, FEEDBACK],
    {
      sync: S.n8d,
      time_offset: 125,
      feedback: 75,
      mix: 34,
      diffusion: 90,
      diffusion_size: 70,
      low_cut: 200,
      high_cut: 6000,
    },
    'guitar',
  ),
  d(
    'Plate Like Echoes',
    ['space', 'vocal'],
    ['pop', 'r&b'],
    'smooth',
    [MIX, DIFFUSE, SIZE],
    {
      time: 45,
      time_offset: 130,
      feedback: 65,
      mix: 22,
      diffusion: 95,
      diffusion_size: 45,
      low_cut: 400,
      high_cut: 9000,
    },
    'vocal',
  ),
  d('Snare Space', ['space', 'drums'], ['rock', 'pop'], 'big', [MIX, DIFFUSE, FEEDBACK], {
    sync: S.n16,
    feedback: 70,
    mix: 24,
    diffusion: 75,
    diffusion_size: 60,
    low_cut: 350,
    high_cut: 6500,
  }),
  d(
    'Mix Glue Echo',
    ['ambience', 'mix'],
    ['pop', 'any'],
    'subtle',
    [MIX, DIFFUSE, LOW],
    { sync: S.n16, feedback: 35, mix: 14, diffusion: 60, low_cut: 600, high_cut: 9000, width: 160 },
    'mix',
  ),
  d(
    'Master Air Echo',
    ['ambience', 'master'],
    ['any', 'pop'],
    'airy',
    [MIX, LOW, WIDTH],
    {
      time: 55,
      time_offset: 140,
      feedback: 20,
      mix: 12,
      diffusion: 50,
      low_cut: 900,
      high_cut: 11000,
      width: 190,
    },
    'master',
  ),
];

// ── The six filters in the feedback ─────────────────────────────────────────────────────────
const FILTERED = [
  d(
    'Resonant Low Pass Echo',
    ['filtered', 'synth'],
    ['techno', 'electro'],
    'resonant',
    [MIX, CUTOFF, RESO],
    { sync: S.n8d, feedback: 55, mix: 28, ...filter(1, LP, { style: 2, cutoff: 1400, q: 4 }) },
    'stereo',
  ),
  d(
    'Band Pass Phone Echo',
    ['filtered', 'vocal'],
    ['hip-hop', 'alternative'],
    'thin',
    [MIX, CUTOFF, FEEDBACK],
    { sync: S.n4, feedback: 40, mix: 26, ...filter(1, BP, { style: 6, cutoff: 1500, q: 2 }) },
    'vocal',
  ),
  d(
    'Thinning High Pass Echo',
    ['filtered', 'vocal'],
    ['pop', 'edm'],
    'thinning',
    [MIX, CUTOFF, FEEDBACK],
    {
      sync: S.n8,
      feedback: 55,
      mix: 24,
      ...filter(1, HP, { style: 1, cutoff: 900, q: 1, slope: 2 }),
      // A presence bell beside it, so what thins each time round also comes forward.
      ...filter(2, BELL, { cutoff: 3200, gain: 3, q: 1.2 }),
    },
    'vocal',
  ),
  d(
    'Singing Band Pass Dub',
    ['dub', 'drums'],
    ['dub', 'techno'],
    'singing',
    [CUTOFF, RESO, FEEDBACK],
    { sync: S.n8d, feedback: 70, mix: 26, ...filter(1, BP, { style: 3, cutoff: 800, q: 22 }) },
  ),
  d(
    'Notched Echoes',
    ['filtered', 'guitar'],
    ['indie', 'psychedelic'],
    'hollow',
    [MIX, CUTOFF, FEEDBACK],
    { sync: S.n4, feedback: 55, mix: 30, ...filter(1, NOTCH, { cutoff: 1100, q: 3 }) },
    'guitar',
  ),
  d(
    'Darkening Shelves',
    ['filtered', 'keys'],
    ['ambient', 'cinematic'],
    'darkening',
    [MIX, FEEDBACK, knob('Shelf', 'filter1_gain')],
    {
      sync: S.n4,
      feedback: 60,
      mix: 28,
      ...filter(1, HIGH_SHELF, { cutoff: 2500, gain: -6 }),
      ...filter(2, LOW_SHELF, { cutoff: 200, gain: -3 }),
    },
    'keys',
  ),
  d(
    'Brightening Echoes',
    ['filtered', 'synth'],
    ['trance', 'pop'],
    'brightening',
    [MIX, FEEDBACK, knob('Shelf', 'filter1_gain')],
    {
      sync: S.n8,
      feedback: 50,
      mix: 26,
      low_cut: 400,
      high_cut: 16000,
      ...filter(1, HIGH_SHELF, { cutoff: 4000, gain: 2.5 }),
      ...filter(2, LOW_SHELF, { cutoff: 300, gain: -4 }),
    },
    'stereo',
  ),
  d(
    'Stereo Split Filters',
    ['filtered', 'synth'],
    ['electronica', 'idm'],
    'spread',
    [MIX, CUTOFF, knob('Filter Spread', 'filter1_stereo')],
    {
      sync: S.n8,
      feedback: 55,
      mix: 28,
      ...filter(1, BP, { style: 1, cutoff: 1200, q: 3, stereo: 12 }),
    },
    'stereo',
  ),
  d(
    'Vowel Echoes',
    ['filtered', 'vocal'],
    ['experimental', 'electronica'],
    'vocal-like',
    [MIX, FEEDBACK, CUTOFF],
    {
      sync: S.n8d,
      feedback: 55,
      mix: 30,
      filter_routing: 1,
      ...filter(1, BP, { cutoff: 700, q: 6 }),
      ...filter(2, BP, { cutoff: 1200, q: 6 }),
      ...filter(3, BP, { cutoff: 2600, q: 6 }),
    },
    'vocal',
  ),
  d(
    'Two Colour Lines',
    ['filtered', 'guitar'],
    ['shoegaze', 'ambient'],
    'two-tone',
    [MIX, FEEDBACK, CUTOFF],
    {
      sync: S.n4,
      time_offset: 150,
      feedback: 55,
      mix: 30,
      filter_routing: 2,
      ...filter(1, LP, { style: 8, cutoff: 1200, q: 1.5 }),
      ...filter(2, HP, { style: 8, cutoff: 1500, q: 1.5 }),
    },
    'guitar',
  ),
  d(
    'Gritty Low Pass Dub',
    ['dub', 'drums'],
    ['dub', 'reggae'],
    'gritty',
    [CUTOFF, FEEDBACK, DRIVE],
    {
      sync: S.n4d,
      feedback: 75,
      mix: 26,
      drive: 6,
      ...filter(1, LP, { style: 6, cutoff: 900, q: 6, slope: 2 }),
    },
  ),
  d(
    'Biting Band Echo',
    ['filtered', 'guitar'],
    ['rock', 'garage'],
    'biting',
    [MIX, CUTOFF, RESO],
    { sync: S.n8, feedback: 50, mix: 28, ...filter(1, BP, { style: 7, cutoff: 2200, q: 5 }) },
    'guitar',
  ),
  d(
    'Glassy High Pass Echo',
    ['filtered', 'keys'],
    ['ambient', 'chill'],
    'glassy',
    [MIX, CUTOFF, RESO],
    { sync: S.n4t, feedback: 55, mix: 26, ...filter(1, HP, { style: 10, cutoff: 1800, q: 5 }) },
    'keys',
  ),
  d(
    'Feedback Only Filter',
    ['filtered', 'vocal'],
    ['pop', 'r&b'],
    'evolving',
    [MIX, CUTOFF, FEEDBACK],
    {
      sync: S.n4,
      feedback: 60,
      mix: 24,
      filter_place: 1,
      duck: 6,
      ...filter(1, LP, { style: 1, cutoff: 1800, q: 2 }),
    },
    'vocal',
  ),
  // Swept by the matrix.
  d(
    'Wah Echoes',
    ['swept', 'guitar'],
    ['funk', 'psychedelic'],
    'wah',
    [MIX, RATE, DEPTH],
    {
      sync: S.n8,
      feedback: 55,
      mix: 30,
      ...filter(1, BP, { style: 1, cutoff: 1000, q: 5 }),
      ...lfo(1, 0.5),
      ...slot(1, 'lfo1', 'Filter 1 Cutoff', 25),
    },
    'guitar',
  ),
  d('Slow Sweep Dub', ['swept', 'drums'], ['dub', 'techno'], 'sweeping', [FEEDBACK, RATE, DEPTH], {
    sync: S.n8d,
    feedback: 72,
    mix: 26,
    ...filter(1, LP, { style: 2, cutoff: 1100, q: 8 }),
    ...lfo(1, 0.12),
    ...slot(1, 'lfo1', 'Filter 1 Cutoff', 30),
  }),
  d(
    'Stepped Filter Echo',
    ['swept', 'synth'],
    ['techno', 'idm'],
    'stepped',
    [MIX, RATE, DEPTH],
    {
      sync: S.n16,
      feedback: 50,
      mix: 28,
      ...filter(1, LP, { style: 3, cutoff: 1500, q: 6 }),
      ...lfo(1, 0.8, { smooth: 0 }),
      ...slot(1, 'lfo1', 'Filter 1 Cutoff', 25),
    },
    'stereo',
    delayState({
      steps: [
        [
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
          'random',
        ],
      ],
    }),
  ),
  d(
    'Touch Wah Echoes',
    ['swept', 'keys'],
    ['funk', 'soul'],
    'responsive',
    [MIX, FEEDBACK, DEPTH],
    {
      sync: S.n8,
      feedback: 45,
      mix: 28,
      ...filter(1, BP, { style: 4, cutoff: 600, q: 4 }),
      follower1_attack: 5,
      follower1_release: 200,
      ...slot(1, 'follower1', 'Filter 1 Cutoff', 40),
    },
    'keys',
  ),
  d(
    'Opening Envelope Echo',
    ['swept', 'drums'],
    ['house', 'disco'],
    'opening',
    [MIX, FEEDBACK, DEPTH],
    {
      sync: S.n8d,
      feedback: 50,
      mix: 24,
      ...filter(1, LP, { style: 8, cutoff: 500, q: 3 }),
      env1_attack: 30,
      env1_decay: 400,
      env1_sustain: 20,
      env1_threshold: -24,
      ...slot(1, 'env1', 'Filter 1 Cutoff', 45),
    },
  ),
  d(
    'Ladder Sweep Synth',
    ['swept', 'synth'],
    ['acid', 'techno'],
    'squelchy',
    [MIX, RATE, DEPTH],
    {
      sync: S.n8,
      feedback: 60,
      mix: 28,
      ...filter(1, LP, { style: 5, cutoff: 900, q: 10, slope: 2 }),
      ...lfo(1, 0.25, { curve: 1 }),
      ...slot(1, 'lfo1', 'Filter 1 Cutoff', 35),
      ...slot(2, 'lfo1', 'Filter 1 Q', 15),
    },
    'stereo',
  ),
];

// ── The modulation matrix ───────────────────────────────────────────────────────────────────
const MODULATED = [
  d(
    'Chorus Echo',
    ['modulated', 'guitar'],
    ['pop', 'indie'],
    'chorused',
    [MIX, DEPTH, RATE],
    {
      time: 28,
      time_offset: 140,
      feedback: 20,
      mix: 34,
      ...lfo(1, 0.9),
      ...slot(1, 'lfo1', 'Time', 3),
    },
    'guitar',
  ),
  d(
    'Tape Wow Delay',
    ['modulated', 'vocal'],
    ['lo-fi', 'indie'],
    'wobbly',
    [MIX, DEPTH, FEEDBACK],
    {
      sync: S.n4,
      feedback: 40,
      mix: 24,
      high_cut: 5000,
      ...lfo(1, 0.6, { smooth: 100 }),
      ...slot(1, 'lfo1', 'Time', 0.6),
    },
    'vocal',
    delayState({
      steps: [['random', 'random', 'random', 'random', 'random', 'random', 'random', 'random']],
    }),
  ),
  d(
    'Vibrato Repeats',
    ['modulated', 'keys'],
    ['psychedelic', 'soul'],
    'vibrato',
    [MIX, DEPTH, RATE],
    { sync: S.n8d, feedback: 40, mix: 28, ...lfo(1, 5.5), ...slot(1, 'lfo1', 'Time', 0.4) },
    'keys',
  ),
  d(
    'Flanged Echo',
    ['modulated', 'drums'],
    ['psychedelic', 'rock'],
    'jet',
    [MIX, DEPTH, FEEDBACK],
    {
      time: 4,
      feedback: 70,
      mix: 40,
      low_cut: 60,
      high_cut: 14000,
      ...lfo(1, 0.2),
      ...slot(1, 'lfo1', 'Time', 10),
    },
  ),
  d(
    'Auto Pan Echoes',
    ['modulated', 'synth'],
    ['house', 'pop'],
    'panning',
    [MIX, RATE, DEPTH],
    { sync: S.n8, feedback: 45, mix: 30, ...lfo(1, 1), ...slot(1, 'lfo1', 'Balance', 45) },
    'stereo',
  ),
  d(
    'Breathing Width Echo',
    ['modulated', 'pad'],
    ['ambient', 'chill'],
    'breathing',
    [MIX, RATE, DEPTH],
    {
      sync: S.n4,
      feedback: 55,
      mix: 30,
      width: 120,
      ...lfo(1, 0.15),
      ...slot(1, 'lfo1', 'Width', 40),
    },
    'stereo',
  ),
  d(
    'Blooming Vocal Echo',
    ['dynamic', 'vocal'],
    ['pop', 'ballad'],
    'blooming',
    [MIX, FEEDBACK, DEPTH],
    {
      sync: S.n4,
      feedback: 45,
      mix: 34,
      follower1_release: 300,
      ...slot(1, 'follower1', 'Mix', -30),
      low_cut: 250,
      high_cut: 6000,
    },
    'vocal',
  ),
  d(
    'Feedback Swell Guitar',
    ['dynamic', 'guitar'],
    ['ambient', 'post-rock'],
    'swelling',
    [MIX, FEEDBACK, DEPTH],
    {
      sync: S.n4d,
      feedback: 80,
      mix: 32,
      follower1_release: 500,
      ...slot(1, 'follower1', 'Feedback', -30),
      low_cut: 200,
      high_cut: 5000,
    },
    'guitar',
  ),
  d(
    'Drifting Times Pad',
    ['modulated', 'pad'],
    ['ambient', 'cinematic'],
    'drifting',
    [MIX, DEPTH, FEEDBACK],
    {
      sync: S.n4d,
      time_offset: 125,
      feedback: 65,
      mix: 32,
      diffusion: 30,
      ...lfo(1, 0.07),
      ...lfo(2, 0.11, { phase: 90 }),
      ...slot(1, 'lfo1', 'Time', 1.2),
      ...slot(2, 'lfo2', 'Line 2 Time', 1.2),
    },
    'stereo',
  ),
  d(
    'Space Macro Vocal',
    ['macro', 'vocal'],
    ['pop', 'r&b'],
    'adjustable',
    [MACRO1('Space'), MIX, FEEDBACK],
    {
      sync: S.n4,
      feedback: 30,
      mix: 22,
      duck: 6,
      low_cut: 250,
      high_cut: 6000,
      macro1: 50,
      ...slot(1, 'macro1', 'Feedback', 25),
      ...slot(2, 'macro1', 'Diffusion', 70),
      ...slot(3, 'macro1', 'Width', 30),
    },
    'vocal',
  ),
  d(
    'Grit Macro Drums',
    ['macro', 'drums'],
    ['hip-hop', 'lo-fi'],
    'adjustable',
    [MACRO1('Grit'), MIX, FEEDBACK],
    {
      sync: S.n8,
      feedback: 35,
      mix: 24,
      low_cut: 300,
      macro1: 40,
      ...slot(1, 'macro1', 'Drive', 50),
      ...slot(2, 'macro1', 'Lo-Fi', 50),
      ...slot(3, 'macro1', 'High Cut', -30),
    },
  ),
  d(
    'Sweep Speed Macro Synth',
    ['macro', 'synth'],
    ['techno', 'trance'],
    'adjustable',
    [MACRO1('Sweep'), MIX, FEEDBACK],
    {
      sync: S.n16,
      feedback: 55,
      mix: 28,
      ...filter(1, LP, { style: 2, cutoff: 1500, q: 5 }),
      ...lfo(1, 0.3),
      ...slot(1, 'lfo1', 'Filter 1 Cutoff', 25),
      macro1: 50,
      ...slot(2, 'macro1', 'Mod 1 Amount', 60),
    },
    'stereo',
  ),
];

// ── The taps ────────────────────────────────────────────────────────────────────────────────
const TAPPED = [
  d(
    'Four Even Taps',
    ['multi-tap', 'synth'],
    ['electronica', 'pop'],
    'even',
    [MIX, TAPS, TAPER],
    { sync: S.bar, taps: 4, taper: 30, feedback: 30, mix: 28, low_cut: 200 },
    'stereo',
  ),
  d(
    'Eight Rising Taps',
    ['multi-tap', 'vocal'],
    ['cinematic', 'experimental'],
    'rising',
    [MIX, TAPS, TAPER],
    { sync: S.bar, taps: 8, taper: -60, feedback: 20, mix: 30, low_cut: 300, high_cut: 6000 },
    'vocal',
  ),
  d(
    'Sixteen Fading Taps',
    ['multi-tap', 'drums'],
    ['techno', 'minimal'],
    'fading',
    [MIX, TAPS, TAPER],
    { sync: S.bar, taps: 16, taper: 80, feedback: 10, mix: 28, low_cut: 300 },
  ),
  d(
    'Early Bunched Taps',
    ['multi-tap', 'guitar'],
    ['ambient', 'experimental'],
    'clustered',
    [MIX, SPREAD, TAPS],
    { sync: S.n2, taps: 8, spread: 80, feedback: 25, mix: 28, low_cut: 200 },
    'guitar',
  ),
  d(
    'Late Bunched Taps',
    ['multi-tap', 'keys'],
    ['ambient', 'cinematic'],
    'gathering',
    [MIX, SPREAD, TAPS],
    { sync: S.n2, taps: 8, spread: -80, feedback: 25, mix: 28, low_cut: 200 },
    'keys',
  ),
  d(
    'Tap Cloud',
    ['multi-tap', 'pad'],
    ['ambient', 'drone'],
    'cloudy',
    [MIX, SMEAR, TAPS],
    {
      sync: S.n2,
      taps: 64,
      smear: 70,
      taper: 40,
      feedback: 40,
      mix: 30,
      low_cut: 300,
      high_cut: 6000,
    },
    'stereo',
  ),
  d(
    'Chopped Square Taps',
    ['multi-tap', 'synth'],
    ['edm', 'dubstep'],
    'chopped',
    [MIX, CHOP, TAPS],
    { sync: S.n4, taps: 6, chop: 90, chop_shape: 3, chop_sync: S.n16, feedback: 35, mix: 30 },
    'stereo',
  ),
  d(
    'Gated Tap Tails',
    ['multi-tap', 'drums'],
    ['pop', 'electronic'],
    'gated',
    [MIX, CHOP, knob('Chop Rate', 'chop_rate')],
    {
      sync: S.n4,
      taps: 8,
      chop: 100,
      chop_shape: 6,
      chop_rate: 3,
      feedback: 40,
      mix: 26,
      low_cut: 300,
    },
  ),
  d(
    'Swelling Taps',
    ['multi-tap', 'guitar'],
    ['ambient', 'post-rock'],
    'swelling',
    [MIX, CHOP, TAPS],
    {
      sync: S.n4,
      taps: 5,
      chop: 100,
      chop_shape: 5,
      chop_rate: 1.5,
      feedback: 50,
      mix: 32,
      low_cut: 200,
    },
    'guitar',
  ),
  d(
    'Alternating Wide Taps',
    ['multi-tap', 'keys'],
    ['pop', 'soul'],
    'wide',
    [MIX, knob('Tap Width', 'tap_width'), TAPS],
    { sync: S.n4d, taps: 6, tap_width: 100, feedback: 25, mix: 28 },
    'keys',
  ),
  d(
    'Dark Tap Trail',
    ['multi-tap', 'vocal'],
    ['trip-hop', 'downtempo'],
    'dark',
    [MIX, TONE, TAPS],
    { sync: S.n2, taps: 5, tone: -55, taper: 20, feedback: 35, mix: 28, duck: 6 },
    'vocal',
  ),
  d(
    'Bright Tap Sparkle',
    ['multi-tap', 'keys'],
    ['pop', 'chill'],
    'sparkling',
    [MIX, TONE, TAPS],
    { sync: S.n4, taps: 6, tone: 45, feedback: 30, mix: 26 },
    'keys',
  ),
  d(
    'Whole Pattern Feedback',
    ['multi-tap', 'synth'],
    ['idm', 'electronica'],
    'dense',
    [MIX, FEEDBACK, TAPS],
    { sync: S.bar, taps: 5, spread: 30, tap_feedback: 1, feedback: 35, mix: 26, low_cut: 300 },
    'stereo',
  ),
  d(
    'Random Chop Taps',
    ['multi-tap', 'drums'],
    ['glitch', 'idm'],
    'random',
    [MIX, CHOP, knob('Chop Rate', 'chop_rate')],
    { sync: S.n2, taps: 12, chop: 80, chop_shape: 4, chop_rate: 8, feedback: 20, mix: 28 },
  ),
  d(
    'Sawtooth Chop Echo',
    ['multi-tap', 'vocal'],
    ['edm', 'future bass'],
    'pulsing',
    [MIX, CHOP, TAPS],
    {
      sync: S.n4,
      taps: 4,
      chop: 85,
      chop_shape: 1,
      chop_sync: S.n8,
      feedback: 30,
      mix: 28,
      low_cut: 300,
    },
    'vocal',
  ),
  d(
    'Pre Delayed Taps',
    ['multi-tap', 'drums'],
    ['rock', 'alternative'],
    'delayed',
    [MIX, knob('Pre-Delay', 'pre_delay'), TAPS],
    { sync: S.n2, taps: 6, pre_delay: 300, taper: 40, feedback: 15, mix: 26, low_cut: 300 },
  ),
];

/** ⛔ Patterns of our own, drawn: each tap a fraction of the line's time, a level and a pan. */
const DRAWN = [
  d(
    'Drawn Gallop Taps',
    ['pattern', 'synth'],
    ['trance', 'edm'],
    'galloping',
    [MIX, FEEDBACK, SWING],
    { sync: S.n2, feedback: 30, mix: 28 },
    'stereo',
    delayState({
      taps: [
        [0.25, 0, -0.6],
        [0.375, -3, 0.6],
        [0.75, -4, -0.3],
        [1, -2, 0],
      ],
    }),
  ),
  d(
    'Drawn Clave Taps',
    ['pattern', 'drums'],
    ['latin', 'house'],
    'syncopated',
    [MIX, FEEDBACK, HIGH],
    { sync: S.bar, feedback: 20, mix: 26, low_cut: 250 },
    null,
    delayState({
      taps: [
        [0.1875, 0, -0.7],
        [0.375, -1, 0.7],
        [0.625, -2, -0.4],
        [0.75, -3, 0.4],
        [1, -4, 0],
      ],
    }),
  ),
  d(
    'Drawn Ramp Down',
    ['pattern', 'vocal'],
    ['cinematic', 'pop'],
    'cascading',
    [MIX, FEEDBACK, DUCK],
    { sync: S.bar, feedback: 15, mix: 26, duck: 8, low_cut: 300, high_cut: 6000 },
    'vocal',
    delayState({
      taps: [
        [0.125, 0, -0.8],
        [0.25, -2, 0.8],
        [0.375, -4, -0.6],
        [0.5, -6, 0.6],
        [0.625, -8, -0.4],
        [0.75, -10, 0.4],
        [0.875, -12, -0.2],
        [1, -14, 0],
      ],
    }),
  ),
  d(
    'Drawn Stereo Scatter',
    ['pattern', 'keys'],
    ['ambient', 'experimental'],
    'scattered',
    [MIX, FEEDBACK, SMEAR],
    { sync: S.n2, feedback: 25, mix: 28, smear: 25 },
    'keys',
    delayState({
      taps: [
        [0.07, -6, 0.9],
        [0.19, -3, -0.5],
        [0.31, -9, 0.2],
        [0.46, -2, -0.9],
        [0.58, -7, 0.7],
        [0.73, -4, -0.2],
        [0.88, -8, 0.5],
        [1, -3, 0],
      ],
    }),
  ),
  d(
    'Drawn Triplet Taps',
    ['pattern', 'guitar'],
    ['blues', 'indie'],
    'rolling',
    [MIX, FEEDBACK, HIGH],
    { sync: S.n2, feedback: 35, mix: 28, low_cut: 150 },
    'guitar',
    delayState({
      taps: [
        [1 / 3, 0, -0.5],
        [2 / 3, -3, 0.5],
        [1, -5, 0],
      ],
    }),
  ),
  d(
    'Drawn Fill Taps',
    ['pattern', 'drums'],
    ['hip-hop', 'trap'],
    'filling',
    [MIX, FEEDBACK, HIGH],
    { sync: S.bar, feedback: 0, mix: 30 },
    null,
    delayState({
      taps: [
        [0.75, -6, -0.5],
        [0.8125, -4, 0.5],
        [0.875, -2, -0.5],
        [0.9375, -1, 0.5],
        [1, 0, 0],
      ],
    }),
  ),
  d(
    'Drawn Swell Taps',
    ['pattern', 'pad'],
    ['ambient', 'cinematic'],
    'swelling',
    [MIX, FEEDBACK, SMEAR],
    { sync: S.bar, feedback: 40, mix: 30, smear: 40 },
    'stereo',
    delayState({
      taps: [
        [0.125, -12, -0.3],
        [0.25, -9, 0.3],
        [0.375, -6, -0.6],
        [0.5, -3, 0.6],
        [0.625, -1, -0.9],
        [0.75, 0, 0.9],
        [1, -2, 0],
      ],
    }),
  ),
  d(
    'Drawn Off Beat Taps',
    ['pattern', 'guitar'],
    ['reggae', 'ska'],
    'skanking',
    [MIX, FEEDBACK, HIGH],
    { sync: S.bar, feedback: 25, mix: 28, high_cut: 4000 },
    'guitar',
    delayState({
      taps: [
        [0.125, 0, -0.6],
        [0.375, -2, 0.6],
        [0.625, -4, -0.6],
        [0.875, -6, 0.6],
        [1, -9, 0],
      ],
    }),
  ),
];

// ── Pitch in the loop ───────────────────────────────────────────────────────────────────────
const PITCHED = [
  d(
    'Rising Octave Spiral',
    ['pitch', 'pad'],
    ['ambient', 'cinematic'],
    'heavenly',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n4, pitch: 12, feedback: 55, mix: 30, diffusion: 40, low_cut: 300, high_cut: 7000 },
    'stereo',
  ),
  d(
    'Falling Octave Spiral',
    ['pitch', 'synth'],
    ['dark ambient', 'experimental'],
    'sinking',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n8d, pitch: -12, feedback: 55, mix: 30, low_cut: 80, high_cut: 6000 },
    'stereo',
  ),
  d(
    'Climbing Fifths',
    ['pitch', 'vocal'],
    ['experimental', 'pop'],
    'climbing',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n4, pitch: 7, feedback: 45, mix: 28, duck: 6, low_cut: 300 },
    'vocal',
  ),
  d(
    'Mirrored Fifths',
    ['pitch', 'keys'],
    ['ambient', 'jazz'],
    'harmonic',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n4t, pitch: 7, mirror: 1, feedback: 40, mix: 28, low_cut: 200 },
    'keys',
  ),
  d(
    'Detuned Doubling Echo',
    ['pitch', 'vocal'],
    ['pop', 'r&b'],
    'thick',
    [MIX, PITCH, TIME],
    { time: 32, pitch: 0.15, mirror: 1, feedback: 10, mix: 32, low_cut: 200 },
    'vocal',
  ),
  d(
    'Octave Up Echo After',
    ['pitch', 'guitar'],
    ['indie', 'shoegaze'],
    'octave',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n8d, pitch: 12, pitch_place: 1, feedback: 40, mix: 30, low_cut: 200 },
    'guitar',
  ),
  d(
    'Semitone Climb',
    ['pitch', 'fx'],
    ['horror', 'sound design'],
    'tense',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n8, pitch: 1, feedback: 70, mix: 30, low_cut: 200, high_cut: 6000 },
    'stereo',
  ),
  d(
    'Fourth Down Descent',
    ['pitch', 'drums'],
    ['idm', 'experimental'],
    'descending',
    [MIX, PITCH, FEEDBACK],
    { sync: S.n8, pitch: -5, feedback: 60, mix: 28 },
  ),
];

// ── Drive, lo-fi and the dynamics ───────────────────────────────────────────────────────────
const COLOURED = [
  d(
    'Bit Crushed Echo',
    ['lo-fi', 'drums'],
    ['lo-fi', 'chiptune'],
    'crushed',
    [MIX, LOFI, FEEDBACK],
    { sync: S.n8, lo_fi: 70, feedback: 40, mix: 26, low_cut: 200 },
  ),
  d(
    'Overdriven Dub Echo',
    ['dub', 'drums'],
    ['dub', 'reggae'],
    'overdriven',
    [FEEDBACK, DRIVE, HIGH],
    { sync: S.n4d, drive: 15, feedback: 70, mix: 26, low_cut: 350, high_cut: 2500 },
  ),
  d(
    'Warm Driven Vocal Echo',
    ['saturated', 'vocal'],
    ['rock', 'soul'],
    'warm',
    [MIX, DRIVE, FEEDBACK],
    { sync: S.n4, drive: 8, feedback: 35, mix: 24, low_cut: 250, high_cut: 4500, duck: 5 },
    'vocal',
  ),
  d(
    'Sampler Echo Keys',
    ['lo-fi', 'keys'],
    ['lo-fi', 'hip-hop'],
    'grainy',
    [MIX, LOFI, HIGH],
    { sync: S.n8d, lo_fi: 40, feedback: 35, mix: 28, high_cut: 4000 },
    'keys',
  ),
  d('Crunchy Hat Echo', ['lo-fi', 'drums'], ['house', 'lo-fi'], 'crunchy', [MIX, LOFI, LOW], {
    sync: S.n16,
    lo_fi: 55,
    drive: 6,
    feedback: 30,
    mix: 22,
    low_cut: 2000,
  }),
  d(
    'Fuzzy Guitar Echo',
    ['saturated', 'guitar'],
    ['garage', 'stoner'],
    'fuzzy',
    [MIX, DRIVE, FEEDBACK],
    { sync: S.n8, drive: 20, feedback: 45, mix: 30, low_cut: 200, high_cut: 3500 },
    'guitar',
  ),
  d(
    'Pumping Echo',
    ['dynamic', 'synth'],
    ['edm', 'house'],
    'pumping',
    [MIX, DYNAMICS, FEEDBACK],
    { sync: S.n8d, dynamics: 100, feedback: 55, mix: 36, low_cut: 250 },
    'stereo',
  ),
  d('Gated Echo Drums', ['dynamic', 'drums'], ['pop', 'rock'], 'gated', [MIX, DYNAMICS, FEEDBACK], {
    sync: S.n16,
    dynamics: -70,
    feedback: 45,
    mix: 26,
    low_cut: 300,
  }),
  d(
    'Ducked Throw Heavy',
    ['throw', 'vocal'],
    ['hip-hop', 'trap'],
    'ducked',
    [MIX, DUCK, FEEDBACK],
    {
      sync: S.n4d,
      duck: 20,
      duck_release: 600,
      feedback: 40,
      mix: 40,
      low_cut: 400,
      high_cut: 4500,
    },
    'vocal',
  ),
  d(
    'Mono Tape Style Echo',
    ['mono', 'guitar'],
    ['blues', 'country'],
    'focused',
    [MIX, DRIVE, FEEDBACK],
    { channels: 2, time: 300, drive: 5, lo_fi: 15, feedback: 40, mix: 28, high_cut: 3500 },
    'guitar',
  ),
];

const PRESETS = [
  ...SLAPS,
  ...SYNCED,
  ...LONG,
  ...FILTERED,
  ...MODULATED,
  ...TAPPED,
  ...DRAWN,
  ...PITCHED,
  ...COLOURED,
];

/**
 * ⛔ **Heard as another, taken out** — each a preset the gate's measure heard as one before it
 * (`alike_with`, rule 3 on the vocal phrase or their shared own phrase), named with that one.
 * Mostly a clean style beside another clean style in one job, where the echoes sit under the dry.
 */
const HEARD_AS_COPIES = [];

/**
 * ⛔ **Cut to the reference's count: the least distinct** — the gate heard every one of these as
 * its own preset, and the library was still over its count, so the closest pairs were taken
 * first (the gate's own distance, `nearest` in its measure), the later of each pair going, each
 * named with the preset it sat closest to. ⚠ Kept out of the cut, as the library's only example of
 * what they do: the pumping dynamics, an LFO vibrato on the time, a filter pair split across the
 * field, and the plain dotted guitar and quarter vocal echoes a producer reaches for first.
 */
const LEAST_DISTINCT = [
  ['Ducked Throw Heavy', 'Half Note Ducked Vocal'],
  ['Warm Driven Vocal Echo', 'Space Macro Vocal'],
  ['Semitone Climb', 'Pumping Echo'],
  ['Unbalanced Ping Pong', 'Dotted Ping Pong Synth'],
  ['Small Diffused Echo', 'Snare Slap Room'],
];

/**
 * ⛔ **Whether a control does nothing in this preset** (`delay.rs`, `taps.rs`, `mod_matrix.rs`),
 * so no quick control is put on a knob the preset leaves idle — the generator refuses one.
 */
function idle({ set, state }, param) {
  const at = (key) => set[key] ?? DELAY[key]?.default ?? 0;
  const slots = Array.from({ length: 50 }, (_, k) => k + 1).filter(
    (n) => at(`mod${n}_source`) !== 0 && at(`mod${n}_amount`) !== 0,
  );
  const sourced = (source) => slots.some((n) => at(`mod${n}_source`) === source);
  const tapped = at('taps') > 1 || state !== null;
  let found;
  if (param === 'time') return at('sync') !== 0 ? 'a synced Sync sets the time' : null;
  if (param === 'sync_offset') return at('sync') === 0 ? 'the time is free' : null;
  if (param === 'time_offset') return at('link') === 0 ? 'line 2 has its own time' : null;
  if (param === 'diffusion_size') return at('diffusion') === 0 ? 'no diffusion' : null;
  if (param === 'duck_release') return at('duck') === 0 ? 'no duck' : null;
  if (param === 'cross_feedback') return at('routing') !== 0 ? 'not the Own routing' : null;
  if (param === 'chop_rate')
    return at('chop') === 0 || at('chop_sync') !== 0 ? 'no free chop' : null;
  if (['spread', 'taper', 'tap_width', 'pre_delay'].includes(param))
    return at('taps') <= 1 || state !== null ? 'no laid-out taps' : null;
  if (['smear', 'tap_feedback'].includes(param)) return tapped ? null : 'one tap';
  if ((found = param.match(/^filter(\d)_(\w+)$/))) {
    const type = at(`filter${found[1]}_type`);
    if (type === 0) return 'the filter is off';
    if (found[2] === 'gain' && ![BELL, LOW_SHELF, HIGH_SHELF].includes(type)) return 'no gain';
    return null;
  }
  if ((found = param.match(/^lfo(\d)_/)))
    return sourced(SOURCE[`lfo${found[1]}`]) ? null : 'no slot hears it';
  if ((found = param.match(/^mod(\d+)_amount$/)))
    return at(`mod${found[1]}_source`) === 0 ? 'the slot has no source' : null;
  if ((found = param.match(/^macro(\d)$/)))
    return sourced(10 + Number(found[1])) ? null : 'no slot hears it';
  return null;
}

export default {
  idle,
  device: 'delay',
  category: 'vocal',
  count: 117,
  dry: { mix: 0 },
  // The dry at the levels the library sits at (the whole output trimmed).
  dryAt: { levels: [-1, -0.5, 0.5], set: (db) => ({ mix: 0, output: db }) },
  controls: DELAY,
  note: "Wavelyne Delay's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (117) is counted: see the register's timeless row.",
  level: { param: 'output', min: -36, max: 36, target: 0, tolerance: 0.5 },
  presets: without(PRESETS, [...HEARD_AS_COPIES, ...LEAST_DISTINCT]),
  // Every preset composed, before the cuts: what `--candidates` drafts, to measure them all again.
  candidates: PRESETS,
};

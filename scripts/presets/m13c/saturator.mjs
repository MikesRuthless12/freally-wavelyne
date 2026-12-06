/**
 * ⛔ **Wavelyne Saturator's factory library** — its primary reference's count, 77 (the
 * register's `saturn` row, counted from the maker's own preset archive; the default setting is
 * not counted). The secondary references (`trash`, `fresh-air`) publish no count.
 *
 * Composed by what a producer opens a multiband saturator for, each heard through its source:
 *
 * - **Warmth** — colour more than distortion: valve, tape, iron and the harmonics dialled apart,
 *   on a mix bus, a master, a voice, keys, a bass, a drum bus and an acoustic guitar, single band
 *   and split;
 * - **Drive** — grit and weight where it is wanted: a kick pushed in its own band, a snare's
 *   crack, a bass fuzzed above its low end, a voice shouted, a synth bitten;
 * - **Amps** — a clean guitar take through every amp, fuzz and failing pedal the styles hold;
 * - **Lo-fi** — samplers, crushers, torn speakers, telephones and radios;
 * - **Motion and space** — drive that follows the hits, tremolo, filter sweeps, a four-corner
 *   morph, ringing feedback, mid/side drive and the convolution stage's code-made impulses.
 *
 * ⚠ **Motion runs free, never on the bar** (decided here): an LFO synced to the transport is
 * heard by the gate with its playhead standing at the bar's start (`testing::render_stereo`
 * hands every block the same playhead), so a synced preset would be matched on a render it never
 * makes in a session. Each moving preset runs its LFO at a rate of its own, or follows the
 * audio (a follower, an envelope); bar-locked rhythm is Wavelyne Shaper's.
 *
 * ⚠ Choice controls are set by their index; the styles by `STYLE` below (the selector's order,
 * `styles::STYLES`). A band's drive adds to the device's Drive, so the Drive macro moves every
 * band. Matrix sources: Off 0, LFO 1–4, Envelope 5–6, Follower 7–8, MIDI 9–10, Macro 11–16; its
 * targets by `TARGET` below (`controls::TARGETS`' order).
 */

import { without } from '../m13b/row.mjs';

import { IMPULSE, saturatorState } from './saturator-state.mjs';
import { knob, row } from './row.mjs';

/** ⛔ The styles, by the selector's position. */
const STYLE = {
  harmonics: 0,
  valveGlow: 1,
  valveStage: 2,
  valveBloom: 3,
  valveBreakup: 4,
  reelHint: 5,
  reelClean: 6,
  reelWarm: 7,
  reelOverload: 8,
  softLight: 9,
  softFirm: 10,
  softHard: 11,
  ampRound: 12,
  ampCrunch: 13,
  ampLead: 14,
  ampFizz: 15,
  ampSag: 16,
  britRock: 17,
  britChime: 18,
  smallCombo: 19,
  bigStack: 20,
  ironFaint: 21,
  ironThick: 22,
  ironLush: 23,
  smear: 24,
  dropGrit: 25,
  waveFold: 26,
  fullWave: 27,
  bitCrush: 28,
  fuzzBox: 29,
  octaveFuzz: 30,
  starved: 31,
  tornCone: 32,
  heavyStack: 33,
  twelveBit: 34,
};
const S = STYLE;

/** A band's controls, by our short word (`band<n>_<id>`). */
const FIELD = {
  style: 'style',
  drive: 'drive',
  mix: 'mix',
  level: 'level',
  on: 'on',
  solo: 'solo',
  mute: 'mute',
  feedback: 'feedback',
  ring: 'feedback_freq',
  dynamics: 'dynamics',
  bass: 'bass',
  mid: 'mid',
  treble: 'treble',
  presence: 'presence',
  driveBalance: 'drive_balance',
  balance: 'balance',
  b: 'style_b',
  c: 'style_c',
  d: 'style_d',
  x: 'blend_x',
  y: 'blend_y',
  character: 'character',
  tilt: 'tilt',
  tiltFreq: 'tilt_freq',
};
/** The band controls a slot may move, in the matrix's order (`controls::BAND_TARGETS`). */
const BAND_TARGETS = [
  'drive',
  'mix',
  'level',
  'feedback',
  'ring',
  'dynamics',
  'bass',
  'mid',
  'treble',
  'presence',
  'driveBalance',
  'balance',
  'x',
  'y',
  'character',
  'tilt',
  'tiltFreq',
];
/** ⛔ The matrix's targets (`controls::TARGETS`): the globals, then each band's. */
const TARGET = {
  drive: 0,
  mix: 9,
  input: 15,
  pan: 16,
  convolutionMix: 17,
  convolutionX: 18,
  convolutionY: 19,
  cutoff: 21,
  resonance: 22,
  filterDrive: 23,
  airBody: 24,
  airTop: 25,
  band: (n, field) => {
    const at = BAND_TARGETS.indexOf(field);
    if (at < 0 || n < 1 || n > 6) throw new Error(`no target band ${n} ${field}`);
    return 26 + (n - 1) * BAND_TARGETS.length + at;
  },
};
/** The matrix's sources. */
const LFO = (n) => n;
const ENVELOPE = (n) => 4 + n;
const FOLLOWER = (n) => 6 + n;

/**
 * ⛔ **A setting of the whole device**: its globals as they are named, its bands (`bands`, one
 * table each in our words, split at `at`), its LFOs, envelopes and followers (`lfo`, `env`,
 * `follow`, each a table of its own controls), and its matrix (`mods`, `[source, target,
 * amount]` each).
 */
function sat({ bands = [{}], at = [], lfo = [], env = [], follow = [], mods = [], ...globals }) {
  if (bands.length !== at.length + 1)
    throw new Error(`${bands.length} bands need ${bands.length - 1} crossovers`);
  const set = { ...globals };
  if (bands.length > 1) set.bands = bands.length;
  at.forEach((hz, i) => {
    set[`crossover${i + 1}`] = hz;
  });
  bands.forEach((band, i) => {
    for (const [word, v] of Object.entries(band)) {
      if (!FIELD[word]) throw new Error(`no band control ${word}`);
      set[`band${i + 1}_${FIELD[word]}`] = v;
    }
  });
  const group = (list, prefix) =>
    list.forEach((table, i) => {
      for (const [id, v] of Object.entries(table)) set[`${prefix}${i + 1}_${id}`] = v;
    });
  group(lfo, 'lfo');
  group(env, 'env');
  group(follow, 'follower');
  mods.forEach(([source, target, amount], i) => {
    set[`mod${i + 1}_source`] = source;
    set[`mod${i + 1}_target`] = target;
    set[`mod${i + 1}_amount`] = amount;
  });
  return set;
}

// ── Quick controls ──────────────────────────────────────────────────────────────────────────
const DRIVE = knob('Drive', 'drive');
const MIX = knob('Mix', 'mix');
const OUTPUT = knob('Output', 'output');
const band = (n, label, field) => knob(label, `band${n}_${FIELD[field]}`);
const TONE = band(1, 'Tone', 'tilt');
const CHARACTER = band(1, 'Character', 'character');
const DYNAMICS = band(1, 'Dynamics', 'dynamics');
const BASS = band(1, 'Bass', 'bass');
const MID = band(1, 'Mid', 'mid');
const TREBLE = band(1, 'Treble', 'treble');
const PRESENCE = band(1, 'Presence', 'presence');
const LOW_DRIVE = band(1, 'Low Drive', 'drive');
const HIGH_DRIVE = band(2, 'High Drive', 'drive');
const HIGH_MIX = band(2, 'High Mix', 'mix');
const MID_DRIVE = band(2, 'Mid Drive', 'drive');
const TOP_DRIVE = band(3, 'High Drive', 'drive');
const SPLIT = knob('Split', 'crossover1');
const AIR_BODY = knob('Air Body', 'air_body');
const AIR_TOP = knob('Air', 'air_top');
const CUTOFF = knob('Cutoff', 'filter_cutoff');
const RESONANCE = knob('Resonance', 'filter_resonance');
const FILTER_DRIVE = knob('Filter Drive', 'filter_drive');
const ROOM = knob('Space', 'convolution_mix');
const SECOND = knob('Second', 'second');
const THIRD = knob('Third', 'third');
const RATE = knob('Rate', 'lfo1_rate');
const DEPTH = knob('Depth', 'mod1_amount');
const FEEDBACK = band(1, 'Feedback', 'feedback');
const RING = band(1, 'Ring', 'ring');
const WIDTH_DRIVE = band(1, 'Side Drive', 'driveBalance');

/** ⛔ The device's controls and their ranges (`devices/character/saturator/controls.rs`). */
function controls() {
  const map = new Map([
    ['drive', [-12, 36]],
    ['second', [-100, 100]],
    ['third', [-100, 100]],
    ['fifth', [-100, 100]],
    ['seventh', [-100, 100]],
    ['bias', [-100, 100]],
    ['tone', [500, 12000]],
    ['dynamics', [0, 100]],
    ['output', [-24, 12]],
    ['mix', [0, 100]],
    ['bands', [1, 6]],
    ['slope', [0, 3]],
    ['crossover_mode', [0, 1]],
    ['oversample', [0, 4]],
    ['channels', [0, 1]],
    ['endless', [0, 1]],
    ['input', [-36, 36]],
    ['pan', [-100, 100]],
    ['auto_gain', [0, 1]],
    ['limiter', [0, 1]],
    ['order', [0, 1]],
    ['convolution', [0, 1]],
    ['convolution_mix', [0, 100]],
    ['convolution_x', [0, 100]],
    ['convolution_y', [0, 100]],
    ['convolution_width', [0, 200]],
    ['filter_on', [0, 1]],
    ['filter_cutoff', [20, 20000]],
    ['filter_resonance', [0, 100]],
    ['filter_drive', [0, 24]],
    ['air', [0, 1]],
    ['air_body', [0, 100]],
    ['air_top', [0, 100]],
    ['air_link', [0, 1]],
  ]);
  for (let n = 1; n <= 5; n += 1) map.set(`crossover${n}`, [20, 20000]);
  const styles = Object.keys(STYLE).length - 1;
  const bandRanges = {
    style: [0, styles],
    drive: [-24, 24],
    mix: [0, 100],
    level: [-60, 36],
    on: [0, 1],
    solo: [0, 1],
    mute: [0, 1],
    feedback: [0, 100],
    feedback_freq: [20, 20000],
    dynamics: [-100, 100],
    bass: [-12, 12],
    mid: [-12, 12],
    treble: [-12, 12],
    presence: [-12, 12],
    drive_balance: [-100, 100],
    balance: [-100, 100],
    style_b: [0, styles],
    style_c: [0, styles],
    style_d: [0, styles],
    blend_x: [0, 100],
    blend_y: [0, 100],
    character: [0, 100],
    tilt: [-12, 12],
    tilt_freq: [100, 10000],
  };
  for (let n = 1; n <= 6; n += 1)
    for (const [id, range] of Object.entries(bandRanges)) map.set(`band${n}_${id}`, range);
  const lfoRanges = {
    rate: [0.02, 500],
    sync: [0, 19],
    steps: [1, 16],
    smooth: [0, 100],
    curve: [0, 3],
    phase: [0, 360],
    balance: [-100, 100],
    mode: [0, 2],
    snap: [0, 1],
    offset: [0.5, 2],
  };
  for (let n = 1; n <= 4; n += 1)
    for (const [id, range] of Object.entries(lfoRanges)) map.set(`lfo${n}_${id}`, range);
  const envRanges = {
    delay: [0, 2000],
    attack: [0, 5000],
    hold: [0, 5000],
    decay: [0, 5000],
    sustain: [0, 100],
    release: [0, 10000],
    trigger: [0, 8],
    threshold: [-80, 0],
    curve: [-100, 100],
    range: [0, 48],
  };
  for (let n = 1; n <= 2; n += 1)
    for (const [id, range] of Object.entries(envRanges)) map.set(`env${n}_${id}`, range);
  const followerRanges = {
    attack: [0.1, 500],
    release: [5, 5000],
    source: [0, 7],
    mode: [0, 1],
    gain: [-24, 24],
  };
  for (let n = 1; n <= 2; n += 1)
    for (const [id, range] of Object.entries(followerRanges)) map.set(`follower${n}_${id}`, range);
  for (let n = 1; n <= 6; n += 1) {
    map.set(`macro${n}`, [0, 100]);
    map.set(`macro${n}_polarity`, [0, 1]);
  }
  const targets = 26 + BAND_TARGETS.length * 6 + 50;
  for (let n = 1; n <= 50; n += 1) {
    map.set(`mod${n}_source`, [0, 16]);
    map.set(`mod${n}_target`, [0, targets - 1]);
    map.set(`mod${n}_amount`, [-100, 100]);
  }
  return map;
}

const PRESETS = [
  // ── Warmth: colour more than distortion ─────────────────────────────────────────────────────
  row(
    'Mix Bus Valve Warmth',
    'mix',
    ['mix bus', 'bus'],
    ['pop', 'soul'],
    'warm',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 5,
      bands: [{ style: S.valveStage }],
    }),
  ),
  row(
    'Mix Bus Reel Glue',
    'mix',
    ['mix bus', 'bus'],
    ['rock', 'pop'],
    'glued',
    [DRIVE, DYNAMICS, MIX],
    sat({
      drive: 4,
      bands: [{ style: S.reelWarm, dynamics: 25 }],
    }),
  ),
  row(
    'Mix Bus Iron Low Valve Top',
    'mix',
    ['mix bus', 'multiband'],
    ['hip-hop', 'pop'],
    'weighty',
    [LOW_DRIVE, HIGH_DRIVE, MIX],
    sat({
      drive: 0,
      at: [250],
      bands: [
        { style: S.ironThick, drive: 7 },
        { style: S.valveGlow, drive: 4 },
      ],
    }),
  ),
  row(
    'Master Three Band Polish',
    'master',
    ['master', 'multiband'],
    ['pop', 'edm'],
    'polished',
    [DRIVE, AIR_TOP, MIX],
    sat({
      drive: 0,
      at: [150, 4500],
      bands: [
        { style: S.ironFaint, drive: 3 },
        { style: S.reelHint, drive: 2 },
        { style: S.valveGlow, drive: 1, mix: 60 },
      ],
      air: 1,
      air_top: 20,
    }),
  ),
  row(
    'Master Tape Kiss',
    'master',
    ['master', 'mastering'],
    ['rock', 'pop'],
    'subtle',
    [DRIVE, MIX, OUTPUT],
    sat({
      drive: 6,
      bands: [{ style: S.reelClean, treble: -1, bass: 0.5 }],
    }),
  ),
  row(
    'Master Low End Iron',
    'master',
    ['master', 'multiband'],
    ['hip-hop', 'r&b'],
    'solid',
    [LOW_DRIVE, SPLIT, MIX],
    sat({
      drive: 0,
      at: [180],
      bands: [{ style: S.ironLush, drive: 6 }, { on: 0 }],
    }),
  ),
  row(
    'Vocal Valve Presence',
    'vocal',
    ['vocal', 'lead vocal'],
    ['pop', 'r&b'],
    'present',
    [DRIVE, PRESENCE, MIX],
    sat({
      drive: 7,
      bands: [{ style: S.valveStage, presence: 2.5, tilt: 1.5 }],
    }),
  ),
  row(
    'Vocal Silk Air',
    'vocal',
    ['vocal', 'lead vocal'],
    ['pop', 'r&b'],
    'airy',
    [AIR_BODY, AIR_TOP, DRIVE],
    sat({
      drive: 4,
      second: 30,
      third: 8,
      air: 1,
      air_body: 25,
      air_top: 45,
    }),
  ),
  row(
    'Vocal Smooth Tape',
    'vocal',
    ['vocal', 'backing vocal'],
    ['soul', 'jazz'],
    'smooth',
    [DRIVE, TREBLE, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.reelWarm, treble: -1.5 }],
    }),
  ),
  row(
    'Piano Warm Body',
    'keys',
    ['keys', 'piano'],
    ['jazz', 'ballad'],
    'warm',
    [DRIVE, BASS, MIX],
    sat({
      drive: 8,
      bands: [{ style: S.valveGlow, bass: 1.5 }],
    }),
  ),
  row(
    'Keys Iron Thicken',
    'keys',
    ['keys', 'electric piano'],
    ['soul', 'neo soul'],
    'thick',
    [LOW_DRIVE, HIGH_DRIVE, MIX],
    sat({
      drive: 0,
      at: [350],
      bands: [
        { style: S.ironThick, drive: 9 },
        { style: S.valveGlow, drive: 3 },
      ],
    }),
  ),
  row(
    'Bass Iron Growl',
    'bass',
    ['bass', 'bass guitar'],
    ['rock', 'funk'],
    'growling',
    [DRIVE, TONE, MIX],
    sat({
      drive: 10,
      bands: [{ style: S.ironLush, tilt: 3 }],
    }),
  ),
  row(
    'Bass Heard On Small Speakers',
    'bass',
    ['bass', 'multiband'],
    ['pop', 'hip-hop'],
    'audible',
    [HIGH_DRIVE, SPLIT, HIGH_MIX],
    sat({
      drive: 0,
      at: [160],
      bands: [{ on: 0 }, { style: S.valveBloom, drive: 14 }],
    }),
  ),
  row(
    'Drum Bus Tape Glue',
    'drums',
    ['drums', 'drum bus'],
    ['funk', 'soul'],
    'glued',
    [DRIVE, DYNAMICS, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.reelClean, dynamics: 30 }],
    }),
  ),
  row(
    'Acoustic Guitar Sheen',
    'guitar',
    ['guitar', 'acoustic guitar'],
    ['folk', 'country'],
    'sheen',
    [HIGH_DRIVE, AIR_TOP, MIX],
    sat({
      drive: 0,
      at: [2800],
      bands: [
        { style: S.valveGlow, drive: 2 },
        { style: S.harmonics, drive: 4 },
      ],
      air: 1,
      air_top: 35,
    }),
  ),
  row(
    'Pad Iron Weight',
    'keys',
    ['synth', 'pad'],
    ['ambient', 'cinematic'],
    'lush',
    [DRIVE, BASS, MIX],
    sat({
      drive: 9,
      bands: [{ style: S.ironLush, bass: 2, tilt: -2 }],
    }),
  ),
  row(
    'Even Harmonic Exciter',
    'mix',
    ['mix bus', 'exciter'],
    ['pop', 'any'],
    'bright',
    [SECOND, DRIVE, MIX],
    sat({
      drive: 8,
      second: 60,
      third: 0,
      tone: 5000,
    }),
  ),
  // ⚠ The third set NEGATIVE: the Harmonics style's small-signal slope is 1 + Σ wₙ·Tₙ′(0)
  // (−3 for the third, +5 for the fifth, −7 for the seventh) over 1 + Σ|wₙ|, so a positive third
  // turns everything under the normalising level down and leaves the peaks — an expander. A
  // negative third adds the same harmonic and leans the curve the way a soft clip does.
  row(
    'Odd Harmonic Edge',
    'vocal',
    ['vocal', 'exciter'],
    ['rock', 'pop'],
    'edgy',
    [THIRD, DRIVE, MIX],
    sat({
      drive: 6,
      second: 0,
      third: -40,
      tone: 2500,
    }),
  ),
  // ── Drive: grit and weight where it is wanted ───────────────────────────────────────────────
  row(
    'Drum Bus Crunch',
    'drums',
    ['drums', 'drum bus'],
    ['rock', 'hip-hop'],
    'crunchy',
    [DRIVE, MIX, OUTPUT],
    sat({
      drive: 12,
      mix: 70,
      bands: [{ style: S.softFirm }],
    }),
  ),
  row(
    'Kick Low Band Push',
    'drums',
    ['drums', 'kick'],
    ['trap', 'house'],
    'punchy',
    [LOW_DRIVE, SPLIT, MIX],
    sat({
      drive: 0,
      at: [140],
      bands: [
        { style: S.softHard, drive: 10 },
        { style: S.valveStage, drive: 2 },
      ],
    }),
  ),
  row(
    'Snare Crack And Bite',
    'drums',
    ['drums', 'snare'],
    ['rock', 'pop'],
    'cracking',
    [MID_DRIVE, TOP_DRIVE, MIX],
    sat({
      drive: 0,
      at: [220, 2600],
      bands: [
        { on: 0 },
        { style: S.ampCrunch, drive: 8, mix: 55 },
        { style: S.softFirm, drive: 8 },
      ],
    }),
  ),
  row(
    'Drums Parallel Smash',
    'drums',
    ['drums', 'drum bus'],
    ['hip-hop', 'rock'],
    'smashed',
    [DRIVE, DYNAMICS, MIX],
    sat({
      drive: 14,
      mix: 40,
      bands: [{ style: S.reelOverload, dynamics: 65 }],
    }),
  ),
  row(
    'Room Mic Grit',
    'drums',
    ['drums', 'room'],
    ['indie', 'garage'],
    'gritty',
    [DRIVE, TONE, MIX],
    sat({
      drive: 10,
      bands: [{ style: S.valveBreakup, tilt: -3, dynamics: 45 }],
    }),
  ),
  row(
    'Bass Fuzz Above The Low',
    'bass',
    ['bass', 'multiband'],
    ['rock', 'stoner'],
    'fuzzy',
    [HIGH_DRIVE, SPLIT, HIGH_MIX],
    sat({
      drive: 0,
      at: [220],
      bands: [
        { style: S.softLight, drive: -2 },
        { style: S.fuzzBox, drive: 4, mix: 60 },
      ],
    }),
  ),
  row(
    'Sub Kept Clean Grit Above',
    'low-end',
    ['sub bass', 'multiband'],
    ['trap', 'drill'],
    'gritty',
    [HIGH_DRIVE, SPLIT, HIGH_MIX],
    sat({
      drive: 0,
      at: [110],
      bands: [{ on: 0 }, { style: S.ampCrunch, drive: 10 }],
    }),
  ),
  row(
    'Bass Amp Sag',
    'bass',
    ['bass', 'bass guitar'],
    ['rock', 'funk'],
    'saggy',
    [HIGH_DRIVE, SPLIT, DRIVE],
    sat({
      drive: 0,
      at: [250],
      bands: [
        { style: S.ironFaint, drive: 2 },
        { style: S.ampSag, drive: 10, mid: 2 },
      ],
    }),
  ),
  row(
    'Bass Tape Overload',
    'bass',
    ['bass', 'synth bass'],
    ['hip-hop', 'r&b'],
    'saturated',
    [DRIVE, TONE, MIX],
    sat({
      drive: 9,
      bands: [{ style: S.reelOverload, tilt: -1.5 }],
    }),
  ),
  row(
    'Vocal Shout Drive',
    'vocal',
    ['vocal', 'lead vocal'],
    ['rock', 'punk'],
    'shouting',
    [DRIVE, TONE, MIX],
    sat({
      drive: 5,
      mix: 60,
      bands: [{ style: S.ampCrunch, tilt: 3 }],
    }),
  ),
  row(
    'Rap Vocal Edge',
    'vocal',
    ['vocal', 'rap vocal'],
    ['hip-hop', 'trap'],
    'edgy',
    [HIGH_DRIVE, HIGH_MIX, LOW_DRIVE],
    sat({
      drive: 0,
      at: [1800],
      bands: [
        { style: S.ironFaint, drive: 2, dynamics: 30 },
        { style: S.softHard, drive: 12, mix: 60 },
      ],
    }),
  ),
  row(
    'Synth Lead Bite',
    'keys',
    ['synth', 'lead'],
    ['edm', 'synthwave'],
    'biting',
    [DRIVE, MID, MIX],
    sat({
      drive: 10,
      bands: [{ style: S.valveBreakup, presence: 3, bass: -2 }],
    }),
  ),
  row(
    'Synth Bass Snarl',
    'bass',
    ['synth bass', 'multiband'],
    ['dubstep', 'edm'],
    'snarling',
    [MID_DRIVE, TOP_DRIVE, MIX],
    sat({
      drive: 0,
      at: [120, 1200],
      bands: [
        { style: S.softLight, drive: 2 },
        { style: S.ampFizz, drive: 2 },
        { style: S.waveFold, drive: 6, mix: 50 },
      ],
    }),
  ),
  row(
    'Mix Bus Loud And Dense',
    'mix',
    ['mix bus', 'multiband'],
    ['edm', 'pop'],
    'loud',
    [DRIVE, MIX, OUTPUT],
    sat({
      drive: 5,
      at: [150, 3000],
      bands: [
        { style: S.softFirm, drive: 2, dynamics: 30 },
        { style: S.softFirm, dynamics: 30 },
        { style: S.softLight, drive: -1 },
      ],
    }),
  ),
  row(
    'Electric Piano Bark',
    'keys',
    ['keys', 'electric piano'],
    ['funk', 'soul'],
    'barking',
    [DRIVE, MID, MIX],
    sat({
      drive: 12,
      bands: [{ style: S.smallCombo, mid: 2 }],
    }),
  ),
  // ── Amps: a clean guitar take through every amp the styles hold ─────────────────────────────
  row(
    'Clean Amp Chime',
    'guitar',
    ['guitar', 'clean guitar'],
    ['indie', 'pop'],
    'chiming',
    [DRIVE, TREBLE, MIX],
    sat({
      drive: 2,
      bands: [{ style: S.britChime }],
    }),
  ),
  row(
    'Warm Round Overdrive',
    'guitar',
    ['guitar', 'electric guitar'],
    ['blues', 'soul'],
    'round',
    [DRIVE, TONE, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.ampRound }],
    }),
  ),
  row(
    'Edge Of Breakup Combo',
    'guitar',
    ['guitar', 'electric guitar'],
    ['blues', 'country'],
    'breaking up',
    [DRIVE, BASS, TREBLE],
    sat({
      drive: 4,
      bands: [{ style: S.smallCombo }],
    }),
  ),
  row(
    'Crunch Rhythm Amp',
    'guitar',
    ['guitar', 'rhythm guitar'],
    ['rock', 'indie'],
    'crunchy',
    [DRIVE, MID, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.ampCrunch }],
    }),
  ),
  row(
    'Classic Rock Stack',
    'guitar',
    ['guitar', 'rhythm guitar'],
    ['rock', 'classic rock'],
    'driven',
    [DRIVE, MID, PRESENCE],
    sat({
      drive: 8,
      bands: [{ style: S.britRock }],
    }),
  ),
  row(
    'Big Open Crunch',
    'guitar',
    ['guitar', 'electric guitar'],
    ['rock', 'alternative'],
    'open',
    [DRIVE, BASS, PRESENCE],
    sat({
      drive: 6,
      bands: [{ style: S.bigStack }],
    }),
  ),
  row(
    'Smooth Lead Sustain',
    'guitar',
    ['guitar', 'lead guitar'],
    ['rock', 'fusion'],
    'singing',
    [DRIVE, MID, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.ampLead, mid: 2 }],
    }),
  ),
  row(
    'Fizzy Top Lead',
    'guitar',
    ['guitar', 'lead guitar'],
    ['punk', 'garage'],
    'fizzy',
    [DRIVE, TREBLE, MIX],
    sat({
      drive: 3,
      bands: [{ style: S.ampFizz, treble: -3 }],
    }),
  ),
  row(
    'Power Sag Chug',
    'guitar',
    ['guitar', 'rhythm guitar'],
    ['metal', 'rock'],
    'chugging',
    [DRIVE, BASS, MIX],
    sat({
      drive: 10,
      bands: [{ style: S.ampSag, bass: 2.5 }],
    }),
  ),
  row(
    'Modern High Gain Tight',
    'guitar',
    ['guitar', 'multiband'],
    ['metal', 'metalcore'],
    'tight',
    [HIGH_DRIVE, SPLIT, LOW_DRIVE],
    sat({
      drive: 0,
      at: [180],
      bands: [
        { style: S.softLight, drive: -3 },
        { style: S.heavyStack, drive: 4, mid: -2 },
      ],
    }),
  ),
  row(
    'Vintage Fuzz Pedal',
    'guitar',
    ['guitar', 'fuzz'],
    ['psychedelic', 'garage'],
    'fuzzy',
    [DRIVE, TONE, MIX],
    sat({
      drive: 0,
      bands: [{ style: S.fuzzBox }],
    }),
  ),
  row(
    'Octave Up Fuzz',
    'guitar',
    ['guitar', 'fuzz'],
    ['psychedelic', 'rock'],
    'octave',
    [DRIVE, TONE, MIX],
    sat({
      drive: 2,
      bands: [{ style: S.octaveFuzz, tilt: 2 }],
    }),
  ),
  row(
    'Dying Battery Fuzz',
    'guitar',
    ['guitar', 'fuzz'],
    ['garage', 'lo-fi'],
    'sputtering',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 4,
      bands: [{ style: S.starved, character: 65 }],
    }),
  ),
  row(
    'Two Band Rhythm Tightener',
    'guitar',
    ['guitar', 'multiband'],
    ['rock', 'pop punk'],
    'focused',
    [LOW_DRIVE, HIGH_DRIVE, SPLIT],
    sat({
      drive: 0,
      at: [260],
      bands: [
        { style: S.softLight, drive: 0 },
        { style: S.ampCrunch, drive: 8 },
      ],
    }),
  ),
  // ── Lo-fi: samplers, crushers, torn speakers, telephones and radios ─────────────────────────
  row(
    'Twelve Bit Sampler Drums',
    'drums',
    ['drums', 'lo-fi'],
    ['boom bap', 'hip-hop'],
    'gritty',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 2,
      bands: [{ style: S.twelveBit }],
    }),
  ),
  row(
    'Crushed Beat',
    'drums',
    ['drums', 'lo-fi'],
    ['lo-fi', 'electronic'],
    'crushed',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 8,
      mix: 60,
      bands: [{ style: S.bitCrush }],
    }),
  ),
  row(
    'Torn Speaker Vocal',
    'vocal',
    ['vocal', 'fx'],
    ['alternative', 'lo-fi'],
    'torn',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.tornCone, tilt: 2 }],
    }),
  ),
  row(
    'Telephone Band Only',
    'vocal',
    ['vocal', 'fx'],
    ['hip-hop', 'alternative'],
    'telephone',
    [MID_DRIVE, MIX],
    sat({
      drive: 0,
      at: [450, 3200],
      bands: [{ mute: 1 }, { style: S.softHard, drive: 10 }, { mute: 1 }],
    }),
  ),
  row(
    'Broken Radio Voice',
    'vocal',
    ['vocal', 'fx'],
    ['lo-fi', 'cinematic'],
    'broken',
    [DRIVE, CHARACTER, CUTOFF],
    sat({
      drive: 8,
      bands: [{ style: S.starved, character: 70 }],
      filter_on: 1,
      filter_cutoff: 3500,
      filter_resonance: 30,
    }),
  ),
  row(
    'Drop Grit Bass',
    'bass',
    ['bass', 'lo-fi'],
    ['dubstep', 'experimental'],
    'gritty',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 4,
      mix: 65,
      bands: [{ style: S.dropGrit }],
    }),
  ),
  row(
    'Dusty Sampled Keys',
    'keys',
    ['keys', 'lo-fi'],
    ['lo-fi', 'boom bap'],
    'dusty',
    [DRIVE, CUTOFF, MIX],
    sat({
      drive: 4,
      bands: [{ style: S.twelveBit, tilt: -3 }],
      filter_on: 1,
      filter_cutoff: 5000,
      filter_resonance: 15,
    }),
  ),
  row(
    'Smeared Pad',
    'keys',
    ['synth', 'pad'],
    ['ambient', 'experimental'],
    'smeared',
    [DRIVE, CHARACTER, MIX],
    sat({
      drive: 10,
      bands: [{ style: S.smear }],
    }),
  ),
  row(
    'Cheap Speaker Mix',
    'mix',
    ['mix bus', 'lo-fi'],
    ['lo-fi', 'indie'],
    'boxy',
    [DRIVE, ROOM, MIX],
    sat({
      drive: 4,
      bands: [{ style: S.softFirm }],
      convolution: 1,
      convolution_mix: 100,
    }),
    saturatorState({ corners: [IMPULSE.speakerBox] }),
  ),
  row(
    'Lo-Fi Loop Wash',
    'mix',
    ['mix bus', 'lo-fi'],
    ['lo-fi', 'chillhop'],
    'washed',
    [DRIVE, CUTOFF, band(1, 'Crush', 'x')],
    sat({
      drive: 6,
      bands: [{ style: S.reelOverload, b: S.twelveBit, x: 40 }],
      filter_on: 1,
      filter_cutoff: 3800,
      filter_resonance: 10,
    }),
  ),
  // ── Motion: drive that moves, free or with the audio ────────────────────────────────────────
  row(
    'Tremolo Drive',
    'guitar',
    ['guitar', 'modulated'],
    ['surf', 'indie'],
    'pulsing',
    [DRIVE, RATE, DEPTH],
    sat({
      drive: 4,
      bands: [{ style: S.smallCombo }],
      lfo: [{ rate: 5.5 }],
      mods: [[LFO(1), TARGET.band(1, 'level'), 8]],
    }),
  ),
  row(
    'Pulsing Bass Grit',
    'bass',
    ['bass', 'modulated'],
    ['dubstep', 'edm'],
    'pulsing',
    [HIGH_DRIVE, RATE, DEPTH],
    sat({
      drive: 0,
      at: [150],
      bands: [{ on: 0 }, { style: S.ampFizz, drive: 4, mix: 50 }],
      lfo: [{ rate: 3 }],
      mods: [[LFO(1), TARGET.band(2, 'mix'), 50]],
    }),
  ),
  row(
    'Drive Follows The Hits',
    'drums',
    ['drums', 'dynamic'],
    ['rock', 'hip-hop'],
    'reactive',
    [DRIVE, DEPTH, MIX],
    sat({
      drive: 2,
      bands: [{ style: S.valveBreakup }],
      follow: [{ attack: 2, release: 120, mode: 1 }],
      mods: [[FOLLOWER(1), TARGET.band(1, 'drive'), 35]],
    }),
  ),
  row(
    'Vocal Grit Rides The Level',
    'vocal',
    ['vocal', 'dynamic'],
    ['rock', 'alternative'],
    'reactive',
    [DRIVE, DEPTH, MIX],
    sat({
      drive: 4,
      bands: [{ style: S.ampCrunch, mix: 25 }],
      follow: [{ attack: 10, release: 250, gain: 0 }],
      mods: [[FOLLOWER(1), TARGET.band(1, 'mix'), 60]],
    }),
  ),
  row(
    'Envelope Swell Drive',
    'keys',
    ['keys', 'dynamic'],
    ['ambient', 'pop'],
    'swelling',
    [DRIVE, DEPTH, MIX],
    sat({
      drive: 0,
      bands: [{ style: S.valveBloom }],
      env: [{ attack: 150, decay: 400, sustain: 30, release: 300, threshold: -14, range: 6 }],
      mods: [[ENVELOPE(1), TARGET.band(1, 'drive'), 30]],
    }),
  ),
  row(
    'Slow Filter Sweep Drive',
    'keys',
    ['synth', 'modulated'],
    ['techno', 'house'],
    'sweeping',
    [CUTOFF, RESONANCE, DEPTH],
    sat({
      drive: 8,
      bands: [{ style: S.ampRound }],
      filter_on: 1,
      filter_cutoff: 1200,
      filter_resonance: 55,
      lfo: [{ rate: 0.12 }],
      mods: [[LFO(1), TARGET.cutoff, 30]],
    }),
  ),
  row(
    'Sweeping Wave Fold',
    'keys',
    ['synth', 'modulated'],
    ['experimental', 'edm'],
    'folding',
    [DRIVE, RATE, DEPTH],
    sat({
      drive: 2,
      bands: [{ style: S.waveFold }],
      lfo: [{ rate: 0.25 }],
      mods: [[LFO(1), TARGET.band(1, 'drive'), 25]],
    }),
  ),
  row(
    'Four Corner Morph',
    'keys',
    ['synth', 'modulated'],
    ['experimental', 'idm'],
    'morphing',
    [band(1, 'Blend X', 'x'), band(1, 'Blend Y', 'y'), DRIVE],
    sat({
      drive: 4,
      bands: [{ style: S.valveGlow, b: S.ampCrunch, c: S.waveFold, d: S.bitCrush, x: 50, y: 50 }],
      lfo: [{ rate: 0.2 }, { rate: 0.13 }],
      mods: [
        [LFO(1), TARGET.band(1, 'x'), 50],
        [LFO(2), TARGET.band(1, 'y'), 50],
      ],
    }),
  ),
  row(
    'Random Grit Steps',
    'drums',
    ['drums', 'modulated'],
    ['idm', 'glitch'],
    'random',
    [DRIVE, DEPTH, MIX],
    sat({
      drive: 2,
      bands: [{ style: S.softHard }],
      lfo: [{ rate: 0.5, smooth: 0 }],
      mods: [[LFO(1), TARGET.band(1, 'drive'), 30]],
    }),
    saturatorState({ lfos: [Array(16).fill('r')] }),
  ),
  row(
    'Stepped Grit Pattern',
    'drums',
    ['drums', 'modulated'],
    ['electronic', 'breakbeat'],
    'stepped',
    [DRIVE, DEPTH, RATE],
    sat({
      drive: 0,
      bands: [{ style: S.ampCrunch, mix: 60 }],
      lfo: [{ rate: 0.5, smooth: 5 }],
      mods: [[LFO(1), TARGET.band(1, 'drive'), 30]],
    }),
    saturatorState({ lfos: [[1, -1, -1, 0.3, 1, -1, 0.3, -1, 1, -1, -1, 0.3, 1, 0.6, -0.3, -1]] }),
  ),
  // ── Space and effects ───────────────────────────────────────────────────────────────────────
  row(
    'Ringing Snare Resonator',
    'drums',
    ['drums', 'fx'],
    ['electronic', 'trap'],
    'ringing',
    [FEEDBACK, RING, DRIVE],
    sat({
      drive: 6,
      bands: [{ style: S.softFirm, feedback: 45, ring: 220 }],
    }),
  ),
  row(
    'Metallic Feedback Ring',
    'drums',
    ['drums', 'fx'],
    ['industrial', 'techno'],
    'metallic',
    [FEEDBACK, RING, DRIVE],
    sat({
      drive: 8,
      bands: [{ style: S.waveFold, feedback: 60, ring: 1650 }],
    }),
  ),
  row(
    'Singing Resonant Filter',
    'keys',
    ['synth', 'fx'],
    ['acid', 'techno'],
    'resonant',
    [CUTOFF, RESONANCE, FILTER_DRIVE],
    sat({
      drive: 6,
      bands: [{ style: S.softFirm }],
      filter_on: 1,
      filter_cutoff: 1400,
      filter_resonance: 88,
      filter_drive: 6,
    }),
  ),
  row(
    'Octave Shadow',
    'keys',
    ['synth', 'fx'],
    ['electronic', 'ambient'],
    'octave',
    [DRIVE, band(1, 'Blend', 'mix'), MIX],
    sat({
      drive: 4,
      bands: [{ style: S.fullWave, mix: 35 }],
    }),
  ),
  row(
    'Sides Driven Centre Clean',
    'mix',
    ['mix bus', 'stereo'],
    ['electronic', 'pop'],
    'wide',
    [DRIVE, WIDTH_DRIVE, MIX],
    sat({
      drive: 6,
      channels: 1,
      bands: [{ style: S.valveBloom, driveBalance: 80 }],
    }),
  ),
  row(
    'Centre Weight Sides Clean',
    'mix',
    ['mix bus', 'stereo'],
    ['hip-hop', 'pop'],
    'focused',
    [DRIVE, WIDTH_DRIVE, MIX],
    sat({
      drive: 6,
      channels: 1,
      bands: [{ style: S.ironThick, driveBalance: -70 }],
    }),
  ),
  row(
    'Gated Burst Distortion',
    'drums',
    ['drums', 'fx'],
    ['eighties', 'synthwave'],
    'gated',
    [DRIVE, ROOM, MIX],
    sat({
      drive: 8,
      bands: [{ style: S.softHard }],
      convolution: 1,
      convolution_mix: 45,
    }),
    saturatorState({ corners: [IMPULSE.gatedBurst] }),
  ),
  row(
    'Spring Tank Grit',
    'guitar',
    ['guitar', 'fx'],
    ['surf', 'rockabilly'],
    'springy',
    [DRIVE, ROOM, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.smallCombo }],
      convolution: 1,
      convolution_mix: 30,
    }),
    saturatorState({ corners: [IMPULSE.coiledSpring] }),
  ),
  row(
    'Metal Pipe Voice',
    'vocal',
    ['vocal', 'fx'],
    ['industrial', 'experimental'],
    'metallic',
    [DRIVE, ROOM, MIX],
    sat({
      drive: 6,
      bands: [{ style: S.softFirm }],
      convolution: 1,
      convolution_mix: 70,
    }),
    saturatorState({ corners: [IMPULSE.metalPipe] }),
  ),
  row(
    'Small Room Then Drive',
    'drums',
    ['drums', 'room'],
    ['indie', 'rock'],
    'roomy',
    [DRIVE, ROOM, MIX],
    sat({
      drive: 8,
      order: 1,
      bands: [{ style: S.valveBreakup }],
      convolution: 1,
      convolution_mix: 35,
    }),
    saturatorState({ corners: [IMPULSE.smallRoom] }),
  ),
  row(
    'Impulse Morph Box',
    'keys',
    ['synth', 'fx'],
    ['experimental', 'ambient'],
    'morphing',
    [knob('Morph X', 'convolution_x'), knob('Morph Y', 'convolution_y'), ROOM],
    sat({
      drive: 4,
      bands: [{ style: S.valveGlow }],
      convolution: 1,
      convolution_mix: 50,
      convolution_x: 50,
      convolution_y: 30,
      lfo: [{ rate: 0.15 }],
      mods: [[LFO(1), TARGET.convolutionX, 50]],
    }),
    saturatorState({
      corners: [IMPULSE.speakerBox, IMPULSE.metalPipe, IMPULSE.brightPlate, IMPULSE.coiledSpring],
    }),
  ),
  row(
    'Expanded Drum Snap',
    'drums',
    ['drums', 'drum bus'],
    ['pop', 'funk'],
    'snappy',
    [DRIVE, DYNAMICS, MIX],
    sat({
      drive: 5,
      bands: [{ style: S.softFirm, dynamics: -60, presence: 1.5 }],
    }),
  ),
  row(
    'Pumping Saturation',
    'drums',
    ['drums', 'fx'],
    ['house', 'edm'],
    'pumping',
    [DRIVE, DYNAMICS, MIX],
    sat({
      drive: 8,
      bands: [{ style: S.reelOverload, dynamics: 85 }],
    }),
  ),
  row(
    'Six Band Spread',
    'mix',
    ['mix bus', 'multiband'],
    ['electronic', 'pop'],
    'detailed',
    [DRIVE, MIX, OUTPUT],
    sat({
      drive: 2,
      at: [100, 400, 1500, 5000, 11000],
      bands: [
        { style: S.ironThick, drive: 3 },
        { style: S.valveBloom },
        { style: S.reelWarm },
        { style: S.softLight, drive: 1 },
        { style: S.valveGlow, drive: 2 },
        { style: S.harmonics, drive: 2 },
      ],
    }),
  ),
];

/**
 * ⛔ **The least distinct, cut to the count** (81 were composed): the gate's own distance, the
 * closest pairs first, each named with the preset it came nearest (`[name, nearest]`). None was a
 * copy; each was the nearer of its pair to the rest of the library.
 */
const LEAST_DISTINCT = [
  ['Master Tape Kiss', 'Mix Bus Valve Warmth'],
  ['Bass Tape Overload', 'Bass Iron Growl'],
  ['Pad Iron Weight', 'Keys Iron Thicken'],
  // Its envelope barely moves the drive on the keys phrase's held chords: in time it measured
  // nearly the plain valve bus (0.84 of the gate's unit).
  ['Envelope Swell Drive', 'Mix Bus Valve Warmth'],
];

export default {
  device: 'saturator',
  category: 'mix',
  count: 77,
  controls: controls(),
  dry: { mix: 0 },
  note: "Wavelyne Saturator's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: without(PRESETS, LEAST_DISTINCT),
};

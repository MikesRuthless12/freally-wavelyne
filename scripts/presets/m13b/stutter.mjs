/**
 * ⛔ **Wavelyne Stutter's factory library** — its primary reference's count, 400 (the
 * register's `glitch` row: the step-effect reference's stated "over 400"; the modular glitch
 * reference publishes none).
 *
 * ▶ **The character of a Stutter preset is its step pattern**, which is the device's data, not
 * its controls (`StutterState`, the `STS1` blob). So every preset here is two things: the lanes'
 * controls (a repeat's size and its ramp, a gate's pattern, a stop's time, a ring's carrier, a
 * tuned comb's chord …) and the pattern that switches the lanes on, step by step, written in
 * `stutter-patterns.mjs` in the device's own blob — the gate renders what a user loads.
 *
 * Composed by lane, then by combination, the way the class is browsed: **rolls** (the repeat at
 * every size, ramping, slowing, pitched), **reverses**, **gates**, **tape stops and starts**,
 * **half time**, **scratches**, **pitch steps**, **shuffles**, **ring**, **crush**, **distortion**,
 * **filters and vowels**, **phaser and modulation**, **delay and reverb throws**, **tuned
 * combs**, **spectral lines**, **level chops** — each at the placements a producer draws (the
 * last beat, the backbeat, the offbeats, the second half, a fill) — then **multi-lane
 * combinations by genre**, and the **random layer** the device always had.
 *
 * Rendered through the drum phrase (a kit in a room): a drum loop is what a step glitch is put
 * across first. Every pattern preset turns the random layer off (Density 0), so what plays is
 * the pattern; the random-layer presets draw no pattern.
 *
 * ⚠ Choice controls are set by their index. Divisions (Step Length, the lanes' sizes): 1 bar 0,
 * 1/2 1, 1/4 2, 1/8 3, 1/8T 4, 1/16 5, 1/16T 6, 1/32 7, 1/32T 8, 1/64 9; Repeat End: Same 0, then
 * the divisions from 1. Mix Law: Linear 0, Equal Power 1, Dry + Wet 2, Wet Only 3. Lane Filter
 * Type (the hosted filter's mode): Low pass 0, Band pass 1, High pass 2, Notch 3.
 */

import { base64, knob, row, without } from './row.mjs';
import { blob } from './stutter-patterns.mjs';

const D = {
  bar: 0,
  '1/2': 1,
  '1/4': 2,
  '1/8': 3,
  '1/8T': 4,
  '1/16': 5,
  '1/16T': 6,
  '1/32': 7,
  '1/32T': 8,
  '1/64': 9,
};
const SAID = {
  '1/4': 'Quarter',
  '1/8': 'Eighth',
  '1/8T': 'Triplet',
  '1/16': 'Sixteenth',
  '1/16T': 'Sixteenth Triplet',
  '1/32': 'Thirty-Second',
  '1/32T': 'Fast Triplet',
  '1/64': 'Sixty-Fourth',
};

/** ⛔ Where a lane plays in the bar: the placements a producer draws (sixteen sixteenths). */
const PLACES = {
  'Last Beat': '------------x===',
  'Last Eighth': '--------------x=',
  Backbeat: '----x===----x===',
  'Second Half': '--------x=======',
  Offbeats: '--x---x---x---x-',
  'Every Eighth': 'x-x-x-x-x-x-x-x-',
  Fill: '--------x===x=x=',
  Syncopated: '---x==x====x==x-',
  'Whole Bar': 'x===============',
  'Beat Three': '--------x===----',
  Pickup: '-----------x=x=x',
  'Bar Ends': '------x=------x=',
};

const MIX = knob('Mix', 'mix');
const OUT = knob('Output', 'output');
const SWING = knob('Swing', 'swing');
const STEP = knob('Step Length', 'step_length');

/**
 * ⛔ **One pattern preset**: its controls (the random layer off, the mix full) and its lanes,
 * pattern 1 of the bank; `extra` patterns 2 … go after it, for the notes to pick.
 */
function patterned(name, kind, genre, character, macros, set, lanes, extra = {}) {
  const { mixers = {}, more = [], order = null } = extra;
  return row(
    name,
    kind,
    genre,
    character,
    macros,
    { density: 0, mix: 100, ...set },
    base64(
      blob({
        patterns: [{ seed: 0, lanes }, ...more.map((m) => ({ seed: 0, lanes: m }))],
        mixers,
        order,
      }),
    ),
  );
}

// ─────────────────────────────────────────────────────────────────────────────
// Rolls
// ─────────────────────────────────────────────────────────────────────────────

const ROLL_SIZES = ['1/16', '1/32', '1/8T', '1/16T', '1/8'];
/** ⚠ A roll as long as its block repeats nothing: an eighth roll is never put on the pickup's eighths. */
const ROLL_PLACES = ['Last Beat', 'Backbeat', 'Fill', 'Pickup'];
function rolls() {
  return ROLL_SIZES.flatMap((size, s) =>
    ROLL_PLACES.filter((place) => !(size === '1/8' && place === 'Pickup')).map((place, p) =>
      patterned(
        `${SAID[size]} Roll ${place}`,
        ['roll', 'repeat'],
        [
          ['edm', 'trap'],
          ['drum and bass', 'jungle'],
          ['house', 'techno'],
          ['hip hop', 'trap'],
        ][(s + p) % 4],
        ['rolling', 'stuttering', 'driving'][(s + p) % 3],
        [knob('Repeat Size', 'repeat_size'), MIX, SWING],
        { repeat_size: D[size], repeat_decay: [0, 10, 20][(s + p) % 3] },
        { repeat: PLACES[place] },
      ),
    ),
  );
}

const RAMPS = [
  ['Accelerating Roll', '1/8', '1/64', 0, 0, 'Last Beat'],
  ['Accelerating Roll Bar End', '1/16', '1/64', 0, 0, 'Second Half'],
  ['Slowing Roll', '1/32', '1/8', 0, 0, 'Last Beat'],
  ['Rising Pitch Roll', '1/16', '1/32', 7, 0, 'Last Beat'],
  ['Falling Pitch Roll', '1/16', 'Same', -5, 0, 'Second Half'],
  ['Decaying Roll', '1/16', 'Same', 0, 0, 'Backbeat', 60],
  ['Speeding Roll Half Speed', '1/16', 'Same', 0, 0, 'Last Beat', 0, 0.5],
  ['Double Speed Roll', '1/8', 'Same', 0, 0, 'Fill', 0, 2],
  ['Alternate Direction Roll', '1/16', 'Same', 0, 1, 'Backbeat'],
  ['Back Runs Roll', '1/8', 'Same', 0, 3, 'Second Half'],
  ['Slowing Pattern Roll', '1/16', 'Same', 0, 4, 'Last Beat'],
  ['Quickening Pattern Roll', '1/8', 'Same', 0, 5, 'Last Beat'],
  ['Scattered Roll', '1/16', 'Same', 0, 6, 'Fill', 0, 1, 70],
  ['Lopsided Roll', '1/8T', 'Same', 0, 7, 'Backbeat'],
  ['Backward Roll', '1/16', 'Same', 0, 8, 'Last Beat'],
  ['Endless Loop Capture', '1/4', 'Same', 0, 0, 'Second Half', 0, 1, 0, 1],
  ['Previous Beat Repeat', '1/4', 'Same', 0, 0, 'Backbeat', 0, 1, 0, 2],
  ['Bar Hold Repeat', 'bar', 'Same', 0, 0, 'Whole Bar', 0, 1, 0, 1],
  ['Riser Snare Roll', '1/8', '1/64', 12, 0, 'Second Half', 0, 1, 0, 0],
  ['Trap Hat Roll Triplets', '1/16T', '1/32T', 0, 0, 'Offbeats'],
].map(
  ([name, size, end, pitch, pattern, place, decay = 0, speed = 1, scatter = 0, capture = 0], at) =>
    patterned(
      name,
      ['roll', 'repeat'],
      [
        ['edm', 'big room'],
        ['trap', 'drill'],
        ['idm', 'glitch'],
      ][at % 3],
      ['building', 'rolling', 'glitchy'][at % 3],
      [knob('Repeat Size', 'repeat_size'), knob('Repeat Pitch', 'repeat_pitch'), MIX],
      {
        repeat_size: D[size],
        repeat_end: end === 'Same' ? 0 : D[end] + 1,
        repeat_pitch: pitch,
        repeat_pattern: pattern,
        repeat_decay: decay,
        repeat_speed: speed,
        repeat_scatter: scatter,
        repeat_capture: capture,
      },
      { repeat: PLACES[place] },
    ),
);

// ─────────────────────────────────────────────────────────────────────────────
// One lane each, at its placements
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ A lane put to several placements, each with its own settings: `[place, set, words, mixer]`
 * (the lane's mixer, where a lane's own gain needs taming: a drive's, a formant's).
 */
function laneFamily(lane, kind, word, genre, characters, macros, placements) {
  return placements.map(([place, set, suffix = place, mixer = null], at) =>
    patterned(
      `${word} ${suffix}`,
      kind,
      genre[at % genre.length],
      characters[at % characters.length],
      macros,
      set,
      { [lane]: PLACES[place] ?? place },
      mixer ? { mixers: { [lane]: mixer } } : {},
    ),
  );
}

/**
 * ⛔ A drive lane's level brought back toward where it came in: half its drive past 6 dB, as a
 * gain (a clipped signal grows far less than its drive, so the whole drive back would bury it).
 */
const madeUp = (driveDb) => ({ volume: Math.min(1, Math.max(0.05, 10 ** (-(driveDb - 6) / 40))) });

const REVERSES = laneFamily(
  'reverse',
  ['reverse', 'glitch'],
  'Reverse',
  [
    ['hip hop', 'trap'],
    ['edm', 'future bass'],
    ['idm', 'glitch'],
  ],
  ['backwards', 'sucking', 'swirling'],
  [knob('Reverse Size', 'reverse_size'), MIX, SWING],
  [
    ['Last Beat', { reverse_size: D['1/4'] }],
    ['Backbeat', { reverse_size: D['1/8'] }],
    ['Second Half', { reverse_size: D['1/2'] }],
    ['Offbeats', { reverse_size: D['1/16'] }],
    ['Fill', { reverse_size: D['1/8'], reverse_mode: 1 }, 'Back And Forth Fill'],
    ['Whole Bar', { reverse_size: D.bar }, 'Whole Bar Backwards'],
    ['Every Eighth', { reverse_size: D['1/16'], reverse_mode: 1 }, 'Eighth Flips'],
    ['Syncopated', { reverse_size: D['1/8T'] }, 'Syncopated Triplets'],
    ['Beat Three', { reverse_size: D['1/4'], reverse_mode: 1 }, 'Beat Three Rock'],
    ['Pickup', { reverse_size: D['1/32'] }, 'Pickup Tiny'],
    ['Bar Ends', { reverse_size: D['1/8'] }, 'Bar End Flips'],
    ['Last Eighth', { reverse_size: D['1/8'] }, 'Last Eighth'],
  ],
);

/** The gate lane's sixteen steps as bits (step 1 the lowest). */
const bits = (steps) => [...steps].reduce((m, c, i) => m + (c === 'x' ? 2 ** i : 0), 0);
const GATES = laneFamily(
  'gate',
  ['gate', 'chop'],
  'Chop',
  [
    ['trance', 'edm'],
    ['house', 'techno'],
    ['dubstep', 'trap'],
  ],
  ['choppy', 'tight', 'rhythmic'],
  [knob('Gate Rate', 'gate_rate'), knob('Gate Smooth', 'gate_smooth'), MIX],
  [
    [
      'Whole Bar',
      { gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/32'] },
      'Thirty-Seconds Bar',
    ],
    [
      'Second Half',
      { gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/64'] },
      'Buzz Second Half',
    ],
    [
      'Last Beat',
      { gate_pattern: bits('xx-xx-xx-xx-xx-x'), gate_rate: D['1/32'] },
      'Gallop Last Beat',
    ],
    [
      'Backbeat',
      { gate_pattern: bits('x--x--x--x--x--x'), gate_rate: D['1/32T'] },
      'Triplet Backbeat',
    ],
    ['Whole Bar', { gate_pattern: bits('xxx-xxx-xxx-xxx-'), gate_rate: D['1/16'] }, 'Pulse Bar'],
    [
      'Whole Bar',
      { gate_pattern: bits('x-xx-x-xx-x-xx-x'), gate_rate: D['1/16'], gate_smooth: 4 },
      'Soft Skip Bar',
    ],
    ['Fill', { gate_pattern: bits('x---x---x-x-xxxx'), gate_rate: D['1/32'] }, 'Build Fill'],
    ['Offbeats', { gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/64'] }, 'Offbeat Clips'],
    [
      'Whole Bar',
      { gate_pattern: bits('x--x--x-x--x--x-'), gate_rate: D['1/16'], gate_smooth: 2 },
      'Three Three Two',
    ],
    ['Whole Bar', { gate_pattern: bits('xx-x-xx-x-xx-x-x'), gate_rate: D['1/16'] }, 'Broken Bar'],
    [
      'Second Half',
      { gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/16T'] },
      'Triplet Second Half',
    ],
    [
      'Whole Bar',
      { gate_pattern: bits('x---------------'), gate_rate: D['1/16'], gate_smooth: 10 },
      'Stab Each Bar',
    ],
    ['Pickup', { gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/64'] }, 'Pickup Buzz'],
    [
      'Syncopated',
      { gate_pattern: bits('xx--xx--xx--xx--'), gate_rate: D['1/32'] },
      'Syncopated Stutter',
    ],
  ],
);

const STOPS = laneFamily(
  'tapeStop',
  ['tape stop', 'fx'],
  'Tape',
  [
    ['hip hop', 'trap'],
    ['edm', 'dubstep'],
    ['funk', 'breaks'],
  ],
  ['slowing', 'dramatic', 'mechanical'],
  [knob('Stop Time', 'stop_time'), knob('Stop Curve', 'stop_curve'), MIX],
  [
    ['Last Beat', { stop_time: 100, stop_order: 0 }, 'Stop Last Beat'],
    ['Second Half', { stop_time: 100, stop_order: 0, stop_curve: 40 }, 'Stop Second Half'],
    ['Backbeat', { stop_time: 70, stop_order: 0 }, 'Stop Backbeat'],
    ['Last Beat', { start_time: 100, stop_order: 1 }, 'Start Last Beat'],
    ['Second Half', { stop_time: 50, start_time: 50, stop_order: 2 }, 'Stop Then Start Half'],
    [
      'Backbeat',
      { stop_time: 50, start_time: 50, stop_order: 3, stop_curve: -40 },
      'Start Then Stop Backbeat',
    ],
    ['Last Eighth', { stop_time: 100, stop_order: 0, stop_curve: -60 }, 'Brake Last Eighth'],
    ['Whole Bar', { stop_time: 100, stop_order: 0, stop_curve: 20 }, 'Power Down Bar'],
    ['Fill', { stop_time: 60, start_time: 40, stop_order: 2 }, 'Wind Down Fill'],
    ['Offbeats', { stop_time: 100, stop_order: 0, stop_curve: 60 }, 'Stop Offbeat Drops'],
    ['Bar Ends', { stop_time: 80, stop_order: 0 }, 'Stop Bar Ends'],
    ['Pickup', { start_time: 60, stop_order: 1, stop_curve: 30 }, 'Spin Up Pickup'],
  ],
);

const HALVES = laneFamily(
  'halfTime',
  ['half time', 'stretch'],
  'Stretch',
  [
    ['dubstep', 'trap'],
    ['ambient', 'experimental'],
    ['hip hop', 'phonk'],
  ],
  ['slowed', 'smeared', 'heavy'],
  [knob('Stretch Speed', 'stretch_speed'), knob('Stretch Grain', 'stretch_grain'), MIX],
  [
    ['Second Half', { stretch_speed: 0.5 }, 'Half Speed Second Half'],
    ['Last Beat', { stretch_speed: 0.5, stretch_grain: 40 }, 'Half Speed Last Beat'],
    ['Whole Bar', { stretch_speed: 0.5, stretch_grain: 80 }, 'Half Speed Bar'],
    ['Backbeat', { stretch_speed: 0.25, stretch_grain: 60 }, 'Quarter Speed Backbeat'],
    [
      'Second Half',
      { stretch_speed: 0.75, stretch_grain: 50, stretch_window: 2 },
      'Drag Second Half',
    ],
    [
      'Whole Bar',
      { stretch_speed: 0.25, stretch_grain: 150, stretch_jitter: 40, stretch_window: 3 },
      'Smear Bar',
    ],
    [
      'Fill',
      { stretch_speed: 0.5, stretch_grain: 20, stretch_jitter: 60, stretch_window: 1 },
      'Grainy Fill',
    ],
    [
      'Syncopated',
      { stretch_speed: 0.66, stretch_grain: 70, stretch_window: 6 },
      'Syncopated Drag',
    ],
    [
      'Last Beat',
      { stretch_speed: 0.25, stretch_grain: 200, stretch_window: 4 },
      'Freeze Last Beat',
    ],
    ['Offbeats', { stretch_speed: 0.5, stretch_grain: 30, stretch_window: 5 }, 'Offbeat Smears'],
  ],
);

const SCRATCHES = laneFamily(
  'scratch',
  ['scratch', 'turntable'],
  'Scratch',
  [
    ['hip hop', 'turntablism'],
    ['breaks', 'big beat'],
    ['drum and bass', 'jungle'],
  ],
  ['scratchy', 'cutting', 'playful'],
  [knob('Scratch Amount', 'scratch_amount'), knob('Scratch Speed', 'scratch_speed'), MIX],
  [
    ['Last Beat', { scratch_amount: 120, scratch_speed: 2, scratch_curve: 0 }, 'Baby Last Beat'],
    ['Backbeat', { scratch_amount: 80, scratch_speed: 4, scratch_curve: 1 }, 'Chirp Backbeat'],
    [
      'Second Half',
      { scratch_amount: 200, scratch_speed: 2, scratch_curve: 2 },
      'Drag Second Half',
    ],
    [
      'Fill',
      { scratch_amount: 150, scratch_speed: 6, scratch_curve: 3, scratch_fader: 0 },
      'Hand Fill Cut',
    ],
    [
      'Offbeats',
      { scratch_amount: 60, scratch_speed: 3, scratch_curve: 0, scratch_fader: 0 },
      'Offbeat Stabs',
    ],
    [
      'Whole Bar',
      { scratch_amount: 100, scratch_speed: 2, scratch_curve: 4, scratch_position: 60 },
      'Held Record Bar',
    ],
    [
      'Syncopated',
      { scratch_amount: 90, scratch_speed: 8, scratch_curve: 1, scratch_fader: 0 },
      'Transformer Cuts',
    ],
    ['Pickup', { scratch_amount: 250, scratch_speed: 4, scratch_curve: 3 }, 'Rewind Pickup'],
    ['Bar Ends', { scratch_amount: 180, scratch_speed: 2, scratch_curve: 0 }, 'Bar End Scrubs'],
  ],
);

const PITCHES = laneFamily(
  'pitch',
  ['pitch', 'glitch'],
  'Pitch',
  [
    ['edm', 'future bass'],
    ['hip hop', 'trap'],
    ['idm', 'glitch'],
  ],
  ['bending', 'playful', 'dramatic'],
  [knob('Pitch Shift', 'pitch_shift'), knob('Pitch Glide', 'pitch_glide'), MIX],
  [
    ['Last Beat', { pitch_shift: 12 }, 'Octave Up Last Beat'],
    ['Last Beat', { pitch_shift: -12 }, 'Octave Down Last Beat'],
    ['Backbeat', { pitch_shift: 7 }, 'Fifth Up Backbeat'],
    ['Backbeat', { pitch_shift: -5 }, 'Fourth Down Backbeat'],
    ['Second Half', { pitch_shift: -12, pitch_glide: 80 }, 'Dive Second Half'],
    ['Second Half', { pitch_shift: 12, pitch_glide: 80 }, 'Climb Second Half'],
    ['Offbeats', { pitch_shift: 24 }, 'Chipmunk Offbeats'],
    ['Fill', { pitch_shift: -24, pitch_glide: 40 }, 'Monster Fill'],
    ['Every Eighth', { pitch_shift: 3 }, 'Minor Third Eighths'],
    ['Syncopated', { pitch_shift: -7, pitch_glide: 30 }, 'Syncopated Fifth Drop'],
    ['Pickup', { pitch_shift: 5, pitch_glide: 60 }, 'Pickup Rise'],
    ['Bar Ends', { pitch_shift: -3 }, 'Bar End Detune'],
  ],
);

const SHUFFLES = laneFamily(
  'shuffle',
  ['shuffle', 'glitch'],
  'Shuffle',
  [
    ['idm', 'glitch'],
    ['breaks', 'jungle'],
    ['experimental', 'electronica'],
  ],
  ['chaotic', 'random', 'glitchy'],
  [knob('Shuffle Chance', 'shuffle_chance'), knob('Shuffle Reverse', 'shuffle_reverse'), MIX],
  [
    ['Whole Bar', { shuffle_chance: 50 }, 'Bar Gentle'],
    ['Whole Bar', { shuffle_chance: 90, shuffle_repeat: 40, shuffle_reverse: 40 }, 'Bar Wild'],
    ['Second Half', { shuffle_chance: 80, shuffle_min: 30, shuffle_max: 120 }, 'Short Slices Half'],
    [
      'Second Half',
      { shuffle_chance: 70, shuffle_min: 200, shuffle_max: 600, shuffle_range: 2 },
      'Long Slices Half',
    ],
    ['Fill', { shuffle_chance: 100, shuffle_repeat: 60, shuffle_reverse: 10 }, 'Repeat Heavy Fill'],
    ['Backbeat', { shuffle_chance: 100, shuffle_reverse: 80 }, 'Reverse Heavy Backbeat'],
    [
      'Whole Bar',
      { shuffle_chance: 60, shuffle_range: 8, shuffle_min: 60, shuffle_max: 250 },
      'Far Reach Bar',
    ],
    ['Offbeats', { shuffle_chance: 100, shuffle_min: 20, shuffle_max: 60 }, 'Offbeat Splinters'],
  ],
).map((p, at) => ({ ...p, set: { ...p.set, seed: 4000 + at } }));

const RINGS = laneFamily(
  'ring',
  ['ring', 'tone'],
  'Ring',
  [
    ['industrial', 'techno'],
    ['idm', 'experimental'],
    ['sci-fi', 'sound design'],
  ],
  ['metallic', 'robotic', 'alien'],
  [knob('Ring Frequency', 'ring_frequency'), knob('Ring Depth', 'ring_depth'), MIX],
  [
    ['Backbeat', { ring_frequency: 220 }, 'Bell Backbeat'],
    ['Second Half', { ring_frequency: 80, ring_shape: 1 }, 'Low Growl Half'],
    ['Last Beat', { ring_frequency: 1200, ring_shape: 0 }, 'Robot Last Beat'],
    ['Offbeats', { ring_frequency: 440, ring_shape: 3 }, 'Square Offbeats'],
    ['Whole Bar', { ring_frequency: 30, ring_depth: 80 }, 'Tremble Bar'],
    ['Fill', { ring_frequency: 600, ring_lfo_rate: 4, ring_lfo_amount: 80 }, 'Siren Fill'],
    ['Whole Bar', { ring_frequency: 150, ring_spread: 90, ring_depth: 60 }, 'Wide Ring Bar'],
    ['Syncopated', { ring_frequency: 300, ring_follow: 70, ring_shape: 2 }, 'Following Saw'],
    ['Every Eighth', { ring_frequency: 2500, ring_depth: 70 }, 'Glass Eighths'],
    [
      'Pickup',
      { ring_frequency: 50, ring_shape: 3, ring_lfo_rate: 10, ring_lfo_amount: 60 },
      'Engine Pickup',
    ],
  ],
);

const CRUSHES = laneFamily(
  'crush',
  ['crush', 'lo-fi'],
  'Crush',
  [
    ['hip hop', 'lo-fi'],
    ['chiptune', 'electro'],
    ['dubstep', 'riddim'],
  ],
  ['crunchy', 'digital', 'gritty'],
  [knob('Crush Bits', 'crush_bits'), knob('Crush Rate', 'crush_rate'), MIX],
  [
    ['Backbeat', { crush_bits: 6, crush_rate: 8000 }, 'Backbeat Crunch'],
    ['Second Half', { crush_bits: 4, crush_rate: 4000, crush_drive: 6 }, 'Second Half Smash'],
    ['Offbeats', { crush_bits: 8, crush_rate: 12000, crush_bit_mode: 1 }, 'Offbeat Steps'],
    ['Whole Bar', { crush_bits: 10, crush_rate: 16000, crush_rate_mode: 3 }, 'Bar Grit'],
    ['Last Beat', { crush_bits: 2, crush_rate: 2000, crush_bit_mode: 3 }, 'Last Beat Destroy'],
    ['Fill', { crush_bits: 5, crush_rate: 6000, crush_bit_mode: 4 }, 'Difference Fill'],
    ['Every Eighth', { crush_bits: 6, crush_rate: 3000, crush_rate_mode: 1 }, 'Eighth By Level'],
    [
      'Syncopated',
      { crush_bits: 3, crush_rate: 10000, crush_bit_mode: 2, crush_drive: 10 },
      'Syncopated Loud Steps',
    ],
    ['Pickup', { crush_bits: 4, crush_rate: 1000, crush_rate_mode: 2 }, 'Pickup Fade'],
  ],
);

const DISTORTIONS = laneFamily(
  'distortion',
  ['distortion', 'drive'],
  'Drive',
  [
    ['rock', 'punk'],
    ['techno', 'industrial'],
    ['dubstep', 'riddim'],
  ],
  ['distorted', 'aggressive', 'saturated'],
  [knob('Distortion Drive', 'distortion_drive'), knob('Distortion Tone', 'distortion_tone'), MIX],
  [
    ['Backbeat', { distortion_mode: 0, distortion_drive: 18 }, 'Clip Backbeat', madeUp(18)],
    [
      'Second Half',
      { distortion_mode: 1, distortion_drive: 24, distortion_tone: 5000 },
      'Shaper Second Half',
      madeUp(24),
    ],
    ['Last Beat', { distortion_mode: 2, distortion_drive: 20 }, 'Fold Last Beat', madeUp(20)],
    ['Offbeats', { distortion_mode: 3, distortion_drive: 16 }, 'Shifter Offbeats', madeUp(16)],
    [
      'Whole Bar',
      { distortion_mode: 1, distortion_drive: 10, distortion_tone: 12000 },
      'Warm Bar',
      madeUp(10),
    ],
    [
      'Fill',
      { distortion_mode: 0, distortion_drive: 30, distortion_tone: 3000 },
      'Fuzz Fill',
      madeUp(30),
    ],
    [
      'Every Eighth',
      { distortion_mode: 2, distortion_drive: 12, distortion_tone: 9000 },
      'Folded Eighths',
      madeUp(12),
    ],
    [
      'Syncopated',
      { distortion_mode: 3, distortion_drive: 28, distortion_tone: 6000 },
      'Syncopated Shift',
      madeUp(28),
    ],
  ],
);

const FILTERS = laneFamily(
  'filter',
  ['filter', 'tone'],
  'Filter',
  [
    ['house', 'techno'],
    ['dubstep', 'trap'],
    ['funk', 'disco'],
  ],
  ['filtered', 'resonant', 'vocal'],
  [knob('Lane Cutoff', 'lane_cutoff'), knob('Lane Resonance', 'lane_resonance'), MIX],
  [
    [
      'Backbeat',
      { lane_filter_type: 0, lane_cutoff: 600, lane_resonance: 40 },
      'Low Pass Backbeat',
    ],
    [
      'Second Half',
      { lane_filter_type: 2, lane_cutoff: 1500, lane_resonance: 30 },
      'High Pass Second Half',
    ],
    [
      'Offbeats',
      { lane_filter_type: 1, lane_cutoff: 1200, lane_resonance: 60 },
      'Band Pass Offbeats',
    ],
    [
      'Last Beat',
      { lane_filter_type: 3, lane_cutoff: 900, lane_resonance: 50 },
      'Notch Last Beat',
      { volume: 0.6 },
    ],
    ['Whole Bar', { lane_filter_type: 0, lane_cutoff: 300, lane_resonance: 70 }, 'Muffled Bar'],
    [
      'Every Eighth',
      { lane_filter_type: 2, lane_cutoff: 3000, lane_resonance: 20 },
      'Thin Eighths',
    ],
    ['Fill', { lane_filter_type: 1, lane_cutoff: 2500, lane_resonance: 80 }, 'Screaming Fill'],
    ['Backbeat', { vowel: 0, vowel_blend: 100 }, 'Vowel Ah Backbeat', { volume: 0.4 }],
    ['Second Half', { vowel: 3, vowel_blend: 100 }, 'Vowel Oh Second Half', { volume: 0.2 }],
    ['Offbeats', { vowel: 2, vowel_blend: 80 }, 'Vowel Ee Offbeats', { volume: 0.4 }],
    ['Syncopated', { vowel: 4, vowel_blend: 100 }, 'Vowel Oo Syncopated', { volume: 0.35 }],
    [
      'Whole Bar',
      { vowel: 8, vowel_blend: 60, lane_filter_type: 0, lane_cutoff: 2000 },
      'Talking Bar',
      { volume: 0.5 },
    ],
    ['Last Beat', { vowel: 6, vowel_blend: 100 }, 'Vowel Aw Last Beat', { volume: 0.4 }],
  ],
);

const MODULATIONS = laneFamily(
  'phaser',
  ['phaser', 'modulation'],
  'Phase',
  [
    ['funk', 'disco'],
    ['psychedelic', 'rock'],
    ['house', 'nu disco'],
  ],
  ['swirling', 'jet', 'liquid'],
  [knob('Phaser Rate', 'phaser_rate'), knob('Phaser Depth', 'phaser_depth'), MIX],
  [
    ['Backbeat', { phaser_rate: 2, phaser_depth: 90 }, 'Backbeat Swirl'],
    ['Second Half', { phaser_rate: 0.5, phaser_depth: 100 }, 'Second Half Sweep'],
    ['Whole Bar', { phaser_rate: 0.25, phaser_depth: 80 }, 'Slow Bar'],
    ['Offbeats', { phaser_rate: 6, phaser_depth: 70 }, 'Fast Offbeats'],
    ['Fill', { phaser_rate: 4, phaser_depth: 100 }, 'Fill Whirl'],
  ],
).concat(
  laneFamily(
    'modulation',
    ['modulation', 'flanger'],
    'Modulate',
    [
      ['psychedelic', 'rock'],
      ['synthwave', 'pop'],
      ['techno', 'electro'],
    ],
    ['jet', 'chorused', 'metallic'],
    [knob('Mod Rate', 'mod_rate'), knob('Mod Depth', 'mod_depth'), MIX],
    [
      ['Backbeat', { mod_mode: 1, mod_rate: 0.5, mod_depth: 90 }, 'Flange Backbeat'],
      ['Second Half', { mod_mode: 1, mod_rate: 0.2, mod_depth: 100 }, 'Flange Jet Half'],
      ['Whole Bar', { mod_mode: 0, mod_rate: 0.8, mod_depth: 80 }, 'Chorus Bar'],
      ['Offbeats', { mod_mode: 0, mod_rate: 3, mod_depth: 100 }, 'Chorus Offbeats'],
      ['Fill', { mod_mode: 1, mod_rate: 4, mod_depth: 70 }, 'Flange Fill Zip'],
    ],
  ),
);

const SENDS = laneFamily(
  'delay',
  ['delay', 'throw'],
  'Echo',
  [
    ['dub', 'reggae'],
    ['hip hop', 'trap'],
    ['house', 'techno'],
  ],
  ['echoing', 'spacious', 'dubby'],
  [knob('Delay Time', 'delay_time'), knob('Delay Feedback', 'delay_feedback'), MIX],
  [
    ['Last Beat', { delay_time: 375, delay_feedback: 60 }, 'Throw Last Beat'],
    ['Backbeat', { delay_time: 250, delay_feedback: 50 }, 'Throw Backbeat'],
    ['Last Eighth', { delay_time: 125, delay_feedback: 70 }, 'Throw Last Eighth'],
    ['Offbeats', { delay_time: 187, delay_feedback: 40 }, 'Offbeat Dub'],
    ['Fill', { delay_time: 62, delay_feedback: 80 }, 'Fill Feedback Spin'],
    ['Beat Three', { delay_time: 500, delay_feedback: 75 }, 'Long Dub Beat Three'],
  ],
).concat(
  laneFamily(
    'reverb',
    ['reverb', 'throw'],
    'Verb',
    [
      ['pop', 'edm'],
      ['ambient', 'cinematic'],
      ['dub', 'reggae'],
    ],
    ['spacious', 'washy', 'dramatic'],
    [knob('Reverb Size', 'reverb_size'), knob('Reverb Decay', 'reverb_decay'), MIX],
    [
      ['Last Beat', { reverb_size: 40, reverb_decay: 4 }, 'Throw Last Beat'],
      ['Backbeat', { reverb_size: 25, reverb_decay: 2 }, 'Throw Backbeat'],
      ['Last Eighth', { reverb_size: 50, reverb_decay: 8 }, 'Wash Last Eighth'],
      ['Offbeats', { reverb_size: 12, reverb_decay: 0.8 }, 'Room Offbeats'],
      ['Second Half', { reverb_size: 60, reverb_decay: 12 }, 'Cathedral Half'],
      ['Beat Three', { reverb_size: 30, reverb_decay: 3 }, 'Plate Beat Three'],
    ],
  ),
);

const CHORD_WORDS = [
  'Unison',
  'Octaves',
  'Fifths',
  'Major',
  'Minor',
  'Sus Two',
  'Sus Four',
  'Major Seven',
  'Minor Seven',
  'Dominant',
  'Diminished',
];
const TUNEDS = [
  ['Backbeat', 48, 3, 80],
  ['Second Half', 45, 4, 85],
  ['Last Beat', 52, 7, 90],
  ['Offbeats', 57, 8, 70],
  ['Whole Bar', 40, 1, 75],
  ['Fill', 60, 9, 88],
  ['Syncopated', 43, 2, 82],
  ['Every Eighth', 64, 0, 60],
  ['Beat Three', 50, 5, 85],
  ['Pickup', 55, 10, 90],
  ['Last Eighth', 47, 6, -80],
].map(([place, note, chord, feedback], at) =>
  patterned(
    `Tuned ${CHORD_WORDS[chord]} ${place}`,
    ['tuned', 'resonator'],
    [
      ['techno', 'minimal'],
      ['ambient', 'idm'],
      ['house', 'deep house'],
    ][at % 3],
    ['ringing', 'harmonic', 'metallic'][at % 3],
    [knob('Tuned Note', 'tuned_note'), knob('Tuned Feedback', 'tuned_feedback'), MIX],
    { tuned_note: note, tuned_chord: chord, tuned_feedback: feedback },
    { tuned: PLACES[place] },
  ),
);

const SPECTRALS = laneFamily(
  'spectral',
  ['spectral', 'texture'],
  'Spectral',
  [
    ['ambient', 'experimental'],
    ['idm', 'glitch'],
    ['cinematic', 'sound design'],
  ],
  ['shimmering', 'smeared', 'crystalline'],
  [knob('Spectral Lines', 'spectral_lines'), knob('Spectral Feedback', 'spectral_feedback'), MIX],
  [
    [
      'Backbeat',
      { spectral_lines: 8, spectral_time: 400, spectral_feedback: 0 },
      'Rising Backbeat',
      { volume: 0.1 },
    ],
    [
      'Second Half',
      { spectral_lines: 16, spectral_time: 800, spectral_feedback: 5, spectral_spread: 1 },
      'Falling Half',
      { volume: 0.1 },
    ],
    [
      'Last Beat',
      { spectral_lines: 32, spectral_time: 300, spectral_feedback: 0, spectral_spread: 2 },
      'Scattered Last Beat',
      { volume: 0.1 },
    ],
    [
      'Fill',
      { spectral_lines: 24, spectral_time: 1500, spectral_feedback: 10, spectral_spread: 2 },
      'Cloud Fill',
      { volume: 0.1 },
    ],
    [
      'Whole Bar',
      { spectral_lines: 12, spectral_time: 200, spectral_feedback: 0, spectral_spread: 1 },
      'Smear Bar',
      { volume: 0.1 },
    ],
    [
      'Syncopated',
      { spectral_lines: 6, spectral_time: 60, spectral_feedback: 0 },
      'Syncopated Glints',
      { volume: 0.1 },
    ],
  ],
);

const LEVELS = laneFamily(
  'level',
  ['level', 'pan'],
  'Level',
  [
    ['house', 'tech house'],
    ['pop', 'edm'],
    ['hip hop', 'trap'],
  ],
  ['moving', 'wide', 'punchy'],
  [knob('Level Pan', 'level_pan'), knob('Level Width', 'level_width'), MIX],
  [
    ['Offbeats', { level_pan: -80 }, 'Pan Left Offbeats'],
    ['Backbeat', { level_pan: 80 }, 'Pan Right Backbeat'],
    ['Every Eighth', { level_volume: 30 }, 'Duck Eighths'],
    ['Second Half', { level_width: 0 }, 'Mono Second Half'],
    ['Whole Bar', { level_width: 200, level_gain: 3, level_limiter: 2 }, 'Wide Loud Bar'],
    ['Last Beat', { level_volume: 0 }, 'Drop Last Beat'],
    ['Fill', { level_gain: 9, level_limiter: 1 }, 'Slam Fill', { volume: 0.5 }],
    ['Syncopated', { level_pan: 60, level_width: 160 }, 'Syncopated Push'],
    ['Bar Ends', { level_volume: 0 }, 'Bar End Breaks'],
  ],
);

// ─────────────────────────────────────────────────────────────────────────────
// Combinations, by genre
// ─────────────────────────────────────────────────────────────────────────────

const COMBOS = [
  [
    'Breakbeat Mangle',
    ['breaks', 'big beat'],
    'mangled',
    { repeat_size: D['1/16'], reverse_size: D['1/8'], stop_time: 80 },
    { repeat: '----x=------x=x=', reverse: '--x-----x-------', tapeStop: '-------------x==' },
  ],
  [
    'Trap Hat Machine',
    ['trap', 'drill'],
    'rolling',
    { repeat_size: D['1/32'], repeat_end: D['1/64'] + 1, pitch_shift: 12 },
    { repeat: '---x==---x=x=x==', pitch: '-----------x=x==' },
  ],
  [
    'IDM Chaos Pack',
    ['idm', 'glitch'],
    'chaotic',
    { shuffle_chance: 80, crush_bits: 5, ring_frequency: 900, seed: 77 },
    { shuffle: 'x===----x===----', crush: '----x=x---x=--x-', ring: '-x----x=-----x--' },
  ],
  [
    'House Filter Chops',
    ['house', 'tech house'],
    'groovy',
    {
      lane_cutoff: 800,
      lane_resonance: 50,
      gate_pattern: bits('x-x-x-x-x-x-x-x-'),
      gate_rate: D['1/32'],
    },
    { filter: 'x===----x===----', gate: '----x===----x===' },
  ],
  [
    'Dubstep Drop Glitch',
    ['dubstep', 'riddim'],
    'heavy',
    { stretch_speed: 0.5, distortion_drive: 18, repeat_size: D['1/16T'] },
    { halfTime: 'x=======--------', distortion: '--------x===----', repeat: '------------x===' },
  ],
  [
    'Jungle Edit',
    ['jungle', 'drum and bass'],
    'frantic',
    { repeat_size: D['1/32'], reverse_size: D['1/16'], pitch_shift: 5 },
    { repeat: '--x-----x=--x=x=', reverse: '-----x------x---', pitch: '------x=--------' },
  ],
  [
    'Hip Hop Turntable Fill',
    ['hip hop', 'turntablism'],
    'scratchy',
    { scratch_amount: 140, scratch_speed: 4, stop_time: 100 },
    { scratch: '--------x===----', tapeStop: '------------x===' },
  ],
  [
    'Footwork Stutter',
    ['footwork', 'juke'],
    'stuttering',
    { repeat_size: D['1/16T'], gate_pattern: bits('xx-xx-xx-xx-xx-x'), gate_rate: D['1/32T'] },
    { repeat: 'x=---x=---x=--x=', gate: '----x===----x===' },
  ],
  [
    'Techno Echo Chops',
    ['techno', 'minimal'],
    'hypnotic',
    { delay_time: 187, delay_feedback: 65, lane_cutoff: 2500, lane_filter_type: 2 },
    { delay: '--x---x---x---x-', filter: '--x---x---x---x-' },
  ],
  [
    'Ambient Shimmer Breaks',
    ['ambient', 'idm'],
    'shimmering',
    { spectral_lines: 16, spectral_feedback: 0, reverb_size: 50, reverb_decay: 8 },
    { spectral: '--------x=======', reverb: '------------x===' },
    { spectral: { volume: 0.1 } },
  ],
  [
    'Pop Vocal Chop Fill',
    ['pop', 'edm'],
    'bright',
    { repeat_size: D['1/8'], pitch_shift: 12, reverse_size: D['1/4'] },
    { repeat: '--------x===----', pitch: '------------x===', reverse: '----x===--------' },
  ],
  [
    'Robot Breaks Machine',
    ['electro', 'breaks'],
    'robotic',
    {
      ring_frequency: 700,
      crush_bits: 6,
      gate_pattern: bits('x-x-x-x-x-x-x-x-'),
      gate_rate: D['1/64'],
    },
    { ring: 'x===----x===----', crush: '----x===----x===', gate: '-------------x==' },
  ],
  [
    'Lo-Fi Beat Tape Wear',
    ['lo-fi', 'chillhop'],
    'dusty',
    { stop_time: 60, crush_bits: 10, crush_rate: 16000, lane_cutoff: 3000 },
    { tapeStop: '------------x===', crush: 'x===============', filter: 'x===============' },
  ],
  [
    'Riddim Gate Smash',
    ['riddim', 'dubstep'],
    'aggressive',
    {
      gate_pattern: bits('xx-xx-xx-xx-xx-x'),
      gate_rate: D['1/32'],
      distortion_drive: 22,
      distortion_mode: 1,
    },
    { gate: 'x===x===x===x===', distortion: 'x===x===--------' },
  ],
  [
    'Glitch Hop Toolkit',
    ['glitch hop', 'breaks'],
    'bouncy',
    { repeat_size: D['1/16'], stretch_speed: 0.5, scratch_amount: 100 },
    { repeat: '----x=------x=--', halfTime: '--------x===----', scratch: '------------x===' },
  ],
  [
    'Drill Sliding Stops',
    ['drill', 'trap'],
    'dark',
    { stop_time: 70, pitch_shift: -12, pitch_glide: 60 },
    { tapeStop: '------x=------x=', pitch: '--------x===----' },
  ],
  [
    'Future Garage Ghosts',
    ['future garage', 'uk garage'],
    'ghostly',
    { reverse_size: D['1/8'], reverb_size: 40, reverb_decay: 5, lane_cutoff: 1800 },
    { reverse: '---x---x---x---x', reverb: '---x---x---x---x', filter: 'x===============' },
  ],
  [
    'Psytrance Gate Pump',
    ['psytrance', 'trance'],
    'driving',
    { gate_pattern: bits('-xxx-xxx-xxx-xxx'), gate_rate: D['1/16'], phaser_rate: 0.5 },
    { gate: 'x===============', phaser: '--------x=======' },
  ],
  [
    'Industrial Machine Shop',
    ['industrial', 'ebm'],
    'harsh',
    {
      distortion_mode: 2,
      distortion_drive: 26,
      ring_frequency: 120,
      tuned_note: 36,
      tuned_chord: 0,
    },
    { distortion: 'x===---x===---x=', ring: '----x===----x===', tuned: '------x=------x=' },
  ],
  [
    'Neurofunk Twist',
    ['neurofunk', 'drum and bass'],
    'twisted',
    {
      mod_mode: 1,
      mod_rate: 2,
      repeat_size: D['1/32'],
      lane_filter_type: 1,
      lane_cutoff: 900,
      lane_resonance: 70,
    },
    { modulation: 'x===----x===----', repeat: '--------------x=', filter: '----x===----x===' },
  ],
  [
    'Downtempo Dub Space',
    ['downtempo', 'dub'],
    'spacious',
    { delay_time: 375, delay_feedback: 70, reverb_size: 35, reverb_decay: 4 },
    { delay: '----x-------x---', reverb: '------------x===' },
  ],
  [
    'Chiptune Arcade Glitch',
    ['chiptune', 'electro'],
    'digital',
    { crush_bits: 4, crush_rate: 8000, pitch_shift: 12, repeat_size: D['1/32'] },
    { crush: 'x===============', pitch: '----x---x---x---', repeat: '------------x===' },
  ],
  [
    'Big Room Build Pack',
    ['big room', 'edm'],
    'building',
    {
      repeat_size: D['1/8'],
      repeat_end: D['1/64'] + 1,
      lane_filter_type: 2,
      lane_cutoff: 2000,
      pitch_shift: 7,
      pitch_glide: 90,
    },
    { repeat: '--------x=======', filter: 'x===============', pitch: '------------x===' },
  ],
  [
    'Reverse Gate Swells',
    ['trance', 'progressive'],
    'swelling',
    { reverse_size: D['1/4'], gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/32'] },
    { reverse: 'x===----x===----', gate: 'x===----x===----' },
  ],
  [
    'Bounce Pan Machine',
    ['house', 'bass house'],
    'bouncy',
    { level_pan: -90, repeat_size: D['1/16'] },
    { level: 'x-x-x-x-x-x-x-x-', repeat: '------------x===' },
    { level: { pan: 0.5 } },
  ],
  [
    'Half Time Dream',
    ['chillwave', 'dream pop'],
    'dreamy',
    { stretch_speed: 0.5, stretch_grain: 120, reverb_size: 45, reverb_decay: 6, mod_mode: 0 },
    { halfTime: '--------x=======', reverb: '--------x=======', modulation: 'x===============' },
  ],
  [
    'Spectral Stutter Rain',
    ['idm', 'ambient'],
    'glittering',
    { spectral_lines: 24, spectral_time: 90, spectral_feedback: 0, repeat_size: D['1/32T'] },
    { spectral: 'x-x-x-x-x-x-x-x-', repeat: '----x=------x=--' },
    { spectral: { volume: 0.1 } },
  ],
  [
    'Trap Snare Riser',
    ['trap', 'future bass'],
    'rising',
    {
      repeat_size: D['1/8'],
      repeat_end: D['1/64'] + 1,
      repeat_pitch: 12,
      lane_filter_type: 2,
      lane_cutoff: 900,
    },
    { repeat: 'x===============', filter: '--------x=======' },
  ],
  [
    'Minimal Click Edits',
    ['minimal', 'microhouse'],
    'clicky',
    {
      gate_pattern: bits('x---x---x---x---'),
      gate_rate: D['1/64'],
      crush_bits: 8,
      crush_rate: 20000,
    },
    { gate: '--x---x---x---x-', crush: '---x---x---x---x' },
  ],
  [
    'Breakcore Shredder',
    ['breakcore', 'idm'],
    'chaotic',
    {
      repeat_size: D['1/64'],
      shuffle_chance: 100,
      shuffle_min: 20,
      shuffle_max: 80,
      distortion_drive: 20,
      seed: 1313,
    },
    { repeat: 'x=--x=--x=x=x=x=', shuffle: '--x=--x=--------', distortion: '--------x=======' },
  ],
].map(([name, genre, character, set, lanes, mixers = {}], at) =>
  patterned(
    name,
    ['combination', 'glitch'],
    genre,
    character,
    [MIX, SWING, OUT],
    { ...set, swing: [0, 0, 20][at % 3] },
    lanes,
    { mixers },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// The random layer it always had
// ─────────────────────────────────────────────────────────────────────────────

const RANDOMS = [
  ['Random Sixteenth Stutter', 40, 2, 0, 0, 100, 1],
  ['Random Eighth Stutter', 40, 1, 20, 0, 90, 1],
  ['Random Reverse Flecks', 50, 2, 80, 0, 90, 0],
  ['Random Pitch Jumps', 40, 2, 10, 12, 90, 1],
  ['Random Gate Chops', 60, 3, 0, 0, 40, 0],
  ['Random Triplet Repeats', 45, 4, 20, 0, 80, 3],
  ['Random Thirty-Second Buzz', 35, 3, 0, 0, 100, 2],
  ['Random Quarter Drops', 30, 0, 30, 0, 70, 1],
  ['Random Octave Glitch', 35, 2, 30, 24, 80, 0],
  ['Random Filtered Stutter', 45, 2, 20, 5, 90, 1, 3000],
  ['Random Sparse Glitch', 15, 2, 40, 7, 90, 2],
  ['Random Dense Glitch', 80, 5, 30, 12, 60, 3],
].map(([name, density, slice, reverse, pitch, gate, repeat, filter = 18000], at) =>
  row(
    name,
    ['random', 'glitch'],
    [
      ['idm', 'glitch'],
      ['breaks', 'jungle'],
      ['experimental', 'electronica'],
    ][at % 3],
    ['random', 'glitchy', 'unpredictable'][at % 3],
    [knob('Density', 'density'), knob('Reverse', 'reverse'), MIX],
    {
      density,
      slice,
      reverse,
      pitch,
      gate,
      repeat,
      filter,
      mix: 100,
      seed: 4100 + at,
    },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// More of each lane
// ─────────────────────────────────────────────────────────────────────────────

const MORE_ROLLS = [
  ['1/64', 'Last Beat'],
  ['1/64', 'Backbeat'],
  ['1/64', 'Fill'],
  ['1/32T', 'Last Beat'],
  ['1/32T', 'Backbeat'],
  ['1/32T', 'Fill'],
  ['1/16', 'Second Half'],
  ['1/16', 'Bar Ends'],
  ['1/32', 'Second Half'],
  ['1/32', 'Beat Three'],
  ['1/32', 'Syncopated'],
  ['1/8T', 'Second Half'],
  ['1/16T', 'Bar Ends'],
].map(([size, place], at) =>
  patterned(
    `${SAID[size]} Roll ${place}`,
    ['roll', 'repeat'],
    [
      ['trap', 'drill'],
      ['edm', 'future bass'],
      ['drum and bass', 'breaks'],
    ][at % 3],
    ['rolling', 'buzzing', 'stuttering'][at % 3],
    [knob('Repeat Size', 'repeat_size'), MIX, SWING],
    { repeat_size: D[size], repeat_decay: [0, 15, 30][at % 3] },
    { repeat: PLACES[place] },
  ),
);

/** ⛔ The same moves at double and half the grid: the pattern twice a bar, or over two bars. */
const TEMPO_FEELS = [
  [
    'Double Time Roll Pack',
    { step_length: D['1/32'], repeat_size: D['1/64'] },
    { repeat: '----x===----x=x=' },
  ],
  [
    'Double Time Reverse Flips',
    { step_length: D['1/32'], reverse_size: D['1/32'] },
    { reverse: '--x---x---x---x-' },
  ],
  [
    'Double Time Gate Buzz',
    { step_length: D['1/32'], gate_pattern: bits('x-x-x-x-x-x-x-x-'), gate_rate: D['1/64'] },
    { gate: '--------x=======' },
  ],
  [
    'Half Time Roll Phrase',
    { step_length: D['1/8'], repeat_size: D['1/16'] },
    { repeat: '------------x===' },
  ],
  [
    'Half Time Reverse Phrase',
    { step_length: D['1/8'], reverse_size: D['1/4'] },
    { reverse: '--------x=======' },
  ],
  [
    'Half Time Stop Phrase',
    { step_length: D['1/8'], stop_time: 100 },
    { tapeStop: '------------x===' },
  ],
  [
    'Triplet Grid Rolls',
    { step_length: D['1/16T'], steps: 12, repeat_size: D['1/32T'] },
    { repeat: '---x==---x==' },
  ],
  [
    'Triplet Grid Reverse',
    { step_length: D['1/8T'], steps: 12, reverse_size: D['1/8T'] },
    { reverse: '--x--x--x--x' },
  ],
  [
    'Thirty-Two Step Phrase',
    { steps: 32, repeat_size: D['1/32'], reverse_size: D['1/8'] },
    { repeat: '----------------------------x===', reverse: '------------x===----------------' },
  ],
  ['Seven Step Odd Loop', { steps: 7, repeat_size: D['1/16'] }, { repeat: '---x=x=' }],
].map(([name, set, lanes], at) =>
  patterned(
    name,
    ['grid', 'glitch'],
    [
      ['idm', 'glitch'],
      ['drum and bass', 'jungle'],
      ['trap', 'hip hop'],
    ][at % 3],
    ['shifting', 'frantic', 'lopsided'][at % 3],
    [STEP, MIX, SWING],
    set,
    lanes,
  ),
);

const MORE_SINGLES = [
  ['reverse', 'Reverse Sixty-Fourth Grains', { reverse_size: D['1/64'] }, 'Whole Bar'],
  ['reverse', 'Reverse Dotted Backbeat', { reverse_size: D['1/8'], reverse_mode: 1 }, 'Backbeat'],
  ['reverse', 'Reverse Quarter Pickup', { reverse_size: D['1/4'] }, 'Pickup'],
  [
    'gate',
    'Chop Ghost Backbeat',
    { gate_pattern: bits('x--x--x--x--x--x'), gate_rate: D['1/16T'], gate_smooth: 6 },
    'Backbeat',
  ],
  [
    'gate',
    'Chop Morse Bar',
    { gate_pattern: bits('xx-x--xxx-x--x--'), gate_rate: D['1/32'] },
    'Whole Bar',
  ],
  [
    'gate',
    'Chop Stutter Fill',
    { gate_pattern: bits('xxx-xx-x-xx-xxx-'), gate_rate: D['1/64'] },
    'Fill',
  ],
  [
    'gate',
    'Chop Soft Swells',
    { gate_pattern: bits('xxxx----xxxx----'), gate_rate: D['1/32'], gate_smooth: 20 },
    'Whole Bar',
  ],
  [
    'tapeStop',
    'Tape Spin Back Fill',
    { stop_time: 40, start_time: 60, stop_order: 2, stop_curve: 50 },
    'Fill',
  ],
  [
    'tapeStop',
    'Tape Slow Brake Bar End',
    { stop_time: 100, stop_order: 0, stop_curve: -30 },
    'Bar Ends',
  ],
  [
    'tapeStop',
    'Tape Lazy Start Backbeat',
    { start_time: 80, stop_order: 1, stop_curve: -50 },
    'Backbeat',
  ],
  [
    'halfTime',
    'Stretch Jitter Backbeat',
    { stretch_speed: 0.5, stretch_grain: 40, stretch_jitter: 80 },
    'Backbeat',
  ],
  [
    'halfTime',
    'Stretch Crawl Fill',
    { stretch_speed: 0.3, stretch_grain: 100, stretch_window: 1 },
    'Fill',
  ],
  [
    'scratch',
    'Scratch Flare Offbeats',
    { scratch_amount: 70, scratch_speed: 5, scratch_curve: 1, scratch_fader: 0 },
    'Offbeats',
  ],
  [
    'scratch',
    'Scratch Scribble Fill',
    { scratch_amount: 40, scratch_speed: 8, scratch_curve: 0, scratch_fader: 1 },
    'Fill',
  ],
  ['pitch', 'Pitch Seventh Up Offbeats', { pitch_shift: 10 }, 'Offbeats'],
  ['pitch', 'Pitch Tritone Fill', { pitch_shift: -6, pitch_glide: 20 }, 'Fill'],
  ['pitch', 'Pitch Two Octave Dive Bar', { pitch_shift: -24, pitch_glide: 100 }, 'Whole Bar'],
  ['pitch', 'Pitch Sixth Up Backbeat', { pitch_shift: 9 }, 'Backbeat'],
  [
    'shuffle',
    'Shuffle Micro Splinters Bar',
    { shuffle_chance: 100, shuffle_min: 10, shuffle_max: 40, shuffle_range: 2 },
    'Whole Bar',
  ],
  [
    'shuffle',
    'Shuffle Lazy Swaps Half',
    { shuffle_chance: 40, shuffle_min: 250, shuffle_max: 1000, shuffle_range: 1 },
    'Second Half',
  ],
  [
    'ring',
    'Ring Sub Shake Backbeat',
    { ring_frequency: 12, ring_depth: 100, ring_shape: 3 },
    'Backbeat',
  ],
  [
    'ring',
    'Ring Laser Fill',
    { ring_frequency: 3000, ring_lfo_rate: 8, ring_lfo_amount: 90 },
    'Fill',
  ],
  ['crush', 'Crush One Bit Fill', { crush_bits: 1, crush_rate: 6000 }, 'Fill'],
  [
    'crush',
    'Crush Smooth Rate Bar',
    { crush_bits: 12, crush_rate: 3000, crush_rate_mode: 3 },
    'Whole Bar',
  ],
  [
    'distortion',
    'Drive Fold Pickup',
    { distortion_mode: 2, distortion_drive: 22, distortion_tone: 4000 },
    'Pickup',
  ],
  [
    'distortion',
    'Drive Shifter Bar Ends',
    { distortion_mode: 3, distortion_drive: 14, distortion_tone: 10000 },
    'Bar Ends',
  ],
  [
    'filter',
    'Filter Band Sweep Fill',
    { lane_filter_type: 1, lane_cutoff: 500, lane_resonance: 85 },
    'Fill',
  ],
  [
    'filter',
    'Filter Low Pass Offbeats',
    { lane_filter_type: 0, lane_cutoff: 250, lane_resonance: 20 },
    'Offbeats',
  ],
  [
    'filter',
    'Filter High Pass Bar Ends',
    { lane_filter_type: 2, lane_cutoff: 4000, lane_resonance: 50 },
    'Bar Ends',
  ],
  ['filter', 'Vowel Eh Fill', { vowel: 1, vowel_blend: 100 }, 'Fill'],
  ['phaser', 'Phase Pickup Zip', { phaser_rate: 8, phaser_depth: 90 }, 'Pickup'],
  [
    'modulation',
    'Modulate Chorus Backbeat',
    { mod_mode: 0, mod_rate: 1.5, mod_depth: 90 },
    'Backbeat',
  ],
  ['delay', 'Echo Pickup Spill', { delay_time: 94, delay_feedback: 55 }, 'Pickup'],
  ['delay', 'Echo Triplet Throws', { delay_time: 166, delay_feedback: 60 }, 'Bar Ends'],
  ['reverb', 'Verb Huge Bar End', { reverb_size: 60, reverb_decay: 10 }, 'Bar Ends'],
  ['reverb', 'Verb Tight Room Every Eighth', { reverb_size: 6, reverb_decay: 0.4 }, 'Every Eighth'],
  ['level', 'Level Hard Left Fill', { level_pan: -100 }, 'Fill'],
  ['level', 'Level Mono Duck Backbeat', { level_width: 0, level_volume: 50 }, 'Backbeat'],
  ['level', 'Level Boost Offbeats', { level_gain: 6, level_limiter: 2 }, 'Offbeats'],
].map(([lane, name, set, place], at) =>
  patterned(
    name,
    [lane === 'tapeStop' ? 'tape stop' : lane === 'halfTime' ? 'half time' : lane, 'step'],
    [
      ['hip hop', 'trap'],
      ['edm', 'house'],
      ['idm', 'glitch'],
      ['drum and bass', 'breaks'],
    ][at % 4],
    ['glitchy', 'punchy', 'playful', 'tight'][at % 4],
    [MIX, SWING, OUT],
    set,
    { [lane]: PLACES[place] },
    lane === 'distortion'
      ? { mixers: { distortion: madeUp(set.distortion_drive) } }
      : lane === 'filter' && set.vowel_blend
        ? { mixers: { filter: { volume: 0.4 } } }
        : {},
  ),
);

const MORE_TUNEDS = [
  ['Tuned Low Unison Hits', 'Backbeat', 36, 0, 85],
  ['Tuned High Octaves Sparkle', 'Every Eighth', 72, 1, 70],
  ['Tuned Sus Four Fill', 'Fill', 50, 6, 88],
  ['Tuned Dominant Bar', 'Whole Bar', 45, 9, 75],
  ['Tuned Minor Seven Half', 'Second Half', 48, 8, 85],
  ['Tuned Major Seven Offbeats', 'Offbeats', 60, 7, 80],
  ['Tuned Negative Fifths', 'Backbeat', 43, 2, -85],
  ['Tuned Sus Two Pickup', 'Pickup', 55, 5, 90],
  ['Tuned Diminished Bar Ends', 'Bar Ends', 46, 10, 88],
  ['Tuned Deep Octaves Beat Three', 'Beat Three', 31, 1, 92],
].map(([name, place, note, chord, feedback], at) =>
  patterned(
    name,
    ['tuned', 'resonator'],
    [
      ['techno', 'minimal'],
      ['ambient', 'electronica'],
      ['house', 'deep house'],
    ][at % 3],
    ['ringing', 'harmonic', 'tonal'][at % 3],
    [knob('Tuned Note', 'tuned_note'), knob('Tuned Feedback', 'tuned_feedback'), MIX],
    { tuned_note: note, tuned_chord: chord, tuned_feedback: feedback },
    { tuned: PLACES[place] },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// A time move with a tone: the pairings a producer layers in one lane each
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The time moves: a lane, where it plays, its settings. */
const TIME_MOVES = [
  {
    word: 'Roll',
    lane: 'repeat',
    row: '--------x===x=x=',
    set: { repeat_size: D['1/16'] },
    genre: ['edm', 'trap'],
  },
  {
    word: 'Buzz Roll',
    lane: 'repeat',
    row: '------------x===',
    set: { repeat_size: D['1/32'], repeat_end: D['1/64'] + 1 },
    genre: ['drum and bass', 'trap'],
  },
  {
    word: 'Reverse',
    lane: 'reverse',
    row: '----x===----x===',
    set: { reverse_size: D['1/8'] },
    genre: ['future bass', 'hip hop'],
  },
  {
    word: 'Stop',
    lane: 'tapeStop',
    row: '------------x===',
    set: { stop_time: 100 },
    genre: ['hip hop', 'trap'],
  },
  {
    word: 'Stretch',
    lane: 'halfTime',
    row: '--------x=======',
    set: { stretch_speed: 0.5, stretch_grain: 60 },
    genre: ['dubstep', 'trap'],
  },
  {
    word: 'Scratch',
    lane: 'scratch',
    row: '----x=------x=x=',
    set: { scratch_amount: 120, scratch_speed: 3 },
    genre: ['hip hop', 'breaks'],
  },
  {
    word: 'Shuffle',
    lane: 'shuffle',
    row: 'x===----x===----',
    set: { shuffle_chance: 80, seed: 4242 },
    genre: ['idm', 'jungle'],
  },
];
/** ⛔ The tones they are layered with, each on the backbeat where it is heard against them. */
const TONES = [
  { word: 'And Crush', lane: 'crush', set: { crush_bits: 6, crush_rate: 8000 } },
  {
    word: 'And Dark Filter',
    lane: 'filter',
    set: { lane_filter_type: 0, lane_cutoff: 700, lane_resonance: 35 },
  },
  {
    word: 'And Thin Filter',
    lane: 'filter',
    set: { lane_filter_type: 2, lane_cutoff: 2500, lane_resonance: 25 },
  },
  {
    word: 'And Drive',
    lane: 'distortion',
    set: { distortion_mode: 1, distortion_drive: 16, distortion_tone: 7000 },
    mixer: madeUp(16),
  },
  { word: 'And Ring', lane: 'ring', set: { ring_frequency: 330, ring_depth: 80 } },
  { word: 'And Phaser', lane: 'phaser', set: { phaser_rate: 1.5, phaser_depth: 85 } },
  { word: 'And Flange', lane: 'modulation', set: { mod_mode: 1, mod_rate: 0.4, mod_depth: 90 } },
  { word: 'And Echo', lane: 'delay', set: { delay_time: 250, delay_feedback: 55 } },
  { word: 'And Hall', lane: 'reverb', set: { reverb_size: 45, reverb_decay: 4 } },
  { word: 'And Comb', lane: 'tuned', set: { tuned_note: 48, tuned_chord: 2, tuned_feedback: 85 } },
  { word: 'And Octave Up', lane: 'pitch', set: { pitch_shift: 12 } },
  { word: 'And Octave Down', lane: 'pitch', set: { pitch_shift: -12 } },
];

function layered() {
  return TIME_MOVES.flatMap((move, m) =>
    TONES.map((tone, t) =>
      patterned(
        `${move.word} ${tone.word}`,
        [
          'combination',
          move.lane === 'tapeStop'
            ? 'tape stop'
            : move.lane === 'halfTime'
              ? 'half time'
              : move.lane,
        ],
        move.genre,
        ['layered', 'gritty', 'colourful', 'twisted'][(m + t) % 4],
        [MIX, SWING, OUT],
        { ...move.set, ...tone.set },
        // ⚠ The tone on the bar's first half, where the move is not, then over the move itself.
        { [move.lane]: move.row, [tone.lane]: t % 2 ? 'x===----x===----' : '----x===----x===' },
        tone.mixer ? { mixers: { [tone.lane]: tone.mixer } } : {},
      ),
    ),
  );
}

/**
 * ⛔ **Cut to the reference's count: the least distinct** — the gate heard every one of these as
 * its own preset, and the library was still over its count, so the closest pairs were taken
 * first (by the gate's own distance, `nearest` in its measure), the later of each pair going.
 * Each is named with the preset it sat closest to (`dry` where that was the device doing nothing).
 */
const LEAST_DISTINCT = [
  ['Spectral Syncopated Glints', 'Spectral Scattered Last Beat'],
  ['Backward Roll', 'Accelerating Roll'],
];

const PRESETS = [
  ...rolls(),
  ...RAMPS,
  ...REVERSES,
  ...GATES,
  ...STOPS,
  ...HALVES,
  ...SCRATCHES,
  ...PITCHES,
  ...SHUFFLES,
  ...RINGS,
  ...CRUSHES,
  ...DISTORTIONS,
  ...FILTERS,
  ...MODULATIONS,
  ...SENDS,
  ...TUNEDS,
  ...SPECTRALS,
  ...LEVELS,
  ...COMBOS,
  ...RANDOMS,
  ...MORE_ROLLS,
  ...TEMPO_FEELS,
  ...MORE_SINGLES,
  ...MORE_TUNEDS,
  ...layered(),
];

export default {
  device: 'stutter',
  category: 'drums',
  count: 400,
  dry: { density: 0 },
  note: "Wavelyne Stutter's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (400) is the step-effect reference's stated count: see the register's glitch row.",
  level: { param: 'output', min: -24, max: 6 },
  presets: without(PRESETS, LEAST_DISTINCT),
};

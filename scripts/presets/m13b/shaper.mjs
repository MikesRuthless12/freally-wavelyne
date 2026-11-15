/**
 * ⛔ **Wavelyne Shaper's factory library** — its primary reference's count, 825 (the
 * register's `cableguys` row; **provisional**: the best public figure, a lower bound, until the
 * owner counts the reference's own browser).
 *
 * ▶ **The character of a Shaper preset is its curves**, which are the device's data, not its
 * controls (`devices/shaper/state.rs`). So every preset here is two things: the controls (which
 * shapers are on, their cycles, depths, mixes, the filter's type and range, the noise, the
 * drive's law …) and the curves those shapers play, drawn in `shaper-curves.mjs` and written in
 * the device's own block — the gate renders what a user loads.
 *
 * Composed by family, the way the class is browsed:
 *
 * - **Pumps** — the one-knob ducks at the cycles a producer sidechains to, and drawn pumps whose
 *   floor, release and bend are each their own; **gates** — step patterns of ours at a tight, a
 *   legato and a soft feel; **tremolos** and **swells**.
 * - **Pan** and **width** — auto-pans of every shape and law, time-panning, breathing widths.
 * - **Filter** — wobbles locked to the grid, sweeps of every type, four-bar builds, stepped
 *   filters, envelope wahs.
 * - **Time** — slow-downs, stutters, reversals, tape stops, rewinds, warbles.
 * - **Noise** — a layer on the beat, risers, beds and rhythms, from the device's own noises.
 * - **Crush**, **drive**, **pitch**, **comb** and **reverb** — each moved in time.
 * - **Combinations by genre** and **three-band** splits — the pump that ducks only the lows, the
 *   gate that chops only the top.
 *
 * Rendered through the stereo phrase (a wide pad, a panned pluck and drums), where a pump, a pan
 * and a chop are all heard. ⚠ The volume shaper is on at the device's defaults, so a preset that
 * does not use it turns it off: every preset says what it is.
 *
 * ⚠ **Level-matched in two places.** A preset that is the volume shaper alone takes its makeup in
 * that shaper's own trim (`volume_trim`), so a gate's or a pump's mix turned down comes back to
 * the dry level; every other preset in the device's output.
 *
 * ⚠ Choice controls are set by their index; the cycles by `SYNC` below (the registry's `SYNCS`).
 */

import { base64, dice, knob, row, without } from './row.mjs';
import * as C from './shaper-curves.mjs';

/** ⛔ The cycles, as the registry's `SYNCS` positions. */
const SYNC = {
  free: 0,
  '1/32': 7,
  '1/32T': 9,
  '1/16': 10,
  '1/16D': 11,
  '1/16T': 12,
  '1/8': 13,
  '1/8D': 14,
  '1/8T': 15,
  '1/4': 16,
  '1/4D': 17,
  '1/4T': 18,
  '1/2': 19,
  '1/2D': 20,
  '1/2T': 21,
  bar: 22,
  'bar T': 24,
  '2 bars': 25,
  '4 bars': 28,
  '8 bars': 31,
};
/** How the cycles are named in presets. */
const SAID = {
  '1/32': 'Thirty-Seconds',
  '1/16': 'Sixteenths',
  '1/16T': 'Sixteenth Triplets',
  '1/16D': 'Dotted Sixteenths',
  '1/8': 'Eighths',
  '1/8T': 'Triplets',
  '1/8D': 'Dotted Eighths',
  '1/4': 'Quarters',
  '1/4T': 'Quarter Triplets',
  '1/4D': 'Dotted Quarters',
  '1/2': 'Halves',
  '1/2T': 'Half Triplets',
  bar: 'Bar',
  '2 bars': 'Two Bars',
  '4 bars': 'Four Bars',
};

/** The duck shapes, by the selector's position (`controls::DUCKS`), and our words for them. */
const DUCKS = [
  [1, 'Soft'],
  [2, 'Hard'],
  [3, 'Quick Dip'],
  [4, 'Long Dip'],
  [5, 'Smooth'],
  [6, 'Late Release'],
  [7, 'Punch Gap'],
  [8, 'Breath'],
  [9, 'Sub Clear'],
  [10, 'Sub Tuck'],
  [11, 'Click Trim'],
  [12, 'Tail Trim'],
  [13, 'Rise'],
  [14, 'Late Rise'],
  [15, 'Double'],
  [16, 'Triple'],
];

/** The noises, by the selector's position (`controls::noise_names`). */
const NOISE = Object.fromEntries(
  [
    'White',
    'Pink',
    'Brown',
    'Blue',
    'Violet',
    'Velvet',
    'Air',
    'Breath',
    'Rain',
    'Hiss',
    'Crackle',
    'Static',
    'Digital',
    'Metal',
    'Sizzle',
    'Snare Body',
    'Shaker',
    'Surf',
    'Steam',
    'Fire',
    'Surface',
    'Rumble',
    'Hats',
    'Clap Body',
    'Brush',
    'Low Band',
    'Mid Band',
    'High Band',
    'Narrow',
    'Sample Hold',
    'Ticks',
    'Chopped',
    'Dark',
    'Wind',
    'Gusts',
    'Stream',
    'Waterfall',
    'Leaves',
    'Gravel',
    'Murmur',
    'Applause',
    'Bubbles',
    'Tape',
    'Hum 50',
    'Hum 60',
    'Buzz',
    'Fan',
    'Radio',
    'Dropouts',
    'Crunch',
    'Ride Body',
    'Crash Body',
    'Swish Body',
    'Splash Body',
    'Bell Body',
    'Kick Body',
    'Tom Body',
    'Rim Body',
    'Hand Drum Body',
    'Tambourine',
    'Cabasa',
  ].map((name, at) => [name, at]),
);

// ── Quick controls ──────────────────────────────────────────────────────────────────────────
const AMOUNT = knob('Amount', 'master_mix');
const SWING = knob('Swing', 'swing');
const k = (kind, offset, label) => knob(label, `${kind}_${offset}`);
const DEPTH = (kind, label = 'Depth') => k(kind, 'depth', label);
const MIX = (kind, label = 'Mix') => k(kind, 'mix', label);
const LENGTH = knob('Duck Length', 'volume_duck_length');
const CUTOFF = knob('Cutoff Top', 'filter_high');
const FLOOR = knob('Cutoff Bottom', 'filter_low');
const RESO = knob('Resonance', 'filter_resonance');
const NOISE_LEVEL = knob('Noise Level', 'noise_trim');
const DRIVE = knob('Drive', 'drive_gain');
const BITS = knob('Bits', 'crush_bits');
const PITCH_RANGE = knob('Pitch Range', 'pitch_range');
const DECAY = knob('Decay', 'reverb_decay');
const FEEDBACK = knob('Feedback', 'comb_feedback');
const ATTACK = knob('Attack', 'volume_attack');
const RELEASE = knob('Release', 'volume_release');

/**
 * ⛔ **Kind `kind` on**, with its cycle (`SYNC`'s key, or a number of hertz for a free one) and
 * any of its block's own controls (`depth`, `mix`, `smoothing`, `phase` …, unprefixed).
 */
function on(kind, cycle, block = {}) {
  const set = { [`${kind}_on`]: 1 };
  if (typeof cycle === 'number') {
    set[`${kind}_sync`] = 0;
    set[`${kind}_rate`] = cycle;
  } else if (cycle !== undefined) {
    if (!(cycle in SYNC)) throw new Error(`no cycle ${cycle}`);
    set[`${kind}_sync`] = SYNC[cycle];
  }
  for (const [key, v] of Object.entries(block)) set[`${kind}_${key}`] = v;
  return set;
}

/**
 * ⛔ **One preset**: its controls (the volume shaper off unless it says so) and, when it draws,
 * its curves in the device's block.
 */
function shaped(name, kind, genre, character, macros, set, curves = null) {
  const full = { volume_on: 0, ...set };
  const preset = row(
    name,
    kind,
    genre,
    character,
    macros,
    full,
    curves ? base64(C.block({ curves })) : null,
  );
  // ⛔ A preset that is the volume shaper alone, in one band, takes its makeup in that shaper's
  // own trim: its mix or the amount turned down then returns to the dry level, not above it.
  const on = Object.keys(full).filter((key) => key.endsWith('_on') && full[key] === 1);
  if (on.length === 1 && on[0] === 'volume_on' && !full.volume_bands)
    preset.levelParam = 'volume_trim';
  return preset;
}

// ─────────────────────────────────────────────────────────────────────────────
// Pumps
// ─────────────────────────────────────────────────────────────────────────────

/** The one-knob ducks, each at the cycles it is for. */
function ducks() {
  const cycles = [
    ['1/4', ['house', 'edm'], 'pumping'],
    ['1/2', ['future bass', 'pop'], 'breathing'],
    ['1/8', ['techno', 'drum and bass'], 'driving'],
  ];
  return DUCKS.flatMap(([duck, word], d) =>
    cycles.map(([cycle, genre, character], c) =>
      shaped(
        `${word} Pump ${SAID[cycle]}`,
        ['pump', 'sidechain'],
        genre,
        character,
        [DEPTH('volume'), LENGTH, AMOUNT],
        {
          ...on('volume', cycle, { depth: [100, 85, 70][(d + c) % 3] }),
          volume_duck: duck,
          volume_duck_length: [60, 75, 50][(d + c) % 3],
        },
      ),
    ),
  );
}

/** Drawn pumps: each its own floor, return and bend, some slowed by an attack and a release. */
const DRAWN_PUMPS = [
  ['Deep Pump Quarters', '1/4', C.pump(0.6, -0.7, 0), {}, ['house', 'edm']],
  ['Shallow Pump Quarters', '1/4', C.pump(0.45, -0.5, 0.45), {}, ['pop', 'deep house']],
  ['Late Return Pump', '1/4', C.pump(0.85, -0.3, 0), {}, ['big room', 'edm']],
  ['Snappy Return Pump', '1/4', C.pump(0.25, -0.8, 0), {}, ['techno', 'electro']],
  ['Click Kept Pump', '1/4', C.clickPump(0.04, 0.55, -0.5, 0), {}, ['house', 'tech house']],
  ['Bowed Pump', '1/4', C.pump(0.7, 0.4, 0), {}, ['future garage', 'ambient']],
  ['Glide Pump', '1/4', C.pump(0.5, -0.5, 0), { attack: 40, release: 15 }, ['deep house', 'lo-fi']],
  [
    'Rubber Pump',
    '1/4',
    C.pump(0.5, -0.6, 0.1),
    { attack: 80, release: 30, tension: -60 },
    ['nu disco', 'funk'],
  ],
  ['Half Pump Long Tail', '1/2', C.pump(0.8, -0.4, 0), {}, ['future bass', 'chill']],
  ['Bar Pump Swell', 'bar', C.pump(0.9, 0.2, 0), {}, ['ambient', 'cinematic']],
  ['Eighths Pump Tight', '1/8', C.pump(0.4, -0.7, 0.15), {}, ['trance', 'psytrance']],
  ['Triplet Pump', '1/4T', C.pump(0.6, -0.6, 0), {}, ['trap', 'future bass']],
  ['Dotted Pump', '1/4D', C.pump(0.55, -0.6, 0.05), {}, ['progressive house', 'melodic techno']],
  ['Four On Floor Bar Pump', 'bar', C.pumps(4, 0.5, -0.6, 0), {}, ['house', 'disco']],
  ['Kick And Clap Pump', 'bar', C.pumps(4, 0.35, -0.7, 0.2), {}, ['tech house', 'house']],
  [
    'Halftime Pump',
    'bar',
    [
      C.P(0, 0),
      C.P(0.3, 1, 'curve', -0.6),
      C.P(0.5, 1),
      C.P(0.5, 0.3),
      C.P(0.75, 1, 'curve', -0.5),
      C.P(1, 1),
    ],
    {},
    ['dubstep', 'trap'],
  ],
  [
    'Pump Into Stab',
    '1/4',
    [C.P(0, 0), C.P(0.3, 0.2, 'curve', 0.3), C.P(0.5, 1, 'curve', 0.7), C.P(1, 1)],
    {},
    ['electro house', 'complextro'],
  ],
  [
    'Pump Hold Release',
    '1/4',
    [C.P(0, 0), C.P(0.2, 0), C.P(0.6, 1, 'sCurve'), C.P(1, 1)],
    {},
    ['big room', 'trance'],
  ],
].map(([name, cycle, curve, glide, genre], at) =>
  shaped(
    name,
    ['pump', 'sidechain'],
    genre,
    ['pumping', 'bouncy', 'smooth', 'punchy'][at % 4],
    glide.attack ? [DEPTH('volume'), ATTACK, RELEASE] : [DEPTH('volume'), MIX('volume'), AMOUNT],
    {
      ...on('volume', cycle, { depth: 100, smoothing: 1 }),
      ...(glide.attack
        ? {
            volume_attack: glide.attack,
            volume_release: glide.release,
            volume_tension: glide.tension ?? 0,
          }
        : {}),
    },
    { volume: { a: curve } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Gates
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ Our step patterns, a bar of sixteenths each (twelve steps a bar of triplet eighths). */
const PATTERNS = [
  ['Eighth', 'x-x-x-x-x-x-x-x-', ['trance', 'edm']],
  ['Offbeat', '-x-x-x-x-x-x-x-x', ['house', 'garage']],
  ['Dotted', 'x--x--x--x--x-x-', ['progressive house', 'trance']],
  ['Three Three Two', 'x--x--x-x--x--x-', ['reggaeton', 'dancehall']],
  ['Gallop', 'x-xxx-xxx-xxx-xx', ['trance', 'hard trance']],
  ['Back Gallop', 'xx-xxx-xxx-xxx-x', ['psytrance', 'trance']],
  ['Skip', 'x-xx-x-xx-x-xx-x', ['uk garage', 'breaks']],
  ['Quarter Stab', 'x---x---x---x---', ['techno', 'house']],
  ['Offbeat Stab', '--x---x---x---x-', ['house', 'deep house']],
  ['Syncopated', 'x--x-x--x--x-x--', ['funk', 'nu disco']],
  ['Broken', 'xx-x-xx-x-xx-x-x', ['breaks', 'idm']],
  ['Rolling', 'x-xxx-x-x-xxx-x-', ['drum and bass', 'jungle']],
  ['Half Held', 'xxxxxxxx-x-x-x-x', ['trance', 'edm']],
  ['Build Up', 'x---x---x-x-xxxx', ['edm', 'big room']],
  ['Morse', 'xx-x--xxx-x--x--', ['idm', 'glitch']],
  ['Clave', 'x--x--x---x-x---', ['latin', 'afro house']],
  ['Bossa', 'x--x--x---x--x--', ['bossa nova', 'lounge']],
  ['Pulse Train', 'xxx-xxx-xxx-xxx-', ['trance', 'progressive']],
  ['Long Short', 'xxx-x-xxx-x-xxx-', ['electro', 'synthwave']],
  ['Accents', 'x4x4x4x4x4x4x4x4', ['trance', 'house']],
  ['Ghost Accents', 'x3-3x3-3x3-3x3-3', ['uk garage', 'house']],
  ['Waves Of Level', 'x753x753x753x753', ['ambient', 'trance']],
  ['Shuffle', 'x-xx-xx-xx-x', ['shuffle', 'blues']],
  ['Triplet Roll', 'xx-xx-xx-xx-', ['trap', 'drill']],
  ['Swung Triplets', 'x-x-x-x-x-x-', ['hip hop', 'neo-soul']],
  ['Habanera', 'x--xx-x-x--xx-x-', ['moombahton', 'afrobeat']],
  ['Four Plus Fill', 'x-x-x-xxx-x-x-xx', ['edm', 'electro']],
  ['Sparse', 'x-----x---x-----', ['minimal', 'dub techno']],
  ['Chopped Sixteenths', 'xxxxxxxxxxxxxxxx', ['trance', 'psytrance']],
  ['Stutter Ending', 'x-x-x-x-x-x-xxxx', ['edm', 'pop']],
  ['Two Step', 'x--x----x-x--x--', ['uk garage', '2-step']],
  ['Kick Off', 'x---x---x---xx-x', ['techno', 'hard techno']],
  ['Pumping Offbeat', '-xx--xx--xx--xx-', ['house', 'bass house']],
  ['Push Pull', 'xx--xx--xx--xx--', ['trance', 'uplifting']],
  ['Hiccup', 'x-x--x-x-x--x-x-', ['glitch hop', 'idm']],
  ['Late Stabs', '-x---x---x---x--', ['deep house', 'garage']],
  ['Waltz', 'x--x--x--x--', ['waltz', 'cinematic']],
  ['Swing Pulse', 'xx-xx-xx-xx-xx-x', ['swing', 'electro swing']],
  ['Ladder', 'x-------x---x-x-', ['edm', 'progressive house']],
  ['Afro Bell', 'x-x-xx-x-x-xx-x-', ['afro house', 'afrobeat']],
  ['Morse Long', 'xxx-x-xxx---x---', ['idm', 'minimal']],
  ['Quarter Rest', 'xxxxxxxxxxxx----', ['trance', 'edm']],
  ['Double Hit', 'xx--xx--x-x-xx--', ['dubstep', 'trap']],
  ['Ramp Levels', '1234567899876543', ['ambient', 'trance']],
  ['Saw Levels', '9753197531975319', ['psytrance', 'techno']],
  ['Stepped Fade', '9988776655443322', ['progressive house', 'trance']],
  ['Ghost Notes', 'x2x2-2x2x2x2-2x2', ['funk', 'r&b']],
];
/** Each pattern at three feels. */
const FEELS = [
  { word: 'Tight', duty: 0.5, smoothing: 1, glide: null },
  { word: 'Legato', duty: 0.92, smoothing: 3, glide: null },
  { word: 'Soft', duty: 0.75, smoothing: 0, glide: [12, 60] },
];

function gates() {
  return PATTERNS.flatMap(([word, pattern, genre], p) =>
    FEELS.map((feel, f) => {
      const triplet = pattern.length === 12;
      return shaped(
        `${word} Gate ${feel.word}`,
        ['gate', 'rhythmic'],
        genre,
        ['choppy', 'smooth', 'soft'][f],
        feel.glide ? [DEPTH('volume'), ATTACK, RELEASE] : [DEPTH('volume'), SWING, AMOUNT],
        {
          ...on('volume', 'bar', {
            depth: [100, 90, 100][(p + f) % 3],
            smoothing: feel.smoothing,
          }),
          ...(feel.glide ? { volume_attack: feel.glide[0], volume_release: feel.glide[1] } : {}),
          ...(triplet ? {} : { swing: [0, 0, 15][p % 3] }),
        },
        { volume: { a: C.steps(pattern, feel.duty) } },
      );
    }),
  );
}

/** ⛔ Two-bar gates: a phrase of two different bars, played legato (each run one hold). */
const LONG_GATES = [
  ['Call And Answer Gate', 'x-x-x-x-x-x-x-x-xxxxxxxx--------', ['trance', 'progressive']],
  ['Build Two Bar Gate', 'x-------x-------x---x---x-x-xxxx', ['edm', 'big room']],
  ['Breakdown Two Bar Gate', 'xxxxxxxx--------xxxx----xx--x---', ['trance', 'edm']],
  ['Stop Start Gate', 'xxxxxxxxxxxx----xxxxxxxx--------', ['house', 'disco']],
  ['Syncopated Phrase Gate', 'x--x--x-x--x--x-x-x-x-x-x-x-xxxx', ['reggaeton', 'moombahton']],
  ['Half Time Phrase Gate', 'x-------x-------x-------x---x-x-', ['dubstep', 'trap']],
  ['Rolling Phrase Gate', 'x-xxx-xxx-xxx-xxxxxxxxxx-x-x-x-x', ['psytrance', 'trance']],
  ['Answer Bar Gate', '----------------x-x-xx-xx-x-xxxx', ['techno', 'minimal']],
  ['Sparse Phrase Gate', 'x-----x---x---------x-----x-----', ['minimal', 'dub techno']],
  ['Double Time Phrase Gate', 'x---x---x---x---x-x-x-x-x-x-x-x-', ['drum and bass', 'jungle']],
  ['Swell And Chop Gate', '1234567899999999x-x-x-x-x-x-x-x-', ['future bass', 'edm']],
  ['Fading Echo Gate', 'x---7---5---3---x---7---5---3---', ['dub', 'ambient']],
].map(([name, pattern, genre], at) =>
  shaped(
    name,
    ['gate', 'two bars'],
    genre,
    ['evolving', 'rhythmic', 'dramatic'][at % 3],
    [DEPTH('volume'), SWING, AMOUNT],
    on('volume', '2 bars', { depth: 100, smoothing: 2 }),
    { volume: { a: C.steps(pattern, 1) } },
  ),
);

/** Ghost gates: a pattern at part depth, the gaps dipped rather than cut. */
const GHOSTS = [
  ['Gallop', 'x-xxx-xxx-xxx-xx', 45],
  ['Eighth', 'x-x-x-x-x-x-x-x-', 55],
  ['Offbeat', '-x-x-x-x-x-x-x-x', 50],
  ['Skip', 'x-xx-x-xx-x-xx-x', 40],
  ['Dotted', 'x--x--x--x--x-x-', 60],
  ['Rolling', 'x-xxx-x-x-xxx-x-', 45],
  ['Clave', 'x--x--x---x-x---', 55],
  ['Pulse Train', 'xxx-xxx-xxx-xxx-', 35],
  ['Two Step', 'x--x----x-x--x--', 50],
  ['Habanera', 'x--xx-x-x--xx-x-', 45],
  ['Push Pull', 'xx--xx--xx--xx--', 60],
  ['Afro Bell', 'x-x-xx-x-x-xx-x-', 50],
  ['Long Short', 'xxx-x-xxx-x-xxx-', 40],
  ['Hiccup', 'x-x--x-x-x--x-x-', 55],
  ['Swing Pulse', 'xx-xx-xx-xx-xx-x', 45],
].map(([word, pattern, depth], at) =>
  shaped(
    `Ghost ${word} Gate`,
    ['gate', 'subtle'],
    [
      ['pop', 'r&b'],
      ['house', 'deep house'],
      ['trance', 'progressive'],
    ][at % 3],
    'subtle',
    [DEPTH('volume'), ATTACK, RELEASE],
    { ...on('volume', 'bar', { depth, smoothing: 2 }), volume_attack: 5, volume_release: 30 },
    { volume: { a: C.steps(pattern, 0.85) } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Tremolos and swells
// ─────────────────────────────────────────────────────────────────────────────

const WAVES = [
  ['Sine', C.sine(0, 1), 'smooth'],
  ['Triangle', C.triangle(0, 1), 'even'],
  ['Square', C.square(0, 1, 0.5), 'hard'],
  ['Saw Down', C.ramp(1, 0, 0), 'plucky'],
  ['Saw Up', C.ramp(0, 1, 0), 'swelling'],
];
function tremolos() {
  const rates = [
    ['1/8', 70],
    ['1/16', 60],
    ['1/8T', 80],
    ['1/4', 90],
    ['1/16T', 55],
    ['1/4D', 75],
    ['1/2', 85],
    ['1/32', 45],
  ];
  return WAVES.flatMap(([word, curve, character], w) =>
    rates.map(([cycle, depth], r) =>
      shaped(
        `${word} Tremolo ${SAID[cycle]}`,
        ['tremolo', 'volume'],
        [
          ['indie', 'surf rock'],
          ['electronica', 'pop'],
          ['synthwave', 'retro'],
        ][(w + r) % 3],
        character,
        [DEPTH('volume'), MIX('volume'), AMOUNT],
        on('volume', cycle, { depth: depth - 10 * (w % 2), smoothing: w === 2 ? 2 : 0 }),
        { volume: { a: curve } },
      ),
    ),
  );
}

const FREE_TREMOLOS = [
  ['Amp Tremolo Slow', 3.2, C.sine(0, 1), 55],
  ['Amp Tremolo Medium', 5.5, C.sine(0, 1), 60],
  ['Amp Tremolo Fast', 8, C.sine(0, 1), 50],
  ['Bias Tremolo Choppy', 6.5, C.waves(0, 1, 1), 80],
  ['Optical Throb', 4.2, [C.P(0, 0), C.P(0.3, 1, 'curve', -0.6), C.P(1, 0, 'curve', 0.3)], 70],
  ['Helicopter Chop', 14, C.square(0, 1, 0.45), 100],
  ['Hummingbird Flutter', 22, C.sine(0, 1), 70],
  ['Ring Tremolo Low', 45, C.sine(0, 1), 100],
  ['Ring Tremolo High', 110, C.sine(0, 1), 100],
  ['Drunk Sway', 1.3, C.wander(dice(11), 6, 0.2, 1), 60],
  ['Slow Pulse Breathing', 0.5, C.swell(0, 1), 70],
  ['Vintage Organ Throb', 6.8, C.triangle(0, 1), 45],
  ['Bright Choppy Shimmer', 11, C.square(0, 1, 0.6), 60],
  ['Gentle Pulse Wash', 2.4, C.sine(0, 1), 35],
  ['Bowed Throb', 3.6, [C.P(0, 0), C.P(0.5, 1, 'curve', 0.6), C.P(1, 0, 'curve', -0.6)], 65],
  ['Ring Tremolo Sub', 28, C.sine(0, 1), 100],
].map(([name, hz, curve, depth], at) =>
  shaped(
    name,
    ['tremolo', 'free'],
    [
      ['rock', 'blues'],
      ['soul', 'gospel'],
      ['experimental', 'sound design'],
    ][at % 3],
    ['vintage', 'wobbly', 'fluttering'][at % 3],
    [knob('Rate', 'volume_rate'), DEPTH('volume'), AMOUNT],
    on('volume', hz, { depth, smoothing: 0 }),
    { volume: { a: curve } },
  ),
);

const SWELLS = [
  ['Reverse Swell Quarters', '1/4', C.powerRamp(0, 1, 0.5)],
  ['Reverse Swell Halves', '1/2', C.powerRamp(0, 1, 0.6)],
  ['Reverse Swell Bar', 'bar', C.powerRamp(0, 1, 0.7)],
  ['Bowed Swell Bar', 'bar', C.swell(0.05, 1)],
  ['Fade In Four Bars', '4 bars', C.ramp(0, 1, 0.4)],
  ['Fade Out Four Bars', '4 bars', C.ramp(1, 0, -0.3)],
  ['Breathing Pad Two Bars', '2 bars', C.swell(0.25, 1)],
  ['Pluck Decay Eighths', '1/8', [C.P(0, 1), C.P(1, 0, 'power', 0.6)]],
  ['Pluck Decay Quarters', '1/4', [C.P(0, 1), C.P(1, 0, 'power', 0.4)]],
  ['Gated Decay Dotted', '1/8D', [C.P(0, 1), C.P(0.7, 0.1, 'curve', -0.6), C.P(0.7, 0), C.P(1, 0)]],
  ['Bloom Every Bar', 'bar', [C.P(0, 0), C.P(0.6, 1, 'sCurve'), C.P(1, 1)]],
  ['Wave Swells Bar', 'bar', C.waves(0, 1, 4)],
  ['Stair Swell Bar', 'bar', C.stairs(0.1, 1, 8)],
  ['Stair Fade Bar', 'bar', C.stairs(1, 0.1, 8)],
  ['Smooth Stair Rise Two Bars', '2 bars', C.stairs(0, 1, 6, true)],
].map(([name, cycle, curve], at) =>
  shaped(
    name,
    ['swell', 'volume'],
    [
      ['ambient', 'cinematic'],
      ['future bass', 'chill'],
      ['post rock', 'shoegaze'],
    ][at % 3],
    ['swelling', 'airy', 'dreamy'][at % 3],
    [DEPTH('volume'), MIX('volume'), AMOUNT],
    on('volume', cycle, { depth: 100, smoothing: 0 }),
    { volume: { a: curve } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Pan and width
// ─────────────────────────────────────────────────────────────────────────────

const PANS = [
  ['Sine Pan Bar', 'bar', C.sine(0, 1), 0, {}],
  ['Sine Pan Halves', '1/2', C.sine(0.1, 0.9), 0, {}],
  ['Sine Pan Quarters', '1/4', C.sine(0.2, 0.8), 0, {}],
  ['Triangle Pan Eighths', '1/8', C.triangle(0.15, 0.85), 1, {}],
  ['Ping Pong Eighths', '1/4', C.square(0, 1), 0, {}],
  ['Ping Pong Sixteenths', '1/8', C.square(0.1, 0.9), 0, {}],
  ['Ping Pong Triplets', '1/4T', C.square(0.05, 0.95), 2, {}],
  ['Slow Orbit Four Bars', '4 bars', C.sine(0, 1), 4, {}],
  ['Orbit Two Bars', '2 bars', C.sine(0, 1), 4, {}],
  ['Random Place Eighths', '1/8', C.flat(0.5), 0, { random: 80 }],
  ['Random Place Quarters', '1/4', C.flat(0.5), 0, { random: 100 }],
  ['Sample Hold Pan', 'bar', C.held(dice(7), 8, 0, 1), 0, {}],
  ['Haas Sway Bar', 'bar', C.sine(0, 1), 0, { delay: 18, delayMix: 100 }],
  ['Haas Flick Quarters', '1/4', C.square(0.2, 0.8), 0, { delay: 12, delayMix: 80 }],
  ['Time Pan Drift', '2 bars', C.sine(0.1, 0.9), 0, { delay: 30, delayMix: 60 }],
  ['Linear Law Sweep', 'bar', C.triangle(0, 1), 2, {}],
  ['Balance Law Rock', '1/2', C.sine(0, 1), 3, {}],
  ['Pan Left Lean Sway', '1/4', C.sine(0.1, 0.6), 0, { offset: -20 }],
  ['Pan Right Lean Sway', '1/4', C.sine(0.4, 0.9), 0, { offset: 20 }],
  ['Drunk Pan', 'bar', C.wander(dice(5), 7, 0.1, 0.9), 0, {}],
  [
    'Stair Pan Bar',
    'bar',
    [C.P(0, 0), C.P(0.5, 1, 'stairs', -0.43), C.P(1, 0, 'stairs', -0.43)],
    0,
    {},
  ],
  ['Spin Dotted', '1/4D', C.sine(0, 1), 4, {}],
  ['Hats Spread Pan', '1/16', C.square(0.3, 0.7), 1, {}],
  [
    'Pendulum Pan Halves',
    '1/2',
    [
      C.P(0, 0.5),
      C.P(0.25, 1, 'curve', 0.5),
      C.P(0.5, 0.5, 'curve', -0.5),
      C.P(0.75, 0, 'curve', 0.5),
      C.P(1, 0.5, 'curve', -0.5),
    ],
    1,
    {},
  ],
].map(([name, cycle, curve, law, extra], at) =>
  shaped(
    name,
    ['pan', 'stereo'],
    [
      ['house', 'techno'],
      ['psychedelic', 'ambient'],
      ['pop', 'electronica'],
    ][at % 3],
    ['moving', 'wide', 'swirling'][at % 3],
    [DEPTH('pan'), MIX('pan'), AMOUNT],
    {
      ...on('pan', cycle, { depth: 100, smoothing: law === 0 && at % 5 === 4 ? 3 : 0 }),
      pan_law: law,
      ...(extra.random ? { pan_random: extra.random } : {}),
      ...(extra.delay ? { pan_delay: extra.delay, pan_delay_mix: extra.delayMix } : {}),
      ...(extra.offset ? { pan_offset: extra.offset } : {}),
    },
    { pan: { a: curve } },
  ),
);

const WIDTHS = [
  ['Breathing Width Bar', 'bar', C.swell(0.25, 1), 0],
  ['Breathing Width Halves', '1/2', C.swell(0.3, 0.9), 0],
  ['Mono On The Beat', '1/4', C.pump(0.5, -0.5, 0), 0],
  ['Wide On The Offbeat', '1/4', [C.H(0, 0.4), C.H(0.5, 1), C.H(1, 1)], 0],
  ['Mono To Wide Four Bars', '4 bars', C.ramp(0, 1, 0.3), 1],
  ['Wide To Mono Four Bars', '4 bars', C.ramp(1, 0, -0.3), 1],
  ['Width Flutter Sixteenths', '1/16', C.triangle(0.3, 1), 1],
  ['Width Steps Bar', 'bar', C.steps('x4x7x2x9x4x7x2x9'), 1],
  ['Narrow Pulse Eighths', '1/8', C.square(0.2, 0.75), 0],
  ['Super Wide Throb', '1/2', C.sine(0.6, 1), 0],
  ['Width Chop Gallop', 'bar', C.steps('x-xxx-xxx-xxx-xx', 1, 0.3), 0],
  ['Width Drift Two Bars', '2 bars', C.wander(dice(19), 5, 0.3, 1), 1],
].map(([name, cycle, curve, comp], at) =>
  shaped(
    name,
    ['width', 'stereo'],
    [
      ['future bass', 'pop'],
      ['ambient', 'chill'],
      ['edm', 'progressive house'],
    ][at % 3],
    ['wide', 'breathing', 'spacious'][at % 3],
    [DEPTH('width'), MIX('width'), AMOUNT],
    { ...on('width', cycle, { depth: 100 }), width_compensation: comp },
    { width: { a: curve } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Filter
// ─────────────────────────────────────────────────────────────────────────────

/** The filter's type (`FILTER_TYPES`) and character (`CHARACTERS`). */
const LP = 0;
const HP = 1;
const BP = 2;
const NOTCH = 3;
const PEAK = 4;

/** ⛔ A filter shaper: its type, slope, character, range and resonance, then its block. */
function filter(
  type,
  {
    slope = 1,
    character = 0,
    low = 120,
    high = 12000,
    res = 30,
    drive = 0,
    spread = 0,
    peak = 12,
  } = {},
) {
  return {
    filter_type: type,
    filter_slope: slope,
    filter_character: character,
    filter_low: low,
    filter_high: high,
    filter_resonance: res,
    ...(drive ? { filter_drive: drive } : {}),
    ...(spread ? { filter_spread: spread } : {}),
    ...(type === PEAK ? { filter_peak_gain: peak } : {}),
  };
}

const WOBBLES = [
  [
    'Wub Quarters',
    '1/4',
    C.sine(0, 1),
    { res: 70, drive: 6, low: 80, high: 3000 },
    ['dubstep', 'riddim'],
  ],
  [
    'Wub Eighths',
    '1/8',
    C.sine(0, 1),
    { res: 70, drive: 8, low: 80, high: 3500 },
    ['dubstep', 'brostep'],
  ],
  [
    'Wub Triplets',
    '1/8T',
    C.sine(0, 1),
    { res: 65, drive: 6, low: 90, high: 3000 },
    ['dubstep', 'riddim'],
  ],
  [
    'Wub Sixteenths',
    '1/16',
    C.triangle(0, 1),
    { res: 60, drive: 10, low: 100, high: 4000 },
    ['neurofunk', 'dubstep'],
  ],
  [
    'Wub Halves',
    '1/2',
    C.sine(0, 1),
    { res: 75, drive: 4, low: 70, high: 2500 },
    ['dubstep', 'trap'],
  ],
  [
    'Wub Dotted',
    '1/4D',
    C.sine(0, 1),
    { res: 70, drive: 6, low: 80, high: 3000 },
    ['dubstep', 'bass house'],
  ],
  [
    'Saw Wub Eighths',
    '1/8',
    C.ramp(1, 0, -0.4),
    { res: 65, drive: 8, low: 90, high: 5000 },
    ['brostep', 'electro house'],
  ],
  [
    'Square Wub Quarters',
    '1/4',
    C.square(0, 1),
    { res: 60, drive: 6, low: 120, high: 4000 },
    ['riddim', 'dubstep'],
  ],
  [
    'Yoi Wub',
    '1/4',
    [C.P(0, 0), C.P(0.4, 1, 'curve', 0.5), C.P(1, 0.1, 'curve', -0.3)],
    { res: 80, drive: 6, low: 200, high: 2500, character: 1 },
    ['dubstep', 'brostep'],
  ],
  [
    'Talking Wub',
    'bar',
    C.steps('x4x7-2x9x4-7x2x9'),
    { res: 75, low: 150, high: 3200, character: 1 },
    ['dubstep', 'riddim'],
  ],
  [
    'Growl Wub',
    '1/8T',
    C.waves(0, 1, 2),
    { res: 70, drive: 12, low: 100, high: 3000, character: 2 },
    ['neurofunk', 'drum and bass'],
  ],
  [
    'Warm Wub Halves',
    '1/2',
    C.triangle(0, 1),
    { res: 55, drive: 4, low: 100, high: 2000, character: 1, slope: 2 },
    ['dub', 'reggae'],
  ],
].map(([name, cycle, curve, f, genre], at) =>
  shaped(
    name,
    ['wub', 'filter'],
    genre,
    ['wobbly', 'growling', 'heavy'][at % 3],
    [CUTOFF, RESO, DEPTH('filter')],
    { ...on('filter', cycle, { depth: 100, smoothing: 1 }), ...filter(LP, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

/** Sweeps: each type at a few cycles and shapes. */
function sweeps() {
  const types = [
    [LP, 'Low Pass', { low: 300, high: 12000, res: 35 }],
    [HP, 'High Pass', { low: 40, high: 2500, res: 30 }],
    [BP, 'Band Pass', { low: 200, high: 6000, res: 45 }],
    [NOTCH, 'Notch', { low: 200, high: 8000, res: 40 }],
    [PEAK, 'Peak', { low: 250, high: 7000, res: 50, peak: 12 }],
  ];
  const motions = [
    ['Sweep Bar', 'bar', C.swell(0, 1)],
    ['Sweep Two Bars', '2 bars', C.sine(0, 1)],
    ['Wah Quarters', '1/4', C.triangle(0, 1)],
    ['Flick Eighths', '1/8', C.ramp(1, 0, -0.5)],
  ];
  return types.flatMap(([type, word, f], t) =>
    motions.map(([motion, cycle, curve], m) =>
      shaped(
        `${word} ${motion}`,
        ['sweep', 'filter'],
        [
          ['house', 'disco'],
          ['techno', 'acid'],
          ['funk', 'nu disco'],
          ['trance', 'progressive'],
        ][(t + m) % 4],
        ['sweeping', 'resonant', 'vocal', 'acid'][(t + m) % 4],
        [CUTOFF, RESO, DEPTH('filter')],
        { ...on('filter', cycle, { depth: 100 }), ...filter(type, { slope: 1, ...f }) },
        { filter: { a: curve } },
      ),
    ),
  );
}

const BUILDS = [
  ['High Pass Build Four Bars', HP, '4 bars', C.ramp(0, 1, 0.5), { low: 30, high: 2000, res: 40 }],
  ['High Pass Build Two Bars', HP, '2 bars', C.ramp(0, 1, 0.4), { low: 40, high: 1500, res: 50 }],
  [
    'Low Pass Opening Four Bars',
    LP,
    '4 bars',
    C.ramp(0, 1, 0.3),
    { low: 200, high: 18000, res: 30 },
  ],
  [
    'Low Pass Closing Four Bars',
    LP,
    '4 bars',
    C.ramp(1, 0, -0.3),
    { low: 250, high: 18000, res: 35 },
  ],
  ['Band Pass Rise Four Bars', BP, '4 bars', C.ramp(0, 1, 0.3), { low: 150, high: 8000, res: 55 }],
  [
    'Resonant Riser Two Bars',
    LP,
    '2 bars',
    C.powerRamp(0, 1, 0.5),
    { low: 300, high: 15000, res: 75 },
  ],
  ['Stepped Riser Four Bars', HP, '4 bars', C.stairs(0, 1, 16), { low: 40, high: 3000, res: 45 }],
  [
    'Drop Filter Return',
    LP,
    '4 bars',
    [C.P(0, 0.2), C.P(0.75, 0.6, 'curve', 0.4), C.P(0.75, 1), C.P(1, 1)],
    { low: 300, high: 20000, res: 40 },
  ],
].map(([name, type, cycle, curve, f], at) =>
  shaped(
    name,
    ['build', 'transition'],
    [
      ['edm', 'big room'],
      ['trance', 'progressive house'],
      ['techno', 'house'],
    ][at % 3],
    ['rising', 'tense', 'building'][at % 3],
    [CUTOFF, RESO, MIX('filter')],
    { ...on('filter', cycle, { depth: 100 }), ...filter(type, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

const STEPPED_FILTERS = [
  [
    'Acid Steps',
    'bar',
    C.steps('x4x7x2x9x4x7x2x9'),
    LP,
    { low: 200, high: 5000, res: 80, character: 1, drive: 8 },
  ],
  [
    'Acid Steps Slide',
    'bar',
    C.steps('x4x7x2x9x4x7x2x9'),
    LP,
    { low: 200, high: 5000, res: 80, character: 1, drive: 8 },
    6,
  ],
  ['Sample Hold Filter', 'bar', C.held(dice(23), 16, 0, 1), LP, { low: 300, high: 8000, res: 55 }],
  ['Sample Hold Band', 'bar', C.held(dice(29), 8, 0, 1), BP, { low: 300, high: 6000, res: 60 }],
  [
    'Filter Gate Eighths',
    'bar',
    C.steps('x-x-x-x-x-x-x-x-', 0.6),
    LP,
    { low: 150, high: 9000, res: 45 },
  ],
  [
    'Filter Gate Offbeat',
    'bar',
    C.steps('-x-x-x-x-x-x-x-x', 0.8),
    LP,
    { low: 200, high: 10000, res: 40 },
  ],
  ['Filter Stairs Up Bar', 'bar', C.stairs(0, 1, 8), LP, { low: 300, high: 9000, res: 50 }],
  ['Filter Stairs Down Bar', 'bar', C.stairs(1, 0, 8), LP, { low: 300, high: 9000, res: 50 }],
  ['High Pass Steps', 'bar', C.steps('x37-x5-9x37-x5-9'), HP, { low: 60, high: 3000, res: 40 }],
  ['Arp Filter Pattern', 'bar', C.steps('x5x3x7x5x3x7x5x9'), BP, { low: 400, high: 5000, res: 50 }],
  [
    'Pluck Filter Envelope',
    '1/8',
    [C.P(0, 1), C.P(1, 0, 'power', 0.5)],
    LP,
    { low: 300, high: 9000, res: 45 },
  ],
  [
    'Pluck Filter Sixteenths',
    '1/16',
    [C.P(0, 1), C.P(1, 0, 'power', 0.4)],
    LP,
    { low: 400, high: 7000, res: 50 },
  ],
].map(([name, cycle, curve, type, f, smoothing = 1], at) =>
  shaped(
    name,
    ['stepped', 'filter'],
    [
      ['acid house', 'techno'],
      ['idm', 'electronica'],
      ['trance', 'psytrance'],
    ][at % 3],
    ['squelchy', 'stepped', 'plucky'][at % 3],
    [CUTOFF, RESO, DEPTH('filter')],
    { ...on('filter', cycle, { depth: 100, smoothing }), ...filter(type, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

const WAHS = [
  ['Envelope Wah', BP, { low: 300, high: 3000, res: 60 }, 120],
  ['Envelope Low Pass Funk', LP, { low: 250, high: 6000, res: 55 }, 150],
  ['Envelope Ducked Filter', LP, { low: 300, high: 14000, res: 25 }, -150],
  ['Envelope High Pass Lift', HP, { low: 40, high: 1200, res: 35 }, 140],
  ['Envelope Peak Bark', PEAK, { low: 400, high: 3500, res: 55, peak: 15 }, 160],
  ['Envelope Notch Sweep', NOTCH, { low: 300, high: 6000, res: 45 }, 130],
].map(([name, type, f, follow], at) =>
  shaped(
    name,
    ['envelope', 'filter'],
    [
      ['funk', 'disco'],
      ['soul', 'r&b'],
      ['rock', 'blues'],
    ][at % 3],
    ['funky', 'expressive', 'quacky'][at % 3],
    [k('filter', 'follow', 'Follow'), RESO, CUTOFF],
    {
      ...on('filter', 'bar', { depth: 100, follow, follow_attack: 3, follow_release: 120 }),
      ...filter(type, { slope: 1, ...f }),
    },
    { filter: { a: C.flat(follow > 0 ? 0 : 1) } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Time
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The time shaper: its range, its fade at each jump, its read head. */
const time = (range = 0, fade = 2, quality = 1) => ({
  time_range: range,
  time_fade: fade,
  time_quality: quality,
});

const TIMES = [
  ['Half Speed Two Bars', '2 bars', C.slowDown(0.5), 0],
  ['Two Thirds Speed Bar', 'bar', C.slowDown(2 / 3), 0],
  ['Stutter Two Bar', 'bar', C.stutter(2), 0],
  ['Stutter Four Bar', 'bar', C.stutter(4), 0],
  ['Stutter Eight Bar', 'bar', C.stutter(8), 0],
  ['Stutter Sixteen Bar', 'bar', C.stutter(16), 0],
  ['Stutter Three Half Bar', '1/2', C.stutter(3), 0],
  ['Stutter Six Half Bar', '1/2', C.stutter(6), 0],
  ['Backwards Half Bar', 'bar', C.backwards(), 0],
  ['Backwards Quarters', '1/2', C.backwards(), 0],
  ['Tape Stop Bar', 'bar', C.tapeStop(), 0],
  ['Tape Stop Two Bars', '2 bars', C.tapeStop(), 0],
  ['Tape Stop Last Beat', 'bar', C.stopAtEnd(0.25), 0],
  ['Tape Stop Last Half', '2 bars', C.stopAtEnd(0.5), 0],
  ['Rewind Flick', 'bar', [C.P(0, 1), C.P(0.75, 1), C.P(1, 0.3, 'curve', 0.6)], 0],
  ['Repeat Last Beat', 'bar', [C.H(0, 1), C.H(0.75, 0.25), C.H(1, 0.25)], 0],
  ['Echo Beat Three', 'bar', [C.H(0, 1), C.H(0.5, 0.5), C.H(0.75, 1), C.H(1, 1)], 0],
  ['Skipping Record', '1/2', [C.H(0, 1), C.H(0.375, 0.875), C.H(0.625, 1), C.H(1, 1)], 0],
  ['Drunk Time', '2 bars', C.wander(dice(31), 8, 0.85, 1), 1],
  ['Swing Drag', '1/4', [C.P(0, 1), C.P(0.5, 0.85, 'sCurve'), C.P(1, 1, 'sCurve')], 0],
  [
    'Scratch Back Forth',
    '1/4',
    [C.P(0, 1), C.P(0.25, 0.6, 'sCurve'), C.P(0.5, 1, 'sCurve'), C.P(1, 1)],
    0,
  ],
  [
    'Record Brake Rewind',
    '2 bars',
    [C.P(0, 1), C.P(0.6, 1), C.P(0.85, 0.85, 'power', 0.33), C.P(1, 1, 'curve', -0.6)],
    0,
  ],
  ['Warble Tape', 'bar', C.sine(0, 1), 7],
  ['Vibrato Eighths', '1/8', C.sine(0, 1), 5],
  ['Chorus Waver', 2.2, C.sine(0, 1), 6],
  ['Flutter Fast', 7.5, C.sine(0, 1), 5],
  ['Detune Drift', 0.6, C.wander(dice(37), 6, 0, 1), 7],
].map(([name, cycle, curve, range], at) =>
  shaped(
    name,
    ['time', range >= 5 ? 'modulation' : 'glitch'],
    range >= 5
      ? [
          ['lo-fi', 'chillhop'],
          ['indie', 'bedroom pop'],
          ['synthwave', 'vaporwave'],
        ][at % 3]
      : [
          ['hip hop', 'trap'],
          ['edm', 'dubstep'],
          ['breaks', 'glitch hop'],
        ][at % 3],
    range >= 5 ? 'wobbly' : ['glitchy', 'slowed', 'stuttering'][at % 3],
    [DEPTH('time'), MIX('time'), AMOUNT],
    { ...on('time', cycle, { depth: 100 }), ...time(range, range >= 5 ? 0 : 3) },
    { time: { a: curve } },
  ),
);

const HALF_TIMES = [
  ['Half Time Drop', 1, 0],
  ['Two Thirds Drag', 2, 0],
  ['Two Thirds Fade Two Bars', 2, 4],
  ['Quarter Time Crawl', 3, 0],
  ['Quarter Time Slow Sink', 3, 3],
  // ⚠ Heard only since Half Time's fade comes in from the music at speed with nothing drawn.
  ['Half Time Fade In Bar', 1, 3],
  ['Half Time Two Bar Glide', 1, 4],
].map(([name, half, fade], at) =>
  shaped(
    name,
    ['half time', 'time'],
    [
      ['trap', 'dubstep'],
      ['hip hop', 'phonk'],
      ['future bass', 'edm'],
    ][at % 3],
    ['slowed', 'heavy', 'dragging'][at % 3],
    [MIX('time'), knob('Half Time', 'half_time'), AMOUNT],
    { ...on('time', 'bar', { depth: 100 }), ...time(0, 4), half_time: half, half_time_fade: fade },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Noise
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ A noise shaper: which noise, its level at the curve's top, its band and its pitch. */
const noise = (type, trim = -18, low = 120, high = 20000, extra = {}) => ({
  noise_type: NOISE[type],
  noise_trim: trim,
  noise_low_cut: low,
  noise_high_cut: high,
  ...extra,
});

const BURST = [C.P(0, 1), C.P(0.25, 0, 'curve', -0.5), C.P(1, 0)];
const NOISE_ON_BEAT = [
  [
    'Snare Body Layer',
    'Snare Body',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.7, 0, 'curve', -0.6), C.P(1, 0)],
    -6,
    200,
    12000,
  ],
  [
    'Clap Body Layer',
    'Clap Body',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.65, 0, 'curve', -0.6), C.P(1, 0)],
    -6,
    300,
    14000,
  ],
  ['Kick Body Thud', 'Kick Body', '1/4', BURST, -4, 20, 400],
  ['Tom Body Rolls', 'Tom Body', '1/8', BURST, -8, 40, 2000],
  [
    'Rim Clicks',
    'Rim Body',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.6, 0, 'curve', -0.7), C.P(1, 0)],
    -10,
    400,
    9000,
  ],
  ['Hand Drum Pulse', 'Hand Drum Body', '1/8', BURST, -8, 80, 6000],
  [
    'Ride Wash Layer',
    'Ride Body',
    '1/4',
    [C.P(0, 1), C.P(1, 0.1, 'curve', -0.4)],
    -14,
    2000,
    20000,
  ],
  ['Crash Every Bar', 'Crash Body', 'bar', [C.P(0, 1), C.P(1, 0, 'curve', -0.6)], -10, 1500, 20000],
  [
    'Splash Every Half',
    'Splash Body',
    '1/2',
    [C.P(0, 1), C.P(0.8, 0, 'curve', -0.6), C.P(1, 0)],
    -12,
    2000,
    20000,
  ],
  [
    'Swish Offbeats',
    'Swish Body',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.8, 0, 'curve', -0.5), C.P(1, 0)],
    -12,
    1000,
    18000,
  ],
  [
    'Bell Accents',
    'Bell Body',
    'bar',
    [C.P(0, 1), C.P(0.4, 0, 'curve', -0.5), C.P(1, 0)],
    -12,
    500,
    15000,
  ],
  ['Tambourine Shake', 'Tambourine', '1/8', BURST, -14, 3000, 20000],
  ['Cabasa Sixteenths', 'Cabasa', '1/16', BURST, -14, 3000, 18000],
  [
    'Shaker Eighths',
    'Shaker',
    '1/8',
    [C.P(0, 0.3), C.P(0.4, 1, 'curve', 0.5), C.P(1, 0.2, 'curve', -0.4)],
    -14,
    2500,
    18000,
  ],
  ['Hats Noise Layer', 'Hats', '1/8', BURST, -12, 5000, 20000],
  [
    'Brush Strokes',
    'Brush',
    '1/4',
    [C.P(0, 0.2), C.P(0.5, 1, 'sCurve'), C.P(1, 0.2, 'sCurve')],
    -12,
    800,
    12000,
  ],
  ['Ticks Sixteenths', 'Ticks', '1/16', BURST, -14, 1000, 20000],
  ['Gravel Crunch Steps', 'Gravel', '1/8', BURST, -12, 300, 12000],
];

const NOISE_RISERS = [
  [
    'White Riser Four Bars',
    'White',
    '4 bars',
    C.ramp(0, 1, 0.5),
    [C.P(0, 0.2), C.P(1, 1, 'curve', 0.3)],
    -10,
    300,
  ],
  ['Pink Riser Two Bars', 'Pink', '2 bars', C.ramp(0, 1, 0.4), [C.P(0, 0.3), C.P(1, 1)], -10, 200],
  ['Air Riser Four Bars', 'Air', '4 bars', C.powerRamp(0, 1, 0.4), null, -12, 2000],
  ['Wind Riser Four Bars', 'Wind', '4 bars', C.ramp(0, 1, 0.3), [C.P(0, 0), C.P(1, 1)], -10, 150],
  ['Steam Riser Two Bars', 'Steam', '2 bars', C.ramp(0, 1, 0.6), null, -12, 1000],
  ['Surf Swell Four Bars', 'Surf', '4 bars', C.swell(0, 1), null, -12, 100],
  ['Gust Swells Bar', 'Gusts', 'bar', C.swell(0.1, 1), null, -14, 200],
  [
    'White Downlifter Four Bars',
    'White',
    '4 bars',
    C.ramp(1, 0, -0.4),
    [C.P(0, 1), C.P(1, 0)],
    -10,
    300,
  ],
  [
    'Pink Downlifter Two Bars',
    'Pink',
    '2 bars',
    C.ramp(1, 0, -0.5),
    [C.P(0, 1), C.P(1, 0.2)],
    -12,
    200,
  ],
  ['Velvet Riser Bar', 'Velvet', 'bar', C.ramp(0, 1, 0.5), null, -12, 500],
  ['Blue Sweep Riser', 'Blue', '4 bars', C.ramp(0, 1, 0.4), [C.P(0, 0), C.P(1, 1)], -14, 1000],
  ['Waterfall Wash Build', 'Waterfall', '4 bars', C.ramp(0, 1, 0.2), null, -12, 100],
].map(([name, type, cycle, a, b, trim, low], at) =>
  shaped(
    name,
    ['riser', 'noise'],
    [
      ['edm', 'big room'],
      ['trance', 'progressive house'],
      ['dubstep', 'trap'],
    ][at % 3],
    name.includes('Down') ? 'falling' : 'rising',
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    {
      ...on('noise', cycle, { depth: 100 }),
      ...noise(type, trim, low, 20000, { noise_pitch: 12 }),
    },
    { noise: { a, ...(b ? { b } : {}) } },
  ),
);

const NOISE_BEDS = [
  ['Record Crackle Bed', 'Crackle', -12, 300, 12000],
  ['Tape Hiss Bed', 'Tape', -16, 2000, 16000],
  ['Rain Window Bed', 'Rain', -22, 200, 14000],
  ['Radio Static Bed', 'Radio', -14, 400, 6000],
  ['Fan Hum Bed', 'Fan', -12, 40, 3000],
  ['Mains Hum Bed', 'Hum 50', -16, 40, 2000],
  ['Stream Bed', 'Stream', -12, 150, 12000],
  ['Leaves Bed', 'Leaves', -12, 300, 15000],
  ['Crowd Murmur Bed', 'Murmur', -12, 150, 8000],
  ['Applause Bed', 'Applause', -14, 300, 14000],
  ['Bubbles Bed', 'Bubbles', -12, 200, 10000],
  ['Fire Crackle Bed', 'Fire', -12, 150, 14000],
  ['Surface Noise Bed', 'Surface', -12, 200, 10000],
  ['Digital Hash Bed', 'Digital', -18, 1000, 20000],
  ['Buzz Bed', 'Buzz', -18, 60, 5000],
  ['Rumble Bed', 'Rumble', -10, 20, 300],
].map(([name, type, trim, low, high], at) =>
  shaped(
    name,
    ['bed', 'noise'],
    [
      ['lo-fi', 'chillhop'],
      ['ambient', 'field recording'],
      ['hip hop', 'boom bap'],
    ][at % 3],
    ['dusty', 'textured', 'atmospheric'][at % 3],
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    // ⚠ Ducked by the beat: the bed breathes with the music under it.
    { ...on('noise', '1/4', { depth: 60 }), ...noise(type, trim, low, high) },
    { noise: { a: [C.P(0, 0.4), C.P(0.6, 1, 'curve', -0.4), C.P(1, 1)] } },
  ),
);

const NOISE_RHYTHMS = [
  ['Sizzle Gate', 'Sizzle', 'bar', C.steps('x-x-x-x-x-x-x-x-', 0.5), -18, 3000],
  ['Metal Clank Steps', 'Metal', 'bar', C.steps('x--x--x---x--x--', 0.4), -18, 500],
  ['Static Bursts', 'Static', 'bar', C.steps('x---x-x---x---xx', 0.5), -18, 300],
  ['Chopped Noise Groove', 'Chopped', '1/4', C.flat(1), -20, 300],
  ['Sample Hold Noise', 'Sample Hold', 'bar', C.held(dice(41), 16, 0, 1), -18, 200],
  ['Dropout Crackles', 'Dropouts', '1/2', C.flat(1), -22, 300],
  ['Crunch Steps', 'Crunch', 'bar', C.steps('x-xx-x-xx-x-xx-x', 0.5), -18, 400],
  ['Narrow Whistle Pulses', 'Narrow', '1/8', BURST, -18, 500],
  ['Low Band Thumps', 'Low Band', '1/4', BURST, -14, 20],
  ['Mid Band Chuffs', 'Mid Band', '1/8', BURST, -16, 200],
  ['High Band Ticks', 'High Band', '1/16', BURST, -20, 2000],
  ['Dark Noise Pulses', 'Dark', '1/4', C.pump(0.5, -0.4, 0), -16, 40],
  [
    'Breath Puffs',
    'Breath',
    '1/2',
    [C.P(0, 0), C.P(0.3, 1, 'sCurve'), C.P(0.6, 0, 'sCurve'), C.P(1, 0)],
    -18,
    300,
  ],
  ['Violet Spray Gate', 'Violet', 'bar', C.steps('xxx-xxx-xxx-xxx-', 0.8), -24, 4000],
  ['Brown Rumble Swells', 'Brown', '1/2', C.swell(0, 1), -14, 20],
  [
    'Hiss Offbeats',
    'Hiss',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.9, 0, 'curve', -0.5), C.P(1, 0)],
    -20,
    2000,
  ],
].map(([name, type, cycle, curve, trim, low], at) =>
  shaped(
    name,
    ['rhythmic', 'noise'],
    [
      ['techno', 'industrial'],
      ['house', 'minimal'],
      ['idm', 'glitch'],
    ][at % 3],
    ['gritty', 'percussive', 'textured'][at % 3],
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    { ...on('noise', cycle, { depth: 100 }), ...noise(type, trim, low, 20000) },
    { noise: { a: curve } },
  ),
);

function noiseOnBeat() {
  return NOISE_ON_BEAT.map(([name, type, cycle, curve, trim, low, high], at) =>
    shaped(
      name,
      ['layer', 'noise'],
      [
        ['pop', 'edm'],
        ['trap', 'hip hop'],
        ['house', 'tech house'],
      ][at % 3],
      ['punchy', 'snappy', 'textured'][at % 3],
      [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
      { ...on('noise', cycle, { depth: 100 }), ...noise(type, trim, low, high) },
      { noise: { a: curve } },
    ),
  );
}

// ─────────────────────────────────────────────────────────────────────────────
// Crush, drive, pitch, comb, reverb
// ─────────────────────────────────────────────────────────────────────────────

const CRUSHES = [
  ['Crush On The Beat', '1/4', C.pump(0.5, -0.5, 0), C.pump(0.5, -0.5, 0), 4, 4000],
  [
    'Crush Offbeats',
    '1/4',
    [C.H(0, 1), C.H(0.5, 0.1), C.H(1, 1)],
    [C.H(0, 1), C.H(0.5, 0.2), C.H(1, 1)],
    5,
    6000,
  ],
  ['Crush Ramp Bar', 'bar', C.ramp(1, 0, 0), C.ramp(1, 0, 0), 3, 3000],
  ['Crush Swell Two Bars', '2 bars', C.swell(1, 0), C.swell(1, 0), 4, 2500],
  ['Bit Steps Bar', 'bar', C.stairs(1, 0, 8), C.flat(1), 2, 44100],
  ['Rate Steps Bar', 'bar', C.flat(1), C.stairs(1, 0, 8), 16, 1500],
  [
    'Crushed Eighth Chops',
    'bar',
    C.steps('-x-x-x-x-x-x-x-x', 0.9, 0),
    C.steps('-x-x-x-x-x-x-x-x', 0.9, 0),
    6,
    8000,
  ],
  ['Telephone Crush Waver', '1/2', C.sine(0.2, 1), C.sine(0.3, 1), 8, 5000],
  ['Gameboy Steps', 'bar', C.held(dice(43), 8, 0, 0.6), C.held(dice(47), 8, 0, 0.6), 4, 6000],
  ['Downsample Sweep', '2 bars', C.flat(1), C.triangle(0, 1), 16, 800],
  ['Crush Build Four Bars', '4 bars', C.ramp(1, 0, 0.3), C.ramp(1, 0, 0.3), 3, 2000],
  ['Crush Sixteenth Flicker', '1/16', C.square(0.2, 1), C.square(0.3, 1), 5, 5000],
].map(([name, cycle, a, b, bits, rateHz], at) =>
  shaped(
    name,
    ['crush', 'lo-fi'],
    [
      ['lo-fi', 'hip hop'],
      ['chiptune', 'electro'],
      ['idm', 'glitch'],
    ][at % 3],
    ['crunchy', 'digital', 'gritty'][at % 3],
    [BITS, DEPTH('crush'), MIX('crush')],
    {
      ...on('crush', cycle, { depth: 100, mix: [100, 80, 60][at % 3] }),
      crush_bits: bits,
      crush_sample_rate: rateHz,
      crush_anti_alias: at % 2,
      crush_darken: [0, 20, 40][at % 3],
    },
    { crush: { a, b } },
  ),
);

const DRIVE_CURVES = [
  'Soft',
  'Smooth',
  'Hard',
  'Round',
  'Square',
  'Parabolic',
  'Half Rectify',
  'Full Rectify',
  'Fold',
  'Sine Fold',
  'Wrap',
  'Triple Fold',
];
function drives() {
  const motions = [
    ['On The Beat', '1/4', [C.P(0, 1), C.P(1, 0.1, 'curve', -0.5)], ['techno', 'industrial']],
    ['Swell', 'bar', C.swell(0, 1), ['electro', 'dubstep']],
  ];
  return DRIVE_CURVES.flatMap((curveName, c) =>
    motions.map(([motion, cycle, curve, genre], m) =>
      shaped(
        `${curveName} Drive ${motion}`,
        ['drive', 'distortion'],
        genre,
        ['saturated', 'aggressive', 'warm', 'distorted'][(c + m) % 4],
        [DRIVE, DEPTH('drive'), MIX('drive')],
        {
          ...on('drive', cycle, { depth: 100, mix: c >= 6 ? 55 : 80 }),
          drive_curve: c,
          drive_gain: c >= 6 ? 12 : [18, 14, 10][c % 3],
          drive_output: -6,
          drive_tone: [-20, 0, 20][(c + m) % 3],
        },
        { drive: { a: curve } },
      ),
    ),
  );
}

const PITCHES = [
  ['Pitch Dive End Of Bar', 'bar', [C.P(0, 0.5), C.P(0.75, 0.5), C.P(1, 0, 'curve', 0.4)], 12],
  ['Pitch Rise End Of Bar', 'bar', [C.P(0, 0.5), C.P(0.75, 0.5), C.P(1, 1, 'curve', 0.4)], 12],
  ['Pitch Dive Two Bars', '2 bars', [C.P(0, 0.5), C.P(1, 0, 'curve', 0.5)], 12],
  ['Pitch Climb Four Bars', '4 bars', [C.P(0, 0.5), C.P(1, 1, 'curve', 0.4)], 12],
  ['Octave Steps Bar', 'bar', C.steps('x-x5x5-5x-x5x5-5', 1, 0.5), 12],
  ['Fifth Hops', '1/2', [C.H(0, 0.5), C.H(0.5, 0.79), C.H(1, 0.5)], 12],
  ['Vibrato Gentle', 5.5, C.sine(0.47, 0.53), 2],
  ['Vibrato Wide', 6, C.sine(0.4, 0.6), 2],
  ['Tape Warp Waver', 0.8, C.sine(0.45, 0.55), 2],
  ['Pitch Waver Eighths', '1/8', C.sine(0.35, 0.65), 4],
  ['Pitch Bounce Quarters', '1/4', [C.P(0, 1), C.P(0.3, 0.5, 'curve', -0.6), C.P(1, 0.5)], 12],
  ['Pitch Drop Quarters', '1/4', [C.P(0, 0.5), C.P(0.6, 0.5), C.P(1, 0.3, 'curve', 0.5)], 12],
  ['Siren Pitch', '1/2', C.triangle(0.3, 0.7), 12],
  [
    'Octave Down Hold',
    'bar',
    C.steps('x-------x-------', 1, 0.5).map((p) => ({ ...p, y: p.y === 1 ? 0 : 0.5 })),
    12,
  ],
  ['Random Pitch Steps', 'bar', C.held(dice(53), 8, 0.3, 0.7), 12],
].map(([name, cycle, curve, range], at) =>
  shaped(
    name,
    ['pitch', 'fx'],
    [
      ['edm', 'future bass'],
      ['lo-fi', 'vaporwave'],
      ['dubstep', 'trap'],
    ][at % 3],
    ['bending', 'wobbly', 'dramatic'][at % 3],
    [PITCH_RANGE, DEPTH('pitch'), MIX('pitch')],
    {
      ...on('pitch', cycle, { depth: 100, mix: 100 }),
      pitch_range: range,
      pitch_snap:
        name.includes('Octave') || name.includes('Fifth') || name.includes('Random') ? 1 : 0,
      pitch_grain: 1,
    },
    { pitch: { a: curve } },
  ),
);

const COMB_MODES = [
  'Flanger',
  'Inverted Flanger',
  'Two Notch Phaser',
  'Four Notch Phaser',
  'Six Notch Phaser',
  'Eight Notch Phaser',
];
function combs() {
  const motions = [
    ['Bar Sweep', 'bar', C.swell(0, 1), C.flat(0.7)],
    ['Two Bar Drift', '2 bars', C.sine(0, 1), C.flat(0.5)],
    ['Quarter Jet', '1/4', C.ramp(0, 1, 0.3), C.ramp(1, 0.4)],
  ];
  return COMB_MODES.flatMap((word, mode) =>
    motions.map(([motion, cycle, a, b], m) =>
      shaped(
        `${word} ${motion}`,
        ['comb', mode < 2 ? 'flanger' : 'phaser'],
        [
          ['psychedelic', 'rock'],
          ['house', 'disco'],
          ['ambient', 'dream pop'],
        ][(mode + m) % 3],
        ['swirling', 'jet', 'hollow'][(mode + m) % 3],
        [FEEDBACK, DEPTH('comb'), MIX('comb')],
        {
          ...on('comb', cycle, { depth: 100, mix: 60 }),
          comb_mode: mode,
          comb_range: [100, 80, 60][m],
          comb_feedback: [70, 50, 80][m],
          comb_spread: [0, 12, -7][(mode + m) % 3],
        },
        { comb: { a, b } },
      ),
    ),
  );
}

const REVERBS = [
  ['Reverb Throw Last Beat', 'bar', [C.H(0, 0), C.H(0.75, 1), C.H(1, 1)], null, 30, 3],
  [
    'Reverb Throw Beat Two And Four',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.H(0.75, 0), C.H(1, 0)],
    null,
    25,
    2.5,
  ],
  ['Reverb Swell Bar', 'bar', C.ramp(0, 1, 0.5), null, 40, 4],
  ['Gated Reverb Quarters', '1/4', C.flat(1), [C.H(0, 1), C.H(0.6, 0), C.H(1, 0)], 30, 3],
  ['Gated Reverb Eighths', '1/8', C.flat(1), [C.H(0, 1), C.H(0.5, 0), C.H(1, 0)], 25, 2],
  ['Ducked Reverb Wash', '1/4', C.flat(1), C.pump(0.6, -0.5, 0), 45, 6],
  ['Reverb Bloom Two Bars', '2 bars', C.swell(0, 1), null, 50, 8],
  ['Reverb Every Offbeat', '1/4', [C.H(0, 0), C.H(0.5, 1), C.H(0.75, 0), C.H(1, 0)], null, 20, 1.5],
  ['Infinite Pad Freeze', 'bar', C.flat(1), C.flat(1), 60, 40],
  ['Reverb Stairs Build', '4 bars', C.stairs(0, 1, 8), null, 40, 5],
  ['Reverse Tail Swell', '1/2', C.powerRamp(0, 1, 0.7), C.powerRamp(0.2, 1, 0.5), 35, 4],
  ['Small Room Pulse', '1/8', [C.P(0, 1), C.P(1, 0, 'curve', -0.5)], null, 6, 0.6],
].map(([name, cycle, a, b, size, decay], at) =>
  shaped(
    name,
    ['reverb', 'space'],
    [
      ['pop', 'edm'],
      ['ambient', 'cinematic'],
      ['dub', 'reggae'],
    ][at % 3],
    ['spacious', 'atmospheric', 'dramatic'][at % 3],
    [DECAY, DEPTH('reverb'), MIX('reverb')],
    {
      ...on('reverb', cycle, { depth: 100, mix: 100 }),
      reverb_size: size,
      reverb_decay: decay,
      reverb_pre_delay: [10, 30, 60][at % 3],
      reverb_clear: name.startsWith('Gated') ? 1 : 0,
    },
    { reverb: { a, ...(b ? { b } : {}) } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Combinations, by genre, and three bands
// ─────────────────────────────────────────────────────────────────────────────

const COMBOS = [
  shaped(
    'Future Bass Pump And Width',
    ['pump', 'width'],
    'future bass',
    'lush',
    [DEPTH('volume'), DEPTH('width'), AMOUNT],
    {
      ...on('volume', '1/4', { depth: 100 }),
      ...on('width', '1/4', { depth: 100 }),
    },
    { volume: { a: C.pump(0.55, -0.6, 0) }, width: { a: C.pump(0.6, -0.4, 0.2) } },
  ),
  shaped(
    'Dubstep Wub And Drive',
    ['wub', 'drive'],
    'dubstep',
    'filthy',
    [CUTOFF, DRIVE, AMOUNT],
    {
      ...on('filter', '1/8T', { depth: 100, smoothing: 1 }),
      ...filter(LP, { slope: 2, low: 90, high: 3500, res: 70, character: 2 }),
      ...on('drive', '1/8T', { depth: 100, mix: 70 }),
      drive_curve: 8,
      drive_gain: 14,
      drive_output: -8,
    },
    { filter: { a: C.sine(0, 1) }, drive: { a: C.sine(0, 1) } },
  ),
  shaped(
    'Lo-Fi Chop And Crush',
    ['chop', 'crush'],
    'lo-fi',
    'dusty',
    [DEPTH('time'), BITS, AMOUNT],
    {
      ...on('time', 'bar', { depth: 100 }),
      ...time(0, 3),
      ...on('crush', 'bar', { depth: 60, mix: 70 }),
      crush_bits: 8,
      crush_sample_rate: 12000,
      ...on('filter', 'bar', { depth: 0 }),
      ...filter(LP, { low: 4000, high: 6000, res: 10 }),
    },
    { time: { a: C.stutter(4) }, crush: { a: C.flat(0), b: C.flat(0) } },
  ),
  shaped(
    'Transition Riser Stack',
    ['build', 'transition'],
    'edm',
    'rising',
    [CUTOFF, NOISE_LEVEL, AMOUNT],
    {
      ...on('filter', '4 bars', { depth: 100 }),
      ...filter(HP, { slope: 2, low: 30, high: 2000, res: 40 }),
      ...on('noise', '4 bars', { depth: 100 }),
      ...noise('White', -12, 500),
      ...on('reverb', '4 bars', { depth: 100, mix: 100 }),
      reverb_size: 40,
      reverb_decay: 4,
    },
    {
      filter: { a: C.ramp(0, 1, 0.5) },
      noise: { a: C.ramp(0, 1, 0.5) },
      reverb: { a: C.ramp(0, 1, 0.3) },
    },
  ),
  shaped(
    'Downlifter Stack',
    ['transition', 'downlifter'],
    'edm',
    'falling',
    [CUTOFF, PITCH_RANGE, AMOUNT],
    {
      ...on('filter', '4 bars', { depth: 100 }),
      ...filter(LP, { slope: 2, low: 200, high: 18000, res: 30 }),
      ...on('pitch', '4 bars', { depth: 100 }),
      pitch_range: 12,
      pitch_snap: 0,
      ...on('reverb', '4 bars', { depth: 100, mix: 100 }),
      reverb_size: 45,
      reverb_decay: 5,
    },
    {
      filter: { a: C.ramp(1, 0, -0.3) },
      pitch: { a: [C.P(0, 0.5), C.P(1, 0.15, 'curve', 0.3)] },
      reverb: { a: C.ramp(0.2, 1) },
    },
  ),
  shaped(
    'Halftime Drop Filtered',
    ['half time', 'filter'],
    'trap',
    'heavy',
    [MIX('time'), CUTOFF, AMOUNT],
    {
      ...on('time', 'bar', { depth: 100 }),
      ...time(0, 4),
      half_time: 1,
      ...on('filter', 'bar', { depth: 0 }),
      ...filter(LP, { slope: 2, low: 1500, high: 2500, res: 25 }),
    },
  ),
  shaped(
    'Trance Gate With Reverb Tails',
    ['gate', 'reverb'],
    'trance',
    'euphoric',
    [DEPTH('volume'), DECAY, AMOUNT],
    {
      ...on('volume', 'bar', { depth: 100, smoothing: 1 }),
      ...on('reverb', '1/4', { depth: 100, mix: 100 }),
      reverb_size: 35,
      reverb_decay: 3,
      reverb_dry: 100,
    },
    { volume: { a: C.steps('x-xxx-xxx-xxx-xx', 0.6) }, reverb: { a: C.flat(0.5) } },
  ),
  shaped(
    'Pumping Filter House',
    ['pump', 'filter'],
    'house',
    'groovy',
    [DEPTH('volume'), CUTOFF, AMOUNT],
    {
      ...on('volume', '1/4', { depth: 80 }),
      ...on('filter', '2 bars', { depth: 100 }),
      ...filter(LP, { slope: 2, low: 500, high: 9000, res: 45 }),
    },
    { volume: { a: C.pump(0.5, -0.6, 0) }, filter: { a: C.sine(0, 1) } },
  ),
  shaped(
    'Vaporwave Slow Warble',
    ['time', 'filter'],
    'vaporwave',
    'nostalgic',
    [DEPTH('time'), CUTOFF, AMOUNT],
    {
      ...on('time', 'bar', { depth: 100 }),
      ...time(7, 0),
      ...on('filter', 'bar', { depth: 0 }),
      ...filter(LP, { low: 3500, high: 5000, res: 15 }),
      ...on('crush', 'bar', { depth: 0, mix: 40 }),
      crush_bits: 10,
      crush_sample_rate: 22050,
    },
    { time: { a: C.sine(0.2, 1) }, crush: { a: C.flat(0), b: C.flat(0) } },
  ),
  shaped(
    'Glitch Hop Stutter Pan',
    ['stutter', 'pan'],
    'glitch hop',
    'glitchy',
    [DEPTH('time'), DEPTH('pan'), AMOUNT],
    {
      ...on('time', '1/2', { depth: 100 }),
      ...time(0, 2),
      ...on('pan', '1/8', { depth: 80 }),
    },
    {
      time: { a: [C.P(0, 1), C.P(0.5, 1), C.P(1, 0, 'stairs', -0.71)] },
      pan: { a: C.square(0, 1) },
    },
  ),
  shaped(
    'Synthwave Pump And Chorus',
    ['pump', 'comb'],
    'synthwave',
    'retro',
    [DEPTH('volume'), FEEDBACK, AMOUNT],
    {
      ...on('volume', '1/4', { depth: 70 }),
      ...on('comb', '2 bars', { depth: 60, mix: 40 }),
      comb_mode: 0,
      comb_feedback: 30,
      comb_spread: 12,
    },
    { volume: { a: C.pump(0.6, -0.5, 0) }, comb: { a: C.sine(0, 1), b: C.flat(0.4) } },
  ),
  shaped(
    'Drill Triplet Gate Drive',
    ['gate', 'drive'],
    'drill',
    'dark',
    [DEPTH('volume'), DRIVE, AMOUNT],
    {
      ...on('volume', 'bar', { depth: 100, smoothing: 1 }),
      ...on('drive', 'bar', { depth: 100, mix: 50 }),
      drive_curve: 3,
      drive_gain: 10,
      drive_output: -4,
    },
    { volume: { a: C.steps('xx-xx-x-xx-x', 0.85) }, drive: { a: C.flat(1) } },
  ),
];

/** The three-band shapers: each band its own curve and mix. */
const BANDED = [
  ['Sub Only Pump', '1/4', [C.pump(0.6, -0.6, 0), C.flat(1), null], [100, 0, 0], 150, 2500],
  [
    'Lows Pump Highs Steady',
    '1/4',
    [C.pump(0.5, -0.6, 0), C.pump(0.5, -0.4, 0.6), C.flat(1)],
    [100, 60, 0],
    200,
    4000,
  ],
  [
    'Highs Only Gate',
    'bar',
    [C.flat(1), C.flat(1), C.steps('x-x-x-x-x-x-x-x-', 0.5)],
    [0, 0, 100],
    200,
    3000,
  ],
  [
    'Mids Chop Bar',
    'bar',
    [C.flat(1), C.steps('x-xxx-xxx-xxx-xx', 0.7), C.flat(1)],
    [0, 100, 0],
    250,
    3500,
  ],
  [
    'Lows Ducked Highs Gated',
    'bar',
    [C.pumps(4, 0.5, -0.6, 0), C.flat(1), C.steps('-x-x-x-x-x-x-x-x', 0.6)],
    [100, 0, 100],
    180,
    5000,
  ],
  ['Air Tremolo Only', '1/8', [C.flat(1), C.flat(1), C.sine(0, 1)], [0, 0, 80], 300, 6000],
  ['Body Swell Only', 'bar', [C.flat(1), C.swell(0, 1), C.flat(1)], [0, 100, 0], 200, 2500],
  [
    'Split Pump Offset',
    '1/4',
    [C.pump(0.5, -0.6, 0), C.flat(1), [C.H(0, 1), C.H(0.5, 0.2), C.P(1, 1, 'curve', -0.5)]],
    [100, 0, 100],
    200,
    4000,
  ],
].map(([name, cycle, bands, mixes, x1, x2], at) =>
  shaped(
    name,
    ['three band', 'pump'],
    [
      ['house', 'techno'],
      ['future bass', 'pop'],
      ['drum and bass', 'dubstep'],
    ][at % 3],
    ['precise', 'punchy', 'clean'][at % 3],
    [
      k('volume', 'low_mix', 'Low Mix'),
      k('volume', 'mid_mix', 'Mid Mix'),
      k('volume', 'high_mix', 'High Mix'),
    ],
    {
      ...on('volume', cycle, {
        depth: 100,
        bands: 1,
        crossover_1: x1,
        crossover_2: x2,
        low_mix: mixes[0],
        mid_mix: mixes[1],
        high_mix: mixes[2],
      }),
    },
    { volume: { a: bands } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// More of each family
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The ducks again, on the low band only: the sub pumps, the rest of the sound stays. */
const SUB_DUCKS = DUCKS.map(([duck, word], d) =>
  shaped(
    `Sub ${word} Duck`,
    ['pump', 'three band'],
    [
      ['house', 'tech house'],
      ['future bass', 'pop'],
      ['drum and bass', 'dubstep'],
    ][d % 3],
    ['clean', 'punchy', 'tight'][d % 3],
    [DEPTH('volume'), LENGTH, k('volume', 'crossover_1', 'Low Split')],
    {
      ...on('volume', '1/4', {
        depth: 100,
        bands: 1,
        crossover_1: [120, 150, 180][d % 3],
        crossover_2: 2500,
        low_mix: 100,
        mid_mix: [0, 30, 0][d % 3],
        high_mix: 0,
      }),
      volume_duck: duck,
      volume_duck_length: [60, 70, 50][d % 3],
    },
  ),
);

const MORE_PANS = [
  ['Equal Power Pan Eighths', '1/8', C.sine(0, 1), 0, {}],
  ['Compromise Pan Sixteenths', '1/16', C.sine(0.2, 0.8), 1, {}],
  ['Linear Pan Triplets', '1/8T', C.triangle(0, 1), 2, {}],
  ['Balance Pan Half Triplets', '1/2T', C.sine(0, 1), 3, {}],
  ['Rotating Pan Four Bars', '4 bars', C.ramp(0, 1), 4, {}],
  ['Ping Pong Thirty-Seconds', '1/16', C.square(0.25, 0.75), 0, {}],
  ['Ping Pong Halves', '1/2', C.square(0, 1), 0, {}],
  ['Ping Pong Dotted', '1/4D', C.square(0.1, 0.9), 0, {}],
  ['Haas Ping Pong Eighths', '1/4', C.square(0, 1), 0, { delay: 8, delayMix: 100 }],
  ['Haas Wide Orbit', '2 bars', C.sine(0, 1), 0, { delay: 25, delayMix: 70 }],
  ['Haas Flutter Sixteenths', '1/16', C.triangle(0.3, 0.7), 0, { delay: 5, delayMix: 100 }],
  ['Random Place Sixteenths', '1/16', C.flat(0.5), 0, { random: 60 }],
  ['Random Place Halves', '1/2', C.flat(0.5), 1, { random: 100 }],
  ['Pan Stairs Two Bars', '2 bars', C.stairs(0, 1, 8), 0, {}],
  [
    'Pan Swing Left Right',
    'bar',
    [C.H(0, 0.1), C.H(0.375, 0.9), C.H(0.5, 0.1), C.H(0.875, 0.9), C.H(1, 0.1)],
    1,
    {},
  ],
  ['Pan Drift Wander Four Bars', '4 bars', C.wander(dice(59), 8, 0, 1), 0, {}],
].map(([name, cycle, curve, law, extra], at) =>
  shaped(
    name,
    ['pan', 'stereo'],
    [
      ['techno', 'minimal'],
      ['ambient', 'downtempo'],
      ['edm', 'pop'],
    ][at % 3],
    ['moving', 'bouncing', 'wide'][at % 3],
    [DEPTH('pan'), MIX('pan'), AMOUNT],
    {
      ...on('pan', cycle, { depth: 100 }),
      pan_law: law,
      ...(extra.random ? { pan_random: extra.random } : {}),
      ...(extra.delay ? { pan_delay: extra.delay, pan_delay_mix: extra.delayMix } : {}),
    },
    { pan: { a: curve } },
  ),
);

const MORE_WIDTHS = [
  ['Mono Gate Width', 'bar', C.steps('x-x-x-x-x-x-x-x-', 0.5, 0.2), 0],
  ['Width Ramp Bar', 'bar', C.ramp(0.2, 1, 0.3), 1],
  ['Width Triplets', '1/8T', C.triangle(0.25, 1), 0],
  ['Width Pump Halves', '1/2', C.pump(0.6, -0.5, 0), 1],
  ['Stereo Flicker Thirty-Seconds', '1/32', C.square(0.3, 1), 0],
  ['Width Swell Four Bars', '4 bars', C.swell(0.1, 1), 1],
  ['Side Chop Offbeats', '1/4', [C.H(0, 0.5), C.H(0.5, 1), C.H(0.75, 0.5), C.H(1, 0.5)], 0],
  ['Width Sample Hold', '1/2', C.held(dice(61), 8, 0.2, 1), 1],
].map(([name, cycle, curve, comp], at) =>
  shaped(
    name,
    ['width', 'stereo'],
    [
      ['edm', 'future bass'],
      ['house', 'techno'],
      ['ambient', 'chill'],
    ][at % 3],
    ['wide', 'pulsing', 'spacious'][at % 3],
    [DEPTH('width'), MIX('width'), AMOUNT],
    { ...on('width', cycle, { depth: 100 }), width_compensation: comp },
    { width: { a: curve } },
  ),
);

const MORE_WUBS = [
  ['High Pass Wub Quarters', HP, '1/4', C.sine(0, 1), { low: 40, high: 1500, res: 55 }],
  ['High Pass Wub Eighths', HP, '1/8', C.triangle(0, 1), { low: 50, high: 2000, res: 50 }],
  [
    'High Pass Wub Triplets',
    HP,
    '1/8T',
    C.sine(0, 1),
    { low: 60, high: 1800, res: 60, character: 1 },
  ],
  ['High Pass Wub Halves', HP, '1/2', C.sine(0, 1), { low: 40, high: 1200, res: 45 }],
  ['Band Pass Wub Quarters', BP, '1/4', C.sine(0, 1), { low: 150, high: 3000, res: 65 }],
  ['Band Pass Wub Eighths', BP, '1/8', C.sine(0, 1), { low: 200, high: 4000, res: 60, drive: 6 }],
  [
    'Band Pass Wub Triplets',
    BP,
    '1/8T',
    C.triangle(0, 1),
    { low: 180, high: 3500, res: 70, character: 1 },
  ],
  ['Band Pass Wub Sixteenths', BP, '1/16', C.sine(0, 1), { low: 250, high: 5000, res: 55 }],
  ['Notch Wub Quarters', NOTCH, '1/4', C.sine(0, 1), { low: 150, high: 5000, res: 50 }],
  ['Notch Wub Eighths', NOTCH, '1/8', C.sine(0, 1), { low: 200, high: 6000, res: 45 }],
  ['Peak Wub Quarters', PEAK, '1/4', C.sine(0, 1), { low: 200, high: 3000, res: 60, peak: 15 }],
  ['Peak Wub Triplets', PEAK, '1/8T', C.sine(0, 1), { low: 250, high: 4000, res: 55, peak: 12 }],
].map(([name, type, cycle, curve, f], at) =>
  shaped(
    name,
    ['wub', 'filter'],
    [
      ['dubstep', 'riddim'],
      ['bass house', 'electro'],
      ['neurofunk', 'drum and bass'],
    ][at % 3],
    ['wobbly', 'vocal', 'growling'][at % 3],
    [CUTOFF, RESO, DEPTH('filter')],
    { ...on('filter', cycle, { depth: 100, smoothing: 1 }), ...filter(type, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

function moreSweeps() {
  const types = [
    [LP, 'Low Pass', { low: 300, high: 12000, res: 35 }],
    [HP, 'High Pass', { low: 40, high: 2500, res: 30 }],
    [BP, 'Band Pass', { low: 200, high: 6000, res: 45 }],
    [NOTCH, 'Notch', { low: 200, high: 8000, res: 40 }],
    [PEAK, 'Peak', { low: 250, high: 7000, res: 50, peak: 12 }],
  ];
  const motions = [
    ['Rise Bar', 'bar', C.ramp(0, 1, 0.3)],
    ['Fall Bar', 'bar', C.ramp(1, 0, -0.3)],
    ['Triplet Wah', '1/8T', C.triangle(0, 1)],
  ];
  return types.flatMap(([type, word, f], t) =>
    motions.map(([motion, cycle, curve], m) =>
      shaped(
        `${word} ${motion}`,
        ['sweep', 'filter'],
        [
          ['techno', 'acid'],
          ['house', 'disco'],
          ['trance', 'progressive'],
        ][(t + m) % 3],
        ['sweeping', 'resonant', 'moving'][(t + m) % 3],
        [CUTOFF, RESO, DEPTH('filter')],
        { ...on('filter', cycle, { depth: 100 }), ...filter(type, { slope: 2, ...f }) },
        { filter: { a: curve } },
      ),
    ),
  );
}

const MORE_BUILDS = [
  [
    'Notch Sweep Build Four Bars',
    NOTCH,
    '4 bars',
    C.ramp(0, 1, 0.3),
    { low: 100, high: 10000, res: 50 },
  ],
  [
    'Peak Rise Two Bars',
    PEAK,
    '2 bars',
    C.ramp(0, 1, 0.4),
    { low: 200, high: 9000, res: 60, peak: 12 },
  ],
  ['Low Pass Breath Bar', LP, 'bar', C.swell(0.2, 1), { low: 400, high: 15000, res: 25 }],
  [
    'High Pass Drop Release',
    HP,
    '4 bars',
    [C.P(0, 0), C.P(0.75, 1, 'curve', 0.5), C.P(0.75, 0), C.P(1, 0)],
    { low: 30, high: 1800, res: 40 },
  ],
].map(([name, type, cycle, curve, f], at) =>
  shaped(
    name,
    ['build', 'transition'],
    [
      ['edm', 'festival'],
      ['trance', 'uplifting'],
      ['house', 'tech house'],
    ][at % 3],
    ['rising', 'tense', 'building'][at % 3],
    [CUTOFF, RESO, MIX('filter')],
    { ...on('filter', cycle, { depth: 100 }), ...filter(type, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

const MORE_STEPPED = [
  [
    'Acid Sixteenth Run',
    'bar',
    C.steps('x2x5x9x3x7x2x8x4'),
    LP,
    { low: 180, high: 4500, res: 85, character: 2, drive: 6 },
  ],
  [
    'Acid Triplet Run',
    'bar',
    C.steps('x37x59x26x48'),
    LP,
    { low: 200, high: 5000, res: 80, character: 1, drive: 6 },
  ],
  [
    'Formant Steps',
    'bar',
    C.steps('x3-7x3-9x5-7x3-9'),
    PEAK,
    { low: 300, high: 3000, res: 60, peak: 14 },
  ],
  ['Notch Steps', 'bar', C.steps('x5x2x8x3x5x2x8x3'), NOTCH, { low: 200, high: 7000, res: 45 }],
  [
    'Band Gate Sixteenths',
    'bar',
    C.steps('xxxxxxxxxxxxxxxx', 0.4),
    BP,
    { low: 300, high: 7000, res: 50 },
  ],
  ['Filter Stairs Two Bars', '2 bars', C.stairs(0, 1, 16), LP, { low: 200, high: 12000, res: 40 }],
  [
    'Filter Sample Hold Eighths',
    '1/2',
    C.held(dice(67), 4, 0, 1),
    LP,
    { low: 250, high: 9000, res: 60 },
  ],
  [
    'High Pass Gate Offbeats',
    'bar',
    C.steps('-x-x-x-x-x-x-x-x', 0.7),
    HP,
    { low: 40, high: 2500, res: 35 },
  ],
].map(([name, cycle, curve, type, f], at) =>
  shaped(
    name,
    ['stepped', 'filter'],
    [
      ['acid house', 'acid techno'],
      ['idm', 'electronica'],
      ['psytrance', 'goa'],
    ][at % 3],
    ['squelchy', 'stepped', 'acid'][at % 3],
    [CUTOFF, RESO, DEPTH('filter')],
    { ...on('filter', cycle, { depth: 100, smoothing: 1 }), ...filter(type, { slope: 2, ...f }) },
    { filter: { a: curve } },
  ),
);

const MORE_TIMES = [
  ['Stutter Two Half Bar', '1/2', C.stutter(2), 0],
  ['Stutter Four Half Bar', '1/2', C.stutter(4), 0],
  ['Stutter Eight Two Bars', '2 bars', C.stutter(8), 0],
  ['Stutter Twelve Bar', 'bar', C.stutter(12), 0],
  ['Stutter Six Bar', 'bar', C.stutter(6), 0],
  ['Stutter Three Bar', 'bar', C.stutter(3), 0],
  ['Backwards Bar', '2 bars', C.backwards(), 0],
  ['Backwards Beat', '1/4', C.backwards(), 0],
  ['Tape Stop Half Bar', '1/2', C.tapeStop(), 0],
  ['Tape Stop Four Bars', '4 bars', C.tapeStop(), 0],
  ['Slow Down Two Thirds Two Bars', '2 bars', C.slowDown(2 / 3), 0],
  ['Slow Down Half Bar', '1/2', C.slowDown(0.5), 0],
  ['Rewind Two Bars', '2 bars', [C.P(0, 1), C.P(0.8, 1), C.P(1, 0.2, 'curve', 0.7)], 0],
  [
    'Repeat Beat One',
    'bar',
    [C.H(0, 1), C.H(0.25, 0.75), C.H(0.5, 0.5), C.H(0.75, 0.25), C.H(1, 0.25)],
    0,
  ],
  ['Echo Last Eighth', 'bar', [C.H(0, 1), C.H(0.875, 0.875), C.H(1, 0.875)], 0],
  ['Stuck Sixteenths', '1/4', C.stutter(4), 0],
  ['Triplet Stutter Bar', 'bar', [C.P(0, 1), C.P(1, 0, 'stairs', ((3 - 2) / 14) * 2 - 1)], 0],
  ['Tape Warble Wide', 'bar', C.sine(0, 1), 7],
  ['Short Flange Warble', '1/4', C.sine(0, 1), 5],
  ['Drift Detune Wide', 0.3, C.sine(0, 1), 7],
].map(([name, cycle, curve, range], at) =>
  shaped(
    name,
    ['time', range >= 5 ? 'modulation' : 'glitch'],
    range >= 5
      ? [
          ['lo-fi', 'chillhop'],
          ['dream pop', 'shoegaze'],
          ['vaporwave', 'synthwave'],
        ][at % 3]
      : [
          ['glitch hop', 'breaks'],
          ['trap', 'hip hop'],
          ['edm', 'future bass'],
        ][at % 3],
    range >= 5 ? 'wobbly' : ['stuttering', 'glitchy', 'slowed'][at % 3],
    [DEPTH('time'), MIX('time'), AMOUNT],
    { ...on('time', cycle, { depth: 100 }), ...time(range, range >= 5 ? 0 : 3) },
    { time: { a: curve } },
  ),
);

const MORE_NOISE_LAYERS = [
  [
    'White Snare Layer',
    'White',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.62, 0, 'curve', -0.6), C.P(1, 0)],
    -8,
    400,
    16000,
  ],
  [
    'Pink Clap Layer',
    'Pink',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.58, 0, 'curve', -0.7), C.P(1, 0)],
    -8,
    600,
    14000,
  ],
  [
    'Breath Snare Layer',
    'Breath',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.7, 0, 'curve', -0.5), C.P(1, 0)],
    -6,
    300,
    12000,
  ],
  [
    'Static Snare Layer',
    'Static',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.6, 0, 'curve', -0.6), C.P(1, 0)],
    -8,
    500,
    15000,
  ],
  [
    'Velvet Snare Layer',
    'Velvet',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.65, 0, 'curve', -0.6), C.P(1, 0)],
    -6,
    300,
    14000,
  ],
  ['Air Hat Layer', 'Air', '1/8', BURST, -10, 5000, 20000],
  ['Blue Hat Layer', 'Blue', '1/16', BURST, -12, 6000, 20000],
  [
    'Surf Swish Bar',
    'Surf',
    'bar',
    [C.P(0, 0), C.P(0.8, 1, 'sCurve'), C.P(1, 0, 'curve', -0.5)],
    -6,
    300,
    16000,
  ],
  [
    'Fire Crackle Offbeats',
    'Fire',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.9, 0.2, 'curve', -0.5), C.P(1, 0)],
    -6,
    300,
    14000,
  ],
  [
    'Steam Hiss Offbeats',
    'Steam',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(0.85, 0, 'curve', -0.4), C.P(1, 0)],
    -8,
    1500,
    18000,
  ],
].map(([name, type, cycle, curve, trim, low, high], at) =>
  shaped(
    name,
    ['layer', 'noise'],
    [
      ['pop', 'edm'],
      ['trap', 'hip hop'],
      ['house', 'garage'],
    ][at % 3],
    ['snappy', 'crisp', 'textured'][at % 3],
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    { ...on('noise', cycle, { depth: 100 }), ...noise(type, trim, low, high) },
    { noise: { a: curve } },
  ),
);

const MORE_RISERS = [
  ['Fire Riser Four Bars', 'Fire', '4 bars', C.ramp(0, 1, 0.4), -12, 200],
  ['Rain Riser Four Bars', 'Rain', '4 bars', C.ramp(0, 1, 0.3), -18, 200],
  ['Hiss Riser Two Bars', 'Hiss', '2 bars', C.powerRamp(0, 1, 0.5), -12, 1500],
  ['Sizzle Riser Bar', 'Sizzle', 'bar', C.ramp(0, 1, 0.5), -14, 2500],
  ['Leaves Swell Two Bars', 'Leaves', '2 bars', C.swell(0, 1), -12, 300],
  ['Stream Swell Four Bars', 'Stream', '4 bars', C.swell(0, 1), -12, 150],
  ['Digital Riser Two Bars', 'Digital', '2 bars', C.ramp(0, 1, 0.5), -16, 800],
  ['Static Riser Four Bars', 'Static', '4 bars', C.ramp(0, 1, 0.4), -12, 300],
].map(([name, type, cycle, a, trim, low], at) =>
  shaped(
    name,
    ['riser', 'noise'],
    [
      ['edm', 'festival'],
      ['trance', 'uplifting'],
      ['cinematic', 'trailer'],
    ][at % 3],
    name.includes('Swell') ? 'swelling' : 'rising',
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    {
      ...on('noise', cycle, { depth: 100 }),
      ...noise(type, trim, low, 20000, { noise_pitch: 12 }),
    },
    { noise: { a, b: C.ramp(0.2, 1, 0.3) } },
  ),
);

const MORE_NOISE_RHYTHMS = [
  ['Gravel Steps Bar', 'Gravel', 'bar', C.steps('x--x-x--x--x-x--', 0.5), -16, 300],
  [
    'Bubbles Pulses',
    'Bubbles',
    '1/4',
    C.pump(0.4, -0.5, 0).map((p) => ({ ...p, y: 1 - p.y })),
    -14,
    200,
  ],
  ['Wind Gusts Halves', 'Wind', '1/2', C.swell(0, 1), -12, 150],
  ['Applause Swells Bar', 'Applause', 'bar', C.swell(0, 1), -14, 300],
  ['Murmur Swells Two Bars', 'Murmur', '2 bars', C.swell(0.2, 1), -12, 150],
  ['Fan Pulses Eighths', 'Fan', '1/8', BURST, -12, 60],
  ['Hum Chops', 'Hum 60', 'bar', C.steps('x---x---x---x-x-', 0.6), -18, 40],
  ['Buzz Gate Sixteenths', 'Buzz', 'bar', C.steps('x-x-x-x-x-x-x-x-', 0.5), -18, 60],
  ['Radio Bursts', 'Radio', 'bar', C.steps('x---x-x---x---xx', 0.5), -14, 300],
  [
    'Tape Hiss Pulses',
    'Tape',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.P(1, 0, 'curve', -0.4)],
    -14,
    1500,
  ],
].map(([name, type, cycle, curve, trim, low], at) =>
  shaped(
    name,
    ['rhythmic', 'noise'],
    [
      ['techno', 'industrial'],
      ['ambient', 'field recording'],
      ['idm', 'experimental'],
    ][at % 3],
    ['textured', 'gritty', 'organic'][at % 3],
    [NOISE_LEVEL, DEPTH('noise'), AMOUNT],
    { ...on('noise', cycle, { depth: 100 }), ...noise(type, trim, low, 20000) },
    { noise: { a: curve } },
  ),
);

const MORE_CRUSHES = [
  ['Crush Triplet Steps', 'bar', C.steps('x5-x5-x5-x5-'), C.flat(1), 4, 6000, {}],
  [
    'Crush Gate Sixteenths',
    'bar',
    C.steps('x-x-x-x-x-x-x-x-', 0.5),
    C.steps('x-x-x-x-x-x-x-x-', 0.5),
    3,
    5000,
    {},
  ],
  ['Crush Dither Haze', '1/2', C.swell(1, 0.2), C.flat(1), 6, 44100, { crush_dither: 60 }],
  ['Jitter Crush Drift', '2 bars', C.flat(0.3), C.sine(0, 1), 12, 3000, { crush_jitter: 70 }],
  ['Darken Crush Swell', 'bar', C.swell(1, 0), C.swell(1, 0), 5, 4000, { crush_darken: 80 }],
  ['Bias Crush Grit', '1/4', C.pump(0.5, -0.5, 0), C.flat(1), 4, 44100, { crush_bias: 60 }],
  ['Crush Pump Halves', '1/2', C.pump(0.6, -0.6, 0), C.pump(0.6, -0.6, 0), 3, 3000, {}],
  ['Crush Sample Hold', 'bar', C.held(dice(71), 8, 0, 1), C.held(dice(73), 8, 0, 1), 3, 2000, {}],
  ['Crush Sweep Four Bars', '4 bars', C.flat(1), C.triangle(1, 0), 16, 500, {}],
  ['Crush Dotted Pulses', '1/4D', C.pump(0.5, -0.4, 0), C.pump(0.5, -0.4, 0), 4, 4000, {}],
  [
    'Crush Last Beat',
    'bar',
    [C.H(0, 1), C.H(0.75, 0), C.H(1, 0)],
    [C.H(0, 1), C.H(0.75, 0), C.H(1, 0)],
    4,
    3000,
    {},
  ],
  ['Crush Rate Stairs', 'bar', C.flat(1), C.stairs(1, 0, 4), 16, 1000, {}],
].map(([name, cycle, a, b, bitsTo, rateTo, extra], at) =>
  shaped(
    name,
    ['crush', 'digital'],
    [
      ['chiptune', 'idm'],
      ['hip hop', 'lo-fi'],
      ['dubstep', 'electro'],
    ][at % 3],
    ['crunchy', 'digital', 'gritty'][at % 3],
    [BITS, DEPTH('crush'), MIX('crush')],
    {
      ...on('crush', cycle, { depth: 100, mix: [90, 70, 100][at % 3] }),
      crush_bits: bitsTo,
      crush_sample_rate: rateTo,
      crush_anti_alias: (at + 1) % 2,
      ...extra,
    },
    { crush: { a, b } },
  ),
);

function moreDrives() {
  return DRIVE_CURVES.map((curveName, c) =>
    shaped(
      `${curveName} Drive Offbeat Push`,
      ['drive', 'distortion'],
      [
        ['house', 'techno'],
        ['rock', 'indie'],
        ['dubstep', 'riddim'],
      ][c % 3],
      ['pushing', 'gritty', 'saturated'][c % 3],
      [DRIVE, DEPTH('drive'), MIX('drive')],
      {
        ...on('drive', '1/4', { depth: 100, mix: c >= 6 ? 50 : 75 }),
        drive_curve: c,
        drive_gain: c >= 6 ? 10 : [16, 12, 9][c % 3],
        drive_output: -6,
        drive_bias: [0, 20, -20][c % 3],
        drive_accent: [0, 40, 20][(c + 1) % 3],
      },
      { drive: { a: [C.H(0, 0.1), C.H(0.5, 1), C.P(1, 0.1, 'curve', -0.4)] } },
    ),
  );
}

const MORE_PITCHES = [
  ['Pitch Fall Halves', '1/2', [C.P(0, 0.5), C.P(1, 0.25, 'curve', 0.4)], 12],
  ['Pitch Rise Halves', '1/2', [C.P(0, 0.5), C.P(1, 0.75, 'curve', 0.4)], 12],
  ['Pitch Stairs Up Bar', 'bar', C.stairs(0.5, 1, 4), 12],
  ['Pitch Stairs Down Bar', 'bar', C.stairs(0.5, 0, 4), 12],
  ['Detune Throb', '1/4', C.sine(0.48, 0.52), 1],
  ['Fifth Down Hops', '1/2', [C.H(0, 0.5), C.H(0.5, 0.21), C.H(1, 0.5)], 12],
  ['Octave Up Hops', 'bar', [C.H(0, 0.5), C.H(0.75, 1), C.H(1, 0.5)], 12],
  ['Pitch Scoop Quarters', '1/4', [C.P(0, 0.4), C.P(0.2, 0.5, 'curve', -0.6), C.P(1, 0.5)], 4],
  ['Pitch Swoop Two Bars', '2 bars', C.swell(0.5, 0.8), 12],
  ['Seasick Pitch', 0.4, C.wander(dice(79), 5, 0.44, 0.56), 2],
].map(([name, cycle, curve, range], at) =>
  shaped(
    name,
    ['pitch', 'fx'],
    [
      ['future bass', 'pop'],
      ['vaporwave', 'lo-fi'],
      ['trap', 'dubstep'],
    ][at % 3],
    ['bending', 'wobbly', 'playful'][at % 3],
    [PITCH_RANGE, DEPTH('pitch'), MIX('pitch')],
    {
      ...on('pitch', cycle, { depth: 100, mix: 100 }),
      pitch_range: range,
      pitch_snap: name.includes('Hops') || name.includes('Stairs') ? 1 : 0,
      pitch_grain: [0, 1, 2][at % 3],
    },
    { pitch: { a: curve } },
  ),
);

function moreCombs() {
  const motions = [
    ['Eighth Swirl', '1/8', C.sine(0, 1), C.flat(0.6)],
    ['Four Bar Rise', '4 bars', C.ramp(0, 1, 0.2), C.ramp(0.3, 0.9)],
  ];
  return COMB_MODES.flatMap((word, mode) =>
    motions.map(([motion, cycle, a, b], m) =>
      shaped(
        `${word} ${motion}`,
        ['comb', mode < 2 ? 'flanger' : 'phaser'],
        [
          ['funk', 'disco'],
          ['trance', 'progressive'],
          ['psychedelic', 'stoner rock'],
        ][(mode + m) % 3],
        ['swirling', 'rising', 'liquid'][(mode + m) % 3],
        [FEEDBACK, DEPTH('comb'), MIX('comb')],
        {
          ...on('comb', cycle, { depth: 100, mix: [50, 70][m] }),
          comb_mode: mode,
          comb_range: [70, 100][m],
          comb_feedback: [40, 75][m],
          comb_spread: [7, 0, -12][mode % 3],
        },
        { comb: { a, b } },
      ),
    ),
  );
}

const MORE_REVERBS = [
  ['Reverb Swell Halves', '1/2', C.ramp(0, 1, 0.5), null, 30, 3, 100],
  [
    'Reverb Throw Offbeat Eighths',
    '1/4',
    [C.H(0, 0), C.H(0.5, 1), C.H(0.7, 0), C.H(1, 0)],
    null,
    20,
    1.8,
    100,
  ],
  ['Reverb Gate Triplets', '1/8T', C.flat(1), [C.H(0, 1), C.H(0.5, 0), C.H(1, 0)], 30, 3, 100],
  ['Reverb Wash Four Bars', '4 bars', C.swell(0, 1), null, 55, 10, 100],
  ['Reverb Duck Halves', '1/2', C.flat(1), C.pump(0.7, -0.5, 0), 40, 5, 100],
  ['Reverb Reverse Bar', 'bar', C.powerRamp(0, 1, 0.8), C.powerRamp(0, 1, 0.6), 45, 6, 100],
  ['Big Room Throw', 'bar', [C.H(0, 0), C.H(0.875, 1), C.H(1, 1)], null, 60, 6, 100],
  ['Reverb Stutter Sixteenths', 'bar', C.steps('x-x-x-x-x-x-x-x-', 0.5), null, 15, 1, 100],
  ['Reverb Clear Bar', 'bar', C.flat(1), [C.H(0, 1), C.H(0.875, 0), C.H(1, 0)], 35, 8, 100],
  ['Reverb Ramp Down', '2 bars', C.ramp(1, 0, -0.3), null, 40, 4, 100],
  [
    'Plate Snare Throws',
    '1/2',
    [C.H(0, 0), C.H(0.5, 1), C.H(0.625, 0), C.H(1, 0)],
    null,
    18,
    2.2,
    100,
  ],
  ['Reverb Wet Only Wash', 'bar', C.swell(0.4, 1), null, 50, 7, 0],
].map(([name, cycle, a, b, size, decay, dry], at) =>
  shaped(
    name,
    ['reverb', 'space'],
    [
      ['pop', 'r&b'],
      ['ambient', 'post rock'],
      ['edm', 'trance'],
    ][at % 3],
    ['spacious', 'lush', 'dramatic'][at % 3],
    [DECAY, DEPTH('reverb'), MIX('reverb')],
    {
      ...on('reverb', cycle, { depth: 100, mix: 100 }),
      reverb_size: size,
      reverb_decay: decay,
      reverb_pre_delay: [20, 40, 5][at % 3],
      reverb_width: [100, 160, 120][at % 3],
      reverb_clear: name.includes('Gate') || name.includes('Clear') ? 1 : 0,
      reverb_dry: dry,
    },
    { reverb: { a, ...(b ? { b } : {}) } },
  ),
);

const MORE_BANDED = [
  [
    'Sub Gate Eighths',
    'bar',
    [C.steps('x-x-x-x-x-x-x-x-', 0.6), C.flat(1), null],
    [100, 0, 0],
    150,
    2500,
  ],
  [
    'Air Pump Quarters',
    '1/4',
    [C.flat(1), C.flat(1), C.pump(0.5, -0.6, 0)],
    [0, 0, 100],
    200,
    5000,
  ],
  ['Mid Scoop Pump', '1/4', [C.flat(1), C.pump(0.6, -0.5, 0.2), C.flat(1)], [0, 100, 0], 300, 3000],
  ['Low Tremolo Eighths', '1/8', [C.sine(0, 1), C.flat(1), null], [80, 0, 0], 180, 2500],
  [
    'Highs Gallop Gate',
    'bar',
    [C.flat(1), C.flat(1), C.steps('x-xxx-xxx-xxx-xx', 0.6)],
    [0, 0, 100],
    200,
    4000,
  ],
  [
    'Body Chop Offbeats',
    'bar',
    [C.flat(1), C.steps('-x-x-x-x-x-x-x-x', 0.7), C.flat(1)],
    [0, 100, 0],
    250,
    3000,
  ],
  [
    'Three Band Ripple',
    '1/4',
    [
      C.pump(0.5, -0.6, 0),
      [C.H(0, 1), C.H(0.25, 0.2), C.P(0.75, 1, 'curve', -0.5), C.P(1, 1)],
      [C.H(0, 1), C.H(0.5, 0.2), C.P(1, 1, 'curve', -0.5)],
    ],
    [100, 100, 100],
    200,
    3000,
  ],
  [
    'Lows Swell Highs Gate',
    'bar',
    [C.swell(0, 1), C.flat(1), C.steps('x-x-x-x-x-x-x-x-', 0.5)],
    [100, 0, 100],
    200,
    4000,
  ],
].map(([name, cycle, bands, mixes, x1, x2], at) =>
  shaped(
    name,
    ['three band', 'rhythmic'],
    [
      ['techno', 'minimal'],
      ['house', 'deep house'],
      ['future bass', 'edm'],
    ][at % 3],
    ['precise', 'clean', 'punchy'][at % 3],
    [
      k('volume', 'low_mix', 'Low Mix'),
      k('volume', 'mid_mix', 'Mid Mix'),
      k('volume', 'high_mix', 'High Mix'),
    ],
    {
      ...on('volume', cycle, {
        depth: 100,
        bands: 1,
        crossover_1: x1,
        crossover_2: x2,
        low_mix: mixes[0],
        mid_mix: mixes[1],
        high_mix: mixes[2],
      }),
    },
    { volume: { a: bands } },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Rhythm cores, each coloured: the move a producer reaches for, with the tone it sits in
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The moves: each a shaper on and its curve. */
const CORES = [
  {
    word: 'Quarter Pump',
    kind: 'pump',
    genre: ['house', 'edm'],
    set: on('volume', '1/4', { depth: 100 }),
    curves: { volume: { a: C.pump(0.55, -0.6, 0) } },
  },
  {
    word: 'Half Pump',
    kind: 'pump',
    genre: ['future bass', 'chill'],
    set: on('volume', '1/2', { depth: 100 }),
    curves: { volume: { a: C.pump(0.7, -0.5, 0) } },
  },
  {
    word: 'Eighth Gate',
    kind: 'gate',
    genre: ['trance', 'edm'],
    set: on('volume', 'bar', { depth: 100, smoothing: 1 }),
    curves: { volume: { a: C.steps('x-x-x-x-x-x-x-x-', 0.6) } },
  },
  {
    word: 'Gallop Gate',
    kind: 'gate',
    genre: ['trance', 'psytrance'],
    set: on('volume', 'bar', { depth: 100, smoothing: 1 }),
    curves: { volume: { a: C.steps('x-xxx-xxx-xxx-xx', 0.7) } },
  },
  {
    word: 'Offbeat Chop',
    kind: 'gate',
    genre: ['house', 'garage'],
    set: on('volume', 'bar', { depth: 100, smoothing: 2 }),
    curves: { volume: { a: C.steps('-x-x-x-x-x-x-x-x', 0.8) } },
  },
  {
    word: 'Triplet Gate',
    kind: 'gate',
    genre: ['trap', 'hip hop'],
    set: on('volume', 'bar', { depth: 100, smoothing: 1 }),
    curves: { volume: { a: C.steps('x-xx-xx-xx-x', 0.75) } },
  },
  {
    word: 'Tremolo',
    kind: 'tremolo',
    genre: ['indie', 'synthwave'],
    set: on('volume', '1/8', { depth: 70 }),
    curves: { volume: { a: C.sine(0, 1) } },
  },
  {
    word: 'Stutter',
    kind: 'time',
    genre: ['glitch hop', 'edm'],
    set: { ...on('time', 'bar', { depth: 100 }), ...time(0, 3) },
    curves: { time: { a: C.stutter(4) } },
  },
  {
    word: 'Tape Stop',
    kind: 'time',
    genre: ['hip hop', 'trap'],
    set: { ...on('time', '2 bars', { depth: 100 }), ...time(0, 3) },
    curves: { time: { a: C.stopAtEnd(0.5) } },
  },
  {
    word: 'Reverse',
    kind: 'time',
    genre: ['future bass', 'pop'],
    set: { ...on('time', 'bar', { depth: 100 }), ...time(0, 3) },
    curves: { time: { a: C.backwards() } },
  },
  {
    word: 'Ping Pong',
    kind: 'pan',
    genre: ['techno', 'house'],
    set: on('pan', '1/4', { depth: 100 }),
    curves: { pan: { a: C.square(0, 1) } },
  },
  {
    word: 'Breath',
    kind: 'width',
    genre: ['ambient', 'future garage'],
    set: on('width', '1/2', { depth: 100 }),
    curves: { width: { a: C.swell(0.2, 1) } },
  },
];
/** ⛔ The tones: each a shaper held still (its curve level), set where the move sits in it. */
const COLOURS = [
  {
    word: 'Dark',
    kind: 'dark',
    character: 'dark',
    set: {
      ...on('filter', 'bar', { depth: 100 }),
      ...filter(LP, { slope: 2, low: 1800, high: 1800, res: 20 }),
    },
    curves: { filter: { a: C.flat(1) } },
  },
  {
    word: 'Thin',
    kind: 'thin',
    character: 'thin',
    set: {
      ...on('filter', 'bar', { depth: 100 }),
      ...filter(HP, { slope: 2, low: 700, high: 700, res: 15 }),
    },
    curves: { filter: { a: C.flat(1) } },
  },
  {
    word: 'Telephone',
    kind: 'telephone',
    character: 'boxy',
    set: {
      ...on('filter', 'bar', { depth: 100 }),
      ...filter(BP, { slope: 1, low: 1300, high: 1300, res: 25 }),
    },
    curves: { filter: { a: C.flat(1) } },
  },
  {
    word: 'Crushed',
    kind: 'crushed',
    character: 'crunchy',
    set: {
      ...on('crush', 'bar', { depth: 100, mix: 60 }),
      crush_bits: 6,
      crush_sample_rate: 11025,
    },
    curves: { crush: { a: C.flat(0), b: C.flat(0) } },
  },
  {
    word: 'Driven',
    kind: 'driven',
    character: 'saturated',
    set: {
      ...on('drive', 'bar', { depth: 100, mix: 70 }),
      drive_curve: 3,
      drive_gain: 12,
      drive_output: -6,
    },
    curves: { drive: { a: C.flat(1) } },
  },
  {
    word: 'Spacious',
    kind: 'spacious',
    character: 'spacious',
    set: {
      ...on('reverb', 'bar', { depth: 100, mix: 100 }),
      reverb_size: 30,
      reverb_decay: 2.5,
      reverb_pre_delay: 20,
    },
    curves: { reverb: { a: C.flat(0.45) } },
  },
  {
    word: 'Swirled',
    kind: 'swirled',
    character: 'swirling',
    set: { ...on('comb', '2 bars', { depth: 100, mix: 40 }), comb_mode: 3, comb_feedback: 50 },
    curves: { comb: { a: C.sine(0, 1), b: C.flat(0.6) } },
  },
  {
    word: 'Wide',
    kind: 'wide',
    character: 'wide',
    set: { ...on('width', 'bar', { depth: 100 }), width_compensation: 1 },
    curves: { width: { a: C.flat(0.85) } },
  },
];

function coloured() {
  return CORES.flatMap((core, c) =>
    COLOURS.filter((colour) => !(colour.kind === 'wide' && core.kind === 'width')).map((colour) => {
      const curves = { ...core.curves, ...colour.curves };
      const lead = Object.keys(core.curves)[0];
      return shaped(
        `${core.word} ${colour.word}`,
        [core.kind, colour.kind],
        core.genre,
        colour.character,
        // ⚠ A filter's tone takes much of the level, so its makeup is large: the quick controls
        // move the tone, never a mix that would bring the dry back under that makeup.
        Object.keys(colour.curves)[0] === 'filter'
          ? [DEPTH(lead), CUTOFF, RESO]
          : [DEPTH(lead), MIX(Object.keys(colour.curves)[0], 'Tone Mix'), AMOUNT],
        { ...core.set, ...colour.set },
        curves,
      );
    }),
  );
}

/**
 * ⛔ **Heard as another by the gate** (rule 3: spectrum, correlation and dynamics all within an
 * audible step of an earlier preset), so taken out rather than shipped twice.
 */
const HEARD_AS_COPIES = [
  ['Rise Pump Eighths', 'Long Dip Pump Eighths'],
  ['Stutter Ending Gate Tight', 'Four Plus Fill Gate Tight'],
  ['Smooth Drive On The Beat', 'Soft Drive On The Beat'],
  ['Ping Pong Thirty-Seconds', 'Hats Spread Pan'],
  ['Pan Stairs Two Bars', 'Random Place Quarters'],
  ['Triplet Stutter Bar', 'Stutter Three Bar'],
  ['Tape Warble Wide', 'Warble Tape'],
  ['Repeat Beat One', 'Stutter Four Bar'],
  ['Hard Drive Offbeat Push', 'Hard Drive On The Beat'],
  ['Half Rectify Drive Offbeat Push', 'Half Rectify Drive Swell'],
];

/**
 * ⛔ **Cut to the reference's count: the least distinct** — the gate heard every one of these as
 * its own preset, and the library was still over its count, so the closest pairs were taken
 * first (by the gate's own distance, `nearest` in its measure), the later of each pair going.
 * Each is named with the preset it sat closest to (`dry` where that was the device doing nothing).
 */
const LEAST_DISTINCT = [
  ['Orbit Two Bars', 'Slow Orbit Four Bars'],
  ['Bowed Throb', 'Optical Throb'],
  ['Breathing Width Halves', 'Breathing Width Bar'],
  ['Width Drift Two Bars', 'dry'],
  ['Sub Rise Duck', 'Sub Long Dip Duck'],
  ['Four Plus Fill Gate Tight', 'Rolling Gate Tight'],
  ['Half Rectify Drive Swell', 'Half Rectify Drive On The Beat'],
  ['Shallow Pump Quarters', 'Breath Pump Quarters'],
  ['Short Flange Warble', 'dry'],
  ['Eighths Pump Tight', 'Soft Pump Eighths'],
  ['Four Plus Fill Gate Legato', 'Rolling Gate Legato'],
  ['Wrap Drive Offbeat Push', 'Sine Fold Drive Offbeat Push'],
  ['Rotating Pan Four Bars', 'Slow Orbit Four Bars'],
  ['Ghost Long Short Gate', 'Ghost Skip Gate'],
  ['Velvet Snare Layer', 'Static Snare Layer'],
  ['Round Drive Swell', 'Soft Drive Swell'],
  ['Notch Wub Quarters', 'Notch Sweep Bar'],
  ['Stutter Six Bar', 'Stutter Three Half Bar'],
  ['Fire Crackle Offbeats', 'Low Band Thumps'],
  ['White Downlifter Four Bars', 'White Riser Four Bars'],
  ['Smooth Drive Swell', 'Soft Drive Swell'],
  ['Static Riser Four Bars', 'Velvet Riser Bar'],
  ['Smooth Pump Halves', 'Hard Pump Halves'],
  ['Notch Wah Quarters', 'Notch Sweep Bar'],
  ['Smooth Pump Eighths', 'Hard Pump Eighths'],
  ['Full Rectify Drive Swell', 'Full Rectify Drive On The Beat'],
  ['Clave Gate Tight', 'Eighth Gate Tight'],
  ['Click Trim Pump Halves', 'Quick Dip Pump Quarters'],
  ['Notch Sweep Bar', 'Gentle Pulse Wash'],
  ['Inverted Flanger Four Bar Rise', 'Inverted Flanger Quarter Jet'],
  ['Round Drive On The Beat', 'Soft Drive Swell'],
  ['Amp Tremolo Fast', 'Sine Tremolo Sixteenths'],
  ['Stutter Swirled', 'Stutter Four Bar'],
  ['Stutter Ending Gate Soft', 'Four Plus Fill Gate Soft'],
  ['Breath Swirled', 'Breathing Width Bar'],
  ['Warble Tape', 'Gentle Pulse Wash'],
  ['Haas Wide Orbit', 'Time Pan Drift'],
  ['Highs Gallop Gate', 'Notch Sweep Two Bars'],
  ['Ghost Hiccup Gate', 'Ghost Dotted Gate'],
  ['Notch Sweep Build Four Bars', 'Notch Fall Bar'],
  ['Pan Drift Wander Four Bars', 'Random Place Halves'],
  ['Random Place Halves', 'Sample Hold Pan'],
  ['Echo Beat Three', 'Click Trim Pump Quarters'],
  ['Two Thirds Drag', 'Two Thirds Speed Bar'],
  ['Hard Drive Swell', 'Hard Drive On The Beat'],
  ['Three Band Ripple', 'Split Pump Offset'],
  ['Ghost Habanera Gate', 'Ghost Rolling Gate'],
  // ⚠ Measured again once Half Time's fade was heard from the start (TASK-653's fault): its two
  // fade presets back, and two over.
  ['Inverted Flanger Eighth Swirl', 'Reverse Tail Swell'],
  ['Gentle Pulse Wash', 'dry'],
];

const PRESETS = [
  ...ducks(),
  ...DRAWN_PUMPS,
  ...gates(),
  ...LONG_GATES,
  ...GHOSTS,
  ...tremolos(),
  ...FREE_TREMOLOS,
  ...SWELLS,
  ...PANS,
  ...WIDTHS,
  ...WOBBLES,
  ...sweeps(),
  ...BUILDS,
  ...STEPPED_FILTERS,
  ...WAHS,
  ...TIMES,
  ...HALF_TIMES,
  ...noiseOnBeat(),
  ...NOISE_RISERS,
  ...NOISE_BEDS,
  ...NOISE_RHYTHMS,
  ...CRUSHES,
  ...drives(),
  ...PITCHES,
  ...combs(),
  ...REVERBS,
  ...COMBOS,
  ...BANDED,
  ...SUB_DUCKS,
  ...MORE_PANS,
  ...MORE_WIDTHS,
  ...MORE_WUBS,
  ...moreSweeps(),
  ...MORE_BUILDS,
  ...MORE_STEPPED,
  ...MORE_TIMES,
  ...MORE_NOISE_LAYERS,
  ...MORE_RISERS,
  ...MORE_NOISE_RHYTHMS,
  ...MORE_CRUSHES,
  ...moreDrives(),
  ...MORE_PITCHES,
  ...moreCombs(),
  ...MORE_REVERBS,
  ...MORE_BANDED,
  ...coloured(),
];

export default {
  device: 'shaper',
  category: 'stereo',
  count: 825,
  dry: { volume_on: 0 },
  note: "Wavelyne Shaper's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (825) is provisional: see the register's cableguys row.",
  level: { param: 'output', min: -24, max: 24 },
  presets: without(PRESETS, [...HEARD_AS_COPIES, ...LEAST_DISTINCT]),
};

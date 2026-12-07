/**
 * ⛔ **Wavelyne Filter's factory library** — its primary reference's count, 256 (the register's
 * `filterfreak` row, counted from the maker's own archive: its one-filter and two-filter
 * editions, 110 and 146).
 *
 * Composed, not typed: sixteen jobs a producer has for a filter, each in sixteen settings of its
 * own, the device's eleven styles (ladder, diode, state variable, and the eight it gained) turned
 * through them so every style serves every job. The jobs are the families a filter library is
 * browsed by:
 *
 * - **sweeps**: the slow LFO sweep, and a random drift;
 * - **rhythmic**: locked to the tempo (the rhythm source), sequenced (the steps), fired by every
 *   hit (an envelope per hit, a random step per hit);
 * - **envelope**: the auto-wah that opens with the playing, and the duck that closes with it;
 * - **tone**: a resonant low pass held still, a high pass that thins, a notch;
 * - **lo-fi**: the small speakers (a band with drive), and two filters in series as a band that
 *   breathes;
 * - **vocal**: two or three band passes in parallel at a vowel's formants, moving between vowels;
 * - **stereo**: two filters, one a side or one on the mid and one on the side, moving apart;
 * - **resonant**: the filter singing on its own resonance.
 *
 * Every preset sets its modulation outright (the source and its depth, or none), so nothing
 * inherits the default LFO by accident. Rendered through the drum phrase (a kit in a room), where
 * a sweep, a chop and an envelope all show on the hits.
 *
 * ⚠ Choice controls are set by their index. Filter 1: topology Ladder 0, Diode 1, State variable
 * 2; slope 12 dB 0, 18 dB 1, 24 dB 2; mode Low pass 0, Band pass 1, High pass 2, Notch 3; style
 * Topology 0, Creamy 1, Overdrive 2, Whistle 3, Low Growl 4, Wild 5, Warm 6, Soft Warm 7, Clean 8;
 * shape Mode 0, Bell 1, Low shelf 2, High shelf 3, All pass 4; its slope Slope 0, 6 dB 1, 36 dB 2,
 * 48 dB 3. Filters 2–4: style Ladder 0 … Clean 10 (the eleven, in order); shape Low pass 0, Band
 * pass 1, High pass 2, Notch 3, Bell 4, Low shelf 5, High shelf 6, All pass 7; slope 6 dB 0 …
 * 48 dB 5. Filter count "1" 0 … "4" 3; routing Series 0, Parallel 1, Series Pairs 2, Parallel
 * Pairs 3; channel split Stereo 0, Left/Right 1, Mid/Side 2. Character: Off 0, Clean 1, Low Warm
 * 2, Low Squeeze 3, Smooth 4, Bright Clip 5, Lopsided 6, Pump 7. Mod source: LFO 0, Rhythm 1,
 * Envelope 2, Random 3, Trigger Step 4, ADSR 5, Steps 6, MIDI 7, Drawn 8. LFO shape: Sine 0,
 * Triangle 1, Ramp 2, Square 3. Grid: 1/4 0, 1/8 1, 1/16 2, 1/32 3, 1/8T 4, 1/16T 5. Mod phase:
 * Same 0, Inverted 1. Follower mode: Level 0, Transient 1.
 */

import { knob, row } from './row.mjs';

const CUTOFF = knob('Cutoff', 'cutoff');
const RES = knob('Resonance', 'resonance');
const DRIVE = knob('Drive', 'drive');
const MIX = knob('Mix', 'mix');
const DEPTH = knob('Mod Depth', 'filter1_mod_depth');
const RATE = knob('LFO Rate', 'lfo_rate');
const ENV = knob('Envelope', 'envelope');
const F2 = knob('Filter 2 Frequency', 'filter2_frequency');

/** ⛔ The eleven styles, as filter 1 reaches them: the name a preset wears, and its controls. */
const STYLES = [
  ['Ladder', { filter1_style: 0, topology: 0 }],
  ['Diode', { filter1_style: 0, topology: 1 }],
  ['Smooth State', { filter1_style: 0, topology: 2 }],
  ['Creamy', { filter1_style: 1 }],
  ['Overdrive', { filter1_style: 2 }],
  ['Whistle', { filter1_style: 3 }],
  ['Low Growl', { filter1_style: 4 }],
  ['Wild', { filter1_style: 5 }],
  ['Warm', { filter1_style: 6 }],
  ['Soft Warm', { filter1_style: 7 }],
  ['Clean', { filter1_style: 8 }],
];

/** Filter 1's shapes. */
const LP = { filter1_shape: 0, mode: 0 };
const BP = { filter1_shape: 0, mode: 1 };
const HP = { filter1_shape: 0, mode: 2 };
const NOTCH = { filter1_shape: 0, mode: 3 };
/** No modulation at all. */
const STILL = { filter1_mod_depth: 0, mod_source: 0 };

/** A value from `list` at `v`, wrapping. */
const at = (list, v) => list[v % list.length];
/** A log-spaced value from `low` to `high` over sixteen steps. */
const spaced = (low, high, v) => Math.round(low * (high / low) ** (v / 15));

/**
 * ⛔ **The jobs.** Each has sixteen words (the end of its presets' names, one per setting) and a
 * setting for the `v`th; `kind` and `character` describe it; `genre` and `source` turn with `v`.
 */
const JOBS = [
  {
    noun: 'Sweep',
    kind: 'sweep',
    character: 'sweeping',
    genre: ['house', 'techno', 'ambient', 'disco'],
    macros: [CUTOFF, RATE, DEPTH, RES],
    words: [
      'Glacial',
      'Slow',
      'Lazy',
      'Steady',
      'Rolling',
      'Breathing',
      'Tidal',
      'Long',
      'Easy',
      'Drifting',
      'Even',
      'Gentle',
      'Wide',
      'Patient',
      'Calm',
      'Floating',
    ],
    set: (v) => ({
      ...LP,
      mod_source: 0,
      lfo_shape: v % 2,
      lfo_rate: Math.round(spaced(4, 50, (v * 7) % 16)) / 100,
      filter1_mod_depth: at([2, 3, 4, 2.5], v),
      cutoff: spaced(250, 2500, v),
      resonance: at([25, 45, 60, 35], v),
    }),
  },
  {
    noun: 'Chop',
    kind: 'rhythmic',
    character: 'chopping',
    genre: ['edm', 'dubstep', 'electro', 'house'],
    macros: [CUTOFF, DEPTH, RES, MIX],
    words: [
      'Quarters',
      'Eighths',
      'Sixteenths',
      'Triplets',
      'Fast Triplets',
      'Thirty Twos',
      'Eighths Ramp',
      'Sixteenths Ramp',
      'Quarters Ramp',
      'Eighths Square',
      'Sixteenths Square',
      'Triplets Square',
      'Swung Eighths',
      'Swung Sixteenths',
      'Two Bar',
      'Four Bar',
    ],
    set: (v) => ({
      ...LP,
      mod_source: 1,
      grid: [0, 1, 2, 4, 5, 3, 1, 2, 0, 1, 2, 4, 1, 2, 1, 2][v],
      lfo_shape: [0, 0, 0, 1, 1, 0, 2, 2, 2, 3, 3, 3, 1, 1, 1, 1][v],
      swing: v === 12 || v === 13 ? 45 : 0,
      bars: v === 14 ? 2 : v === 15 ? 4 : 1,
      filter1_mod_depth: at([3, 2.5, 3.5], v),
      cutoff: at([300, 450, 650, 900], v),
      resonance: at([40, 55, 30, 65], v),
    }),
  },
  {
    noun: 'Sequence',
    kind: 'rhythmic',
    character: 'sequenced',
    genre: ['acid house', 'techno', 'synthpop', 'trance'],
    macros: [CUTOFF, DEPTH, RES, MIX],
    words: [
      'Eight Step',
      'Sixteen Step',
      'Twelve Step',
      'Six Step',
      'Four Step',
      'Glide Eight',
      'Glide Sixteen',
      'Triplet Six',
      'Fast Sixteen',
      'Slow Eight',
      'Five Step',
      'Seven Step',
      'Three Step',
      'Ten Step',
      'Glide Twelve',
      'Half Glide',
    ],
    set: (v) => ({
      ...at([LP, BP, LP, LP], v),
      mod_source: 6,
      steps: [8, 16, 12, 6, 4, 8, 16, 6, 16, 8, 5, 7, 3, 10, 12, 16][v],
      step_glide: [0, 0, 0, 0, 0, 60, 60, 0, 0, 0, 0, 0, 0, 0, 80, 40][v],
      grid: [2, 2, 2, 2, 1, 2, 2, 5, 3, 1, 2, 2, 1, 2, 2, 2][v],
      filter1_mod_depth: at([3, 4, 3.5], v),
      cutoff: at([350, 500, 700, 250], v),
      resonance: at([60, 70, 45, 80], v),
    }),
  },
  {
    noun: 'Wah',
    kind: 'envelope',
    character: 'vocal',
    genre: ['funk', 'disco', 'breakbeat', 'reggae'],
    macros: [ENV, CUTOFF, RES, MIX],
    words: [
      'Quack',
      'Funk',
      'Bounce',
      'Talk',
      'Snap',
      'Bloom',
      'Yap',
      'Squelch',
      'Pop',
      'Bark',
      'Chirp',
      'Gulp',
      'Spit',
      'Flick',
      'Throat',
      'Honk',
    ],
    set: (v) => ({
      // ⚠ The chirp a low pass: a band pass that high on a creamy filter all but vanished.
      ...(v === 10 ? LP : at([BP, LP, BP, LP], v)),
      ...STILL,
      envelope: at([60, 75, 90, 50], v),
      attack: at([2, 5, 10, 1], v),
      release: spaced(60, 600, (v * 5) % 16),
      cutoff: spaced(180, 900, (v * 3) % 16),
      resonance: at([60, 75, 50, 85], v),
    }),
  },
  {
    noun: 'Duck',
    kind: 'envelope',
    character: 'ducking',
    genre: ['techno', 'house', 'drum and bass', 'hip-hop'],
    macros: [ENV, CUTOFF, RES, MIX],
    words: [
      'Soft',
      'Hard',
      'Pump',
      'Breath',
      'Sink',
      'Dip',
      'Hush',
      'Lull',
      'Muffle',
      'Swallow',
      'Fold',
      'Settle',
      'Hide',
      'Close',
      'Shade',
      'Dim',
    ],
    set: (v) => ({
      ...LP,
      ...STILL,
      envelope: -at([50, 70, 90, 60], v),
      attack: at([1, 3, 8], v),
      release: spaced(80, 900, (v * 7) % 16),
      cutoff: spaced(2500, 12000, v),
      resonance: at([20, 40, 30, 55], v),
    }),
  },
  {
    noun: 'Pluck',
    kind: 'rhythmic',
    character: 'plucked',
    genre: ['trance', 'future bass', 'electro', 'synthwave'],
    macros: [CUTOFF, DEPTH, RES, MIX],
    words: [
      'Short',
      'Snappy',
      'Tight',
      'Medium',
      'Round',
      'Long',
      'Bright',
      'Dark',
      'Ringing',
      'Clicky',
      'Soft',
      'Sharp',
      'Bouncy',
      'Smooth',
      'Punchy',
      'Slow',
    ],
    set: (v) => ({
      ...at([LP, LP, BP], v),
      mod_source: 5,
      trigger_source: 0,
      threshold: -30,
      attack: at([1, 3, 10, 0.5], v),
      decay: spaced(60, 900, (v * 3) % 16),
      sustain: at([0, 10, 25], v),
      release: 200,
      filter1_mod_depth: at([4, 3, 5, 3.5], v),
      cutoff: spaced(150, 600, (v * 5) % 16),
      resonance: at([45, 60, 35, 70], v),
    }),
  },
  {
    noun: 'Scatter',
    kind: 'rhythmic',
    character: 'random',
    genre: ['idm', 'breakbeat', 'glitch', 'experimental'],
    macros: [CUTOFF, DEPTH, RES, MIX],
    words: [
      'Hop',
      'Jump',
      'Skip',
      'Toss',
      'Flip',
      'Dice',
      'Shuffle',
      'Spray',
      'Leap',
      'Bounce',
      'Jolt',
      'Twitch',
      'Fidget',
      'Glance',
      'Wink',
      'Blink',
    ],
    set: (v) => ({
      ...at([BP, LP, BP, HP], v),
      mod_source: 4,
      trigger_source: 0,
      threshold: -28,
      smoothing: at([0, 15, 40, 90], v),
      seed: 300 + v,
      filter1_mod_depth: at([2.5, 3, 2], v),
      cutoff: spaced(400, 3000, (v * 7) % 16),
      resonance: at([50, 65, 40], v),
    }),
  },
  {
    noun: 'Drift',
    kind: 'sweep',
    character: 'wandering',
    genre: ['ambient', 'lo-fi', 'downtempo', 'cinematic'],
    macros: [CUTOFF, DEPTH, RES, MIX],
    words: [
      'Wander',
      'Haze',
      'Float',
      'Meander',
      'Roam',
      'Mist',
      'Stray',
      'Ramble',
      'Saunter',
      'Wisp',
      'Fog',
      'Cloud',
      'Murmur',
      'Ripple',
      'Shimmer',
      'Wave',
    ],
    set: (v) => ({
      ...at([LP, BP, LP], v),
      mod_source: 3,
      grid: at([0, 1, 2, 4], v),
      smoothing: spaced(100, 1800, (v * 5) % 16),
      seed: 500 + v,
      filter1_mod_depth: at([2, 3, 2.5], v),
      cutoff: spaced(300, 3000, (v * 3) % 16),
      resonance: at([30, 50, 40], v),
    }),
  },
  {
    noun: 'Tone',
    kind: 'tone',
    character: 'dark',
    genre: ['lo-fi', 'boom bap', 'jazz', 'soul'],
    macros: [CUTOFF, RES, DRIVE, MIX],
    words: [
      'Underwater',
      'Behind Wall',
      'Next Room',
      'Blanket',
      'Muffled',
      'Smoky',
      'Felt',
      'Dull',
      'Velvet',
      'Round',
      'Mellow',
      'Shaded',
      'Warm Top',
      'Rolled',
      'Soft Top',
      'Darkened',
    ],
    set: (v) => ({
      ...LP,
      ...STILL,
      cutoff: spaced(150, 7000, v),
      resonance: at([20, 45, 65, 35], v),
      drive: at([0, 4, 8], v),
    }),
  },
  {
    noun: 'Thin',
    kind: 'tone',
    character: 'thin',
    genre: ['pop', 'rock', 'indie', 'edm'],
    macros: [CUTOFF, RES, DRIVE, MIX],
    words: [
      'Lean',
      'Light',
      'Breezy',
      'Crisp',
      'Lifted',
      'Bright',
      'Kickless',
      'Skinny',
      'Tight Low',
      'Top Only',
      'Sizzle',
      'Clear',
      'Brittle',
      'Hollow',
      'Glass',
      'Pinpoint',
    ],
    set: (v) => ({
      ...HP,
      ...STILL,
      cutoff: spaced(80, 5000, v),
      resonance: at([10, 35, 55, 25], v),
    }),
  },
  {
    noun: 'Speaker',
    kind: 'lo-fi',
    character: 'lo-fi',
    genre: ['lo-fi', 'hip-hop', 'indie', 'trip-hop'],
    macros: [CUTOFF, RES, DRIVE, MIX],
    words: [
      'Phone',
      'Radio',
      'Megaphone',
      'Walkie',
      'Intercom',
      'Transistor',
      'Gramophone',
      'Cheap',
      'Laptop',
      'Tin Can',
      'Old Record',
      'Drive-In',
      'AM Band',
      'Pocket',
      'Boombox',
      'Payphone',
    ],
    set: (v) => ({
      ...BP,
      ...STILL,
      cutoff: spaced(700, 2800, (v * 7) % 16),
      resonance: at([20, 35, 50, 10], v),
      drive: at([6, 12, 18, 9], v),
      filter1_character: at([5, 2, 6, 3, 7], v),
    }),
  },
  {
    noun: 'Notch',
    kind: 'tone',
    character: 'hollow',
    genre: ['psychedelic', 'house', 'indie', 'experimental'],
    macros: [CUTOFF, RES, DEPTH, MIX],
    words: [
      'Carve',
      'Scoop',
      'Gap',
      'Hole',
      'Pocket Cut',
      'Valley',
      'Hollow Out',
      'Dent',
      'Cleft',
      'Groove',
      'Slot',
      'Trench',
      'Bite',
      'Crease',
      'Rift',
      'Notch Slow',
    ],
    set: (v) => ({
      ...NOTCH,
      mod_source: 0,
      lfo_rate: at([0.05, 0.1, 0.2, 0.4], v),
      filter1_mod_depth: v % 4 === 0 ? 0 : at([1, 1.5, 2], v),
      cutoff: spaced(200, 6000, (v * 5) % 16),
      resonance: at([20, 40, 60], v),
    }),
  },
  {
    noun: 'Band',
    kind: 'lo-fi',
    character: 'breathing',
    genre: ['downtempo', 'trip-hop', 'house', 'garage'],
    macros: [CUTOFF, F2, RES, MIX],
    words: [
      'Narrow',
      'Breath',
      'Squeeze',
      'Pinch',
      'Corridor',
      'Window',
      'Keyhole',
      'Funnel',
      'Strait',
      'Channel',
      'Slit',
      'Tunnel',
      'Waist',
      'Lane',
      'Gully',
      'Seam',
    ],
    set: (v) => ({
      ...HP,
      filter_count: 1,
      routing: 0,
      cutoff: spaced(100, 900, (v * 3) % 16),
      resonance: at([20, 40], v),
      filter1_mod_depth: 0,
      mod_source: at([0, 1, 3], v),
      lfo_rate: at([0.1, 0.25, 0.5], v),
      grid: 1,
      smoothing: 300,
      filter2_shape: 0,
      filter2_style: v % 11,
      filter2_frequency: spaced(1500, 9000, (v * 5) % 16),
      filter2_resonance: at([30, 55, 40], v),
      filter2_mod_depth: at([1.5, 2.5, 2], v),
    }),
  },
  {
    noun: 'Vowel',
    kind: 'vocal',
    character: 'talking',
    genre: ['funk', 'electro', 'dubstep', 'pop'],
    macros: [CUTOFF, F2, DEPTH, MIX],
    // ⚠ Each vowel's first two formants (Hz), sung by two band passes in parallel.
    words: [
      'Ah',
      'Ee',
      'Oh',
      'Oo',
      'Eh',
      'Ah To Ee',
      'Oh To Ah',
      'Ee To Oo',
      'Talking',
      'Yawning',
      'Whisper Ah',
      'Wow',
      'Yeah',
      'Ay',
      'Aw',
      'Ih',
    ],
    set: (v) => {
      const [f1, f2] = at(
        [
          [800, 1200],
          [300, 2300],
          [500, 900],
          [320, 800],
          [500, 1900],
          [650, 1600],
          [600, 1000],
          [310, 1500],
          [550, 1400],
          [700, 1100],
          [850, 1250],
          [450, 950],
          [550, 1800],
          [600, 2000],
          [600, 850],
          [400, 2000],
        ],
        v,
      );
      const moving = v >= 5;
      return {
        ...BP,
        filter_count: 1,
        routing: 1,
        cutoff: f1,
        resonance: 70,
        filter2_shape: 1,
        filter2_style: 2,
        filter2_frequency: f2,
        filter2_resonance: 70,
        mod_source: moving ? at([0, 1, 6, 3], v) : 0,
        lfo_rate: at([0.5, 1, 2], v),
        grid: 1,
        steps: 8,
        smoothing: 120,
        filter1_mod_depth: moving ? at([0.7, 1, 0.5], v) : 0,
        filter2_mod_depth: moving ? at([1, 1.3, 0.8], v) : 0,
        drive: at([0, 6], v),
      };
    },
  },
  {
    noun: 'Split',
    kind: 'stereo',
    character: 'wide',
    genre: ['dream pop', 'electronic', 'cinematic', 'house'],
    macros: [CUTOFF, F2, DEPTH, MIX],
    words: [
      'Apart',
      'Crossing',
      'Seesaw',
      'Ping',
      'Opposite',
      'Mirror',
      'Tug',
      'Swing',
      'Sides',
      'Weave',
      'Diverge',
      'Echo Sides',
      'Halves',
      'Facing',
      'Counter',
      'Balance',
    ],
    set: (v) => ({
      ...at([LP, BP, LP, HP], v),
      filter_count: 1,
      routing: 1,
      channel_split: v % 3 === 2 ? 2 : 1,
      mod_phase: 1,
      mod_source: at([0, 1, 0, 3], v),
      lfo_rate: at([0.2, 0.4, 0.8], v),
      grid: at([1, 2], v),
      smoothing: 200,
      cutoff: spaced(400, 3000, (v * 5) % 16),
      resonance: at([30, 50, 40], v),
      filter1_mod_depth: at([2, 3, 2.5], v),
      filter2_shape: at([0, 1, 0, 2], v),
      filter2_style: (v + 3) % 11,
      filter2_frequency: spaced(600, 4000, (v * 7) % 16),
      filter2_resonance: at([30, 50, 40], v),
      filter2_mod_depth: at([2, 3, 2.5], v),
    }),
  },
  {
    noun: 'Sing',
    kind: 'resonant',
    character: 'singing',
    genre: ['experimental', 'acid house', 'industrial', 'ambient'],
    macros: [CUTOFF, RES, RATE, MIX],
    words: [
      'Whistle Tone',
      'Siren',
      'Ring',
      'Laser',
      'Moan',
      'Cry',
      'Whine',
      'Howl',
      'Hum',
      'Chime',
      'Glide',
      'Sweep Tone',
      'Beam',
      'Kettle',
      'Call',
      'Choir Tone',
    ],
    set: (v) => ({
      ...at([LP, BP], v),
      mod_source: at([0, 0, 1, 3], v),
      lfo_rate: at([0.05, 0.1, 0.3, 1.5], v),
      grid: 1,
      smoothing: 300,
      filter1_mod_depth: at([1, 2, 0.5, 1.5], v),
      cutoff: spaced(180, 2400, (v * 7) % 16),
      resonance: at([88, 92, 95, 85], v),
      mix: at([60, 80, 100], v),
    }),
  },
];

/** What each preset is for, turned with the setting. */
const SOURCES = ['drums', 'drum bus', 'synth', 'bass', 'keys', 'guitar', 'vocal', 'loop'];

/** Every job at its sixteen settings, the styles turned through them. */
function composed() {
  const presets = [];
  JOBS.forEach((job, j) => {
    for (let v = 0; v < 16; v += 1) {
      const [style, styled] = STYLES[(j * 5 + v) % STYLES.length];
      presets.push(
        row(
          `${style} ${job.noun} ${job.words[v]}`,
          [job.kind, SOURCES[(j + v) % SOURCES.length]],
          job.genre[v % job.genre.length],
          job.character,
          job.macros,
          { ...styled, ...job.set(v) },
        ),
      );
    }
  });
  return presets;
}

export default {
  device: 'filter',
  category: 'drums',
  count: 256,
  note: "Wavelyne Filter's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -36, max: 36 },
  presets: composed(),
};

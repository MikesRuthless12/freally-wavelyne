/**
 * ⛔ **Wavelyne Phaser's factory library** — its primary reference's count, 260 (the register's
 * `phasemistress` row, counted from the maker's own archive: 260 presets in ten folders).
 *
 * The library is composed, not typed: every one of the device's sixty-nine circuits (its Style
 * menu: sixteen pedals, six lamp vibes, twelve racks, eight twin chains, ten odd-stage tilts and
 * seventeen modern circuits) is put to **three jobs** a producer has for a phaser, and the
 * `Custom` phaser (its own stage count, 4 to 24) to fifty-three more, written per instrument and
 * genre. The jobs are the families a phaser library is browsed by:
 *
 * - **subtle**: a slow wash, a gentle swirl, a fixed notch that colours without moving;
 * - **vintage**: the classic medium sweep, the lamp's lopsided throb, the driven pedal;
 * - **wide**: the two sides swept against each other, or set apart in frequency;
 * - **rhythmic**: locked to the tempo (the rhythm source), stepped (the step sequencer), or
 *   moved by every hit (the trigger and the envelope sources);
 * - **extreme**: the jet (fast, high intensity, the resonance past unity), the random drift.
 *
 * Each style keeps one word of ours across its three presets (*Hollow Pedal Wash*, *Hollow Pedal
 * Steps*, *Hollow Pedal Jet*), so a style can be found by ear and by name. Every job sets its own
 * centre, spread, feedback and mix as well as its motion, so no two presets differ only in time.
 * Rendered through the stereo phrase (a pad, a pluck and drums).
 *
 * ⚠ Choice controls are set by their index. Style: Custom 0, Pedal 1–16 at 1…16, Vibe 1–6 at
 * 17…22, Rack 1–12 at 23…34, Dual 1–8 at 35…42, Odd 1–10 at 43…52, Modern 1–17 at 53…69. Notch
 * colour, intensity and the polarities: Style 0, then the two settings. Character: Off 0, Clean 1,
 * Low Warm 2, Low Squeeze 3, Smooth 4, Bright Clip 5, Lopsided 6, Pump 7. Mod source: LFO 0,
 * Rhythm 1, Envelope 2, Random 3, Trigger Step 4, ADSR 5, Steps 6, MIDI 7, Drawn 8. LFO shape:
 * Sine 0, Triangle 1, Ramp 2, Square 3. Grid: 1/4 0, 1/8 1, 1/16 2, 1/32 3, 1/8T 4, 1/16T 5.
 * Follower mode: Level 0, Transient 1. Mod phase: Same 0, Inverted 1. LFO range ×1 0, ×10 1.
 */

import { knob, row } from './row.mjs';

const RATE = knob('Rate', 'rate');
const DEPTH = knob('Depth', 'depth');
const CENTRE = knob('Centre', 'centre');
const FEEDBACK = knob('Feedback', 'feedback');
const MIX = knob('Mix', 'mix');
const DRIVE = knob('Drive', 'input_drive');
const SPREAD = knob('Spread', 'spread');
const ENVELOPE = knob('Envelope', 'envelope');
const OFFSET = knob('Stereo Offset', 'frequency_offset');

/** The six circuit families, their first style index, how many, and the noun each preset wears. */
const FAMILIES = [
  { family: 'Pedal', first: 1, count: 16, noun: 'Pedal', kind: 'pedal' },
  { family: 'Vibe', first: 17, count: 6, noun: 'Vibe', kind: 'vibe' },
  { family: 'Rack', first: 23, count: 12, noun: 'Rack', kind: 'rack' },
  { family: 'Dual', first: 35, count: 8, noun: 'Twin', kind: 'dual' },
  { family: 'Odd', first: 43, count: 10, noun: 'Tilt', kind: 'odd-stage' },
  { family: 'Modern', first: 53, count: 17, noun: 'Modern', kind: 'modern' },
];

/** ⛔ One word of ours per style, so its three presets share it (seventeen per family at most). */
const WORDS = {
  Pedal: [
    'Bubble',
    'Hollow',
    'Liquid',
    'Smoky',
    'Rubber',
    'Velvet',
    'Tin',
    'Amber',
    'Copper',
    'Muddy',
    'Glassy',
    'Throaty',
    'Paper',
    'Honey',
    'Rusty',
    'Silver',
  ],
  Vibe: ['Lamp', 'Ember', 'Candle', 'Dusk', 'Warm Glow', 'Lantern'],
  Rack: [
    'Studio',
    'Console',
    'Rail',
    'Steel',
    'Clean Room',
    'Slate',
    'Polished',
    'Graphite',
    'Brushed',
    'Mirror',
    'Ivory',
    'Cobble',
  ],
  Dual: ['Crossing', 'Mirrored', 'Braided', 'Facing', 'Woven', 'Parallel', 'Split', 'Counter'],
  Odd: [
    'Leaning',
    'Sloped',
    'Uneven',
    'Crooked',
    'Lopsided Low',
    'Tipped',
    'Slanted',
    'Skewed',
    'Bent',
    'Listing',
  ],
  Modern: [
    'Laser',
    'Neon',
    'Prism',
    'Vapour',
    'Circuit',
    'Pixel',
    'Opal',
    'Signal',
    'Static',
    'Plasma',
    'Carbon',
    'Hyper',
    'Nova',
    'Vector',
    'Fibre',
    'Ion',
    'Orbit',
  ],
};

/** Centres the jobs rotate through (Hz), so a family's presets do not sit on one band. */
const CENTRES = [320, 520, 780, 1100, 1600, 2400];

/**
 * ⛔ **The jobs** — each a phaser setting for a use, given its circuit's place `k` (which turns
 * the centre and the time so a job's presets differ in more than their circuit). `noun` ends the
 * preset's name; `kind` and `character` describe it; `genre` is the music it suits.
 */
const JOBS = [
  {
    noun: 'Wash',
    kind: 'subtle',
    genre: ['ambient', 'pop', 'chillout'],
    character: 'washing',
    macros: [RATE, DEPTH, MIX],
    set: (k) => ({
      rate: [0.08, 0.12, 0.16, 0.22][k % 4],
      depth: 85,
      centre: CENTRES[k % 6],
      feedback: 35,
      mix: 50,
      lfo_shape: 0,
    }),
  },
  {
    noun: 'Swirl',
    kind: 'vintage',
    genre: ['rock', 'funk', 'soul'],
    character: 'swirling',
    macros: [RATE, FEEDBACK, MIX],
    set: (k) => ({
      rate: [0.45, 0.6, 0.8, 1.1][k % 4],
      depth: 75,
      centre: CENTRES[(k + 2) % 6],
      feedback: 60,
      mix: 50,
      lfo_shape: 1,
    }),
  },
  {
    noun: 'Pulse',
    kind: 'rhythmic',
    genre: ['house', 'electro', 'techno'],
    character: 'pulsing',
    macros: [DEPTH, FEEDBACK, MIX],
    set: (k) => ({
      mod_source: 1,
      grid: [1, 2, 4][k % 3],
      lfo_shape: 1,
      depth: 80,
      centre: CENTRES[(k + 1) % 6],
      feedback: 50,
      mix: 55,
    }),
  },
  {
    noun: 'Steps',
    kind: 'rhythmic',
    genre: ['edm', 'idm', 'synthpop'],
    character: 'stepped',
    macros: [DEPTH, CENTRE, MIX],
    set: (k) => ({
      mod_source: 6,
      grid: 2,
      steps: [8, 16, 6, 12][k % 4],
      step_glide: [0, 25, 50][k % 3],
      depth: 90,
      centre: CENTRES[(k + 3) % 6],
      feedback: 45,
      mix: 55,
    }),
  },
  {
    noun: 'Follow',
    kind: 'envelope',
    genre: ['funk', 'disco', 'r&b'],
    character: 'responsive',
    macros: [ENVELOPE, CENTRE, MIX],
    set: (k) => ({
      depth: 0,
      envelope: [70, -60, 90, -80][k % 4],
      attack: 5,
      release: 180,
      centre: CENTRES[k % 6] * 0.6,
      feedback: 55,
      mix: 50,
    }),
  },
  {
    noun: 'Drift',
    kind: 'extreme',
    genre: ['experimental', 'lo-fi', 'ambient'],
    character: 'wandering',
    macros: [DEPTH, FEEDBACK, MIX],
    set: (k) => ({
      mod_source: 3,
      grid: [0, 1][k % 2],
      smoothing: [250, 600, 1200][k % 3],
      seed: 11 + k,
      depth: 90,
      centre: CENTRES[(k + 4) % 6],
      feedback: 40,
      mix: 50,
    }),
  },
  {
    noun: 'Hits',
    kind: 'rhythmic',
    genre: ['hip-hop', 'breakbeat', 'drum and bass'],
    character: 'jumping',
    macros: [DEPTH, FEEDBACK, MIX],
    set: (k) => ({
      mod_source: 4,
      threshold: -24,
      smoothing: [10, 40, 90][k % 3],
      seed: 29 + k,
      depth: 85,
      centre: CENTRES[(k + 5) % 6],
      feedback: 50,
      mix: 50,
    }),
  },
  {
    noun: 'Bloom',
    kind: 'envelope',
    genre: ['synthwave', 'pop', 'trance'],
    character: 'blooming',
    macros: [DEPTH, CENTRE, MIX],
    set: (k) => ({
      mod_source: 5,
      threshold: -24,
      attack: [20, 60, 150][k % 3],
      decay: [250, 500, 900][k % 3],
      sustain: 30,
      release: 400,
      depth: 80,
      centre: CENTRES[(k + 2) % 6] * 0.7,
      feedback: 55,
      mix: 50,
    }),
  },
  {
    noun: 'Jet',
    kind: 'extreme',
    genre: ['rock', 'psychedelic', 'dubstep'],
    character: 'jet',
    macros: [RATE, FEEDBACK, MIX],
    set: (k) => ({
      rate: [2.5, 3.5, 5, 6.5][k % 4],
      depth: 70,
      centre: CENTRES[(k + 3) % 6],
      feedback: 85,
      intensity: 2,
      mix: 50,
    }),
  },
  {
    noun: 'Burn',
    kind: 'vintage',
    genre: ['garage rock', 'blues', 'stoner rock'],
    character: 'driven',
    macros: [DRIVE, RATE, MIX],
    set: (k) => ({
      rate: [0.3, 0.5, 0.7][k % 3],
      depth: 70,
      centre: CENTRES[(k + 1) % 6],
      feedback: 55,
      input_drive: [9, 12, 15][k % 3],
      character: [2, 3, 5, 6][k % 4],
      mix: 55,
    }),
  },
  {
    noun: 'Spread',
    kind: 'wide',
    genre: ['dream pop', 'shoegaze', 'cinematic'],
    character: 'wide',
    macros: [OFFSET, RATE, MIX],
    set: (k) => ({
      rate: [0.15, 0.25, 0.35][k % 3],
      depth: 80,
      mod_phase: 1,
      frequency_offset: [0.6, 1, 1.4][k % 3],
      centre: CENTRES[(k + 4) % 6],
      feedback: 45,
      mix: 55,
    }),
  },
  {
    noun: 'Notch',
    kind: 'subtle',
    genre: ['mixing', 'indie', 'lo-fi'],
    character: 'static',
    macros: [CENTRE, SPREAD, FEEDBACK],
    set: (k) => ({
      depth: 0,
      centre: CENTRES[(k + 5) % 6],
      spread: [1.5, 2.5, 3.5][k % 3],
      feedback: [-50, 40, 70][k % 3],
      mix: 50,
    }),
  },
];

/** What each job is for, as a source tag, turned by the circuit so a job spans the sources. */
const SOURCES = ['guitar', 'keys', 'synth', 'pad', 'drums', 'bass', 'vocal', 'strings'];

/** The sixty-nine circuits, each put to three jobs, the jobs turned so each is used evenly. */
function styled() {
  const presets = [];
  let position = 0;
  for (const { family, first, count, noun, kind } of FAMILIES) {
    for (let at = 0; at < count; at += 1) {
      const style = first + at;
      const word = WORDS[family][at];
      for (let turn = 0; turn < 3; turn += 1) {
        const job = JOBS[(position + turn * 4) % JOBS.length];
        // ⚠ Turned once more each time the jobs come round, so two circuits twelve apart (the
        // same job) never share a centre and a time as well.
        const k = position + Math.floor(position / JOBS.length) + turn;
        const genre = job.genre[(position + turn) % job.genre.length];
        presets.push(
          row(
            `${word} ${noun} ${job.noun}`,
            [job.kind, kind, SOURCES[(position + turn * 3) % SOURCES.length]],
            genre,
            job.character,
            job.macros,
            { style, ...job.set(k) },
          ),
        );
      }
      position += 1;
    }
  }
  return presets;
}

/** The `Custom` phaser's own stage count (4–24) and its old law, per instrument and genre. */
const C = (name, kind, genre, character, macros, set) =>
  row(name, ['custom', ...kind], genre, character, macros, { style: 0, ...set });

const CUSTOM = [
  // Guitar
  C('Funk Guitar Four Stage', ['vintage', 'guitar'], 'funk', 'chewy', [RATE, FEEDBACK, MIX], {
    stages: 4,
    rate: 0.7,
    depth: 80,
    centre: 700,
    feedback: 55,
    mix: 50,
  }),
  C('Clean Guitar Slow Six', ['subtle', 'guitar'], 'indie', 'gentle', [RATE, DEPTH, MIX], {
    stages: 6,
    rate: 0.2,
    depth: 70,
    centre: 900,
    feedback: 30,
    mix: 45,
  }),
  C('Lead Guitar Twelve', ['vintage', 'guitar'], 'rock', 'vocal', [RATE, FEEDBACK, MIX], {
    stages: 12,
    rate: 0.5,
    depth: 75,
    centre: 1200,
    feedback: 65,
    mix: 50,
  }),
  C(
    'Rhythm Guitar Quarter Lock',
    ['rhythmic', 'guitar'],
    'pop rock',
    'locked',
    [DEPTH, FEEDBACK, MIX],
    { stages: 8, mod_source: 1, grid: 0, depth: 85, centre: 800, feedback: 50, mix: 50 },
  ),
  C('Acoustic Strum Air', ['subtle', 'acoustic guitar'], 'folk', 'airy', [RATE, DEPTH, MIX], {
    stages: 4,
    rate: 0.25,
    depth: 60,
    centre: 2600,
    spread: 2,
    feedback: 20,
    mix: 35,
  }),
  C(
    'Fuzz Guitar Sixteen Stage',
    ['extreme', 'guitar'],
    'stoner rock',
    'thick',
    [RATE, FEEDBACK, MIX],
    { stages: 16, rate: 0.35, depth: 85, centre: 600, feedback: 75, mix: 55 },
  ),
  C('Surf Guitar Fast Ripple', ['extreme', 'guitar'], 'surf', 'rippling', [RATE, DEPTH, MIX], {
    stages: 6,
    rate: 4.5,
    depth: 50,
    centre: 1500,
    feedback: 40,
    mix: 50,
  }),
  C(
    'Slide Guitar Envelope',
    ['envelope', 'guitar'],
    'blues',
    'expressive',
    [ENVELOPE, CENTRE, MIX],
    { stages: 8, depth: 0, envelope: 85, centre: 500, feedback: 60, mix: 50 },
  ),
  // Keys
  C(
    'Electric Piano Classic Phase',
    ['vintage', 'electric piano'],
    'soul',
    'classic',
    [RATE, FEEDBACK, MIX],
    { stages: 4, rate: 0.55, depth: 70, centre: 650, feedback: 45, mix: 50 },
  ),
  C(
    'Electric Piano Slow Bloom',
    ['subtle', 'electric piano'],
    'neo-soul',
    'lush',
    [RATE, DEPTH, MIX],
    { stages: 6, rate: 0.15, depth: 85, centre: 900, feedback: 40, mix: 50 },
  ),
  C('Organ Wide Twelve', ['wide', 'organ'], 'gospel', 'wide', [RATE, OFFSET, MIX], {
    stages: 12,
    rate: 0.4,
    depth: 70,
    centre: 1000,
    mod_phase: 1,
    frequency_offset: 0.8,
    feedback: 45,
    mix: 50,
  }),
  C('Keys Funk Follow', ['envelope', 'keys'], 'funk', 'snappy', [ENVELOPE, CENTRE, MIX], {
    stages: 8,
    depth: 0,
    envelope: 75,
    follower_mode: 1,
    centre: 900,
    feedback: 60,
    mix: 50,
  }),
  C('Piano Gentle Shade', ['subtle', 'piano'], 'pop', 'soft', [RATE, DEPTH, MIX], {
    stages: 4,
    rate: 0.1,
    depth: 55,
    centre: 1800,
    spread: 2,
    feedback: 20,
    mix: 35,
  }),
  C('String Machine Eight', ['vintage', 'strings'], 'disco', 'lush', [RATE, FEEDBACK, MIX], {
    stages: 8,
    rate: 0.3,
    depth: 80,
    centre: 1100,
    feedback: 50,
    mix: 55,
  }),
  C('Funky Keys Quack', ['envelope', 'keys'], 'funk', 'quacking', [ENVELOPE, FEEDBACK, MIX], {
    stages: 6,
    depth: 0,
    envelope: -70,
    centre: 1600,
    feedback: 65,
    mix: 55,
  }),
  // Synth
  C('Pad Glacier Twenty Four', ['subtle', 'pad'], 'ambient', 'glacial', [RATE, DEPTH, MIX], {
    stages: 24,
    rate: 0.05,
    depth: 90,
    centre: 700,
    spread: 4,
    feedback: 50,
    mix: 55,
  }),
  C('Pad Breathing Sixteen', ['subtle', 'pad'], 'cinematic', 'breathing', [RATE, DEPTH, MIX], {
    stages: 16,
    rate: 0.12,
    depth: 80,
    centre: 1300,
    spread: 3,
    feedback: 40,
    mix: 50,
  }),
  C('Synth Lead Sweep', ['vintage', 'synth lead'], 'synthwave', 'sweeping', [RATE, FEEDBACK, MIX], {
    stages: 10,
    rate: 0.9,
    depth: 75,
    centre: 1500,
    feedback: 60,
    mix: 50,
  }),
  C('Saw Stack Sixteenth Gate', ['rhythmic', 'synth'], 'trance', 'gated', [DEPTH, FEEDBACK, MIX], {
    stages: 12,
    mod_source: 1,
    grid: 2,
    lfo_shape: 3,
    depth: 80,
    centre: 1400,
    feedback: 55,
    mix: 55,
  }),
  C('Bass Synth Low Phase', ['vintage', 'bass'], 'electro', 'deep', [RATE, CENTRE, MIX], {
    stages: 6,
    rate: 0.35,
    depth: 70,
    centre: 260,
    spread: 2,
    feedback: 45,
    mix: 45,
  }),
  C('Acid Line Steps', ['rhythmic', 'synth'], 'acid house', 'squelchy', [DEPTH, CENTRE, MIX], {
    stages: 8,
    mod_source: 6,
    grid: 2,
    steps: 16,
    depth: 90,
    centre: 900,
    feedback: 70,
    mix: 55,
  }),
  C('Arp Triplet Lock', ['rhythmic', 'synth'], 'synthpop', 'bouncing', [DEPTH, FEEDBACK, MIX], {
    stages: 8,
    mod_source: 1,
    grid: 4,
    depth: 80,
    centre: 1200,
    feedback: 50,
    mix: 50,
  }),
  C('Pluck Square Chop', ['rhythmic', 'pluck'], 'future bass', 'choppy', [DEPTH, CENTRE, MIX], {
    stages: 6,
    mod_source: 1,
    grid: 1,
    lfo_shape: 3,
    depth: 85,
    centre: 1700,
    feedback: 45,
    mix: 55,
  }),
  C(
    'Drone Hundred Hertz Sweep',
    ['extreme', 'drone'],
    'drone',
    'droning',
    [RATE, CENTRE, FEEDBACK],
    { stages: 20, rate: 0.03, depth: 95, centre: 200, spread: 5, feedback: 70, mix: 55 },
  ),
  // Drums
  C('Drum Bus Jet', ['extreme', 'drums'], 'rock', 'jet', [RATE, FEEDBACK, MIX], {
    stages: 12,
    rate: 0.25,
    depth: 90,
    centre: 1500,
    feedback: 80,
    mix: 50,
  }),
  C('Hi-Hat Shimmer Phase', ['subtle', 'hats'], 'house', 'shimmering', [RATE, CENTRE, MIX], {
    stages: 8,
    rate: 0.6,
    depth: 60,
    centre: 4500,
    spread: 1.5,
    feedback: 40,
    mix: 45,
  }),
  C('Breakbeat Bar Sweep', ['rhythmic', 'drums'], 'breakbeat', 'sweeping', [DEPTH, FEEDBACK, MIX], {
    stages: 10,
    mod_source: 1,
    grid: 0,
    bars: 2,
    lfo_shape: 2,
    depth: 90,
    centre: 1100,
    feedback: 60,
    mix: 55,
  }),
  C('Snare Trigger Flicks', ['rhythmic', 'snare'], 'trap', 'flicking', [DEPTH, FEEDBACK, MIX], {
    stages: 8,
    mod_source: 4,
    threshold: -20,
    depth: 90,
    centre: 1700,
    feedback: 55,
    mix: 50,
  }),
  C('Kick Ducked Phase', ['envelope', 'drums'], 'techno', 'ducking', [ENVELOPE, CENTRE, MIX], {
    stages: 6,
    depth: 0,
    envelope: -90,
    follower_mode: 1,
    centre: 2000,
    feedback: 45,
    mix: 50,
  }),
  C('Drum Room Swirl', ['vintage', 'drums'], 'indie', 'roomy', [RATE, DEPTH, MIX], {
    stages: 4,
    rate: 0.4,
    depth: 70,
    centre: 900,
    feedback: 35,
    mix: 40,
  }),
  C(
    'Percussion Random Shift',
    ['extreme', 'percussion'],
    'idm',
    'shifting',
    [DEPTH, FEEDBACK, MIX],
    {
      stages: 8,
      mod_source: 3,
      grid: 2,
      smoothing: 30,
      seed: 7,
      depth: 90,
      centre: 1300,
      feedback: 50,
      mix: 50,
    },
  ),
  C('Tops ADSR Sweep', ['envelope', 'hats'], 'drum and bass', 'swooping', [DEPTH, CENTRE, MIX], {
    stages: 12,
    mod_source: 5,
    threshold: -26,
    attack: 40,
    decay: 300,
    sustain: 20,
    release: 300,
    depth: 90,
    centre: 2400,
    feedback: 50,
    mix: 55,
  }),
  // Vocal
  C('Vocal Subtle Motion', ['subtle', 'vocal'], 'pop', 'moving', [RATE, DEPTH, MIX], {
    stages: 4,
    rate: 0.3,
    depth: 50,
    centre: 1500,
    spread: 2,
    feedback: 20,
    mix: 30,
  }),
  C(
    'Vocal Psychedelic Twelve',
    ['extreme', 'vocal'],
    'psychedelic',
    'trippy',
    [RATE, FEEDBACK, MIX],
    { stages: 12, rate: 0.7, depth: 85, centre: 1000, feedback: 70, mix: 55 },
  ),
  C('Backing Vocal Wide', ['wide', 'backing vocals'], 'r&b', 'wide', [RATE, OFFSET, MIX], {
    stages: 6,
    rate: 0.2,
    depth: 70,
    centre: 1300,
    mod_phase: 1,
    frequency_offset: 1,
    feedback: 30,
    mix: 45,
  }),
  C('Robot Vocal Comb', ['extreme', 'vocal'], 'electro', 'robotic', [CENTRE, FEEDBACK, MIX], {
    stages: 18,
    depth: 0,
    centre: 1100,
    spread: 1,
    feedback: 85,
    mix: 55,
  }),
  // Genres and bus
  C('Dub Delay Feed Phase', ['vintage', 'fx'], 'dub', 'dubby', [RATE, FEEDBACK, MIX], {
    stages: 8,
    rate: 0.12,
    depth: 90,
    centre: 600,
    feedback: 70,
    mix: 55,
  }),
  C('Disco Strings Lift', ['vintage', 'strings'], 'disco', 'lifting', [RATE, DEPTH, MIX], {
    stages: 6,
    rate: 0.25,
    depth: 80,
    centre: 1400,
    feedback: 40,
    mix: 50,
  }),
  C('Lo-Fi Tape Phase', ['subtle', 'keys'], 'lo-fi', 'dusty', [RATE, DRIVE, MIX], {
    stages: 4,
    rate: 0.18,
    depth: 65,
    centre: 800,
    feedback: 30,
    input_drive: 6,
    character: 2,
    mix: 45,
  }),
  C('Shoegaze Wall', ['wide', 'guitar'], 'shoegaze', 'immense', [RATE, FEEDBACK, MIX], {
    stages: 20,
    rate: 0.08,
    depth: 95,
    centre: 900,
    spread: 4.5,
    mod_phase: 1,
    feedback: 65,
    mix: 60,
  }),
  C('Trap Hats Triplet', ['rhythmic', 'hats'], 'trap', 'rolling', [DEPTH, CENTRE, MIX], {
    stages: 6,
    mod_source: 1,
    grid: 5,
    depth: 75,
    centre: 3800,
    feedback: 40,
    mix: 50,
  }),
  C('Garage Swing Lock', ['rhythmic', 'drums'], 'uk garage', 'swung', [DEPTH, FEEDBACK, MIX], {
    stages: 8,
    mod_source: 1,
    grid: 2,
    swing: 40,
    depth: 80,
    centre: 1200,
    feedback: 50,
    mix: 50,
  }),
  C('Dubstep Growl Phase', ['extreme', 'bass'], 'dubstep', 'growling', [CENTRE, FEEDBACK, MIX], {
    stages: 14,
    mod_source: 1,
    grid: 1,
    lfo_shape: 2,
    depth: 90,
    centre: 500,
    feedback: 80,
    input_drive: 8,
    character: 3,
    mix: 60,
  }),
  C('Chillwave Sway', ['subtle', 'synth'], 'chillwave', 'swaying', [RATE, DEPTH, MIX], {
    stages: 8,
    rate: 0.14,
    depth: 75,
    centre: 1000,
    feedback: 35,
    mix: 50,
  }),
  C('Synthpop Bright Twelve', ['vintage', 'synth'], 'synthpop', 'bright', [RATE, CENTRE, MIX], {
    stages: 12,
    rate: 0.45,
    depth: 70,
    centre: 2600,
    feedback: 45,
    mix: 50,
  }),
  C('Ambient Glass Notches', ['subtle', 'pad'], 'ambient', 'glassy', [CENTRE, SPREAD, MIX], {
    stages: 16,
    depth: 0,
    centre: 1800,
    spread: 3,
    feedback: 55,
    mix: 50,
  }),
  C('Hip-Hop Loop Dust', ['vintage', 'drums'], 'boom bap', 'dusty', [RATE, DRIVE, MIX], {
    stages: 6,
    rate: 0.3,
    depth: 75,
    centre: 700,
    feedback: 45,
    input_drive: 10,
    character: 6,
    mix: 50,
  }),
  C(
    'Industrial Pump Phase',
    ['extreme', 'drums'],
    'industrial',
    'pumping',
    [DRIVE, FEEDBACK, MIX],
    {
      stages: 10,
      mod_source: 1,
      grid: 0,
      depth: 80,
      centre: 800,
      feedback: 70,
      input_drive: 14,
      character: 7,
      mix: 55,
    },
  ),
  C(
    'Psych Rock Slow Twenty',
    ['vintage', 'guitar'],
    'psychedelic',
    'swirling',
    [RATE, FEEDBACK, MIX],
    { stages: 20, rate: 0.2, depth: 85, centre: 800, spread: 3.5, feedback: 60, mix: 55 },
  ),
  C('Jazz Organ Gentle', ['subtle', 'organ'], 'jazz', 'gentle', [RATE, DEPTH, MIX], {
    stages: 4,
    rate: 0.35,
    depth: 55,
    centre: 1100,
    feedback: 25,
    mix: 40,
  }),
  C('Reggae Skank Phase', ['rhythmic', 'guitar'], 'reggae', 'skanking', [DEPTH, CENTRE, MIX], {
    stages: 6,
    mod_source: 1,
    grid: 1,
    depth: 70,
    centre: 1300,
    feedback: 40,
    mix: 50,
  }),
  C('Stereo Bus Slow Width', ['wide', 'bus'], 'mixing', 'wide', [RATE, OFFSET, MIX], {
    stages: 4,
    rate: 0.1,
    depth: 60,
    mod_phase: 1,
    frequency_offset: 0.5,
    centre: 1200,
    feedback: 20,
    mix: 35,
  }),
  C(
    'Negative Resonance Hollow',
    ['extreme', 'synth'],
    'experimental',
    'hollow',
    [RATE, FEEDBACK, MIX],
    { stages: 10, rate: 0.5, depth: 80, centre: 900, feedback: -75, mix: 55 },
  ),
];

export default {
  device: 'phaser',
  category: 'stereo',
  count: 260,
  note: "Wavelyne Phaser's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: [...styled(), ...CUSTOM],
};

/**
 * ⛔ **Wavelyne Flanger's factory library** — its primary reference's count, 110 (the register's
 * `spacemod` row, primary for this device; **provisional**: a third party's tally of the
 * reference's installer, until the owner counts its browser).
 *
 * Composed like the phaser's: each of the device's nine modes (the sweep it always had, the five
 * endless barber-pole ramps, the two random walks through zero, the wide triangle) is put to ten
 * jobs, and twenty more are written per instrument and genre. The jobs are the families a flanger
 * library is browsed by: **subtle** (a slow sweep, a thickener), **vintage** (the tape flange
 * through zero), **wide** (the two sides apart), **extreme** (the jet, the hollow negative
 * flange, the metallic comb held still), **rhythmic** (locked to the tempo) and **envelope**
 * (moved by the input's level). Every job sets its own delay, depth, feedback and mix as well as
 * its motion. Rendered through the stereo phrase (a pad, a pluck and drums).
 *
 * ⚠ No output control: the mix is a crossfade, so each job's mix and feedback are set for the
 * gate's window, and the table names no level.
 *
 * ⚠ Choice controls are set by their index. Mode: Sweep 0, Barber Pole 1, Barber Steps 2, Barber
 * Split 3, Barber Split Steps 4, Barber Eight 5, Random Zero 6, Random Zero Inverted 7, Triangle
 * Wide 8. Through zero Off 0, On 1. Sync: Free 0, 1/16 1, 1/8T 2, 1/8 3, 1/4T 4, 1/4 5, 1/2 6,
 * 1 bar 7. Direction Up 0, Down 1.
 */

import { knob, row } from './row.mjs';

const RATE = knob('Rate', 'rate');
const DEPTH = knob('Depth', 'depth');
const DELAY = knob('Delay', 'delay');
const FEEDBACK = knob('Feedback', 'feedback');
const MIX = knob('Mix', 'mix');
const MANUAL = knob('Manual', 'manual');
const WIDTH = knob('Stereo Offset', 'stereo_offset');
const ENVELOPE = knob('Envelope', 'envelope');

/** The nine modes, each with the word its presets wear. */
const MODES = [
  { mode: 0, word: 'Classic', kind: 'sweep' },
  { mode: 1, word: 'Endless', kind: 'barber pole' },
  { mode: 2, word: 'Staircase', kind: 'barber pole' },
  { mode: 3, word: 'Split Pole', kind: 'barber pole' },
  { mode: 4, word: 'Split Staircase', kind: 'barber pole' },
  { mode: 5, word: 'Smooth Pole', kind: 'barber pole' },
  { mode: 6, word: 'Wander', kind: 'random' },
  { mode: 7, word: 'Hollow Wander', kind: 'random' },
  { mode: 8, word: 'Wide Triangle', kind: 'triangle' },
];

/** ⛔ The jobs, given the mode's place `k` (which turns the times and the colour). */
const JOBS = [
  {
    noun: 'Drift',
    family: 'subtle',
    genre: ['ambient', 'pop', 'chillout'],
    character: 'gentle',
    macros: [RATE, DEPTH, MIX],
    set: (k) => ({
      rate: [0.08, 0.12, 0.18][k % 3],
      depth: 55,
      delay: [3, 4, 6][k % 3],
      feedback: 25,
      mix: 40,
    }),
  },
  {
    noun: 'Jet',
    family: 'extreme',
    genre: ['rock', 'psychedelic', 'drum and bass'],
    character: 'jet',
    macros: [RATE, FEEDBACK, MIX],
    set: (k) => ({
      rate: [0.12, 0.2, 0.3][k % 3],
      depth: 90,
      delay: [2, 3, 1.5][k % 3],
      feedback: [80, 88, 75][k % 3],
      mix: 50,
    }),
  },
  {
    noun: 'Quarters',
    family: 'rhythmic',
    genre: ['house', 'techno', 'electro'],
    character: 'locked',
    macros: [DEPTH, FEEDBACK, MIX],
    set: (k) => ({
      sync: [5, 4, 6][k % 3],
      depth: 75,
      delay: [4, 2.5, 5][k % 3],
      feedback: 55,
      mix: 50,
    }),
  },
  {
    noun: 'Bars',
    family: 'rhythmic',
    genre: ['trance', 'edm', 'progressive house'],
    character: 'building',
    macros: [DEPTH, FEEDBACK, MIX],
    set: (k) => ({
      sync: 7,
      depth: 90,
      delay: [6, 8, 3.5][k % 3],
      feedback: [60, 70, 50][k % 3],
      mix: 38,
    }),
  },
  {
    noun: 'Hollow',
    family: 'extreme',
    genre: ['industrial', 'experimental', 'dubstep'],
    character: 'hollow',
    macros: [RATE, FEEDBACK, MIX],
    set: (k) => ({
      rate: [0.25, 0.4, 0.15][k % 3],
      depth: 80,
      delay: [2.5, 4, 1.8][k % 3],
      feedback: [-70, -82, -60][k % 3],
      mix: 50,
    }),
  },
  {
    noun: 'Wide',
    family: 'wide',
    genre: ['dream pop', 'shoegaze', 'cinematic'],
    character: 'wide',
    macros: [WIDTH, RATE, MIX],
    set: (k) => ({
      rate: [0.1, 0.16, 0.22][k % 3],
      depth: 70,
      delay: [5, 7, 4][k % 3],
      feedback: 45,
      stereo_offset: 180,
      mix: 36,
    }),
  },
  {
    noun: 'Comb',
    family: 'extreme',
    genre: ['electronic', 'idm', 'sound design'],
    character: 'metallic',
    macros: [MANUAL, FEEDBACK, MIX],
    set: (k) => ({
      depth: 0,
      rate: 0.01,
      manual: [0.4, 0.8, 1.4][k % 3],
      delay: [1, 2.5, 6][k % 3],
      feedback: [85, -85, 80][k % 3],
      mix: 50,
    }),
  },
  {
    noun: 'Follow',
    family: 'envelope',
    genre: ['funk', 'breakbeat', 'garage rock'],
    character: 'responsive',
    macros: [ENVELOPE, FEEDBACK, MIX],
    set: (k) => ({
      rate: 0.05,
      depth: 30,
      envelope: [1.2, 1.6, 0.8][k % 3],
      delay: [3, 2, 5][k % 3],
      feedback: 50,
      mix: 50,
    }),
  },
  {
    noun: 'Tape',
    family: 'vintage',
    genre: ['sixties rock', 'soul', 'psychedelic'],
    character: 'tape',
    macros: [RATE, DEPTH, MIX],
    set: (k) => ({
      through_zero: 1,
      rate: [0.06, 0.09, 0.14][k % 3],
      depth: 95,
      delay: [1.2, 0.8, 1.6][k % 3],
      feedback: 10,
      mix: 50,
    }),
  },
  {
    noun: 'Thick',
    family: 'subtle',
    genre: ['synthwave', 'indie', 'r&b'],
    character: 'thick',
    macros: [RATE, DELAY, MIX],
    set: (k) => ({
      through_zero: 0,
      rate: [0.5, 0.7, 0.9][k % 3],
      depth: 35,
      delay: [10, 14, 18][k % 3],
      feedback: 25,
      low_cut: 60,
      mix: 27,
    }),
  },
];

/**
 * ⚠ **The barber poles' own two jobs.** A comb held still (depth 0) is the same on every pole —
 * there is nothing left to ramp — so the five poles take a slow endless climb in its place.
 */
const CLIMB = {
  noun: 'Climb',
  family: 'extreme',
  genre: ['edm', 'cinematic', 'trance'],
  character: 'endless',
  macros: [RATE, FEEDBACK, MIX],
  set: (k) => ({
    rate: [0.04, 0.06, 0.09][k % 3],
    depth: 100,
    delay: [5, 7, 9][k % 3],
    feedback: 75,
    mix: 35,
  }),
};

/** ⚠ … and a fast spin in place of the thickener, which a pole's ramp blurs into one sound. */
const RUSH = {
  noun: 'Rush',
  family: 'extreme',
  genre: ['electronic', 'psychedelic', 'drum and bass'],
  character: 'spinning',
  macros: [RATE, FEEDBACK, MIX],
  set: (k) => ({
    rate: [1.2, 2, 3][k % 3],
    depth: 60,
    delay: [2, 3, 4][k % 3],
    feedback: 65,
    mix: 40,
  }),
};

/** What each preset is for, turned so a job spans the sources. */
const SOURCES = ['guitar', 'synth', 'drums', 'pad', 'keys', 'bass', 'vocal'];

/** The nine modes, each at all ten jobs. */
function moded() {
  const presets = [];
  MODES.forEach(({ mode, word, kind }, at) => {
    JOBS.forEach((given, j) => {
      const pole = mode >= 1 && mode <= 5;
      // ⚠ The eight-tap pole is so smooth that its timed jobs (the drift, the bars, the quarters,
      // the spin) are one sound: it keeps the drift, and the other three places go to written
      // presets below.
      if (mode === 5 && ['Bars', 'Quarters', 'Thick'].includes(given.noun)) return;
      const job = !pole ? given : ({ Comb: CLIMB, Thick: RUSH }[given.noun] ?? given);
      const k = at + j;
      const set = { mode, ...job.set(k) };
      // ⚠ The inverted walk subtracts its copies: against the dry it cancels whatever the mix, so
      // it is heard alone (its own difference is the sound), its feedback held back a little.
      // The poles' crossfaded taps cancel a little deeper than one swept tap, so a little less mix.
      if (mode === 7) {
        set.mix = 100;
        set.feedback = Math.round(set.feedback * 0.75);
      } else if (pole) set.mix = Math.round(set.mix * 0.72);
      // ⚠ The eight-tap pole is the smoothest, so its jobs would blur into one another: it takes
      // the other sign of resonance, its own colour.
      if (mode === 5) set.feedback = -set.feedback;
      // ⚠ The barber poles run up or down: alternated, so a mode's presets go both ways.
      if (pole) set.direction = (at + j) % 2;
      // ⚠ The random walks draw from a seed of their own per preset.
      if (mode === 6 || mode === 7) set.seed = 101 + at * 10 + j;
      presets.push(
        row(
          `${word} ${job.noun}`,
          [job.family, kind, SOURCES[(at + j) % SOURCES.length]],
          job.genre[(at + j) % job.genre.length],
          job.character,
          job.macros,
          set,
        ),
      );
    });
  });
  return presets;
}

/** Twenty written per instrument and genre. */
const WRITTEN = [
  row(
    'Rock Guitar Classic Flange',
    ['vintage', 'sweep', 'guitar'],
    'rock',
    'classic',
    [RATE, FEEDBACK, MIX],
    { mode: 0, rate: 0.3, depth: 70, delay: 3, feedback: 60, mix: 50 },
  ),
  row(
    'Clean Guitar Shimmer Flange',
    ['subtle', 'sweep', 'guitar'],
    'indie',
    'shimmering',
    [RATE, DEPTH, MIX],
    { mode: 0, rate: 0.6, depth: 40, delay: 2, feedback: 45, low_cut: 100, mix: 26 },
  ),
  row(
    'Funk Guitar Envelope Flange',
    ['envelope', 'sweep', 'guitar'],
    'funk',
    'snappy',
    [ENVELOPE, FEEDBACK, MIX],
    { mode: 0, rate: 0.05, depth: 20, envelope: 1.8, delay: 1.5, feedback: 65, mix: 50 },
  ),
  row(
    'Drum Bus Through Zero',
    ['vintage', 'sweep', 'drums'],
    'breakbeat',
    'swooshing',
    [RATE, DEPTH, MIX],
    { mode: 0, through_zero: 1, rate: 0.12, depth: 100, delay: 1, feedback: 0, mix: 50 },
  ),
  row('Hi-Hat Jet Air', ['extreme', 'sweep', 'hats'], 'house', 'airy', [RATE, FEEDBACK, MIX], {
    mode: 0,
    rate: 0.2,
    depth: 80,
    delay: 1,
    feedback: 85,
    low_cut: 500,
    mix: 26,
  }),
  row(
    'Snare Flam Comb',
    ['extreme', 'sweep', 'snare'],
    'trap',
    'metallic',
    [MANUAL, FEEDBACK, MIX],
    { mode: 0, depth: 0, rate: 0.01, manual: 1, delay: 4, feedback: 70, mix: 45 },
  ),
  row('Bass Safe Flange', ['subtle', 'sweep', 'bass'], 'funk', 'focused', [RATE, DEPTH, MIX], {
    mode: 0,
    rate: 0.25,
    depth: 60,
    delay: 2,
    feedback: 55,
    low_cut: 120,
    mix: 30,
  }),
  row(
    'Synth Pad Endless Rise',
    ['wide', 'barber pole', 'pad'],
    'ambient',
    'rising',
    [RATE, FEEDBACK, MIX],
    {
      mode: 5,
      direction: 0,
      rate: 0.05,
      depth: 80,
      delay: 6,
      feedback: 65,
      stereo_offset: 150,
      mix: 32,
    },
  ),
  row(
    'Riser Endless Climb',
    ['extreme', 'barber pole', 'fx'],
    'edm',
    'climbing',
    [RATE, FEEDBACK, MIX],
    { mode: 1, direction: 0, rate: 0.25, depth: 100, delay: 4, feedback: 80, mix: 55 },
  ),
  row(
    'Downlifter Endless Fall',
    ['extreme', 'barber pole', 'fx'],
    'edm',
    'falling',
    [RATE, FEEDBACK, MIX],
    { mode: 1, direction: 1, rate: 0.3, depth: 100, delay: 5, feedback: 75, mix: 55 },
  ),
  row('Vocal Thin Flange', ['subtle', 'sweep', 'vocal'], 'pop', 'airy', [RATE, DEPTH, MIX], {
    mode: 0,
    rate: 0.15,
    depth: 45,
    delay: 2.5,
    feedback: 30,
    low_cut: 150,
    mix: 25,
  }),
  row(
    'Psychedelic Vocal Tape',
    ['vintage', 'sweep', 'vocal'],
    'psychedelic',
    'trippy',
    [RATE, DEPTH, MIX],
    { mode: 0, through_zero: 1, rate: 0.07, depth: 100, delay: 1.5, feedback: 30, mix: 50 },
  ),
  row(
    'Electric Piano Wide Flange',
    ['wide', 'triangle', 'electric piano'],
    'neo-soul',
    'wide',
    [RATE, WIDTH, MIX],
    { mode: 8, rate: 0.2, depth: 60, delay: 4, feedback: 35, mix: 45 },
  ),
  row(
    'Arp Eighth Flange',
    ['rhythmic', 'sweep', 'synth'],
    'synthpop',
    'bouncing',
    [DEPTH, FEEDBACK, MIX],
    { mode: 0, sync: 3, depth: 70, delay: 3, feedback: 50, mix: 50 },
  ),
  row(
    'Dubstep Growl Flange',
    ['extreme', 'sweep', 'bass'],
    'dubstep',
    'growling',
    [FEEDBACK, DEPTH, MIX],
    { mode: 0, sync: 1, depth: 90, delay: 1.2, feedback: -88, mix: 55 },
  ),
  row(
    'Lo-Fi Wander Keys',
    ['vintage', 'random', 'keys'],
    'lo-fi',
    'wobbly',
    [DEPTH, FEEDBACK, MIX],
    { mode: 6, seed: 9001, rate: 0.3, depth: 60, delay: 3, feedback: 20, mix: 45 },
  ),
  row(
    'Stair Steps Riser Snare',
    ['rhythmic', 'barber pole', 'snare'],
    'trance',
    'stepping',
    [RATE, FEEDBACK, MIX],
    { mode: 2, direction: 0, sync: 5, depth: 90, delay: 3, feedback: 60, mix: 50 },
  ),
  row(
    'Space Rock Wide Jet',
    ['wide', 'triangle', 'guitar'],
    'space rock',
    'soaring',
    [RATE, FEEDBACK, MIX],
    { mode: 8, rate: 0.1, depth: 90, delay: 3, feedback: 80, mix: 50 },
  ),
  row(
    'Orchestral Air Flange',
    ['subtle', 'sweep', 'strings'],
    'cinematic',
    'airy',
    [RATE, DEPTH, MIX],
    { mode: 0, rate: 0.05, depth: 50, delay: 8, feedback: 20, mix: 30 },
  ),
  row(
    'Jangle Guitar Sparkle',
    ['subtle', 'sweep', 'guitar'],
    'jangle pop',
    'sparkling',
    [RATE, DEPTH, MIX],
    {
      mode: 0,
      through_zero: 0,
      rate: 0.9,
      depth: 30,
      delay: 0.6,
      feedback: 65,
      low_cut: 150,
      mix: 26,
    },
  ),
  row(
    'Drum Loop Triangle Swoosh',
    ['wide', 'triangle', 'drums'],
    'big beat',
    'swooshing',
    [RATE, FEEDBACK, MIX],
    { mode: 8, sync: 6, depth: 95, delay: 2, feedback: 65, mix: 45 },
  ),
  row(
    'Breakdown Slow Flange',
    ['extreme', 'sweep', 'drums'],
    'trance',
    'swelling',
    [RATE, FEEDBACK, MIX],
    { mode: 0, sync: 7, depth: 100, delay: 9, feedback: 80, mix: 40 },
  ),
  row(
    'Pre-Delayed Flange Echo',
    ['wide', 'sweep', 'guitar'],
    'dub',
    'echoing',
    [RATE, FEEDBACK, MIX],
    { mode: 0, pre_delay: 120, rate: 0.2, depth: 70, delay: 3, feedback: 55, mix: 38 },
  ),
];

export default {
  device: 'flanger',
  category: 'stereo',
  count: 110,
  note: "Wavelyne Flanger's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (110) is provisional: see the register's spacemod row.",
  level: null,
  presets: [...moded(), ...WRITTEN],
};

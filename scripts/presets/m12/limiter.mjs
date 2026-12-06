/**
 * ⛔ **Wavelyne Limiter's factory library** — 58 presets, the count of its primary reference's
 * (TASK-602's register). Composed by what is being finished: masters on the algorithm that suits
 * them; the multiband mode as a finishing tone (each a different balance the master is limited
 * into); limiting on a single bus or track; deep ceilings.
 *
 * ⚠ **Most of the single-band masters composed for it are not here**: a genre master per genre,
 * each algorithm at its plainest, and the deliverables (true-peak targets, a 16-bit master
 * dithered and shaped). At a few dB of push into a finished mix, an algorithm's, a release's or a
 * dither's difference stays under the preset gate's audible thresholds, so measured they were the
 * same few presets counted many times — and a count is never padded. The multiband tones are
 * where this device's presets differ by what a listener hears.
 *
 * ⚠ **Measured on the master phrase**, a finished mix already at −1 dBFS, and held within 3 LU of
 * it like every library: so a preset's push is its gain into a hot mix (a few dB is already a
 * loud master), and the level match only reins in a preset that leaves the window
 * (`level.window`), never flattens the difference between a gentle master and a loud one.
 */

import { knob, row } from './row.mjs';

const ALGORITHM = {
  clear: 0,
  snap: 1,
  hold: 2,
  crisp: 3,
  balanced: 4,
  dense: 5,
  adaptive: 6,
  glue: 7,
};

const GAIN = knob('Push', 'gain');
const CEILING = knob('Ceiling', 'ceiling');
const RELEASE = knob('Release', 'release');
const ATTACK = knob('Attack', 'attack');
const LINK = knob('Release Link', 'release_link');

/** A limiter setting: the algorithm, the push (dB), the ceiling (dBTP), the release (ms). */
const lim = (algorithm, gain, ceiling, release, extra = {}) => ({
  character: ALGORITHM[algorithm],
  gain,
  ceiling,
  release,
  ...extra,
});
/** The multiband mode: four crossovers, then each band's gain and priority. */
const bands = (crossovers, gains, priorities, extra = {}) => {
  const set = { multiband: 1, ...extra };
  crossovers.forEach((hz, at) => {
    set[`crossover${at + 1}`] = hz;
  });
  gains.forEach((gain, at) => {
    if (gain) set[`band${at + 1}_gain`] = gain;
  });
  priorities.forEach((priority, at) => {
    if (priority) set[`band${at + 1}_priority`] = priority;
  });
  return set;
};

const l = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  // ── Masters by genre ──────────────────────────────────────────────────────────────────────
  l(
    'Pop Master Bright And Loud',
    'mastering',
    'pop',
    'loud',
    [GAIN, RELEASE],
    lim('crisp', 3.5, -1, 80),
  ),
  l(
    'Rock Master Driven',
    'mastering',
    'rock',
    'driven',
    [GAIN, RELEASE],
    lim('dense', 3.5, -0.5, 60),
  ),
  l(
    'Dubstep Master Crush',
    'mastering',
    'dubstep',
    'crushed',
    [GAIN],
    lim('dense', 5, -0.2, 25, {
      lookahead: 0.5,
    }),
  ),
  l(
    'Classical Master Peaks Only',
    'mastering',
    'classical',
    'transparent',
    [CEILING],
    lim('clear', 0.5, -1, 500, {
      lookahead: 5,
    }),
  ),
  l(
    'Cinematic Master Dynamic',
    'mastering',
    'cinematic',
    'dynamic',
    [GAIN],
    lim('adaptive', 1.5, -2, 400),
  ),
  l('Podcast Master Even', 'mastering', 'podcast', 'even', [GAIN], lim('balanced', 3, -2, 150)),
  // ── Each algorithm, plain ─────────────────────────────────────────────────────────────────
  // ── Deliverables ──────────────────────────────────────────────────────────────────────────
  // ── Multiband ─────────────────────────────────────────────────────────────────────────────
  l(
    'Multiband Master Even',
    'multiband',
    'pop',
    'balanced',
    [GAIN, knob('Separation', 'separation')],
    lim('balanced', 3, -1, 100, bands([120, 600, 2_500, 8_000], [], [])),
  ),
  l(
    'Multiband Lows Protected',
    'multiband',
    'hip-hop',
    'deep',
    [GAIN],
    lim('hold', 3.5, -0.5, 120, bands([100, 500, 2_500, 8_000], [], [6, 2])),
  ),
  l(
    'Multiband Vocal Forward',
    'multiband',
    'pop',
    'present',
    [GAIN],
    lim('crisp', 3, -1, 90, bands([150, 800, 3_000, 9_000], [0, 1, 1.5], [0, 3, 4])),
  ),
  l(
    'Multiband Bright Top Tamed',
    'multiband',
    'rock',
    'smooth',
    [GAIN],
    lim(
      'dense',
      3,
      -1,
      70,
      bands([120, 700, 3_500, 9_000], [0, 0, 0, -1.5, -2], [0, 0, 0, -4, -6]),
    ),
  ),
  l(
    'Multiband Wide Separation',
    'multiband',
    'edm',
    'clean',
    [GAIN, knob('Separation', 'separation')],
    lim(
      'dense',
      4,
      -0.5,
      50,
      bands([90, 400, 2_000, 7_000], [], [], {
        separation: 90,
      }),
    ),
  ),
  l(
    'Multiband Low Weight Added',
    'multiband',
    'trap',
    'heavy',
    [GAIN],
    lim('hold', 3, -0.5, 120, bands([80, 400, 2_000, 8_000], [2.5], [4])),
  ),
  l(
    'Multiband Air Lifted',
    'multiband',
    'pop',
    'shiny',
    [GAIN],
    lim('crisp', 2.5, -1, 80, bands([120, 600, 3_000, 10_000], [0, 0, 0, 1, 2.5], [0, 0, 0, 0, 3])),
  ),
  l(
    'Multiband Mud Held Down',
    'multiband',
    'rock',
    'clean',
    [GAIN],
    lim('balanced', 3, -1, 100, bands([100, 450, 2_500, 8_000], [0, -2], [0, -5])),
  ),
  l(
    'Multiband Gentle Linked',
    'multiband',
    'jazz',
    'natural',
    [GAIN],
    lim(
      'clear',
      1.5,
      -1,
      200,
      bands([120, 600, 2_500, 8_000], [], [], {
        priority_link: 1,
        separation: 20,
      }),
    ),
  ),
  l(
    'Multiband Smile Push',
    'multiband',
    'edm',
    'hyped',
    [GAIN],
    lim(
      'dense',
      3.5,
      -0.5,
      60,
      bands([100, 500, 3_000, 9_000], [2, -1, -1, 1, 2], [3, 0, 0, 0, 3]),
    ),
  ),
  // ── A bus or a track ──────────────────────────────────────────────────────────────────────
  l(
    'Drum Bus Peak Shave',
    'drum bus',
    'rock',
    'punchy',
    [GAIN, ATTACK],
    lim('snap', 3, -2, 40, { attack: 3 }),
  ),
  l('Bass Steady Ceiling', 'bass', 'funk', 'steady', [GAIN], lim('hold', 3, -2, 150)),
  l(
    'Sub Clip Free',
    'sub bass',
    'trap',
    'heavy',
    [GAIN],
    lim('hold', 4, -1, 200, { lookahead: 5 }),
  ),
  l('Guitar Bus Brick', 'guitar bus', 'metal', 'dense', [GAIN], lim('dense', 3.5, -2, 50)),
  l('Stem Safety Net', 'stem', 'any', 'transparent', [CEILING], lim('clear', 0.5, -0.5, 100)),
  l(
    'Unlinked Stereo Peaks',
    'mix bus',
    'any',
    'wide',
    [LINK],
    lim('balanced', 2.5, -1, 100, {
      transient_link: 20,
      release_link: 40,
    }),
  ),
  // ── The multiband mode as a finishing tone; ceilings and pushes ─────────────────────────
  l(
    'Warm Finish',
    'multiband',
    'pop',
    'warm',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('balanced', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [2, 1, 0, -1, -1.5], [])),
  ),
  l(
    'Bright Finish',
    'multiband',
    'pop',
    'bright',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('crisp', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1, 0, 0, 1.5, 3], [])),
  ),
  l(
    'Mid Forward Finish',
    'multiband',
    'rock',
    'forward',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('dense', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 1.5, 2, 0, -1], [])),
  ),
  l(
    'Scooped Finish',
    'multiband',
    'metal',
    'scooped',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('dense', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [2, -2, -1, 1, 2], [])),
  ),
  l(
    'Low Heavy Finish',
    'multiband',
    'trap',
    'heavy',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('hold', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [3.5, 0, 0, 0, 0], [])),
  ),
  l(
    'Lean Lows Finish',
    'multiband',
    'pop',
    'lean',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('clear', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-3, 0, 0, 0, 0], [])),
  ),
  l(
    'Air Only Finish',
    'multiband',
    'pop',
    'open',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('crisp', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 0, 0, 0, 3.5], [])),
  ),
  l(
    'Presence Finish',
    'multiband',
    'rock',
    'present',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('balanced', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 0, 2.5, 0, 0], [])),
  ),
  l(
    'Body Finish',
    'multiband',
    'soul',
    'full',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('glue', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 2.5, 0, 0, 0], [])),
  ),
  l(
    'Dark Smooth Finish',
    'multiband',
    'lo-fi',
    'dark',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('adaptive', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 0, 0, -2, -3.5], [])),
  ),
  l(
    'Low Mid Cleared Finish',
    'multiband',
    'hip-hop',
    'clean',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('balanced', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, -2.5, 0, 0, 0], [])),
  ),
  l(
    'Upper Mid Eased Finish',
    'multiband',
    'rock',
    'smooth',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('adaptive', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 0, -2.5, 0, 0], [])),
  ),
  l(
    'Vocal Clarity Finish',
    'multiband',
    'pop',
    'clear',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('crisp', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1, -1, 2, 1, 0], [])),
  ),
  l(
    'Club Weight Finish',
    'multiband',
    'house',
    'heavy',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('hold', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [3, 1, -1, 0, 1], [])),
  ),
  l(
    'Broadcast Even Finish',
    'multiband',
    'broadcast',
    'even',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('clear', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1, 0, 1, 0, -1], [])),
  ),
  l(
    'Tilt Up Finish',
    'multiband',
    'edm',
    'bright',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('snap', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-2, -1, 0, 1, 2], [])),
  ),
  l(
    'Tilt Down Finish',
    'multiband',
    'soul',
    'warm',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('glue', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [2, 1, 0, -1, -2], [])),
  ),
  l(
    'Hyped Edges Finish',
    'multiband',
    'edm',
    'hyped',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('dense', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [3, 0, -1, 0, 3], [])),
  ),
  l(
    'Narrow Band Finish',
    'multiband',
    'lo-fi',
    'retro',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('glue', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-4, 1, 2, -1, -5], [])),
  ),
  l(
    'Sub Trimmed Finish',
    'multiband',
    'drum and bass',
    'tight',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('snap', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1.5, 0.5, 0, 0, 0.5], [])),
  ),
  l(
    'Dense Low Ceiling Wall',
    'mastering',
    'edm',
    'dense',
    [GAIN, CEILING],
    lim('dense', 3, -3, 40),
  ),
  l(
    'Glue Deep Ceiling Squeeze',
    'effect',
    'lo-fi',
    'squeezed',
    [GAIN, CEILING],
    lim('glue', 3, -4.5, 300),
  ),
  l(
    'Deep Scoop Finish',
    'multiband',
    'dubstep',
    'scooped',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('dense', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [3, -1.5, -1.5, 0, 1], [])),
  ),
  l(
    'Sub Lift Finish',
    'multiband',
    'trap',
    'deep',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('hold', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [2.5, -0.5, 0, 0, -0.5], [])),
  ),
  l(
    'Telephone Band Finish',
    'multiband',
    'lo-fi',
    'retro',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('clear', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-5, 0, 3, 0, -5], [])),
  ),
  l(
    'Gentle Frown Finish',
    'multiband',
    'jazz',
    'mellow',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('adaptive', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1, 0.5, 1, 0.5, -1], [])),
  ),
  l(
    'Kick Space Finish',
    'multiband',
    'house',
    'tight',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('snap', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [1.5, -1, 0, 0.5, 0], [])),
  ),
  l(
    'Vocal Air Finish',
    'multiband',
    'r&b',
    'bright',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('crisp', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, -0.5, 1, 2, 1.5], [])),
  ),
  l(
    'Rumble Out Finish',
    'multiband',
    'any',
    'clean',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('clear', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-4, 0, 0, 0, 0], [])),
  ),
  l(
    'Box Out Finish',
    'multiband',
    'rock',
    'open',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('balanced', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, -1.5, -1, 0.5, 0.5], [])),
  ),
  l(
    'Mid Focus Finish',
    'multiband',
    'pop',
    'focused',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('balanced', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, -1, 1.5, -1, 0], [])),
  ),
  l(
    'Lifted Finish',
    'multiband',
    'edm',
    'lifted',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('crisp', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-2, 0, 1, 1, 1], [])),
  ),
  l(
    'Upper Mid Forward Finish',
    'multiband',
    'rock',
    'forward',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('dense', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [0, 0, 1.5, 1.5, 0], [])),
  ),
  l(
    'Low Half Lift Finish',
    'multiband',
    'hip-hop',
    'full',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('hold', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [1.5, 1.5, 0, 0, 0], [])),
  ),
  l(
    'Low Half Trim Finish',
    'multiband',
    'folk',
    'lean',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('clear', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [-1.5, -1.5, 0, 0, 0], [])),
  ),
  l(
    'Weight And Air Finish',
    'multiband',
    'trap',
    'hyped',
    [GAIN, knob('Low', 'band1_gain'), knob('High', 'band5_gain')],
    lim('hold', 2.5, -1, 100, bands([120, 600, 2_500, 8_000], [2, 0, 0, 0, 2], [])),
  ),
];

export default {
  device: 'limiter',
  category: 'master',
  note: "Wavelyne Limiter's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  // ⚠ Its push is not after its gain stage, so the loudness follows a trim by less than a dB a
  // dB (`follow`), and only a preset outside the window is moved, to inside it (`window`).
  level: { param: 'gain', min: 0, max: 24, window: 2.4, tolerance: 2.7, follow: 0.6 },
  presets,
};

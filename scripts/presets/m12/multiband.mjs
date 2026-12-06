/**
 * ⛔ **Wavelyne Multiband's factory library** — 55 presets, the count of its primary reference's
 * (TASK-602's register). Composed by the job: the master and the mix bus band by band; drums,
 * bass, vocals, guitars, keys and synths each where they need holding; floating bands that catch
 * one region (a harsh spot, the s's, a boom); the up-and-down mode at every depth; expansion that
 * cleans; and the mid or the side alone.
 *
 * ⚠ The output is the level match's.
 */

import { knob, row } from './row.mjs';

const CHANNEL = { mid: 1, side: 2 };
const RELEASE_MODE = { auto: 1, dense: 2, smooth: 3 };
const PHASE = { linear: 1, adaptive: 2 };

/**
 * One band's settings: `t` its threshold, `down` and `up` its ratios, `a`/`r` its times, `gain`
 * its make-up, and — for a band that floats like an EQ bell — `hz` and `q`.
 */
function band(n, { t, down, up, a, r, gain, knee, range, expand, hz, q, on, gap, upOff } = {}) {
  const set = {};
  const put = (field, v) => {
    if (v !== undefined) set[`band${n}_${field}`] = v;
  };
  put('threshold', t);
  put('ratio_down', down);
  put('ratio_up', up);
  put('attack', a);
  put('release', r);
  put('gain', gain);
  put('knee', knee);
  put('range', range);
  put('gap', gap);
  if (expand) put('mode', 1);
  if (upOff) put('up', 0);
  if (hz !== undefined) {
    put('floating', 1);
    put('frequency', hz);
    put('q', q ?? 1);
  }
  if (on) put('channels', CHANNEL[on]);
  return set;
}
/** A preset of `count` bands split at `crossovers`, each band's settings in order. */
const split = (crossovers, settings, extra = {}) => {
  const set = { bands: settings.length, ...extra };
  crossovers.forEach((hz, at) => {
    set[`crossover_${at + 1}`] = hz;
  });
  settings.forEach((one, at) => Object.assign(set, band(at + 1, one)));
  return set;
};
/** The up-and-down mode: how deep, how fast, how much of each way. */
const upDown = (depth, time, upward, downward, extra = {}) => ({
  mode: 1,
  depth,
  time,
  upward,
  downward,
  ...extra,
});

const DEPTH = knob('Depth', 'depth');
const TIME = knob('Time', 'time');
const UPWARD = knob('Upward', 'upward');
const LOW = knob('Low Threshold', 'band1_threshold');
const LOW_MID = knob('Low Mid Threshold', 'band2_threshold');
const HIGH_MID = knob('High Mid Threshold', 'band3_threshold');
const HIGH = knob('High Threshold', 'band4_threshold');
const OFFSET = knob('Threshold Offset', 'threshold_offset');

const mb = (name, kind, genre, character, macros, set) =>
  row(name, kind, genre, character, macros, set);

const presets = [
  // ── Mastering ─────────────────────────────────────────────────────────────────────────────
  mb(
    'Master Four Band Gentle',
    'mastering',
    'pop',
    'polished',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5_000],
      [
        { t: -24, down: 1.8, a: 30, r: 250 },
        { t: -24, down: 1.5, a: 20, r: 200 },
        { t: -26, down: 1.6, a: 10, r: 150 },
        { t: -28, down: 2, a: 5, r: 100 },
      ],
      { crossover_phase: PHASE.linear },
    ),
  ),
  mb(
    'Master Low End Locked',
    'mastering',
    'hip-hop',
    'tight',
    [LOW],
    split(
      [140, 900, 6_000],
      [
        { t: -28, down: 4, a: 20, r: 120, gain: 1.5 },
        { t: -22, down: 1.5, a: 20, r: 200 },
        { t: -22, down: 1.5, a: 10, r: 150 },
        { t: -24, down: 1.5, a: 5, r: 100 },
      ],
    ),
  ),
  mb(
    'Master Harsh Mids Held',
    'mastering',
    'rock',
    'smooth',
    [HIGH_MID],
    split(
      [150, 1_500, 6_000],
      [
        {},
        { t: -22, down: 1.5, a: 20, r: 180 },
        { t: -30, down: 3, a: 5, r: 90 },
        { t: -26, down: 2, a: 3, r: 80 },
      ],
    ),
  ),
  mb(
    'Master Air Lift Upward',
    'mastering',
    'pop',
    'open',
    [HIGH],
    split(
      [120, 900, 7_000],
      [
        {},
        {},
        { t: -30, down: 1.5, up: 1.3, a: 10, r: 150 },
        { t: -34, down: 1.5, up: 1.6, a: 5, r: 120, gain: 1 },
      ],
    ),
  ),
  mb(
    'Master Five Band Dense',
    'mastering',
    'edm',
    'dense',
    [OFFSET],
    split(
      [90, 400, 2_000, 8_000],
      [
        { t: -26, down: 3, a: 15, r: 100 },
        { t: -26, down: 2.5, a: 10, r: 100 },
        { t: -26, down: 2.5, a: 8, r: 90 },
        { t: -28, down: 3, a: 5, r: 80 },
        { t: -30, down: 3, a: 3, r: 60 },
      ],
      { release_mode: RELEASE_MODE.dense },
    ),
  ),
  mb(
    'Master Mud Band Only',
    'mastering',
    'indie',
    'clean',
    [LOW_MID],
    split([150, 500, 5_000], [{}, { t: -30, down: 3, a: 15, r: 150, gain: -1 }, {}, {}]),
  ),
  mb(
    'Master Linear Phase Transparent',
    'mastering',
    'classical',
    'transparent',
    [OFFSET],
    split(
      [100, 1_000, 8_000],
      [
        { t: -20, down: 1.5, a: 30, r: 300, knee: 12 },
        { t: -20, down: 1.3, a: 30, r: 300, knee: 12 },
        { t: -22, down: 1.4, a: 20, r: 250, knee: 12 },
        { t: -24, down: 1.5, a: 10, r: 200, knee: 12 },
      ],
      { crossover_phase: PHASE.linear, lookahead: 5 },
    ),
  ),
  mb(
    'Master Loud Six Band',
    'mastering',
    'trap',
    'loud',
    [OFFSET],
    split(
      [80, 300, 1_500, 4_000, 10_000],
      [
        { t: -28, down: 4, a: 20, r: 100, gain: 2 },
        { t: -28, down: 3, a: 15, r: 100, gain: 1 },
        { t: -26, down: 2.5, a: 10, r: 100, gain: 1 },
        { t: -28, down: 3, a: 5, r: 80, gain: 1 },
        { t: -30, down: 3, a: 3, r: 60, gain: 1.5 },
        { t: -32, down: 3, a: 2, r: 50, gain: 2 },
      ],
    ),
  ),
  // ── Mix bus ───────────────────────────────────────────────────────────────────────────────
  mb(
    'Mix Bus Bass Tamed',
    'mix bus',
    'house',
    'tight',
    [LOW],
    split([120, 900, 5_000], [{ t: -30, down: 4, a: 10, r: 90 }, {}, {}, {}]),
  ),
  mb(
    'Mix Bus Top Smooth',
    'mix bus',
    'rock',
    'smooth',
    [HIGH],
    split([150, 1_000, 4_000], [{}, {}, {}, { t: -32, down: 4, a: 2, r: 70 }]),
  ),
  mb(
    'Mix Bus Low End Lift',
    'mix bus',
    'hip-hop',
    'heavy',
    [LOW],
    split([100, 800, 5_000], [{ t: -36, down: 1.5, up: 2, a: 20, r: 200, gain: 1 }, {}, {}, {}]),
  ),
  // ── Drums ─────────────────────────────────────────────────────────────────────────────────
  mb(
    'Drum Bus Kick And Snare Split',
    'drum bus',
    'rock',
    'punchy',
    [LOW, LOW_MID],
    split(
      [120, 1_000, 6_000],
      [
        { t: -26, down: 4, a: 25, r: 80 },
        { t: -26, down: 4, a: 15, r: 100 },
        { t: -24, down: 2, a: 5, r: 100 },
        { t: -28, down: 3, a: 2, r: 60 },
      ],
    ),
  ),
  mb(
    'Drum Bus Cymbals Calmed',
    'drum bus',
    'metal',
    'controlled',
    [HIGH],
    split(
      [150, 1_500, 6_000],
      [{}, {}, { t: -30, down: 3, a: 3, r: 80 }, { t: -34, down: 5, a: 1, r: 60 }],
    ),
  ),
  mb(
    'Kick Sub And Click',
    'kick',
    'edm',
    'punchy',
    [LOW, HIGH_MID],
    split(
      [80, 1_500, 6_000],
      [
        { t: -30, down: 6, a: 20, r: 60, gain: 1 },
        { t: -24, down: 1.5, a: 10, r: 80 },
        { t: -32, down: 1, up: 2.5, a: 1, r: 40 },
        {},
      ],
    ),
  ),
  mb(
    'Snare Body Controlled',
    'snare',
    'pop',
    'controlled',
    [LOW_MID],
    split(
      [150, 600, 4_000],
      [{}, { t: -28, down: 4, a: 10, r: 100 }, { t: -26, down: 2, a: 5, r: 80 }, {}],
    ),
  ),
  mb(
    'Overheads Even',
    'overheads',
    'jazz',
    'even',
    [OFFSET],
    split(
      [200, 2_000, 8_000],
      [
        { t: -24, down: 2, a: 20, r: 200 },
        { t: -24, down: 2, a: 10, r: 150 },
        { t: -28, down: 2.5, a: 5, r: 100 },
        { t: -30, down: 2.5, a: 3, r: 80 },
      ],
    ),
  ),
  mb(
    'Drum Loop Rebalanced',
    'drum loop',
    'hip-hop',
    'punchy',
    [LOW],
    split(
      [100, 800, 5_000],
      [
        { t: -30, down: 1.5, up: 1.8, a: 15, r: 150, gain: 1.5 },
        { t: -24, down: 2.5, a: 10, r: 100 },
        { t: -26, down: 2, a: 3, r: 80 },
        { t: -30, down: 3, a: 1, r: 60, gain: -1 },
      ],
    ),
  ),
  // ── Bass ──────────────────────────────────────────────────────────────────────────────────
  mb(
    'Bass Lows Even Highs Free',
    'bass',
    'pop',
    'even',
    [LOW],
    split([150, 1_000, 5_000], [{ t: -28, down: 5, a: 15, r: 150 }, {}, {}, {}]),
  ),
  mb(
    'Synth Bass Fizz Tamed',
    'synth bass',
    'dubstep',
    'controlled',
    [HIGH_MID],
    split(
      [150, 1_500, 5_000],
      [
        { t: -26, down: 3, a: 10, r: 100 },
        {},
        { t: -32, down: 4, a: 2, r: 60 },
        { t: -34, down: 5, a: 1, r: 50 },
      ],
    ),
  ),
  mb(
    'Sub Mid Knock Kept',
    'sub bass',
    'trap',
    'knocking',
    [LOW],
    split(
      [100, 1_000, 5_000],
      [{ t: -30, down: 6, a: 30, r: 200 }, { t: -26, down: 1, up: 1.5, a: 10, r: 100 }, {}, {}],
    ),
  ),
  mb(
    'Upright Bass Boom Held',
    'upright bass',
    'jazz',
    'natural',
    [LOW],
    split([120, 800, 4_000], [{ t: -28, down: 3, a: 20, r: 200 }, {}, {}, {}]),
  ),
  // ── Vocals ────────────────────────────────────────────────────────────────────────────────
  mb(
    'Vocal Proximity Boom Caught',
    'vocal',
    'podcast',
    'clean',
    [LOW],
    split([200, 1_000, 6_000], [{ t: -32, down: 4, a: 5, r: 100 }, {}, {}, {}]),
  ),
  mb(
    'Vocal Harsh Band Floating',
    'vocal',
    'pop',
    'smooth',
    [knob('Spot', 'band2_frequency'), knob('Spot Threshold', 'band2_threshold')],
    split([], [{ down: 1 }, { t: -34, down: 4, a: 3, r: 80, hz: 3_200, q: 2 }]),
  ),
  mb(
    'Vocal S Band Floating',
    'vocal',
    'pop',
    'tamed',
    [knob('Spot', 'band2_frequency'), knob('Spot Threshold', 'band2_threshold')],
    split([], [{ down: 1 }, { t: -38, down: 6, a: 0.5, r: 50, hz: 7_000, q: 2.5 }]),
  ),
  mb(
    'Vocal Nasal Spot Floating',
    'vocal',
    'indie',
    'open',
    [knob('Spot', 'band2_frequency')],
    split([], [{ down: 1 }, { t: -32, down: 3, a: 10, r: 120, hz: 1_100, q: 2 }]),
  ),
  mb(
    'Vocal Body Even Air Free',
    'vocal',
    'r&b',
    'smooth',
    [LOW_MID],
    split(
      [300, 2_500, 8_000],
      [
        {},
        { t: -28, down: 3, a: 10, r: 150 },
        { t: -30, down: 2, a: 5, r: 100 },
        { t: -36, down: 1, up: 1.8, a: 5, r: 120 },
      ],
    ),
  ),
  mb(
    'Vocal Rap Dense',
    'vocal',
    'hip-hop',
    'dense',
    [OFFSET],
    split(
      [200, 1_500, 6_000],
      [
        { t: -30, down: 4, a: 5, r: 80 },
        { t: -32, down: 4, a: 3, r: 80 },
        { t: -32, down: 3, a: 2, r: 60 },
        { t: -34, down: 3, a: 1, r: 50 },
      ],
    ),
  ),
  // ── Guitars and keys ──────────────────────────────────────────────────────────────────────
  mb(
    'Acoustic Boom And Pick',
    'acoustic guitar',
    'folk',
    'balanced',
    [LOW, HIGH_MID],
    split(
      [200, 1_500, 6_000],
      [{ t: -28, down: 3, a: 15, r: 150 }, {}, { t: -30, down: 2.5, a: 2, r: 80 }, {}],
    ),
  ),
  mb(
    'Electric Piano Bark Band',
    'electric piano',
    'soul',
    'warm',
    [LOW_MID],
    split([300, 1_500, 5_000], [{}, { t: -30, down: 1, up: 2, a: 10, r: 120, gain: 1 }, {}, {}]),
  ),
  // ── Synths ────────────────────────────────────────────────────────────────────────────────
  mb(
    'Supersaw Even Wall',
    'supersaw',
    'trance',
    'dense',
    [OFFSET],
    split(
      [200, 1_500, 6_000],
      [
        { t: -26, down: 3, a: 10, r: 100 },
        { t: -28, down: 3, a: 5, r: 100 },
        { t: -30, down: 3, a: 3, r: 80 },
        { t: -32, down: 3, a: 2, r: 60 },
      ],
    ),
  ),
  mb(
    'Pad Movement Held',
    'pad',
    'ambient',
    'steady',
    [OFFSET],
    split(
      [200, 2_000, 8_000],
      [
        { t: -26, down: 2, a: 50, r: 500 },
        { t: -26, down: 2, a: 40, r: 500 },
        { t: -28, down: 2, a: 30, r: 400 },
        { t: -30, down: 2, a: 20, r: 300 },
      ],
    ),
  ),
  mb(
    'Lead Bite Brought Up',
    'synth lead',
    'edm',
    'biting',
    [HIGH_MID],
    split([300, 2_000, 7_000], [{}, {}, { t: -32, down: 1.5, up: 2.5, a: 2, r: 60, gain: 1 }, {}]),
  ),
  // ── Up and down ───────────────────────────────────────────────────────────────────────────
  mb(
    'Up And Down Full Squash',
    'up and down',
    'edm',
    'squashed',
    [DEPTH, TIME],
    upDown(100, 100, 100, 100, { band1_range: 18, band2_range: 18, band3_range: 18 }),
  ),
  mb(
    'Up And Down Gentle Third',
    'up and down',
    'pop',
    'lifted',
    [DEPTH],
    upDown(30, 100, 100, 100, { band1_range: 10, band2_range: 10, band3_range: 10 }),
  ),
  mb(
    'Up And Down Half Way',
    'up and down',
    'house',
    'energetic',
    [DEPTH],
    upDown(55, 100, 100, 100, { band1_range: 12, band2_range: 12, band3_range: 12 }),
  ),
  mb(
    'Up And Down Upward Only',
    'up and down',
    'ambient',
    'detailed',
    [UPWARD, DEPTH],
    upDown(60, 120, 150, 0, { band1_range: 12, band2_range: 12, band3_range: 12 }),
  ),
  mb(
    'Up And Down Slow Swell',
    'up and down',
    'cinematic',
    'swelling',
    [TIME],
    upDown(60, 400, 120, 80, { band1_range: 12, band2_range: 12, band3_range: 12 }),
  ),
  mb(
    'Up And Down Fast Fizz',
    'up and down',
    'dubstep',
    'aggressive',
    [TIME, DEPTH],
    upDown(120, 30, 120, 120, {
      input: 3,
      band1_range: 14,
      band2_range: 14,
      band3_range: 14,
    }),
  ),
  // ── Expansion and clean-up ────────────────────────────────────────────────────────────────
  mb(
    'Expand Drum Bleed Tightened',
    'expander',
    'rock',
    'tight',
    [OFFSET],
    split(
      [150, 1_500, 6_000],
      [
        { t: -36, down: 2, a: 1, r: 120, expand: true },
        { t: -36, down: 2, a: 1, r: 100, expand: true },
        { t: -40, down: 2, a: 1, r: 80, expand: true },
        {},
      ],
    ),
  ),
  // ── Mid and side ──────────────────────────────────────────────────────────────────────────
  mb(
    'Side Highs Brought Up',
    'mid/side',
    'pop',
    'wide',
    [HIGH],
    split(
      [150, 1_000, 6_000],
      [{}, {}, {}, { t: -40, down: 1, up: 2, a: 5, r: 120, on: 'side', gain: 1 }],
    ),
  ),
  mb(
    'Centre Mids Held',
    'mid/side',
    'rock',
    'focused',
    [LOW_MID],
    split(
      [200, 1_500, 6_000],
      [
        {},
        { t: -28, down: 3, a: 10, r: 120, on: 'mid' },
        { t: -30, down: 2.5, a: 5, r: 100, on: 'mid' },
        {},
      ],
    ),
  ),
  // ── Band by band, with a tone of its own ────────────────────────────────────────────────
  mb(
    'Master Warm Four Band',
    'mastering',
    'soul',
    'warm',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 1.5 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0.5 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: -1 },
      ],
    ),
  ),
  mb(
    'Master Bright Four Band',
    'mastering',
    'pop',
    'bright',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: -0.5 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0 },
        { t: -24, down: 2, a: 8, r: 120, gain: 1 },
        { t: -24, down: 2, a: 5, r: 100, gain: 2 },
      ],
    ),
  ),
  mb(
    'Master Mid Lift Four Band',
    'mastering',
    'rock',
    'forward',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: 1.5 },
        { t: -24, down: 2, a: 8, r: 120, gain: 1 },
        { t: -24, down: 2, a: 5, r: 100, gain: 0 },
      ],
    ),
  ),
  mb(
    'Master Both Ends Four Band',
    'mastering',
    'edm',
    'hyped',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 2 },
        { t: -24, down: 2, a: 15, r: 150, gain: -1 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: 2 },
      ],
    ),
  ),
  mb(
    'Mix Bus Air Glue',
    'mix bus',
    'pop',
    'open',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: 2.5 },
      ],
    ),
  ),
  mb(
    'Mix Bus Mud Cut Glue',
    'mix bus',
    'indie',
    'clean',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: -2 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: 0 },
      ],
    ),
  ),
  mb(
    'Mix Bus Harsh Cut Glue',
    'mix bus',
    'rock',
    'smooth',
    [OFFSET, LOW, HIGH],
    split(
      [120, 800, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0 },
        { t: -24, down: 2, a: 8, r: 120, gain: -2 },
        { t: -24, down: 2, a: 5, r: 100, gain: 0 },
      ],
    ),
  ),
  mb(
    'Drum Bus Low And Crack',
    'drum bus',
    'rock',
    'punchy',
    [OFFSET, LOW, HIGH],
    split(
      [150, 1500, 6000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 2 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0 },
        { t: -24, down: 2, a: 8, r: 120, gain: 1.5 },
        { t: -24, down: 2, a: 5, r: 100, gain: 0 },
      ],
    ),
  ),
  mb(
    'Bass Low Even Lifted',
    'bass',
    'funk',
    'deep',
    [OFFSET, LOW, HIGH],
    split(
      [150, 1000, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 2 },
        { t: -24, down: 2, a: 15, r: 150, gain: -1 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: 0 },
      ],
    ),
  ),
  mb(
    'Vocal Bus Presence Even',
    'vocal bus',
    'pop',
    'present',
    [OFFSET, LOW, HIGH],
    split(
      [250, 1500, 6000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: -1 },
        { t: -24, down: 2, a: 15, r: 150, gain: 0 },
        { t: -24, down: 2, a: 8, r: 120, gain: 2 },
        { t: -24, down: 2, a: 5, r: 100, gain: 1 },
      ],
    ),
  ),
  mb(
    'Guitar Bus Mid Push',
    'guitar bus',
    'rock',
    'forward',
    [OFFSET, LOW, HIGH],
    split(
      [200, 1200, 5000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: -1 },
        { t: -24, down: 2, a: 15, r: 150, gain: 2 },
        { t: -24, down: 2, a: 8, r: 120, gain: 1 },
        { t: -24, down: 2, a: 5, r: 100, gain: -1 },
      ],
    ),
  ),
  mb(
    'Keys Bus Soft Top',
    'keys',
    'soul',
    'soft',
    [OFFSET, LOW, HIGH],
    split(
      [200, 1500, 6000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: 1 },
        { t: -24, down: 2, a: 8, r: 120, gain: 0 },
        { t: -24, down: 2, a: 5, r: 100, gain: -2 },
      ],
    ),
  ),
  mb(
    'Synth Bus Bright Even',
    'synth bus',
    'synthwave',
    'bright',
    [OFFSET, LOW, HIGH],
    split(
      [200, 1500, 6000],
      [
        { t: -24, down: 2, a: 20, r: 200, gain: 0 },
        { t: -24, down: 2, a: 15, r: 150, gain: -1 },
        { t: -24, down: 2, a: 8, r: 120, gain: 1 },
        { t: -24, down: 2, a: 5, r: 100, gain: 2 },
      ],
    ),
  ),
  mb(
    'Six Band Master Tilt Up',
    'mastering',
    'pop',
    'bright',
    [OFFSET],
    split(
      [60, 250, 1_500, 4_000, 10_000],
      [
        { t: -26, down: 2, a: 10, r: 150, gain: -1 },
        { t: -26, down: 2, a: 10, r: 150, gain: -0.5 },
        { t: -26, down: 2, a: 10, r: 150, gain: 0 },
        { t: -26, down: 2, a: 10, r: 150, gain: 0.5 },
        { t: -26, down: 2, a: 10, r: 150, gain: 1 },
        { t: -26, down: 2, a: 10, r: 150, gain: 1.5 },
      ],
    ),
  ),
];

export default {
  device: 'multiband',
  category: 'mix',
  note: "Wavelyne Multiband's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 24 },
  presets,
};

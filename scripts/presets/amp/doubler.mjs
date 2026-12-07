/**
 * ⛔ **Wavelyne Doubler's factory library** — its primary reference's count, 51 (the register's
 * `waves-doubler` row: "over 50 factory presets" in two retailers' listings, 51 the smallest
 * count that fits, provisional until the owner counts the plugin's own browser).
 *
 * Composed for the three sources a doubler is put on, each heard through its own phrase:
 *
 * - **a voice** (the library's phrase): the automatic double, wide pairs, stacks and gangs, a
 *   shadow an octave under, slapbacks and throws, vibrato choirs, thickeners that stay mono, and
 *   doubles shaped by the voices' own shelves (a whisper, a telephone);
 * - **a guitar**: a rhythm part re-tracked, quad-tracked or spread by time alone, a baritone
 *   shadow, a detuned wall, a lead thickened;
 * - **a piano**: a second piano a few cents off (the honky-tonk), an ensemble, an organ's sub,
 *   keys spread by time.
 *
 * Most use the Voices mode (TASK-648: four voices set by hand); the Seeded mode — the drifting
 * doubler as it always was — carries the automatic doubles, whose character is that drift.
 *
 * ⚠ Choice controls are set by their index: voices (Seeded) 1 → 0 … 4 → 3; mode Seeded 0,
 * Voices 1; stereo mode Mono 0, Mono to Stereo 1, Stereo 2; latency Low Latency 0, Full Range 1;
 * every on/off Off 0, On 1. ⚠ In the Voices mode `mix` scales the voices' bus and the direct
 * sound has its own gain; at the bottom of their range (−24 dB) the voices' shelves become cuts.
 */

import { rangesOf } from './controls.mjs';
import { knob, row } from './row.mjs';

const CONTROLS = rangesOf('DOUBLER_PARAMS');

const MIX = knob('Mix', 'mix');
const DETUNE = knob('Detune', 'detune');
const SPREAD = knob('Spread', 'spread');
const DELAY = knob('Delay', 'delay');
const DIRECT = knob('Direct', 'direct_gain');
const LOW = knob('Low Shelf', 'low_shelf_gain');
const HIGH = knob('High Shelf', 'high_shelf_gain');
const SHIFT = knob('Detune', 'voice1_detune');
const BEHIND = knob('Delay', 'voice1_delay');
const SPACE = knob('Space', 'voice1_feedback');
const WOBBLE = knob('Pitch Drift', 'voice1_mod_depth');

/** Seeded mode, as it always was: its six controls. */
const seeded = (voices, detune, delay, spread, mix, seed = 0) => ({
  mode: 0,
  voices: voices - 1,
  detune,
  delay,
  spread,
  mix,
  seed,
});

/**
 * ⛔ **One voice of the Voices mode** (1 … 4): on, its gain (dB), its pan (%), its delay (ms),
 * its detune (cents), and what else it is given (`depth`, `rate`, `feedback`, `cut`, `octave`).
 */
function voice(n, gain, pan, delay, detune, more = {}) {
  const at = (key) => `voice${n}_${key}`;
  return {
    [`voice${n}`]: 1,
    [at('gain')]: gain,
    [at('pan')]: pan,
    [at('delay')]: delay,
    [at('detune')]: detune,
    ...(more.depth !== undefined ? { [at('mod_depth')]: more.depth } : {}),
    ...(more.rate !== undefined ? { [at('mod_rate')]: more.rate } : {}),
    ...(more.feedback !== undefined ? { [at('feedback')]: more.feedback } : {}),
    ...(more.cut !== undefined ? { [at('feedback_cut')]: more.cut } : {}),
    ...(more.octave ? { [at('octave')]: 1 } : {}),
  };
}

/**
 * ⛔ **The Voices mode with these voices** — any of the four not given is switched off, so a
 * preset holds only the voices it names (voices 1 and 2 are on at the device's defaults).
 */
function voices(given, rest = {}) {
  const set = { mode: 1, voice1: 0, voice2: 0 };
  for (const v of given) Object.assign(set, v);
  return { ...set, ...rest };
}

export default {
  device: 'doubler',
  category: 'vocal',
  count: 51,
  controls: CONTROLS,
  dry: { mix: 0 },
  note: "Wavelyne Doubler's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 12 },
  presets: [
    // ── A voice: the automatic doubles (the Seeded drift) ──────────────────────────────────────
    row(
      'Tape Style Vocal Double',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['pop', 'rock'],
      ['natural', 'subtle'],
      [MIX, DETUNE, DELAY],
      seeded(1, 6, 12, 0, 50),
    ),
    row(
      'Second Take Wide',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['pop', 'indie'],
      ['wide', 'natural'],
      [MIX, SPREAD, DETUNE],
      seeded(2, 8, 15, 100, 55, 3),
    ),
    row(
      'Drifting Four Part Stack',
      'vocal',
      ['vocal stack', 'backing vocal'],
      ['pop', 'r&b'],
      ['lush', 'wide'],
      [MIX, DETUNE, SPREAD],
      seeded(4, 14, 22, 90, 60, 7),
    ),
    row(
      'Subtle Drift Thickener',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['singer-songwriter', 'folk'],
      ['subtle', 'warm'],
      [MIX, DETUNE, SPREAD],
      seeded(2, 3, 8, 60, 30, 11),
    ),
    row(
      'Loose Drift Choir',
      'vocal',
      ['vocal stack', 'choir'],
      ['gospel', 'pop'],
      ['loose', 'big'],
      [MIX, DETUNE, DELAY],
      seeded(4, 24, 34, 100, 75, 19),
    ),
    row(
      'Three Take Centre Stack',
      'vocal',
      ['vocal stack', 'lead vocal'],
      ['rock', 'pop'],
      ['thick', 'focused'],
      [MIX, DETUNE, SPREAD],
      seeded(3, 10, 18, 35, 55, 23),
    ),

    // ── A voice: doubles set by hand ────────────────────────────────────────────────────────────
    row(
      'Tight Centre Double',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['pop', 'hip-hop'],
      ['tight', 'focused'],
      [SHIFT, BEHIND, MIX],
      voices([voice(1, -4, 0, 9, 7)], { mix: 100 }),
    ),
    row(
      'Hard Panned Doubles',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['rock', 'alternative'],
      ['wide', 'big'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -2, -100, 14, -9), voice(2, -2, 100, 21, 10)], {
        mix: 100,
        direct_gain: -2,
      }),
    ),
    row(
      'Wide Vocal Pair',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['pop', 'edm'],
      ['wide', 'polished'],
      [MIX, SHIFT, HIGH],
      voices([voice(1, -5, -70, 11, -7), voice(2, -5, 70, 17, 8)], {
        mix: 100,
        high_shelf_gain: 2,
      }),
    ),
    row(
      'Rap Double Tight',
      'vocal',
      ['vocal double', 'rap vocal'],
      ['hip-hop', 'trap'],
      ['punchy', 'tight'],
      [MIX, BEHIND, LOW],
      voices([voice(1, -6, -25, 6, -4), voice(2, -6, 25, 8, 5)], {
        mix: 100,
        low_shelf_frequency: 180,
        low_shelf_gain: -8,
      }),
    ),
    row(
      'Gang Shout',
      'vocal',
      ['gang vocal', 'backing vocal'],
      ['punk', 'rock'],
      ['raw', 'big'],
      [MIX, SHIFT, SPACE],
      voices(
        [
          voice(1, -4, -90, 24, -18),
          voice(2, -4, 90, 31, 16),
          voice(3, -6, -45, 41, 24),
          voice(4, -6, 45, 52, -22),
        ],
        { mix: 100, direct_gain: -3 },
      ),
    ),
    row(
      'Backing Vocal Spread',
      'vocal',
      ['backing vocal', 'vocal stack'],
      ['pop', 'soul'],
      ['wide', 'soft'],
      [DIRECT, MIX, HIGH],
      voices(
        [
          voice(1, -6, -100, 16, -11),
          voice(2, -6, 100, 23, 12),
          voice(3, -8, -60, 29, 6),
          voice(4, -8, 60, 36, -6),
        ],
        { mix: 100, direct_gain: -9, high_shelf_frequency: 6000, high_shelf_gain: -4 },
      ),
    ),
    row(
      'Octave Below Shadow',
      'vocal',
      ['octave', 'lead vocal'],
      ['hip-hop', 'electronic'],
      ['dark', 'heavy'],
      [MIX, LOW, BEHIND],
      voices([voice(1, -9, 0, 4, 0, { octave: true })], { mix: 100 }),
    ),
    row(
      'Octave Below Wide Pair',
      'vocal',
      ['octave', 'vocal double'],
      ['trap', 'alternative'],
      ['dark', 'wide'],
      [MIX, SHIFT, LOW],
      voices([voice(1, -6, -80, 10, -6), voice(2, -10, 80, 6, 0, { octave: true })], {
        mix: 100,
      }),
    ),
    row(
      'Slapback Vocal',
      'vocal',
      ['slapback', 'lead vocal'],
      ['rockabilly', 'country'],
      ['vintage', 'bouncy'],
      [MIX, BEHIND, HIGH],
      voices([voice(1, -7, 0, 95, 0)], {
        mix: 100,
        high_shelf_frequency: 4000,
        high_shelf_gain: -6,
      }),
    ),
    row(
      'Slap Pair Left And Right',
      'vocal',
      ['slapback', 'vocal double'],
      ['rock', 'blues'],
      ['wide', 'vintage'],
      [MIX, BEHIND, SPACE],
      voices([voice(1, -8, -100, 70, -3), voice(2, -8, 100, 88, 3)], {
        mix: 100,
        low_shelf_frequency: 250,
        low_shelf_gain: -6,
      }),
    ),
    row(
      'Ad-Lib Echo Throw',
      'vocal',
      ['throw', 'ad-lib'],
      ['hip-hop', 'r&b'],
      ['spacious', 'repeating'],
      [SPACE, MIX, BEHIND],
      voices([voice(1, -6, -50, 85, 4, { feedback: 45, cut: 600 })], {
        mix: 100,
        high_shelf_frequency: 5000,
        high_shelf_gain: -8,
      }),
    ),
    row(
      'Vibrato Choir',
      'vocal',
      ['choir', 'vocal stack'],
      ['gospel', 'ambient'],
      ['shimmering', 'lush'],
      [WOBBLE, MIX, DIRECT],
      voices(
        [
          voice(1, -6, -100, 20, -8, { depth: 18, rate: 5.2 }),
          voice(2, -6, 100, 26, 8, { depth: -16, rate: 4.6 }),
          voice(3, -8, -40, 33, -14, { depth: 14, rate: 5.8 }),
          voice(4, -8, 40, 39, 14, { depth: -20, rate: 4.1 }),
        ],
        { mix: 100, direct_gain: -6 },
      ),
    ),
    row(
      'Robot Shimmer',
      'vocal',
      ['effect', 'lead vocal'],
      ['electronic', 'hyperpop'],
      ['metallic', 'synthetic'],
      [WOBBLE, MIX, SHIFT],
      voices(
        [
          voice(1, -5, -60, 3, 0, { depth: 35, rate: 60 }),
          voice(2, -5, 60, 5, 0, { depth: -35, rate: 75 }),
        ],
        {
          mix: 100,
        },
      ),
    ),
    row(
      'Flanged Double',
      'vocal',
      ['modulation', 'vocal double'],
      ['psychedelic', 'rock'],
      ['swirling', 'vintage'],
      [WOBBLE, MIX, SPACE],
      voices([voice(1, -3, 0, 2, 0, { depth: 6, rate: 0.3, feedback: 35, cut: 120 })], {
        mix: 100,
        stereo_mode: 0,
      }),
    ),
    row(
      'Haas Widened Voice',
      'vocal',
      ['widener', 'lead vocal'],
      ['pop', 'edm'],
      ['wide', 'clean'],
      [BEHIND, MIX, DIRECT],
      voices([voice(1, -3, 100, 16, 0)], { mix: 100, direct_pan: -45 }),
    ),
    row(
      'Whisper Double',
      'vocal',
      ['vocal double', 'whisper'],
      ['r&b', 'pop'],
      ['airy', 'intimate'],
      [HIGH, MIX, LOW],
      voices([voice(1, -8, -55, 13, -6), voice(2, -8, 55, 19, 6)], {
        mix: 100,
        low_shelf_frequency: 400,
        low_shelf_gain: -24,
        high_shelf_frequency: 5000,
        high_shelf_gain: 7,
      }),
    ),
    row(
      'Telephone Double',
      'vocal',
      ['vocal double', 'effect'],
      ['indie', 'lo-fi'],
      ['thin', 'retro'],
      [LOW, HIGH, MIX],
      voices([voice(1, -2, 70, 22, 5)], {
        mix: 100,
        direct_pan: -30,
        low_shelf_frequency: 500,
        low_shelf_gain: -24,
        high_shelf_frequency: 3000,
        high_shelf_gain: -24,
      }),
    ),
    row(
      'Mono Thickener',
      'vocal',
      ['thickener', 'lead vocal'],
      ['pop', 'broadcast'],
      ['mono', 'thick'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -6, 0, 7, -5), voice(2, -6, 0, 12, 6)], { mix: 100, stereo_mode: 0 }),
    ),
    row(
      'Detuned Wide Lead',
      'vocal',
      ['vocal double', 'lead vocal'],
      ['synth-pop', 'edm'],
      ['wide', 'bright'],
      [SHIFT, MIX, HIGH],
      voices([voice(1, -4, -100, 18, -17), voice(2, -4, 100, 25, 17)], {
        mix: 100,
        high_shelf_frequency: 7000,
        high_shelf_gain: 4,
      }),
    ),
    row(
      'Swell Choir Long',
      'vocal',
      ['choir', 'pad'],
      ['ambient', 'cinematic'],
      ['spacious', 'soft'],
      [SPACE, MIX, DIRECT],
      voices(
        [
          voice(1, -7, -100, 60, -12, { depth: 10, rate: 0.4, feedback: 30, cut: 500 }),
          voice(2, -7, 100, 75, 12, { depth: -10, rate: 0.5, feedback: 30, cut: 500 }),
          voice(3, -9, -30, 90, 0, { octave: true }),
        ],
        {
          mix: 100,
          direct_gain: -4,
          high_shelf_frequency: 4000,
          high_shelf_gain: -10,
        },
      ),
    ),
    row(
      'Tape Warble Double',
      'vocal',
      ['vocal double', 'effect'],
      ['lo-fi', 'bedroom pop'],
      ['wobbly', 'warm'],
      [WOBBLE, MIX, HIGH],
      voices([voice(1, -4, 50, 15, 0, { depth: 22, rate: 0.8 })], {
        mix: 100,
        direct_pan: -15,
        high_shelf_frequency: 5000,
        high_shelf_gain: -8,
      }),
    ),
    row(
      'Low Latency Live Double',
      'vocal',
      ['vocal double', 'live'],
      ['rock', 'pop'],
      ['tight', 'direct'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -5, -40, 5, -6), voice(2, -5, 40, 7, 6)], { mix: 100, latency: 0 }),
    ),

    // ── A guitar ────────────────────────────────────────────────────────────────────────────────
    row(
      'Rhythm Guitar Re-Tracked',
      'guitar',
      ['guitar double', 'rhythm guitar'],
      ['rock', 'indie'],
      ['wide', 'natural'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -4, -100, 19, -6), voice(2, -4, 100, 27, 7)], {
        mix: 100,
        stereo_mode: 2,
      }),
    ),
    row(
      'Quad Tracked Rhythm',
      'guitar',
      ['guitar double', 'rhythm guitar'],
      ['metal', 'hard rock'],
      ['huge', 'thick'],
      [MIX, SHIFT, DIRECT],
      voices(
        [
          voice(1, -4, -100, 14, -8),
          voice(2, -4, 100, 21, 9),
          voice(3, -6, -70, 33, 5),
          voice(4, -6, 70, 42, -5),
        ],
        { mix: 100, stereo_mode: 2, direct_gain: -3 },
      ),
    ),
    row(
      'Time Spread Guitar',
      'guitar',
      ['widener', 'rhythm guitar'],
      ['pop', 'funk'],
      ['wide', 'clean'],
      [BEHIND, MIX, DIRECT],
      voices([voice(1, -3, -100, 11, 0), voice(2, -3, 100, 23, 0)], {
        mix: 100,
        direct_gain: -6,
      }),
    ),
    row(
      'Baritone Shadow',
      'guitar',
      ['octave', 'riff'],
      ['metal', 'stoner'],
      ['heavy', 'dark'],
      [MIX, LOW, BEHIND],
      voices([voice(1, -6, 0, 3, 0, { octave: true })], {
        mix: 100,
        high_shelf_frequency: 2000,
        high_shelf_gain: -12,
      }),
    ),
    row(
      'Detuned Guitar Wall',
      'guitar',
      ['guitar double', 'wall'],
      ['shoegaze', 'dream pop'],
      ['huge', 'blurred'],
      [SHIFT, MIX, WOBBLE],
      voices(
        [
          voice(1, -5, -100, 28, -24, { depth: 8, rate: 0.7 }),
          voice(2, -5, 100, 37, 26, { depth: -8, rate: 0.6 }),
          voice(3, -7, -50, 48, -40),
          voice(4, -7, 50, 57, 38),
        ],
        { mix: 100, stereo_mode: 2 },
      ),
    ),
    row(
      'Lead Guitar Thickened',
      'guitar',
      ['guitar double', 'lead guitar'],
      ['rock', 'blues'],
      ['thick', 'focused'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -7, -30, 8, -5), voice(2, -7, 30, 13, 5)], {
        mix: 100,
        low_shelf_frequency: 200,
        low_shelf_gain: -6,
      }),
    ),
    row(
      'Slapback Guitar',
      'guitar',
      ['slapback', 'rhythm guitar'],
      ['rockabilly', 'country'],
      ['bouncy', 'vintage'],
      [MIX, BEHIND, HIGH],
      voices([voice(1, -5, 30, 100, 0, { feedback: 15, cut: 300 })], {
        mix: 100,
        high_shelf_frequency: 3500,
        high_shelf_gain: -8,
      }),
    ),
    row(
      'Chorused Clean Guitar',
      'guitar',
      ['modulation', 'clean guitar'],
      ['eighties', 'pop'],
      ['shimmering', 'wide'],
      [WOBBLE, MIX, BEHIND],
      voices(
        [
          voice(1, -4, -100, 9, -4, { depth: 12, rate: 0.9 }),
          voice(2, -4, 100, 13, 4, { depth: -12, rate: 1.1 }),
        ],
        { mix: 100, stereo_mode: 2 },
      ),
    ),
    row(
      'Arpeggio Ping Double',
      'guitar',
      ['echo', 'clean guitar'],
      ['post-rock', 'ambient'],
      ['spacious', 'bouncing'],
      [SPACE, MIX, BEHIND],
      voices(
        [
          voice(1, -6, -100, 62, 0, { feedback: 40, cut: 350 }),
          voice(2, -6, 100, 94, 0, { feedback: 40, cut: 350 }),
        ],
        { mix: 100, high_shelf_frequency: 4500, high_shelf_gain: -6 },
      ),
    ),
    row(
      'Nashville Shimmer Double',
      'guitar',
      ['guitar double', 'acoustic'],
      ['country', 'americana'],
      ['bright', 'sparkling'],
      [HIGH, MIX, SHIFT],
      voices([voice(1, -5, -90, 12, -3), voice(2, -5, 90, 16, 3)], {
        mix: 100,
        low_shelf_frequency: 300,
        low_shelf_gain: -24,
        high_shelf_frequency: 3000,
        high_shelf_gain: 6,
      }),
    ),
    row(
      'Seeded Guitar Drift',
      'guitar',
      ['guitar double', 'rhythm guitar'],
      ['indie', 'alternative'],
      ['loose', 'natural'],
      [MIX, DETUNE, SPREAD],
      seeded(2, 12, 26, 100, 65, 31),
    ),
    row(
      'Octave Riff Doubler',
      'guitar',
      ['octave', 'riff'],
      ['rock', 'garage'],
      ['heavy', 'wide'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -6, -100, 15, -7), voice(2, -9, 100, 4, 0, { octave: true })], {
        mix: 100,
      }),
    ),

    // ── A piano ─────────────────────────────────────────────────────────────────────────────────
    row(
      'Honky Tonk Second Piano',
      'keys',
      ['piano', 'detune'],
      ['ragtime', 'country'],
      ['honky', 'vintage'],
      [SHIFT, MIX, BEHIND],
      voices([voice(1, -2, 0, 2, 13)], { mix: 100, stereo_mode: 2 }),
    ),
    row(
      'Keys Ensemble',
      'keys',
      ['keys', 'ensemble'],
      ['soul', 'disco'],
      ['lush', 'wide'],
      [WOBBLE, MIX, SHIFT],
      voices(
        [
          voice(1, -5, -100, 7, -6, { depth: 9, rate: 0.6 }),
          voice(2, -5, 100, 10, 6, { depth: -9, rate: 0.75 }),
          voice(3, -7, -50, 14, -10, { depth: 6, rate: 4.5 }),
        ],
        { mix: 100, stereo_mode: 2 },
      ),
    ),
    row(
      'Organ Sub Octave',
      'keys',
      ['octave', 'organ'],
      ['gospel', 'funk'],
      ['deep', 'full'],
      [MIX, LOW, HIGH],
      voices([voice(1, -6, 0, 2, 0, { octave: true }), voice(2, -10, 0, 9, 5)], {
        mix: 100,
        stereo_mode: 2,
        low_shelf_frequency: 120,
        low_shelf_gain: 4,
        high_shelf_frequency: 1500,
        high_shelf_gain: -18,
      }),
    ),
    row(
      'Piano Spread By Time',
      'keys',
      ['widener', 'piano'],
      ['pop', 'ballad'],
      ['wide', 'clean'],
      [BEHIND, MIX, DIRECT],
      voices([voice(1, -4, -100, 13, 0), voice(2, -4, 100, 21, 0)], {
        mix: 100,
        direct_gain: -4,
        stereo_mode: 2,
      }),
    ),
    row(
      'Detuned Upright',
      'keys',
      ['piano', 'detune'],
      ['jazz', 'lo-fi'],
      ['warm', 'wonky'],
      [SHIFT, MIX, HIGH],
      voices([voice(1, -4, -60, 4, -9, { depth: 4, rate: 0.25 }), voice(2, -4, 60, 6, 11)], {
        mix: 100,
        high_shelf_frequency: 5000,
        high_shelf_gain: -6,
      }),
    ),
    row(
      'Electric Piano Double',
      'keys',
      ['keys double', 'electric piano'],
      ['neo soul', 'r&b'],
      ['warm', 'wide'],
      [MIX, SHIFT, LOW],
      voices([voice(1, -6, -90, 17, -5), voice(2, -6, 90, 24, 5)], {
        mix: 100,
        low_shelf_frequency: 220,
        low_shelf_gain: -10,
      }),
    ),
    row(
      'Seeded Keys Drift',
      'keys',
      ['keys double', 'pad'],
      ['ambient', 'chillout'],
      ['soft', 'drifting'],
      [MIX, DETUNE, SPREAD],
      seeded(3, 18, 30, 100, 70, 41),
    ),
    row(
      'Synth Stack Wide',
      'keys',
      ['keys double', 'synth'],
      ['synthwave', 'edm'],
      ['huge', 'bright'],
      [SHIFT, MIX, WOBBLE],
      voices(
        [
          voice(1, -6, -100, 9, -20, { depth: 5, rate: 0.35 }),
          voice(2, -6, 100, 12, 20, { depth: -5, rate: 0.4 }),
          voice(3, -9, -60, 5, 0, { octave: true }),
          voice(4, -9, 60, 15, -33),
        ],
        { mix: 100, stereo_mode: 2, high_shelf_frequency: 6000, high_shelf_gain: 3 },
      ),
    ),
    row(
      'Music Box Echo Double',
      'keys',
      ['echo', 'keys'],
      ['lo-fi', 'cinematic'],
      ['delicate', 'spacious'],
      [SPACE, MIX, HIGH],
      voices([voice(1, -7, 80, 78, 7, { feedback: 50, cut: 900 })], {
        mix: 100,
        direct_pan: -20,
        low_shelf_frequency: 600,
        low_shelf_gain: -24,
      }),
    ),
    row(
      'Mono Keys Thickener',
      'keys',
      ['thickener', 'keys'],
      ['pop', 'broadcast'],
      ['mono', 'full'],
      [MIX, SHIFT, BEHIND],
      voices([voice(1, -5, 0, 10, -8), voice(2, -7, 0, 16, 9)], {
        mix: 100,
        stereo_mode: 0,
      }),
    ),
    row(
      'Seeded Two Piano Session',
      'keys',
      ['piano', 'keys double'],
      ['pop', 'gospel'],
      ['natural', 'full'],
      [MIX, DETUNE, SPREAD],
      seeded(1, 5, 21, 40, 45, 53),
    ),
  ],
};

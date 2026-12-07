/**
 * ⛔ **Wavelyne Utility's factory library** (TASK-634; TASK-633's device). ⚠ **No primary
 * reference, so no count to reach**: its two references in the register (a stereo imager and a
 * mastering imager, TASK-612) are secondary and publish none, and its third (a console channel's
 * utility) none either. So the library holds the jobs a utility is opened for — each once, each
 * a sound the gate hears as its own — and no more:
 *
 * - **width**: a pad or a mix narrowed, checked in mono, widened by the side (Width) or, where
 *   there is no side to widen, by the shared widener's copy (Spread);
 * - **mono below**: the lows of a wide synth or a mix put in the centre at the corners a
 *   producer reaches for;
 * - **phase**: one side's polarity flipped, the sides swapped;
 * - **gain**: trims that are their job, declared (`level`, `crate::factory::gate::LEVEL_LU`), and
 *   the mid/side encode, which halves the power by its arithmetic;
 * - **listening**: the sides alone, one channel on both.
 *
 * ⚠ **Each job rendered through the material it is for** (`phrase`): the width jobs through the
 * stereo phrase (a wide pad, panned plucks, drums), the mono-below jobs through the stereo phrase,
 * the mix and the master, the trims through the mix and the voice. Rule 3 hears every one through
 * the stereo phrase as well.
 *
 * ⚠ **Its level is its own** (`level.window`): a utility that narrows a pad makes it a little
 * quieter, and that drop is what the producer is checking — so a preset within 2.2 LU of its dry
 * phrase keeps its level, and only one further out is brought to 2 LU by its gain.
 *
 * ⛔ **Not shipped, because the gate hears them as Swap** — each leaves every band's level, mid
 * and side, the correlation and the dynamics where they were, which is all rule 3 compares, and
 * Swap (which mirrors the image and changes none of them) comes first: the phase rotation that
 * lowers a lopsided wave's peaks (measured 0.39 and 0.84 from Swap in the gate's units, a vocal's
 * and a kick's), the asymmetry that moves left- and right-leaning sounds against each other (0.87
 * with a touch of width), a polarity flip of both sides, and the DC filter alone (the phrases
 * carry no offset). Each is one control on the device; none is a second preset of one sound.
 */

import { knob, row } from './row.mjs';

const STYLE = { subtle: 0, coloured: 1 };
const MATRIX = { encode: 1 };

const GAIN = knob('Gain', 'gain');
const WIDTH = knob('Width', 'width');
const MONO = knob('Mono Below', 'mono_below');
const SPREAD = knob('Spread', 'spread');
const SIDE = knob('Side', 'side_trim');
const MID = knob('Mid', 'mid_trim');
const BALANCE = knob('Balance', 'balance');
const TURN = knob('Image Rotation', 'image_rotation');

/**
 * One Utility preset, heard through `phrase` (the stereo phrase when it names none) and, when
 * its job is a level change, declaring it (`level`).
 */
const u = (name, kind, genre, character, macros, set, { phrase, level } = {}) => ({
  ...row(name, kind, genre, character, macros, set),
  ...(phrase ? { phrase } : {}),
  ...(level !== undefined ? { level } : {}),
});

const presets = [
  // ── Width ─────────────────────────────────────────────────────────────────────────────────
  u('Mono Check', 'monitoring', 'any', 'mono', [WIDTH], { width: 0 }),
  u('Pad Half Width', 'pad', 'pop', 'narrow', [WIDTH], { width: 50 }),
  u('Wide Synth Tucked In', 'synth', 'edm', 'focused', [WIDTH, MONO], {
    width: 75,
    mono_below: 250,
  }),
  u('Gentle Widen', 'bus', 'any', 'open', [WIDTH], { width: 125 }),
  u('Chorus Pad Wide', 'pad', 'ambient', 'wide', [WIDTH], { width: 165 }),
  u('Effects Return Spread Out', 'effects return', 'any', 'huge', [WIDTH, GAIN], {
    width: 260,
  }),
  u(
    'Piano Opened Up',
    'piano',
    'pop',
    'spacious',
    [WIDTH, MONO],
    {
      width: 145,
      mono_below: 160,
    },
    { phrase: 'keys' },
  ),
  u(
    'Double Tracks Pushed Apart',
    'guitar',
    'rock',
    'wide',
    [WIDTH],
    { width: 200 },
    {
      phrase: 'guitar',
    },
  ),
  // ── Spread: width where there is no side ─────────────────────────────────────────────────
  u('Mono Synth Made Stereo', 'synth', 'edm', 'wide', [SPREAD], {
    spread: 45,
  }),
  u('Mono Source Comb Spread', 'synth', 'lo-fi', 'phasey', [SPREAD], {
    spread: 70,
    spread_style: STYLE.coloured,
  }),
  u(
    'Vocal Subtle Halo',
    'vocal',
    'pop',
    'airy',
    [SPREAD],
    { spread: 25 },
    {
      phrase: 'vocal',
    },
  ),
  u('Mono Lows Wide Highs', 'synth', 'house', 'wide', [MONO, SPREAD], {
    spread: 55,
    mono_below: 220,
  }),
  // ── Mono below ────────────────────────────────────────────────────────────────────────────
  u('Mono Below 150 Hz', 'synth', 'any', 'centred', [MONO], { mono_below: 150 }),
  u('Mono Below 300 Hz', 'pad', 'any', 'centred', [MONO], { mono_below: 300 }),
  u('Mono Lows And Low Mids', 'pad', 'dense mix', 'centred', [MONO], { mono_below: 700 }),
  u(
    'Mix Low End Centred',
    'mix bus',
    'club',
    'solid',
    [MONO, WIDTH],
    {
      mono_below: 180,
      width: 115,
    },
    { phrase: 'mix' },
  ),
  u(
    'Master Bass Mono, Sides Lifted',
    'master',
    'electronic',
    'wide',
    [MONO, SIDE],
    {
      mono_below: 120,
      side_trim: 2.5,
    },
    { phrase: 'master' },
  ),
  // ── Image ─────────────────────────────────────────────────────────────────────────────────
  u('Image Turned Off Centre', 'stereo fix', 'any', 'shifted', [TURN], {
    image_rotation: 18,
  }),
  // ── Phase ─────────────────────────────────────────────────────────────────────────────────
  u('Flip One Side Polarity', 'phase fix', 'any', 'hollow', [BALANCE], { invert_l: 1 }),
  u('Swap Left And Right', 'stereo fix', 'any', 'mirrored', [WIDTH], { swap: 1 }),
  // ── Gain ──────────────────────────────────────────────────────────────────────────────────
  u(
    'Gain Stage Down 6 dB',
    'gain staging',
    'any',
    'clean',
    [GAIN],
    { gain: -6 },
    {
      phrase: 'mix',
      level: -6,
    },
  ),
  u(
    'Gain Stage Down 12 dB',
    'gain staging',
    'any',
    'clean',
    [GAIN],
    { gain: -12 },
    {
      phrase: 'mix',
      level: -12,
    },
  ),
  u(
    'Quiet Take Lifted 4 dB',
    'gain staging',
    'any',
    'clean',
    [GAIN],
    { gain: 4 },
    {
      phrase: 'vocal',
      level: 4,
    },
  ),
  u(
    'Mid Side Encode',
    'mid/side',
    'mastering',
    'utility',
    [MID, SIDE],
    { ms_matrix: MATRIX.encode },
    {
      level: -3,
    },
  ),
  // ── Listening ─────────────────────────────────────────────────────────────────────────────
  u('Sides Alone', 'monitoring', 'mastering', 'side only', [SIDE], {
    width: 400,
    mid_trim: -24,
  }),
  u('One Channel To Both', 'stereo fix', 'any', 'mono', [BALANCE], {
    balance: -1,
    width: 0,
  }),
];

export default {
  device: 'utility',
  category: 'stereo',
  note: "Wavelyne Utility's factory library (TASK-634; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'gain', min: -24, max: 24, window: 2, tolerance: 2.2 },
  presets,
};

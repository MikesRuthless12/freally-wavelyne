/**
 * ⛔ **Wavelyne Guitar Amp's factory library** — its primary reference's count, 1,500 (the
 * register's `guitar-rig` row: "over 1,500 presets" in two reviews of the amp suite's current
 * version, provisional until the owner counts its browser). The Guitar Amp is the whole rig in
 * one device — the pedalboard, a head, its cabinet and the effects after it — so it is the
 * device the suite's rack presets answer to.
 *
 * Composed as a player reaches for a rig: **an amp, then the job.** Each of the twenty-seven
 * amps (Handscore's two voicings and the twenty-five heads, `amp/heads.mjs`) is set to the jobs
 * its circuit can do — clean jobs on the amps that stay clean, leads on the amps that sing,
 * metal on the amps built for it — each job setting the amp's own gain where that amp does it
 * (its **ladder**, measured), its tone stack, and the pedals and effects the job needs:
 *
 * - **clean**: rhythm, sparkle, warmth, jazz, funk and its auto-wah, chorus, surf spring,
 *   tremolo, twang, swells, dotted echoes, pads, jangle, skank, neo-soul, doubles, slapback,
 *   an octave up, arpeggio echoes, ballads, a glassy EQ;
 * - **edge** and **crunch**: breakup, blues, tremolo and spring, slapback, a treble boost,
 *   compressed country, classic rock, tight rhythm, punk, garage, indie, a mid boost, southern
 *   rock, britpop, power pop, a roomy crunch;
 * - **drive**, **lead** and **high gain**: hard rock, grunge, alternative, stoner, blues and rock
 *   leads, singing, eighties, fusion, wah, shred, ambient and soaring leads, metal, thrash,
 *   djent, metalcore, nu-metal, doom, a wall of rhythm, a high-gain lead;
 * - **the pedalboard into a clean or breaking-up amp**: fuzzes (each of the four), the six
 *   drives, an octave fuzz, a gated synth fuzz, shoegaze, psychedelic wah fuzz, stoner fuzz, an
 *   octave-down riff;
 * - **the amp as an effect**: a lo-fi bedroom rig, a thin radio, post-rock swells;
 * - **bass rigs** on the three bass heads, heard through the bass phrase;
 * - **other sources**, the way an amp suite is used on them: drums, a voice, keys and a mix,
 *   each heard through its own phrase.
 *
 * ⛔ **Never padded**: every crossing is a different setting the gate can hear apart. The
 * candidates are cut to the count by the gate's own distance, the closest pair first
 * (`LEAST_DISTINCT`, each named with its twin), and a preset the gate heard as another is taken
 * out (`HEARD_AS_COPIES`).
 *
 * ⚠ Choice controls are set by their index, read from the panel's own words
 * (`amp/controls.mjs`). ⚠ The tuner stays off (Mute would silence a preset) and the side-chain
 * stays off (a preset has no key to hear).
 */

import { readFileSync } from 'node:fs';

import { choiceIn, controlsOf, rangesOf } from './controls.mjs';
import { HEADS } from './heads.mjs';
import { knob, row, without } from './row.mjs';
import { base64 } from '../m13b/row.mjs';

/** The Master lifts, preset by preset ([`lifted`]). */
const LIFTS = JSON.parse(readFileSync(new URL('./guitar-amp-lifts.json', import.meta.url), 'utf8'));

const BLOCK = controlsOf('GUITAR_AMP_PARAMS');
const CONTROLS = rangesOf('GUITAR_AMP_PARAMS');
const pick = (id, label) => choiceIn(BLOCK, id, label);

// ── Quick controls ──────────────────────────────────────────────────────────────────────────
const GAIN = knob('Gain', 'gain');
const BASS = knob('Bass', 'bass');
const MID = knob('Mid', 'mid');
const TREBLE = knob('Treble', 'treble');
const PRESENCE = knob('Presence', 'presence');
const ECHO = knob('Echo', 'delay_mix');
const REPEATS = knob('Repeats', 'delay_feedback');
const SPRING = knob('Spring', 'reverb_mix');
const CHORUS = knob('Chorus', 'chorus_mix');
const DOUBLE = knob('Double', 'doubler_mix');
const SQUASH = knob('Squash', 'compression');
const WAH = knob('Wah', 'wah_pedal');
const WAH_RANGE = knob('Wah Range', 'wah_sensitivity');
const OCTAVE = knob('Octave', 'octave_mix');
const BOOST = knob('Boost', 'boost_level');
const DRIVE = knob('Drive', 'drive');
const DRIVE_TONE = knob('Drive Tone', 'drive_tone');
const FUZZ = knob('Fuzz', 'fuzz');
const FUZZ_TONE = knob('Fuzz Tone', 'fuzz_tone');
const TREMOLO = knob('Tremolo', 'tremolo_depth');
const SPEED = knob('Speed', 'tremolo_rate');
const ROOM = knob('Room', 'room_blend');
const GATE = knob('Gate', 'gate_threshold');
const MIX = knob('Mix', 'mix');
const LOWS = knob('Lows', 'eq_100');
const HIGHS = knob('Highs', 'eq_3200');

// ── The pedals and effects, by the panel's words ────────────────────────────────────────────
const compressor = (amount, level = 0) => ({
  compressor: 1,
  compression: amount,
  ...(level ? { compressor_level: level } : {}),
});
const wahPedal = (position) => ({ wah: pick('wah', 'Pedal'), wah_pedal: position });
const wahAuto = (range) => ({ wah: pick('wah', 'Auto'), wah_sensitivity: range });
const octave = (which, mix) => ({ octave: pick('octave', which), octave_mix: mix });
const boost = (which, level) => ({ boost: pick('boost', which), boost_level: level });
const drive = (which, amount, tone = 50, level = 0) => ({
  drive_pedal: 1,
  drive_type: pick('drive_type', which),
  drive: amount,
  drive_tone: tone,
  drive_level: level,
});
const fuzz = (which, amount, tone = 50, level = -12) => ({
  fuzz_pedal: 1,
  fuzz_type: pick('fuzz_type', which),
  fuzz: amount,
  fuzz_tone: tone,
  fuzz_level: level,
});
/** The graphic EQ: 100, 200, 400, 800, 1,600, 3,200 and 6,400 Hz, dB each. */
const eq = (bands) => ({
  eq_pedal: 1,
  ...Object.fromEntries(
    [100, 200, 400, 800, 1600, 3200, 6400]
      .map((hz, i) => [`eq_${hz}`, bands[i]])
      .filter(([, db]) => db !== 0),
  ),
});
const chorus = (rate, depth, mix) => ({
  chorus_pedal: 1,
  chorus_rate: rate,
  chorus_depth: depth,
  chorus_mix: mix,
});
const doubler = (width, mix) => ({ doubler: 1, doubler_width: width, doubler_mix: mix });
const echo = (ms, feedback, mix) => ({
  delay_pedal: 1,
  delay_time: ms,
  delay_feedback: feedback,
  delay_mix: mix,
});
const spring = (decay, mix) => ({ reverb_pedal: 1, reverb_decay: decay, reverb_mix: mix });
/**
 * ⛔ **The pedalboard's order, as the device keeps it** (`PEDALS1` and one byte a pedal, the
 * device's `load_state`): a preset whose sound is its wiring carries it as device data. ⚠ Every
 * pedal once, or it is refused here, as the device would refuse it.
 */
const PEDAL_INDEX = { compressor: 0, wah: 1, octave: 2, boost: 3, drive: 4, fuzz: 5, eq: 6 };
function pedalOrder(...pedals) {
  const bytes = pedals.map((name) => PEDAL_INDEX[name]);
  if (bytes.length !== 7 || new Set(bytes).size !== 7 || bytes.some((b) => b === undefined))
    throw new Error(`a pedal order names each of the seven once: ${pedals.join(', ')}`);
  return base64([...Buffer.from('PEDALS1'), ...bytes]);
}

const gate = (threshold) => ({ noise_gate: 1, gate_threshold: threshold });
const tremolo = (depth, rate) => ({ tremolo_depth: depth, tremolo_rate: rate });
const tone = (bass, mid, treble, presence = 0.5) => ({ bass, mid, treble, presence });
const cabinet = (name) => ({ cabinet: pick('cabinet', name) });
const mic = (which, position = 'Cap', distance = 5) => ({
  mic_type: pick('mic_type', which),
  mic_position: pick('mic_position', position),
  mic_distance: distance,
});

/**
 * ⛔ **The amps**: Handscore's two voicings, then the twenty-five heads, each with its ladder as
 * `[input dB, gain]` per rung (`amp/heads.mjs`; the voicings read by the same probe) and, where
 * two heads would sound alike through their paired cabinets, a house cabinet of its own.
 */
/**
 * ⛔ **Where two amps would sound alike, one has a house setting of its own**, set on every
 * preset of it. ⚠ Sixties Big Clean and Sixties Clean share a stack and a paired cabinet, and the
 * gate heard them within a hair of each other clean (1.1 apart): the big one plays through a 4×10.
 * Low Voltage Crunch and British Crunch share a stack, and nine of their crunch jobs were heard
 * as one: the Low Voltage head plays its namesake, a lowered wall voltage on a valve rectifier
 * with a deep sag — the spongy, brown amp its name says.
 */
const HOUSE = {
  'Sixties Big Clean': cabinet('4x10 Open'),
  'Low Voltage Crunch': { voltage: 85, rectifier: pick('rectifier', 'Tube'), sag: 0.85 },
};

const AMPS = [
  {
    name: 'Crunch',
    short: 'Crunch Amp',
    family: 'british',
    bass: false,
    ladder: {
      clean: [-24, 0.2],
      edge: [-18, 0.2],
      crunch: [-12, 0.2],
      drive: [-6, 0.2],
      lead: [0, 0.3],
      high: [0, 0.75],
    },
  },
  {
    name: 'High Gain',
    short: 'High Gain Amp',
    family: 'high gain',
    bass: false,
    ladder: {
      clean: null,
      edge: null,
      crunch: null,
      drive: null,
      lead: [-24, 0.2],
      high: [0, 0.5],
    },
  },
  ...HEADS.map((head) => ({ ...head, ladder: head.amp })),
].map((amp) => ({
  ...amp,
  model: pick('model', amp.name),
  house: HOUSE[amp.name] ?? {},
}));

/** ⛔ An amp at a rung: its model, its gain, its input where the rung moves it, its house cabinet. */
function at(amp, rung) {
  const [input, gain] = amp.ladder[rung];
  return { model: amp.model, gain, ...(input ? { input } : {}), ...amp.house };
}

/** The controls that place a microphone or a room — the hosted cabinet's. */
const MIC_PLACING = ['mic_type', 'mic_position', 'mic_distance', 'room_blend'];

/**
 * ⛔ **An amp at a rung with a job's settings.** ⚠ Handscore's two voicings play their own
 * built-in cabinet while Cabinet is Paired, and the hosted cabinet's microphone and room are not
 * heard (measured: a roomy crunch rendered bit for bit as the dry one). A voicing's job that
 * places a microphone or a room therefore plays a real cabinet: the 4×12 each voicing was voiced
 * for.
 */
function rigOf(amp, rung, settings) {
  const voicing = amp.name === 'Crunch' || amp.name === 'High Gain';
  const placed = MIC_PLACING.some((id) => id in settings) && !('cabinet' in settings);
  const box =
    voicing && placed ? cabinet(amp.name === 'Crunch' ? '4x12 Vintage' : '4x12 Modern') : {};
  return { ...at(amp, rung), ...box, ...settings };
}

/**
 * ⛔ **A preset the Output trim cannot reach, lifted at the Master** (`guitar-amp-lifts.json`):
 * the amp's own volume, as a player turns it up. ⚠ The hosted effects' mixes are crossfades that
 * cost level (measured on a clean combo: a 45 % spring −5 dB, a 35 % echo −3 dB, a 45 % chorus
 * −3 dB, a dark ribbon −5 dB), so a clean amp with three of them lands more than 24 dB under the
 * window. Each lift is the pot's own law (an audio taper: +8 dB at 0.7, +13 at 0.85, measured)
 * solved to bring it within 16 dB of the window (the level match trims only within 20: a preset
 * further out is taken as broken, not quiet), read from the gate's own renderer; the trim does
 * the rest. ⚠ Two the other way: a dark jazz head cranked into a crunch is 21 dB over, and its
 * master comes down. A job that sets its own master keeps it.
 */
function lifted(name, set) {
  const master = LIFTS[name];
  return master === undefined || 'master' in set ? set : { ...set, master };
}

/** The families built for gain. */
const HOT = new Set(['lead', 'high gain']);

/**
 * ⛔ **A job**: its name, the rung it is played at (or, for a pedal into the amp, the rungs it
 * may sit on, cleanest first: `under`), its tags and macros, which amps it fits, and its settings
 * for an amp.
 */
const job = (name, at, kind, genre, character, macros, set, fits = () => true) => ({
  name,
  at,
  kind,
  genre,
  character,
  macros,
  set,
  fits,
});

/**
 * The rung a job is played at on `amp`, or `null` when the amp does not reach it. ⚠ A pedal
 * job's rung is one the amp reaches with the guitar at its own level (input 0): the pedals sit
 * after the Input trim, and a gated fuzz fed a guitar turned 24 dB down gates it to silence
 * (measured: three such presets rendered nothing).
 */
function rungOn(amp, at) {
  const rungs = Array.isArray(at) ? at : [at];
  const reaches = (rung) =>
    amp.ladder[rung] !== null &&
    amp.ladder[rung] !== undefined &&
    (at !== ON_A_PLATFORM || amp.ladder[rung][0] === 0);
  return rungs.find(reaches) ?? null;
}

// ── The guitar jobs ─────────────────────────────────────────────────────────────────────────
const CLEAN = [
  job(
    'Clean Rhythm',
    'clean',
    ['clean guitar', 'rhythm guitar'],
    ['pop', 'rock'],
    ['clean', 'natural'],
    [GAIN, TREBLE, ROOM],
    () => ({ ...tone(0.5, 0.5, 0.55) }),
  ),
  job(
    'Sparkle Clean',
    'clean',
    ['clean guitar'],
    ['pop', 'country'],
    ['sparkling', 'bright'],
    [TREBLE, PRESENCE, SPRING],
    () => ({ ...tone(0.45, 0.45, 0.75, 0.7), bright: 0.9, ...compressor(30), ...spring(1.4, 15) }),
  ),
  job(
    'Warm Clean',
    'clean',
    ['clean guitar'],
    ['soul', 'singer-songwriter'],
    ['warm', 'round'],
    [BASS, TREBLE, ROOM],
    () => ({
      ...tone(0.65, 0.5, 0.35, 0.35),
      bright: 0.1,
      ...mic('Ribbon', 'Cap Edge', 8),
      room_blend: 15,
    }),
  ),
  job(
    'Jazz Clean',
    'clean',
    ['clean guitar', 'jazz guitar'],
    ['jazz', 'bossa nova'],
    ['mellow', 'round'],
    [TREBLE, BASS, SPRING],
    () => ({
      ...tone(0.6, 0.55, 0.25, 0.3),
      bright: 0,
      ...mic('Ribbon Dark', 'Cap Edge', 10),
      ...spring(1.2, 12),
    }),
    (a) => a.family !== 'chime',
  ),
  job(
    'Funk Clean',
    'clean',
    ['clean guitar', 'rhythm guitar'],
    ['funk', 'disco'],
    ['snappy', 'bright'],
    [SQUASH, TREBLE, MID],
    () => ({ ...tone(0.4, 0.4, 0.7, 0.6), ...compressor(60) }),
  ),
  job(
    'Funk Auto Wah',
    'clean',
    ['auto wah', 'rhythm guitar'],
    ['funk', 'r&b'],
    ['quacky', 'tight'],
    [WAH_RANGE, SQUASH, TREBLE],
    () => ({ ...tone(0.45, 0.5, 0.6), ...compressor(55), ...wahAuto(70) }),
  ),
  job(
    'Chorus Clean',
    'clean',
    ['chorus', 'clean guitar'],
    ['eighties', 'pop'],
    ['shimmering', 'wide'],
    [CHORUS, TREBLE, SPRING],
    () => ({ ...tone(0.5, 0.45, 0.6), ...chorus(0.8, 3, 50), ...spring(1.8, 18) }),
  ),
  job(
    'Surf Spring',
    'clean',
    ['spring reverb', 'clean guitar'],
    ['surf', 'rockabilly'],
    ['wet', 'twangy'],
    [SPRING, TREBLE, GAIN],
    () => ({ ...tone(0.45, 0.5, 0.7, 0.6), ...spring(3.5, 45) }),
    (a) => a.family !== 'chime',
  ),
  job(
    'Tremolo Clean',
    'clean',
    ['tremolo', 'clean guitar'],
    ['americana', 'surf'],
    ['pulsing', 'vintage'],
    [TREMOLO, SPEED, SPRING],
    () => ({ ...tremolo(60, 5.5), ...spring(2, 20) }),
  ),
  job(
    'Country Twang',
    'clean',
    ['clean guitar', 'country guitar'],
    ['country', 'americana'],
    ['twangy', 'bright'],
    [SQUASH, TREBLE, ECHO],
    () => ({ ...tone(0.45, 0.4, 0.7, 0.65), ...compressor(60), ...echo(110, 10, 20) }),
  ),
  job(
    'Ambient Swell Clean',
    'clean',
    ['ambient', 'clean guitar'],
    ['ambient', 'post-rock'],
    ['spacious', 'soft'],
    [ECHO, SPRING, REPEATS],
    () => ({
      ...tone(0.5, 0.45, 0.5, 0.4),
      ...compressor(40),
      ...echo(600, 55, 35),
      ...spring(5, 45),
    }),
  ),
  job(
    'Dotted Echo Clean',
    'clean',
    ['delay', 'clean guitar'],
    ['worship', 'arena rock'],
    ['rhythmic', 'bright'],
    [ECHO, REPEATS, TREBLE],
    () => ({
      ...tone(0.45, 0.5, 0.65),
      ...compressor(35),
      ...echo(375, 40, 35),
      ...spring(1.6, 12),
    }),
  ),
  job(
    'Worship Pad Clean',
    'clean',
    ['ambient', 'clean guitar'],
    ['worship', 'ambient'],
    ['lush', 'washed'],
    [ECHO, SPRING, CHORUS],
    () => ({
      ...tone(0.5, 0.45, 0.55),
      ...chorus(0.3, 4, 35),
      ...echo(500, 60, 40),
      ...spring(6, 50),
    }),
  ),
  job(
    'Indie Jangle',
    'clean',
    ['clean guitar', 'rhythm guitar'],
    ['indie', 'jangle pop'],
    ['jangly', 'bright'],
    [DOUBLE, TREBLE, SQUASH],
    () => ({ ...tone(0.4, 0.6, 0.7, 0.6), ...compressor(35), ...doubler(80, 45) }),
  ),
  job(
    'Reggae Skank',
    'clean',
    ['clean guitar', 'rhythm guitar'],
    ['reggae', 'ska'],
    ['choppy', 'mid-forward'],
    [MID, SPRING, ECHO],
    () => ({ ...tone(0.3, 0.7, 0.6), ...spring(0.8, 20), ...echo(250, 20, 15) }),
  ),
  job(
    'Neo Soul Clean',
    'clean',
    ['clean guitar'],
    ['neo soul', 'r&b'],
    ['silky', 'warm'],
    [CHORUS, SQUASH, TREBLE],
    () => ({ ...tone(0.55, 0.5, 0.45, 0.45), ...compressor(30), ...chorus(0.4, 2, 30) }),
  ),
  job(
    'Wide Doubled Clean',
    'clean',
    ['doubler', 'clean guitar'],
    ['pop', 'indie'],
    ['wide', 'clean'],
    [DOUBLE, TREBLE, ROOM],
    () => ({ ...tone(0.5, 0.5, 0.6), ...doubler(100, 60) }),
  ),
  job(
    'Slapback Clean',
    'clean',
    ['slapback', 'clean guitar'],
    ['rockabilly', 'country'],
    ['bouncy', 'vintage'],
    [ECHO, TREBLE, GAIN],
    () => ({ ...tone(0.5, 0.55, 0.6), ...echo(100, 5, 30) }),
  ),
  job(
    'Clean Octave Up',
    'clean',
    ['octave', 'clean guitar'],
    ['indie', 'psychedelic'],
    ['bell-like', 'bright'],
    [OCTAVE, CHORUS, TREBLE],
    () => ({ ...octave('Up', 40), ...chorus(0.6, 2, 25) }),
  ),
  job(
    'Clean Arpeggio Echo',
    'clean',
    ['delay', 'clean guitar'],
    ['post-rock', 'math rock'],
    ['cascading', 'clean'],
    [ECHO, REPEATS, CHORUS],
    () => ({ ...echo(250, 45, 35), ...chorus(1.2, 1.5, 20) }),
  ),
  job(
    'Vibrato Clean',
    'clean',
    ['vibrato', 'clean guitar'],
    ['soul', 'psychedelic'],
    ['warbling', 'vintage'],
    [CHORUS, SPRING, TREBLE],
    () => ({ ...chorus(5.5, 1.2, 100), ...spring(1.6, 16) }),
  ),
  job(
    'Lush Clean Ballad',
    'clean',
    ['clean guitar'],
    ['ballad', 'pop'],
    ['lush', 'soft'],
    [SPRING, CHORUS, SQUASH],
    () => ({
      ...tone(0.55, 0.45, 0.5, 0.45),
      ...compressor(35),
      ...chorus(0.35, 3, 30),
      ...spring(3.5, 35),
    }),
  ),
  job(
    'Glassy Clean',
    'clean',
    ['clean guitar', 'eq'],
    ['pop', 'funk'],
    ['glassy', 'scooped'],
    [HIGHS, LOWS, TREBLE],
    () => ({ ...eq([-4, -2, -3, -1, 1, 4, 3]) }),
  ),
];

const EDGE = [
  job(
    'Edge Of Breakup',
    'edge',
    ['rhythm guitar'],
    ['blues', 'rock'],
    ['dynamic', 'gritty'],
    [GAIN, TREBLE, ROOM],
    () => ({}),
  ),
  job(
    'Blues Rhythm',
    'edge',
    ['rhythm guitar'],
    ['blues', 'soul'],
    ['warm', 'gritty'],
    [GAIN, MID, SPRING],
    () => ({ ...tone(0.55, 0.65, 0.5), ...spring(1.5, 15) }),
  ),
  job(
    'Edge Tremolo',
    'edge',
    ['tremolo', 'rhythm guitar'],
    ['blues', 'americana'],
    ['pulsing', 'gritty'],
    [TREMOLO, SPEED, GAIN],
    () => ({ ...tremolo(45, 4.5), ...spring(2, 18) }),
  ),
  job(
    'Edge With Spring',
    'edge',
    ['spring reverb'],
    ['blues', 'garage'],
    ['wet', 'gritty'],
    [SPRING, GAIN, TREBLE],
    () => ({ ...spring(2.5, 30) }),
  ),
  job(
    'Edge Slapback',
    'edge',
    ['slapback'],
    ['rockabilly', 'blues'],
    ['bouncy', 'gritty'],
    [ECHO, GAIN, TREBLE],
    () => ({ ...echo(110, 8, 28), ...tone(0.45, 0.6, 0.6) }),
  ),
  job(
    'Treble Boosted Edge',
    'edge',
    ['boost', 'rhythm guitar'],
    ['classic rock', 'britpop'],
    ['cutting', 'bright'],
    [BOOST, GAIN, TREBLE],
    () => ({ ...boost('Treble', 9) }),
  ),
  job(
    'Compressed Country Edge',
    'edge',
    ['country guitar'],
    ['country', 'southern rock'],
    ['twangy', 'gritty'],
    [SQUASH, TREBLE, GAIN],
    () => ({ ...compressor(55), ...tone(0.45, 0.45, 0.65, 0.6) }),
  ),
  job(
    'Edge Chorus',
    'edge',
    ['chorus', 'rhythm guitar'],
    ['indie', 'dream pop'],
    ['shimmering', 'gritty'],
    [CHORUS, GAIN, SPRING],
    () => ({ ...chorus(0.6, 3, 45), ...spring(1.8, 18) }),
  ),
  job(
    'Edge Echo Ballad',
    'edge',
    ['delay', 'rhythm guitar'],
    ['ballad', 'americana'],
    ['spacious', 'warm'],
    [ECHO, REPEATS, SPRING],
    () => ({ ...echo(450, 30, 25), ...spring(2.5, 22), ...tone(0.55, 0.5, 0.45, 0.45) }),
  ),
  job(
    'Rootsy Edge',
    'edge',
    ['room', 'rhythm guitar'],
    ['americana', 'roots rock'],
    ['woody', 'roomy'],
    [ROOM, MID, GAIN],
    () => ({ ...tone(0.5, 0.6, 0.45), ...mic('Ribbon', 'Cap Edge', 20), room_blend: 30 }),
  ),
  job(
    'Doubled Edge',
    'edge',
    ['doubler', 'rhythm guitar'],
    ['indie', 'alternative'],
    ['wide', 'gritty'],
    [DOUBLE, GAIN, ROOM],
    () => ({ ...doubler(90, 55) }),
  ),
];

const CRUNCH = [
  job(
    'Crunch Rhythm',
    'crunch',
    ['rhythm guitar'],
    ['rock', 'blues'],
    ['crunchy', 'classic'],
    [GAIN, MID, TREBLE],
    () => ({}),
  ),
  job(
    'Classic Rock Crunch',
    'crunch',
    ['rhythm guitar', 'room'],
    ['classic rock', 'hard rock'],
    ['crunchy', 'live'],
    [GAIN, MID, ROOM],
    () => ({
      ...tone(0.45, 0.7, 0.55, 0.65),
      ...mic('Dynamic Vintage', 'Cap Edge', 30),
      room_blend: 35,
    }),
  ),
  job(
    'Tight Crunch',
    'crunch',
    ['rhythm guitar'],
    ['rock', 'punk'],
    ['tight', 'crunchy'],
    [GAIN, GATE, BASS],
    () => ({ ...tone(0.35, 0.6, 0.55), ...gate(-55) }),
  ),
  job(
    'Punk Rhythm',
    'crunch',
    ['rhythm guitar'],
    ['punk', 'pop punk'],
    ['raw', 'wide'],
    [GAIN, DOUBLE, MID],
    () => ({ ...tone(0.5, 0.6, 0.6), ...doubler(100, 50) }),
  ),
  job(
    'Garage Crunch',
    'crunch',
    ['rhythm guitar'],
    ['garage', 'indie'],
    ['trashy', 'roomy'],
    [GAIN, ROOM, TREBLE],
    () => ({ ...tone(0.4, 0.55, 0.7), room_blend: 35, ...mic('Condenser', 'Cap Edge', 40) }),
  ),
  job(
    'Indie Crunch Wide',
    'crunch',
    ['doubler', 'rhythm guitar'],
    ['indie', 'alternative'],
    ['wide', 'crunchy'],
    [DOUBLE, GAIN, TREBLE],
    () => ({ ...doubler(100, 60), ...tone(0.45, 0.55, 0.6) }),
  ),
  job(
    'Mid Boosted Crunch',
    'crunch',
    ['boost', 'rhythm guitar'],
    ['blues rock', 'classic rock'],
    ['thick', 'pushed'],
    [BOOST, GAIN, MID],
    () => ({ ...boost('Mid', 8) }),
  ),
  job(
    'Southern Rock Crunch',
    'crunch',
    ['rhythm guitar'],
    ['southern rock', 'country rock'],
    ['crunchy', 'warm'],
    [GAIN, ECHO, MID],
    () => ({ ...tone(0.55, 0.6, 0.5), ...echo(130, 10, 15) }),
  ),
  job(
    'Britpop Crunch',
    'crunch',
    ['rhythm guitar'],
    ['britpop', 'indie'],
    ['jangly', 'crunchy'],
    [GAIN, TREBLE, DOUBLE],
    () => ({ ...tone(0.4, 0.5, 0.7, 0.6), ...doubler(70, 35) }),
  ),
  job(
    'Power Pop Crunch',
    'crunch',
    ['rhythm guitar'],
    ['power pop', 'pop rock'],
    ['polished', 'bright'],
    [SQUASH, GAIN, DOUBLE],
    () => ({ ...compressor(30), ...doubler(90, 45), ...tone(0.45, 0.5, 0.65) }),
  ),
  job(
    'Chorused Crunch',
    'crunch',
    ['chorus', 'rhythm guitar'],
    ['eighties', 'new wave'],
    ['shimmering', 'crunchy'],
    [CHORUS, GAIN, ECHO],
    () => ({ ...chorus(0.9, 3.5, 40), ...echo(330, 20, 15) }),
  ),
  job(
    'Roomy Crunch',
    'crunch',
    ['room', 'rhythm guitar'],
    ['rock', 'blues'],
    ['roomy', 'live'],
    [ROOM, GAIN, TREBLE],
    () => ({ room_blend: 50, ...mic('Large Condenser', 'Cap Edge', 60) }),
  ),
];

const DRIVE_JOBS = [
  job(
    'Hard Rock Rhythm',
    'drive',
    ['rhythm guitar'],
    ['hard rock', 'rock'],
    ['driven', 'big'],
    [GAIN, MID, PRESENCE],
    () => ({ ...tone(0.55, 0.6, 0.55, 0.6) }),
  ),
  job(
    'Grunge Rhythm',
    'drive',
    ['rhythm guitar'],
    ['grunge', 'alternative'],
    ['murky', 'driven'],
    [GAIN, MID, BASS],
    () => ({ ...tone(0.65, 0.3, 0.5), ...doubler(80, 40) }),
  ),
  job(
    'Alternative Wall',
    'drive',
    ['doubler', 'rhythm guitar'],
    ['alternative', 'modern rock'],
    ['wide', 'driven'],
    [DOUBLE, GAIN, MID],
    () => ({ ...doubler(100, 65), ...tone(0.5, 0.5, 0.55) }),
  ),
  job(
    'Stoner Rhythm',
    'drive',
    ['rhythm guitar'],
    ['stoner', 'desert rock'],
    ['fat', 'dark'],
    [GAIN, BASS, TREBLE],
    () => ({ ...tone(0.75, 0.55, 0.35, 0.35) }),
  ),
  job(
    'Driven Blues Lead',
    'drive',
    ['lead guitar'],
    ['blues', 'blues rock'],
    ['singing', 'warm'],
    [GAIN, ECHO, MID],
    () => ({ ...tone(0.5, 0.65, 0.5), ...echo(380, 25, 20), ...spring(1.6, 15) }),
  ),
  job(
    'Pub Rock Drive',
    'drive',
    ['rhythm guitar'],
    ['pub rock', 'rock and roll'],
    ['raw', 'mid-forward'],
    [GAIN, MID, ROOM],
    () => ({ ...tone(0.45, 0.7, 0.55, 0.55), room_blend: 30, ...mic('Dynamic', 'Cap Edge', 12) }),
  ),
  job(
    'Seventies Hard Rock',
    'drive',
    ['rhythm guitar'],
    ['seventies', 'hard rock'],
    ['warm', 'big'],
    [GAIN, BASS, SPRING],
    () => ({ ...tone(0.6, 0.6, 0.45, 0.5), ...spring(1.8, 14), ...mic('Ribbon', 'Cap Edge', 10) }),
  ),
  job(
    'Drive With Slapback',
    'drive',
    ['rhythm guitar', 'slapback'],
    ['rockabilly', 'psychobilly'],
    ['bouncy', 'driven'],
    [ECHO, GAIN, TREBLE],
    () => ({ ...echo(115, 15, 28), ...tone(0.45, 0.55, 0.65) }),
  ),
  job(
    'Fat Mid Drive',
    'drive',
    ['rhythm guitar', 'eq'],
    ['blues rock', 'stoner'],
    ['thick', 'mid-forward'],
    [MID, LOWS, GAIN],
    () => ({ ...eq([-3, 0, 4, 5, 2, -2, -4]) }),
  ),
  job(
    'Classic Rock Lead',
    'drive',
    ['lead guitar', 'boost'],
    ['classic rock', 'hard rock'],
    ['singing', 'cutting'],
    [BOOST, ECHO, GAIN],
    () => ({ ...boost('Treble', 8), ...echo(420, 25, 20) }),
  ),
];

const LEAD = [
  job(
    'Singing Lead',
    'lead',
    ['lead guitar'],
    ['rock', 'blues rock'],
    ['singing', 'sustained'],
    [GAIN, ECHO, SPRING],
    () => ({ ...tone(0.5, 0.6, 0.5), ...echo(450, 30, 25), ...spring(2, 18) }),
  ),
  job(
    'Eighties Lead',
    'lead',
    ['lead guitar'],
    ['eighties', 'hard rock'],
    ['glossy', 'wide'],
    [CHORUS, ECHO, GAIN],
    () => ({ ...chorus(0.7, 3, 35), ...echo(400, 35, 25) }),
  ),
  job(
    'Fusion Lead',
    'lead',
    ['lead guitar'],
    ['fusion', 'jazz rock'],
    ['smooth', 'compressed'],
    [SQUASH, ECHO, CHORUS],
    () => ({
      ...compressor(45),
      ...tone(0.45, 0.55, 0.45),
      ...chorus(0.5, 2, 20),
      ...echo(350, 25, 18),
    }),
  ),
  job(
    'Cocked Wah Lead',
    'lead',
    ['wah', 'lead guitar'],
    ['rock', 'blues rock'],
    ['vocal', 'nasal'],
    [WAH, GAIN, ECHO],
    () => ({ ...wahPedal(65), ...echo(380, 20, 15) }),
  ),
  job(
    'Shred Lead',
    'lead',
    ['lead guitar', 'boost'],
    ['shred', 'metal'],
    ['fast', 'tight'],
    [BOOST, ECHO, GAIN],
    () => ({ ...boost('Treble', 10), ...gate(-60), ...echo(340, 25, 18) }),
  ),
  job(
    'Ambient Lead',
    'lead',
    ['lead guitar', 'ambient'],
    ['post-rock', 'ambient'],
    ['soaring', 'spacious'],
    [ECHO, SPRING, REPEATS],
    () => ({ ...echo(700, 50, 35), ...spring(4.5, 40) }),
  ),
  job(
    'Legato Lead',
    'lead',
    ['lead guitar'],
    ['fusion', 'prog'],
    ['fluid', 'compressed'],
    [SQUASH, ECHO, GAIN],
    () => ({ ...compressor(55), ...tone(0.45, 0.6, 0.45, 0.45), ...echo(320, 30, 22) }),
  ),
  job(
    'Neo Classical Lead',
    'lead',
    ['lead guitar', 'boost'],
    ['neo classical', 'shred'],
    ['bright', 'precise'],
    [BOOST, ECHO, TREBLE],
    () => ({
      ...boost('Treble', 7),
      ...tone(0.4, 0.55, 0.7, 0.65),
      ...echo(280, 20, 15),
      ...gate(-62),
    }),
  ),
  job(
    'Throaty Wah Lead',
    'lead',
    ['wah', 'lead guitar'],
    ['hard rock', 'funk rock'],
    ['throaty', 'dark'],
    [WAH, GAIN, SPRING],
    () => ({ ...wahPedal(30), ...spring(1.5, 15) }),
  ),
  job(
    'Doubled Lead',
    'lead',
    ['doubler', 'lead guitar'],
    ['modern rock', 'pop rock'],
    ['wide', 'thick'],
    [DOUBLE, ECHO, GAIN],
    () => ({ ...doubler(70, 45), ...echo(380, 25, 18) }),
  ),
  job(
    'Octave Up Lead',
    'lead',
    ['octave', 'lead guitar'],
    ['psychedelic', 'garage rock'],
    ['ringing', 'piercing'],
    [OCTAVE, ECHO, GAIN],
    () => ({ ...octave('Up', 35), ...echo(350, 20, 15) }),
  ),
  job(
    'Dry Lead',
    'lead',
    ['lead guitar'],
    ['blues rock', 'hard rock'],
    ['dry', 'upfront'],
    [GAIN, PRESENCE, MID],
    () => ({ ...tone(0.5, 0.6, 0.55, 0.65), room_blend: 0, ...mic('Dynamic', 'Cap', 2) }),
  ),
  job(
    'Chorus Lead',
    'lead',
    ['chorus', 'lead guitar'],
    ['eighties', 'aor'],
    ['glossy', 'liquid'],
    [CHORUS, SPRING, GAIN],
    () => ({ ...chorus(0.5, 4, 45), ...spring(2.5, 22) }),
  ),
  job(
    'Soaring Lead',
    'lead',
    ['lead guitar'],
    ['arena rock', 'prog'],
    ['soaring', 'smooth'],
    [SQUASH, ECHO, SPRING],
    () => ({ ...compressor(35), ...echo(500, 35, 28), ...spring(3, 25), ...tone(0.5, 0.55, 0.45) }),
  ),
];

const HIGH = [
  job(
    'Metal Rhythm',
    'high',
    ['rhythm guitar'],
    ['metal', 'heavy metal'],
    ['aggressive', 'tight'],
    [GAIN, GATE, MID],
    () => ({ ...tone(0.55, 0.4, 0.6, 0.6), ...gate(-50) }),
  ),
  job(
    'Thrash Rhythm',
    'high',
    ['rhythm guitar', 'boost'],
    ['thrash', 'metal'],
    ['tight', 'cutting'],
    [BOOST, GATE, MID],
    () => ({ ...tone(0.5, 0.6, 0.65), ...boost('Treble', 8), ...gate(-48) }),
  ),
  job(
    'Djent Rhythm',
    'high',
    ['rhythm guitar', 'eq'],
    ['djent', 'progressive metal'],
    ['tight', 'percussive'],
    [GATE, LOWS, GAIN],
    () => ({
      ...tone(0.5, 0.6, 0.6, 0.65),
      ...boost('Mid', 6),
      ...eq([-6, -2, 0, 1, 2, 1, 0]),
      ...gate(-45),
    }),
  ),
  job(
    'Metalcore Rhythm',
    'high',
    ['doubler', 'rhythm guitar'],
    ['metalcore', 'metal'],
    ['wide', 'aggressive'],
    [DOUBLE, GATE, GAIN],
    () => ({ ...doubler(100, 60), ...gate(-50), ...tone(0.55, 0.45, 0.6) }),
  ),
  job(
    'Nu Metal Scoop',
    'high',
    ['rhythm guitar', 'doubler'],
    ['nu metal', 'alternative metal'],
    ['scooped', 'heavy'],
    [MID, BASS, DOUBLE],
    () => ({ ...tone(0.8, 0.05, 0.75, 0.7), ...gate(-50), ...doubler(100, 40) }),
  ),
  job(
    'Doom Rhythm',
    'high',
    ['rhythm guitar'],
    ['doom', 'sludge'],
    ['heavy', 'dark'],
    [GAIN, BASS, ROOM],
    () => ({
      ...tone(0.75, 0.5, 0.35, 0.35),
      sag: 0.8,
      ...mic('Ribbon Dark', 'Cone', 12),
      room_blend: 25,
    }),
  ),
  job(
    'Modern Rock Wall',
    'high',
    ['doubler', 'rhythm guitar'],
    ['modern rock', 'hard rock'],
    ['huge', 'polished'],
    [DOUBLE, GAIN, MID],
    () => ({ ...doubler(100, 50), ...tone(0.5, 0.55, 0.55) }),
  ),
  job(
    'Tight Chug',
    'high',
    ['rhythm guitar', 'boost'],
    ['metal', 'metalcore'],
    ['tight', 'percussive'],
    [GATE, BOOST, BASS],
    () => ({
      ...boost('Clean', 6),
      ...tone(0.45, 0.55, 0.6),
      ...gate(-44),
      ...mic('Dynamic Bright', 'Cap', 2),
      room_blend: 0,
    }),
  ),
  job(
    'Black Metal Tremolo Pick',
    'high',
    ['rhythm guitar'],
    ['black metal', 'blackgaze'],
    ['cold', 'fizzy'],
    [TREBLE, SPRING, MID],
    () => ({ ...tone(0.35, 0.45, 0.8, 0.7), ...spring(3, 30) }),
  ),
  job(
    'Death Metal Rhythm',
    'high',
    ['rhythm guitar'],
    ['death metal', 'metal'],
    ['crushing', 'scooped'],
    [BASS, MID, GATE],
    () => ({ ...tone(0.75, 0.25, 0.65, 0.6), ...boost('Mid', 5), ...gate(-46) }),
  ),
  job(
    'Hardcore Rhythm',
    'high',
    ['rhythm guitar'],
    ['hardcore', 'punk'],
    ['raw', 'mid-forward'],
    [MID, DOUBLE, GAIN],
    () => ({ ...tone(0.55, 0.7, 0.55), ...doubler(90, 50) }),
  ),
  job(
    'Sludge Rhythm',
    'high',
    ['rhythm guitar'],
    ['sludge', 'doom'],
    ['thick', 'murky'],
    [BASS, ROOM, TREBLE],
    () => ({ ...tone(0.8, 0.6, 0.3, 0.3), room_blend: 35, ...mic('Large Condenser', 'Cone', 45) }),
  ),
  job(
    'Drop Tuned Chug',
    'high',
    ['rhythm guitar', 'eq'],
    ['metalcore', 'djent'],
    ['low', 'tight'],
    [LOWS, GATE, MID],
    () => ({ ...eq([3, 2, -4, -2, 1, 2, 0]), ...gate(-46) }),
  ),
  job(
    'Industrial Rhythm',
    'high',
    ['rhythm guitar', 'eq'],
    ['industrial', 'nu metal'],
    ['mechanical', 'cutting'],
    [HIGHS, GATE, DOUBLE],
    () => ({ ...eq([-4, -2, 2, 4, 3, 2, -2]), ...gate(-42), ...doubler(100, 40) }),
  ),
  job(
    'Post Metal Wall',
    'high',
    ['rhythm guitar', 'ambient'],
    ['post-metal', 'sludge'],
    ['vast', 'heavy'],
    [SPRING, ECHO, GAIN],
    () => ({ ...spring(4.5, 40), ...echo(520, 35, 25) }),
  ),
  job(
    'Prog Metal Rhythm',
    'high',
    ['rhythm guitar'],
    ['progressive metal', 'djent'],
    ['polished', 'tight'],
    [SQUASH, GATE, MID],
    () => ({ ...compressor(30), ...tone(0.5, 0.55, 0.6, 0.6), ...gate(-50), ...doubler(80, 35) }),
  ),
  job(
    'Groove Metal Rhythm',
    'high',
    ['rhythm guitar'],
    ['groove metal', 'metal'],
    ['scooped', 'punchy'],
    [MID, BASS, GATE],
    () => ({ ...tone(0.65, 0.3, 0.6, 0.55), ...gate(-48) }),
  ),
  job(
    'Raw Fizzy Thrash',
    'high',
    ['rhythm guitar'],
    ['thrash', 'crossover'],
    ['raw', 'fizzy'],
    [TREBLE, PRESENCE, GAIN],
    () => ({ ...tone(0.5, 0.55, 0.8, 0.75), room_blend: 20 }),
  ),
  job(
    'Doom Lead',
    'high',
    ['lead guitar'],
    ['doom', 'stoner'],
    ['mournful', 'spacious'],
    [ECHO, SPRING, BASS],
    () => ({ ...tone(0.65, 0.6, 0.4, 0.4), ...echo(650, 45, 30), ...spring(4, 35) }),
  ),
  job(
    'High Gain Lead',
    'high',
    ['lead guitar'],
    ['metal', 'shred'],
    ['saturated', 'sustained'],
    [GAIN, ECHO, SPRING],
    () => ({
      ...tone(0.5, 0.65, 0.55),
      ...gate(-60),
      ...echo(420, 35, 30),
      ...spring(2.5, 20),
      ...mic('Dynamic', 'Cap Edge', 4),
    }),
  ),
];

/** ⛔ The pedalboard into an amp that stays clean or breaks up: the gain is the pedal's. */
const ON_A_PLATFORM = ['clean', 'edge'];
const PEDALS = [
  job(
    'Silicon Fuzz Lead',
    ON_A_PLATFORM,
    ['fuzz', 'lead guitar'],
    ['rock', 'psychedelic'],
    ['buzzing', 'sustained'],
    [FUZZ, FUZZ_TONE, ECHO],
    () => ({ ...fuzz('Silicon', 70, 55, -14), ...echo(400, 25, 18) }),
  ),
  job(
    'Germanium Fuzz',
    ON_A_PLATFORM,
    ['fuzz'],
    ['sixties', 'blues rock'],
    ['woolly', 'vintage'],
    [FUZZ, FUZZ_TONE, GAIN],
    () => ({ ...fuzz('Germanium', 65, 45, -12) }),
  ),
  job(
    'Octave Fuzz Lead',
    ON_A_PLATFORM,
    ['fuzz', 'octave'],
    ['psychedelic', 'rock'],
    ['ringing', 'wild'],
    [FUZZ, FUZZ_TONE, ECHO],
    () => ({ ...fuzz('Octave', 75, 60, 8), ...echo(380, 20, 15) }),
  ),
  job(
    'Gated Synth Fuzz',
    ON_A_PLATFORM,
    ['fuzz', 'octave'],
    ['electronic', 'garage'],
    ['sputtering', 'synthetic'],
    [FUZZ, OCTAVE, FUZZ_TONE],
    () => ({ ...fuzz('Gated', 85, 50, -12), ...octave('Down', 45) }),
  ),
  job(
    'Mid Hump Overdrive',
    ON_A_PLATFORM,
    ['overdrive', 'rhythm guitar'],
    ['blues', 'country rock'],
    ['mid-forward', 'smooth'],
    [DRIVE, DRIVE_TONE, GAIN],
    () => ({ ...drive('Mid Hump', 55, 50, 0) }),
  ),
  job(
    'Transparent Drive',
    ON_A_PLATFORM,
    ['overdrive'],
    ['indie', 'pop rock'],
    ['open', 'clear'],
    [DRIVE, DRIVE_TONE, GAIN],
    () => ({ ...drive('Transparent', 50, 55, 0) }),
  ),
  job(
    'Hard Clip Distortion',
    ON_A_PLATFORM,
    ['distortion', 'rhythm guitar'],
    ['punk', 'grunge'],
    ['raw', 'aggressive'],
    [DRIVE, DRIVE_TONE, MID],
    () => ({ ...drive('Hard Clip', 60, 50, -6) }),
  ),
  job(
    'Metal Pedal Rhythm',
    ON_A_PLATFORM,
    ['distortion', 'rhythm guitar'],
    ['metal', 'punk'],
    ['scooped', 'aggressive'],
    [DRIVE, DRIVE_TONE, GATE],
    () => ({ ...drive('Metal', 65, 55, -8), ...gate(-50) }),
  ),
  job(
    'Preamp Pedal Push',
    ON_A_PLATFORM,
    ['overdrive'],
    ['rock', 'blues'],
    ['warm', 'thick'],
    [DRIVE, DRIVE_TONE, GAIN],
    () => ({ ...drive('Preamp', 55, 45, 0) }),
  ),
  job(
    'Tape Pedal Warmth',
    ON_A_PLATFORM,
    ['overdrive'],
    ['soul', 'indie'],
    ['warm', 'soft'],
    [DRIVE, DRIVE_TONE, SPRING],
    () => ({ ...drive('Tape', 70, 40, 0), ...spring(1.5, 15) }),
  ),
  job(
    'Shoegaze Wall',
    ON_A_PLATFORM,
    ['fuzz', 'ambient'],
    ['shoegaze', 'dream pop'],
    ['huge', 'washed'],
    [FUZZ, SPRING, CHORUS],
    () => ({
      ...fuzz('Silicon', 60, 40, -16),
      ...chorus(0.4, 5, 45),
      ...echo(450, 45, 35),
      ...spring(5, 50),
    }),
  ),
  // ⚠ Wired fuzz first, the wah after it: the wah sweeps the fuzz's harmonics, not the guitar's.
  {
    ...job(
      'Psychedelic Fuzz Wah',
      ON_A_PLATFORM,
      ['fuzz', 'auto wah'],
      ['psychedelic', 'stoner'],
      ['swirling', 'woolly'],
      [WAH_RANGE, FUZZ, FUZZ_TONE],
      () => ({ ...wahAuto(80), ...fuzz('Germanium', 70, 50, -12) }),
    ),
    state: pedalOrder('compressor', 'octave', 'fuzz', 'wah', 'drive', 'boost', 'eq'),
  },
  job(
    'Stoner Fuzz Wall',
    ON_A_PLATFORM,
    ['fuzz', 'rhythm guitar'],
    ['stoner', 'doom'],
    ['fat', 'fuzzy'],
    [FUZZ, LOWS, FUZZ_TONE],
    () => ({
      ...fuzz('Silicon', 80, 35, -14),
      ...eq([4, 2, 0, -2, 0, -2, -4]),
      ...tone(0.65, 0.5, 0.4),
    }),
  ),
  job(
    'Octave Down Riff',
    ON_A_PLATFORM,
    ['octave', 'overdrive'],
    ['garage', 'rock'],
    ['heavy', 'thick'],
    [OCTAVE, DRIVE, GAIN],
    () => ({ ...octave('Down', 50), ...drive('Mid Hump', 45, 45, 0) }),
  ),
];

const SPECIAL = [
  job(
    'Lo-Fi Bedroom',
    ['edge', 'clean'],
    ['lo-fi', 'clean guitar'],
    ['lo-fi', 'bedroom pop'],
    ['dusty', 'small'],
    [TREMOLO, HIGHS, ROOM],
    () => ({
      ...cabinet('Small Practice'),
      ...eq([-8, -2, 2, 3, 0, -6, -12]),
      ...tremolo(20, 3.5),
      room_blend: 25,
    }),
  ),
  job(
    'Thin Radio',
    ['crunch', 'edge'],
    ['lo-fi', 'eq'],
    ['indie', 'alternative'],
    ['thin', 'nasal'],
    [HIGHS, LOWS, GAIN],
    () => ({ ...eq([-15, -10, -2, 5, 4, -6, -12]) }),
  ),
  job(
    'Post Rock Swell',
    ['clean', 'edge'],
    ['ambient', 'delay'],
    ['post-rock', 'cinematic'],
    ['swelling', 'vast'],
    [ECHO, REPEATS, SPRING],
    () => ({ ...compressor(50), ...echo(750, 65, 40), ...spring(6, 55) }),
  ),
];

const GUITAR_JOBS = [
  ...CLEAN,
  ...EDGE,
  ...CRUNCH,
  ...DRIVE_JOBS,
  ...LEAD,
  ...HIGH,
  ...PEDALS,
  ...SPECIAL,
];

/** ⛔ Whether a job is one an amp is set to: the right rung, and a fit for its family. */
function sets(amp, j) {
  if (amp.bass || !j.fits(amp) || rungOn(amp, j.at) === null) return false;
  // A pedal job wants an amp that stays gentle under it; a high-gain amp is its own pedal.
  if (Array.isArray(j.at) && j.at === ON_A_PLATFORM && HOT.has(amp.family)) return false;
  // The clean jobs sit on the amps built clean, and on any amp that has a clean rung and is
  // not built for gain.
  if (j.at === 'clean' && HOT.has(amp.family)) return false;
  return true;
}

/** The genre each amp family is heard in, added to a job's own two. */
const FAMILY_GENRE = {
  vintage: 'rock and roll',
  clean: 'country',
  chime: 'britpop',
  british: 'classic rock',
  blues: 'blues',
  lead: 'hard rock',
  'high gain': 'metal',
};

/** ⛔ Every amp set to every job it fits: one preset each. */
const guitarPresets = AMPS.flatMap((amp) =>
  GUITAR_JOBS.filter((j) => sets(amp, j)).map((j) => {
    const rung = rungOn(amp, j.at);
    return row(
      `${amp.short} ${j.name}`,
      'guitar',
      ['guitar amp', ...j.kind],
      [...new Set([...j.genre, FAMILY_GENRE[amp.family]].filter(Boolean))].slice(0, 3),
      j.character,
      j.macros,
      lifted(`${amp.short} ${j.name}`, rigOf(amp, rung, j.set(amp))),
      j.state ?? null,
    );
  }),
);

// ── The bass rigs: the three bass heads, through the bass phrase ────────────────────────────
const BASS_JOBS = [
  job(
    'Clean Direct',
    'clean',
    ['bass amp', 'clean bass'],
    ['pop', 'funk'],
    ['clean', 'direct'],
    [GAIN, BASS, TREBLE],
    () => ({ ...cabinet('No Cabinet'), ...tone(0.5, 0.5, 0.5) }),
  ),
  job(
    'Round Clean',
    'clean',
    ['bass amp', 'clean bass'],
    ['soul', 'pop'],
    ['round', 'warm'],
    [BASS, TREBLE, GAIN],
    () => ({ ...tone(0.6, 0.5, 0.4) }),
  ),
  job(
    'Motown Deep Note',
    'clean',
    ['bass amp'],
    ['motown', 'soul'],
    ['thumpy', 'vintage'],
    [BASS, TREBLE, ROOM],
    () => ({
      ...tone(0.7, 0.55, 0.25, 0.3),
      ...cabinet('1x15 Bass'),
      ...mic('Dynamic Kick', 'Cone', 4),
    }),
  ),
  job(
    'Slap Bright',
    'clean',
    ['bass amp'],
    ['funk', 'slap'],
    ['bright', 'snappy'],
    [SQUASH, TREBLE, MID],
    () => ({ ...tone(0.6, 0.3, 0.75, 0.65), ...compressor(55) }),
  ),
  job(
    'Rock Pick Growl',
    'edge',
    ['bass amp'],
    ['rock', 'punk'],
    ['growling', 'punchy'],
    [GAIN, MID, TREBLE],
    () => ({ ...tone(0.55, 0.65, 0.6) }),
  ),
  job(
    'Punk Grind',
    'crunch',
    ['bass amp'],
    ['punk', 'garage'],
    ['gritty', 'aggressive'],
    [GAIN, MID, TREBLE],
    () => ({ ...tone(0.5, 0.65, 0.65) }),
  ),
  job(
    'Fuzz Bass',
    ['clean', 'edge'],
    ['bass amp', 'fuzz'],
    ['stoner', 'garage'],
    ['fuzzy', 'fat'],
    [FUZZ, FUZZ_TONE, MIX],
    () => ({ ...fuzz('Silicon', 65, 40, -14), mix: 75 }),
  ),
  job(
    'Synth Octave Bass',
    ['clean', 'edge'],
    ['bass amp', 'octave'],
    ['electronic', 'funk'],
    ['synthetic', 'deep'],
    [OCTAVE, FUZZ, MIX],
    () => ({ ...octave('Down', 55), ...fuzz('Gated', 80, 45, -14), mix: 80 }),
  ),
  job(
    'Dub Deep',
    'clean',
    ['bass amp'],
    ['dub', 'reggae'],
    ['deep', 'round'],
    [BASS, TREBLE, GAIN],
    () => ({
      ...tone(0.8, 0.5, 0.2, 0.25),
      ...cabinet('1x18 Bass'),
      ...mic('Large Condenser', 'Cone', 20),
    }),
  ),
  job(
    'Metal Bass Tight',
    'crunch',
    ['bass amp', 'distortion'],
    ['metal', 'metalcore'],
    ['tight', 'aggressive'],
    [DRIVE, GATE, MIX],
    () => ({ ...drive('Metal', 55, 55, -8), ...gate(-55), mix: 70 }),
  ),
  job(
    'Stoner Bass Fuzz',
    ['edge', 'clean'],
    ['bass amp', 'fuzz'],
    ['stoner', 'doom'],
    ['huge', 'fuzzy'],
    [FUZZ, BASS, MIX],
    () => ({ ...fuzz('Germanium', 75, 35, -12), ...tone(0.7, 0.5, 0.35), mix: 85 }),
  ),
  job(
    'Upright Style',
    'clean',
    ['bass amp'],
    ['jazz', 'rockabilly'],
    ['woody', 'soft'],
    [TREBLE, BASS, ROOM],
    () => ({
      ...tone(0.6, 0.6, 0.2, 0.25),
      ...cabinet('1x12 Bass Ported'),
      ...mic('Ribbon', 'Cap Edge', 15),
      room_blend: 20,
    }),
  ),
  job(
    'Compressed Pop Bass',
    'clean',
    ['bass amp'],
    ['pop', 'gospel'],
    ['even', 'polished'],
    [SQUASH, BASS, TREBLE],
    () => ({ ...compressor(65), ...tone(0.55, 0.5, 0.5) }),
  ),
  job(
    'Mid Punch',
    'edge',
    ['bass amp', 'eq'],
    ['rock', 'indie'],
    ['punchy', 'mid-forward'],
    [MID, GAIN, HIGHS],
    () => ({ ...eq([0, 0, 2, 5, 3, 0, -3]) }),
  ),
  job(
    'Scooped Modern',
    'clean',
    ['bass amp', 'eq'],
    ['modern rock', 'metal'],
    ['scooped', 'hi-fi'],
    [LOWS, HIGHS, MID],
    () => ({ ...eq([3, 1, -6, -4, 0, 3, 4]) }),
  ),
  job(
    'Auto Wah Funk Bass',
    'clean',
    ['bass amp', 'auto wah'],
    ['funk', 'disco'],
    ['quacky', 'bouncy'],
    [WAH_RANGE, SQUASH, MIX],
    () => ({ ...wahAuto(60), ...compressor(40) }),
  ),
  job(
    'Chorus Bass',
    'clean',
    ['bass amp', 'chorus'],
    ['new wave', 'fusion'],
    ['shimmering', 'wide'],
    [CHORUS, TREBLE, BASS],
    () => ({ ...chorus(0.6, 2.5, 40), ...tone(0.5, 0.45, 0.6) }),
  ),
  job(
    'Indie Overdrive',
    'crunch',
    ['bass amp'],
    ['indie', 'alternative'],
    ['crunchy', 'warm'],
    [GAIN, MID, MIX],
    () => ({ ...tone(0.55, 0.6, 0.5), mix: 85 }),
  ),
  job(
    'Valve Drive Pedal',
    ['clean', 'edge'],
    ['bass amp', 'overdrive'],
    ['rock', 'blues'],
    ['warm', 'thick'],
    [DRIVE, DRIVE_TONE, MIX],
    () => ({ ...drive('Preamp', 55, 40, 0), mix: 80 }),
  ),
  job(
    'Stadium Stack',
    'edge',
    ['bass amp'],
    ['rock', 'hard rock'],
    ['big', 'growling'],
    [GAIN, ROOM, MID],
    () => ({ ...cabinet('8x10 Bass'), room_blend: 25, ...tone(0.55, 0.6, 0.55) }),
  ),
  job(
    'Gospel Clean',
    'clean',
    ['bass amp'],
    ['gospel', 'r&b'],
    ['smooth', 'full'],
    [BASS, SQUASH, TREBLE],
    () => ({ ...tone(0.6, 0.45, 0.55, 0.55), ...compressor(40), ...cabinet('4x10 Bass Ported') }),
  ),
  job(
    'Lo-Fi Bass',
    'edge',
    ['bass amp', 'lo-fi'],
    ['lo-fi', 'indie'],
    ['dusty', 'small'],
    [HIGHS, GAIN, ROOM],
    () => ({ ...eq([-3, 0, 3, 3, 0, -8, -12]), room_blend: 20 }),
  ),
];

const bassPresets = AMPS.filter((amp) => amp.bass).flatMap((amp) =>
  BASS_JOBS.filter((j) => rungOn(amp, j.at) !== null).map((j) =>
    row(
      `${amp.short} ${j.name}`,
      'bass',
      j.kind,
      j.genre,
      j.character,
      j.macros,
      lifted(`${amp.short} ${j.name}`, rigOf(amp, rungOn(amp, j.at), j.set(amp))),
    ),
  ),
);

// ── Other sources: the amp as an effect, each heard through its own phrase ──────────────────
const amp = (name) => AMPS.find((a) => a.name === name);
/** `[name, phrase, type, genre, character, macros, amp, rung, settings]`. */
const OTHER = [
  // Drums.
  [
    'Drum Bus Through A Combo',
    'drums',
    ['drums', 'drum bus'],
    ['indie', 'rock'],
    ['crunchy', 'roomy'],
    [GAIN, MIX, ROOM],
    'Blues Combo',
    'crunch',
    { mix: 50, room_blend: 30 },
  ],
  [
    'Lo-Fi Drum Speaker',
    'drums',
    ['drums', 'lo-fi'],
    ['lo-fi', 'hip-hop'],
    ['dusty', 'small'],
    [GAIN, HIGHS, MIX],
    'Fifties Small Combo',
    'edge',
    { ...cabinet('Small Practice'), ...eq([-6, 0, 3, 3, 0, -6, -12]), mix: 80 },
  ],
  [
    'Trashy Garage Drums',
    'drums',
    ['drums', 'distortion'],
    ['garage', 'punk'],
    ['trashy', 'gritty'],
    [GAIN, MIX, TREBLE],
    'Garage Combo',
    'crunch',
    { mix: 60 },
  ],
  [
    'Fuzzed Breakbeat',
    'drums',
    ['drums', 'fuzz'],
    ['big beat', 'breaks'],
    ['fuzzy', 'wild'],
    [FUZZ, MIX, FUZZ_TONE],
    'Sixties Clean',
    'clean',
    { ...fuzz('Silicon', 60, 55, -16), mix: 45 },
  ],
  [
    'Telephone Drums',
    'drums',
    ['drums', 'eq'],
    ['lo-fi', 'trip-hop'],
    ['thin', 'boxy'],
    [HIGHS, LOWS, MIX],
    'Small Studio Combo',
    'edge',
    { ...eq([-15, -12, -2, 6, 5, -8, -15]), mix: 100 },
  ],
  [
    'Dub Spring Drums',
    'drums',
    ['drums', 'spring reverb'],
    ['dub', 'reggae'],
    ['wet', 'splashy'],
    [SPRING, MIX, GAIN],
    'Sixties Big Clean',
    'clean',
    { ...spring(4, 50), mix: 70, master: 0.69 },
  ],
  [
    'Industrial Drum Grind',
    'drums',
    ['drums', 'distortion'],
    ['industrial', 'ebm'],
    ['crushed', 'aggressive'],
    [GAIN, GATE, MIX],
    'Modern Metal',
    'lead',
    { ...gate(-45), mix: 55 },
  ],
  [
    'Tremolo Drum Loop',
    'drums',
    ['drums', 'tremolo'],
    ['electronic', 'downtempo'],
    ['pulsing', 'warm'],
    [TREMOLO, SPEED, MIX],
    'Fifties Big Combo',
    'edge',
    { ...tremolo(55, 4), mix: 100 },
  ],
  [
    'Room Mic Drum Smash',
    'drums',
    ['drums', 'room'],
    ['rock', 'alternative'],
    ['roomy', 'smashed'],
    [ROOM, SQUASH, MIX],
    'British Crunch',
    'edge',
    { ...compressor(70), room_blend: 60, ...mic('Omni Condenser', 'Cap', 100), mix: 50 },
  ],
  [
    'Octave Drum Thud',
    'drums',
    ['drums', 'octave'],
    ['trap', 'electronic'],
    ['deep', 'thick'],
    [OCTAVE, MIX, BASS],
    'Valve Bass',
    'clean',
    { ...octave('Down', 35), mix: 40 },
  ],
  [
    'Snare Crack Through A Stack',
    'drums',
    ['drums', 'snare'],
    ['rock', 'indie'],
    ['cracking', 'bright'],
    [GAIN, MIX, PRESENCE],
    'British Crunch',
    'crunch',
    { presence: 0.7, mix: 40 },
  ],
  [
    'Kick And Bass Warmth',
    'drums',
    ['drums', 'colour'],
    ['hip-hop', 'soul'],
    ['warm', 'round'],
    [BASS, MIX, GAIN],
    'Sixties Big Clean',
    'edge',
    { ...tone(0.7, 0.5, 0.4), mix: 35 },
  ],
  [
    'Overhead Chime',
    'drums',
    ['drums', 'colour'],
    ['indie', 'britpop'],
    ['shimmering', 'saturated'],
    [TREBLE, MIX, GAIN],
    'Chime Class A',
    'edge',
    { treble: 0.7, mix: 30 },
  ],
  // A voice.
  [
    'Small Amp Vocal Sheen',
    'vocal',
    ['vocal', 'colour'],
    ['pop', 'indie'],
    ['silky', 'saturated'],
    [GAIN, MIX, TREBLE],
    'Small Studio Combo',
    'edge',
    { treble: 0.65, mix: 30 },
  ],
  [
    'Lo-Fi Octave Voice',
    'vocal',
    ['vocal', 'octave'],
    ['lo-fi', 'hip-hop'],
    ['dark', 'dusty'],
    [OCTAVE, HIGHS, MIX],
    'Fifties Small Combo',
    'clean',
    { ...octave('Down', 30), ...eq([-4, 0, 2, 2, 0, -6, -12]) },
  ],
  [
    'Phone Booth Voice',
    'vocal',
    ['vocal', 'eq'],
    ['alternative', 'trip-hop'],
    ['thin', 'distant'],
    [HIGHS, LOWS, ROOM],
    'Garage Combo',
    'clean',
    { ...eq([-15, -15, 0, 6, 6, -15, -15]), room_blend: 35 },
  ],
  [
    'Talking Wah Voice',
    'vocal',
    ['vocal', 'wah'],
    ['funk', 'electronic'],
    ['vocal', 'nasal'],
    [WAH, MIX, GAIN],
    'Sixties Clean',
    'clean',
    { ...wahPedal(55), mix: 70, master: 0.65 },
  ],
  [
    'Megaphone Voice',
    'vocal',
    ['vocal', 'effect'],
    ['rock', 'alternative'],
    ['thin', 'shouted'],
    [HIGHS, GAIN, MIX],
    'Garage Combo',
    'crunch',
    { ...eq([-15, -12, -4, 6, 6, -4, -15]), ...cabinet('Small Practice') },
  ],
  [
    'Bullhorn Distortion',
    'vocal',
    ['vocal', 'distortion'],
    ['punk', 'industrial'],
    ['harsh', 'aggressive'],
    [GAIN, HIGHS, MIX],
    'British Hot Lead',
    'lead',
    { ...eq([-12, -8, 0, 4, 4, -2, -10]) },
  ],
  [
    'Radio Voice Amp',
    'vocal',
    ['vocal', 'lo-fi'],
    ['lo-fi', 'soul'],
    ['vintage', 'nasal'],
    [HIGHS, LOWS, MIX],
    'Small Studio Combo',
    'clean',
    { ...eq([-12, -6, 2, 4, 2, -6, -12]), ...cabinet('1x8 Open') },
  ],
  [
    'Harp Mic Amp',
    'vocal',
    ['vocal', 'blues harp'],
    ['blues', 'chicago blues'],
    ['gritty', 'honky'],
    [GAIN, MID, SPRING],
    'Fifties Big Combo',
    'crunch',
    { ...tone(0.4, 0.7, 0.5), ...spring(1.2, 15), ...mic('Dynamic Vintage', 'Cap', 3) },
  ],
  [
    'Grunge Vocal Grit',
    'vocal',
    ['vocal', 'distortion'],
    ['grunge', 'alternative'],
    ['gritty', 'raw'],
    [GAIN, MIX, MID],
    'Low Voltage Crunch',
    'crunch',
    { mix: 45 },
  ],
  [
    'Spring Vocal Dub',
    'vocal',
    ['vocal', 'spring reverb'],
    ['dub', 'reggae'],
    ['wet', 'vintage'],
    [SPRING, ECHO, MIX],
    'Sixties Clean',
    'clean',
    { ...spring(3.5, 40), ...echo(375, 45, 25), mix: 70, master: 0.69 },
  ],
  [
    'Fuzz Shout',
    'vocal',
    ['vocal', 'fuzz'],
    ['garage', 'noise rock'],
    ['fuzzy', 'wild'],
    [FUZZ, MIX, FUZZ_TONE],
    'Chime Class A',
    'clean',
    { ...fuzz('Germanium', 55, 55, -16), mix: 50 },
  ],
  [
    'Tremolo Voice',
    'vocal',
    ['vocal', 'tremolo'],
    ['indie', 'dream pop'],
    ['pulsing', 'warm'],
    [TREMOLO, SPEED, MIX],
    'Bright Blues Combo',
    'clean',
    { ...tremolo(50, 6), mix: 60, master: 0.69 },
  ],
  [
    'Rockabilly Slap Voice',
    'vocal',
    ['vocal', 'slapback'],
    ['rockabilly', 'rock and roll'],
    ['bouncy', 'vintage'],
    [ECHO, MIX, GAIN],
    'Blues Combo',
    'edge',
    { ...echo(120, 10, 35), mix: 55, master: 0.69 },
  ],
  [
    'Chime Combo Voice',
    'vocal',
    ['vocal', 'colour'],
    ['indie', 'britpop'],
    ['warm', 'saturated'],
    [GAIN, MIX, TREBLE],
    'Chime Class A',
    'edge',
    { mix: 40 },
  ],
  // Keys.
  [
    'Electric Piano Through A Combo',
    'keys',
    ['keys', 'electric piano'],
    ['soul', 'neo soul'],
    ['warm', 'gritty'],
    [GAIN, TREMOLO, SPRING],
    'Bright Blues Combo',
    'edge',
    { ...tremolo(35, 4.5), ...spring(1.2, 12) },
  ],
  [
    'Rock Organ Crunch',
    'keys',
    ['keys', 'organ'],
    ['classic rock', 'blues rock'],
    ['growling', 'crunchy'],
    [GAIN, MID, ROOM],
    'British Crunch',
    'crunch',
    { room_blend: 25 },
  ],
  [
    'Overdriven Organ Stack',
    'keys',
    ['keys', 'organ'],
    ['hard rock', 'prog'],
    ['screaming', 'driven'],
    [GAIN, PRESENCE, ROOM],
    'British Lead',
    'drive',
    { presence: 0.72, room_blend: 30, ...mic('Large Condenser', 'Cap Edge', 50) },
  ],
  [
    'Chime Keys',
    'keys',
    ['keys', 'colour'],
    ['indie', 'britpop'],
    ['bright', 'chiming'],
    [GAIN, TREBLE, SPRING],
    'Chime Bright',
    'edge',
    { ...spring(1.8, 18) },
  ],
  [
    'Tremolo Keys',
    'keys',
    ['keys', 'tremolo'],
    ['soul', 'gospel'],
    ['pulsing', 'warm'],
    [TREMOLO, SPEED, SPRING],
    'Fifties Big Combo',
    'clean',
    { ...tremolo(55, 5), ...spring(1.5, 15) },
  ],
  [
    'Gritty Keys Bark',
    'keys',
    ['keys', 'electric piano'],
    ['funk', 'r&b'],
    ['barking', 'gritty'],
    [GAIN, SQUASH, ROOM],
    'Small Studio Combo',
    'crunch',
    { ...compressor(40), room_blend: 15 },
  ],
  [
    'Synth Through A Stack',
    'keys',
    ['keys', 'synth'],
    ['synthwave', 'industrial'],
    ['huge', 'driven'],
    [GAIN, DOUBLE, MIX],
    'Modern High Gain',
    'lead',
    { ...doubler(100, 45), mix: 70 },
  ],
  [
    'Fuzz Keys',
    'keys',
    ['keys', 'fuzz'],
    ['psychedelic', 'garage'],
    ['fuzzy', 'wild'],
    [FUZZ, FUZZ_TONE, MIX],
    'Small Studio Combo',
    'clean',
    { ...fuzz('Silicon', 55, 50, -16), mix: 60, master: 0.69 },
  ],
  [
    'Small Speaker Keys',
    'keys',
    ['keys', 'lo-fi'],
    ['lo-fi', 'chillhop'],
    ['dusty', 'small'],
    [HIGHS, ROOM, MIX],
    'Fifties Small Combo',
    'clean',
    { ...cabinet('Small Practice'), ...eq([-6, 0, 2, 2, 0, -5, -10]), room_blend: 20 },
  ],
  [
    'Spring Keys Dub',
    'keys',
    ['keys', 'spring reverb'],
    ['dub', 'reggae'],
    ['wet', 'splashy'],
    [SPRING, ECHO, MIX],
    'Sixties Big Clean',
    'clean',
    { ...spring(3, 40), ...echo(375, 40, 22) },
  ],
  [
    'Chorus Keys Combo',
    'keys',
    ['keys', 'chorus'],
    ['eighties', 'city pop'],
    ['shimmering', 'wide'],
    [CHORUS, GAIN, SPRING],
    'Small Studio Combo',
    'clean',
    { ...chorus(0.7, 3, 45), ...spring(1.5, 15) },
  ],
  [
    'Jazz Combo Keys',
    'keys',
    ['keys', 'colour'],
    ['jazz', 'lounge'],
    ['round', 'warm'],
    [TREBLE, ROOM, MIX],
    'Dark Jazz Clean',
    'clean',
    { ...mic('Ribbon', 'Cap Edge', 12), room_blend: 20 },
  ],
  [
    'Swirling Organ Grit',
    'keys',
    ['keys', 'organ'],
    ['blues rock', 'soul'],
    ['swirling', 'gritty'],
    [CHORUS, GAIN, MIX],
    'British Crunch',
    'edge',
    { ...chorus(6, 2, 50) },
  ],
  [
    'Funk Keys Auto Wah',
    'keys',
    ['keys', 'auto wah'],
    ['funk', 'disco'],
    ['quacky', 'tight'],
    [WAH_RANGE, SQUASH, MIX],
    'Small Studio Combo',
    'clean',
    { ...wahAuto(65), ...compressor(45) },
  ],
  [
    'Synth Through A Big Combo',
    'keys',
    ['keys', 'synth'],
    ['rock', 'synth-pop'],
    ['crunchy', 'big'],
    [GAIN, MIX, ROOM],
    'Fifties Big Combo',
    'crunch',
    { room_blend: 25, mix: 80 },
  ],
  // A mix.
  [
    'Parallel Amp Glue',
    'mix',
    ['mix', 'colour'],
    ['rock', 'pop'],
    ['glued', 'warm'],
    [MIX, GAIN, BASS],
    'Sixties Big Clean',
    'edge',
    { mix: 25 },
  ],
  [
    'Cassette Combo Mix',
    'mix',
    ['mix', 'lo-fi'],
    ['lo-fi', 'chillwave'],
    ['wobbly', 'dusty'],
    [TREMOLO, HIGHS, MIX],
    'Small Studio Combo',
    'clean',
    {
      ...cabinet('Small Practice'),
      ...tremolo(10, 0.8),
      ...eq([-4, 0, 1, 1, 0, -4, -9]),
      mix: 100,
    },
  ],
  [
    'Mix Through A Small Combo',
    'mix',
    ['mix', 'colour'],
    ['lo-fi', 'indie'],
    ['saturated', 'boxy'],
    [GAIN, MIX, ROOM],
    'Small Studio Combo',
    'edge',
    { mix: 35 },
  ],
  [
    'Lo-Fi Mix Speaker',
    'mix',
    ['mix', 'lo-fi'],
    ['lo-fi', 'hip-hop'],
    ['dusty', 'small'],
    [HIGHS, MIX, ROOM],
    'Fifties Small Combo',
    'clean',
    { ...cabinet('Small Practice'), ...eq([-6, -2, 2, 2, 0, -4, -10]), mix: 100 },
  ],
  [
    'Crunchy Mix Bus',
    'mix',
    ['mix', 'distortion'],
    ['rock', 'garage'],
    ['crunchy', 'loud'],
    [GAIN, MIX, MID],
    'British Crunch',
    'crunch',
    { mix: 30 },
  ],
  [
    'Radio Mix',
    'mix',
    ['mix', 'eq'],
    ['lo-fi', 'pop'],
    ['thin', 'nasal'],
    [HIGHS, LOWS, MIX],
    'Small Studio Combo',
    'clean',
    { ...eq([-15, -10, 0, 5, 3, -8, -15]) },
  ],
  [
    'Warm Valve Mix',
    'mix',
    ['mix', 'colour'],
    ['soul', 'jazz'],
    ['warm', 'round'],
    [GAIN, MIX, TREBLE],
    'Sixties Big Clean',
    'clean',
    { ...cabinet('No Cabinet'), mix: 60 },
  ],
  [
    'Trashed Mix Fuzz',
    'mix',
    ['mix', 'fuzz'],
    ['noise rock', 'industrial'],
    ['fuzzy', 'wild'],
    [FUZZ, MIX, FUZZ_TONE],
    'Garage Combo',
    'clean',
    { ...fuzz('Germanium', 55, 50, -16), mix: 35 },
  ],
].map(([name, phrase, kind, genre, character, macros, ampName, rung, settings]) => {
  const chosen = amp(ampName);
  if (!chosen.ladder[rung]) throw new Error(`${ampName} has no ${rung} rung`);
  return row(
    name,
    phrase,
    ['guitar amp', ...kind],
    genre,
    character,
    macros,
    lifted(name, rigOf(chosen, rung, settings)),
  );
});

/**
 * ⛔ **Heard by the gate as another, taken out** — each with the preset it rendered as
 * (`[name, heard as]`).
 */
const HEARD_AS_COPIES = [
  // Two British stacks at their lead rung, the same shred rig: one sound.
  ['Low Voltage Shred Lead', 'British Shred Lead'],
  // Two British stacks clean at a whisper of gain: one sound.
  ['Low Voltage Warm Clean', 'British Warm Clean'],
  ['Low Voltage Jazz Clean', 'British Jazz Clean'],
  ['Low Voltage Worship Pad Clean', 'British Worship Pad Clean'],
  // A saturated head flattens what is set before it: a groove-metal scoop, a chug's clean boost
  // and a neo-classical treble boost are heard as the plain metal rhythm or shred lead.
  ['Crunch Amp Groove Metal Rhythm', 'Crunch Amp Metal Rhythm'],
  ['High Gain Amp Groove Metal Rhythm', 'High Gain Amp Metal Rhythm'],
  ['British Lead Tight Chug', 'British Lead Metal Rhythm'],
  ['Hot British Groove Metal Rhythm', 'Hot British Metal Rhythm'],
  ['Smooth Neo Classical Lead', 'Smooth Shred Lead'],
  ['Modern Neo Classical Lead', 'Modern Shred Lead'],
  ['Modern Tight Chug', 'Modern Metal Rhythm'],
  ['Modern Groove Metal Rhythm', 'Modern Metal Rhythm'],
  ['Modern Metal Death Metal Rhythm', 'Modern Djent Rhythm'],
  ['Modern Metal Groove Metal Rhythm', 'Modern Metal Metal Rhythm'],
  ['Tight Modern Tight Chug', 'Tight Modern Metal Rhythm'],
  ['Mix Through A Small Combo', 'Small Amp Vocal Sheen'],
  // Heard alike once level-matched (the gate compares levels): a British stack clean at a whisper
  // of gain, brown supply or not, and two warm cleans through a dark ribbon.
  ['Low Voltage Chorus Clean', 'British Chorus Clean'],
  ['Low Voltage Vibrato Clean', 'British Vibrato Clean'],
  ['Bright Blues Warm Clean', 'Sixties Big Warm Clean'],
];

/**
 * ⛔ **Cut to the count by the gate's own distance**, the closest pair first: each with the
 * preset it came nearest (`[name, nearest]`).
 */
const LEAST_DISTINCT = [
  // 1,518 distinct after the copies: the eighteen closest pairs cut, each with its distance in
  // the gate's units (under 1 is a copy). The library's nearest pair is then about 1.27 apart.
  ['Low Voltage Clean Arpeggio Echo', 'British Clean Arpeggio Echo'], // 1.02
  ['Garage Combo Lo-Fi Bedroom', 'Fifties Small Lo-Fi Bedroom'], // 1.03
  ['Low Voltage Psychedelic Fuzz Wah', 'British Psychedelic Fuzz Wah'], // 1.04
  ['Low Voltage Clean Rhythm', 'British Clean Rhythm'], // 1.04
  ['Low Voltage Post Rock Swell', 'British Post Rock Swell'], // 1.04
  ['Low Voltage Slapback Clean', 'British Slapback Clean'], // 1.05
  ['Low Voltage Wide Doubled Clean', 'British Wide Doubled Clean'], // 1.05
  ['Saturated Groove Metal Rhythm', 'Saturated Metal Rhythm'], // 1.06
  ['Chime Bright Warm Clean', 'Chime Warm Clean'], // 1.12
  ['Low Voltage Tremolo Clean', 'British Tremolo Clean'], // 1.13
  ['Sixties Big Lo-Fi Bedroom', 'Sixties Lo-Fi Bedroom'], // 1.16
  ['Low Voltage Clean Octave Up', 'British Clean Octave Up'], // 1.16
  ['Low Voltage Funk Clean', 'British Funk Clean'], // 1.19
  ['Low Voltage Country Twang', 'British Country Twang'], // 1.21
  ['Tight Modern Drop Tuned Chug', 'Modern Shred Lead'], // 1.24
  ['Tight Modern Groove Metal Rhythm', 'Tight Modern Metal Rhythm'], // 1.24
  ['Bright Blues Jazz Clean', 'Sixties Big Jazz Clean'], // 1.26
  ['Smooth Groove Metal Rhythm', 'Smooth Metal Rhythm'], // 1.27
];

/**
 * ⛔ **Out of the level match's reach, taken out** — each with why. A Handscore voicing's master
 * is a power drive (+6 dB at most), not a pot, so a voicing cannot lift what its clean rung and
 * its effects cost.
 */
const OUT_OF_REACH = [
  [
    'Crunch Amp Worship Pad Clean',
    'its clean rung is the guitar 24 dB down, its three wet effects take 9 dB more, and the voicing lifts 6 at most',
  ],
];

export const CANDIDATES = [...guitarPresets, ...bassPresets, ...OTHER];

export default {
  device: 'guitar_amp',
  category: 'guitar',
  count: 1500,
  controls: CONTROLS,
  dry: { mix: 0 },
  note: "Wavelyne Guitar Amp's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -24, max: 24 },
  presets: without(without(without(CANDIDATES, OUT_OF_REACH), HEARD_AS_COPIES), LEAST_DISTINCT),
};

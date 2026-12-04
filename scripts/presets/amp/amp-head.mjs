/**
 * ⛔ **Wavelyne Amp Head's factory library** — the head alone, as it leaves the speaker jack,
 * on a clean guitar (a bass head on a bass): the job a head is opened for, before a cabinet.
 *
 * ⚠ **Short of its register row's count, and why** (`short` below). The row that sets the bar
 * (`guitar-rig`, 1,500, provisional) is an amp suite's whole-rack count: it names this device
 * because the suite's amp features land here, not because the suite ships 1,500 settings of one
 * head. What a head offers is its circuit at each gain it does something at, its tone stack
 * voiced four ways, and its power section (cranked, triode, class A, a low wall voltage, a
 * diode supply, a cold and a hot bias, the bias tremolo). Past those a preset is a knob nudged:
 * a sweep, not a sound. ⚠ The high-gain heads saturate a guitar at any gain (measured: their
 * gain steps are near-copies of each other above the first), so they carry their rungs only
 * where the gate hears them apart, and their variety is in their tone and their power section.
 *
 * ⛔ **The head alone**: no cabinet, so a preset is what the head's own circuit does. An
 * amp-and-cabinet sound is a chain preset (the Amp Head into Wavelyne Cabinet), a separate
 * feature — the Guitar Amp holds the whole rig in one device.
 *
 * ⚠ Choice controls are set by their index, read from the panel's own words: the model (Classic
 * Head first), power Pentode 0 / Triode 1, class A 0 / AB 1, the rectifier, the mains.
 */

import { choiceIn, controlsOf, rangesOf } from './controls.mjs';
import { HEADS } from './heads.mjs';
import { knob, row, without } from './row.mjs';

const BLOCK = controlsOf('AMP_HEAD_PARAMS');
const CONTROLS = rangesOf('AMP_HEAD_PARAMS');
const pick = (id, label) => choiceIn(BLOCK, id, label);

const GAIN = knob('Gain', 'gain');
const BASS = knob('Bass', 'bass');
const MID = knob('Mid', 'mid');
const TREBLE = knob('Treble', 'treble');
const PRESENCE = knob('Presence', 'presence');
const MASTER = knob('Master', 'master');
const SAG = knob('Sag', 'sag');
const BIAS = knob('Bias', 'bias');
const BRIGHT = knob('Bright', 'bright');
const VOLTAGE = knob('Voltage', 'voltage');
const TREMOLO = knob('Tremolo', 'tremolo_depth');
const SPEED = knob('Speed', 'tremolo_rate');

/**
 * ⛔ **The heads**: the panel's own Classic Head (its gain ladder read from the same probe, on
 * its own dB scale), then the twenty-five, whose gain is the pot × 48 dB.
 */
const MODELS = [
  {
    name: 'Classic Head',
    short: 'Classic',
    family: 'british',
    bass: false,
    head: { clean: null, edge: 0.05, crunch: 0.3, drive: 0.75, lead: null, high: null },
    home: 'crunch',
  },
  ...HEADS,
].map((head) => ({ ...head, ladder: head.head, model: pick('model', head.name) }));

/** The families that stay clean, break up gently, or chime: where a tremolo belongs. */
const GENTLE = new Set(['clean', 'vintage', 'chime', 'blues', 'bass']);

/** A rung's preset: its name and character. */
const RUNG_JOBS = {
  clean: ['Clean', ['clean', 'headroom'], ['clean amp']],
  edge: ['Edge Of Breakup', ['dynamic', 'gritty'], ['edge of breakup']],
  crunch: ['Crunch', ['crunchy', 'classic'], ['crunch']],
  drive: ['Drive', ['driven', 'thick'], ['overdrive']],
  lead: ['Lead', ['singing', 'saturated'], ['lead']],
  high: ['Full Gain', ['saturated', 'aggressive'], ['high gain']],
};

/**
 * ⛔ **The jobs set at a head's home rung**: its tone stack voiced, then its power section —
 * `[name, type, character, macros, settings]`.
 */
const VOICED = [
  [
    'Bright',
    ['voicing'],
    ['bright', 'cutting'],
    [TREBLE, BRIGHT, PRESENCE],
    { treble: 0.78, presence: 0.72, bright: 0.9 },
  ],
  [
    'Dark',
    ['voicing'],
    ['dark', 'smooth'],
    [TREBLE, PRESENCE, BASS],
    { treble: 0.22, presence: 0.25, bright: 0, bass: 0.6, master: 6 },
  ],
  [
    'Scooped',
    ['voicing'],
    ['scooped', 'heavy'],
    [MID, BASS, TREBLE],
    { mid: 0.12, bass: 0.72, treble: 0.68 },
  ],
  [
    'Mid Push',
    ['voicing'],
    ['mid-forward', 'focused'],
    [MID, BASS, TREBLE],
    { mid: 0.88, bass: 0.38, treble: 0.5 },
  ],
  // ⚠ The power section's own jobs push its master, so the power section is working: at the
  // master's middle it plays clean, and a triode switch, a class or a bias changed nothing the
  // gate could hear (measured: bit for bit the same render on four heads).
  [
    'Cranked Power Section',
    ['power amp'],
    ['cranked', 'compressed'],
    [MASTER, SAG, GAIN],
    { master: 18 },
  ],
  [
    'Triode Half Power',
    ['power amp'],
    ['soft', 'vintage'],
    [MASTER, GAIN, SAG],
    { power: 1, master: 12 },
  ],
  [
    'Class A Power',
    ['power amp'],
    ['harmonic', 'warm'],
    [MASTER, BIAS, GAIN],
    { class: 0, master: 12 },
  ],
  [
    'Low Wall Voltage',
    ['power amp'],
    ['spongy', 'brown'],
    [VOLTAGE, SAG, GAIN],
    { voltage: 82, rectifier: 1, sag: 0.85, master: 10 },
  ],
  [
    'Diode Supply Tight',
    ['power amp'],
    ['tight', 'punchy'],
    [SAG, MASTER, GAIN],
    { rectifier: 2, sag: 0.05, supply: 0.95, master: 10 },
  ],
  [
    'Cold Bias',
    ['power amp'],
    ['raspy', 'crossover'],
    [BIAS, MASTER, GAIN],
    { bias: 0.08, master: 10 },
  ],
  ['Hot Bias', ['power amp'], ['warm', 'full'], [BIAS, MASTER, GAIN], { bias: 0.95, master: 10 }],
];

/** The bias tremolo, on the heads that stay clean or break up gently. */
const TREMOLOS = [
  [
    'Slow Tremolo',
    ['tremolo'],
    ['pulsing', 'hypnotic'],
    [TREMOLO, SPEED, GAIN],
    { tremolo_depth: 60, tremolo_rate: 3 },
  ],
  [
    'Fast Tremolo',
    ['tremolo'],
    ['choppy', 'vintage'],
    [TREMOLO, SPEED, GAIN],
    { tremolo_depth: 50, tremolo_rate: 8.5 },
  ],
];

/** The genres a head's family is heard in. */
const GENRES = {
  clean: ['jazz', 'country'],
  vintage: ['blues', 'rock and roll'],
  chime: ['britpop', 'indie'],
  british: ['classic rock', 'hard rock'],
  blues: ['blues', 'soul'],
  lead: ['rock', 'fusion'],
  'high gain': ['metal', 'hard rock'],
  bass: ['rock', 'funk'],
};

/**
 * ⛔ **A preset the Output trim cannot reach, lifted at the Master** (dB): a head's clean rung
 * at a low gain is 20–24 dB under the window, and the level match trims only within 20 dB (a
 * preset further out is taken as broken, not quiet). The head's own master volume, as a player
 * turns it up, solved on the pot's audio taper for all but the last 17 dB, read from the gate's
 * own renderer; the trim does the rest.
 */
const LIFTS = {
  'Fifties Small Clean': 4.9,
  'Fifties Big Clean': 5.2,
  'British Clean': 5.4,
  'Small Studio Clean': 7.2,
  'Garage Combo Clean': 3.9,
  'Bright Blues Clean': 4.6,
  'Valve Bass Slow Tremolo': 3.8,
  'Overdriven Bass Edge Of Breakup': 4.7,
  'Overdriven Bass Slow Tremolo': 4.1,
};
/** A preset's settings with its lift, unless it sets its own master. */
const lifted = (name, set) =>
  LIFTS[name] === undefined || 'master' in set ? set : { ...set, master: LIFTS[name] };

/** The rungs a head reaches without an input trim, cleanest first. */
const rungsOf = (head) =>
  Object.entries(head.ladder)
    .filter(([, gain]) => gain !== null && gain !== undefined)
    .map(([rung]) => rung);

const presets = MODELS.flatMap((head) => {
  const phrase = head.bass ? 'bass' : 'guitar';
  const kind = head.bass ? 'bass amp head' : 'amp head';
  const genre = GENRES[head.family];
  const home = head.ladder[head.home] ?? head.ladder[rungsOf(head).at(-1)];
  const at = (gain) => ({ model: head.model, gain: Math.round(gain * 48 * 10) / 10 });
  const ladder = rungsOf(head).map((rung) => {
    const [name, character, types] = RUNG_JOBS[rung];
    return row(
      `${head.short} ${name}`,
      phrase,
      [kind, ...types],
      genre,
      character,
      [GAIN, TREBLE, MASTER],
      lifted(`${head.short} ${name}`, at(head.ladder[rung])),
    );
  });
  const voiced = [...VOICED, ...(GENTLE.has(head.family) ? TREMOLOS : [])].map(
    ([name, types, character, macros, settings]) =>
      row(
        `${head.short} ${name}`,
        phrase,
        [kind, ...types],
        genre,
        character,
        macros,
        lifted(`${head.short} ${name}`, { ...at(home), ...settings }),
      ),
  );
  return [...ladder, ...voiced];
});

/**
 * ⛔ **Heard by the gate as another, taken out** — each with the preset it rendered as
 * (`[name, heard as]`). ⚠ Most are the power section's finer settings: a cold and a hot bias, a
 * class A switch and a diode supply that the gate cannot tell apart on a head whose power section
 * is barely working, or on a high-gain head whose preamp saturates before the power section has
 * anything to add; and the high-gain heads' own voicings, which their saturation flattens (alone,
 * with no cabinet, a full-gain Modern head is 0.15 from a full-gain British Lead).
 */
const HEARD_AS_COPIES = [
  ['Fifties Small Cold Bias', 'Fifties Small Diode Supply Tight'],
  ['Fifties Small Hot Bias', 'Fifties Small Diode Supply Tight'],
  ['Fifties Big Hot Bias', 'Fifties Big Cold Bias'],
  ['Sixties Low Wall Voltage', 'Sixties Triode Half Power'],
  ['Chime Hot Bias', 'Chime Cold Bias'],
  ['Chime Bright Hot Bias', 'Chime Bright Cold Bias'],
  ['British Lead Cold Bias', 'British Lead Triode Half Power'],
  ['British Lead Hot Bias', 'British Lead Class A Power'],
  ['Hot British Full Gain', 'British Lead Full Gain'],
  ['Hot British Mid Push', 'British Lead Full Gain'],
  ['Hot British Cranked Power Section', 'British Lead Full Gain'],
  ['Hot British Cold Bias', 'Hot British Cranked Power Section'],
  ['Hot British Hot Bias', 'Hot British Full Gain'],
  ['Smooth Class A Power', 'Smooth Cranked Power Section'],
  ['Smooth Cold Bias', 'Smooth Cranked Power Section'],
  ['Smooth Hot Bias', 'Smooth Class A Power'],
  ['Studio Hot Bias', 'Studio Cold Bias'],
  ['Modern Full Gain', 'British Lead Full Gain'],
  ['Modern Mid Push', 'Modern Full Gain'],
  ['Modern Cranked Power Section', 'Modern Full Gain'],
  ['Modern Class A Power', 'Modern Full Gain'],
  ['Modern Cold Bias', 'Modern Full Gain'],
  ['Modern Hot Bias', 'Modern Full Gain'],
  ['Modern Metal Mid Push', 'Modern Metal Full Gain'],
  ['Modern Metal Cranked Power Section', 'Modern Metal Full Gain'],
  ['Modern Metal Class A Power', 'Modern Metal Full Gain'],
  ['Modern Metal Cold Bias', 'Modern Metal Full Gain'],
  ['Modern Metal Hot Bias', 'Modern Metal Full Gain'],
  ['Saturated Cold Bias', 'Saturated Triode Half Power'],
  ['Saturated Hot Bias', 'Saturated Class A Power'],
  ['Tight Modern Dark', 'Modern Metal Cranked Power Section'],
  ['Tight Modern Mid Push', 'Tight Modern Full Gain'],
  ['Tight Modern Cranked Power Section', 'Tight Modern Full Gain'],
  ['Tight Modern Class A Power', 'Tight Modern Cranked Power Section'],
  ['Tight Modern Cold Bias', 'Tight Modern Full Gain'],
  ['Tight Modern Hot Bias', 'Tight Modern Cranked Power Section'],
  ['Small Studio Cold Bias', 'Small Studio Diode Supply Tight'],
  ['Garage Combo Cold Bias', 'Garage Combo Diode Supply Tight'],
  ['Garage Combo Hot Bias', 'Garage Combo Diode Supply Tight'],
  ['Valve Bass Class A Power', 'Valve Bass Triode Half Power'],
  ['Valve Bass Cold Bias', 'Valve Bass Diode Supply Tight'],
  ['Valve Bass Hot Bias', 'Valve Bass Diode Supply Tight'],
  ['Big Bass Class A Power', 'Big Bass Triode Half Power'],
  ['Big Bass Low Wall Voltage', 'Big Bass Triode Half Power'],
  ['Big Bass Cold Bias', 'Big Bass Diode Supply Tight'],
  ['Big Bass Hot Bias', 'Big Bass Diode Supply Tight'],
  ['Overdriven Bass Diode Supply Tight', 'Overdriven Bass Triode Half Power'],
  ['Overdriven Bass Cold Bias', 'Overdriven Bass Diode Supply Tight'],
  ['Overdriven Bass Hot Bias', 'Overdriven Bass Triode Half Power'],
  // ⚠ Heard alike once level-matched: the gate compares levels, so two settings that differed
  // mostly in loudness are one sound at one loudness.
  ['Classic Cold Bias', 'Classic Triode Half Power'],
  ['Classic Hot Bias', 'Classic Class A Power'],
  ['Fifties Small Triode Half Power', 'Fifties Small Cranked Power Section'],
  ['Fifties Small Class A Power', 'Fifties Small Edge Of Breakup'],
  ['Fifties Small Diode Supply Tight', 'Fifties Small Edge Of Breakup'],
  ['Chime Bright Class A Power', 'Chime Bright Triode Half Power'],
  ['Chime Bright Low Wall Voltage', 'Chime Bright Cranked Power Section'],
  ['British Lead Class A Power', 'British Lead Triode Half Power'],
  ['Hot British Triode Half Power', 'British Lead Full Gain'],
  ['Hot British Class A Power', 'British Lead Full Gain'],
  ['Hot British Low Wall Voltage', 'British Lead Full Gain'],
  ['Hot British Diode Supply Tight', 'Hot British Triode Half Power'],
  ['Blues Combo Triode Half Power', 'Blues Combo Lead'],
  ['Blues Combo Hot Bias', 'Blues Combo Cold Bias'],
  ['Smooth Triode Half Power', 'Smooth Cranked Power Section'],
  ['Smooth Low Wall Voltage', 'Smooth Cranked Power Section'],
  ['Smooth Diode Supply Tight', 'Smooth Triode Half Power'],
  ['Modern Triode Half Power', 'British Lead Full Gain'],
  ['Modern Low Wall Voltage', 'Modern Triode Half Power'],
  ['Modern Diode Supply Tight', 'British Lead Full Gain'],
  ['Modern Metal Triode Half Power', 'Modern Metal Full Gain'],
  ['Modern Metal Low Wall Voltage', 'Modern Metal Full Gain'],
  ['Modern Metal Diode Supply Tight', 'Modern Metal Full Gain'],
  ['Saturated Class A Power', 'Saturated Triode Half Power'],
  ['Saturated Low Wall Voltage', 'Saturated Cranked Power Section'],
  ['Tight Modern Triode Half Power', 'Tight Modern Full Gain'],
  ['Tight Modern Low Wall Voltage', 'Tight Modern Triode Half Power'],
  ['Tight Modern Diode Supply Tight', 'Tight Modern Full Gain'],
  ['Dark Jazz Low Wall Voltage', 'Dark Jazz Triode Half Power'],
  ['Dark Jazz Hot Bias', 'Dark Jazz Class A Power'],
  ['Garage Combo Class A Power', 'Garage Combo Crunch'],
  ['Garage Combo Diode Supply Tight', 'Garage Combo Crunch'],
  ['Vintage Bright Class A Power', 'Vintage Bright Triode Half Power'],
  ['Vintage Bright Hot Bias', 'Vintage Bright Triode Half Power'],
  ['Valve Bass Cranked Power Section', 'Valve Bass Clean'],
  ['Valve Bass Triode Half Power', 'Valve Bass Clean'],
  ['Valve Bass Diode Supply Tight', 'Valve Bass Clean'],
  ['Big Bass Cranked Power Section', 'Big Bass Clean'],
  ['Big Bass Triode Half Power', 'Big Bass Clean'],
  ['Big Bass Diode Supply Tight', 'Big Bass Clean'],
  ['Overdriven Bass Triode Half Power', 'Overdriven Bass Crunch'],
  ['Overdriven Bass Class A Power', 'Overdriven Bass Crunch'],
];

export default {
  device: 'amp_head',
  category: 'guitar',
  count: 1500,
  short:
    "the register's 1,500 is an amp suite's whole-rack count; a head's own jobs are its circuit at each gain it does something at, its tone stack voiced, and its power section — past those a preset is a knob nudged",
  controls: CONTROLS,
  dry: {},
  note: "Wavelyne Amp Head's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -36, max: 12, default: -12 },
  presets: without(presets, HEARD_AS_COPIES),
};

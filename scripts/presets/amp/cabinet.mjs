/**
 * ⛔ **Wavelyne Cabinet's factory library** — the cabinet and its microphones, on a clean
 * guitar (a bass cabinet on a bass), the job a cabinet is opened for.
 *
 * ⚠ **Short of its register row's count, and why** (`short` below). The row that sets the bar
 * (`guitar-rig`, 1,500, provisional) is an amp suite's whole-rack count: it names this device
 * because the suite's cabinet features land here, not because the suite ships 1,500 cabinet
 * settings. What a cabinet offers a producer is a box and where the microphones stand, so the
 * library is each of the twenty-six boxes with the setups an engineer reaches for — close on the
 * cap, on the edge, on the cone, a ribbon, a blend, a room, a pair, three microphones, a second
 * box — and the Custom panel's own speakers. Past those, a preset would be one microphone moved a
 * few centimetres: a sweep, not a sound, and THE FLAGSHIP STANDARD never pads.
 *
 * Every setup is heard through its source: the guitar cabinets through the guitar phrase (a
 * clean double-tracked DI, so the box is the whole tone), the bass cabinets through the bass
 * phrase. ⛔ No impulse response anywhere — the boxes and the microphones are filters (TASK-648).
 *
 * ⚠ Choice controls are set by their index, read from the panel's own words
 * (`amp/controls.mjs`'s `choiceIn`): the cabinet (Custom first), the microphones (Off first for
 * microphones 2 to 8), the positions (Cap, Cap Edge, Cone), the rooms (Small, Large).
 */

import { choiceIn, controlsOf, rangesOf } from './controls.mjs';
import { knob, row } from './row.mjs';

const BLOCK = controlsOf('CABINET_PARAMS');
const CONTROLS = rangesOf('CABINET_PARAMS');
const cabinetOf = (name) => choiceIn(BLOCK, 'cabinet', name);
const micOf = (name) => choiceIn(BLOCK, 'mic_type', name);
/** An extra microphone's choice: Off first, so the sixteen sit one later. */
const extraOf = (name) => choiceIn(BLOCK, 'mic2', name);
const POSITION = { cap: 0, edge: 1, cone: 2 };

const DISTANCE = knob('Mic Distance', 'mic_distance');
const ROOM = knob('Room', 'room_blend');
const TREBLE = knob('Treble', 'treble');
const BASS = knob('Bass', 'bass');
const AXIS = knob('Off Axis', 'mic_axis');
const SECOND = knob('Second Mic', 'mic2_level');
const THIRD = knob('Room Mic', 'mic3_level');
const LOW_CUT = knob('Low Cut', 'low_cut');
const DRIVER = knob('Driver Size', 'driver_size');
const BREAK_UP = knob('Break-Up', 'break_up');
const DAMPING = knob('Damping', 'damping');
const PORT = knob('Port Tune', 'port_tune');

/** ⛔ An extra microphone (2 … 8): which, where, how far, how loud, its pan and the rest. */
function extra(n, mic, position, distance, level, more = {}) {
  const at = (key) => `mic${n}_${key}`;
  return {
    [`mic${n}`]: extraOf(mic),
    [at('position')]: POSITION[position],
    [at('distance')]: distance,
    [at('level')]: level,
    ...(more.pan !== undefined ? { [at('pan')]: more.pan } : {}),
    ...(more.delay !== undefined ? { [at('delay')]: more.delay } : {}),
    ...(more.inverted ? { [at('polarity')]: 1 } : {}),
    ...(more.cabinet ? { [at('cabinet')]: cabinetOf(more.cabinet) } : {}),
  };
}

/** The first microphone: which, where, how far. */
const first = (mic, position, distance) => ({
  mic_type: micOf(mic),
  mic_position: POSITION[position],
  mic_distance: distance,
});

/**
 * ⛔ **The guitar cabinets**, each with the genres its box is heard in and the box its
 * two-cabinet blend reaches for (an open back beside a sealed one, and the other way round).
 */
const GUITAR_CABINETS = [
  ['1x8 Open', ['lo-fi', 'blues'], '2x12 Closed'],
  ['1x10 Open', ['blues', 'indie'], '4x12 Vintage'],
  ['1x12 Open', ['blues', 'country'], '4x12 Vintage'],
  ['1x12 Closed', ['rock', 'indie'], '1x12 Open'],
  ['2x10 Open', ['surf', 'country'], '4x12 Closed'],
  ['2x12 Open', ['pop', 'indie'], '2x12 Closed'],
  ['2x12 Closed', ['rock', 'alternative'], '2x12 Open'],
  ['4x10 Open', ['blues', 'rockabilly'], '4x12 Vintage'],
  ['4x10 Closed', ['rock', 'funk'], '1x12 Open'],
  ['4x12 Closed', ['rock', 'metal'], '2x12 Open'],
  ['4x12 Slant', ['hard rock', 'metal'], '1x12 Open'],
  ['4x12 Vintage', ['classic rock', 'blues'], '2x12 Alnico'],
  ['4x12 Modern', ['metal', 'metalcore'], '4x12 Vintage'],
  ['1x15 Open', ['jazz', 'country'], '1x12 Closed'],
  ['2x12 Alnico', ['pop', 'britpop'], '4x12 Closed'],
  ['1x12 Alnico', ['indie', 'britpop'], '2x12 Closed'],
  ['Small Practice', ['lo-fi', 'garage'], '1x12 Open'],
  ['2x12 Ported', ['rock', 'pop'], '2x12 Open'],
];

/**
 * ⛔ **The setups a guitar cabinet is miked with** — each a different place for the microphones,
 * never one moved a little: `[name, type tags, character, macros, settings, its blend?]`.
 * `blend` is filled with the cabinet's own contrasting box.
 */
const GUITAR_SETUPS = [
  [
    'Close Dynamic',
    ['close mic'],
    ['bright', 'focused'],
    [DISTANCE, TREBLE, ROOM],
    () => ({ ...first('Dynamic', 'cap', 2), room_blend: 0 }),
  ],
  [
    'Edge Dynamic',
    ['close mic'],
    ['balanced', 'punchy'],
    [DISTANCE, ROOM, TREBLE],
    () => ({ ...first('Dynamic', 'edge', 3), room_blend: 5, low_cut: 80 }),
  ],
  [
    'Cone Dynamic',
    ['close mic'],
    ['dark', 'thick'],
    [DISTANCE, TREBLE, BASS],
    () => ({ ...first('Dynamic', 'cone', 4), room_blend: 5 }),
  ],
  [
    'Figure Eight',
    ['close mic', 'ribbon'],
    ['smooth', 'warm'],
    [DISTANCE, ROOM, TREBLE],
    () => ({ ...first('Ribbon', 'edge', 12), room_blend: 12 }),
  ],
  [
    'Dynamic And Figure Eight',
    ['blend', 'two mics'],
    ['full', 'balanced'],
    [SECOND, DISTANCE, ROOM],
    () => ({
      ...first('Dynamic', 'edge', 2),
      room_blend: 6,
      ...extra(2, 'Ribbon', 'cap', 10, -3),
    }),
  ],
  [
    'Room Condenser',
    ['room mic'],
    ['roomy', 'open'],
    [ROOM, DISTANCE, LOW_CUT],
    () => ({ ...first('Large Condenser', 'edge', 60), room_blend: 40, room: 1 }),
  ],
  [
    'Far Room',
    ['room mic'],
    ['distant', 'spacious'],
    [ROOM, DISTANCE, TREBLE],
    () => ({ ...first('Omni Condenser', 'cap', 120), room_blend: 70, room: 1, low_cut: 90 }),
  ],
  [
    'Bright Dynamic',
    ['close mic'],
    ['cutting', 'aggressive'],
    [TREBLE, DISTANCE, LOW_CUT],
    () => ({ ...first('Dynamic Bright', 'cap', 2), room_blend: 0, low_cut: 100, treble: 2 }),
  ],
  [
    'Vintage Dynamic',
    ['close mic'],
    ['honky', 'vintage'],
    [DISTANCE, TREBLE, ROOM],
    () => ({ ...first('Dynamic Vintage', 'edge', 3), room_blend: 8 }),
  ],
  [
    'Tube Condenser',
    ['close mic', 'condenser'],
    ['warm', 'rich'],
    [DISTANCE, ROOM, BASS],
    () => ({ ...first('Tube Condenser', 'cone', 18), room_blend: 18 }),
  ],
  [
    'Off Axis',
    ['close mic'],
    ['mellow', 'soft'],
    [AXIS, DISTANCE, TREBLE],
    () => ({ ...first('Dynamic', 'cap', 3), mic_axis: 50, room_blend: 4 }),
  ],
  [
    'Stereo Pair',
    ['stereo', 'two mics'],
    ['wide', 'dimensional'],
    [SECOND, ROOM, DISTANCE],
    () => ({
      ...first('Dynamic', 'cap', 3),
      mic_pan: -85,
      room_blend: 10,
      ...extra(2, 'Ribbon Dark', 'cone', 14, -1, { pan: 85, delay: 0.4 }),
    }),
  ],
  [
    'Three Mic',
    ['blend', 'three mics'],
    ['full', 'produced'],
    [SECOND, THIRD, DISTANCE],
    () => ({
      ...first('Dynamic', 'edge', 2),
      room_blend: 0,
      ...extra(2, 'Ribbon', 'cap', 9, -4),
      ...extra(3, 'Omni Condenser', 'cap', 90, -9, { pan: 0 }),
    }),
  ],
  [
    'Pencil Condenser',
    ['close mic', 'condenser'],
    ['detailed', 'airy'],
    [DISTANCE, TREBLE, ROOM],
    () => ({ ...first('Small Condenser', 'edge', 8), room_blend: 10 }),
  ],
  [
    'Broadcast Dynamic',
    ['close mic'],
    ['tight', 'dry'],
    [DISTANCE, LOW_CUT, TREBLE],
    () => ({ ...first('Dynamic Broadcast', 'cap', 1), room_blend: 0, low_cut: 110 }),
  ],
  [
    'Kick Mic',
    ['close mic'],
    ['deep', 'scooped'],
    [DISTANCE, BASS, TREBLE],
    () => ({ ...first('Dynamic Kick', 'cone', 2), room_blend: 0, low_cut: 40 }),
  ],
  [
    'Boundary',
    ['room mic'],
    ['roomy', 'thin'],
    [ROOM, DISTANCE, BASS],
    () => ({ ...first('Boundary', 'cap', 45), room_blend: 30 }),
  ],
  [
    'Flat Measurement',
    ['reference'],
    ['neutral', 'honest'],
    [DISTANCE, ROOM, TREBLE],
    () => ({ ...first('Measurement', 'edge', 25), room_blend: 15 }),
  ],
  [
    'Phase Thin',
    ['blend', 'two mics'],
    ['thin', 'hollow'],
    [SECOND, DISTANCE, TREBLE],
    () => ({
      ...first('Dynamic', 'cap', 2),
      room_blend: 0,
      ...extra(2, 'Condenser', 'edge', 6, -2, { inverted: true, delay: 0.15 }),
    }),
  ],
  [
    'Two Cabinet Blend',
    ['blend', 'two cabinets'],
    ['huge', 'layered'],
    [SECOND, DISTANCE, ROOM],
    (blend) => ({
      ...first('Dynamic', 'edge', 3),
      room_blend: 8,
      ...extra(2, 'Ribbon', 'cap', 8, -2, { cabinet: blend }),
    }),
  ],
];

/** The bass cabinets, each with the genres its box is heard in and its blending partner. */
const BASS_CABINETS = [
  ['1x15 Bass', ['soul', 'motown'], '4x10 Bass'],
  ['2x10 Bass', ['funk', 'indie'], '1x15 Bass'],
  ['4x10 Bass', ['rock', 'funk'], '1x18 Bass'],
  ['8x10 Bass', ['rock', 'metal'], '2x15 Bass'],
  ['2x15 Bass', ['reggae', 'dub'], '4x10 Bass'],
  ['1x18 Bass', ['dub', 'doom'], '2x10 Bass'],
  ['4x10 Bass Ported', ['pop', 'gospel'], '1x15 Bass'],
  ['1x12 Bass Ported', ['jazz', 'indie'], '4x10 Bass'],
];

/** The setups a bass cabinet is miked with. */
const BASS_SETUPS = [
  [
    'Close Dynamic',
    ['close mic', 'bass cab'],
    ['punchy', 'focused'],
    [DISTANCE, BASS, TREBLE],
    () => ({ ...first('Dynamic', 'cap', 3), room_blend: 0, low_cut: 30 }),
  ],
  [
    'Kick Mic Deep',
    ['close mic', 'bass cab'],
    ['deep', 'round'],
    [DISTANCE, BASS, LOW_CUT],
    () => ({ ...first('Dynamic Kick', 'cone', 4), room_blend: 0, low_cut: 25 }),
  ],
  [
    'Large Condenser',
    ['condenser', 'bass cab'],
    ['full', 'open'],
    [DISTANCE, ROOM, TREBLE],
    () => ({ ...first('Large Condenser', 'edge', 30), room_blend: 12, low_cut: 30 }),
  ],
  [
    'Figure Eight',
    ['ribbon', 'bass cab'],
    ['smooth', 'warm'],
    [DISTANCE, TREBLE, BASS],
    () => ({ ...first('Ribbon', 'edge', 15), room_blend: 8, low_cut: 30 }),
  ],
  [
    'Tube Condenser',
    ['condenser', 'bass cab'],
    ['warm', 'vintage'],
    [DISTANCE, ROOM, BASS],
    () => ({ ...first('Tube Condenser', 'cone', 20), room_blend: 15, low_cut: 30 }),
  ],
  [
    'Broadcast Tight',
    ['close mic', 'bass cab'],
    ['tight', 'dry'],
    [DISTANCE, LOW_CUT, TREBLE],
    () => ({ ...first('Dynamic Broadcast', 'cap', 2), room_blend: 0, low_cut: 50 }),
  ],
  [
    'Dynamic Condenser Blend',
    ['blend', 'bass cab'],
    ['full', 'produced'],
    [SECOND, DISTANCE, BASS],
    () => ({
      ...first('Dynamic', 'cap', 2),
      room_blend: 0,
      low_cut: 30,
      ...extra(2, 'Large Condenser', 'cone', 40, -4),
    }),
  ],
  [
    'Big Room',
    ['room mic', 'bass cab'],
    ['roomy', 'big'],
    [ROOM, DISTANCE, LOW_CUT],
    () => ({ ...first('Omni Condenser', 'edge', 90), room_blend: 50, room: 1, low_cut: 35 }),
  ],
  [
    'Growl',
    ['close mic', 'bass cab'],
    ['growling', 'bright'],
    [TREBLE, DISTANCE, LOW_CUT],
    () => ({ ...first('Dynamic Bright', 'cap', 2), room_blend: 0, low_cut: 45, treble: 4 }),
  ],
  [
    'Vintage Dynamic',
    ['close mic', 'bass cab'],
    ['honky', 'vintage'],
    [DISTANCE, TREBLE, ROOM],
    () => ({ ...first('Dynamic Vintage', 'edge', 4), room_blend: 6, low_cut: 35 }),
  ],
  [
    'Boundary',
    ['room mic', 'bass cab'],
    ['thin', 'roomy'],
    [ROOM, DISTANCE, BASS],
    () => ({ ...first('Boundary', 'cap', 50), room_blend: 25, low_cut: 30 }),
  ],
  [
    'Two Cabinet Blend',
    ['blend', 'two cabinets', 'bass cab'],
    ['huge', 'layered'],
    [SECOND, DISTANCE, BASS],
    (blend) => ({
      ...first('Dynamic', 'edge', 3),
      room_blend: 4,
      low_cut: 30,
      ...extra(2, 'Large Condenser', 'cap', 12, -3, { cabinet: blend }),
    }),
  ],
];

/** One cabinet crossed with its setups. */
const crossed = (cabinets, setups, phrase, kind) =>
  cabinets.flatMap(([cabinet, genre, blend]) =>
    setups.map(([setup, types, character, macros, settings]) =>
      row(`${cabinet} ${setup}`, phrase, [kind, ...types], genre, character, macros, {
        cabinet: cabinetOf(cabinet),
        ...settings(blend),
      }),
    ),
  );

/**
 * ⛔ **The Custom panel's own speakers** — a driver, a box and how it is held, built from
 * nothing the twenty-six already are: a radio speaker, a loose old cone, a sealed sub, a box
 * tuned to honk.
 */
const CUSTOM = [
  // [name, phrase, type, genre, character, macros, driver, break-up, enclosure, port, damping, rest]
  [
    'Custom Radio Speaker',
    'guitar',
    ['lo-fi'],
    ['lo-fi', 'indie'],
    ['thin', 'boxy'],
    6,
    2.6,
    1,
    60,
    0.15,
    { ...first('Dynamic', 'cap', 4), low_cut: 280, room_blend: 0 },
  ],
  [
    'Custom Transistor Box',
    'guitar',
    ['lo-fi'],
    ['garage', 'lo-fi'],
    ['nasal', 'small'],
    7,
    3.2,
    0,
    60,
    0.2,
    { ...first('Dynamic Vintage', 'cap', 5), low_cut: 200, room_blend: 5 },
  ],
  [
    'Custom Eight Inch Sealed',
    'guitar',
    ['small cab'],
    ['blues', 'garage'],
    ['tight', 'mid-forward'],
    8,
    3.8,
    1,
    60,
    0.6,
    { ...first('Dynamic', 'edge', 3), room_blend: 5 },
  ],
  [
    'Custom Ten Inch Loose Open',
    'guitar',
    ['small cab'],
    ['blues', 'soul'],
    ['loose', 'warm'],
    10,
    3.0,
    0,
    60,
    0.1,
    { ...first('Ribbon', 'edge', 10), room_blend: 12 },
  ],
  [
    'Custom Twelve Inch Hi-Fi',
    'guitar',
    ['combo'],
    ['jazz', 'pop'],
    ['clean', 'extended'],
    12,
    7.5,
    1,
    60,
    0.7,
    { ...first('Condenser', 'cap', 8), room_blend: 10 },
  ],
  [
    'Custom Twelve Inch Early Break-Up',
    'guitar',
    ['combo'],
    ['rock', 'blues'],
    ['dark', 'smooth'],
    12,
    1.7,
    0,
    60,
    0.4,
    { ...first('Dynamic', 'cap', 3), room_blend: 6 },
  ],
  [
    'Custom Twelve Inch Ported Punch',
    'guitar',
    ['combo'],
    ['rock', 'pop'],
    ['thumpy', 'full'],
    12,
    3.4,
    2,
    85,
    0.45,
    { ...first('Dynamic', 'edge', 3), room_blend: 4 },
  ],
  [
    'Custom Twelve Inch Honk Port',
    'guitar',
    ['combo'],
    ['garage', 'indie'],
    ['honky', 'odd'],
    12,
    3.2,
    2,
    170,
    0.3,
    { ...first('Dynamic', 'cap', 3), room_blend: 4 },
  ],
  [
    'Custom Overdamped Twelve',
    'guitar',
    ['combo'],
    ['metal', 'rock'],
    ['tight', 'controlled'],
    12,
    3.6,
    1,
    60,
    1.0,
    { ...first('Dynamic', 'edge', 2), room_blend: 0, low_cut: 90 },
  ],
  [
    'Custom Underdamped Twelve',
    'guitar',
    ['combo'],
    ['blues', 'stoner'],
    ['boomy', 'loose'],
    12,
    3.0,
    1,
    60,
    0.0,
    { ...first('Dynamic', 'cone', 4), room_blend: 6 },
  ],
  [
    'Custom Fifteen Inch Jazz Box',
    'guitar',
    ['combo'],
    ['jazz', 'soul'],
    ['round', 'mellow'],
    15,
    2.2,
    0,
    60,
    0.4,
    { ...first('Ribbon Dark', 'edge', 12), room_blend: 15 },
  ],
  [
    'Custom Fifteen Inch Ported Boom',
    'guitar',
    ['big cab'],
    ['doom', 'stoner'],
    ['boomy', 'huge'],
    15,
    2.4,
    2,
    45,
    0.35,
    { ...first('Dynamic Wide', 'cone', 5), room_blend: 10 },
  ],
  [
    'Custom Six Inch Pair Wide',
    'guitar',
    ['lo-fi', 'stereo'],
    ['lo-fi', 'bedroom pop'],
    ['thin', 'wide'],
    6,
    4.2,
    0,
    60,
    0.3,
    {
      ...first('Small Condenser', 'cap', 6),
      mic_pan: -80,
      low_cut: 220,
      ...extra(2, 'Ribbon', 'edge', 20, -2, { pan: 80, delay: 0.6 }),
    },
  ],
  [
    'Custom Eighteen Inch Studio Wall',
    'guitar',
    ['big cab'],
    ['post-rock', 'ambient'],
    ['huge', 'dark'],
    18,
    1.6,
    1,
    60,
    0.6,
    { ...first('Large Condenser', 'edge', 40), room_blend: 35, room: 1 },
  ],
  [
    'Custom Glassy Ten',
    'guitar',
    ['small cab'],
    ['country', 'surf'],
    ['glassy', 'bright'],
    10,
    6.5,
    0,
    60,
    0.5,
    { ...first('Small Condenser', 'cap', 5), room_blend: 8, low_cut: 120 },
  ],
  [
    'Custom Paper Cone Fuzz Tamer',
    'guitar',
    ['combo'],
    ['fuzz', 'psychedelic'],
    ['woolly', 'soft'],
    12,
    1.5,
    0,
    60,
    0.25,
    { ...first('Ribbon Dark', 'cone', 8), room_blend: 10 },
  ],
  [
    'Custom Fifteen Sealed Bass',
    'bass',
    ['bass cab'],
    ['soul', 'jazz'],
    ['round', 'warm'],
    15,
    2.0,
    1,
    60,
    0.6,
    { ...first('Dynamic Kick', 'cone', 4), low_cut: 25, room_blend: 4 },
  ],
  [
    'Custom Eighteen Sub Ported',
    'bass',
    ['bass cab'],
    ['dub', 'reggae'],
    ['deep', 'huge'],
    18,
    1.5,
    2,
    28,
    0.5,
    { ...first('Large Condenser', 'cone', 25), low_cut: 20, room_blend: 6 },
  ],
  [
    'Custom Ten Inch Bass Punch',
    'bass',
    ['bass cab'],
    ['funk', 'rock'],
    ['punchy', 'mid-forward'],
    10,
    3.8,
    2,
    65,
    0.7,
    { ...first('Dynamic', 'cap', 3), low_cut: 40, room_blend: 2 },
  ],
  [
    'Custom Twelve Bass Open Back',
    'bass',
    ['bass cab'],
    ['indie', 'garage'],
    ['open', 'woody'],
    12,
    2.8,
    0,
    60,
    0.4,
    { ...first('Ribbon', 'edge', 12), low_cut: 35, room_blend: 10 },
  ],
  [
    'Custom Loose Fifteen Bass',
    'bass',
    ['bass cab'],
    ['motown', 'soul'],
    ['thumpy', 'vintage'],
    15,
    1.8,
    0,
    60,
    0.05,
    { ...first('Dynamic Vintage', 'cone', 5), low_cut: 30, room_blend: 8 },
  ],
  [
    'Custom Tight Eight Bass',
    'bass',
    ['bass cab'],
    ['metal', 'punk'],
    ['tight', 'aggressive'],
    8,
    4.5,
    1,
    60,
    0.9,
    { ...first('Dynamic Bright', 'cap', 2), low_cut: 60, room_blend: 0 },
  ],
].map(([name, phrase, kind, genre, character, driver, breakUp, enclosure, port, damping, rest]) =>
  row(
    name,
    phrase,
    ['cabinet', 'custom speaker', ...kind],
    genre,
    character,
    enclosure === 2 ? [DRIVER, PORT, DAMPING] : [DRIVER, BREAK_UP, DAMPING],
    {
      cabinet: 0,
      driver_size: driver,
      break_up: breakUp,
      enclosure,
      ...(enclosure === 2 ? { port_tune: port } : {}),
      damping,
      ...rest,
    },
  ),
);

export default {
  device: 'cabinet',
  category: 'guitar',
  count: 1500,
  short:
    "the register's 1,500 is an amp suite's whole-rack count; a cabinet's own jobs are its 26 boxes miked the ways an engineer mikes them, a blend with a second box, and the Custom panel's speakers — past those a preset is one microphone moved a few centimetres",
  controls: CONTROLS,
  dry: {},
  note: "Wavelyne Cabinet's factory library (TASK-653; the gate: TASK-604, crate::factory::gate).",
  level: { param: 'output', min: -18, max: 18 },
  presets: [
    ...crossed(GUITAR_CABINETS, GUITAR_SETUPS, 'guitar', 'cabinet'),
    ...crossed(BASS_CABINETS, BASS_SETUPS, 'bass', 'cabinet'),
    ...CUSTOM,
  ],
};

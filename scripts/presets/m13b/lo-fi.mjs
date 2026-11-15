/**
 * ⛔ **Wavelyne Lo-Fi's factory library** — its primary reference's count, 250 (the register's
 * `rc-20` row; **provisional**: the maker's stated floor for its new presets, until the owner
 * counts its browser). The secondary reference (`izotope-vinyl`) publishes no count.
 *
 * Composed by medium and job, the way the class is browsed:
 *
 * - **Records** — each decade the era voicing models (the thirties' shellac to the nineties'
 *   pressing) at five conditions: a clean pressing, worn, a dusty loop, warped, broken.
 * - **Tape** — machines (a studio reel, a cassette deck, a four-track, a dictation recorder, a
 *   video deck, an answering machine) at a fresh, a worn and a chewed condition.
 * - **Converters** — early samplers and cheap converters, each its own bits and rate.
 * - **Speakers and wires** — radios, telephones, intercoms, a laptop, a club through a wall.
 * - **Rooms** — every one of the ambience's 34 spaces, put to the recording it suits.
 * - **Drift**, **grit**, **echo**, **noise beds**, **loss** and **glue**, each module's own family,
 *   and **genre** presets written for one part each.
 *
 * Rendered through the mix phrase (drums, bass, chords and a sung line), which is what a lo-fi
 * device is put across: a loop, a beat, a whole bounce.
 *
 * ⚠ Choice controls are set by their index. Medium: Tape 0, Vinyl 1, Converter 2. Noise Bed: Off
 * 0, Tape Hiss 1, Cassette Hiss 2, Video Hiss 3, Record Surface 4, Radio Static 5, Modem Chatter
 * 6, Crowd Murmur 7. Drift Range: 1 ms 0, 8 ms 1, 25 ms 2. Drift Sync: Free 0, 1/4 1, 1/2 2,
 * 1 bar 3, 2 bars 4, 4 bars 5. Record Speed: 33 0, 45 1, 78 2. Grit Type: Soft 0, Hard 1, Fuzz 2,
 * Tape 3, Preamp 4, Four-Track 5, Broken 6. Tone Voicing: Tilt 0, Mid 1, Small Speaker 2, Old
 * Microphone 3. Era: Off 0, 1930s 1 … 1990s 7. Echo Sync: Free 0, 1/16 1, 1/8T 2, 1/8 3, 1/4T 4,
 * 1/4 5, 1/2 6, 1 bar 7. Echo Loop: a bitmask of the modules the echo carries (Surface 1, Drift
 * 2, Grit 4, Crush 8, Loss 16).
 */

import { knob, row, without } from './row.mjs';

const AMOUNT = knob('Amount', 'amount');
const AGE = knob('Age', 'age');
const WOW = knob('Wow', 'wow');
const FLUTTER = knob('Flutter', 'flutter');
const NOISE = knob('Noise', 'noise_level');
const CRACKLE = knob('Crackle', 'crackle');
const DRIFT = knob('Drift', 'drift_amount');
const GRIT = knob('Grit', 'grit_drive');
const RATE = knob('Sample Rate', 'sample_rate');
const BITS = knob('Bits', 'bits');
const TONE = knob('Tone', 'tone');
const HIGH_CUT = knob('High Cut', 'high_cut');
const ROOM = knob('Room', 'ambience_amount');
const ECHO = knob('Echo', 'echo_mix');
const GLUE = knob('Glue', 'glue');
const CODEC = knob('Codec', 'codec');
const WEAR = knob('Wear', 'wear_khz');

// ─────────────────────────────────────────────────────────────────────────────
// Records
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The decades, each with the speed a record of it turned at and its own top. */
const ERAS = [
  { era: 1, word: 'Thirties', speed: 2, wear: 4, genre: ['swing', 'jazz'], character: 'antique' },
  { era: 2, word: 'Forties', speed: 2, wear: 5, genre: ['big band', 'jazz'], character: 'old' },
  {
    era: 3,
    word: 'Fifties',
    speed: 1,
    wear: 7,
    genre: ['doo-wop', 'rock and roll'],
    character: 'nostalgic',
  },
  { era: 4, word: 'Sixties', speed: 1, wear: 9, genre: ['soul', 'motown'], character: 'warm' },
  { era: 5, word: 'Seventies', speed: 0, wear: 12, genre: ['funk', 'disco'], character: 'warm' },
  {
    era: 6,
    word: 'Eighties',
    speed: 0,
    wear: 15,
    genre: ['boogie', 'synth pop'],
    character: 'crisp',
  },
  {
    era: 7,
    word: 'Nineties',
    speed: 0,
    wear: 17,
    genre: ['boom bap', 'hip hop'],
    character: 'punchy',
  },
];
/** The conditions each decade's record comes in. */
const CONDITIONS = [
  {
    word: 'Clean Pressing',
    character: 'clean',
    macros: [CRACKLE, WEAR, AMOUNT],
    set: () => ({
      crackle: -60,
      age: 4,
      dropouts: 0,
      wow: 6,
      flutter: 4,
      noise_bed: 4,
      noise_level: -54,
    }),
  },
  {
    word: 'Worn',
    character: 'worn',
    macros: [CRACKLE, AGE, AMOUNT],
    set: (e) => ({
      crackle: -42,
      age: 22,
      dropouts: 4,
      wow: 15,
      flutter: 12,
      scratches: 12,
      noise_bed: 4,
      noise_level: -44,
      wear_khz: Math.max(2, e.wear - 3),
    }),
  },
  {
    word: 'Dusty Loop',
    character: 'dusty',
    macros: [CRACKLE, NOISE, AMOUNT],
    set: (e) => ({
      crackle: -36,
      age: 16,
      dropouts: 2,
      wow: 10,
      flutter: 8,
      scratches: 30,
      noise_bed: 4,
      noise_level: -38,
      noise_follow: 30,
      motor_rumble: -58,
      grit_type: 4,
      grit_drive: 6,
      low_cut: 60,
      wear_khz: Math.max(2, e.wear - 2),
    }),
  },
  {
    word: 'Warped',
    character: 'warped',
    macros: [WOW, DRIFT, AMOUNT],
    set: (e) => ({
      crackle: -48,
      age: 12,
      wow: 70,
      flutter: 18,
      drift_range: 1,
      drift_shape: 30,
      drift_warp: 40,
      noise_bed: 4,
      noise_level: -48,
      wear_khz: e.wear,
    }),
  },
  {
    word: 'Broken',
    character: 'broken',
    macros: [CRACKLE, AGE, AMOUNT],
    set: (e) => ({
      crackle: -30,
      age: 38,
      dropouts: 40,
      wow: 35,
      flutter: 30,
      scratches: 80,
      hum: -48,
      motor_rumble: -46,
      noise_bed: 4,
      noise_level: -34,
      grit_type: 6,
      grit_drive: 10,
      wear_khz: Math.max(2, e.wear - 4),
    }),
  },
];

function records() {
  return ERAS.flatMap((e, i) =>
    CONDITIONS.map((c, j) =>
      row(
        `${e.word} Record ${c.word}`,
        ['record', 'vintage'],
        e.genre,
        [e.character, c.character],
        c.macros,
        {
          medium: 1,
          era: e.era,
          record_speed: e.speed,
          wear_khz: e.wear,
          mains: (i + j) % 2,
          ...c.set(e),
        },
      ),
    ),
  );
}

// ─────────────────────────────────────────────────────────────────────────────
// Tape
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The machines: each its hiss, its wear, its drive, its band. */
const MACHINES = [
  {
    word: 'Studio Reel',
    genre: ['rock', 'soul'],
    set: {
      noise_bed: 1,
      noise_level: -60,
      wear_khz: 18,
      wow: 6,
      flutter: 6,
      age: 4,
      grit_type: 3,
      grit_drive: 6,
    },
  },
  {
    word: 'Cassette Deck',
    genre: ['lo-fi', 'bedroom pop'],
    set: {
      noise_bed: 2,
      noise_level: -46,
      wear_khz: 11,
      wow: 22,
      flutter: 26,
      age: 14,
      grit_type: 3,
      grit_drive: 4,
      low_cut: 50,
    },
  },
  {
    word: 'Four-Track',
    genre: ['indie', 'garage rock'],
    set: {
      noise_bed: 2,
      noise_level: -42,
      wear_khz: 9,
      wow: 18,
      flutter: 30,
      age: 18,
      grit_type: 5,
      grit_drive: 10,
      low_cut: 70,
    },
  },
  {
    word: 'Dictation Tape',
    genre: ['experimental', 'spoken word'],
    set: {
      noise_bed: 2,
      noise_level: -38,
      wear_khz: 4,
      wow: 30,
      flutter: 40,
      age: 24,
      grit_type: 1,
      grit_drive: 8,
      low_cut: 300,
      high_cut: 4500,
      tone_voicing: 3,
    },
  },
  {
    word: 'Video Deck',
    genre: ['vaporwave', 'synthwave'],
    set: {
      noise_bed: 3,
      noise_level: -44,
      wear_khz: 8,
      wow: 26,
      flutter: 20,
      age: 16,
      grit_type: 3,
      grit_drive: 4,
      drift_stereo: 40,
      codec: 10,
    },
  },
  {
    word: 'Answering Machine',
    genre: ['hip hop', 'experimental'],
    set: {
      noise_bed: 2,
      noise_level: -36,
      wear_khz: 3,
      wow: 25,
      flutter: 35,
      age: 28,
      grit_type: 1,
      grit_drive: 12,
      low_cut: 400,
      high_cut: 3400,
      tone_voicing: 2,
      width: 0,
    },
  },
];
const TAPE_CONDITIONS = [
  { word: 'Fresh', character: 'clean', scale: 0.4, dropouts: 0 },
  { word: 'Worn', character: 'worn', scale: 1, dropouts: 12 },
  { word: 'Chewed', character: 'mangled', scale: 1.8, dropouts: 60 },
];

function tapes() {
  return MACHINES.flatMap((m, i) =>
    TAPE_CONDITIONS.map((c, j) => {
      const s = m.set;
      return row(
        `${m.word} ${c.word}`,
        ['tape', 'vintage'],
        m.genre,
        c.character,
        [WOW, FLUTTER, AMOUNT],
        {
          medium: 0,
          ...s,
          wow: Math.min(100, Math.round(s.wow * c.scale)),
          flutter: Math.min(100, Math.round(s.flutter * c.scale)),
          age: Math.min(40, Math.round(s.age * c.scale)),
          dropouts: c.dropouts,
          noise_level: Math.min(-20, s.noise_level + (j - 1) * 6),
          ...(j === 2 ? { level_flutter: 40, wander: 30, drift_range: 1 } : {}),
          seed: 100 + i * 10 + j,
        },
      );
    }),
  );
}

// ─────────────────────────────────────────────────────────────────────────────
// Converters
// ─────────────────────────────────────────────────────────────────────────────

const CONVERTERS = [
  ['Twelve Bit Sampler', 12, 26040, 10, 0, ['boom bap', 'hip hop'], 'punchy'],
  ['Twelve Bit Sampler Pitched Down', 12, 26040, 10, 1, ['boom bap', 'hip hop'], 'gritty'],
  ['Eight Bit Console', 8, 22050, 0, 0, ['chiptune', 'electro'], 'digital'],
  ['Six Bit Console', 6, 11025, 0, 0, ['chiptune', 'idm'], 'harsh'],
  ['Early Digital Keys', 14, 32000, 0, 0, ['synth pop', 'new wave'], 'crisp'],
  ['Cheap Sound Card', 16, 11025, 0, 0, ['vaporwave', 'internet'], 'thin'],
  ['Telephone Rate', 16, 8000, 0, 0, ['experimental', 'trip hop'], 'thin'],
  ['Toy Keyboard', 8, 16000, 20, 0, ['indie', 'lo-fi'], 'cute'],
  ['Talking Toy', 6, 6000, 30, 0, ['experimental', 'idm'], 'robotic'],
  ['Arcade Board', 10, 18000, 0, 0, ['chiptune', 'synthwave'], 'retro'],
  ['Drum Machine Memory', 12, 30000, 0, 0, ['electro', 'freestyle'], 'punchy'],
  ['Floppy Sampler', 12, 22050, 30, 0, ['house', 'garage'], 'warm'],
  ['Digital Dust', 10, 14000, 0, 1, ['idm', 'glitch'], 'dusty'],
  ['Aliased Shimmer', 16, 4000, 0, 0, ['experimental', 'noise'], 'metallic'],
  ['Bitcrushed Breaks', 8, 20000, 0, 1, ['breaks', 'jungle'], 'crunchy'],
  ['Crunchy Lofi Keys', 10, 18000, 40, 1, ['lo-fi', 'chillhop'], 'mellow'],
  ['Smoothed Low Rate', 12, 9000, 70, 0, ['lo-fi', 'downtempo'], 'muffled'],
  ['Cut-Out Converter', 8, 16000, 0, 1, ['glitch', 'idm'], 'stuttering'],
  ['Low Rate Bass Grit', 8, 3000, 50, 1, ['dubstep', 'bass'], 'gnarly'],
  ['Sixteen Bit Air', 16, 44100, 0, 0, ['pop', 'electronica'], 'subtle'],
].map(([name, bits, rate, smooth, drive, genre, character], at) =>
  row(name, ['converter', 'digital'], genre, character, [BITS, RATE, AMOUNT], {
    medium: 2,
    bits,
    sample_rate: rate,
    crush_smooth: smooth,
    crush_drive: drive ? 8 : 0,
    cut_out: name.startsWith('Cut-Out') ? 40 : 0,
    wow: 0,
    flutter: 0,
    dither: bits >= 12 ? 1 : 0,
    drift: name.includes('Pitched') ? 1 : 0,
    ...(name.includes('Pitched') ? { varispeed: 0 } : {}),
    era: [0, 6, 7][at % 3],
    seed: 200 + at,
  }),
);

// ─────────────────────────────────────────────────────────────────────────────
// Speakers and wires
// ─────────────────────────────────────────────────────────────────────────────

const SPEAKERS = [
  ['AM Radio', 5, -40, 300, 4500, 2, 4, ['oldies', 'soul'], 'crackly'],
  ['FM Car Radio', 5, -52, 80, 12000, 0, 6, ['pop', 'r&b'], 'compressed'],
  ['Shortwave Drift', 5, -32, 400, 3500, 2, 3, ['experimental', 'ambient'], 'eerie'],
  ['Pocket Radio', 5, -44, 500, 5000, 2, 4, ['oldies', 'lo-fi'], 'tinny'],
  ['Telephone Line', 0, -90, 300, 3400, 2, 0, ['trip hop', 'hip hop'], 'thin'],
  ['Mobile Call', 0, -90, 350, 3600, 2, 0, ['pop', 'hip hop'], 'thin'],
  ['Intercom', 5, -48, 450, 4000, 2, 0, ['experimental', 'industrial'], 'boxy'],
  ['Megaphone', 0, -90, 700, 4500, 1, 0, ['rock', 'punk'], 'aggressive'],
  ['Old Microphone Take', 0, -90, 120, 7000, 3, 2, ['blues', 'jazz'], 'vintage'],
  ['Laptop Speakers', 0, -90, 450, 14000, 2, 0, ['internet', 'pop'], 'small'],
  ['Club Through The Wall', 0, -90, 40, 1000, 0, 0, ['house', 'techno'], 'muffled'],
  ['Next Room Muffle', 0, -90, 60, 1600, 0, 0, ['lo-fi', 'ambient'], 'muffled'],
  ['Walkie Talkie', 5, -36, 600, 3000, 1, 0, ['experimental', 'sound design'], 'crushed'],
  ['Drive-In Speaker', 5, -46, 250, 6000, 2, 3, ['oldies', 'surf'], 'tinny'],
  ['Stadium Tannoy', 0, -90, 500, 5500, 1, 0, ['rock', 'sound design'], 'distant'],
  ['Modem Chatter Line', 6, -42, 300, 3400, 2, 0, ['vaporwave', 'internet'], 'digital'],
  ['Crowded Bar Speaker', 7, -36, 200, 6000, 2, 0, ['jazz', 'soul'], 'live'],
  ['Hidden Track Radio', 5, -40, 300, 4000, 1, 5, ['indie', 'alternative'], 'distant'],
].map(([name, bed, level, low, high, voicing, era, genre, character], at) =>
  row(name, ['speaker', 'filter'], genre, character, [HIGH_CUT, TONE, AMOUNT], {
    medium: name.includes('Radio') || name.includes('Speaker') ? 0 : 2,
    noise_bed: bed,
    noise_level: level,
    low_cut: low,
    high_cut: high,
    cut_slope: high < 5000 ? 1 : 0,
    tone_voicing: voicing,
    era,
    width: ['Telephone Line', 'Mobile Call', 'Intercom', 'Megaphone', 'Walkie Talkie'].includes(
      name,
    )
      ? 0
      : 60,
    grit_type: [1, 4, 6][at % 3],
    grit_drive: [6, 10, 4][at % 3],
    codec: name === 'Mobile Call' ? 45 : name.includes('Modem') ? 30 : 0,
    glue: 30,
    wow: 4,
    flutter: 4,
    seed: 300 + at,
  }),
);

// ─────────────────────────────────────────────────────────────────────────────
// Rooms: the ambience's 34 spaces, each put to the recording it suits
// ─────────────────────────────────────────────────────────────────────────────

const ROOMS = [
  ['Small Room Demo', 0.6, 25, ['indie', 'singer-songwriter'], 'intimate'],
  ['Bedroom Tape Demo', 0.5, 30, ['bedroom pop', 'lo-fi'], 'intimate'],
  ['Studio Room Bounce', 0.7, 20, ['soul', 'funk'], 'warm'],
  ['Live Room Rehearsal', 1.1, 30, ['rock', 'garage rock'], 'live'],
  ['Wood Room Session', 0.9, 25, ['folk', 'americana'], 'woody'],
  ['Tiled Room Echo', 1.2, 30, ['indie', 'post punk'], 'bright'],
  ['Bathroom Recording', 1.0, 35, ['lo-fi', 'experimental'], 'reflective'],
  ['Kitchen Jam', 0.8, 30, ['folk', 'lo-fi'], 'homely'],
  ['Garage Band Take', 1.0, 35, ['garage rock', 'punk'], 'raw'],
  ['Basement Party', 0.9, 35, ['house', 'hip hop'], 'boomy'],
  ['Stairwell Vocal', 2.2, 30, ['indie', 'experimental'], 'echoing'],
  ['Corridor Loop', 1.6, 30, ['trip hop', 'downtempo'], 'echoing'],
  ['Closet Booth', 0.3, 30, ['hip hop', 'rap'], 'dry'],
  ['Vocal Booth Glue', 0.4, 20, ['pop', 'r&b'], 'tight'],
  ['Car Interior Playback', 0.3, 40, ['hip hop', 'r&b'], 'boxy'],
  ['Classroom Recital', 1.4, 30, ['classical', 'folk'], 'distant'],
  ['Gym Hall Echo', 2.5, 30, ['indie', 'rock'], 'boomy'],
  ['Warehouse Rave', 2.8, 35, ['techno', 'rave'], 'cavernous'],
  ['Church Recording', 3.5, 35, ['gospel', 'choral'], 'reverent'],
  ['Cathedral Dust', 6.0, 35, ['ambient', 'choral'], 'vast'],
  ['Concert Hall Broadcast', 2.4, 30, ['classical', 'jazz'], 'grand'],
  ['Small Hall Lounge', 1.6, 30, ['jazz', 'lounge'], 'smoky'],
  ['Arena Bootleg', 4.0, 40, ['rock', 'pop'], 'huge'],
  ['Tunnel Echo', 3.0, 35, ['dub', 'experimental'], 'echoing'],
  ['Cave Drips', 4.5, 35, ['ambient', 'dark ambient'], 'dark'],
  ['Silo Drone', 7.0, 35, ['drone', 'dark ambient'], 'metallic'],
  ['Water Tank Ring', 5.0, 35, ['experimental', 'ambient'], 'ringing'],
  ['Metal Box Clang', 1.2, 30, ['industrial', 'experimental'], 'metallic'],
  ['Spring Tank Dub', 2.0, 40, ['dub', 'reggae'], 'springy'],
  ['Bright Sheet Shine', 2.4, 30, ['pop', 'soul'], 'bright'],
  ['Dark Sheet Bloom', 2.8, 35, ['soul', 'ambient'], 'dark'],
  ['Tape Room Haze', 1.8, 35, ['lo-fi', 'chillhop'], 'hazy'],
  ['Dream Wash Memory', 5.0, 40, ['dream pop', 'shoegaze'], 'dreamy'],
  ['Endless Space Drift', 9.0, 40, ['ambient', 'cinematic'], 'infinite'],
].map(([name, decay, amount, genre, character], type) =>
  row(name, ['room', 'ambience'], genre, character, [ROOM, knob('Decay', 'decay'), AMOUNT], {
    ambience: 1,
    ambience_type: type,
    ambience_amount: amount,
    decay,
    pre_delay: [0, 10, 25][type % 3],
    ambience_width: [100, 140, 80][type % 3],
    ambience_duck: [0, 20, 40][type % 3],
    tail_stretch: [0, 20, -20][(type + 1) % 3],
    ambience_movement: [0, 30, 60][(type + 2) % 3],
    medium: [0, 1, 0][type % 3],
    wear_khz: [12, 9, 15][type % 3],
    wow: [10, 20, 14][type % 3],
    grit_type: [3, 4, 5][type % 3],
    grit_drive: [3, 6, 0][type % 3],
    seed: 400 + type,
  }),
);

// ─────────────────────────────────────────────────────────────────────────────
// Drift
// ─────────────────────────────────────────────────────────────────────────────

const DRIFTS = [
  ['Seasick Warble', { drift_range: 1, wow: 80, flutter: 10, drift_shape: 0 }],
  ['Warped Record Sway', { drift_range: 1, wow: 60, record_speed: 0, drift_warp: 60, medium: 1 }],
  ['Melting Tape', { drift_range: 2, wow: 70, flutter: 25, drift_warp: -40 }],
  ['Beat Synced Bend', { drift_range: 1, wow: 60, drift_sync: 1 }],
  ['Bar Synced Sag', { drift_range: 1, wow: 70, drift_sync: 3, drift_shape: 50 }],
  ['Four Bar Slow Drift', { drift_range: 2, wow: 80, drift_sync: 5 }],
  ['Square Drift Steps', { drift_range: 1, wow: 60, drift_sync: 2, drift_shape: 100 }],
  [
    'Stereo Drift Chorus',
    { drift_range: 0, wow: 40, flutter: 30, drift_stereo: 100, drift_spread: 50 },
  ],
  ['Wide Detune Drift', { drift_range: 1, wow: 40, drift_stereo: 80, drift_spread: 100 }],
  ['Flutter Shiver', { drift_range: 0, wow: 0, flutter: 90 }],
  ['Half Drift Blend', { drift_range: 1, wow: 60, drift_mix: 50 }],
  ['Fast Motor Wow', { drift_range: 0, wow: 50, flutter: 60, record_speed: 2, medium: 1 }],
  ['Wandering Pitch', { drift_range: 1, wow: 45, drift_movement: 80 }],
  ['Chorus Of Tapes', { drift_range: 0, wow: 30, flutter: 40, drift_mix: 50, drift_stereo: 60 }],
  ['Drunk Turntable', { drift_range: 2, wow: 90, flutter: 30, drift_warp: 80, medium: 1 }],
  ['Subtle Tape Life', { drift_range: 0, wow: 25, flutter: 30, drift_movement: 40 }],
].map(([name, set], at) =>
  row(
    name,
    ['drift', 'pitch'],
    [
      ['lo-fi', 'chillhop'],
      ['vaporwave', 'dream pop'],
      ['psychedelic', 'indie'],
    ][at % 3],
    ['wobbly', 'woozy', 'warm'][at % 3],
    [WOW, FLUTTER, DRIFT],
    {
      drift: 1,
      drift_amount: 100,
      age: 8,
      seed: 500 + at,
      ...set,
    },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Grit
// ─────────────────────────────────────────────────────────────────────────────

const GRIT_TYPES = ['Soft', 'Hard', 'Fuzz', 'Tape', 'Preamp', 'Four-Track', 'Broken'];
function grits() {
  const levels = [
    ['Warmth', 8, 0, 'warm'],
    ['Crunch', 20, 30, 'crunchy'],
  ];
  return GRIT_TYPES.flatMap((word, type) =>
    levels.map(([level, drive, overload, character], l) =>
      row(
        `${word} Grit ${level}`,
        ['grit', 'saturation'],
        [
          ['rock', 'garage rock'],
          ['hip hop', 'boom bap'],
          ['electronic', 'industrial'],
        ][(type + l) % 3],
        character,
        [GRIT, knob('Overload', 'overload'), AMOUNT],
        {
          grit_type: type,
          grit_drive: drive,
          overload,
          oversampling: 1,
          wow: 8,
          flutter: 8,
          seed: 600 + type * 2 + l,
        },
      ),
    ),
  );
}
const GRIT_FOCUS = [
  ['Low End Grit', 20, 250, 0, 18],
  ['Mid Bite Grit', 600, 3000, 0, 20],
  ['Top End Fizz', 4000, 20000, 0, 18],
  ['Mid Only Broken Radio', 500, 2500, 1, 24],
  ['Bass Only Fuzz', 20, 200, 1, 24],
  ['Moving Grit', 200, 5000, 0, 14],
].map(([name, low, high, cut, drive], at) =>
  row(
    name,
    ['grit', 'focus'],
    [
      ['hip hop', 'trap'],
      ['rock', 'indie'],
      ['techno', 'electro'],
    ][at % 3],
    ['focused', 'gritty', 'edgy'][at % 3],
    [GRIT, knob('Focus Low', 'grit_low'), knob('Focus High', 'grit_high')],
    {
      grit_type: [2, 4, 6][at % 3],
      grit_drive: drive,
      grit_low: low,
      grit_high: high,
      grit_cut: cut,
      grit_movement: name.startsWith('Moving') ? 80 : 0,
      oversampling: 1,
      seed: 650 + at,
    },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Echo, noise beds, loss
// ─────────────────────────────────────────────────────────────────────────────

const ECHOES = [
  ['Dub Tape Echo', 5, 70, 0, 0, 2 | 4],
  ['Slapback Tape Echo', 0, 20, 0, 0, 2, 110],
  ['Dotted Lo-Fi Echo', 4, 50, 0, 0, 1 | 2],
  ['Crushed Echo Trails', 3, 55, 0, 0, 8],
  ['Reverse Tape Echo', 6, 45, 0, 1, 2],
  ['Octave Down Echo Fall', 5, 50, -12, 0, 2],
  ['Fifth Up Echo Climb', 5, 45, 7, 0, 4],
  ['Degrading Echo Loop', 5, 85, 0, 0, 1 | 2 | 4 | 8 | 16],
  ['Runaway Echo', 3, 105, 0, 0, 2 | 4],
  ['Eighth Triplet Tape Echo', 2, 40, 0, 0, 2],
  ['Bar Long Echo Haze', 7, 60, 0, 0, 1 | 2],
  ['Sixteenth Flutter Echo', 1, 35, 0, 0, 2 | 16],
].map(([name, sync, feedback, pitch, reverse, loop, time = 375], at) =>
  row(
    name,
    ['echo', 'delay'],
    [
      ['dub', 'reggae'],
      ['lo-fi', 'chillhop'],
      ['psychedelic', 'experimental'],
    ][at % 3],
    ['echoing', 'degraded', 'spacious'][at % 3],
    [ECHO, knob('Echo Feedback', 'echo_feedback'), AMOUNT],
    {
      echo_mix: [35, 30, 40][at % 3],
      echo_sync: sync,
      echo_time: time,
      echo_feedback: feedback,
      echo_pitch: pitch,
      echo_reverse: reverse,
      echo_loop: loop,
      wow: 15,
      flutter: 15,
      seed: 700 + at,
    },
  ),
);

const BEDS = [
  ['Tape Hiss Bed', 1, -42, 0, 0, 2000],
  ['Cassette Hiss Bed', 2, -40, -20, 0, 500],
  ['Video Hiss Bed', 3, -42, 20, 0, 800],
  ['Record Surface Bed', 4, -38, 0, 40, 200],
  ['Radio Static Bed', 5, -40, 10, 30, 300],
  ['Modem Chatter Bed', 6, -40, 0, 0, 300],
  ['Crowd Murmur Bed', 7, -34, -10, 0, 150],
  ['Ducked Hiss Bed', 2, -34, 0, 0, 500, 80],
  ['Following Crackle Bed', 4, -36, 0, 80, 200],
  ['Before The Drive Hiss', 1, -36, 0, 0, 1000, 0, 1],
].map(([name, bed, level, tone, follow, cut, duck = 0, routing = 0], at) =>
  row(
    name,
    ['noise', 'bed'],
    [
      ['lo-fi', 'chillhop'],
      ['ambient', 'downtempo'],
      ['hip hop', 'boom bap'],
    ][at % 3],
    ['noisy', 'textured', 'dusty'][at % 3],
    [NOISE, knob('Noise Tone', 'noise_tone'), AMOUNT],
    {
      noise_bed: bed,
      noise_level: level,
      noise_tone: tone,
      noise_follow: follow,
      noise_duck: duck,
      noise_cut: cut,
      noise_routing: routing,
      surface_movement: 40,
      crackle: bed === 4 ? -44 : -90,
      seed: 800 + at,
    },
  ),
);

const LOSSES = [
  ['Dropout Stutter', { dropouts: 90, loss_amount: 100 }],
  ['Level Flutter Tape', { level_flutter: 70, wander: 20 }],
  ['Slow Level Wander', { wander: 80 }],
  ['Independent Side Loss', { dropouts: 40, wander: 40, loss_stereo: 1 }],
  ['Codec Smear Stream', { codec: 60 }],
  ['Codec Freeze Glitch', { codec: 95, dropouts: 30 }],
  ['Low Bitrate Upload', { codec: 40, high_cut: 11000, sample_rate: 22050 }],
  ['Satellite Link', { codec: 70, wander: 30, high_cut: 7000, noise_bed: 5, noise_level: -44 }],
  ['Damaged Master', { dropouts: 60, level_flutter: 50, wander: 50, loss_movement: 60 }],
  [
    'Fading Broadcast',
    { wander: 100, level_flutter: 30, noise_bed: 5, noise_level: -40, high_cut: 6000 },
  ],
].map(([name, set], at) =>
  row(
    name,
    ['loss', 'glitch'],
    [
      ['glitch', 'idm'],
      ['vaporwave', 'internet'],
      ['experimental', 'ambient'],
    ][at % 3],
    ['unstable', 'glitchy', 'broken'][at % 3],
    [CODEC, knob('Wander', 'wander'), AMOUNT],
    {
      loss: 1,
      loss_amount: 100,
      seed: 900 + at,
      ...set,
    },
  ),
);

const GLUES = [
  ['Gentle Tape Glue', { glue: 40, grit_type: 3, grit_drive: 4, wow: 6, flutter: 6, wear_khz: 18 }],
  ['Warm Bus Glue', { glue: 60, grit_type: 4, grit_drive: 6, tone: -15, wear_khz: 16 }],
  ['Soft Clip Finish', { glue: 30, soft_clip: 1, input: 6, wear_khz: 19 }],
  ['Dark Warm Finish', { tone: -40, tone_voicing: 0, glue: 40, wear_khz: 10 }],
  ['Bright Air Finish', { tone: 35, tone_voicing: 0, glue: 30, wear_khz: 20 }],
  ['Mid Forward Finish', { tone: 40, tone_voicing: 1, glue: 30 }],
  ['Mono Glue', { width: 0, glue: 50 }],
  ['Wider Tape Finish', { width: 160, glue: 30, drift_stereo: 40 }],
  ['Hard Cut Band', { low_cut: 120, high_cut: 9000, cut_slope: 1, glue: 30 }],
  ['Level Matched Haze', { level_match: 1, grit_type: 3, grit_drive: 12, wear_khz: 9, wow: 20 }],
].map(([name, set], at) =>
  row(
    name,
    ['finish', 'subtle'],
    [
      ['pop', 'r&b'],
      ['hip hop', 'soul'],
      ['indie', 'rock'],
    ][at % 3],
    ['subtle', 'warm', 'glued'][at % 3],
    [GLUE, TONE, AMOUNT],
    {
      age: 4,
      dropouts: 0,
      wow: 8,
      flutter: 8,
      seed: 1000 + at,
      ...set,
    },
  ),
);

// ─────────────────────────────────────────────────────────────────────────────
// Written for one part each
// ─────────────────────────────────────────────────────────────────────────────

const WRITTEN = [
  [
    'Lo-Fi Hip Hop Keys',
    'keys',
    'lo-fi hip hop',
    'mellow',
    {
      medium: 1,
      crackle: -40,
      noise_bed: 4,
      noise_level: -40,
      wow: 25,
      wear_khz: 8,
      grit_type: 3,
      grit_drive: 6,
      sample_rate: 22050,
      ambience: 1,
      ambience_type: 31,
      ambience_amount: 20,
    },
  ],
  [
    'Boom Bap Drum Dust',
    'drums',
    'boom bap',
    'dusty',
    {
      medium: 2,
      bits: 12,
      sample_rate: 26040,
      crackle: -46,
      grit_type: 4,
      grit_drive: 10,
      low_cut: 40,
      era: 7,
    },
  ],
  [
    'Chillwave Haze',
    'synth',
    'chillwave',
    'hazy',
    {
      drift_range: 1,
      wow: 40,
      wear_khz: 7,
      noise_bed: 3,
      noise_level: -46,
      ambience: 1,
      ambience_type: 32,
      ambience_amount: 30,
    },
  ],
  [
    'Vaporwave Mall',
    'mix',
    'vaporwave',
    'nostalgic',
    {
      varispeed: 0,
      wow: 35,
      drift_range: 1,
      codec: 20,
      ambience: 1,
      ambience_type: 20,
      ambience_amount: 35,
      noise_bed: 3,
      noise_level: -48,
      tone: -20,
    },
  ],
  [
    'Dream Pop Tape Wash',
    'guitar',
    'dream pop',
    'dreamy',
    {
      wow: 45,
      flutter: 25,
      drift_stereo: 70,
      ambience: 1,
      ambience_type: 32,
      ambience_amount: 40,
      decay: 4,
      wear_khz: 9,
    },
  ],
  [
    'Garage Rock Dirt',
    'guitar',
    'garage rock',
    'raw',
    {
      grit_type: 2,
      grit_drive: 18,
      overload: 30,
      ambience: 1,
      ambience_type: 8,
      ambience_amount: 25,
      wear_khz: 10,
    },
  ],
  [
    'Jazz Record Sample',
    'keys',
    'jazz',
    'vintage',
    {
      medium: 1,
      era: 3,
      record_speed: 1,
      crackle: -40,
      noise_bed: 4,
      noise_level: -42,
      wear_khz: 6,
      low_cut: 120,
    },
  ],
  [
    'Soul Break Dust',
    'drums',
    'soul',
    'gritty',
    {
      medium: 1,
      era: 5,
      crackle: -38,
      scratches: 20,
      grit_type: 4,
      grit_drive: 12,
      sample_rate: 30000,
    },
  ],
  [
    'Trip Hop Murk',
    'mix',
    'trip hop',
    'murky',
    {
      medium: 1,
      era: 4,
      crackle: -44,
      high_cut: 6000,
      grit_type: 3,
      grit_drive: 10,
      ambience: 1,
      ambience_type: 11,
      ambience_amount: 30,
    },
  ],
  [
    'Bedroom Pop Vocal Tape',
    'vocal',
    'bedroom pop',
    'intimate',
    {
      noise_bed: 2,
      noise_level: -50,
      wow: 20,
      flutter: 20,
      wear_khz: 10,
      ambience: 1,
      ambience_type: 1,
      ambience_amount: 25,
    },
  ],
  [
    'Phonk Cassette Smash',
    'drums',
    'phonk',
    'aggressive',
    {
      noise_bed: 2,
      noise_level: -40,
      grit_type: 6,
      grit_drive: 22,
      sample_rate: 18000,
      wear_khz: 7,
      overload: 40,
    },
  ],
  [
    'Old Film Score',
    'orchestral',
    'cinematic',
    'antique',
    {
      medium: 1,
      era: 1,
      record_speed: 2,
      crackle: -36,
      wear_khz: 4,
      low_cut: 200,
      tone_voicing: 3,
      width: 0,
    },
  ],
  [
    'Lounge Exotica Record',
    'mix',
    'exotica',
    'warm',
    {
      medium: 1,
      era: 3,
      crackle: -44,
      wow: 15,
      ambience: 1,
      ambience_type: 21,
      ambience_amount: 25,
    },
  ],
  [
    'Grunge Demo Tape',
    'guitar',
    'grunge',
    'raw',
    {
      noise_bed: 2,
      noise_level: -42,
      grit_type: 5,
      grit_drive: 16,
      wow: 25,
      flutter: 30,
      wear_khz: 8,
    },
  ],
  [
    'Synthwave Video Memory',
    'synth',
    'synthwave',
    'retro',
    {
      noise_bed: 3,
      noise_level: -46,
      drift_stereo: 50,
      wow: 20,
      wear_khz: 9,
      ambience: 1,
      ambience_type: 29,
      ambience_amount: 25,
    },
  ],
  [
    'Drill Phone Hook',
    'vocal',
    'drill',
    'thin',
    { medium: 2, low_cut: 350, high_cut: 3800, cut_slope: 1, tone_voicing: 2, codec: 30, width: 0 },
  ],
  [
    'Ambient Tape Loop Decay',
    'pad',
    'ambient',
    'decaying',
    {
      wow: 30,
      flutter: 20,
      age: 30,
      dropouts: 20,
      echo_mix: 35,
      echo_sync: 7,
      echo_feedback: 75,
      echo_loop: 2 | 4,
      ambience: 1,
      ambience_type: 33,
      ambience_amount: 30,
    },
  ],
  [
    'Breakbeat Sampler Crunch',
    'drums',
    'breaks',
    'crunchy',
    { medium: 2, bits: 8, sample_rate: 22050, crush_drive: 10, grit_type: 1, grit_drive: 8 },
  ],
  [
    'Neo Soul Warm Keys',
    'keys',
    'neo-soul',
    'warm',
    {
      grit_type: 3,
      grit_drive: 6,
      wow: 15,
      flutter: 10,
      tone: -20,
      glue: 40,
      ambience: 1,
      ambience_type: 2,
      ambience_amount: 20,
    },
  ],
  [
    'Shoegaze Wall Of Tape',
    'guitar',
    'shoegaze',
    'dense',
    {
      grit_type: 2,
      grit_drive: 14,
      wow: 40,
      drift_stereo: 80,
      ambience: 1,
      ambience_type: 32,
      ambience_amount: 45,
      decay: 5,
    },
  ],
  [
    'Chiptune Crunch Lead',
    'synth',
    'chiptune',
    'digital',
    { medium: 2, bits: 6, sample_rate: 16000, crush_drive: 6, wow: 0, flutter: 0 },
  ],
  [
    'Spoken Word Gramophone',
    'vocal',
    'spoken word',
    'antique',
    {
      medium: 1,
      era: 1,
      record_speed: 2,
      crackle: -34,
      scratches: 40,
      wear_khz: 3,
      low_cut: 300,
      width: 0,
      tone_voicing: 3,
    },
  ],
  [
    'Dub Siren Room',
    'mix',
    'dub',
    'spacey',
    {
      echo_mix: 40,
      echo_sync: 4,
      echo_feedback: 80,
      echo_loop: 2 | 4,
      ambience: 1,
      ambience_type: 28,
      ambience_amount: 35,
    },
  ],
  [
    'Footwork Crushed Chops',
    'drums',
    'footwork',
    'choppy',
    { medium: 2, bits: 10, sample_rate: 16000, cut_out: 50, crush_drive: 8 },
  ],
  [
    'Folk Porch Recording',
    'guitar',
    'folk',
    'homely',
    {
      noise_bed: 7,
      noise_level: -50,
      ambience: 1,
      ambience_type: 4,
      ambience_amount: 25,
      wow: 10,
      wear_khz: 13,
    },
  ],
  [
    'Rave Tape Bootleg',
    'mix',
    'rave',
    'raw',
    {
      noise_bed: 2,
      noise_level: -40,
      wear_khz: 8,
      grit_type: 5,
      grit_drive: 14,
      ambience: 1,
      ambience_type: 17,
      ambience_amount: 35,
      dropouts: 30,
    },
  ],
].map(([name, part, genre, character, set], at) =>
  row(name, [part, 'genre'], genre, character, [AMOUNT, GRIT, TONE], { seed: 1100 + at, ...set }),
);

// ─────────────────────────────────────────────────────────────────────────────
// Movement, and more of each medium
// ─────────────────────────────────────────────────────────────────────────────

const MOVEMENTS = [
  [
    'Living Tape',
    {
      surface_movement: 50,
      drift_movement: 50,
      grit_movement: 50,
      crush_movement: 50,
      loss_movement: 50,
      noise_bed: 1,
      noise_level: -48,
      grit_type: 3,
      grit_drive: 6,
    },
  ],
  [
    'Restless Record',
    {
      medium: 1,
      crackle: -44,
      noise_bed: 4,
      noise_level: -46,
      surface_movement: 90,
      drift_movement: 70,
      wow: 30,
    },
  ],
  [
    'Breathing Crush',
    { medium: 2, bits: 12, sample_rate: 14000, crush_movement: 100, wow: 0, flutter: 0 },
  ],
  [
    'Wandering Grit',
    { grit_type: 4, grit_drive: 16, grit_movement: 100, grit_low: 200, grit_high: 6000 },
  ],
  [
    'Shifting Room',
    { ambience: 1, ambience_type: 2, ambience_amount: 35, ambience_movement: 100, decay: 1.5 },
  ],
  [
    'Unstable Broadcast',
    {
      loss_movement: 100,
      wander: 40,
      codec: 30,
      noise_bed: 5,
      noise_level: -42,
      surface_movement: 80,
    },
  ],
].map(([name, set], at) =>
  row(
    name,
    ['movement', 'evolving'],
    [
      ['lo-fi', 'chillhop'],
      ['ambient', 'downtempo'],
      ['experimental', 'idm'],
    ][at % 3],
    ['alive', 'restless', 'evolving'][at % 3],
    [AMOUNT, DRIFT, GRIT],
    { seed: 1200 + at, ...set },
  ),
);

const MORE_CONVERTERS = [
  [
    'Hold Music Line',
    8,
    8000,
    ['lounge', 'muzak'],
    'cheap',
    { low_cut: 300, high_cut: 3400, era: 6 },
  ],
  ['Pocket Sampler', 12, 16000, ['hip hop', 'lo-fi'], 'gritty', { crush_drive: 4 }],
  ['Ringtone Speaker', 8, 11025, ['pop', 'internet'], 'tinny', { tone_voicing: 2, low_cut: 500 }],
  ['Digital Answer Phone', 10, 6000, ['experimental', 'trip hop'], 'cold', { codec: 30, width: 0 }],
  ['Cheap Keyboard Demo', 9, 20000, ['synth pop', 'indie'], 'cheesy', { era: 6 }],
  ['Hard Disk Recorder', 16, 32000, ['house', 'garage'], 'clean', { codec: 10, glue: 30 }],
].map(([name, bits, rate, genre, character, extra], at) =>
  row(name, ['converter', 'digital'], genre, character, [BITS, RATE, AMOUNT], {
    medium: 2,
    bits,
    sample_rate: rate,
    wow: 0,
    flutter: 0,
    dither: bits >= 12 ? 1 : 0,
    seed: 1300 + at,
    ...extra,
  }),
);

const MORE_TAPES = [
  [
    'Chrome Cassette',
    {
      noise_bed: 2,
      noise_level: -54,
      wear_khz: 14,
      wow: 14,
      flutter: 16,
      grit_type: 3,
      grit_drive: 3,
    },
  ],
  [
    'Metal Cassette Hot',
    {
      noise_bed: 2,
      noise_level: -56,
      wear_khz: 16,
      wow: 10,
      flutter: 12,
      grit_type: 3,
      grit_drive: 10,
      input: 4,
    },
  ],
  [
    'Ferric Cassette Saturated',
    {
      noise_bed: 2,
      noise_level: -44,
      wear_khz: 9,
      wow: 20,
      flutter: 24,
      grit_type: 5,
      grit_drive: 14,
    },
  ],
  [
    'Reel Half Speed',
    {
      noise_bed: 1,
      noise_level: -50,
      wear_khz: 10,
      wow: 12,
      flutter: 10,
      grit_type: 3,
      grit_drive: 8,
      low_cut: 40,
    },
  ],
  [
    'Tape Echo Warble',
    {
      noise_bed: 1,
      noise_level: -50,
      wow: 35,
      flutter: 20,
      echo_mix: 30,
      echo_sync: 5,
      echo_feedback: 50,
      echo_loop: 2,
    },
  ],
  [
    'Tape Saturation Push',
    { grit_type: 3, grit_drive: 18, overload: 30, wear_khz: 13, wow: 8, flutter: 8, glue: 40 },
  ],
].map(([name, set], at) =>
  row(
    name,
    ['tape', 'vintage'],
    [
      ['rock', 'indie'],
      ['soul', 'funk'],
      ['lo-fi', 'bedroom pop'],
    ][at % 3],
    ['warm', 'saturated', 'worn'][at % 3],
    [WOW, FLUTTER, AMOUNT],
    { medium: 0, seed: 1400 + at, ...set },
  ),
);

const MORE_RECORDS = [
  [
    'Shellac Hiss Seventy-Eight',
    {
      medium: 1,
      era: 1,
      record_speed: 2,
      crackle: -34,
      noise_bed: 4,
      noise_level: -36,
      wear_khz: 3,
      width: 0,
    },
  ],
  [
    'Jukebox Forty-Five',
    {
      medium: 1,
      era: 3,
      record_speed: 1,
      crackle: -46,
      wear_khz: 8,
      ambience: 1,
      ambience_type: 21,
      ambience_amount: 20,
      glue: 30,
    },
  ],
  [
    'Thrift Store Record',
    {
      medium: 1,
      era: 5,
      crackle: -38,
      scratches: 50,
      wow: 30,
      wear_khz: 7,
      noise_bed: 4,
      noise_level: -40,
    },
  ],
  [
    'Library Record Break',
    { medium: 1, era: 5, crackle: -48, wear_khz: 11, grit_type: 4, grit_drive: 8, low_cut: 50 },
  ],
  ['Test Pressing', { medium: 1, era: 7, crackle: -60, wear_khz: 19, wow: 4, flutter: 3 }],
  [
    'Warped Picture Disc',
    { medium: 1, era: 6, crackle: -42, wow: 85, drift_range: 2, drift_warp: 50, wear_khz: 9 },
  ],
].map(([name, set], at) =>
  row(
    name,
    ['record', 'vintage'],
    [
      ['funk', 'soul'],
      ['oldies', 'rock and roll'],
      ['hip hop', 'boom bap'],
    ][at % 3],
    ['dusty', 'nostalgic', 'warm'][at % 3],
    [CRACKLE, WEAR, AMOUNT],
    { seed: 1500 + at, ...set },
  ),
);

const MORE_WRITTEN = [
  [
    'Lo-Fi House Chord Stab',
    'keys',
    'lo-fi house',
    'dusty',
    {
      grit_type: 4,
      grit_drive: 10,
      sample_rate: 22050,
      wear_khz: 9,
      noise_bed: 2,
      noise_level: -46,
    },
  ],
  [
    'Witch House Murk',
    'synth',
    'witch house',
    'dark',
    {
      varispeed: 1,
      ambience: 1,
      ambience_type: 25,
      ambience_amount: 35,
      wear_khz: 5,
      noise_bed: 3,
      noise_level: -44,
    },
  ],
  [
    'Hypnagogic Pop Haze',
    'mix',
    'hypnagogic pop',
    'hazy',
    { wow: 50, drift_range: 1, noise_bed: 3, noise_level: -44, wear_khz: 7, tone: -20 },
  ],
  [
    'Plunderphonic Dust',
    'mix',
    'plunderphonics',
    'collaged',
    {
      medium: 1,
      era: 4,
      crackle: -40,
      scratches: 30,
      varispeed: 0,
      ambience: 1,
      ambience_type: 31,
      ambience_amount: 25,
    },
  ],
  [
    'Cloud Rap Haze',
    'vocal',
    'cloud rap',
    'dreamy',
    {
      ambience: 1,
      ambience_type: 32,
      ambience_amount: 40,
      decay: 4,
      wow: 25,
      wear_khz: 9,
      codec: 10,
    },
  ],
  [
    'Bossa Record Loop',
    'guitar',
    'bossa nova',
    'warm',
    {
      medium: 1,
      era: 4,
      crackle: -46,
      wear_khz: 9,
      ambience: 1,
      ambience_type: 4,
      ambience_amount: 20,
    },
  ],
  [
    'Gospel Choir Record',
    'vocal',
    'gospel',
    'reverent',
    {
      medium: 1,
      era: 4,
      crackle: -42,
      ambience: 1,
      ambience_type: 18,
      ambience_amount: 30,
      wear_khz: 8,
    },
  ],
  [
    'Dub Techno Haze',
    'chords',
    'dub techno',
    'murky',
    {
      echo_mix: 35,
      echo_sync: 4,
      echo_feedback: 70,
      echo_loop: 4,
      noise_bed: 1,
      noise_level: -50,
      high_cut: 7000,
    },
  ],
  [
    'Ambient Cassette Loop',
    'pad',
    'ambient',
    'fading',
    {
      noise_bed: 2,
      noise_level: -44,
      wow: 30,
      flutter: 25,
      age: 24,
      dropouts: 15,
      ambience: 1,
      ambience_type: 33,
      ambience_amount: 25,
    },
  ],
  [
    'Memphis Tape Phonk',
    'drums',
    'phonk',
    'gritty',
    {
      noise_bed: 2,
      noise_level: -38,
      grit_type: 5,
      grit_drive: 18,
      wear_khz: 6,
      sample_rate: 20000,
      low_cut: 40,
    },
  ],
  [
    'Garage House Sampler',
    'drums',
    'garage house',
    'punchy',
    { medium: 2, bits: 12, sample_rate: 30000, grit_type: 4, grit_drive: 6, glue: 40 },
  ],
  [
    'Jungle Breaks Sampler',
    'drums',
    'jungle',
    'crunchy',
    {
      medium: 2,
      bits: 12,
      sample_rate: 22050,
      crush_drive: 6,
      grit_type: 1,
      grit_drive: 6,
      glue: 30,
    },
  ],
].map(([name, part, genre, character, set], at) =>
  row(name, [part, 'genre'], genre, character, [AMOUNT, GRIT, TONE], { seed: 1600 + at, ...set }),
);

/**
 * ⛔ **Heard as another by the gate** (rule 3: spectrum, correlation and dynamics all within an
 * audible step of an earlier preset), so taken out rather than shipped twice.
 */
const HEARD_AS_COPIES = [
  ['Subtle Tape Life', 'Fast Motor Wow'],
  ['Preamp Grit Crunch', 'Soft Grit Crunch'],
  ['Four-Track Grit Crunch', 'Tape Grit Crunch'],
];

/**
 * ⛔ **Cut to the reference's count: the least distinct** — the gate heard every one of these as
 * its own preset, and the library was still over its count, so the closest pairs were taken
 * first (by the gate's own distance, `nearest` in its measure), the later of each pair going.
 * Each is named with the preset it sat closest to (`dry` where that was the device doing nothing).
 */
const LEAST_DISTINCT = [
  ['Four-Track Grit Warmth', 'Tape Grit Warmth'],
  ['Preamp Grit Warmth', 'Soft Grit Warmth'],
  ['Bar Synced Sag', 'Beat Synced Bend'],
  ['Studio Reel Worn', 'Studio Reel Fresh'],
  ['Following Crackle Bed', 'Radio Static Bed'],
  ['Fuzz Grit Crunch', 'Hard Grit Crunch'],
  ['Bar Long Echo Haze', 'Hard Grit Warmth'],
  ['Flutter Shiver', 'Warped Record Sway'],
  ['Beat Synced Bend', 'Nineties Record Warped'],
  ['Broken Grit Warmth', 'Hard Grit Warmth'],
  ['Fast Motor Wow', 'Warped Record Sway'],
  ['Four Bar Slow Drift', 'Melting Tape'],
];

const PRESETS = [
  ...records(),
  ...tapes(),
  ...CONVERTERS,
  ...SPEAKERS,
  ...ROOMS,
  ...DRIFTS,
  ...grits(),
  ...GRIT_FOCUS,
  ...ECHOES,
  ...BEDS,
  ...LOSSES,
  ...GLUES,
  ...WRITTEN,
  ...MOVEMENTS,
  ...MORE_CONVERTERS,
  ...MORE_TAPES,
  ...MORE_RECORDS,
  ...MORE_WRITTEN,
];

export default {
  device: 'lo_fi',
  category: 'mix',
  count: 250,
  dry: { mix: 0 },
  note: "Wavelyne Lo-Fi's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (250) is provisional: see the register's rc-20 row.",
  level: { param: 'output', min: -24, max: 12 },
  presets: without(PRESETS, [...HEARD_AS_COPIES, ...LEAST_DISTINCT]),
};

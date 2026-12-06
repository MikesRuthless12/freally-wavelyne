/**
 * ⛔ **Basses** — subs, 808s, reeses, wobbles, growls, plucked, acid, FM, hard, bouncing and
 * the played ones (upright, slapped) — the library's Bass family, base type by base type.
 */

import { amp, filterEnv, lfo, Patch, pitchEnv, preset, SHAPE, T } from './common.mjs';
import { drive, reverb, route } from './fxkit.mjs';

const RANGE = [28, 60];

/** A mono bass's voice: legato or retriggered, with its glide. */
function mono(p, { legato = true, glide = 30 } = {}) {
  return p.v('voice_mode', legato ? 'Legato' : 'Mono').v('glide', glide);
}

/**
 * ⛔ A bass's eight macros, from what the patch has: tone, timbre, movement (an LFO's depth),
 * drive, the sub, punch (the filter envelope's depth), width and release.
 */
function bassMacros(p, o) {
  const unit = o.unit ?? 1;
  // ⚠ Each macro keeps what it names that this patch plays, or falls back to something it does.
  const thump = () => {
    if (!p.slots.some((s) => s.source === 3))
      p.env(3, { attack: 0, decay: 45, sustain: 0, release: 45 });
    return [{ aux: ['env3', 'osc1_coarse', 0.12] }];
  };
  p.macro(
    1,
    o.toneLabel ?? 'Cutoff',
    p.liveOr(o.tone ?? [[`filter${unit}_cutoff`, 0.3]], () => p.timbreRoutes(0.3)),
    o.toneAt ?? 0,
  );
  p.macro(
    2,
    o.timbreLabel ?? 'Timbre',
    p.liveOr(o.timbre ?? [['osc1_position', 0.5]], () => p.timbreRoutes(0.5)),
    0,
  );
  p.macro(3, o.moveLabel ?? 'Movement', o.move ?? [['osc1_warp1_amount', 0.3]], o.moveAt ?? 0);
  p.macro(
    4,
    'Drive',
    p.liveOr(o.drive ?? [[`filter${unit}_drive`, 0.6]], () => [
      p.warpRoute(1, 0.5, 'Soft Saturate'),
    ]),
    0,
  );
  p.macro(
    5,
    'Sub',
    p.liveOr(o.sub ?? [['sub_level', 0.6]], () => p.subRoutes()),
    0,
  );
  p.macro(
    6,
    o.punchLabel ?? 'Punch',
    p.liveOr(
      o.punch ?? [
        ['env1_decay', -0.2],
        [`filter${unit}_resonance`, 0.25],
      ],
      thump,
    ),
    0,
  );
  p.macro(
    7,
    'Width',
    p.liveOr(
      o.width ?? [
        ['osc1_detune', 0.25],
        ['osc1_blend', 0.3],
      ],
      () => p.widthRoutes(),
    ),
    0,
  );
  p.macro(8, o.lastLabel ?? 'Release', o.last ?? [['env1_release', 0.3]], 0);
}

function entry(name, base, patch, tags, range = RANGE) {
  return preset(name, {
    family: 'Bass',
    base,
    range,
    type: tags.type,
    genre: tags.genre,
    character: tags.character,
    patch,
  });
}

// ── Subs ───────────────────────────────────────────────────────────────────────────

const SUBS = [
  // name, table, position, warp, warp amount, filter, cutoff, extras, genre, character
  ['Clean Floor', T.basic, SHAPE.sine, 'Off', 0, null, 0, {}, ['house', 'pop'], ['clean', 'deep']],
  [
    'Round Low',
    T.basic,
    SHAPE.triangle,
    'Off',
    0,
    'Low Pass 12',
    420,
    {},
    ['hip-hop'],
    ['round', 'soft'],
  ],
  [
    'Warm Sub Glide',
    T.basic,
    SHAPE.sine,
    'Tube',
    35,
    null,
    0,
    { glide: 140 },
    ['trap'],
    ['warm', 'gliding'],
  ],
  [
    'Sub Pressure',
    'Sub Octaves',
    35,
    'Off',
    0,
    'Low Pass 24',
    260,
    {},
    ['dubstep'],
    ['heavy', 'deep'],
  ],
  [
    'Octave Floor',
    T.basic,
    SHAPE.sine,
    'Off',
    0,
    null,
    0,
    { sub: 'Sine' },
    ['techno'],
    ['deep', 'layered'],
  ],
  ['Square Under', T.square, 0, 'Off', 0, 'Low Pass 24', 170, {}, ['house'], ['dark', 'thick']],
  [
    'Clicked Sub',
    T.basic,
    SHAPE.sine,
    'Off',
    0,
    null,
    0,
    { click: true },
    ['techno'],
    ['tight', 'punchy'],
  ],
  [
    'Saturated Sub',
    'Drive Sweep',
    40,
    'Off',
    0,
    'Low Pass 12',
    700,
    {},
    ['trap'],
    ['saturated', 'warm'],
  ],
  [
    'Dub Pressure',
    T.basic,
    SHAPE.sine,
    'Soft Saturate',
    25,
    'Low Pass 12',
    300,
    { dub: true },
    ['dub', 'techno'],
    ['deep', 'moving'],
  ],
  [
    'Thud Sub',
    T.basic,
    SHAPE.sine,
    'Off',
    0,
    null,
    0,
    { thump: 9 },
    ['drum and bass'],
    ['punchy', 'tight'],
  ],
  [
    'Hollow Sub',
    'FM Twelfth',
    18,
    'Off',
    0,
    'Low Pass 12',
    520,
    {},
    ['ambient'],
    ['hollow', 'soft'],
  ],
  ['Tape Sub', T.basic, SHAPE.sine, 'Tape', 45, null, 0, {}, ['lo-fi'], ['warm', 'worn']],
  [
    'Folded Floor',
    'Sine Fold',
    12,
    'Off',
    0,
    'Low Pass 24',
    900,
    {},
    ['dubstep'],
    ['gritty', 'deep'],
  ],
  [
    'Felt Sub',
    T.basic,
    SHAPE.triangle,
    'Off',
    0,
    'Low Pass 12',
    300,
    { attack: 25 },
    ['r&b', 'lo-fi'],
    ['soft', 'round'],
  ],
  [
    'Rounded Square Sub',
    T.basic,
    SHAPE.sine,
    'Off',
    0,
    null,
    0,
    { sub: 'Rounded Square', osc: 35 },
    ['uk garage'],
    ['thick', 'round'],
  ],
];

function subs() {
  return SUBS.map(([name, table, position, warp, amount, ftype, cutoff, x, genre, character]) => {
    const p = new Patch();
    mono(p, { glide: x.glide ?? 25 });
    p.osc(1, { table, position, warp1: warp, warp1_amount: amount, level: x.osc ?? 80 });
    if (x.sub)
      p.sub({ shape: x.sub, octave: x.sub === 'Sine' ? -1 : 0, level: 60, route: 'Direct' });
    if (ftype) p.filter(1, { type: ftype, cutoff, resonance: 5, key_track: 50 });
    amp(p, x.attack ?? 2, 600, 100, 120);
    if (x.click) {
      p.noise({ type: 'White', level: 0, loop: 'One Shot', route: 'Direct' });
      p.env(3, { attack: 0, decay: 12, sustain: 0, release: 12 });
      p.mod('env3', 'noise_level', 0.4);
    }
    if (x.thump) pitchEnv(p, { semis: x.thump, d: 45 });
    if (x.dub) {
      lfo(p, 1, { shape: 'Sine', sync: '1/2' });
      p.mod('lfo1', 'filter1_cutoff', 0.05);
    }
    bassMacros(p, {
      tone: ftype ? [['filter1_cutoff', 0.25]] : [['osc1_position', 0.35]],
      timbre: [
        ['osc1_warp2_amount', 0.0],
        ['osc1_position', 0.3],
      ].filter((r) => r[1] !== 0),
      move: [{ aux: ['lfo2', 'osc1_coarse', 0.002] }],
      drive: [['osc1_warp1_amount', 0.5]],
      punch: [
        ['env1_decay', -0.25],
        ['osc1_coarse', 0.0],
      ].filter((r) => r[1] !== 0),
      width: [
        ['osc1_detune', 0.15],
        ['osc1_width', 0.2],
      ],
    });
    lfo(p, 2, { shape: 'Sine', rate: 5.5 });
    return entry(name, 'SubBass', p, { type: ['bass', 'sub'], genre, character });
  });
}

// ── 808s ───────────────────────────────────────────────────────────────────────────

const BOOMS = [
  // name, table, position, warp, amount, drop (st), decay ms, glide ms, genre, character
  ['Long Boom', T.basic, SHAPE.sine, 'Soft Saturate', 20, 7, 3200, 90, ['trap'], ['long', 'deep']],
  [
    'Hard Knock Sub',
    T.basic,
    SHAPE.sine,
    'Hard Clip',
    55,
    14,
    1600,
    60,
    ['drill'],
    ['hard', 'punchy'],
  ],
  [
    'Tape Boom',
    T.basic,
    SHAPE.sine,
    'Tape',
    50,
    9,
    2600,
    120,
    ['lo-fi', 'hip-hop'],
    ['warm', 'worn'],
  ],
  ['Folded Boom', 'Sine Fold', 20, 'Off', 0, 10, 2200, 80, ['trap'], ['gritty', 'loud']],
  [
    'Gritty Slide',
    T.basic,
    SHAPE.sine,
    'Pedal Drive',
    60,
    8,
    2800,
    220,
    ['trap'],
    ['distorted', 'gliding'],
  ],
  [
    'Short Punch Sub',
    T.basic,
    SHAPE.sine,
    'Tube',
    30,
    16,
    700,
    40,
    ['hip-hop'],
    ['short', 'punchy'],
  ],
  ['Velvet Boom', T.basic, SHAPE.sine, 'Off', 0, 5, 3600, 160, ['r&b'], ['smooth', 'long']],
  ['Diode Boom', T.basic, SHAPE.sine, 'Diode', 45, 12, 2000, 90, ['drill'], ['bright', 'hard']],
  ['Lopsided Boom', T.basic, SHAPE.sine, 'Lopsided', 50, 9, 2400, 100, ['trap'], ['odd', 'thick']],
  ['Octave Boom', 'Sub Octaves', 20, 'Soft Clip', 35, 7, 2600, 110, ['trap'], ['thick', 'layered']],
  ['Drive Boom', 'Drive Sweep', 55, 'Off', 0, 11, 2200, 90, ['phonk'], ['saturated', 'loud']],
  [
    'Glide Monster',
    T.basic,
    SHAPE.sine,
    'Sine Fold',
    40,
    12,
    3400,
    300,
    ['trap'],
    ['huge', 'gliding'],
  ],
  ['Soft Boom', T.basic, SHAPE.triangle, 'Off', 0, 6, 2400, 80, ['pop'], ['soft', 'round']],
  [
    'Rattle Boom',
    T.basic,
    SHAPE.sine,
    'Rectify',
    35,
    10,
    1900,
    70,
    ['phonk'],
    ['rattling', 'gritty'],
  ],
  [
    'Punch Tail Sub',
    T.basic,
    SHAPE.sine,
    'Arc Shaper',
    45,
    18,
    1400,
    60,
    ['drill'],
    ['punchy', 'tight'],
  ],
  [
    'Cloud Boom',
    T.basic,
    SHAPE.sine,
    'Soft Saturate',
    15,
    4,
    4200,
    200,
    ['ambient', 'trap'],
    ['long', 'airy'],
  ],
  [
    'Square Boom',
    T.basic,
    SHAPE.square,
    'Off',
    0,
    9,
    1800,
    90,
    ['trap'],
    ['buzzy', 'hard'],
    'Low Pass 24',
  ],
  [
    'Zero Boom',
    T.basic,
    SHAPE.sine,
    'Zero Square',
    35,
    10,
    2100,
    90,
    ['hip-hop'],
    ['hollow', 'gritty'],
  ],
];

function booms() {
  return BOOMS.map(
    ([name, table, position, warp, amount, drop, decay, glide, genre, character, ft]) => {
      const p = new Patch();
      mono(p, { glide });
      p.v('glide_legato', true);
      p.osc(1, { table, position, warp1: warp, warp1_amount: amount, level: 85 });
      if (ft) p.filter(1, { type: ft, cutoff: 600, resonance: 10, key_track: 60 });
      amp(p, 1, decay, 0, 350);
      pitchEnv(p, { semis: drop, d: 55 });
      p.mod('velocity', 'osc1_warp1_amount', 0.15);
      bassMacros(p, {
        toneLabel: 'Tone',
        tone: ft ? [['filter1_cutoff', 0.3]] : [['osc1_position', 0.25]],
        timbreLabel: 'Knock',
        timbre: [['env3_decay', 0.3]],
        moveLabel: 'Sway',
        move: [{ aux: ['lfo2', 'osc1_coarse', 0.003] }],
        drive: [['osc1_warp1_amount', 0.45]],
        sub: [['osc1_level', 0.15]],
        punchLabel: 'Length',
        punch: [['env1_decay', 0.3]],
        width: [
          ['osc1_detune', 0.2],
          ['osc1_blend', 0.2],
        ],
      });
      lfo(p, 2, { shape: 'Sine', rate: 4.5 });
      return entry(name, 'Sub808', p, { type: ['bass', 'sub bass'], genre, character }, [28, 55]);
    },
  );
}

// ── Reeses ─────────────────────────────────────────────────────────────────────────

const REESES = [
  // name, table, osc2 table, fine (¢), filter, cutoff, res, lfo sync, lfo amount, extra
  ['Classic Reese', T.saw, T.saw, 22, 'Low Pass 24', 900, 15, '2 Bars', 0.08, {}],
  ['Dark Reese', T.saw, T.saw, 14, 'Ladder Low 24', 380, 25, '4 Bars', 0.06, {}],
  ['Phased Reese', T.saw, T.saw, 28, 'Phaser Low', 1200, 35, '1 Bar', 0.12, {}],
  ['Grit Reese', 'Grit Sweep', T.saw, 20, 'Low Pass 24', 1100, 20, '2 Bars', 0.1, { drive: 40 }],
  ['Hollow Reese', T.square, T.saw, 18, 'Notch 24', 700, 40, '1 Bar', 0.15, {}],
  ['Comb Reese', T.saw, T.saw, 25, 'Comb Low Damp', 500, 55, '2 Bars', 0.1, {}],
  ['Wide Reese', T.saw, T.saw, 35, 'Low Pass 18', 1400, 10, '2 Bars', 0.05, { unison: 4 }],
  ['Narrow Reese', T.saw, T.saw, 9, 'Low Pass 24', 650, 20, '4 Bars', 0.07, {}],
  [
    'Ice Reese',
    'Harmonic Ladder',
    'Harmonic Ladder',
    24,
    'Band Pass 24',
    900,
    30,
    '1 Bar',
    0.12,
    { pos: 80 },
  ],
  ['Tar Reese', T.saw, T.saw, 16, 'Diode Low 24', 260, 30, '4 Bars', 0.08, { drive: 55 }],
  ['Choral Reese', 'Choir Vowels', T.saw, 20, 'Low Pass 12', 1300, 10, '2 Bars', 0.1, { pos: 40 }],
  ['Resonant Reese', 'Resonant Saw', T.saw, 21, 'Low Pass 24', 1000, 25, '1 Bar', 0.1, { pos: 30 }],
  ['Undertow Reese', T.saw, T.saw, 30, 'Ladder Driven 24', 450, 35, '8 Bars', 0.1, { drive: 30 }],
  [
    'Brass Reese',
    'Brass Bloom',
    'Brass Bloom',
    19,
    'Low Pass 12',
    1600,
    10,
    '2 Bars',
    0.06,
    { pos: 60 },
  ],
  ['Fog Reese', T.saw, T.saw, 26, 'All-Pass Smear', 800, 40, '2 Bars', 0.1, {}],
  ['Pinpoint Reese', T.pulse, T.saw, 23, 'High Pass 12', 180, 20, '1 Bar', 0.08, { pos: 70 }],
  [
    'Slate Reese',
    'Digital Spectra',
    T.saw,
    17,
    'Low Pass 24',
    1200,
    15,
    '2 Bars',
    0.08,
    { pos: 45 },
  ],
  ['Sour Reese', T.saw, 'FM Octave', 12, 'Dual Low Notch', 900, 30, '1/2', 0.1, { pos2: 50 }],
];

function reeses() {
  return REESES.map(([name, t1, t2, fine, ftype, cutoff, res, sync, amount, x]) => {
    const p = new Patch();
    mono(p, { glide: 45 });
    p.osc(1, {
      table: t1,
      position: x.pos ?? 0,
      octave: -1,
      unison: x.unison ?? 2,
      detune: 18,
      level: 70,
      fine: -fine / 2,
    });
    p.osc(2, {
      table: t2,
      position: x.pos2 ?? 0,
      octave: -1,
      unison: 2,
      detune: 22,
      level: 65,
      fine: fine / 2,
    });
    p.sub({ shape: 'Sine', octave: -1, level: 55, route: 'Direct' });
    p.filter(1, { type: ftype, cutoff, resonance: res, drive: x.drive ?? 15, key_track: 40 });
    amp(p, 4, 500, 100, 140);
    lfo(p, 1, { shape: 'Sine', sync });
    p.mod('lfo1', 'filter1_cutoff', amount);
    bassMacros(p, {
      timbre: [
        ['osc1_position', 0.4],
        ['osc2_position', 0.4],
      ],
      move: [{ aux: ['lfo1', 'filter1_cutoff', 0.12] }],
      width: [
        ['osc1_detune', 0.3],
        ['osc2_detune', 0.3],
        ['osc2_fine', 0.08],
      ],
    });
    return entry(name, 'ReeseBass', p, {
      type: ['bass', 'reese'],
      genre: ['drum and bass', 'neurofunk'],
      character: ['detuned', x.drive ? 'gritty' : 'dark'],
    });
  });
}

// ── Wubs (the LFO-driven bass) ─────────────────────────────────────────────────────

const WUBS = [
  // name, table, position, filter, cutoff, res, sync, depth, target, genre, character
  [
    'Quarter Wub',
    T.saw,
    0,
    'Low Pass 24',
    250,
    35,
    '1/4',
    0.35,
    'cut',
    ['dubstep'],
    ['classic', 'rhythmic'],
  ],
  [
    'Eighth Wub',
    T.square,
    0,
    'Ladder Low 24',
    220,
    45,
    '1/8',
    0.38,
    'cut',
    ['dubstep'],
    ['fast', 'rhythmic'],
  ],
  [
    'Triplet Talker',
    'Talk Sweep',
    0,
    'Low Pass 12',
    2200,
    10,
    '1/8T',
    0.8,
    'pos',
    ['riddim'],
    ['talking', 'vocal'],
  ],
  [
    'Vowel Throb',
    T.saw,
    0,
    'Vowel Deep',
    600,
    50,
    '1/4',
    0.3,
    'cut',
    ['dubstep'],
    ['vocal', 'rhythmic'],
  ],
  [
    'Half Time Throb',
    'Grit Sweep',
    20,
    'Ladder Driven 24',
    300,
    40,
    '1/2',
    0.35,
    'cut',
    ['dubstep'],
    ['heavy', 'slow'],
  ],
  [
    'Sixteenth Chatter',
    T.saw,
    0,
    'Band Pass 24',
    700,
    35,
    '1/16',
    0.3,
    'cut',
    ['riddim'],
    ['fast', 'chattering'],
  ],
  [
    'Dotted Wub',
    'FM Octave',
    30,
    'Low Pass 24',
    280,
    30,
    '1/4D',
    0.35,
    'cut',
    ['dubstep'],
    ['syncopated', 'metallic'],
  ],
  [
    'Squelch Throb',
    T.saw,
    0,
    'Diode Squelch 24',
    260,
    55,
    '1/8',
    0.34,
    'cut',
    ['brostep'],
    ['squelchy', 'aggressive'],
  ],
  [
    'Formant Wub',
    T.formant,
    0,
    'Low Pass 12',
    3000,
    10,
    '1/4',
    0.85,
    'pos',
    ['riddim'],
    ['vocal', 'moving'],
  ],
  [
    'Dual Band Wub',
    T.saw,
    0,
    'Dual Low Band',
    400,
    40,
    '1/8',
    0.32,
    'cut',
    ['dubstep'],
    ['wide', 'rhythmic'],
  ],
  [
    'Slow Swell Wub',
    T.saw,
    0,
    'Low Pass 24',
    200,
    30,
    '1 Bar',
    0.4,
    'cut',
    ['future bass'],
    ['slow', 'swelling'],
  ],
  ['Wah Bass', T.vowel, 0, 'Peak 12', 900, 35, '1/8', 0.7, 'pos', ['dubstep'], ['vocal', 'funky']],
  [
    'Warp Wub',
    T.basic,
    SHAPE.saw,
    'Low Pass 18',
    1500,
    15,
    '1/8',
    0.7,
    'warp',
    ['riddim'],
    ['warped', 'aggressive'],
  ],
  [
    'Comb Wub',
    T.saw,
    0,
    'Comb Resonant',
    300,
    50,
    '1/8T',
    0.3,
    'cut',
    ['dubstep'],
    ['metallic', 'rhythmic'],
  ],
  [
    'Bounce Wub',
    T.square,
    0,
    'Sallen-Key Low 12',
    300,
    40,
    '1/4T',
    0.36,
    'cut',
    ['midtempo'],
    ['bouncy', 'round'],
  ],
];

function wubs() {
  return WUBS.map(
    ([name, table, position, ftype, cutoff, res, sync, depth, target, genre, character]) => {
      const p = new Patch();
      mono(p, { glide: 35 });
      p.osc(1, { table, position, unison: 3, detune: 15, level: 80, octave: -1 });
      if (target === 'warp') p.v('osc1_warp1', 'Bend Both');
      p.sub({ shape: 'Sine', octave: 0, level: 55, route: 'Direct' });
      p.filter(1, { type: ftype, cutoff, resonance: res, drive: 25, key_track: 30 });
      amp(p, 3, 500, 100, 120);
      lfo(p, 1, { shape: 'Sine', sync, mode: 'Retrigger' });
      const dest =
        target === 'cut'
          ? 'filter1_cutoff'
          : target === 'pos'
            ? 'osc1_position'
            : 'osc1_warp1_amount';
      p.mod('lfo1', dest, depth, { unipolar: true });
      bassMacros(p, {
        timbre: [['osc1_position', target === 'pos' ? 0.15 : 0.4]],
        moveLabel: 'Wub Depth',
        move: [{ aux: ['lfo1', dest, depth * 0.5, { unipolar: true }] }],
        drive: [['filter1_drive', 0.6]],
        sub: [['sub_level', 0.5]],
      });
      return entry(name, 'WobbleBass', p, { type: ['bass', 'wub'], genre, character });
    },
  );
}

// ── Growls ─────────────────────────────────────────────────────────────────────────

const GROWLS = [
  // name, table, warp1, w1 amount, warp2, w2 amount, filter, cutoff, mover, sync, genre, character
  [
    'Throat Growl',
    'Talk Sweep',
    'FM Linear',
    30,
    'Sine Fold',
    20,
    'Low Pass 12',
    3500,
    'pos',
    '1/4',
    ['dubstep'],
    ['vocal', 'aggressive'],
  ],
  [
    'Iron Growl',
    'Grit Sweep',
    'Hard Clip',
    40,
    'Off',
    0,
    'Comb Plus',
    400,
    'cut',
    '1/8',
    ['neurofunk'],
    ['metallic', 'hard'],
  ],
  [
    'Chew Growl',
    T.vowel,
    'Phase Distort',
    40,
    'Soft Clip',
    30,
    'Vowel Bright',
    900,
    'pos',
    '1/8T',
    ['riddim'],
    ['chewy', 'vocal'],
  ],
  [
    'Saw Throat',
    T.saw,
    'FM Exponential',
    35,
    'Tube',
    30,
    'Hot Band',
    800,
    'warp',
    '1/8',
    ['dubstep'],
    ['raw', 'aggressive'],
  ],
  [
    'Spit Growl',
    'FM Metal',
    'Bend Both',
    30,
    'Diode',
    40,
    'Low Pass 24',
    2500,
    'pos',
    '1/16',
    ['neurofunk'],
    ['spitting', 'bright'],
  ],
  [
    'Howl Growl',
    T.formant,
    'Sine Fold',
    45,
    'Off',
    0,
    'Howl Band 12',
    700,
    'pos',
    '1/4D',
    ['dubstep'],
    ['howling', 'vocal'],
  ],
  [
    'Folded Growl',
    'Folded Saw',
    'Off',
    0,
    'Soft Clip',
    25,
    'Low Pass 18',
    1800,
    'pos',
    '1/8',
    ['riddim'],
    ['folded', 'heavy'],
  ],
  [
    'Trench Growl',
    'Sub Octaves',
    'FM Linear',
    50,
    'Pedal Drive',
    40,
    'Ladder Driven 24',
    500,
    'cut',
    '1/2',
    ['neurofunk'],
    ['dark', 'deep'],
  ],
  [
    'Wasp Growl',
    T.sync,
    'Hard Sync',
    50,
    'Hard Clip',
    30,
    'Band Pass 24',
    1500,
    'warp',
    '1/16',
    ['neurofunk'],
    ['buzzing', 'bright'],
  ],
  [
    'Murk Growl',
    'Choir Vowels',
    'Phase Mod',
    35,
    'Tape',
    40,
    'Low Pass 24',
    700,
    'pos',
    '1/4',
    ['dubstep'],
    ['murky', 'vocal'],
  ],
  [
    'Bark Growl',
    'Talk Sweep',
    'Ring Mod',
    25,
    'Hard Clip',
    35,
    'Hot Low',
    1600,
    'pos',
    '1/8',
    ['riddim'],
    ['barking', 'hard'],
  ],
  [
    'Ripsaw Growl',
    T.saw,
    'Skew Both',
    50,
    'Linear Fold',
    35,
    'Comb Hard',
    300,
    'warp',
    '1/16',
    ['neurofunk'],
    ['tearing', 'aggressive'],
  ],
  [
    'Sermon Growl',
    T.vowel,
    'Odd/Even',
    40,
    'Tube',
    30,
    'Vowel Deep',
    700,
    'pos',
    '1/2',
    ['dubstep'],
    ['preaching', 'vocal'],
  ],
  [
    'Steel Growl',
    'FM Twelfth',
    'FM Through-Zero',
    35,
    'Soft Clip',
    30,
    'Peak 24',
    1200,
    'pos',
    '1/8T',
    ['neurofunk'],
    ['metallic', 'cold'],
  ],
  [
    'Flint Growl',
    'Bit Steps',
    'Quantize',
    30,
    'Diode Hard',
    40,
    'Low Pass 24',
    2000,
    'pos',
    '1/8',
    ['riddim'],
    ['digital', 'gritty'],
  ],
  [
    'Brine Growl',
    'Resonant Pulse',
    'Bend In',
    40,
    'Sine Fold',
    30,
    'Phaser Band',
    900,
    'pos',
    '1/4T',
    ['dubstep'],
    ['watery', 'moving'],
  ],
  [
    'Squall Growl',
    'Digital Spectra',
    'Mirror',
    40,
    'Hard Clip',
    35,
    'Dual Band Band',
    800,
    'pos',
    '1/16',
    ['neurofunk'],
    ['chaotic', 'bright'],
  ],
  [
    'Collapse Growl',
    'Grit Sweep',
    'FM Exponential',
    45,
    'Rectify',
    30,
    'Low Fold',
    900,
    'cut',
    '1/4',
    ['dubstep'],
    ['crushing', 'heavy'],
  ],
  [
    'Engine Growl',
    T.pulse,
    'Pulse Width',
    40,
    'Tube',
    50,
    'Ladder Buzz 24',
    600,
    'warp',
    '1/8',
    ['midtempo'],
    ['mechanical', 'gritty'],
  ],
  [
    'Velcro Growl',
    'Comb Sweep',
    'Phase Distort',
    35,
    'Soft Clip',
    30,
    'Comb Crush',
    500,
    'pos',
    '1/8T',
    ['riddim'],
    ['scratchy', 'tight'],
  ],
];

function growls() {
  return GROWLS.map(
    ([name, table, w1, a1, w2, a2, ftype, cutoff, mover, sync, genre, character]) => {
      const p = new Patch();
      mono(p, { glide: 40 });
      p.osc(1, {
        table,
        position: 10,
        warp1: w1,
        warp1_amount: a1,
        warp2: w2,
        warp2_amount: a2,
        unison: 2,
        detune: 12,
        level: 78,
        octave: -1,
      });
      if (/FM|Phase Mod|Ring|Through/.test(w1)) {
        p.v('osc1_warp1_source', 'Osc 2');
        p.osc(2, {
          table: T.basic,
          position: SHAPE.sine,
          level: 0,
          octave: -1,
          semi: 7,
          route: 'Direct',
        });
      }
      p.sub({ shape: 'Sine', octave: 0, level: 50, route: 'Direct' });
      p.filter(1, { type: ftype, cutoff, resonance: 30, drive: 20, key_track: 30 });
      amp(p, 2, 400, 100, 110);
      lfo(p, 1, { shape: mover === 'cut' ? 'Triangle' : 'Saw Down', sync, mode: 'Retrigger' });
      const dest =
        mover === 'pos'
          ? 'osc1_position'
          : mover === 'cut'
            ? 'filter1_cutoff'
            : 'osc1_warp1_amount';
      p.mod('lfo1', dest, mover === 'cut' ? 0.3 : 0.6, { unipolar: true });
      filterEnv(p, { amount: 0.15, d: 180, s: 0, r: 100 });
      bassMacros(p, {
        timbreLabel: 'Growl',
        timbre: [
          ['osc1_warp1_amount', 0.4],
          ['osc1_warp2_amount', 0.3],
        ],
        move: [{ aux: ['lfo1', dest, 0.3, { unipolar: true }] }],
        moveLabel: 'Movement',
        drive: [
          ['osc1_warp2_amount', 0.4],
          ['filter1_drive', 0.5],
        ],
        punch: [{ aux: ['env2', 'filter1_cutoff', 0.25] }],
      });
      return entry(name, 'GrowlBass', p, { type: ['bass', 'growl'], genre, character });
    },
  );
}

// ── Plucked basses ─────────────────────────────────────────────────────────────────

const PLUCKS = [
  // name, table, position, filter, cutoff, env amount, decay, poly, genre, character
  [
    'Rubber Pluck Bass',
    T.square,
    0,
    'Low Pass 24',
    180,
    0.35,
    220,
    false,
    ['house'],
    ['rubbery', 'round'],
  ],
  [
    'Saw Pluck Bass',
    T.saw,
    0,
    'Low Pass 24',
    220,
    0.4,
    260,
    false,
    ['electro'],
    ['bright', 'snappy'],
  ],
  [
    'Deep House Pluck',
    T.basic,
    SHAPE.triangle,
    'Low Pass 12',
    300,
    0.3,
    300,
    false,
    ['deep house'],
    ['soft', 'warm'],
  ],
  [
    'Garage Pluck',
    'Hollow Square',
    50,
    'Ladder Low 24',
    250,
    0.35,
    200,
    false,
    ['uk garage'],
    ['hollow', 'bouncy'],
  ],
  [
    'Knock Pluck',
    'Resonant Pulse',
    20,
    'Low Pass 18',
    400,
    0.3,
    140,
    false,
    ['tech house'],
    ['knocking', 'short'],
  ],
  [
    'Disco Octave Pluck',
    T.saw,
    0,
    'Low Pass 24',
    300,
    0.35,
    240,
    true,
    ['disco', 'nu-disco'],
    ['funky', 'bright'],
    { octaves: true },
  ],
  [
    'Muted Pluck Bass',
    'Pluck Comb',
    60,
    'Low Pass 12',
    350,
    0.25,
    160,
    false,
    ['funk'],
    ['muted', 'tight'],
  ],
  [
    'Pulse Pluck Bass',
    T.pulse,
    40,
    'Sallen-Key Low 12',
    260,
    0.35,
    230,
    false,
    ['synthwave'],
    ['retro', 'snappy'],
  ],
  [
    'Wooden Pluck Bass',
    'Tine',
    30,
    'Low Pass 12',
    500,
    0.25,
    180,
    false,
    ['afro house'],
    ['woody', 'dry'],
  ],
  [
    'Fat Pluck Bass',
    T.saw,
    0,
    'Ladder Low 24',
    200,
    0.4,
    320,
    false,
    ['electro house'],
    ['fat', 'punchy'],
    { unison: 3 },
  ],
  [
    'Glass Pluck Bass',
    'Glass Partials',
    40,
    'Low Pass 12',
    900,
    0.25,
    250,
    false,
    ['future garage'],
    ['glassy', 'clean'],
  ],
  [
    'Drip Pluck Bass',
    T.basic,
    SHAPE.saw,
    'Band Pass 12',
    300,
    0.4,
    150,
    false,
    ['minimal'],
    ['drippy', 'tight'],
  ],
];

function plucks() {
  return PLUCKS.map(
    ([name, table, position, ftype, cutoff, envAmt, decay, poly, genre, character, x = {}]) => {
      const p = new Patch();
      if (!poly) mono(p, { legato: false, glide: 0 });
      p.osc(1, { table, position, level: 80, unison: x.unison ?? 1, detune: 15 });
      if (x.octaves) p.osc(2, { table, position, level: 55, octave: 1 });
      p.sub({ shape: 'Sine', octave: -1, level: 45, route: 'Direct' });
      p.filter(1, { type: ftype, cutoff, resonance: 25, key_track: 50 });
      amp(p, 1, decay * 2, 0, 90);
      filterEnv(p, { amount: envAmt, d: decay, s: 0, r: 80, vel: 40 });
      bassMacros(p, {
        punchLabel: 'Snap',
        punch: [{ aux: ['env2', 'filter1_cutoff', 0.25] }, ['env2_decay', 0.2]],
        lastLabel: 'Decay',
        last: [
          ['env1_decay', 0.35],
          ['env2_decay', 0.25],
        ],
        move: [{ aux: ['lfo1', 'filter1_cutoff', 0.08] }],
      });
      lfo(p, 1, { shape: 'Triangle', sync: '1 Bar' });
      return entry(name, 'PluckBass', p, { type: ['bass', 'pluck'], genre, character });
    },
  );
}

// ── Acid ───────────────────────────────────────────────────────────────────────────

const ACIDS = [
  ['Acid Line', T.saw, 'Diode Squelch 24', 300, 70, 0.45, 180],
  ['Square Acid', T.square, 'Diode Squelch 24', 280, 72, 0.42, 200],
  ['Ladder Squelch', T.saw, 'Ladder Low 24', 250, 75, 0.5, 160],
  ['Rubber Acid', T.square, 'Diode Low 18', 320, 65, 0.4, 260],
  ['Screaming Acid', T.saw, 'Ladder Driven 24', 350, 82, 0.5, 140],
  ['Soft Acid', T.saw, 'Low Pass 18', 400, 55, 0.35, 300],
  ['Acid Bend', T.saw, 'Diode Squelch 24', 260, 70, 0.48, 170],
  ['Bubble Acid', T.pulse, 'Sallen-Key Low 12', 330, 70, 0.4, 210],
  ['Distorted Acid', T.saw, 'Hot Low', 260, 60, 0.5, 160],
  ['Glass Acid', 'Resonant Saw', 'Diode Squelch 24', 480, 62, 0.4, 260],
];

function acids() {
  return ACIDS.map(([name, table, ftype, cutoff, res, envAmt, decay], i) => {
    const p = new Patch();
    mono(p, { legato: true, glide: 70 });
    p.v('glide_legato', true);
    p.osc(1, { table, position: table === T.pulse ? 55 : 15, level: 80 });
    if (name === 'Distorted Acid') p.v('osc1_warp1', 'Pedal Drive').v('osc1_warp1_amount', 50);
    if (name === 'Acid Bend') pitchEnv(p, { semis: -3, d: 120 });
    p.filter(1, { type: ftype, cutoff, resonance: res, drive: 25 + i * 3, key_track: 40 });
    amp(p, 1, 400, 70, 60);
    filterEnv(p, { amount: envAmt, d: decay, s: 5, r: 80 });
    p.mod('velocity', 'filter1_cutoff', 0.12);
    bassMacros(p, {
      timbreLabel: 'Resonance',
      timbre: [['filter1_resonance', 0.25]],
      moveLabel: 'Accent',
      move: [{ aux: ['velocity', 'filter1_cutoff', 0.2] }],
      punchLabel: 'Env Mod',
      punch: [{ aux: ['env2', 'filter1_cutoff', 0.3] }],
      lastLabel: 'Decay',
      last: [['env2_decay', 0.35]],
    });
    return entry(
      name,
      'AcidBass',
      p,
      {
        type: ['bass', 'acid'],
        genre: ['acid house', 'techno'],
        character: ['squelchy', 'resonant'],
      },
      [28, 64],
    );
  });
}

// ── FM basses ──────────────────────────────────────────────────────────────────────

const FMS = [
  ['Tine Bass', 'FM Unison', 0.55, 380, ['r&b'], ['tine', 'smooth']],
  ['Bell Bass', 'FM Metal', 0.45, 500, ['future bass'], ['bell', 'bright']],
  ['Clang Bass', 'FM Metal', 0.7, 220, ['electro'], ['clangy', 'hard']],
  ['Glass FM Bass', 'FM Twelfth', 0.5, 450, ['house'], ['glassy', 'hollow']],
  ['Wire Bass', 'FM Octave', 0.6, 260, ['techno'], ['wiry', 'tight']],
  ['Chrome Bass', 'FM Octave', 0.4, 700, ['synthwave'], ['shiny', 'smooth']],
  ['Ivory Bass', 'FM Unison', 0.3, 900, ['pop'], ['soft', 'round']],
  ['Ember FM Bass', 'FM Twelfth', 0.65, 300, ['drum and bass'], ['warm', 'gritty']],
  ['Frost FM Bass', 'FM Metal', 0.3, 800, ['ambient'], ['cold', 'airy']],
  ['Copper FM Bass', 'FM Unison', 0.75, 200, ['funk'], ['punchy', 'bright']],
  ['Slap FM Bass', 'FM Octave', 0.8, 160, ['funk', 'synth pop'], ['slappy', 'percussive']],
  ['Deep FM Bass', 'FM Unison', 0.25, 1200, ['deep house'], ['deep', 'soft']],
];

function fmBasses() {
  return FMS.map(([name, table, amount, decay, genre, character]) => {
    const p = new Patch();
    mono(p, { legato: false, glide: 15 });
    p.osc(1, { table, position: 5, level: 80 });
    p.sub({ shape: 'Sine', octave: 0, level: 55, route: 'Direct' });
    amp(p, 1, decay * 3, 30, 120);
    p.env(2, { attack: 0, decay, sustain: 10, release: 150 });
    p.mod('env2', 'osc1_position', amount);
    p.mod('velocity', 'osc1_position', 0.15);
    p.filter(1, { type: 'Low Pass 12', cutoff: 6000, resonance: 5, key_track: 50 });
    bassMacros(p, {
      timbreLabel: 'Index',
      timbre: [['osc1_position', 0.35]],
      moveLabel: 'Index Decay',
      move: [['env2_decay', 0.35]],
      punchLabel: 'Attack Bite',
      punch: [{ aux: ['env2', 'osc1_position', 0.25] }],
      drive: [['osc1_warp1_amount', 0.5]],
    });
    p.v('osc1_warp1', 'Soft Saturate');
    return entry(name, 'FmBass', p, { type: ['bass', 'fm'], genre, character });
  });
}

// ── Hard, bouncing and analog mono basses ──────────────────────────────────────────

const HARDS = [
  [
    'Hard Kick Bass',
    T.saw,
    'Hard Clip',
    60,
    'Low Pass 24',
    700,
    14,
    'HardBass',
    ['hard dance'],
    ['distorted', 'driving'],
  ],
  [
    'Raw Saw Bass',
    T.saw,
    'Pedal Drive',
    55,
    'Ladder Driven 24',
    900,
    0,
    'HardBass',
    ['industrial'],
    ['raw', 'loud'],
  ],
  [
    'Rave Stab Bass',
    'Grit Sweep',
    'Hard Clip',
    45,
    'Low Pass 18',
    1400,
    0,
    'HardBass',
    ['rave', 'hardcore'],
    ['bright', 'hard'],
  ],
  [
    'Pumping Hard Bass',
    T.square,
    'Tube',
    60,
    'Low Pass 24',
    500,
    10,
    'HardBass',
    ['hard techno'],
    ['pumping', 'gritty'],
  ],
  [
    'Overdriven Bass',
    'Drive Sweep',
    'Tape',
    50,
    'Low Pass 12',
    1100,
    0,
    'HardBass',
    ['rock'],
    ['driven', 'thick'],
  ],
  [
    'Crushed Bass',
    'Bit Steps',
    'Diode Hard',
    40,
    'Low Crush',
    1200,
    0,
    'HardBass',
    ['breakcore'],
    ['crushed', 'digital'],
  ],
  [
    'Donk Bounce',
    'Resonant Pulse',
    'Off',
    0,
    'Low Pass 18',
    900,
    12,
    'DonkBass',
    ['bounce'],
    ['bouncy', 'hollow'],
  ],
  [
    'Boing Bass',
    T.square,
    'Off',
    0,
    'Band Pass 12',
    700,
    18,
    'DonkBass',
    ['hard house'],
    ['boingy', 'short'],
  ],
  [
    'Bouncing Ball Bass',
    'Hollow Square',
    'Off',
    0,
    'Peak 12',
    900,
    10,
    'DonkBass',
    ['scouse house'],
    ['bouncy', 'bright'],
  ],
  [
    'Tub Bass',
    T.basic,
    'Bend Out',
    40,
    'Low Pass 12',
    600,
    14,
    'DonkBass',
    ['bounce'],
    ['hollow', 'fun'],
  ],
];

function hards() {
  return HARDS.map(([name, table, warp, amount, ftype, cutoff, drop, base, genre, character]) => {
    const p = new Patch();
    mono(p, { legato: false, glide: 0 });
    p.osc(1, {
      table,
      position: table === T.basic ? SHAPE.saw : 20,
      warp1: warp,
      warp1_amount: amount,
      level: 80,
      unison: 2,
      detune: 10,
    });
    p.sub({ shape: 'Sine', octave: -1, level: 50, route: 'Direct' });
    p.filter(1, {
      type: ftype,
      cutoff,
      resonance: base === 'DonkBass' ? 45 : 20,
      drive: 30,
      key_track: 50,
    });
    amp(p, 1, base === 'DonkBass' ? 260 : 500, base === 'DonkBass' ? 0 : 80, 80);
    if (drop) pitchEnv(p, { semis: drop, d: base === 'DonkBass' ? 70 : 35 });
    filterEnv(p, { amount: 0.25, d: 160, s: 0, r: 80 });
    bassMacros(p, {
      timbre: [
        ['osc1_position', 0.4],
        ['osc1_warp1_amount', 0.2],
      ],
      move: [{ aux: ['lfo1', 'filter1_cutoff', 0.1] }],
      punch: [{ aux: ['env2', 'filter1_cutoff', 0.25] }],
      drive: [
        ['osc1_warp1_amount', 0.4],
        ['filter1_drive', 0.4],
      ],
    });
    lfo(p, 1, { shape: 'Square', sync: '1/16' });
    return entry(name, base, p, {
      type: ['bass', base === 'DonkBass' ? 'bounce' : 'hard'],
      genre,
      character,
    });
  });
}

const ANALOGS = [
  [
    'Ladder Mono',
    T.saw,
    'Ladder Low 24',
    400,
    30,
    0.3,
    'AcidBass',
    ['synthwave'],
    ['analog', 'fat'],
  ],
  [
    'Three Saw Mono',
    T.saw,
    'Ladder Low 24',
    600,
    20,
    0.25,
    'PluckBass',
    ['funk', 'electro'],
    ['fat', 'detuned'],
    { stack: true },
  ],
  [
    'Sync Bass',
    T.sync,
    'Low Pass 24',
    1500,
    15,
    0.2,
    'HardBass',
    ['electro'],
    ['synced', 'bright'],
  ],
  [
    'Pulse Width Bass',
    T.pulse,
    'Low Pass 24',
    700,
    20,
    0.25,
    'PluckBass',
    ['synthwave'],
    ['moving', 'retro'],
    { pwm: true },
  ],
  ['Velvet Mono', T.saw, 'Low Pass 12', 500, 10, 0.2, 'SubBass', ['r&b'], ['smooth', 'warm']],
  [
    'Copper Mono',
    'Brass Bloom',
    'Ladder Low 18',
    800,
    25,
    0.3,
    'PluckBass',
    ['funk'],
    ['brassy', 'punchy'],
  ],
  [
    'Midnight Mono',
    T.saw,
    'Diode Low 24',
    350,
    35,
    0.3,
    'AcidBass',
    ['darkwave'],
    ['dark', 'resonant'],
  ],
  [
    'Brute Mono',
    'Grit Sweep',
    'Ladder Driven 24',
    500,
    30,
    0.35,
    'HardBass',
    ['techno'],
    ['brutal', 'driven'],
  ],
  [
    'Pillow Mono',
    T.basic,
    'Low Pass 12',
    450,
    5,
    0.15,
    'SubBass',
    ['chill'],
    ['soft', 'pillowy'],
    { pos: SHAPE.triangle },
  ],
  [
    'Neon Mono',
    T.square,
    'Sallen-Key Low 12',
    900,
    30,
    0.3,
    'PluckBass',
    ['synthwave'],
    ['neon', 'bright'],
  ],
  [
    'Chalk Mono',
    'Hollow Square',
    'Low Pass 18',
    600,
    20,
    0.2,
    'PluckBass',
    ['indie'],
    ['dry', 'hollow'],
  ],
  [
    'Hoover Bass',
    T.pulse,
    'Low Pass 12',
    2200,
    10,
    0.1,
    'ReeseBass',
    ['rave'],
    ['hoover', 'huge'],
    { hoover: true },
  ],
];

function analogs() {
  return ANALOGS.map(
    ([name, table, ftype, cutoff, res, envAmt, base, genre, character, x = {}]) => {
      const p = new Patch();
      mono(p, { legato: true, glide: 50 });
      p.osc(1, {
        table,
        position: x.pos ?? (table === T.pulse ? 30 : 0),
        level: 75,
        unison: x.hoover ? 5 : 1,
        detune: x.hoover ? 45 : 20,
      });
      if (x.stack) {
        p.osc(2, { table: T.saw, level: 65, fine: 9 });
        p.osc(3, { table: T.saw, level: 55, fine: -11, octave: -1 });
      }
      if (x.hoover) {
        p.osc(2, { table: T.saw, level: 60, octave: -1, unison: 3, detune: 35 });
        p.v('glide', 250);
        pitchEnv(p, { semis: -5, d: 300, oscs: [1, 2] });
      }
      if (x.pwm) {
        lfo(p, 2, { shape: 'Triangle', rate: 0.6 });
        p.mod('lfo2', 'osc1_position', 0.25);
      }
      p.sub({ shape: 'Sine', octave: -1, level: 45, route: 'Direct' });
      p.filter(1, { type: ftype, cutoff, resonance: res, drive: 15, key_track: 50 });
      amp(p, 2, 600, 85, 120);
      filterEnv(p, { amount: envAmt, d: 280, s: 15, r: 120, vel: 30 });
      bassMacros(p, {
        timbre: [['osc1_position', 0.35]],
        move: [{ aux: ['lfo1', 'filter1_cutoff', 0.08] }],
        punch: [{ aux: ['env2', 'filter1_cutoff', 0.25] }],
        width: x.stack
          ? [
              ['osc2_fine', 0.08],
              ['osc3_fine', -0.08],
            ]
          : [
              ['osc1_detune', 0.25],
              ['osc1_blend', 0.2],
            ],
      });
      lfo(p, 1, { shape: 'Sine', sync: '1 Bar' });
      return entry(name, base, p, { type: ['bass', 'analog'], genre, character });
    },
  );
}

// ── Played basses (MIDI Master's library, layered) ─────────────────────────────────

const PLAYED = [
  // name, instrument, base, sine layer, filter cutoff, genre, character
  ['Upright Night', 'factory.uprightbass', 'UprightBass', 25, 2400, ['jazz'], ['woody', 'warm']],
  [
    'Upright Studio',
    'factory.uprightbass',
    'UprightBass',
    0,
    5200,
    ['soul', 'jazz'],
    ['natural', 'clear'],
  ],
  [
    'Upright Dub',
    'factory.uprightbass',
    'UprightBass',
    45,
    1200,
    ['dub', 'lo-fi'],
    ['deep', 'round'],
  ],
  ['Slap Funk', 'factory.slapbass', 'SlapBass', 0, 7000, ['funk'], ['snappy', 'bright']],
  ['Slap Round', 'factory.slapbass', 'SlapBass', 35, 2600, ['r&b'], ['thumpy', 'round']],
  [
    'Slap Synth Hybrid',
    'factory.slapbass',
    'SlapBass',
    20,
    4000,
    ['synth pop'],
    ['hybrid', 'punchy'],
    true,
  ],
  [
    'Contrabass Low',
    'factory.doublebass',
    'UprightBass',
    20,
    2000,
    ['cinematic'],
    ['bowed', 'deep'],
  ],
];

function played() {
  return PLAYED.map(([name, instrument, base, layer, cutoff, genre, character, hybrid]) => {
    const p = new Patch();
    p.v('voices', 8);
    p.multisample(1, instrument, { low: 25, high: 63, step: 6, layers: 2, hold: 2.0 });
    p.v('osc1_level', 85);
    p.osc(2, { table: T.basic, position: SHAPE.sine, level: layer, octave: 0, route: 'Direct' });
    if (hybrid) {
      p.osc(3, { table: T.saw, level: 35, route: 'Filter 1' });
      filterEnv(p, { amount: 0.3, d: 200, s: 0, r: 100 });
    }
    p.filter(1, { type: 'Low Pass 12', cutoff, resonance: 5, key_track: 30 });
    amp(p, 1, 2000, 100, 220);
    const rv = reverb(p, { mix: 8 });
    const dr = drive(p, { mix: 0 });
    p.macro(
      1,
      'Character',
      [
        ['filter1_cutoff', 0.35],
        route(p, dr, ['mix', 'wet', 'dry_wet'], 0.5),
        route(p, rv, ['mix', 'wet', 'dry_wet'], 0.25),
      ],
      40,
    );
    p.macro(2, 'Tone', [['filter1_cutoff', 0.3]], 0);
    p.macro(3, 'Body', [['osc2_level', 0.4]], 0);
    p.macro(4, 'Drive', [route(p, dr, ['mix', 'wet', 'dry_wet'], 0.7)], 0);
    p.macro(5, 'Sub', [['osc2_level', 0.5]], 0);
    p.macro(6, 'Attack', [['env1_attack', 0.2]], 0);
    p.macro(7, 'Release', [['env1_release', 0.35]], 0);
    p.macro(8, 'Room', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
    return entry(name, base, p, { type: ['bass', 'acoustic'], genre, character });
  });
}

export function basses() {
  return [
    ...subs(),
    ...booms(),
    ...reeses(),
    ...wubs(),
    ...growls(),
    ...plucks(),
    ...acids(),
    ...fmBasses(),
    ...hards(),
    ...analogs(),
    ...played(),
  ];
}

/**
 * ⛔ **Pads** — warm, string, choir, glass, evolving and drone — the library's Pad family, and
 * the atmospheres and granular and spectral textures beside them.
 */

import { amp, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { chorus, reverb, route } from './fxkit.mjs';

const RANGE = [36, 84];

/**
 * One pad: two oscillators (the second an interval or a second table), noise for air, a slow
 * filter, a slow amp, an LFO or two moving the table and the filter, chorus and a long reverb.
 */
function pad(name, base, v, tags, family = 'Pad') {
  const p = new Patch();
  p.v('voices', 12);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 4,
    detune: v.det ?? 22,
    level: 70,
    warp1: v.warp ?? 'Off',
    warp1_amount: v.warpAmt ?? 0,
  });
  p.osc(2, {
    table: v.table2 ?? v.table,
    position: v.pos2 ?? v.pos ?? 0,
    semi: v.semi2 ?? 0,
    octave: v.oct2 ?? 0,
    fine: v.fine2 ?? 9,
    unison: v.uni2 ?? 3,
    detune: v.det ?? 22,
    level: v.level2 ?? 50,
  });
  p.noise({ type: v.noise ?? 'Pink', level: v.air ?? 0, route: 'Filter 1' });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 12',
    cutoff: v.cut ?? 2500,
    resonance: v.res ?? 10,
    key_track: 40,
  });
  amp(p, v.a ?? 600, v.d ?? 1500, v.s ?? 85, v.r ?? 1600);
  // The table's drift and the filter's breath.
  lfo(p, 1, { shape: v.lfoShape ?? 'Triangle', rate: v.rate ?? 0.12 });
  p.mod('lfo1', 'osc1_position', v.drift ?? 0.12);
  lfo(p, 2, { shape: 'Sine', rate: (v.rate ?? 0.12) * 1.7 });
  p.mod('lfo2', 'filter1_cutoff', v.breath ?? 0.05);
  if (v.swell) {
    p.env(2, { attack: v.swell, decay: 2000, sustain: 60, release: 1500 });
    p.mod('env2', 'filter1_cutoff', 0.25);
  }
  const ch = chorus(p, { mix: v.chorus ?? 25 });
  const rv = reverb(p, { mix: v.space ?? 28 });
  p.macro(1, 'Brightness', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Morph', p.timbreRoutes(0.4), 0);
  p.macro(
    3,
    'Movement',
    [{ aux: ['lfo1', 'osc1_position', 0.25] }, { aux: ['lfo2', 'filter1_cutoff', 0.12] }],
    0,
  );
  p.macro(
    4,
    'Width',
    [['osc1_detune', 0.3], ['osc2_detune', 0.3], route(p, ch, ['mix', 'wet', 'dry_wet'], 0.4)],
    0,
  );
  p.macro(5, 'Attack', [['env1_attack', 0.3]], 0);
  p.macro(6, 'Release', [['env1_release', 0.3]], 0);
  p.macro(7, 'Air', [['noise_level', 0.35]], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, { family, base, range: v.range ?? RANGE, ...tags, patch: p });
}

const P = (name, base, v, type, genre, character) =>
  pad(name, base, v, { type: ['pad', ...type], genre, character });

export function pads() {
  return [
    // Warm
    P(
      'Warm Analog Pad',
      'WarmPad',
      { table: T.saw, cut: 1600, a: 500 },
      ['warm'],
      ['synthwave'],
      ['warm', 'analog'],
    ),
    P(
      'Velvet Pad',
      'WarmPad',
      { table: 'Harmonic Ladder', pos: 30, cut: 2200, a: 700 },
      ['warm'],
      ['r&b'],
      ['velvety', 'soft'],
    ),
    P(
      'Sunset Pad',
      'WarmPad',
      { table: T.saw, table2: T.square, semi2: 7, cut: 1900, a: 800, swell: 2500 },
      ['warm'],
      ['chillwave'],
      ['nostalgic', 'warm'],
    ),
    P(
      'Blanket Pad',
      'WarmPad',
      { table: T.basic, pos: SHAPE.triangle, uni: 6, det: 18, cut: 1400, a: 400 },
      ['warm'],
      ['lo-fi'],
      ['cozy', 'round'],
    ),
    P(
      'Honey Pad',
      'WarmPad',
      { table: 'Brass Bloom', pos: 40, cut: 2600, a: 600 },
      ['warm'],
      ['neo soul'],
      ['sweet', 'rich'],
    ),
    P(
      'Tape Pad',
      'WarmPad',
      { table: T.saw, warp: 'Tape', warpAmt: 40, cut: 1700, rate: 0.25, drift: 0.05 },
      ['warm'],
      ['lo-fi'],
      ['worn', 'wobbly'],
    ),
    P(
      'Soft Square Pad',
      'WarmPad',
      { table: T.square, ftype: 'Low Pass 24', cut: 1200, a: 450 },
      ['warm'],
      ['ambient pop'],
      ['hollow', 'soft'],
    ),
    P(
      'Fifths Pad',
      'WarmPad',
      { table: T.saw, semi2: 7, cut: 2000, a: 600 },
      ['warm'],
      ['cinematic'],
      ['open', 'wide'],
    ),
    P(
      'Pulse Warmth',
      'WarmPad',
      { table: T.pulse, pos: 30, cut: 1800, lfoShape: 'Sine', drift: 0.2 },
      ['warm'],
      ['synthwave'],
      ['moving', 'warm'],
    ),
    P(
      'Dusk Pad',
      'WarmPad',
      { table: T.saw, oct2: -1, cut: 1100, a: 900, space: 35 },
      ['warm'],
      ['ambient'],
      ['dark', 'warm'],
    ),
    P(
      'Glow Pad',
      'WarmPad',
      { table: 'Drawbars', pos: 50, cut: 3000, a: 500 },
      ['warm'],
      ['gospel', 'pop'],
      ['glowing', 'organ-like'],
    ),
    P(
      'Silk Pad',
      'WarmPad',
      { table: 'Harmonic Ladder', pos: 60, uni: 8, det: 15, cut: 3200, a: 800 },
      ['warm'],
      ['pop'],
      ['silky', 'smooth'],
    ),
    // Strings
    P(
      'Synth Strings',
      'StringPad',
      { table: T.saw, uni: 6, det: 25, ftype: 'Low Pass 12', cut: 3500, a: 300, chorus: 40 },
      ['strings'],
      ['disco'],
      ['lush', 'ensemble'],
    ),
    P(
      'Ensemble Strings',
      'StringPad',
      { table: T.saw, oct2: 1, level2: 35, ftype: 'Low Pass 18', cut: 4200, a: 250, chorus: 50 },
      ['strings'],
      ['80s'],
      ['vintage', 'chorused'],
    ),
    P(
      'Dark Strings Pad',
      'StringPad',
      { table: T.saw, ftype: 'Low Pass 24', cut: 1300, a: 700, space: 40 },
      ['strings'],
      ['cinematic'],
      ['dark', 'brooding'],
    ),
    P(
      'Bowed Glass Strings',
      'StringPad',
      { table: 'Glass Partials', pos: 50, table2: T.saw, level2: 40, cut: 4000, a: 900 },
      ['strings'],
      ['ambient'],
      ['glassy', 'bowed'],
    ),
    P(
      'Slow Strings',
      'StringPad',
      { table: T.saw, uni: 8, det: 20, cut: 2500, a: 1600, r: 2500 },
      ['strings'],
      ['film'],
      ['slow', 'swelling'],
    ),
    P(
      'Bright Strings Pad',
      'StringPad',
      { table: T.saw, uni: 7, det: 28, ftype: 'High Pass 12', cut: 250, a: 200, chorus: 35 },
      ['strings'],
      ['pop'],
      ['bright', 'airy'],
    ),
    P(
      'Octave Strings',
      'StringPad',
      { table: 'Pluck Comb', pos: 20, oct2: -1, level2: 45, cut: 3000, a: 400 },
      ['strings'],
      ['orchestral pop'],
      ['full', 'layered'],
    ),
    P(
      'Vintage Machine Strings',
      'StringPad',
      { table: T.pulse, pos: 15, uni: 3, ftype: 'Low Pass 12', cut: 2800, chorus: 60, a: 350 },
      ['strings'],
      ['70s'],
      ['vintage', 'thin'],
    ),
    // Choir pads
    P(
      'Choir Pad',
      'ChoirPad',
      { table: 'Choir Vowels', pos: 10, uni: 6, det: 15, cut: 4000, a: 700, air: 8 },
      ['choir'],
      ['cinematic'],
      ['choral', 'ah'],
    ),
    P(
      'Ooh Choir Pad',
      'ChoirPad',
      { table: 'Choir Vowels', pos: 95, uni: 6, cut: 2500, a: 800, air: 6 },
      ['choir'],
      ['ambient'],
      ['ooh', 'soft'],
    ),
    P(
      'Vowel Drift Pad',
      'ChoirPad',
      { table: T.vowel, uni: 5, cut: 4500, drift: 0.35, rate: 0.08 },
      ['choir'],
      ['ambient'],
      ['vocal', 'drifting'],
    ),
    P(
      'Angel Pad',
      'ChoirPad',
      {
        table: 'Choir Vowels',
        pos: 40,
        oct2: 1,
        level2: 30,
        cut: 6000,
        a: 1200,
        space: 45,
        air: 10,
      },
      ['choir'],
      ['worship'],
      ['heavenly', 'airy'],
    ),
    P(
      'Formant Choir Pad',
      'ChoirPad',
      { table: T.formant, pos: 30, uni: 4, ftype: 'Vowel Deep', cut: 800, res: 25, a: 600 },
      ['choir'],
      ['darkwave'],
      ['dark', 'vocal'],
    ),
    P(
      'Breath Choir',
      'ChoirPad',
      { table: 'Choir Vowels', pos: 60, noise: 'White', air: 25, cut: 3500, a: 900 },
      ['choir'],
      ['ambient'],
      ['breathy', 'intimate'],
    ),
    P(
      'Hymn Pad',
      'ChoirPad',
      {
        table: 'Choir Vowels',
        pos: 20,
        table2: 'Drawbars',
        pos2: 30,
        level2: 30,
        cut: 3000,
        a: 500,
      },
      ['choir'],
      ['gospel'],
      ['reverent', 'warm'],
    ),
    // Glass pads
    P(
      'Glass Pad',
      'GlassPad',
      { table: 'Glass Partials', pos: 70, cut: 8000, a: 400, space: 35 },
      ['glass'],
      ['ambient'],
      ['glassy', 'bright'],
    ),
    P(
      'Crystal Pad',
      'GlassPad',
      { table: 'FM Metal', pos: 25, oct2: 1, cut: 9000, a: 300, space: 40 },
      ['glass'],
      ['new age'],
      ['crystalline', 'sparkling'],
    ),
    P(
      'Frost Pad',
      'GlassPad',
      {
        table: 'Glass Partials',
        pos: 90,
        ftype: 'High Pass 12',
        cut: 400,
        a: 600,
        air: 12,
        noise: 'Blue',
      },
      ['glass'],
      ['ambient'],
      ['icy', 'thin'],
    ),
    P(
      'Prism Pad',
      'GlassPad',
      { table: 'FM Twelfth', pos: 35, semi2: 7, cut: 7000, drift: 0.2 },
      ['glass'],
      ['future bass'],
      ['prismatic', 'bright'],
    ),
    P(
      'Bell Pad',
      'GlassPad',
      { table: 'Tine', pos: 80, a: 50, d: 2500, s: 60, cut: 8000, space: 38 },
      ['glass', 'bell'],
      ['chillout'],
      ['bell-like', 'shimmering'],
    ),
    P(
      'Shimmer Glass',
      'GlassPad',
      { table: 'Harmonic Ladder', pos: 95, oct2: 1, level2: 40, cut: 10000, a: 1000, space: 50 },
      ['glass'],
      ['post-rock'],
      ['shimmering', 'vast'],
    ),
    P(
      'Digital Glass Pad',
      'GlassPad',
      { table: 'Digital Spectra', pos: 60, cut: 6000, drift: 0.3, rate: 0.2 },
      ['glass'],
      ['idm'],
      ['digital', 'shifting'],
    ),
    // Evolving pads
    P(
      'Evolving Saw Pad',
      'EvolvingPad',
      { table: T.additive, pos: 10, drift: 0.4, rate: 0.06, cut: 3000, a: 900 },
      ['evolving'],
      ['ambient'],
      ['evolving', 'opening'],
    ),
    P(
      'Morphing Vowels',
      'EvolvingPad',
      { table: 'Talk Sweep', drift: 0.45, rate: 0.05, cut: 4000, a: 1000 },
      ['evolving'],
      ['experimental'],
      ['morphing', 'vocal'],
    ),
    P(
      'Tidal Pad',
      'EvolvingPad',
      { table: T.formant, drift: 0.35, rate: 0.09, breath: 0.15, cut: 2500, a: 1200 },
      ['evolving'],
      ['cinematic'],
      ['tidal', 'washing'],
    ),
    P(
      'Spectral Bloom',
      'EvolvingPad',
      { table: 'Brass Bloom', drift: 0.5, rate: 0.05, swell: 4000, cut: 1500, a: 1500 },
      ['evolving'],
      ['film'],
      ['blooming', 'slow'],
    ),
    P(
      'Comb Drift Pad',
      'EvolvingPad',
      { table: 'Comb Sweep', drift: 0.4, rate: 0.1, cut: 5000 },
      ['evolving'],
      ['idm'],
      ['phasing', 'drifting'],
    ),
    P(
      'Sync Drift Pad',
      'EvolvingPad',
      { table: T.sync, pos: 10, drift: 0.3, rate: 0.07, ftype: 'Low Pass 18', cut: 2200 },
      ['evolving'],
      ['techno'],
      ['synced', 'drifting'],
    ),
    P(
      'Pulse Bloom',
      'EvolvingPad',
      { table: T.pulse, drift: 0.4, rate: 0.11, swell: 3000, cut: 1200 },
      ['evolving'],
      ['synthwave'],
      ['blooming', 'warm'],
    ),
    P(
      'Fold Drift Pad',
      'EvolvingPad',
      { table: 'Sine Fold', drift: 0.35, rate: 0.08, cut: 4500, a: 800 },
      ['evolving'],
      ['experimental'],
      ['folding', 'bright'],
    ),
    P(
      'Random Steps Pad',
      'EvolvingPad',
      { table: 'Digital Spectra', lfoShape: 'Random Steps', drift: 0.3, rate: 0.5, cut: 5000 },
      ['evolving'],
      ['glitch'],
      ['stepping', 'digital'],
    ),
    P(
      'Aurora Pad',
      'EvolvingPad',
      {
        table: 'Harmonic Ladder',
        drift: 0.5,
        rate: 0.04,
        semi2: 12,
        cut: 6000,
        a: 1500,
        space: 45,
      },
      ['evolving'],
      ['ambient'],
      ['aurora', 'vast'],
    ),
    // Drones
    P(
      'Low Drone',
      'DronePad',
      { table: T.saw, uni: 6, det: 12, cut: 600, a: 2000, r: 3000, rate: 0.03, range: [28, 60] },
      ['drone'],
      ['drone'],
      ['dark', 'still'],
    ),
    P(
      'Hum Drone',
      'DronePad',
      { table: 'Sub Octaves', pos: 30, cut: 900, a: 1500, rate: 0.05, range: [28, 60] },
      ['drone'],
      ['cinematic'],
      ['humming', 'deep'],
    ),
    P(
      'Bowed Drone',
      'DronePad',
      {
        table: 'Pluck Comb',
        pos: 50,
        noise: 'Brown',
        air: 15,
        cut: 1600,
        a: 2500,
        range: [28, 72],
      },
      ['drone'],
      ['experimental'],
      ['bowed', 'rough'],
    ),
    P(
      'Organ Drone',
      'DronePad',
      { table: 'Drawbars', pos: 90, cut: 2000, a: 1200, rate: 0.04 },
      ['drone'],
      ['ambient'],
      ['churchly', 'still'],
    ),
    P(
      'Metal Drone',
      'DronePad',
      { table: 'FM Metal', pos: 60, cut: 3000, a: 2000, drift: 0.2, range: [28, 72] },
      ['drone'],
      ['industrial'],
      ['metallic', 'cold'],
    ),
    P(
      'Cave Drone',
      'DronePad',
      {
        table: T.formant,
        pos: 10,
        ftype: 'Comb Low Damp',
        cut: 300,
        res: 40,
        a: 2500,
        space: 50,
        range: [28, 66],
      },
      ['drone'],
      ['dark ambient'],
      ['cavernous', 'resonant'],
    ),
    P(
      'Wind Drone',
      'DronePad',
      {
        table: T.basic,
        pos: SHAPE.sine,
        noise: 'Pink',
        air: 45,
        ftype: 'Band Pass 12',
        cut: 900,
        res: 35,
        breath: 0.2,
        rate: 0.2,
        a: 2000,
      },
      ['drone'],
      ['cinematic'],
      ['windy', 'airy'],
    ),
    P(
      'Engine Drone',
      'DronePad',
      { table: 'Grit Sweep', pos: 30, cut: 1000, a: 1500, rate: 0.3, breath: 0.1, range: [28, 66] },
      ['drone'],
      ['sci-fi'],
      ['mechanical', 'rumbling'],
    ),
  ];
}

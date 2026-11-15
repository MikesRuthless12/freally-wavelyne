/**
 * ⛔ **Orchestral, brass and winds** — synth brass made here; the library's strings, brass,
 * woodwinds and solo strings, each layered and given movement — the library's Orchestral family.
 */

import { amp, filterEnv, Patch, preset, T, vibrato } from './common.mjs';
import { chorus, reverb, route } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

/** Synth brass: saws swelling through a filter that opens with the note, a little bite. */
function synthBrass(name, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 12);
  p.osc(1, {
    table: v.table ?? T.saw,
    position: v.pos ?? 0,
    unison: v.uni ?? 3,
    detune: v.det ?? 18,
    level: 72,
  });
  p.osc(2, {
    table: v.table2 ?? T.saw,
    position: v.pos2 ?? 0,
    semi: v.semi2 ?? 0,
    octave: v.oct2 ?? 0,
    fine: 8,
    level: v.level2 ?? 45,
    unison: 2,
    detune: v.det ?? 18,
  });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 24',
    cutoff: v.cut ?? 700,
    resonance: v.res ?? 15,
    drive: v.drive ?? 10,
    key_track: 50,
  });
  amp(p, v.a ?? 30, v.d ?? 600, v.s ?? 85, v.r ?? 300);
  filterEnv(p, {
    amount: v.env ?? 0.35,
    a: v.envA ?? 60,
    d: v.envD ?? 500,
    s: v.envS ?? 35,
    r: 300,
    vel: 40,
  });
  vibrato(p, { cents: v.vib ?? 6, rate: 5, oscs: [1, 2], rise: 800 });
  const ch = chorus(p, { mix: v.chorus ?? 20 });
  const rv = reverb(p, { mix: v.space ?? 20 });
  p.macro(1, 'Brightness', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Bite', [{ aux: ['env2', 'filter1_cutoff', 0.3] }], 0);
  p.macro(
    3,
    'Swell',
    [
      ['env1_attack', 0.3],
      ['env2_attack', 0.3],
    ],
    0,
  );
  p.macro(
    4,
    'Vibrato',
    [{ aux: ['lfo8', 'osc1_coarse', 0.002] }, { aux: ['lfo8', 'osc2_coarse', 0.002] }],
    0,
  );
  p.macro(5, 'Width', [['osc1_detune', 0.3], route(p, ch, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(
    6,
    'Growl',
    [
      ['filter1_drive', 0.5],
      ['filter1_resonance', 0.2],
    ],
    0,
  );
  p.macro(7, 'Release', [['env1_release', 0.3]], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, {
    family: 'Orchestral',
    base: 'SynthBrass',
    range: v.range ?? [36, 88],
    type: ['brass', 'synth', ...type],
    genre,
    character,
    patch: p,
  });
}

/** A solo line made here: a bowed or blown table, a swell, a vibrato that comes in. */
function synthLine(name, base, v, type, genre, character) {
  const p = new Patch();
  if (v.mono) p.v('voice_mode', 'Legato').v('glide', 60);
  else p.v('voices', 12);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 2,
    detune: v.det ?? 10,
    level: 75,
  });
  p.osc(2, { table: v.table, position: v.pos ?? 0, octave: -1, level: 0 });
  p.noise({ type: 'Pink', level: v.noise ?? 0, route: 'Filter 1' });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 12',
    cutoff: v.cut ?? 3000,
    resonance: v.res ?? 5,
    key_track: 50,
  });
  amp(p, v.a ?? 80, 800, 90, v.r ?? 400);
  p.env(2, { attack: v.a ?? 80, decay: 600, sustain: 60, release: 400 });
  p.mod('env2', 'filter1_cutoff', 0.15);
  p.mod('velocity', 'filter1_cutoff', 0.1);
  vibrato(p, { cents: v.vib ?? 15, rate: 5.3, oscs: [1, 2], rise: 700 });
  const ch = chorus(p, { mix: 0 });
  const rv = reverb(p, { mix: v.space ?? 24 });
  p.macro(1, 'Brightness', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Bow', [{ aux: ['env2', 'filter1_cutoff', 0.25] }, ...p.timbreRoutes(0.3)], 0);
  p.macro(
    3,
    'Swell',
    [
      ['env1_attack', 0.3],
      ['env2_attack', 0.3],
    ],
    0,
  );
  p.macro(4, 'Vibrato', [{ aux: ['lfo8', 'osc1_coarse', 0.002] }], 0);
  p.macro(5, 'Width', p.widthRoutes(ch), 0);
  p.macro(6, 'Breath', p.live('noise_level') ? [['noise_level', 0.3]] : [['osc2_level', 0.4]], 0);
  p.macro(7, 'Release', [['env1_release', 0.3]], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, {
    family: 'Orchestral',
    base,
    range: v.range ?? [48, 88],
    type,
    genre,
    character,
    patch: p,
  });
}

const O = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, {
    family: 'Orchestral',
    base,
    instrument,
    type,
    genre,
    characterTags,
    s: 100,
    d: 400,
    sustained: true,
    ...v,
  });

/** A sustained library instrument with a vibrato that comes in, as a player gives it. */
const sung = (cents) => (p) => {
  p.lfo(8, { shape: 'Sine', rate: 5.2, rise: 600, delay: 250 });
  p.mod('lfo8', 'osc1_coarse', cents / 100 / 96);
};

export function orchestral() {
  return [
    // Synth brass
    synthBrass(
      'Synth Brass Stab',
      { a: 5, d: 350, s: 30, envA: 5, envD: 250, env: 0.4, cut: 600 },
      ['stab'],
      ['80s', 'synthwave'],
      ['punchy', 'bright'],
    ),
    synthBrass('Poly Brass', { cut: 800 }, ['poly'], ['synth pop'], ['classic', 'warm']),
    synthBrass(
      'Brass Swell',
      { a: 600, envA: 900, env: 0.45, cut: 400, space: 30 },
      ['swell'],
      ['cinematic'],
      ['swelling', 'dramatic'],
    ),
    synthBrass(
      'Hard Synth Brass',
      { drive: 45, res: 25, cut: 900, uni: 5, det: 25 },
      ['hard'],
      ['electro'],
      ['aggressive', 'bright'],
    ),
    synthBrass(
      'Soft Synth Brass',
      { ftype: 'Low Pass 12', cut: 500, env: 0.25, chorus: 40 },
      ['soft'],
      ['city pop'],
      ['soft', 'mellow'],
    ),
    synthBrass('Fifths Brass', { semi2: 7, cut: 800 }, ['fifths'], ['epic'], ['powerful', 'open']),
    synthBrass(
      'Brass Bloom Section',
      {
        table: 'Brass Bloom',
        pos: 20,
        table2: 'Brass Bloom',
        pos2: 30,
        env: 0.2,
        cut: 2500,
        a: 60,
      },
      ['section'],
      ['funk'],
      ['full', 'blooming'],
    ),
    synthBrass(
      'Retro Horn',
      { table: T.pulse, pos: 35, table2: T.saw, cut: 700, chorus: 30 },
      ['horn'],
      ['80s'],
      ['retro', 'nasal'],
    ),
    synthBrass(
      'Octave Brass',
      { oct2: -1, level2: 40, cut: 700 },
      ['octave'],
      ['synthwave'],
      ['big', 'warm'],
    ),
    synthBrass(
      'Trap Brass',
      { a: 3, d: 500, s: 50, env: 0.35, envD: 300, drive: 30, cut: 650 },
      ['stab'],
      ['trap'],
      ['dark', 'punchy'],
    ),
    // The library's brass
    O(
      'Brass Section',
      'Brass',
      'factory.brass',
      { space: 18 },
      ['brass', 'section'],
      ['orchestral', 'funk'],
      ['full', 'bold'],
    ),
    O(
      'Brass Section Soft',
      'Brass',
      'factory.brass',
      { cut: 2500, a: 80, space: 26, character: 15 },
      ['brass', 'section'],
      ['film'],
      ['warm', 'soft'],
    ),
    O(
      'Brass Section Blare',
      'Brass',
      'factory.brass',
      { cut: 9000, character: 70, layer: 'Brass Bloom', layerPos: 70, layerLevel: 20 },
      ['brass', 'section'],
      ['big band'],
      ['blaring', 'bright'],
    ),
    O(
      'Solo Trumpet',
      'Trumpet',
      'factory.trumpet',
      { mono: true, extra: sung(12), space: 16, range: [52, 84] },
      ['brass', 'trumpet'],
      ['jazz', 'latin'],
      ['bright', 'singing'],
    ),
    O(
      'Mellow Trombone',
      'Trombone',
      'factory.trombone',
      { mono: true, glide: 80, extra: sung(8), range: [40, 72] },
      ['brass', 'trombone'],
      ['jazz'],
      ['mellow', 'sliding'],
    ),
    O(
      'French Horn Hall',
      'FrenchHorn',
      'factory.frenchhorn',
      { space: 30, a: 40, range: [36, 77] },
      ['brass', 'horn'],
      ['film'],
      ['noble', 'warm'],
    ),
    O(
      'Tuba Low',
      'Tuba',
      'factory.tuba',
      { range: [28, 58] },
      ['brass', 'tuba'],
      ['march', 'film'],
      ['deep', 'round'],
    ),
    // Strings
    O(
      'String Ensemble',
      'Strings',
      'factory.strings',
      { space: 26, a: 60 },
      ['strings', 'ensemble'],
      ['orchestral', 'pop'],
      ['lush', 'full'],
    ),
    O(
      'Strings Slow Swell',
      'Strings',
      'factory.strings',
      { a: 900, r: 1800, space: 35, character: 25 },
      ['strings', 'ensemble'],
      ['film'],
      ['swelling', 'emotional'],
    ),
    O(
      'Strings Hybrid',
      'Strings',
      'factory.strings',
      { layer: 'Saw', layerUni: 6, layerLevel: 25, cut: 5000, space: 26 },
      ['strings', 'hybrid'],
      ['edm', 'trailer'],
      ['hybrid', 'wide'],
    ),
    O(
      'Strings Short',
      'Strings',
      'factory.strings',
      { s: 0, d: 350, r: 200, space: 18 },
      ['strings', 'short'],
      ['pop', 'trap'],
      ['staccato', 'tight'],
    ),
    O(
      'Solo Violin',
      'Violin',
      'factory.violin',
      { mono: true, glide: 50, extra: sung(18), space: 22, range: [55, 96] },
      ['strings', 'violin'],
      ['classical', 'film'],
      ['singing', 'expressive'],
    ),
    O(
      'Viola Warm',
      'Viola',
      'factory.viola',
      { extra: sung(14), space: 22, range: [48, 88] },
      ['strings', 'viola'],
      ['chamber'],
      ['warm', 'dark'],
    ),
    O(
      'Cello Solo',
      'Cello',
      'factory.cello',
      { mono: true, glide: 60, extra: sung(14), space: 24, range: [36, 76] },
      ['strings', 'cello'],
      ['film', 'classical'],
      ['rich', 'emotional'],
    ),
    O(
      'Double Bass Bowed',
      'DoubleBass',
      'factory.doublebass',
      { range: [28, 60], space: 22 },
      ['strings', 'double bass'],
      ['orchestral'],
      ['deep', 'bowed'],
    ),
    O(
      'Chamber Strings',
      'SoloStrings',
      'factory.solostrings',
      { space: 20 },
      ['strings', 'solo'],
      ['chamber', 'indie'],
      ['intimate', 'detailed'],
    ),
    O(
      'Erhu Song',
      'Erhu',
      'factory.erhu',
      { mono: true, glide: 90, extra: sung(25), range: [55, 88] },
      ['strings', 'erhu'],
      ['world', 'film'],
      ['plaintive', 'sliding'],
    ),
    O(
      'Folk Fiddle',
      'Fiddle',
      'factory.fiddle',
      { extra: sung(10), range: [55, 92] },
      ['strings', 'fiddle'],
      ['folk', 'country'],
      ['lively', 'raw'],
    ),
    // Woodwinds
    O(
      'Concert Flute',
      'Flute',
      'factory.flute',
      { mono: true, extra: sung(14), space: 22, range: [60, 96] },
      ['woodwind', 'flute'],
      ['classical', 'film'],
      ['airy', 'pure'],
    ),
    O(
      'Flute Breath',
      'Flute',
      'factory.flute',
      { air: 12, cut: 4000, space: 30, character: 20, range: [60, 96] },
      ['woodwind', 'flute'],
      ['ambient', 'lo-fi'],
      ['breathy', 'soft'],
    ),
    O(
      'Flute Ensemble',
      'Flute',
      'factory.flute',
      {
        layer: 'Basic Shapes',
        layerPos: 0,
        layerLevel: 20,
        layerUni: 4,
        space: 26,
        range: [60, 96],
      },
      ['woodwind', 'flute'],
      ['film'],
      ['ensemble', 'floating'],
    ),
    O(
      'Piccolo Bright',
      'Piccolo',
      'factory.piccolo',
      { range: [72, 96] },
      ['woodwind', 'piccolo'],
      ['march', 'orchestral'],
      ['piercing', 'bright'],
    ),
    O(
      'Clarinet Woody',
      'Clarinet',
      'factory.clarinet',
      { mono: true, extra: sung(8), range: [50, 88] },
      ['woodwind', 'clarinet'],
      ['jazz', 'klezmer'],
      ['woody', 'round'],
    ),
    O(
      'Oboe Pastoral',
      'Oboe',
      'factory.oboe',
      { extra: sung(10), range: [58, 91] },
      ['woodwind', 'oboe'],
      ['classical'],
      ['nasal', 'pastoral'],
    ),
    O(
      'English Horn Dusk',
      'EnglishHorn',
      'factory.englishhorn',
      { extra: sung(8), space: 26, range: [52, 81] },
      ['woodwind', 'english horn'],
      ['film'],
      ['melancholy', 'dark'],
    ),
    O(
      'Bassoon Low',
      'Bassoon',
      'factory.bassoon',
      { range: [34, 72] },
      ['woodwind', 'bassoon'],
      ['orchestral', 'quirky'],
      ['reedy', 'deep'],
    ),
    O(
      'Tenor Sax',
      'Saxophone',
      'factory.saxophone',
      { mono: true, glide: 40, extra: sung(16), space: 18, range: [44, 80] },
      ['woodwind', 'sax'],
      ['jazz', 'r&b'],
      ['smoky', 'expressive'],
    ),
    O(
      'Sax Breathy Night',
      'Saxophone',
      'factory.saxophone',
      { air: 10, cut: 3500, space: 30, character: 20, range: [44, 80] },
      ['woodwind', 'sax'],
      ['smooth jazz', 'lo-fi'],
      ['breathy', 'smooth'],
    ),
    O(
      'Sax Section',
      'Saxophone',
      'factory.saxophone',
      { layer: 'Reed', layerPos: 60, layerLevel: 25, layerUni: 3, cut: 7000, range: [44, 80] },
      ['woodwind', 'sax'],
      ['funk', 'soul'],
      ['punchy', 'section'],
    ),
    O(
      'Pan Flute Hills',
      'PanFlute',
      'factory.panflute',
      { space: 30, range: [55, 91] },
      ['woodwind', 'pan flute'],
      ['world', 'new age'],
      ['breathy', 'hollow'],
    ),
    O(
      'Recorder Folk',
      'Recorder',
      'factory.recorder',
      { range: [60, 96] },
      ['woodwind', 'recorder'],
      ['folk', 'early music'],
      ['plain', 'sweet'],
    ),
    O(
      'Ocarina Cave',
      'Ocarina',
      'factory.ocarina',
      { space: 28, range: [60, 91] },
      ['woodwind', 'ocarina'],
      ['fantasy', 'video game'],
      ['round', 'pure'],
    ),
    O(
      'Shakuhachi Mist',
      'Shakuhachi',
      'factory.shakuhachi',
      { space: 34, range: [55, 86] },
      ['woodwind', 'shakuhachi'],
      ['world', 'cinematic'],
      ['breathy', 'eastern'],
    ),
    O(
      'Whistler',
      'Whistle',
      'factory.whistle',
      { mono: true, glide: 60, space: 22, range: [64, 96] },
      ['whistle'],
      ['western', 'pop'],
      ['pure', 'carefree'],
    ),
    // Synth versions of the most reached-for
    synthLine(
      'Synth Violin',
      'Violin',
      {
        table: 'Pluck Comb',
        pos: 70,
        ftype: 'Low Pass 12',
        cut: 3200,
        res: 10,
        a: 90,
        vib: 22,
        range: [55, 96],
      },
      ['strings', 'violin'],
      ['film', 'new age'],
      ['singing', 'bowed'],
    ),
    synthLine(
      'Synth Cello',
      'Cello',
      {
        table: 'Pluck Comb',
        pos: 40,
        ftype: 'Low Pass 12',
        cut: 1800,
        a: 120,
        vib: 16,
        range: [36, 76],
      },
      ['strings', 'cello'],
      ['film'],
      ['warm', 'bowed'],
    ),
    synthLine(
      'Synth Flute Section',
      'Flute',
      {
        table: T.basic,
        pos: 12,
        uni: 4,
        det: 12,
        noise: 12,
        ftype: 'Low Pass 12',
        cut: 3500,
        a: 70,
        vib: 14,
        range: [60, 96],
      },
      ['woodwind', 'flute'],
      ['ambient'],
      ['breathy', 'ensemble'],
    ),
    synthLine(
      'Synth Sax',
      'Saxophone',
      {
        table: 'Reed',
        pos: 70,
        noise: 6,
        ftype: 'Peak 12',
        cut: 1400,
        res: 20,
        a: 25,
        vib: 18,
        mono: true,
        range: [44, 80],
      },
      ['woodwind', 'sax'],
      ['80s', 'smooth jazz'],
      ['reedy', 'bright'],
    ),
    synthLine(
      'Synth Brass Trumpet',
      'Trumpet',
      {
        table: 'Brass Bloom',
        pos: 70,
        ftype: 'Low Pass 12',
        cut: 3000,
        a: 30,
        vib: 12,
        mono: true,
        range: [52, 84],
      },
      ['brass', 'trumpet'],
      ['synthwave'],
      ['brassy', 'bright'],
    ),
    synthBrass(
      'Synth Horn Section',
      { table: 'Brass Bloom', pos: 50, uni: 4, det: 15, cut: 1800, env: 0.2, a: 40 },
      ['section'],
      ['soul'],
      ['brassy', 'tight'],
    ),
  ];
}

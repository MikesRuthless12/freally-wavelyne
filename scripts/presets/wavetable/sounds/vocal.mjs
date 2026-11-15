/**
 * ⛔ **Voices** — choirs (mixed, men's, women's, boys'), solo soprano and tenor, vox chops,
 * formant voices, whispers and throat singing — the library's Vocal family: the library's own
 * voices, and voices made here from formant tables of ours.
 */

import { amp, lfo, Patch, preset, T, vibrato } from './common.mjs';
import { delay, reverb, route } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

/** A voice made here: a formant table whose vowel moves, breath, vibrato and a room. */
function voice(name, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', v.poly === false ? 1 : 12);
  if (v.poly === false) p.v('voice_mode', 'Legato').v('glide', 70);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 1,
    detune: v.det ?? 15,
    level: 75,
  });
  p.osc(2, { table: v.table, position: v.pos ?? 0, octave: v.oct2 ?? -1, level: v.level2 ?? 0 });
  p.noise({ type: v.noiseType ?? 'Pink', level: v.air ?? 6, route: 'Filter 1' });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 12',
    cutoff: v.cut ?? 6000,
    resonance: v.res ?? 5,
    key_track: 40,
  });
  amp(p, v.a ?? 40, v.d ?? 800, v.s ?? 85, v.r ?? 400);
  if (v.chop) {
    // ⛔ A chop: each note a different syllable, short and gated.
    p.mod('noterandom', 'osc1_position', 0.35);
  }
  if (v.vowelLfo) {
    lfo(p, 1, { shape: 'Triangle', sync: v.vowelLfo });
    p.mod('lfo1', 'osc1_position', v.vowelAmt ?? 0.3);
  } else {
    lfo(p, 1, { shape: 'Triangle', rate: 0.2 });
  }
  vibrato(p, { cents: v.vib ?? 15, rate: 5.2, oscs: [1, 2], rise: 500 });
  const dl = delay(p, { mix: v.delay ?? 10, feedback: 35 });
  const rv = reverb(p, { mix: v.space ?? 24 });
  p.macro(
    1,
    'Vowel',
    [
      ['osc1_position', 0.5],
      ['osc2_position', 0.5],
    ],
    0,
  );
  p.macro(2, 'Brightness', [['filter1_cutoff', 0.3]], 0);
  p.macro(3, 'Vowel Motion', [{ aux: ['lfo1', 'osc1_position', 0.3] }], 0);
  p.macro(4, 'Breath', [['noise_level', 0.3]], 0);
  p.macro(5, 'Vibrato', [{ aux: ['lfo8', 'osc1_coarse', 0.002] }], 0);
  p.macro(
    6,
    'Size',
    [
      ['osc2_level', 0.4],
      ['osc1_detune', 0.2],
    ],
    0,
  );
  p.macro(7, 'Echo', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, {
    family: 'Vocal',
    base,
    range: v.range ?? [43, 84],
    type: ['vocal', ...type],
    genre,
    character,
    patch: p,
  });
}

const V = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, {
    family: 'Vocal',
    base,
    instrument,
    type: ['vocal', ...type],
    genre,
    characterTags,
    s: 100,
    d: 400,
    sustained: true,
    a: 60,
    r: 600,
    space: 26,
    ...v,
  });

export function vocals() {
  return [
    V(
      'Cathedral Choir',
      'Choir',
      'factory.choir',
      { space: 40, a: 200 },
      ['choir'],
      ['sacred', 'cinematic'],
      ['vast', 'reverent'],
    ),
    V(
      'Choir Close',
      'Choir',
      'factory.choir',
      { space: 14, cut: 7000, character: 45 },
      ['choir'],
      ['pop', 'gospel'],
      ['close', 'warm'],
    ),
    V(
      'Choir Synth Halo',
      'Choir',
      'factory.choir',
      { layer: 'Choir Vowels', layerPos: 30, layerUni: 6, layerLevel: 25, space: 36 },
      ['choir', 'hybrid'],
      ['trance', 'ambient'],
      ['haloed', 'wide'],
    ),
    voice(
      'Synth Choir Ah',
      'Choir',
      { table: 'Choir Vowels', pos: 10, uni: 7, det: 18, a: 300, space: 34 },
      ['choir', 'synth'],
      ['80s', 'ambient'],
      ['ah', 'lush'],
    ),
    V(
      'Men of the Hall',
      'MaleChoir',
      'factory.malechoir',
      { space: 34, range: [36, 67] },
      ['choir', 'male'],
      ['epic', 'medieval'],
      ['deep', 'chanting'],
    ),
    V(
      'Women of the Hall',
      'FemaleChoir',
      'factory.femalechoir',
      { space: 34, range: [53, 84] },
      ['choir', 'female'],
      ['film', 'ambient'],
      ['ethereal', 'soft'],
    ),
    V(
      'Boys Choir Clear',
      'BoysChoir',
      'factory.boyschoir',
      { space: 32, range: [55, 84] },
      ['choir', 'boys'],
      ['sacred', 'holiday'],
      ['pure', 'innocent'],
    ),
    V(
      'Soprano Aria',
      'SoloSoprano',
      'factory.solosoprano',
      { mono: true, glide: 60, space: 30, range: [60, 88] },
      ['solo', 'soprano'],
      ['opera', 'film'],
      ['soaring', 'operatic'],
    ),
    V(
      'Tenor Line',
      'SoloTenor',
      'factory.solotenor',
      { mono: true, glide: 60, space: 26, range: [48, 76] },
      ['solo', 'tenor'],
      ['opera', 'pop'],
      ['heroic', 'warm'],
    ),
    V(
      'Vox Chop Bright',
      'VoxChop',
      'factory.voxchop',
      { s: 0, d: 300, r: 150, space: 16, range: [48, 84] },
      ['vox chop'],
      ['future bass', 'house'],
      ['choppy', 'bright'],
    ),
    voice(
      'Vox Chop Synth',
      'VoxChop',
      { table: 'Talk Sweep', chop: true, a: 2, d: 250, s: 0, r: 120, delay: 22, range: [48, 88] },
      ['vox chop', 'synth'],
      ['future bass'],
      ['chopped', 'playful'],
    ),
    voice(
      'Vox Chop Pitch',
      'VoxChop',
      {
        table: T.vowel,
        chop: true,
        uni: 3,
        a: 2,
        d: 180,
        s: 0,
        r: 100,
        ftype: 'High Pass 12',
        cut: 300,
        range: [55, 91],
      },
      ['vox chop', 'synth'],
      ['tropical house'],
      ['high', 'chirpy'],
    ),
    voice(
      'Vox Chop Stutter',
      'VoxChop',
      {
        table: 'Choir Vowels',
        chop: true,
        a: 1,
        d: 120,
        s: 0,
        r: 60,
        vowelLfo: '1/16',
        vowelAmt: 0.25,
        delay: 25,
      },
      ['vox chop', 'synth'],
      ['glitch hop'],
      ['stuttering', 'rhythmic'],
    ),
    V(
      'Formant Voice',
      'Formant',
      'factory.formant',
      { space: 20 },
      ['formant'],
      ['electronic'],
      ['vocal', 'synthetic'],
    ),
    voice(
      'Formant Talker',
      'Formant',
      { table: 'Talk Sweep', vowelLfo: '1/2', vowelAmt: 0.4, poly: false, range: [43, 79] },
      ['formant', 'synth'],
      ['electro funk'],
      ['talking', 'robotic'],
    ),
    voice(
      'Formant Drift',
      'Formant',
      { table: T.formant, vowelLfo: '2 Bars', vowelAmt: 0.5, uni: 3 },
      ['formant', 'synth'],
      ['ambient'],
      ['drifting', 'nasal'],
    ),
    V(
      'Whisper Breath',
      'Whisper',
      'factory.whisper',
      { space: 30, range: [48, 79] },
      ['whisper'],
      ['horror', 'ambient'],
      ['breathy', 'eerie'],
    ),
    voice(
      'Synth Whisper',
      'Whisper',
      {
        table: 'Choir Vowels',
        pos: 50,
        noiseType: 'White',
        air: 45,
        ftype: 'Band Pass 12',
        cut: 2500,
        res: 20,
        a: 80,
        space: 34,
      },
      ['whisper', 'synth'],
      ['dark ambient'],
      ['whispering', 'airy'],
    ),
    V(
      'Throat Drone Song',
      'ThroatSinging',
      'factory.throatsinging',
      { space: 30, range: [36, 60] },
      ['throat singing'],
      ['world', 'drone'],
      ['overtone', 'deep'],
    ),
    voice(
      'Overtone Singer',
      'ThroatSinging',
      {
        table: 'Harmonic Ladder',
        pos: 90,
        ftype: 'Peak 24',
        cut: 1400,
        res: 70,
        vowelLfo: '4 Bars',
        vowelAmt: 0.1,
        range: [36, 60],
      },
      ['throat singing', 'synth'],
      ['meditation'],
      ['overtone', 'whistling'],
    ),
    voice(
      'Ooh Pad Voice',
      'Choir',
      { table: 'Choir Vowels', pos: 100, uni: 5, a: 500, r: 1500, space: 40 },
      ['choir', 'synth'],
      ['neo soul'],
      ['ooh', 'smooth'],
    ),
    voice(
      'Ah Choir Wide',
      'Choir',
      { table: 'Choir Vowels', pos: 15, uni: 9, det: 25, a: 400, space: 38 },
      ['choir', 'synth'],
      ['trance', 'cinematic'],
      ['wide', 'ah'],
    ),
    voice(
      'Low Men Synth Choir',
      'MaleChoir',
      { table: 'Choir Vowels', pos: 60, oct2: -1, level2: 40, uni: 5, a: 350, range: [36, 64] },
      ['choir', 'male', 'synth'],
      ['epic'],
      ['deep', 'oh'],
    ),
    voice(
      'High Women Synth Choir',
      'FemaleChoir',
      {
        table: 'Choir Vowels',
        pos: 30,
        uni: 6,
        ftype: 'High Pass 12',
        cut: 300,
        a: 400,
        space: 36,
        range: [55, 88],
      },
      ['choir', 'female', 'synth'],
      ['ambient'],
      ['airy', 'ee'],
    ),
    voice(
      'Boys Synth Choir',
      'BoysChoir',
      { table: 'Choir Vowels', pos: 5, uni: 4, det: 10, vib: 6, a: 300, range: [57, 86] },
      ['choir', 'boys', 'synth'],
      ['holiday'],
      ['pure', 'clear'],
    ),
    voice(
      'Soprano Synth Line',
      'SoloSoprano',
      { table: T.vowel, pos: 10, poly: false, vib: 28, a: 120, space: 30, range: [60, 91] },
      ['solo', 'soprano', 'synth'],
      ['ambient', 'film'],
      ['soaring', 'pure'],
    ),
    voice(
      'Tenor Synth Line',
      'SoloTenor',
      { table: 'Choir Vowels', pos: 40, poly: false, vib: 22, a: 90, range: [48, 76] },
      ['solo', 'tenor', 'synth'],
      ['pop'],
      ['warm', 'singing'],
    ),
    voice(
      'Vocoder Choir',
      'Formant',
      {
        table: T.formant,
        pos: 20,
        uni: 3,
        ftype: 'Vowel Deep',
        cut: 800,
        res: 35,
        vowelLfo: '2 Bars',
        vowelAmt: 0.2,
        a: 30,
      },
      ['formant', 'vocoded', 'synth'],
      ['electro', 'disco'],
      ['robotic', 'choral'],
    ),
    voice(
      'Mm Hum Voice',
      'Choir',
      { table: 'Choir Vowels', pos: 100, ftype: 'Low Pass 12', cut: 900, a: 200, air: 2 },
      ['choir', 'synth', 'hum'],
      ['r&b'],
      ['humming', 'closed'],
    ),
  ];
}

/**
 * ⛔ **Mallets and bells** — bells, marimba, kalimba, vibraphone, glockenspiel, music box,
 * chimes, steelpan, church and tubular bells, handbells, xylophone, gong, handpan, timpani and
 * celesta bars — the library's Mallet family: struck bodies made here in FM and from tables of
 * ours, and the library's own.
 */

import { amp, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { delay, reverb, route } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

/** A struck body: a table whose brightness falls as it rings, an optional second partial. */
function struck(name, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 16);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    level: 75,
    warp1: v.warp ?? 'Off',
    warp1_amount: v.warpAmt ?? 0,
  });
  if (v.warpSrc) p.v('osc1_warp1_source', v.warpSrc);
  p.osc(2, {
    table: v.table2 ?? T.basic,
    position: v.pos2 ?? SHAPE.sine,
    octave: v.oct2 ?? 0,
    semi: v.semi2 ?? 0,
    coarse: v.coarse2 ?? 0,
    level: v.level2 ?? 0,
  });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 12',
    cutoff: v.cut ?? 8000,
    resonance: v.res ?? 5,
    key_track: 70,
  });
  amp(p, 0, v.d ?? 1500, 0, v.r ?? (v.d ?? 1500) * 0.8);
  p.env(2, { attack: 0, decay: v.brightD ?? 300, sustain: 0, release: 200 });
  p.mod('env2', v.brightTo ?? 'osc1_position', v.bright ?? 0.3);
  p.mod('velocity', v.brightTo ?? 'osc1_position', 0.2);
  lfo(p, 1, { shape: 'Sine', rate: v.vibRate ?? 5 });
  if (v.trem) p.mod('lfo1', 'osc1_level', v.trem);
  const dl = delay(p, { mix: v.delay ?? 8, feedback: 35 });
  const rv = reverb(p, { mix: v.space ?? 22 });
  p.macro(
    1,
    'Hardness',
    [{ aux: ['env2', v.brightTo ?? 'osc1_position', 0.3] }, ['filter1_cutoff', 0.15]],
    0,
  );
  p.macro(2, 'Tone', [['filter1_cutoff', 0.3]], 0);
  p.macro(
    3,
    'Ring',
    [
      ['env1_decay', 0.35],
      ['env1_release', 0.3],
    ],
    0,
  );
  p.macro(4, 'Partial', [['osc2_level', 0.45]], 0);
  p.macro(5, 'Tremolo', [{ aux: ['lfo1', 'osc1_level', 0.3] }], 0);
  p.macro(6, 'Metal', [['osc1_position', 0.35]], 0);
  p.macro(7, 'Echo', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, {
    family: 'Mallet',
    base,
    range: v.range ?? [48, 96],
    type: ['mallet', ...type],
    genre,
    character,
    patch: p,
  });
}

const M = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, {
    family: 'Mallet',
    base,
    instrument,
    type: ['mallet', ...type],
    genre,
    characterTags,
    range: [48, 96],
    s: 100,
    ...v,
  });

export function mallets() {
  return [
    struck(
      'FM Bell',
      'Bell',
      { table: 'FM Metal', pos: 35, bright: 0.35, d: 3000, space: 25 },
      ['bell'],
      ['pop', 'trap'],
      ['bright', 'clear'],
    ),
    struck(
      'Glass Bell',
      'Bell',
      { table: 'Glass Partials', pos: 80, bright: 0.2, d: 2500, space: 30 },
      ['bell'],
      ['ambient'],
      ['glassy', 'pure'],
    ),
    struck(
      'Dark Bell',
      'Bell',
      {
        table: 'FM Twelfth',
        pos: 50,
        ftype: 'Low Pass 12',
        cut: 2500,
        bright: 0.3,
        d: 3500,
        space: 35,
      },
      ['bell'],
      ['dark trap', 'cinematic'],
      ['dark', 'haunting'],
    ),
    M(
      'Bell Tree',
      'Bell',
      'factory.bell',
      { space: 24, r: 1500 },
      ['bell'],
      ['holiday', 'pop'],
      ['sparkling', 'bright'],
    ),
    M(
      'Marimba Studio',
      'Marimba',
      'factory.marimba',
      { space: 12, s: 100, r: 400, range: [36, 96] },
      ['marimba'],
      ['tropical', 'pop'],
      ['woody', 'warm'],
    ),
    struck(
      'Synth Marimba',
      'Marimba',
      {
        table: T.basic,
        pos: SHAPE.sine,
        warp: 'FM Linear',
        warpAmt: 35,
        warpSrc: 'Osc 2',
        level2: 0,
        oct2: 2,
        brightTo: 'osc1_warp1_amount',
        bright: 0.3,
        brightD: 120,
        d: 600,
        range: [36, 96],
      },
      ['marimba'],
      ['tropical house'],
      ['woody', 'round'],
    ),
    struck(
      'Soft Marimba',
      'Marimba',
      {
        table: 'FM Twelfth',
        pos: 10,
        ftype: 'Low Pass 12',
        cut: 3000,
        bright: 0.25,
        brightD: 100,
        d: 700,
        range: [36, 96],
      },
      ['marimba'],
      ['lo-fi', 'ambient'],
      ['soft', 'mellow'],
    ),
    M(
      'Kalimba Thumb',
      'Kalimba',
      'factory.kalimba',
      { space: 16 },
      ['kalimba'],
      ['afro', 'lo-fi'],
      ['plucky', 'gentle'],
    ),
    M(
      'Vibes Club',
      'Vibraphone',
      'factory.vibraphone',
      { tremolo: 0.2, moveRate: 5, space: 20 },
      ['vibraphone'],
      ['jazz', 'lounge'],
      ['shimmering', 'mellow'],
    ),
    struck(
      'Synth Vibes',
      'Vibraphone',
      { table: 'Tine', pos: 40, trem: 0.25, vibRate: 5.5, bright: 0.2, d: 3000 },
      ['vibraphone'],
      ['nu jazz'],
      ['tremolo', 'warm'],
    ),
    M(
      'Glockenspiel Bright',
      'Glockenspiel',
      'factory.glockenspiel',
      { space: 22, range: [60, 96] },
      ['glockenspiel'],
      ['film', 'pop'],
      ['bright', 'tinkling'],
    ),
    M(
      'Music Box Lullaby',
      'MusicBox',
      'factory.musicbox',
      { space: 25, range: [60, 96] },
      ['music box'],
      ['children', 'film'],
      ['delicate', 'nostalgic'],
    ),
    struck(
      'Clockwork Box',
      'MusicBox',
      {
        table: 'Glass Partials',
        pos: 60,
        table2: 'Glass Partials',
        coarse2: 0.12,
        level2: 30,
        bright: 0.25,
        d: 1800,
        space: 28,
        range: [60, 96],
      },
      ['music box'],
      ['lo-fi', 'horror'],
      ['detuned', 'eerie'],
    ),
    struck(
      'Music Box Dream',
      'MusicBox',
      { table: 'Tine', pos: 90, bright: 0.2, d: 2200, delay: 25, space: 40, range: [60, 96] },
      ['music box'],
      ['ambient'],
      ['dreamy', 'twinkling'],
    ),
    M(
      'Wind Chimes',
      'Chime',
      'factory.chime',
      { space: 35 },
      ['chimes'],
      ['new age'],
      ['airy', 'shimmering'],
    ),
    M(
      'Steel Pan Island',
      'Steelpan',
      'factory.steelpan',
      { space: 14 },
      ['steelpan'],
      ['calypso', 'tropical'],
      ['bright', 'sunny'],
    ),
    struck(
      'Synth Steel Drum',
      'Steelpan',
      { table: 'FM Octave', pos: 30, bright: 0.3, brightD: 200, d: 1000 },
      ['steelpan'],
      ['tropical house'],
      ['metallic', 'bouncy'],
    ),
    M(
      'Church Bell Toll',
      'ChurchBell',
      'factory.churchbell',
      { space: 40, r: 3000, range: [36, 84] },
      ['church bell'],
      ['cinematic'],
      ['tolling', 'vast'],
    ),
    M(
      'Tubular Bells Hall',
      'TubularBells',
      'factory.tubularbells',
      { space: 35, r: 2500, range: [48, 84] },
      ['tubular bells'],
      ['orchestral'],
      ['ringing', 'majestic'],
    ),
    M(
      'Handbell Choir',
      'HandBell',
      'factory.handbell',
      { space: 30 },
      ['handbell'],
      ['holiday'],
      ['ringing', 'warm'],
    ),
    M(
      'Xylophone Wood',
      'Xylophone',
      'factory.xylophone',
      { space: 12, range: [55, 96] },
      ['xylophone'],
      ['children', 'quirky'],
      ['dry', 'woody'],
    ),
    M(
      'Gong Swell',
      'Gong',
      'factory.gong',
      { space: 35, r: 4000, range: [28, 60] },
      ['gong'],
      ['cinematic', 'meditation'],
      ['swelling', 'dark'],
    ),
    struck(
      'Synth Gong',
      'Gong',
      {
        table: 'FM Metal',
        pos: 80,
        table2: 'FM Twelfth',
        pos2: 60,
        coarse2: 0.31,
        level2: 40,
        ftype: 'Low Pass 12',
        cut: 4000,
        bright: 0.2,
        d: 5000,
        space: 40,
        range: [28, 60],
      },
      ['gong'],
      ['industrial'],
      ['metallic', 'long'],
    ),
    M(
      'Handpan Soul',
      'Handpan',
      'factory.handpan',
      { space: 22, range: [48, 84] },
      ['handpan'],
      ['meditation', 'world'],
      ['warm', 'resonant'],
    ),
    M(
      'Timpani Roll',
      'Timpani',
      'factory.timpani',
      { space: 30, range: [36, 60] },
      ['timpani'],
      ['orchestral', 'cinematic'],
      ['booming', 'dramatic'],
    ),
    M(
      'Celesta Bars',
      'CelestaBar',
      'factory.celestabar',
      { space: 26, range: [60, 96] },
      ['celesta'],
      ['film'],
      ['sweet', 'twinkling'],
    ),
    struck(
      'Crystal Mallet',
      'Bell',
      {
        table: 'FM Metal',
        pos: 15,
        table2: 'Glass Partials',
        pos2: 90,
        oct2: 1,
        level2: 25,
        bright: 0.3,
        d: 2000,
        delay: 20,
        space: 30,
      },
      ['bell'],
      ['future bass'],
      ['crystal', 'bright'],
    ),
    struck(
      'Tine Bell',
      'Bell',
      { table: 'Tine', pos: 100, bright: 0.25, d: 2500, space: 25 },
      ['bell'],
      ['neo soul'],
      ['round', 'bell-like'],
    ),
    struck(
      'Bowl Ring',
      'Chime',
      {
        table: 'Glass Partials',
        pos: 40,
        trem: 0.1,
        vibRate: 3,
        bright: 0.1,
        d: 6000,
        space: 35,
        range: [48, 84],
      },
      ['bowl'],
      ['meditation'],
      ['singing', 'long'],
    ),
    struck(
      'Wood Block Mallet',
      'Xylophone',
      { table: 'Resonant Pulse', pos: 60, bright: 0.3, brightD: 60, d: 250, range: [48, 96] },
      ['wood'],
      ['latin'],
      ['clicky', 'dry'],
    ),
  ];
}

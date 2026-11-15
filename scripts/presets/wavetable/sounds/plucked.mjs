/**
 * ⛔ **Plucked** — the synth plucks a producer reaches for first, and the plucked strings
 * (guitars, harp, sitar, koto, banjo, mandolin, ukulele, dulcimer) on the library's own
 * instruments — the library's Plucked family.
 */

import { amp, filterEnv, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { delay, reverb, route, chorus } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

/** A synth pluck: a bright strike that closes fast, its tail and its echoes. */
function pluck(name, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 16);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 1,
    detune: v.det ?? 20,
    level: 75,
    warp1: v.warp ?? 'Off',
    warp1_amount: v.warpAmt ?? 0,
  });
  p.osc(2, {
    table: v.table2 ?? v.table,
    position: v.pos2 ?? v.pos ?? 0,
    octave: v.oct2 ?? 1,
    semi: v.semi2 ?? 0,
    level: v.level2 ?? 0,
    unison: 1,
  });
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 24',
    cutoff: v.cut ?? 500,
    resonance: v.res ?? 20,
    key_track: 60,
  });
  amp(p, 0, v.d ?? 500, v.s ?? 0, v.r ?? 300);
  filterEnv(p, { amount: v.env ?? 0.45, d: v.envD ?? 220, s: 0, r: 200, vel: 30 });
  if (v.posEnv) {
    p.env(3, { attack: 0, decay: v.envD ?? 220, sustain: 0, release: 200 });
    p.mod('env3', 'osc1_position', v.posEnv);
  }
  lfo(p, 1, { shape: 'Sine', rate: 0.3 });
  const ch = chorus(p, { mix: v.chorus ?? 0 });
  const dl = delay(p, { mix: v.delay ?? 18, feedback: 40 });
  const rv = reverb(p, { mix: v.space ?? 16 });
  p.macro(1, 'Tone', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Snap', [{ aux: ['env2', 'filter1_cutoff', 0.25] }], 0);
  p.macro(
    3,
    'Decay',
    [
      ['env1_decay', 0.35],
      ['env2_decay', 0.3],
    ],
    0,
  );
  p.macro(4, 'Timbre', p.timbreRoutes(0.45), 0);
  p.macro(
    5,
    'Width',
    [['osc1_detune', 0.3], ['osc1_blend', 0.2], route(p, ch, ['mix', 'wet', 'dry_wet'], 0.4)],
    0,
  );
  p.macro(6, 'Octave', [['osc2_level', 0.45]], 0);
  p.macro(7, 'Delay', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, {
    family: 'Plucked',
    base: v.base ?? 'Pluck',
    range: v.range ?? [36, 96],
    type: ['pluck', ...type],
    genre,
    character,
    patch: p,
  });
}

const G = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, {
    family: 'Plucked',
    base,
    instrument,
    type,
    genre,
    characterTags,
    range: [36, 88],
    s: 100,
    ...v,
  });

export function plucked() {
  return [
    pluck(
      'Future Pluck',
      { table: T.saw, uni: 5, det: 30, cut: 400, env: 0.5, envD: 200, delay: 20 },
      ['synth'],
      ['future bass'],
      ['bright', 'wide'],
    ),
    pluck(
      'House Pluck',
      { table: T.square, cut: 600, env: 0.4, envD: 160, d: 300 },
      ['synth'],
      ['house'],
      ['short', 'punchy'],
    ),
    pluck(
      'Deep Pluck',
      {
        table: T.basic,
        pos: SHAPE.saw,
        ftype: 'Low Pass 12',
        cut: 300,
        env: 0.35,
        envD: 300,
        d: 700,
        space: 25,
      },
      ['synth'],
      ['deep house'],
      ['soft', 'deep'],
    ),
    pluck(
      'Glass Pluck',
      {
        table: 'Glass Partials',
        pos: 60,
        ftype: 'Low Pass 12',
        cut: 3000,
        env: 0.25,
        d: 900,
        delay: 25,
      },
      ['synth', 'glass'],
      ['chillstep'],
      ['glassy', 'clean'],
    ),
    pluck(
      'Tropic Pluck',
      {
        table: 'FM Twelfth',
        pos: 30,
        posEnv: 0.3,
        ftype: 'Low Pass 12',
        cut: 2000,
        env: 0.2,
        d: 450,
      },
      ['synth'],
      ['tropical house'],
      ['woody', 'round'],
    ),
    pluck(
      'Rubber Pluck',
      { table: T.square, ftype: 'Ladder Low 24', cut: 300, res: 45, env: 0.45, envD: 180 },
      ['synth'],
      ['electro'],
      ['rubbery', 'resonant'],
    ),
    pluck(
      'Bell Pluck',
      { table: 'FM Metal', pos: 40, posEnv: 0.25, cut: 5000, env: 0.2, d: 1200, space: 22 },
      ['synth', 'bell'],
      ['trap'],
      ['bell-like', 'shimmering'],
    ),
    pluck(
      'Stab Pluck',
      {
        table: T.saw,
        uni: 3,
        det: 25,
        table2: T.saw,
        oct2: 0,
        semi2: 7,
        level2: 50,
        cut: 500,
        env: 0.5,
        envD: 150,
        d: 250,
      },
      ['synth', 'stab'],
      ['trance'],
      ['stabby', 'bright'],
    ),
    pluck(
      'Comb Pluck',
      { table: 'Pluck Comb', pos: 50, ftype: 'Low Pass 12', cut: 2500, env: 0.25, d: 700 },
      ['synth', 'string'],
      ['indie electronic'],
      ['stringy', 'natural'],
    ),
    pluck(
      'Digital Pluck',
      { table: 'Digital Spectra', pos: 30, posEnv: 0.4, cut: 4000, env: 0.25, d: 400 },
      ['synth'],
      ['idm'],
      ['digital', 'complex'],
    ),
    pluck(
      'Dewdrop Pluck',
      {
        table: T.basic,
        pos: SHAPE.sine,
        warp: 'FM Linear',
        warpAmt: 30,
        ftype: 'Low Pass 12',
        cut: 6000,
        env: 0.1,
        d: 350,
        delay: 30,
      },
      ['synth'],
      ['ambient'],
      ['drop', 'soft'],
    ),
    pluck(
      'Resonant Pluck',
      {
        table: 'Resonant Saw',
        pos: 50,
        posEnv: 0.35,
        ftype: 'Low Pass 18',
        cut: 900,
        res: 35,
        env: 0.35,
      },
      ['synth'],
      ['progressive house'],
      ['resonant', 'zappy'],
    ),
    pluck(
      'Lo-Fi Pluck',
      {
        table: 'Bit Steps',
        pos: 40,
        ftype: 'Low Pass 12',
        cut: 1500,
        env: 0.3,
        d: 600,
        chorus: 30,
      },
      ['synth'],
      ['lo-fi'],
      ['crunchy', 'warm'],
    ),
    pluck(
      'Kalimba Pluck',
      {
        table: 'Tine',
        pos: 70,
        posEnv: 0.2,
        ftype: 'Low Pass 12',
        cut: 5000,
        env: 0.1,
        d: 800,
        range: [48, 96],
      },
      ['synth'],
      ['afro house'],
      ['thumb piano', 'gentle'],
    ),
    pluck(
      'Wide Saw Pluck',
      { table: T.saw, uni: 9, det: 40, cut: 450, env: 0.5, envD: 260, d: 600, space: 22 },
      ['synth'],
      ['big room'],
      ['huge', 'bright'],
    ),
    pluck(
      'Square Pluck',
      {
        table: T.square,
        uni: 2,
        det: 10,
        ftype: 'Low Pass 12',
        cut: 800,
        env: 0.4,
        envD: 200,
        d: 450,
      },
      ['synth'],
      ['synth pop'],
      ['retro', 'hollow'],
    ),
    pluck(
      'Vowel Pluck',
      { table: T.vowel, pos: 30, posEnv: 0.4, cut: 4000, env: 0.15, d: 500 },
      ['synth', 'vocal'],
      ['future garage'],
      ['vocal', 'chirpy'],
    ),
    pluck(
      'Harp Synth Pluck',
      {
        base: 'Harp',
        table: 'Harmonic Ladder',
        pos: 50,
        ftype: 'Low Pass 12',
        cut: 2000,
        env: 0.3,
        d: 1500,
        space: 28,
      },
      ['synth', 'harp'],
      ['cinematic'],
      ['harp-like', 'soft'],
    ),
    pluck(
      'Koto Synth',
      { base: 'Koto', table: 'Pluck Comb', pos: 85, cut: 3500, env: 0.3, d: 1000, range: [48, 90] },
      ['synth', 'koto'],
      ['world'],
      ['twangy', 'bright'],
    ),
    pluck(
      'Sitar Synth',
      {
        base: 'Sitar',
        table: T.sync,
        pos: 40,
        posEnv: 0.2,
        ftype: 'Comb Plus',
        cut: 2000,
        res: 40,
        env: 0.2,
        d: 1500,
      },
      ['synth', 'sitar'],
      ['psychedelic'],
      ['buzzing', 'eastern'],
    ),
    pluck(
      'Dulcimer Synth',
      {
        base: 'Dulcimer',
        table: 'Pluck Comb',
        pos: 60,
        table2: 'Pluck Comb',
        semi2: 0,
        oct2: 0,
        level2: 40,
        cut: 4500,
        env: 0.2,
        d: 1400,
      },
      ['synth', 'dulcimer'],
      ['folk'],
      ['shimmering', 'metallic'],
    ),
    pluck(
      'Muted Synth Guitar',
      {
        base: 'MutedGuitar',
        table: 'Pluck Comb',
        pos: 30,
        ftype: 'Low Pass 12',
        cut: 700,
        env: 0.3,
        envD: 120,
        d: 250,
      },
      ['synth', 'guitar'],
      ['funk'],
      ['muted', 'tight'],
    ),
    // Plucked strings — the library's own instruments
    G(
      'Steel Acoustic',
      'Guitar',
      'factory.guitar',
      { cut: 9000, space: 14 },
      ['guitar', 'acoustic'],
      ['folk', 'pop'],
      ['bright', 'strummy'],
    ),
    G(
      'Campfire Guitar',
      'Guitar',
      'factory.guitar',
      { cut: 3500, space: 22, character: 20 },
      ['guitar', 'acoustic'],
      ['indie folk'],
      ['warm', 'soft'],
    ),
    G(
      'Guitar Shimmer Layer',
      'Guitar',
      'factory.guitar',
      { cut: 8000, layer: 'Glass Partials', layerPos: 60, layerLevel: 20, space: 30 },
      ['guitar', 'layer'],
      ['ambient pop'],
      ['shimmering', 'wide'],
    ),
    G(
      'Nylon Classical',
      'NylonGuitar',
      'factory.nylonguitar',
      { cut: 6000, space: 16 },
      ['guitar', 'nylon'],
      ['latin', 'classical'],
      ['soft', 'round'],
    ),
    G(
      'Nylon Lo-Fi',
      'NylonGuitar',
      'factory.nylonguitar',
      { cut: 2400, space: 20, character: 15, extra: (p) => p.v('osc1_fine', -6) },
      ['guitar', 'nylon'],
      ['lo-fi', 'trap'],
      ['dusty', 'mellow'],
    ),
    G(
      'Clean Electric',
      'ElectricGuitar',
      'factory.electricguitar',
      { cut: 7000, space: 14 },
      ['guitar', 'electric'],
      ['indie', 'r&b'],
      ['clean', 'glassy'],
    ),
    G(
      'Crunch Electric',
      'ElectricGuitar',
      'factory.electricguitar',
      { cut: 5000, character: 80, space: 10 },
      ['guitar', 'electric'],
      ['rock'],
      ['crunchy', 'driven'],
    ),
    G(
      'Muted Electric',
      'MutedGuitar',
      'factory.mutedguitar',
      { cut: 4000, s: 0, d: 400 },
      ['guitar', 'muted'],
      ['funk', 'afrobeats'],
      ['palm-muted', 'tight'],
    ),
    G(
      'Concert Harp',
      'Harp',
      'factory.harp',
      { cut: 9000, space: 28, range: [28, 96] },
      ['harp'],
      ['cinematic', 'classical'],
      ['glissando', 'gentle'],
    ),
    G(
      'Harp Dream',
      'Harp',
      'factory.harp',
      {
        cut: 5000,
        space: 40,
        layer: 'Harmonic Ladder',
        layerPos: 70,
        layerLevel: 15,
        range: [28, 96],
      },
      ['harp'],
      ['ambient'],
      ['dreamy', 'airy'],
    ),
    G(
      'Raga Sitar',
      'Sitar',
      'factory.sitar',
      { cut: 9000, space: 18 },
      ['sitar'],
      ['world', 'psychedelic'],
      ['buzzing', 'resonant'],
    ),
    G(
      'Koto Garden',
      'Koto',
      'factory.koto',
      { cut: 9000, space: 20 },
      ['koto'],
      ['world', 'cinematic'],
      ['plucked', 'clear'],
    ),
    G(
      'Bluegrass Banjo',
      'Banjo',
      'factory.banjo',
      { cut: 10000, space: 8 },
      ['banjo'],
      ['bluegrass', 'country'],
      ['twangy', 'bright'],
    ),
    G(
      'Mandolin Tremolo',
      'Mandolin',
      'factory.mandolin',
      { cut: 9000, space: 16 },
      ['mandolin'],
      ['folk', 'italian'],
      ['bright', 'jangly'],
    ),
    G(
      'Island Ukulele',
      'Ukulele',
      'factory.ukulele',
      { cut: 9000, space: 12, range: [48, 88] },
      ['ukulele'],
      ['pop', 'island'],
      ['sunny', 'light'],
    ),
    G(
      'Hammered Dulcimer',
      'Dulcimer',
      'factory.dulcimer',
      { cut: 10000, space: 22 },
      ['dulcimer'],
      ['folk', 'celtic'],
      ['shimmering', 'metallic'],
    ),
  ];
}

/**
 * ⛔ **The spectral sounds** — the Spectral kind resynthesising a table of ours or a harmonic
 * series made in code (never a sample), through its warps: stretched partials for bells and
 * glass, smears and blurs for textures, formants moved for voices, partials thinned and tilted.
 * Serum's spectral and texture categories, each filed under the library family it plays as.
 */

import { amp, lfo, Patch, preset, T } from './common.mjs';
import { delay, reverb, route } from './fxkit.mjs';

function spectral(name, family, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 12);
  p.osc(1, {
    kind: 'Spectral',
    table: v.table ?? T.saw,
    position: v.pos ?? 0,
    level: 75,
    unison: v.uni ?? 1,
    detune: v.det ?? 15,
    spectral_source: v.source ?? 'Harmonics',
    spectral_warp1: v.warp1 ?? 'Off',
    spectral_warp1_amount: v.amt1 ?? 0,
    spectral_warp2: v.warp2 ?? 'Enhance',
    spectral_warp2_amount: v.amt2 ?? 0,
  });
  if (v.sfilter) p.v('osc1_spectral_filter', v.sfilter).v('osc1_spectral_cutoff', v.scut ?? 1000);
  p.osc(2, { table: v.table2 ?? T.basic, position: v.pos2 ?? 0, octave: v.oct2 ?? 0, level: v.level2 ?? 0 });
  p.filter(1, { type: v.ftype ?? 'Low Pass 12', cutoff: v.cut ?? 9000, resonance: 5, key_track: 40 });
  amp(p, v.a ?? 200, v.d ?? 1500, v.s ?? 80, v.r ?? 1200);
  lfo(p, 1, { shape: v.lfoShape ?? 'Triangle', rate: v.rate ?? 0.15 });
  p.mod('lfo1', v.moveTo ?? 'osc1_spectral_warp1_amount', v.move ?? 0.2);
  if (v.strike) {
    p.env(2, { attack: 0, decay: v.strike, sustain: 0, release: 300 });
    p.mod('env2', 'osc1_position', v.strikeAmt ?? 0.3);
  }
  const dl = delay(p, { mix: v.delay ?? 12, feedback: 40 });
  const rv = reverb(p, { mix: v.space ?? 30 });
  p.macro(1, 'Spectrum', p.timbreRoutes(0.45), 0);
  p.macro(2, 'Warp', [['osc1_spectral_warp1_amount', 0.4]], 0);
  p.macro(3, 'Second Warp', [['osc1_spectral_warp2_amount', 0.4]], 0);
  p.macro(4, 'Motion', [{ aux: ['lfo1', v.moveTo ?? 'osc1_spectral_warp1_amount', 0.25] }], 0);
  p.macro(5, 'Brightness', [['filter1_cutoff', 0.3]], 0);
  p.macro(6, 'Layer', [['osc2_level', 0.4]], 0);
  p.macro(7, 'Echo', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, { family, base, range: v.range ?? [36, 84], type: [...type, 'spectral'], genre, character, patch: p });
}

export function spectrals() {
  return [
    spectral('Stretched Bell', 'Mallet', 'Bell', { warp1: 'Harmonic Stretch', amt1: 35, a: 0, d: 3500, s: 0, r: 2500, move: 0.05, range: [48, 96] }, ['mallet', 'bell'], ['ambient', 'trap'], ['inharmonic', 'ringing']),
    spectral('Glass Spectrum Bell', 'Mallet', 'Chime', { warp1: 'Harmonic Stretch', amt1: 60, warp2: 'Partials', amt2: 40, a: 0, d: 2500, s: 0, r: 2000, range: [55, 96] }, ['mallet', 'bell'], ['new age'], ['glassy', 'sparse']),
    spectral('Gamelan Spectrum', 'Mallet', 'Gong', { warp1: 'Harmonic Stretch', amt1: 80, warp2: 'Tilt', amt2: 60, a: 0, d: 3000, s: 0, r: 2500, range: [36, 79] }, ['mallet', 'gamelan'], ['world'], ['metallic', 'shimmering']),
    spectral('Smeared Saw Pad', 'Pad', 'EvolvingPad', { source: 'Table', table: T.additive, warp1: 'Smear', amt1: 60, uni: 3, a: 800, move: 0.25, rate: 0.1 }, ['pad'], ['ambient'], ['smeared', 'soft']),
    spectral('Blurred Choir Pad', 'Pad', 'ChoirPad', { source: 'Table', table: 'Choir Vowels', pos: 30, warp1: 'Blur', amt1: 55, warp2: 'Formant Move', amt2: 20, a: 900, move: 0.2 }, ['pad', 'choir'], ['cinematic'], ['blurred', 'vocal']),
    spectral('Spectral Shift Pad', 'Pad', 'EvolvingPad', { warp1: 'Shift', amt1: 20, warp2: 'Enhance', amt2: 50, a: 700, move: 0.3, rate: 0.07 }, ['pad'], ['idm'], ['shifting', 'alien']),
    spectral('Odd Partials Pad', 'Pad', 'GlassPad', { warp1: 'Odd/Even', amt1: 80, warp2: 'Tilt', amt2: 70, a: 600, moveTo: 'osc1_spectral_warp2_amount', move: 0.2 }, ['pad'], ['ambient'], ['hollow', 'glassy']),
    spectral('Sparse Partials Pad', 'Pad', 'GlassPad', { warp1: 'Partials', amt1: 70, uni: 4, a: 900, move: 0.25, rate: 0.2, space: 40 }, ['pad'], ['post-rock'], ['sparse', 'airy']),
    spectral('Spectral Drone Low', 'Pad', 'DronePad', { warp1: 'Smear', amt1: 80, warp2: 'Random', amt2: 30, a: 2000, s: 100, rate: 0.05, move: 0.2, range: [28, 60] }, ['pad', 'drone'], ['drone'], ['dark', 'smeared']),
    spectral('Formant Mover Lead', 'Lead', 'VocalLead', { source: 'Table', table: 'Harmonic Ladder', warp1: 'Formant Move', amt1: 50, a: 10, s: 85, r: 300, lfoShape: 'Sine', rate: 0.5, move: 0.3, range: [48, 88] }, ['lead', 'vocal'], ['electro'], ['vocal', 'moving']),
    spectral('Crushed Spectrum Lead', 'Lead', 'HardLead', { source: 'Table', table: 'Hollow Square', warp1: 'Crush', amt1: 50, warp2: 'Enhance', amt2: 40, a: 5, s: 85, r: 200, range: [48, 88] }, ['lead'], ['hyperpop'], ['crushed', 'digital']),
    spectral('Tilted Harmonic Lead', 'Lead', 'SawLead', { warp1: 'Tilt', amt1: 70, warp2: 'Enhance', amt2: 30, a: 5, s: 85, r: 250, moveTo: 'osc1_position', move: 0.1, range: [48, 88] }, ['lead'], ['synth pop'], ['bright', 'clean']),
    spectral('Stretch Pluck', 'Plucked', 'Pluck', { warp1: 'Harmonic Stretch', amt1: 25, a: 0, d: 600, s: 0, r: 400, strike: 200, strikeAmt: 0.4, move: 0.05, delay: 25 }, ['pluck'], ['future garage'], ['inharmonic', 'plucky']),
    spectral('Phase Scatter Texture', 'Fx', 'Texture', { warp1: 'Phase Scatter', amt1: 70, warp2: 'Blur', amt2: 40, a: 500, s: 100, move: 0.3, rate: 0.4, range: [48, 72] }, ['fx', 'texture'], ['experimental'], ['scattered', 'diffuse']),
    spectral('Random Partials Texture', 'Fx', 'Texture', { warp1: 'Random', amt1: 60, warp2: 'Partials', amt2: 50, a: 400, s: 100, lfoShape: 'Random Steps', rate: 3, move: 0.3, range: [48, 72] }, ['fx', 'texture'], ['glitch'], ['random', 'glittering']),
    spectral('Time Skew Atmosphere', 'Fx', 'Atmosphere', { source: 'Table', table: 'Digital Spectra', warp1: 'Time Skew', amt1: 60, warp2: 'Smear', amt2: 50, a: 1500, s: 100, move: 0.3, rate: 0.08, space: 50, range: [48, 72] }, ['fx', 'atmosphere'], ['ambient'], ['skewed', 'vast']),
    spectral('Vocoded Hiss Texture', 'Fx', 'Texture', { warp1: 'Blur', amt1: 90, warp2: 'Enhance', amt2: 60, a: 600, s: 100, ftype: 'High Pass 12', cut: 800, move: 0.2, range: [48, 72] }, ['fx', 'texture'], ['cinematic'], ['hissing', 'airy']),
    spectral('Formant Hold Voice', 'Vocal', 'Formant', { source: 'Table', table: 'Choir Vowels', pos: 20, warp1: 'Formant Hold', amt1: 70, a: 80, s: 90, r: 500, moveTo: 'osc1_position', move: 0.3, rate: 0.3 }, ['vocal', 'formant'], ['electronic'], ['vocal', 'held']),
    spectral('Spectral Ensemble Strings', 'Orchestral', 'Strings', { source: 'Table', table: 'Pluck Comb', pos: 30, uni: 6, det: 20, warp1: 'Smear', amt1: 30, warp2: 'Enhance', amt2: 30, a: 400, r: 1500 }, ['strings', 'ensemble'], ['film'], ['lush', 'smeared']),
    spectral('Hollow Organ Spectrum', 'Keys', 'Organ', { source: 'Table', table: 'Drawbars', pos: 70, warp1: 'Odd/Even', amt1: 60, a: 10, d: 100, s: 100, r: 120, move: 0.05 }, ['keys', 'organ'], ['ambient'], ['hollow', 'reedy']),
  ];
}

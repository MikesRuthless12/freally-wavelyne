/**
 * ⛔ **FX, atmospheres and textures** — risers, downlifters, impacts, sweeps, drones,
 * atmospheres, textures and noises — the library's FX family, made here: pitch and filter
 * envelopes that run their course (one-shot), noise colours made in code, and the synth's
 * random and drawn movement.
 */

import { amp, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { delay, reverb, route, sweep as sweepFx } from './fxkit.mjs';

/**
 * One effect sound: a table and noise, a filter, the amp (often one-shot, so it runs its course
 * however short the key), a pitch envelope and a filter envelope, a random or swept LFO.
 */
function fxSound(name, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', v.voices ?? 8);
  p.osc(1, { table: v.table ?? T.saw, position: v.pos ?? 0, unison: v.uni ?? 4, detune: v.det ?? 30, level: v.tone ?? 60, octave: v.oct ?? 0, warp1: v.warp ?? 'Off', warp1_amount: v.warpAmt ?? 0 });
  p.osc(2, { table: v.table2 ?? T.basic, position: v.pos2 ?? SHAPE.sine, octave: v.oct2 ?? -1, level: v.tone2 ?? 0 });
  p.noise({ type: v.noiseType ?? 'White', level: v.noise ?? 40, route: 'Filter 1' });
  p.filter(1, { type: v.ftype ?? 'Low Pass 24', cutoff: v.cut ?? 800, resonance: v.res ?? 25, key_track: 20 });
  amp(p, v.a ?? 10, v.d ?? 3000, v.s ?? 0, v.r ?? 1500, { mode: v.held ? 'Gated' : 'One Shot' });
  if (v.pitch) {
    // The pitch's journey: up (a riser) or down (a fall), over the envelope's time.
    p.env(3, { attack: v.pitch > 0 ? v.time ?? 4000 : 0, decay: v.pitch > 0 ? 100 : v.time ?? 3000, sustain: v.pitch > 0 ? 100 : 0, release: 200, mode: 'One Shot' });
    p.mod('env3', 'osc1_coarse', Math.abs(v.pitch) / 96 * Math.sign(v.pitch) * (v.pitch > 0 ? 1 : 1));
    p.mod('env3', 'osc2_coarse', Math.abs(v.pitch) / 96 * Math.sign(v.pitch));
    p.mod('env3', 'noise_pitch', v.pitch / 96);
  }
  if (v.sweepTo !== undefined) {
    p.env(2, { attack: v.sweepTo > 0 ? v.time ?? 4000 : 0, decay: v.sweepTo > 0 ? 100 : v.time ?? 3000, sustain: v.sweepTo > 0 ? 100 : 0, release: 300, mode: 'One Shot' });
    p.mod('env2', 'filter1_cutoff', v.sweepTo);
  }
  lfo(p, 1, { shape: v.lfoShape ?? 'Random Steps', rate: v.lfoRate ?? 6, sync: v.lfoSync ?? 'Free' });
  if (v.lfoTo) p.mod('lfo1', v.lfoTo, v.lfoAmt ?? 0.15);
  const ph = sweepFx(p, 'phaser', { mix: v.phaser ?? 0 });
  const dl = delay(p, { mix: v.delay ?? 20, feedback: 50 });
  const rv = reverb(p, { mix: v.space ?? 35 });
  p.macro(1, 'Filter', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Pitch', [['osc1_coarse', 0.12], ['noise_pitch', 0.12]], 50);
  p.macro(3, 'Noise', [['noise_level', 0.4]], 0);
  p.macro(4, 'Motion', [{ aux: ['lfo1', 'filter1_cutoff', 0.2] }, { aux: ['lfo1', 'osc1_position', 0.3] }], 0);
  p.macro(5, 'Phaser', [route(p, ph, ['mix', 'wet', 'dry_wet'], 0.6)], 0);
  p.macro(6, 'Length', [...p.decayRoutes(0.3), ['env1_release', 0.3]], 0);
  p.macro(7, 'Echo', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, { family: 'Fx', base, range: v.range ?? [48, 72], type: ['fx', ...type], genre, character, patch: p });
}

export function effects() {
  return [
    // Risers
    fxSound('White Noise Riser', 'Riser', { noise: 60, tone: 0, sweepTo: 0.6, time: 4000, d: 6000, cut: 300 }, ['riser', 'noise'], ['edm'], ['rising', 'airy']),
    fxSound('Saw Pitch Riser', 'Riser', { pitch: 24, time: 4000, sweepTo: 0.4, cut: 500, d: 6000 }, ['riser'], ['big room'], ['rising', 'tense']),
    fxSound('Hyper Riser', 'Riser', { uni: 16, det: 60, pitch: 36, time: 6000, sweepTo: 0.5, cut: 400, d: 8000, noise: 30 }, ['riser'], ['trance'], ['huge', 'rising']),
    fxSound('Siren Riser', 'Riser', { table: T.basic, pos: SHAPE.triangle, uni: 2, pitch: 12, time: 3000, lfoTo: 'osc1_coarse', lfoShape: 'Sine', lfoRate: 3, lfoAmt: 0.02, noise: 10 }, ['riser', 'siren'], ['rave'], ['siren', 'urgent']),
    fxSound('Tension Strings Riser', 'Riser', { table: 'Pluck Comb', pos: 30, uni: 8, pitch: 7, time: 6000, sweepTo: 0.3, cut: 600, noise: 10, d: 8000 }, ['riser', 'strings'], ['cinematic'], ['tense', 'swelling']),
    fxSound('Filtered Hiss Riser', 'Riser', { noise: 70, tone: 0, noiseType: 'Pink', ftype: 'Band Pass 24', sweepTo: 0.55, time: 5000, cut: 400, res: 50, d: 7000 }, ['riser', 'noise'], ['techno'], ['hissing', 'resonant']),
    fxSound('Metal Riser', 'Riser', { table: 'FM Metal', pos: 50, pitch: 19, time: 4000, sweepTo: 0.3, cut: 1500, d: 6000 }, ['riser'], ['industrial'], ['metallic', 'rising']),
    fxSound('Vocal Riser', 'Riser', { table: 'Choir Vowels', pos: 0, uni: 6, pitch: 12, time: 4000, lfoTo: 'osc1_position', lfoShape: 'Saw Up', lfoSync: '4 Bars', lfoAmt: 0.5, noise: 15, d: 6000 }, ['riser', 'vocal'], ['future bass'], ['vocal', 'rising']),
    // Downlifters
    fxSound('Noise Downlifter', 'Downlifter', { noise: 60, tone: 0, sweepTo: -0.5, time: 3000, cut: 9000, d: 4000 }, ['downlifter', 'noise'], ['edm'], ['falling', 'airy']),
    fxSound('Pitch Dive', 'Downlifter', { pitch: -36, time: 2500, cut: 6000, d: 3000 }, ['downlifter'], ['dubstep'], ['diving', 'dramatic']),
    fxSound('Sub Drop', 'Downlifter', { table: T.basic, pos: SHAPE.sine, uni: 1, oct: -1, noise: 0, pitch: -24, time: 2000, ftype: 'Low Pass 12', cut: 2000, d: 2500, space: 15, range: [36, 60] }, ['downlifter', 'sub drop'], ['trap', 'edm'], ['deep', 'dropping']),
    fxSound('Tape Stop Fall', 'Downlifter', { table: T.saw, uni: 3, pitch: -48, time: 900, cut: 5000, d: 1200 }, ['downlifter', 'tape stop'], ['hip-hop'], ['slowing', 'falling']),
    fxSound('Wind Down', 'Downlifter', { noise: 55, noiseType: 'Pink', tone: 20, pitch: -12, sweepTo: -0.4, time: 4000, cut: 5000, d: 5000 }, ['downlifter'], ['cinematic'], ['fading', 'windy']),
    // Impacts
    fxSound('Cinematic Impact', 'Impact', { table: T.basic, pos: SHAPE.sine, uni: 1, oct: -2, tone: 80, noise: 50, pitch: -12, time: 300, cut: 4000, d: 4000, space: 45, range: [36, 60] }, ['impact', 'hit'], ['trailer'], ['huge', 'booming']),
    fxSound('Metal Impact', 'Impact', { table: 'FM Metal', pos: 80, uni: 3, tone: 70, noise: 40, pitch: -7, time: 200, cut: 8000, d: 3000, space: 40 }, ['impact', 'hit'], ['industrial'], ['clanging', 'metallic']),
    fxSound('Boom Hit', 'Impact', { table: 'Sub Octaves', pos: 30, uni: 1, oct: -2, tone: 85, noise: 20, pitch: -24, time: 400, ftype: 'Low Pass 12', cut: 1500, d: 3500, space: 30, range: [36, 60] }, ['impact', 'boom'], ['edm'], ['booming', 'deep']),
    fxSound('Glass Shatter Hit', 'Impact', { table: 'Glass Partials', pos: 100, uni: 6, tone: 60, noise: 50, noiseType: 'Blue', ftype: 'High Pass 12', cut: 1500, d: 2500, space: 40 }, ['impact', 'glass'], ['cinematic'], ['shattering', 'bright']),
    fxSound('Reverse Swell', 'Impact', { table: T.saw, uni: 6, a: 2000, d: 100, s: 100, r: 50, held: false, sweepTo: 0.4, time: 2000, cut: 400, space: 40 }, ['impact', 'reverse'], ['edm'], ['reversed', 'swelling']),
    // Sweeps
    fxSound('Noise Sweep', 'Sweep', { noise: 70, tone: 0, ftype: 'Band Pass 24', cut: 1500, res: 40, lfoShape: 'Triangle', lfoSync: '2 Bars', lfoTo: 'filter1_cutoff', lfoAmt: 0.4, held: true, s: 100, d: 500 }, ['sweep', 'noise'], ['house'], ['sweeping', 'airy']),
    fxSound('Phaser Sweep', 'Sweep', { noise: 50, uni: 6, phaser: 60, ftype: 'Phaser High', cut: 2000, res: 50, lfoShape: 'Sine', lfoSync: '4 Bars', lfoTo: 'filter1_cutoff', lfoAmt: 0.3, held: true, s: 100 }, ['sweep'], ['trance'], ['phasing', 'wide']),
    fxSound('Laser Sweep', 'Sweep', { table: T.basic, pos: SHAPE.square, uni: 1, noise: 0, pitch: -48, time: 250, cut: 9000, d: 400, delay: 40 }, ['sweep', 'laser'], ['electro'], ['zappy', 'laser']),
    fxSound('Wash Sweep', 'Sweep', { noise: 60, noiseType: 'Pink', tone: 0, ftype: 'Comb High Damp', cut: 900, res: 55, lfoShape: 'Triangle', lfoSync: '8 Bars', lfoTo: 'filter1_cutoff', lfoAmt: 0.35, held: true, s: 100, space: 50 }, ['sweep', 'wash'], ['ambient'], ['washing', 'resonant']),
    // Drones (FX)
    fxSound('Dark Matter Drone', 'Drone', { table: 'Digital Spectra', pos: 30, uni: 6, oct: -1, tone: 70, noise: 15, noiseType: 'Brown', held: true, a: 1500, s: 100, cut: 900, lfoShape: 'Random Steps', lfoRate: 0.3, lfoTo: 'osc1_position', lfoAmt: 0.3, range: [36, 60] }, ['drone'], ['dark ambient'], ['dark', 'shifting']),
    fxSound('Signal Drone', 'Drone', { table: T.sync, pos: 40, uni: 2, tone: 60, noise: 5, held: true, a: 1000, s: 100, cut: 2500, lfoShape: 'Sine', lfoRate: 0.15, lfoTo: 'osc1_position', lfoAmt: 0.25, range: [36, 66] }, ['drone'], ['sci-fi'], ['signal', 'cold']),
    fxSound('Machine Hum', 'Drone', { table: 'Sub Octaves', pos: 60, uni: 1, tone: 70, noise: 10, noiseType: 'Digital', held: true, a: 400, s: 100, ftype: 'Comb Low Damp', cut: 120, res: 40, range: [36, 60] }, ['drone', 'hum'], ['industrial'], ['humming', 'electrical']),
    // Atmospheres
    fxSound('Night Atmosphere', 'Atmosphere', { table: 'Glass Partials', pos: 60, uni: 6, tone: 45, noise: 25, noiseType: 'Pink', held: true, a: 2000, s: 100, r: 3000, cut: 3000, lfoShape: 'Random Steps', lfoRate: 0.5, lfoTo: 'filter1_cutoff', lfoAmt: 0.15, delay: 30, space: 55 }, ['atmosphere'], ['ambient'], ['nocturnal', 'vast']),
    fxSound('Rain Atmosphere', 'Atmosphere', { tone: 0, noise: 80, noiseType: 'Crackle', held: true, a: 800, s: 100, ftype: 'High Pass 12', cut: 1500, space: 40 }, ['atmosphere', 'rain'], ['lo-fi', 'ambient'], ['rainy', 'cozy']),
    fxSound('Space Station', 'Atmosphere', { table: 'FM Metal', pos: 40, uni: 4, tone: 40, noise: 30, noiseType: 'Brown', held: true, a: 2000, s: 100, cut: 1800, lfoShape: 'Sine', lfoRate: 0.07, lfoTo: 'osc1_position', lfoAmt: 0.4, delay: 35, space: 55 }, ['atmosphere'], ['sci-fi'], ['spacey', 'metallic']),
    fxSound('Ocean Atmosphere', 'Atmosphere', { tone: 0, noise: 80, noiseType: 'Pink', held: true, a: 1500, s: 100, ftype: 'Low Pass 12', cut: 1200, lfoShape: 'Sine', lfoRate: 0.12, lfoTo: 'filter1_cutoff', lfoAmt: 0.3, space: 45 }, ['atmosphere', 'ocean'], ['chill', 'ambient'], ['waves', 'calm']),
    fxSound('Haunted Atmosphere', 'Atmosphere', { table: 'Choir Vowels', pos: 70, uni: 6, det: 45, tone: 50, noise: 20, held: true, a: 2500, s: 100, cut: 2500, lfoShape: 'Random Steps', lfoRate: 0.25, lfoTo: 'osc1_position', lfoAmt: 0.35, delay: 35, space: 55 }, ['atmosphere'], ['horror'], ['eerie', 'ghostly']),
    fxSound('Forest Atmosphere', 'Atmosphere', { table: 'Tine', pos: 80, uni: 3, tone: 30, noise: 40, noiseType: 'Pink', held: true, a: 1200, s: 100, ftype: 'Band Pass 12', cut: 2500, lfoShape: 'Random Steps', lfoRate: 2, lfoTo: 'osc1_coarse', lfoAmt: 0.1, delay: 40, space: 45 }, ['atmosphere'], ['nature', 'ambient'], ['chirping', 'organic']),
    // Textures
    fxSound('Digital Rain Texture', 'Texture', { table: 'Digital Spectra', pos: 50, uni: 3, tone: 50, noise: 20, noiseType: 'Digital', held: true, s: 100, cut: 6000, lfoShape: 'Random Steps', lfoRate: 8, lfoTo: 'osc1_position', lfoAmt: 0.4, delay: 30 }, ['texture'], ['idm', 'glitch'], ['glitchy', 'digital']),
    fxSound('Record Dust Texture', 'Texture', { tone: 0, noise: 60, noiseType: 'Crackle', held: true, s: 100, ftype: 'Band Pass 12', cut: 2500, space: 10 }, ['texture', 'vinyl'], ['lo-fi'], ['dusty', 'crackling']),
    fxSound('Granular Shimmer', 'Texture', { table: 'Glass Partials', pos: 80, uni: 16, det: 25, tone: 50, noise: 0, held: true, a: 600, s: 100, cut: 9000, lfoShape: 'Random Steps', lfoRate: 12, lfoTo: 'osc1_position', lfoAmt: 0.3, delay: 35, space: 45 }, ['texture', 'grain'], ['ambient'], ['shimmering', 'grainy']),
    fxSound('Comb Texture', 'Texture', { table: 'Comb Sweep', pos: 50, uni: 4, tone: 55, noise: 25, held: true, s: 100, ftype: 'Comb Bank', cut: 400, res: 50, lfoShape: 'Sine', lfoRate: 0.2, lfoTo: 'filter1_cutoff', lfoAmt: 0.25 }, ['texture'], ['experimental'], ['metallic', 'resonant']),
    fxSound('Tape Hiss Texture', 'Texture', { tone: 0, noise: 50, noiseType: 'Pink', held: true, s: 100, ftype: 'Low Pass 12', cut: 4000, lfoShape: 'Random Steps', lfoRate: 3, lfoTo: 'noise_level', lfoAmt: 0.1, space: 10 }, ['texture', 'tape'], ['lo-fi'], ['hissing', 'worn']),
    fxSound('Bitcrush Texture', 'Texture', { table: 'Bit Steps', pos: 90, uni: 2, tone: 55, noise: 10, noiseType: 'Digital', held: true, s: 100, ftype: 'Low Crush', cut: 3000, lfoShape: 'Square', lfoSync: '1/8', lfoTo: 'filter1_cutoff', lfoAmt: 0.2 }, ['texture', 'bitcrush'], ['glitch'], ['crushed', 'rhythmic']),
    fxSound('Spectral Smear', 'Texture', { table: 'Harmonic Ladder', pos: 70, uni: 8, det: 45, tone: 55, noise: 10, held: true, a: 800, s: 100, ftype: 'All-Pass Smear', cut: 1200, res: 60, lfoShape: 'Sine', lfoRate: 0.1, lfoTo: 'filter1_cutoff', lfoAmt: 0.3, space: 45 }, ['texture', 'spectral'], ['ambient'], ['smeared', 'washy']),
    // Noise
    fxSound('Pink Noise Bed', 'Noise', { tone: 0, noise: 70, noiseType: 'Pink', held: true, s: 100, ftype: 'Low Pass 12', cut: 8000, space: 10 }, ['noise'], ['any'], ['steady', 'soft']),
    fxSound('Brown Noise Rumble', 'Noise', { tone: 0, noise: 80, noiseType: 'Brown', held: true, s: 100, ftype: 'Low Pass 12', cut: 1500, space: 10 }, ['noise'], ['ambient'], ['rumbling', 'deep']),
    fxSound('Blue Noise Air', 'Noise', { tone: 0, noise: 60, noiseType: 'Blue', held: true, s: 100, ftype: 'High Pass 12', cut: 3000, space: 15 }, ['noise'], ['any'], ['airy', 'bright']),
    fxSound('Noise Snare Burst', 'Noise', { tone: 0, noise: 80, noiseType: 'White', d: 250, ftype: 'Band Pass 12', cut: 2000, res: 10, space: 20 }, ['noise', 'burst'], ['electro'], ['bursting', 'short']),
  ];
}

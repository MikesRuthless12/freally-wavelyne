/**
 * ⛔ **Drums and percussion** — kicks, snares, claps, hats, toms, rims, cowbells, cymbals,
 * shakers and hand percussion made here (a sine's falling pitch, noise through filters, FM
 * metal), and every drum-machine voice of the library played from its own render — the
 * library's Percussion family. Each is a one-shot played across the keys (higher keys, higher
 * hits), the drum machine's own way of being tuned.
 */

import { amp, lfo, Patch, pitchEnv, preset, SHAPE, T } from './common.mjs';
import { drive, reverb, route } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

const RANGE = [36, 72];

/** One drum made here: a tone that falls, noise that snaps, a filter, a room. */
function drum(name, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 8);
  p.osc(1, { table: v.table ?? T.basic, position: v.pos ?? SHAPE.sine, level: v.tone ?? 75, octave: v.oct ?? -1, semi: v.semi ?? 0, warp1: v.warp ?? 'Off', warp1_amount: v.warpAmt ?? 0 });
  p.osc(2, { table: v.table2 ?? T.basic, position: v.pos2 ?? SHAPE.square, level: v.tone2 ?? 0, octave: v.oct2 ?? 0, coarse: v.coarse2 ?? 0, route: 'Filter 1' });
  p.noise({ type: v.noiseType ?? 'White', level: v.noise ?? 0, route: v.noiseRoute ?? 'Filter 2', loop: 'Loop' });
  p.filter(1, { type: v.ftype ?? 'Low Pass 12', cutoff: v.cut ?? 12000, resonance: v.res ?? 5 });
  p.filter(2, { type: v.ntype ?? 'High Pass 12', cutoff: v.ncut ?? 2000, resonance: v.nres ?? 10 });
  amp(p, 0, v.d ?? 400, 0, v.d ?? 400, { mode: 'One Shot' });
  if (v.drop) pitchEnv(p, { semis: v.drop, d: v.dropD ?? 50, oscs: [1, 2] });
  if (v.noiseD) {
    p.env(4, { attack: 0, decay: v.noiseD, sustain: 0, release: v.noiseD, mode: 'One Shot' });
    p.v('noise_level', 0);
    p.mod('env4', 'noise_level', v.noiseAmt ?? 0.7);
  }
  if (v.claps) {
    lfo(p, 1, { shape: 'Saw Down', rate: 90, mode: 'Retrigger' });
    p.mod('lfo1', 'noise_level', 0.25);
  }
  const dr = drive(p, { mix: v.fxDrive ?? 0 });
  const rv = reverb(p, { mix: v.space ?? 8 });
  p.macro(1, 'Pitch', [['osc1_coarse', 0.06], ['osc2_coarse', 0.06], ['noise_pitch', 0.1]], 50);
  p.macro(2, 'Decay', [['env1_decay', 0.3], ['env4_decay', 0.3]], 0);
  p.macro(3, 'Tone', [['filter1_cutoff', 0.25], ['filter2_cutoff', 0.25]], 0);
  p.macro(4, 'Snap', [['noise_level', 0.3]], 0);
  p.macro(5, 'Drive', [route(p, dr, ['mix', 'wet', 'dry_wet'], 0.6)], 0);
  p.macro(6, 'Body', [['osc1_level', 0.3], ['osc2_level', 0.3]], 0);
  p.macro(7, 'Punch', [{ aux: ['env3', 'osc1_coarse', 0.08] }], 0);
  p.macro(8, 'Room', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  if (!v.drop) p.env(3, { attack: 0, decay: 40, sustain: 0, release: 40 });
  return preset(name, { family: 'Percussion', base, range: v.range ?? RANGE, type: ['drums', ...type], genre, character, patch: p });
}

const D = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, {
    family: 'Percussion',
    base,
    instrument,
    type: ['drums', ...type],
    genre,
    characterTags,
    range: RANGE,
    low: 36,
    high: 72,
    step: 12,
    layers: 2,
    hold: 0.5,
    s: 100,
    d: 2000,
    r: 600,
    space: 8,
    layer: 'Basic Shapes',
    layerLevel: 0,
    layerOct: -1,
    ...v,
  });

export function drums() {
  return [
    // Made here
    drum('Deep Kick', 'Kick', { drop: 30, dropD: 45, d: 500, noise: 0, noiseD: 6, noiseAmt: 0.3 }, ['kick'], ['techno', 'house'], ['deep', 'punchy']),
    drum('Short Kick', 'Kick', { drop: 36, dropD: 30, d: 220, noiseD: 4, noiseAmt: 0.4 }, ['kick'], ['tech house'], ['tight', 'short']),
    drum('Distorted Kick', 'Kick', { drop: 40, dropD: 40, d: 450, warp: 'Hard Clip', warpAmt: 60, noiseD: 5 }, ['kick'], ['hardstyle', 'industrial'], ['distorted', 'hard']),
    drum('Boom Kick', 'Kick', { drop: 18, dropD: 80, d: 1500, warp: 'Soft Saturate', warpAmt: 25 }, ['kick', '808'], ['trap'], ['booming', 'long']),
    drum('Synth Snare', 'Snare', { semi: 0, oct: 0, drop: 12, dropD: 20, d: 160, tone: 50, noise: 0, noiseD: 180, noiseAmt: 0.8, ncut: 1500 }, ['snare'], ['electro'], ['snappy', 'bright']),
    drum('Fat Snare', 'Snare', { oct: 0, semi: -5, drop: 10, dropD: 30, d: 240, tone: 60, noiseD: 260, noiseAmt: 0.75, ntype: 'Band Pass 12', ncut: 2500, space: 18 }, ['snare'], ['hip-hop'], ['fat', 'roomy']),
    drum('Snap Clap', 'Clap', { tone: 0, noiseD: 220, noiseAmt: 0.8, ntype: 'Band Pass 12', ncut: 1400, nres: 20, claps: true, space: 16 }, ['clap'], ['house', 'trap'], ['snappy', 'layered']),
    drum('Tight Hat', 'HiHat', { tone: 0, tone2: 30, table2: 'FM Metal', pos2: 80, oct2: 3, noiseD: 130, noiseAmt: 0.75, ntype: 'High Pass 24', ncut: 7000, d: 150 }, ['hi-hat', 'closed'], ['trap', 'house'], ['tight', 'crisp']),
    drum('Open Hat Sizzle', 'OpenHat', { tone: 0, tone2: 25, table2: 'FM Metal', pos2: 90, oct2: 3, noiseD: 400, noiseAmt: 0.65, ntype: 'High Pass 24', ncut: 7000, d: 450 }, ['hi-hat', 'open'], ['house', 'disco'], ['sizzling', 'open']),
    drum('Round Tom', 'Tom', { oct: 0, drop: 14, dropD: 120, d: 600, noiseD: 30, noiseAmt: 0.25, space: 16 }, ['tom'], ['rock', 'electronic'], ['round', 'deep']),
    drum('Synth Tom', 'Tom', { oct: 0, drop: 24, dropD: 200, d: 500, table: 'Basic Shapes', pos: SHAPE.triangle }, ['tom'], ['synthwave'], ['zappy', 'retro']),
    drum('Rim Click', 'Rimshot', { oct: 1, drop: 6, dropD: 10, d: 60, tone: 50, noiseD: 20, noiseAmt: 0.4, ntype: 'Band Pass 12', ncut: 3000 }, ['rimshot'], ['reggaeton', 'minimal'], ['clicky', 'dry']),
    drum('Metal Cowbell', 'Cowbell', { table: T.square, oct: 1, semi: 1, table2: T.square, pos2: 0, oct2: 1, coarse2: 7.4, tone2: 60, ftype: 'Band Pass 12', cut: 900, res: 25, d: 300 }, ['cowbell'], ['latin', 'phonk'], ['metallic', 'clanky']),
    drum('Crash Wash', 'Cymbal', { tone: 0, tone2: 35, table2: 'FM Metal', pos2: 100, oct2: 3, noiseD: 1800, noiseAmt: 0.6, ntype: 'High Pass 12', ncut: 4000, d: 2000, space: 20 }, ['cymbal', 'crash'], ['rock', 'edm'], ['washy', 'bright']),
    drum('Ride Ping', 'Cymbal', { tone: 30, table: 'FM Metal', pos: 60, oct: 2, noiseD: 900, noiseAmt: 0.3, ntype: 'High Pass 24', ncut: 6000, d: 1200 }, ['cymbal', 'ride'], ['jazz', 'house'], ['pinging', 'metallic']),
    drum('Shaker Grain', 'Shaker', { tone: 0, noiseD: 160, noiseAmt: 0.6, ntype: 'Band Pass 12', ncut: 6000, nres: 10, d: 180 }, ['shaker'], ['latin', 'pop'], ['grainy', 'light']),
    drum('Conga Tone', 'Percussion', { oct: 0, drop: 5, dropD: 25, d: 300, noiseD: 15, noiseAmt: 0.2 }, ['conga'], ['latin', 'afro house'], ['hand', 'warm']),
    drum('Wood Perc', 'Percussion', { table: 'Resonant Pulse', pos: 40, oct: 1, d: 120, drop: 4, dropD: 15 }, ['wood'], ['minimal'], ['woody', 'clicky']),
    drum('Zap Perc', 'Percussion', { oct: 1, drop: 48, dropD: 60, d: 200 }, ['zap'], ['electro'], ['zappy', 'laser']),
    // The library's own drums
    D('Library Kick', 'Kick', 'factory.kick', {}, ['kick'], ['pop'], ['natural', 'punchy']),
    D('Library Snare', 'Snare', 'factory.snare', { space: 22, air: 22, cut: 9000 }, ['snare'], ['pop', 'rock'], ['natural', 'crisp']),
    D('Library Clap', 'Clap', 'factory.clap', {}, ['clap'], ['pop'], ['natural', 'tight']),
    D('Library Hat', 'HiHat', 'factory.hihat', {}, ['hi-hat'], ['pop'], ['natural', 'tight']),
    D('Library Open Hat', 'OpenHat', 'factory.openhat', {}, ['hi-hat', 'open'], ['pop'], ['natural', 'open']),
    D('Library Tom', 'Tom', 'factory.tom', {}, ['tom'], ['rock'], ['natural', 'round']),
    D('Library Rim', 'Rimshot', 'factory.rimshot', { space: 22, layer: 'Resonant Pulse', layerPos: 60, layerLevel: 30, layerOct: 1 }, ['rimshot'], ['latin'], ['natural', 'woody']),
    D('Library Cowbell', 'Cowbell', 'factory.cowbell', {}, ['cowbell'], ['funk'], ['natural', 'metallic']),
    D('Library Cymbal', 'Cymbal', 'factory.cymbal', { r: 2000 }, ['cymbal'], ['rock'], ['natural', 'washy']),
    D('Library Hand Perc', 'Percussion', 'factory.percussion', {}, ['percussion'], ['world'], ['natural', 'hand']),
    D('Library Shaker', 'Shaker', 'factory.shaker', {}, ['shaker'], ['acoustic'], ['natural', 'light']),
    // The drum machines', each voice in its own words
    D('Machine Boom Kick', 'Kick808', 'factory.kick808', { layerLevel: 20 }, ['kick', 'machine'], ['trap', 'hip-hop'], ['booming', 'classic']),
    D('Machine Snare Snap', 'Snare808', 'factory.snare808', {}, ['snare', 'machine'], ['electro', 'hip-hop'], ['snappy', 'classic']),
    D('Machine Hat Tick', 'Hat808', 'factory.hat808', {}, ['hi-hat', 'machine'], ['trap'], ['ticking', 'classic']),
    D('Machine Clap Burst', 'Clap808', 'factory.clap808', {}, ['clap', 'machine'], ['electro'], ['bursting', 'classic']),
    D('Machine Cowbell Clang', 'Cowbell808', 'factory.cowbell808', {}, ['cowbell', 'machine'], ['phonk', 'electro'], ['clanging', 'classic']),
    D('Machine Open Hat Hiss', 'OpenHat808', 'factory.openhat808', {}, ['hi-hat', 'open', 'machine'], ['electro'], ['hissing', 'classic']),
    D('Machine Rim Tick', 'Rimshot808', 'factory.rimshot808', {}, ['rimshot', 'machine'], ['electro'], ['ticking', 'dry']),
    D('Machine Clave', 'Clave808', 'factory.clave808', {}, ['clave', 'machine'], ['latin', 'electro'], ['woody', 'high']),
    D('Machine Tom Drop', 'Tom808', 'factory.tom808', {}, ['tom', 'machine'], ['electro'], ['dropping', 'round']),
    D('Machine Conga', 'Conga808', 'factory.conga808', {}, ['conga', 'machine'], ['electro', 'latin'], ['round', 'hand']),
    D('Machine Maraca', 'Maraca808', 'factory.maraca808', {}, ['maraca', 'machine'], ['electro'], ['shaky', 'bright']),
    D('Machine Cymbal Shimmer', 'Cymbal808', 'factory.cymbal808', { r: 2000 }, ['cymbal', 'machine'], ['electro'], ['shimmering', 'long']),
    D('House Machine Kick', 'Kick909', 'factory.kick909', {}, ['kick', 'machine'], ['house', 'techno'], ['thumping', 'driving']),
    D('House Machine Snare', 'Snare909', 'factory.snare909', {}, ['snare', 'machine'], ['house', 'techno'], ['bright', 'noisy']),
    D('House Machine Hat', 'Hat909', 'factory.hat909', {}, ['hi-hat', 'machine'], ['house'], ['crisp', 'metallic']),
    D('House Machine Clap', 'Clap909', 'factory.clap909', {}, ['clap', 'machine'], ['house'], ['wide', 'snappy']),
    D('House Machine Ride', 'Ride909', 'factory.ride909', { r: 1500 }, ['cymbal', 'ride', 'machine'], ['house', 'techno'], ['ringing', 'bright']),
    D('House Machine Open Hat', 'OpenHat909', 'factory.openhat909', {}, ['hi-hat', 'open', 'machine'], ['house'], ['open', 'sizzling']),
    D('House Machine Rim', 'Rimshot909', 'factory.rimshot909', {}, ['rimshot', 'machine'], ['techno'], ['sharp', 'dry']),
    D('House Machine Tom', 'Tom909', 'factory.tom909', {}, ['tom', 'machine'], ['techno'], ['punchy', 'tuned']),
    D('House Machine Crash', 'Crash909', 'factory.crash909', { r: 2500 }, ['cymbal', 'crash', 'machine'], ['house', 'techno'], ['crashing', 'long']),
    D('Digital Machine Kick', 'Kick707', 'factory.kick707', {}, ['kick', 'machine'], ['italo', 'new wave'], ['tight', 'digital']),
    D('Digital Machine Snare', 'Snare707', 'factory.snare707', {}, ['snare', 'machine'], ['italo'], ['crisp', 'digital']),
    D('Digital Machine Hat', 'ClosedHat707', 'factory.closedhat707', {}, ['hi-hat', 'machine'], ['italo'], ['short', 'digital']),
    D('Digital Machine Open Hat', 'OpenHat707', 'factory.openhat707', {}, ['hi-hat', 'open', 'machine'], ['italo'], ['open', 'digital']),
    D('Digital Machine Tom', 'Tom707', 'factory.tom707', {}, ['tom', 'machine'], ['new wave'], ['tuned', 'digital']),
    D('Digital Machine Cowbell', 'Cowbell707', 'factory.cowbell707', {}, ['cowbell', 'machine'], ['new wave'], ['bright', 'digital']),
    D('Digital Machine Clap', 'Clap707', 'factory.clap707', {}, ['clap', 'machine'], ['italo'], ['tight', 'digital']),
    D('Little Machine Kick', 'Kick606', 'factory.kick606', {}, ['kick', 'machine'], ['acid', 'lo-fi'], ['small', 'thumpy']),
    D('Little Machine Snare', 'Snare606', 'factory.snare606', {}, ['snare', 'machine'], ['acid', 'lo-fi'], ['small', 'noisy']),
    D('Little Machine Hat', 'ClosedHat606', 'factory.closedhat606', {}, ['hi-hat', 'machine'], ['acid'], ['small', 'ticking']),
    D('Little Machine Open Hat', 'OpenHat606', 'factory.openhat606', {}, ['hi-hat', 'open', 'machine'], ['acid'], ['small', 'hissing']),
    D('Little Machine Tom', 'Tom606', 'factory.tom606', {}, ['tom', 'machine'], ['acid'], ['small', 'boingy']),
    D('Little Machine Cymbal', 'Cymbal606', 'factory.cymbal606', { r: 1500 }, ['cymbal', 'machine'], ['acid'], ['small', 'washy']),
  ];
}

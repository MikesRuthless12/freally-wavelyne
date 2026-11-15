/**
 * ⛔ **Keys** — pianos, electric pianos, reed pianos, clavinets, organs, harpsichord, celesta,
 * toy piano, and the free reeds (accordion, harmonium, harmonica, melodica, bandoneon) — the
 * library's Keys family. The acoustic ones play the library's own instruments; the electric
 * ones are made here as well, from tables of ours.
 */

import { amp, filterEnv, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { chorus, drive, reverb, route, sweep } from './fxkit.mjs';
import { fromLibrary } from './library.mjs';

const K = (name, base, instrument, v, type, genre, characterTags) =>
  fromLibrary(name, { family: 'Keys', base, instrument, type: ['keys', ...type], genre, characterTags, range: [28, 96], ...v });

/** A key sound made here: a struck table, its decay, its tone and its effects. */
function synthKey(name, base, v, type, genre, character) {
  const p = new Patch();
  p.v('voices', 16);
  p.osc(1, { table: v.table, position: v.pos ?? 0, level: 75, warp1: v.warp ?? 'Off', warp1_amount: v.warpAmt ?? 0 });
  p.osc(2, { table: v.table2 ?? T.basic, position: v.pos2 ?? SHAPE.sine, octave: v.oct2 ?? 0, semi: v.semi2 ?? 0, level: v.level2 ?? 0 });
  p.filter(1, { type: v.ftype ?? 'Low Pass 12', cutoff: v.cut ?? 4000, resonance: v.res ?? 5, key_track: 60 });
  amp(p, v.a ?? 1, v.d ?? 2500, v.s ?? 0, v.r ?? 400);
  // A struck key: brighter when struck harder, the brightness falling as it rings.
  p.env(2, { attack: 0, decay: v.brightD ?? 600, sustain: 0, release: 300 });
  p.mod('env2', v.brightTo ?? 'osc1_position', v.bright ?? 0.3);
  p.mod('velocity', v.brightTo ?? 'osc1_position', 0.15);
  p.mod('velocity', 'filter1_cutoff', 0.12);
  if (v.envCut) filterEnv(p, { env: 3, amount: v.envCut, d: v.envD ?? 300, s: v.envS ?? 0, r: 200 });
  lfo(p, 1, { shape: 'Sine', rate: v.tremRate ?? 4.8 });
  if (v.trem) p.mod('lfo1', 'osc1_level', v.trem);
  const ch = v.phaser ? sweep(p, 'phaser', { mix: 40 }) : chorus(p, { mix: v.chorus ?? 0 });
  const dr = drive(p, { mix: v.drive ?? 0 });
  const rv = reverb(p, { mix: v.space ?? 14 });
  p.macro(1, 'Tone', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Bark', p.liveOr([{ aux: ['env2', v.brightTo ?? 'osc1_position', 0.3] }, ['osc1_warp1_amount', 0.3]], () => [p.warpRoute(1, 0.35, 'Soft Clip')]), 0);
  p.macro(3, 'Tremolo', [{ aux: ['lfo1', 'osc1_level', 0.35] }], 0);
  p.macro(4, v.phaser ? 'Phaser' : 'Chorus', [route(p, ch, ['mix', 'wet', 'dry_wet'], 0.5)], 0);
  p.macro(5, 'Drive', [route(p, dr, ['mix', 'wet', 'dry_wet'], 0.6)], 0);
  p.macro(6, 'Decay', [...p.decayRoutes(0.3), ['env1_sustain', 0.2]], 0);
  p.macro(7, 'Layer', [['osc2_level', 0.4]], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, { family: 'Keys', base, range: v.range ?? [28, 96], type: ['keys', ...type], genre, character, patch: p });
}

export function keys() {
  return [
    // Acoustic pianos (the library's), three characters
    K('Concert Grand', 'AcousticPiano', 'factory.acousticpiano', { cut: 12000, space: 18, character: 50 }, ['piano'], ['classical', 'pop'], ['full', 'natural']),
    K('Felt Piano', 'AcousticPiano', 'factory.acousticpiano', { cut: 1800, a: 8, r: 600, space: 25, layer: 'Basic Shapes', layerLevel: 0, character: 15 }, ['piano', 'felt'], ['lo-fi', 'ambient'], ['soft', 'intimate']),
    K('Pop Piano Bright', 'AcousticPiano', 'factory.acousticpiano', { cut: 16000, ftype: 'High Shelf 12', res: 30, space: 10, character: 70 }, ['piano'], ['pop'], ['bright', 'present']),
    K('Piano Pad Layer', 'AcousticPiano', 'factory.acousticpiano', { cut: 7000, layer: 'Harmonic Ladder', layerPos: 40, layerLevel: 25, layerUni: 4, r: 1200, space: 30 }, ['piano', 'layer'], ['cinematic'], ['layered', 'wide']),
    K('Upright Parlour', 'UprightPiano', 'factory.uprightpiano', { cut: 7000, space: 12 }, ['piano', 'upright'], ['indie', 'folk'], ['woody', 'warm']),
    K('Upright Lo-Fi', 'UprightPiano', 'factory.uprightpiano', { cut: 2600, space: 22, tremolo: 0, character: 20, extra: (p) => p.v('osc1_fine', -8) }, ['piano', 'upright'], ['lo-fi'], ['dusty', 'detuned']),
    K('Saloon Keys', 'HonkyTonkPiano', 'factory.honkytonkpiano', { cut: 9000 }, ['piano', 'honky-tonk'], ['ragtime', 'country'], ['detuned', 'bright']),
    K('Honky Barroom', 'HonkyTonkPiano', 'factory.honkytonkpiano', { cut: 4500, space: 20, character: 25 }, ['piano', 'honky-tonk'], ['blues'], ['warm', 'old']),
    // Electric pianos — the library's, and ours
    K('Stage Tine EP', 'ElectricPiano', 'factory.electricpiano', { tremolo: 0.15, cut: 6000, space: 14 }, ['electric piano'], ['neo soul'], ['tine', 'warm']),
    K('Dreamy EP', 'ElectricPiano', 'factory.electricpiano', { tremolo: 0, cut: 4500, space: 30, layer: 'Tine', layerPos: 50, layerLevel: 20, extra: (p) => p.v('osc2_unison', 3) }, ['electric piano'], ['r&b'], ['dreamy', 'chorused']),
    synthKey('Tine Keys', 'ElectricPiano', { table: 'Tine', pos: 30, bright: 0.5, brightD: 500, d: 3500, s: 10, chorus: 25 }, ['electric piano'], ['funk', 'soul'], ['bell-like', 'warm']),
    synthKey('Bark Tine EP', 'ElectricPiano', { table: 'Tine', pos: 60, warp: 'Soft Clip', warpAmt: 30, bright: 0.4, d: 3000, s: 5, drive: 20 }, ['electric piano'], ['funk'], ['barking', 'driven']),
    synthKey('FM Tine Keys', 'ElectricPiano', { table: 'FM Unison', pos: 20, bright: 0.45, brightD: 400, d: 2800, s: 5, chorus: 30 }, ['electric piano', 'fm'], ['80s ballad'], ['glassy', 'clean']),
    K('Reed Keys Classic', 'Wurlitzer', 'factory.wurlitzer', { tremolo: 0.2, moveRate: 5.5, cut: 6000 }, ['reed piano'], ['soul', 'pop'], ['reedy', 'classic']),
    K('Reed Keys Dirty', 'Wurlitzer', 'factory.wurlitzer', { tremolo: 0.1, cut: 4500, character: 70 }, ['reed piano'], ['indie rock'], ['dirty', 'gritty']),
    synthKey('Reed Keys Synth', 'Wurlitzer', { table: 'Reed', pos: 40, bright: 0.35, d: 2200, s: 15, trem: 0.15, tremRate: 5.5, drive: 15 }, ['reed piano'], ['soul'], ['reedy', 'buzzy']),
    // Clavinets
    K('Funk Clav', 'Clavinet', 'factory.clavinet', { cut: 9000, space: 6, s: 100 }, ['clavinet'], ['funk'], ['snappy', 'bright']),
    synthKey('Comb Clav', 'Clavinet', { table: 'Pluck Comb', pos: 70, ftype: 'Band Pass 12', cut: 1600, res: 20, envCut: 0.3, envD: 200, d: 1800, s: 30, brightTo: 'osc1_position', bright: 0.4 }, ['clavinet'], ['funk'], ['quacky', 'tight']),
    synthKey('Wah Clav', 'Clavinet', { table: T.pulse, pos: 75, ftype: 'Vowel Bright', cut: 900, res: 35, envCut: 0.35, envD: 250, d: 1600, s: 30 }, ['clavinet'], ['funk', 'disco'], ['wah', 'funky']),
    synthKey('Phased Clav', 'Clavinet', { table: 'Hollow Square', pos: 70, cut: 5000, d: 1500, s: 25, phaser: true }, ['clavinet'], ['70s funk'], ['phased', 'bright']),
    // Organs
    K('Drawbar Organ', 'Organ', 'factory.organ', { sustained: true, cut: 9000, tremolo: 0, space: 10, d: 100, s: 100, r: 60 }, ['organ'], ['gospel', 'jazz'], ['classic', 'full']),
    synthKey('Jazz Drawbars', 'Organ', { table: 'Drawbars', pos: 45, s: 100, d: 100, r: 60, bright: 0.05, cut: 9000, trem: 0.08, tremRate: 6.5, phaser: false, chorus: 30 }, ['organ'], ['jazz'], ['round', 'percussive']),
    synthKey('Gospel Drawbars', 'Organ', { table: 'Drawbars', pos: 100, s: 100, d: 100, r: 80, bright: 0.05, cut: 12000, trem: 0.12, tremRate: 6.8, drive: 15, chorus: 20 }, ['organ'], ['gospel'], ['full', 'bright']),
    synthKey('House Organ', 'Organ', { table: 'Drawbars', pos: 60, s: 0, d: 400, r: 100, bright: 0.1, cut: 7000 }, ['organ'], ['house', 'garage'], ['stabby', 'classic']),
    K('Rock Organ Roar', 'RockOrgan', 'factory.rockorgan', { sustained: true, character: 70, cut: 8000, s: 100, d: 100, r: 80 }, ['organ', 'rock'], ['rock'], ['roaring', 'driven']),
    synthKey('Overdrive Organ', 'RockOrgan', { table: 'Drawbars', pos: 85, s: 100, d: 100, r: 80, drive: 45, cut: 6000, trem: 0.1, tremRate: 6.5 }, ['organ', 'rock'], ['prog rock'], ['overdriven', 'growling']),
    K('Cathedral Organ', 'ChurchOrgan', 'factory.churchorgan', { sustained: true, r: 1500, space: 40, s: 100, d: 100 }, ['organ', 'pipe'], ['sacred', 'cinematic'], ['majestic', 'vast']),
    synthKey('Pipe Flutes', 'ChurchOrgan', { table: 'Drawbars', pos: 20, s: 100, d: 100, r: 700, a: 60, space: 40, cut: 5000 }, ['organ', 'pipe'], ['ambient'], ['soft', 'breathy']),
    // Harpsichord, celesta, toy piano
    K('Baroque Harpsichord', 'Harpsichord', 'factory.harpsichord', { cut: 12000, space: 16 }, ['harpsichord'], ['baroque', 'classical'], ['plucked', 'bright']),
    synthKey('Synth Harpsichord', 'Harpsichord', { table: 'Pluck Comb', pos: 90, oct2: 1, table2: 'Pluck Comb', pos2: 80, level2: 35, d: 1800, s: 0, cut: 9000, bright: 0.3 }, ['harpsichord'], ['baroque pop'], ['jangly', 'bright']),
    K('Celesta Glow', 'Celesta', 'factory.celesta', { cut: 12000, space: 26, range: [48, 96] }, ['celesta'], ['film', 'holiday'], ['twinkling', 'sweet']),
    K('Toy Piano Box', 'ToyPiano', 'factory.toypiano', { cut: 10000, space: 12, range: [48, 96] }, ['toy piano'], ['indie', 'children'], ['plinky', 'cute']),
    synthKey('Toy Keys Synth', 'ToyPiano', { table: 'Glass Partials', pos: 60, d: 900, s: 0, cut: 9000, bright: 0.3, range: [48, 96] }, ['toy piano'], ['indie'], ['plinky', 'detuned']),
    // Free reeds
    K('Accordion Musette', 'Accordion', 'factory.accordion', { sustained: true, s: 100, d: 100, r: 120 }, ['accordion'], ['folk', 'french'], ['reedy', 'warm']),
    synthKey('Synth Accordion', 'Accordion', { table: 'Reed', pos: 70, table2: 'Reed', pos2: 70, fine2: 0, semi2: 12, level2: 30, s: 100, d: 100, r: 120, a: 30, chorus: 30, bright: 0.05 }, ['accordion'], ['tango'], ['wheezy', 'detuned']),
    K('Harmonium Hymn', 'Harmonium', 'factory.harmonium', { sustained: true, s: 100, d: 100, r: 300, space: 22, a: 60 }, ['harmonium'], ['devotional', 'folk'], ['breathy', 'warm']),
    K('Blues Harp', 'Harmonica', 'factory.harmonica', { sustained: true, s: 100, d: 100, r: 120, mono: true, glide: 30, range: [48, 88] }, ['harmonica'], ['blues', 'country'], ['raspy', 'bendy']),
    K('Melodica Street', 'Melodica', 'factory.melodica', { sustained: true, s: 100, d: 100, r: 100, range: [48, 88] }, ['melodica'], ['dub', 'indie'], ['reedy', 'thin']),
    // More made here: the electric pianos, organs and reeds a producer reaches for, each its own
    synthKey('Suitcase Tine', 'ElectricPiano', { table: 'Tine', pos: 45, bright: 0.45, d: 4000, s: 10, trem: 0.25, tremRate: 4.2, phaser: true }, ['electric piano'], ['soul', 'jazz'], ['tremolo', 'phased']),
    synthKey('Glass FM Piano', 'ElectricPiano', { table: 'FM Twelfth', pos: 30, bright: 0.4, brightD: 350, d: 3200, s: 5, chorus: 20, space: 18 }, ['electric piano', 'fm'], ['city pop'], ['glassy', 'bell-like']),
    synthKey('Lo-Fi Tine Keys', 'ElectricPiano', { table: 'Tine', pos: 20, table2: 'Bit Steps', pos2: 40, level2: 15, ftype: 'Low Pass 12', cut: 2400, d: 3000, s: 10, chorus: 35 }, ['electric piano'], ['lo-fi'], ['dusty', 'warbly']),
    synthKey('Digital Piano', 'ElectricPiano', { table: 'Harmonic Ladder', pos: 55, bright: 0.5, brightD: 450, d: 3500, s: 5, space: 16 }, ['piano', 'digital'], ['90s pop', 'house'], ['digital', 'bright']),
    synthKey('Reed Keys Mellow', 'Wurlitzer', { table: 'Reed', pos: 15, ftype: 'Low Pass 12', cut: 2500, bright: 0.25, d: 2600, s: 15, trem: 0.1, tremRate: 5 }, ['reed piano'], ['lo-fi', 'soul'], ['mellow', 'round']),
    synthKey('Cheese Organ', 'Organ', { table: 'Drawbars', pos: 30, s: 100, d: 100, r: 60, bright: 0.05, cut: 8000, trem: 0.25, tremRate: 7, chorus: 40 }, ['organ'], ['60s', 'surf'], ['cheesy', 'wobbly']),
    synthKey('Bubble Organ', 'Organ', { table: 'Drawbars', pos: 55, s: 0, d: 160, r: 60, bright: 0.1, cut: 6000 }, ['organ'], ['reggae', 'dub'], ['bubbling', 'short']),
    synthKey('Combo Organ', 'Organ', { table: T.pulse, pos: 50, s: 100, d: 100, r: 60, bright: 0.05, cut: 5000, trem: 0.15, tremRate: 6 }, ['organ', 'combo'], ['garage rock', 'ska'], ['reedy', 'buzzy']),
    synthKey('Pulse Clav', 'Clavinet', { table: T.pulse, pos: 85, ftype: 'Low Pass 18', cut: 1200, res: 25, envCut: 0.35, envD: 180, d: 1500, s: 25 }, ['clavinet'], ['funk', 'electro funk'], ['snappy', 'nasal']),
    synthKey('Felt Clav', 'Clavinet', { table: 'Pluck Comb', pos: 20, ftype: 'Low Pass 12', cut: 1200, d: 900, s: 10 }, ['clavinet'], ['neo soul'], ['muted', 'soft']),
    synthKey('Bell Celesta', 'Celesta', { table: 'FM Metal', pos: 20, bright: 0.3, d: 2200, s: 0, space: 26, range: [48, 96] }, ['celesta'], ['film', 'holiday'], ['bell-like', 'sweet']),
    synthKey('Glass Celesta', 'Celesta', { table: 'Glass Partials', pos: 40, bright: 0.25, d: 1800, s: 0, space: 24, range: [48, 96] }, ['celesta'], ['lullaby'], ['glassy', 'delicate']),
    synthKey('Buzz Harpsichord', 'Harpsichord', { table: 'Resonant Pulse', pos: 70, oct2: 1, table2: 'Resonant Pulse', pos2: 60, level2: 30, d: 1500, s: 0, cut: 9000, bright: 0.3, range: [29, 89] }, ['harpsichord'], ['baroque pop', 'halloween'], ['buzzy', 'jangly']),
    synthKey('Synth Harmonica', 'Harmonica', { table: 'Reed', pos: 90, s: 100, d: 100, r: 120, a: 20, bright: 0.05, cut: 5000, trem: 0.05, range: [48, 88] }, ['harmonica'], ['blues'], ['reedy', 'bright']),
    synthKey('Synth Melodica', 'Melodica', { table: 'Reed', pos: 50, s: 100, d: 100, r: 100, a: 25, bright: 0.05, cut: 4000, chorus: 15, range: [48, 88] }, ['melodica'], ['dub'], ['reedy', 'airy']),
    K('Bandoneon Night', 'Bandoneon', 'factory.bandoneon', { sustained: true, s: 100, d: 100, r: 200, space: 18 }, ['bandoneon'], ['tango'], ['melancholy', 'reedy']),
  ];
}

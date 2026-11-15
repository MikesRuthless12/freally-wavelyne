/**
 * ⛔ **Leads** — saw, square, supersaw, plucked, hard, chip, flute-like and vocal — the
 * library's Lead family, base type by base type.
 */

import { amp, filterEnv, lfo, Patch, pitchEnv, preset, SHAPE, T, vibrato } from './common.mjs';
import { delay, drive, reverb, route } from './fxkit.mjs';

const RANGE = [48, 96];

/**
 * One lead, from its intent: oscillators, a filter, the amp, an optional filter envelope, glide,
 * and the effects; then its eight macros.
 */
function lead(name, base, v, tags) {
  const p = new Patch();
  if (v.mono) p.v('voice_mode', 'Legato').v('glide', v.glide ?? 60).v('glide_legato', true);
  else p.v('voices', 8);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 1,
    detune: v.det ?? 20,
    blend: v.blend ?? 75,
    level: 75,
    warp1: v.warp ?? 'Off',
    warp1_amount: v.warpAmt ?? 0,
  });
  if (v.warpSrc) p.v('osc1_warp1_source', v.warpSrc);
  if (v.table2) {
    p.osc(2, {
      table: v.table2,
      position: v.pos2 ?? 0,
      semi: v.semi2 ?? 0,
      octave: v.oct2 ?? 0,
      fine: v.fine2 ?? 7,
      unison: v.uni2 ?? 1,
      detune: v.det ?? 20,
      level: v.level2 ?? 55,
    });
  } else {
    // ⚠ Present and silent, so the Layer macro has something to bring in.
    p.osc(2, { table: v.table, position: v.pos ?? 0, octave: 1, level: 0 });
  }
  if (v.noise) p.noise({ type: v.noise, level: v.noiseLvl ?? 12, route: 'Filter 1' });
  p.filter(1, { type: v.ftype ?? 'Low Pass 24', cutoff: v.cut ?? 5000, resonance: v.res ?? 15, drive: v.drive ?? 0, key_track: 60 });
  amp(p, v.a ?? 5, v.d ?? 800, v.s ?? 85, v.r ?? 220);
  if (v.envAmt) filterEnv(p, { amount: v.envAmt, d: v.envD ?? 400, s: v.envS ?? 20, r: 300 });
  if (v.vib) vibrato(p, { cents: v.vib, rate: v.vibRate ?? 5.5, oscs: [1, 2] });
  else lfo(p, 8, { shape: 'Sine', rate: v.vibRate ?? 5.5, rise: 300 });
  if (v.drop) pitchEnv(p, { semis: v.drop, d: 40, oscs: [1, 2] });
  if (v.lfoTo) {
    lfo(p, 1, { shape: v.lfoShape ?? 'Sine', sync: v.lfoSync ?? '1/4' });
    p.mod('lfo1', v.lfoTo, v.lfoAmt ?? 0.2);
  }
  const dl = delay(p, { mix: v.delay ?? 12, feedback: 35 });
  const rv = reverb(p, { mix: v.space ?? 14 });
  const dr = drive(p, { mix: v.fxDrive ?? 0 });
  p.macro(1, 'Tone', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, v.timbreLabel ?? 'Timbre', p.liveOr(v.timbre ?? [['osc1_position', 0.45], ['osc2_position', 0.3]], () => p.timbreRoutes(0.45)), 0);
  p.macro(3, 'Vibrato', [{ aux: ['lfo8', 'osc1_coarse', 0.0035] }, { aux: ['lfo8', 'osc2_coarse', 0.0035] }], 0);
  p.macro(4, 'Drive', [route(p, dr, ['mix', 'wet', 'dry_wet'], 0.6), ['filter1_drive', 0.4]], 0);
  p.macro(5, 'Width', p.widthRoutes(), 0);
  p.macro(6, 'Layer', [['osc2_level', 0.45]], 0);
  p.macro(7, 'Delay', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
  return preset(name, { family: 'Lead', base, range: v.range ?? RANGE, ...tags, patch: p });
}

const L = (name, base, v, type, genre, character) => lead(name, base, v, { type: ['lead', ...type], genre, character });

export function leads() {
  return [
    // Saw leads
    L('Bright Saw Lead', 'SawLead', { table: T.saw, uni: 3, det: 15, cut: 7000, mono: true }, ['saw'], ['edm'], ['bright', 'classic']),
    L('Classic Mono Lead', 'SawLead', { table: T.saw, mono: true, glide: 90, ftype: 'Ladder Low 24', cut: 2500, res: 25, envAmt: 0.2, vib: 15 }, ['saw', 'mono'], ['synth pop'], ['analog', 'gliding']),
    L('Detuned Saw Lead', 'SawLead', { table: T.saw, table2: T.saw, fine2: 14, uni: 2, det: 25, cut: 6000 }, ['saw'], ['house'], ['detuned', 'wide']),
    L('Soft Saw Lead', 'SawLead', { table: T.saw, ftype: 'Low Pass 12', cut: 1800, a: 40, vib: 12 }, ['saw'], ['chill'], ['soft', 'mellow']),
    L('Octave Saw Lead', 'SawLead', { table: T.saw, table2: T.saw, oct2: 1, level2: 45, cut: 5500 }, ['saw'], ['trance'], ['bright', 'layered']),
    L('Fifth Saw Lead', 'SawLead', { table: T.saw, table2: T.saw, semi2: 7, level2: 50, cut: 4500 }, ['saw'], ['progressive house'], ['open', 'bright']),
    L('Rock Saw Lead', 'SawLead', { table: T.saw, warp: 'Pedal Drive', warpAmt: 55, mono: true, cut: 4000, vib: 18 }, ['saw'], ['rock'], ['driven', 'gritty']),
    L('Filter Sweep Lead', 'SawLead', { table: T.saw, uni: 2, cut: 600, res: 35, envAmt: 0.45, envD: 900 }, ['saw'], ['electro'], ['sweeping', 'resonant']),
    L('Velvet Saw Lead', 'SawLead', { table: 'Harmonic Ladder', pos: 45, ftype: 'Low Pass 18', cut: 3000, vib: 10, mono: true }, ['saw'], ['r&b'], ['smooth', 'warm']),
    L('Gliding Saw Lead', 'SawLead', { table: T.saw, mono: true, glide: 220, cut: 3500, vib: 22 }, ['saw', 'mono'], ['g-funk'], ['gliding', 'whiny']),
    // Square leads
    L('Hollow Square Lead', 'SquareLead', { table: T.square, ftype: 'Low Pass 12', cut: 3500, mono: true }, ['square'], ['synthwave'], ['hollow', 'clean']),
    L('Pulse Lead', 'SquareLead', { table: T.pulse, pos: 55, cut: 4500 }, ['square', 'pulse'], ['synth pop'], ['nasal', 'bright']),
    L('PWM Lead', 'SquareLead', { table: T.pulse, pos: 25, lfoTo: 'osc1_position', lfoSync: '1 Bar', lfoAmt: 0.25, lfoShape: 'Triangle', cut: 4000 }, ['square', 'pwm'], ['80s'], ['moving', 'warm']),
    L('Square Whistle', 'SquareLead', { table: T.square, ftype: 'Low Pass 12', cut: 2200, vib: 25, range: [60, 96] }, ['square'], ['g-funk'], ['whistling', 'sweet']),
    L('Retro Square', 'SquareLead', { table: T.square, table2: T.square, oct2: -1, level2: 40, cut: 5000, mono: true, glide: 40 }, ['square'], ['synthwave'], ['retro', 'thick']),
    L('Narrow Pulse Lead', 'SquareLead', { table: T.pulse, pos: 85, cut: 6000, delay: 20 }, ['pulse'], ['electro'], ['thin', 'buzzy']),
    L('Odd Lead', 'SquareLead', { table: T.odd, pos: 70, ftype: 'Low Pass 18', cut: 4000, vib: 10 }, ['square'], ['ambient pop'], ['clarinet-like', 'soft']),
    L('Square Chorus Lead', 'SquareLead', { table: T.square, uni: 3, det: 18, cut: 3800 }, ['square'], ['indie'], ['chorused', 'wide']),
    L('Muted Square Lead', 'SquareLead', { table: 'Hollow Square', pos: 60, ftype: 'Low Pass 24', cut: 1400, res: 20 }, ['square'], ['lo-fi'], ['muted', 'dark']),
    L('Bouncing Square Lead', 'SquareLead', { table: T.square, cut: 900, res: 30, envAmt: 0.35, envD: 250, envS: 0 }, ['square'], ['nu-disco'], ['bouncy', 'plucky']),
    // Supersaw leads
    L('Festival Lead', 'SuperSawLead', { table: T.saw, uni: 9, det: 45, cut: 9000, delay: 14, space: 20 }, ['supersaw'], ['big room'], ['huge', 'bright']),
    L('Trance Supersaw', 'SuperSawLead', { table: T.saw, uni: 7, det: 35, cut: 7000, space: 25, delay: 22 }, ['supersaw'], ['trance'], ['euphoric', 'wide']),
    L('Wide Hyper Lead', 'SuperSawLead', { table: T.saw, uni: 16, det: 55, cut: 8000 }, ['supersaw'], ['hyperpop'], ['wide', 'harsh']),
    L('Soft Hyper Lead', 'SuperSawLead', { table: T.saw, uni: 9, det: 30, ftype: 'Low Pass 12', cut: 2600, a: 30 }, ['supersaw'], ['future bass'], ['soft', 'lush']),
    L('Hyper Fifths', 'SuperSawLead', { table: T.saw, uni: 7, det: 40, table2: T.saw, uni2: 5, semi2: 7, level2: 45, cut: 6000 }, ['supersaw'], ['progressive house'], ['anthemic', 'open']),
    L('Shimmer Hyper', 'SuperSawLead', { table: 'Harmonic Ladder', pos: 80, uni: 11, det: 40, cut: 10000, space: 32 }, ['supersaw'], ['melodic dubstep'], ['shimmering', 'airy']),
    L('Anthem Lead', 'SuperSawLead', { table: T.saw, uni: 8, det: 38, table2: T.saw, oct2: 1, uni2: 4, level2: 35, cut: 8500, space: 22 }, ['supersaw'], ['edm'], ['anthemic', 'big']),
    L('Gritty Hyper', 'SuperSawLead', { table: 'Grit Sweep', pos: 40, uni: 9, det: 42, cut: 6500, warp: 'Soft Clip', warpAmt: 30 }, ['supersaw'], ['hardstyle'], ['gritty', 'wide']),
    L('Glass Hyper', 'SuperSawLead', { table: 'Glass Partials', pos: 70, uni: 7, det: 30, cut: 9000, space: 28 }, ['supersaw'], ['pop'], ['glassy', 'sparkling']),
    L('Velvet Hyper', 'SuperSawLead', { table: T.saw, uni: 12, det: 28, ftype: 'Low Pass 18', cut: 3500, blend: 55 }, ['supersaw'], ['synthwave'], ['smooth', 'thick']),
    // Plucked leads
    L('Bright Pluck Lead', 'PluckLead', { table: T.saw, uni: 3, det: 20, cut: 800, res: 25, envAmt: 0.45, envD: 280, envS: 0, s: 0, d: 600 }, ['pluck'], ['future house'], ['plucky', 'bright']),
    L('Sparkle Lead', 'PluckLead', { table: 'Glass Partials', pos: 60, cut: 5000, s: 10, d: 700, delay: 25 }, ['pluck'], ['tropical house'], ['sparkly', 'light']),
    L('Marimba-ish Lead', 'PluckLead', { table: 'FM Twelfth', pos: 40, ftype: 'Low Pass 12', cut: 4000, s: 0, d: 450 }, ['pluck'], ['tropical house'], ['woody', 'round']),
    L('Snappy Lead', 'PluckLead', { table: T.square, cut: 700, res: 30, envAmt: 0.4, envD: 180, envS: 0, s: 20, d: 400 }, ['pluck'], ['electro house'], ['snappy', 'tight']),
    L('Bell Pluck Lead', 'PluckLead', { table: 'FM Metal', pos: 30, cut: 7000, s: 0, d: 900, space: 22 }, ['pluck', 'bell'], ['future bass'], ['bell-like', 'bright']),
    L('Tine Lead', 'PluckLead', { table: 'Tine', pos: 60, cut: 6000, s: 15, d: 900 }, ['pluck'], ['neo soul'], ['tine', 'warm']),
    L('Comb Pluck Lead', 'PluckLead', { table: 'Pluck Comb', pos: 40, cut: 4500, s: 0, d: 500 }, ['pluck'], ['indie'], ['string-like', 'dry']),
    L('Chiptune Pluck Lead', 'PluckLead', { table: 'Bit Steps', pos: 60, cut: 9000, s: 0, d: 350 }, ['pluck'], ['chiptune'], ['digital', 'short']),
    L('Resonant Pluck Lead', 'PluckLead', { table: 'Resonant Saw', pos: 40, cut: 900, res: 40, envAmt: 0.4, envD: 300, envS: 0, s: 0, d: 500 }, ['pluck'], ['progressive house'], ['resonant', 'bright']),
    L('Kalimba-ish Lead', 'PluckLead', { table: T.basic, pos: SHAPE.sine, warp: 'FM Linear', warpAmt: 25, warpSrc: 'Osc 2', table2: T.basic, pos2: SHAPE.sine, semi2: 0, oct2: 2, level2: 0, s: 0, d: 600 }, ['pluck'], ['afrobeats'], ['thumb piano', 'gentle']),
    // Hard leads
    L('Sync Shriek', 'HardLead', { table: T.sync, pos: 50, envAmt: 0, lfoTo: 'osc1_position', lfoSync: '1/2', lfoAmt: 0.3, mono: true, cut: 8000 }, ['sync'], ['electro'], ['screaming', 'synced']),
    L('Distorted Lead', 'HardLead', { table: T.saw, uni: 3, warp: 'Hard Clip', warpAmt: 60, cut: 6000, mono: true }, ['distorted'], ['hardstyle'], ['distorted', 'aggressive']),
    L('Hardstyle Screech', 'HardLead', { table: T.saw, uni: 7, det: 35, warp: 'Hard Clip', warpAmt: 50, drop: 12, cut: 7000 }, ['hard'], ['hardstyle'], ['screeching', 'huge']),
    L('Fuzz Lead', 'HardLead', { table: T.square, warp: 'Pedal Drive', warpAmt: 70, cut: 3500, mono: true, vib: 20 }, ['fuzz'], ['rock'], ['fuzzy', 'thick']),
    L('Rave Lead', 'HardLead', { table: 'Grit Sweep', pos: 60, uni: 5, det: 30, warp: 'Soft Clip', warpAmt: 40, cut: 5000 }, ['rave'], ['rave'], ['raw', 'bright']),
    L('Metal Lead', 'HardLead', { table: 'FM Metal', pos: 50, warp: 'Diode Hard', warpAmt: 40, cut: 5000, mono: true }, ['metallic'], ['industrial'], ['metallic', 'hard']),
    L('Folded Lead', 'HardLead', { table: 'Sine Fold', pos: 50, cut: 9000, lfoTo: 'osc1_position', lfoSync: '1/8', lfoAmt: 0.2 }, ['folded'], ['hyperpop'], ['folded', 'harsh']),
    L('Sync Sweep Lead', 'HardLead', { table: T.sync, pos: 10, envAmt: 0, timbre: [['osc1_position', 0.6]], mono: true, glide: 80, cut: 7000, drop: 0 }, ['sync'], ['synthwave'], ['synced', 'sweeping']),
    L('Screamer Lead', 'HardLead', { table: T.saw, table2: T.saw, semi2: 12, level2: 40, ftype: 'Band Pass 24', cut: 1800, res: 45, drive: 50, mono: true }, ['hard'], ['dubstep'], ['screaming', 'nasal']),
    L('Overdrive Square Lead', 'HardLead', { table: T.square, warp: 'Tube', warpAmt: 70, uni: 2, det: 15, cut: 5000 }, ['distorted'], ['electro'], ['overdriven', 'warm']),
    // Chip leads
    L('Arcade Hero', 'ChipLead', { table: T.square, ftype: 'Low Pass 12', cut: 15000, vib: 25, vibRate: 7, mono: true, glide: 15 }, ['chip'], ['chiptune'], ['retro', 'heroic']),
    L('Chip Pulse', 'ChipLead', { table: T.pulse, pos: 75, cut: 15000, mono: true, glide: 0 }, ['chip'], ['chiptune'], ['thin', 'bright']),
    L('Bit Whistle', 'ChipLead', { table: 'Bit Steps', pos: 85, cut: 12000, vib: 20, vibRate: 8 }, ['chip'], ['chiptune'], ['whistling', 'digital']),
    L('Console Triangle', 'ChipLead', { table: 'Bit Steps', pos: 30, warp: 'Quantize', warpAmt: 50, cut: 15000 }, ['chip'], ['chiptune'], ['stepped', 'soft']),
    L('Pocket Square', 'ChipLead', { table: T.square, warp: 'Quantize', warpAmt: 60, cut: 9000, s: 70, d: 300 }, ['chip'], ['video game'], ['crunchy', 'small']),
    L('Chip Arp Lead', 'ChipLead', { table: T.pulse, pos: 50, cut: 15000, lfoTo: 'osc1_coarse', lfoShape: 'Square', lfoSync: '1/32', lfoAmt: 0.06 }, ['chip'], ['chiptune'], ['arpeggiated', 'busy']),
    L('Buzzy Chip Lead', 'ChipLead', { table: 'Digital Spectra', pos: 30, warp: 'Quantize', warpAmt: 40, cut: 12000 }, ['chip'], ['bitpop'], ['buzzy', 'digital']),
    // Flute-like leads
    L('Synth Flute', 'FluteLead', { table: T.basic, pos: SHAPE.triangle, noise: 'Pink', noiseLvl: 10, ftype: 'Low Pass 12', cut: 3500, a: 60, vib: 20, vibRate: 5 }, ['flute'], ['ambient'], ['breathy', 'soft']),
    L('Breathy Lead', 'FluteLead', { table: T.basic, pos: SHAPE.sine, noise: 'White', noiseLvl: 15, ftype: 'Band Pass 12', cut: 1500, res: 10, a: 80, vib: 25 }, ['flute'], ['new age'], ['airy', 'breathy']),
    L('Whistle Lead', 'FluteLead', { table: T.basic, pos: SHAPE.sine, cut: 8000, vib: 30, vibRate: 6, mono: true, glide: 120, range: [60, 96] }, ['whistle'], ['western', 'pop'], ['pure', 'whistling']),
    L('Pan Lead', 'FluteLead', { table: T.basic, pos: 10, noise: 'Pink', noiseLvl: 18, ftype: 'Low Pass 12', cut: 2500, a: 30, vib: 10, space: 25 }, ['pan flute'], ['world'], ['hollow', 'breathy']),
    L('Ocarina Lead', 'FluteLead', { table: T.odd, pos: 15, noise: 'Pink', noiseLvl: 8, cut: 3000, a: 40, vib: 15 }, ['ocarina'], ['fantasy'], ['round', 'hollow']),
    L('Recorder Lead', 'FluteLead', { table: T.basic, pos: 22, noise: 'White', noiseLvl: 6, ftype: 'Low Pass 12', cut: 4000, a: 25, vib: 8 }, ['recorder'], ['folk'], ['plain', 'woody']),
    L('Shakuhachi Lead', 'FluteLead', { table: T.basic, pos: SHAPE.sine, noise: 'Pink', noiseLvl: 25, ftype: 'Band Pass 12', cut: 900, res: 15, a: 120, vib: 30, vibRate: 4, space: 30 }, ['flute'], ['cinematic'], ['breathy', 'eastern']),
    // Vocal leads
    L('Vowel Lead', 'VocalLead', { table: T.vowel, pos: 0, lfoTo: 'osc1_position', lfoSync: '1 Bar', lfoAmt: 0.4, lfoShape: 'Triangle', cut: 6000, vib: 15 }, ['vocal'], ['house'], ['vocal', 'moving']),
    L('Talk Lead', 'VocalLead', { table: 'Talk Sweep', pos: 20, envAmt: 0, timbre: [['osc1_position', 0.6]], mono: true, glide: 70, cut: 7000 }, ['vocal', 'talk'], ['funk', 'electro'], ['talking', 'robotic']),
    L('Formant Lead', 'VocalLead', { table: T.formant, pos: 40, cut: 6000, vib: 15, mono: true }, ['vocal'], ['techno'], ['nasal', 'vocal']),
    L('Ah Lead', 'VocalLead', { table: 'Choir Vowels', pos: 0, uni: 3, det: 15, cut: 5000, a: 50, vib: 20 }, ['vocal', 'choir'], ['pop'], ['ah', 'warm']),
    L('Ooh Lead', 'VocalLead', { table: 'Choir Vowels', pos: 100, cut: 3000, a: 60, vib: 18 }, ['vocal'], ['soul'], ['ooh', 'soft']),
    L('Robot Lead', 'VocalLead', { table: 'Talk Sweep', pos: 50, warp: 'Quantize', warpAmt: 35, lfoTo: 'osc1_position', lfoSync: '1/8', lfoAmt: 0.3, lfoShape: 'Random Steps', cut: 8000 }, ['vocal', 'robot'], ['electro'], ['robotic', 'stepped']),
    L('Vocoder-ish Lead', 'VocalLead', { table: T.saw, uni: 2, ftype: 'Vowel Small', cut: 900, res: 40, lfoTo: 'filter1_cutoff', lfoSync: '1/2', lfoAmt: 0.15 }, ['vocal'], ['daft funk'], ['vocoded', 'buzzy']),
    L('Wah Lead', 'VocalLead', { table: T.saw, ftype: 'Vowel Bright', cut: 700, res: 45, envAmt: 0.35, envD: 350, envS: 20 }, ['vocal', 'wah'], ['funk'], ['wah', 'expressive']),
  ];
}

/**
 * ⛔ **Arpeggios, sequences, chords and stabs** — the synth's own arpeggiator on the transport,
 * one-key chords from its three oscillators, and short stabs — the library's Rhythmic family.
 */

import { amp, filterEnv, lfo, Patch, preset, SHAPE, T } from './common.mjs';
import { delay, reverb, route, chorus } from './fxkit.mjs';

/** The intervals a one-key chord stacks on its root, in semitones (second and third voice). */
const CHORDS = {
  minor: [3, 7],
  major: [4, 7],
  minor7: [3, 10],
  major7: [4, 11],
  sus2: [2, 7],
  sus4: [5, 7],
  fifth: [7, 12],
  minor9: [3, 14],
  dim: [3, 6],
  add9: [4, 14],
};

/** A sound for an arp, a chord or a stab: a table, a filter and its envelope, effects. */
function voiceOf(p, v) {
  p.v('voices', 16);
  p.osc(1, {
    table: v.table,
    position: v.pos ?? 0,
    unison: v.uni ?? 1,
    detune: v.det ?? 20,
    level: 72,
    warp1: v.warp ?? 'Off',
    warp1_amount: v.warpAmt ?? 0,
  });
  const [a2, a3] = v.chord ? CHORDS[v.chord] : [12, 0];
  p.osc(2, {
    table: v.table2 ?? v.table,
    position: v.pos ?? 0,
    semi: v.chord ? Math.min(12, a2) : 0,
    octave: v.chord ? (a2 > 12 ? 1 : 0) : 1,
    level: v.chord ? 60 : (v.level2 ?? 0),
    unison: v.uni ?? 1,
    detune: v.det ?? 20,
  });
  if (v.chord) {
    const third = a3 > 12 ? a3 - 12 : a3;
    p.osc(3, {
      table: v.table,
      position: v.pos ?? 0,
      semi: third,
      octave: a3 > 12 ? 1 : 0,
      level: 55,
      unison: v.uni ?? 1,
      detune: v.det ?? 20,
    });
  }
  p.filter(1, {
    type: v.ftype ?? 'Low Pass 24',
    cutoff: v.cut ?? 900,
    resonance: v.res ?? 20,
    key_track: 50,
  });
  amp(p, v.a ?? 1, v.d ?? 300, v.s ?? 0, v.r ?? 200);
  filterEnv(p, { amount: v.env ?? 0.35, d: v.envD ?? 200, s: 0, r: 150, vel: 30 });
}

/** The eight macros an arp, chord or stab answers to. */
function rhythmMacros(p, { dl, rv, ch, arp }) {
  p.macro(1, 'Cutoff', [['filter1_cutoff', 0.3]], 0);
  p.macro(2, 'Env Depth', [{ aux: ['env2', 'filter1_cutoff', 0.3] }], 0);
  p.macro(3, 'Decay', [...p.decayRoutes(0.3), ['env2_decay', 0.3]], 0);
  p.macro(4, 'Timbre', p.timbreRoutes(0.45), 0);
  p.macro(5, 'Resonance', [['filter1_resonance', 0.3]], 0);
  p.macro(
    6,
    arp ? 'Movement' : 'Width',
    arp
      ? [{ aux: ['lfo1', 'filter1_cutoff', 0.15] }]
      : [['osc1_detune', 0.3], route(p, ch, ['mix', 'wet', 'dry_wet'], 0.4)],
    0,
  );
  p.macro(7, 'Delay', [route(p, dl, ['mix', 'wet', 'dry_wet'], 0.4)], 0);
  p.macro(8, 'Space', [route(p, rv, ['mix', 'wet', 'dry_wet'], 0.45)], 0);
}

/** An arpeggio: the synth's own arpeggiator over a sound. */
function arp(name, v, genre, character) {
  const p = new Patch();
  voiceOf(p, v);
  p.v('arp', true)
    .v('arp_mode', v.mode ?? 'Up')
    .v('arp_rate', v.rate ?? '1/16')
    .v('arp_octaves', v.octaves ?? 2);
  if (v.gate !== undefined) p.v('arp_gate', v.gate);
  if (v.chance !== undefined) p.v('arp_chance', v.chance);
  if (v.order) p.v('arp_octave_order', v.order);
  lfo(p, 1, { shape: v.lfoShape ?? 'Sine', sync: v.lfoSync ?? '2 Bars' });
  p.mod('lfo1', 'filter1_cutoff', v.sweep ?? 0.12);
  const ch = chorus(p, { mix: 0 });
  const dl = delay(p, { mix: v.delay ?? 18, feedback: 40 });
  const rv = reverb(p, { mix: v.space ?? 16 });
  rhythmMacros(p, { dl, rv, ch, arp: true });
  return preset(name, {
    family: 'Rhythmic',
    base: 'Arp',
    range: [48, 84],
    type: ['arp', 'sequence'],
    genre,
    character,
    patch: p,
  });
}

/** A one-key chord, held or stabbed. */
function chord(name, base, v, genre, character) {
  const p = new Patch();
  voiceOf(p, v);
  lfo(p, 1, { shape: 'Sine', rate: 0.25 });
  const ch = chorus(p, { mix: v.chorus ?? 20 });
  const dl = delay(p, { mix: v.delay ?? 10, feedback: 40 });
  const rv = reverb(p, { mix: v.space ?? 18 });
  rhythmMacros(p, { dl, rv, ch, arp: false });
  return preset(name, {
    family: 'Rhythmic',
    base,
    range: [36, 79],
    type: [base === 'Chord' ? 'chord' : 'stab', v.chord],
    genre,
    character,
    patch: p,
  });
}

export function rhythmic() {
  const S = T.saw;
  return [
    // Arpeggios
    arp(
      'Trance Gate Arp',
      { table: S, uni: 3, cut: 1200, rate: '1/16', octaves: 2, gate: 50 },
      ['trance'],
      ['driving', 'bright'],
    ),
    arp(
      'Rolling Up Arp',
      { table: T.square, cut: 900, rate: '1/16', octaves: 3, mode: 'Up' },
      ['synthwave'],
      ['rolling', 'retro'],
    ),
    arp(
      'Down Cascade',
      {
        table: 'Glass Partials',
        pos: 60,
        cut: 5000,
        rate: '1/16',
        octaves: 2,
        mode: 'Down',
        delay: 28,
      },
      ['ambient'],
      ['cascading', 'glassy'],
    ),
    arp(
      'Bounce Arp',
      { table: T.pulse, pos: 50, cut: 700, res: 35, rate: '1/8', octaves: 2, mode: 'Up and Down' },
      ['nu-disco'],
      ['bouncy', 'resonant'],
    ),
    arp(
      'Triplet Ripple',
      { table: 'FM Twelfth', pos: 30, cut: 4000, rate: '1/8 Triplet', octaves: 2, mode: 'Up' },
      ['afro house'],
      ['rippling', 'woody'],
    ),
    arp(
      'Random Sparkle',
      {
        table: 'FM Metal',
        pos: 30,
        cut: 6000,
        rate: '1/16',
        octaves: 3,
        mode: 'Random',
        delay: 30,
        space: 25,
      },
      ['ambient'],
      ['sparkling', 'random'],
    ),
    arp(
      'Acid Arp',
      {
        table: S,
        ftype: 'Diode Squelch 24',
        cut: 520,
        res: 62,
        env: 0.4,
        envD: 260,
        d: 420,
        s: 55,
        r: 120,
        rate: '1/16',
        octaves: 1,
        gate: 85,
      },
      ['acid techno'],
      ['squelchy', 'hypnotic'],
    ),
    arp(
      'Pluck Sequence',
      {
        table: S,
        uni: 5,
        det: 30,
        cut: 500,
        env: 0.45,
        rate: '1/16',
        octaves: 1,
        mode: 'As Played',
      },
      ['progressive house'],
      ['plucky', 'wide'],
    ),
    arp(
      'Chip Arp',
      { table: T.pulse, pos: 70, cut: 15000, env: 0, rate: '1/32', octaves: 2, mode: 'Up' },
      ['chiptune'],
      ['fast', 'retro'],
    ),
    arp(
      'Dreamy Arp',
      {
        table: 'Harmonic Ladder',
        pos: 50,
        ftype: 'Low Pass 12',
        cut: 2500,
        rate: '1/8',
        octaves: 2,
        mode: 'Up and Down',
        delay: 30,
        space: 30,
      },
      ['dream pop'],
      ['dreamy', 'soft'],
    ),
    arp(
      'Converging Arp',
      { table: S, cut: 1500, rate: '1/16', octaves: 2, mode: 'Converge' },
      ['idm'],
      ['converging', 'intricate'],
    ),
    arp(
      'Pedal Low Arp',
      { table: T.square, cut: 1100, rate: '1/16', octaves: 2, mode: 'Pedal Low' },
      ['synthwave'],
      ['pulsing', 'driving'],
    ),
    arp(
      'Chance Arp',
      {
        table: 'Digital Spectra',
        pos: 40,
        cut: 4000,
        rate: '1/16',
        octaves: 2,
        mode: 'Up',
        chance: 65,
      },
      ['glitch'],
      ['sparse', 'random'],
    ),
    arp(
      'Dotted Echo Arp',
      { table: T.basic, pos: SHAPE.saw, cut: 2000, rate: '1/8 Dotted', octaves: 2, delay: 35 },
      ['indie electronic'],
      ['echoing', 'syncopated'],
    ),
    arp(
      'Berlin Sequence',
      {
        table: S,
        ftype: 'Ladder Low 24',
        cut: 600,
        res: 40,
        env: 0.4,
        rate: '1/16',
        octaves: 1,
        mode: 'As Played',
        lfoSync: '4 Bars',
        sweep: 0.2,
      },
      ['berlin school'],
      ['sequenced', 'analog'],
    ),
    arp(
      'Bell Arp',
      { table: 'FM Metal', pos: 40, cut: 6000, env: 0.1, rate: '1/16', octaves: 2, space: 28 },
      ['future bass'],
      ['bell', 'bright'],
    ),
    arp(
      'Vowel Arp',
      { table: T.vowel, cut: 5000, rate: '1/16', octaves: 2, lfoSync: '1 Bar', sweep: 0.1 },
      ['house'],
      ['vocal', 'bouncy'],
    ),
    arp(
      'Deep Arp',
      {
        table: T.basic,
        pos: SHAPE.triangle,
        ftype: 'Low Pass 12',
        cut: 700,
        rate: '1/8',
        octaves: 1,
        space: 22,
      },
      ['deep house'],
      ['deep', 'warm'],
    ),
    arp(
      'Hyper Arp',
      { table: S, uni: 9, det: 40, cut: 3000, rate: '1/32', octaves: 3, gate: 40 },
      ['hyperpop'],
      ['frantic', 'wide'],
    ),
    arp(
      'Random Walk Arp',
      {
        table: 'Tine',
        pos: 50,
        cut: 5000,
        rate: '1/16',
        octaves: 2,
        mode: 'Random Walk',
        delay: 25,
      },
      ['lo-fi'],
      ['wandering', 'gentle'],
    ),
    arp(
      'Steps Down Arp',
      {
        table: 'Resonant Saw',
        pos: 40,
        cut: 1500,
        res: 30,
        rate: '1/16 Triplet',
        octaves: 3,
        mode: 'Down and Up',
      },
      ['psytrance'],
      ['rolling', 'resonant'],
    ),
    arp(
      'Gated Pad Arp',
      {
        table: S,
        uni: 5,
        ftype: 'Low Pass 12',
        cut: 2200,
        a: 5,
        d: 400,
        s: 60,
        rate: '1/16',
        octaves: 1,
        mode: 'Chord',
        gate: 45,
      },
      ['trance'],
      ['gated', 'pulsing'],
    ),
    arp(
      'Kalimba Arp',
      {
        table: 'Tine',
        pos: 80,
        ftype: 'Low Pass 12',
        cut: 5000,
        rate: '1/8',
        octaves: 2,
        mode: 'Up and Down',
        space: 22,
      },
      ['afrobeats'],
      ['gentle', 'thumb piano'],
    ),
    arp(
      'Diverging Sync Arp',
      { table: T.sync, pos: 30, cut: 3000, rate: '1/16', octaves: 2, mode: 'Diverge' },
      ['electro'],
      ['synced', 'diverging'],
    ),
    arp(
      'Lo-Fi Arp',
      {
        table: 'Bit Steps',
        pos: 30,
        ftype: 'Low Pass 12',
        cut: 1600,
        rate: '1/8',
        octaves: 2,
        mode: 'Up',
      },
      ['lo-fi'],
      ['crunchy', 'mellow'],
    ),
    arp(
      'Pedal High Arp',
      { table: 'Hollow Square', pos: 60, cut: 2500, rate: '1/16', octaves: 2, mode: 'Pedal High' },
      ['minimal'],
      ['pinging', 'hypnotic'],
    ),
    arp(
      'Comb Ripple Arp',
      {
        table: 'Comb Sweep',
        pos: 30,
        cut: 4000,
        rate: '1/16',
        octaves: 2,
        lfoSync: '2 Bars',
        sweep: 0.15,
      },
      ['idm'],
      ['phasing', 'rippling'],
    ),
    arp(
      'Octave Jump Arp',
      { table: S, uni: 2, cut: 1600, rate: '1/8', octaves: 4, mode: 'Up', order: 'Up and Down' },
      ['eurodance'],
      ['jumping', 'bright'],
    ),
    // Chords from one key
    chord(
      'Minor Chord Pad',
      'Chord',
      { chord: 'minor', table: S, uni: 3, cut: 2500, a: 200, d: 800, s: 80, r: 900, env: 0.1 },
      ['cinematic'],
      ['minor', 'emotional'],
    ),
    chord(
      'Major Chord Pad',
      'Chord',
      { chord: 'major', table: S, uni: 3, cut: 2800, a: 200, d: 800, s: 80, r: 900, env: 0.1 },
      ['pop'],
      ['major', 'bright'],
    ),
    chord(
      'Seventh Chord Keys',
      'Chord',
      {
        chord: 'minor7',
        table: 'Tine',
        pos: 40,
        ftype: 'Low Pass 12',
        cut: 4000,
        d: 1500,
        s: 30,
        r: 500,
        env: 0.15,
      },
      ['neo soul'],
      ['jazzy', 'warm'],
    ),
    chord(
      'Major Seven Glow',
      'Chord',
      {
        chord: 'major7',
        table: 'Harmonic Ladder',
        pos: 50,
        cut: 3500,
        a: 100,
        d: 1000,
        s: 70,
        r: 800,
        env: 0.1,
      },
      ['lo-fi'],
      ['dreamy', 'lush'],
    ),
    chord(
      'Sus Chord',
      'Chord',
      { chord: 'sus2', table: S, uni: 5, cut: 3000, a: 50, d: 900, s: 60, r: 700 },
      ['progressive house'],
      ['open', 'airy'],
    ),
    chord(
      'Fourth Chord',
      'Chord',
      { chord: 'sus4', table: T.square, cut: 2000, d: 700, s: 50, r: 500 },
      ['deep house'],
      ['hollow', 'modal'],
    ),
    chord(
      'Power Chord Synth',
      'Chord',
      {
        chord: 'fifth',
        table: S,
        warp: 'Pedal Drive',
        warpAmt: 45,
        cut: 4000,
        d: 1000,
        s: 80,
        r: 400,
      },
      ['rock', 'synthwave'],
      ['powerful', 'driven'],
    ),
    chord(
      'Minor Nine Chord',
      'Chord',
      {
        chord: 'minor9',
        table: 'Choir Vowels',
        pos: 30,
        cut: 3000,
        a: 150,
        d: 1000,
        s: 70,
        r: 900,
      },
      ['r&b'],
      ['lush', 'soulful'],
    ),
    chord(
      'Diminished Tension',
      'Chord',
      { chord: 'dim', table: S, cut: 1500, a: 300, d: 1200, s: 70, r: 1200, space: 30 },
      ['horror', 'cinematic'],
      ['tense', 'dark'],
    ),
    chord(
      'Add Nine Shimmer',
      'Chord',
      {
        chord: 'add9',
        table: 'Glass Partials',
        pos: 60,
        cut: 6000,
        d: 1200,
        s: 60,
        r: 1000,
        space: 30,
      },
      ['future bass'],
      ['shimmering', 'bright'],
    ),
    chord(
      'Future Chords',
      'Chord',
      {
        chord: 'major7',
        table: S,
        uni: 7,
        det: 35,
        cut: 1500,
        env: 0.4,
        envD: 400,
        d: 900,
        s: 40,
        r: 400,
      },
      ['future bass'],
      ['wide', 'pumping'],
    ),
    chord(
      'Organ Chord',
      'Chord',
      { chord: 'minor7', table: 'Drawbars', pos: 70, cut: 6000, d: 300, s: 100, r: 100, env: 0 },
      ['house', 'gospel'],
      ['churchy', 'full'],
    ),
    // Stabs
    chord(
      'Rave Stab',
      'Stab',
      { chord: 'minor', table: S, uni: 5, det: 30, cut: 1800, env: 0.4, envD: 180, d: 250 },
      ['rave', 'breakbeat'],
      ['raw', 'stabby'],
    ),
    chord(
      'House Organ Stab',
      'Stab',
      { chord: 'minor7', table: 'Drawbars', pos: 60, cut: 5000, env: 0.15, d: 300 },
      ['house'],
      ['classic', 'stabby'],
    ),
    chord(
      'Dub Chord Stab',
      'Stab',
      {
        chord: 'minor7',
        table: S,
        ftype: 'Low Pass 12',
        cut: 800,
        env: 0.3,
        d: 220,
        delay: 35,
        space: 25,
      },
      ['dub techno'],
      ['echoing', 'deep'],
    ),
    chord(
      'Trance Stab',
      'Stab',
      { chord: 'fifth', table: S, uni: 7, det: 35, cut: 2500, env: 0.35, d: 300, space: 22 },
      ['trance'],
      ['big', 'bright'],
    ),
    chord(
      'Brass Hit Stab',
      'Stab',
      { chord: 'major', table: 'Brass Bloom', pos: 60, cut: 2500, env: 0.3, d: 350 },
      ['funk', 'hip-hop'],
      ['brassy', 'punchy'],
    ),
    chord(
      'Orchestra Hit',
      'Stab',
      {
        chord: 'fifth',
        table: S,
        uni: 6,
        det: 25,
        ftype: 'Low Pass 12',
        cut: 3500,
        d: 600,
        s: 0,
        space: 30,
        env: 0.2,
      },
      ['hip-hop', 'freestyle'],
      ['dramatic', 'huge'],
    ),
    chord(
      'Garage Stab',
      'Stab',
      { chord: 'minor9', table: 'Hollow Square', pos: 50, cut: 2000, env: 0.3, d: 200 },
      ['uk garage'],
      ['bouncy', 'hollow'],
    ),
    chord(
      'Pluck Chord Stab',
      'Stab',
      { chord: 'major7', table: 'Pluck Comb', pos: 50, cut: 3000, env: 0.25, d: 400, delay: 20 },
      ['tropical house'],
      ['plucky', 'bright'],
    ),
    chord(
      'Detroit Stab',
      'Stab',
      {
        chord: 'minor7',
        table: T.square,
        ftype: 'Low Pass 24',
        cut: 700,
        res: 30,
        env: 0.4,
        d: 250,
        space: 20,
      },
      ['detroit techno'],
      ['soulful', 'resonant'],
    ),
    chord(
      'Hoover Stab',
      'Stab',
      { chord: 'minor', table: T.pulse, pos: 30, uni: 6, det: 45, cut: 3000, env: 0.2, d: 500 },
      ['hardcore', 'rave'],
      ['hoover', 'huge'],
    ),
    chord(
      'Glass Stab',
      'Stab',
      { chord: 'sus2', table: 'Glass Partials', pos: 70, cut: 6000, env: 0.15, d: 400, space: 25 },
      ['future garage'],
      ['glassy', 'clean'],
    ),
    chord(
      'Detuned Stab',
      'Stab',
      {
        chord: 'minor',
        table: S,
        uni: 4,
        det: 50,
        cut: 1500,
        env: 0.35,
        d: 260,
        warp: 'Soft Clip',
        warpAmt: 25,
      },
      ['dubstep'],
      ['detuned', 'dirty'],
    ),
    chord(
      'Chord Pluck Stab',
      'Stab',
      { chord: 'add9', table: 'Tine', pos: 60, cut: 5000, env: 0.15, d: 500 },
      ['lo-fi'],
      ['soft', 'jazzy'],
    ),
    chord(
      'Rubber Stab',
      'Stab',
      {
        chord: 'minor',
        table: T.square,
        ftype: 'Ladder Low 24',
        cut: 500,
        res: 45,
        env: 0.45,
        envD: 150,
        d: 220,
      },
      ['electro'],
      ['rubbery', 'snappy'],
    ),
    chord(
      'Vowel Stab',
      'Stab',
      { chord: 'minor7', table: T.vowel, pos: 40, cut: 4000, env: 0.2, d: 280 },
      ['house'],
      ['vocal', 'stabby'],
    ),
  ];
}

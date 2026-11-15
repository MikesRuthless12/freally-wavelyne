/**
 * ⛔ **Wavelyne Pitch Delay's factory library** — its primary reference's count, 201 (the
 * register's `crystallizer` row, counted from the maker's own archive; the granular reference,
 * `portal`, is secondary and its 250 a floor).
 *
 * Composed for the jobs a pitch delay has on a voice, a guitar or a synth line, on both of its
 * engines:
 *
 * - **Splice** (the reverse-and-pitch echo): each interval a producer reaches for (an octave or
 *   two either way, a fifth, a fourth, a twelfth, a detuned double) put to three feels — a
 *   forward echo on the grid, a reversed slice, a long spiral whose every repeat climbs or falls
 *   again — then the backwards swells, the spirals, the short metallic splices, the stereo
 *   doublers, the ducked echoes and the slots (a reverb, a phaser, a crusher) after the splice.
 * - **Grains** (the cloud): grains held to a scale or a chord with a random pitch that stays in
 *   it, shimmering octaves, frozen stretches retriggered on the grid, reversed clouds, sparse
 *   glitches and textures, each set apart by its density, size, spray and slots.
 *
 * Rendered through the vocal phrase (the sung line in its small room), where an echo's pitch and
 * its tail are heard between the phrases. Every preset sets its own engine, so loading one never
 * inherits the last one's.
 *
 * ⚠ The output is the wet path's own level and the mix a crossfade, so the level match solves for
 * the wet trim that brings the whole within 2.7 LU of the dry (the gate's own measure, so exact) (`crossfaded` in the generator):
 * the dry's share is known from the mix, the rest of the measured power is the wet's. A cloud
 * whose grains sit far under the voice takes a large trim, so it is heard over the dry rather
 * than under it.
 *
 * ⚠ Choice controls are set by their index. Engine: Grains 0, Splice 1. Sync, Splice Sync:
 * Free 0, 1/16 1, 1/8T 2, 1/8 3, 1/4T 4, 1/4 5, 1/2 6, 1 bar 7. Retrigger: Off 0, then the same.
 * Feedback Mode: Each Side 0, Blended 1, Crossed 2. Gate Target: Output 0, Feedback 1, Both 2.
 * Scale: Chromatic 0, Major 1, Minor 2, Major Pentatonic 3, Minor Pentatonic 4, Octaves 5,
 * Fifths 6, Major Triad 7, Minor Triad 8. Effect: Off 0, Bit Reducer 1, Chorus 2, Distortion 3,
 * Filter 4, Phaser 5, Reverb 6, Stereo Delay 7.
 */

import { knob, row, without } from './row.mjs';

const PITCH = knob('Pitch', 'pitch');
const SPLICE = knob('Splice', 'splice');
const FEEDBACK = knob('Recycle', 'feedback');
const MIX = knob('Mix', 'mix');
const REVERSE = knob('Reverse', 'reverse');
const TIME = knob('Delay', 'time');
const DENSITY = knob('Density', 'density');
const SIZE = knob('Grain Size', 'grain_size');
const SPRAY = knob('Pitch Spray', 'pitch_spray');
const DETUNE = knob('Detune', 'pitch_offset');
const TONE = knob('Tone', 'filter');
const DUCK = knob('Duck', 'gate_duck');
const STRETCH = knob('Stretch', 'stretch');
const SLOT = knob('Slot Mix', 'effect1_mix');

/** The splice engine with its own defaults made explicit: every preset says what it is. */
const splice = (set) => ({ engine: 1, ...set });
/**
 * The grain engine, its input 6 dB hotter: a cloud of windowed grains sits well under the voice it
 * is read from, so it is driven in harder to be heard over the dry rather than under it.
 */
const grains = (set) => ({ engine: 0, input: 6, ...set });

/** ⛔ The intervals, each with its words and its genres. */
const INTERVALS = [
  { pitch: -24, word: 'Two Down', genre: ['cinematic', 'ambient'], character: 'deep' },
  { pitch: -12, word: 'Octave Down', genre: ['hip hop', 'trap'], character: 'dark' },
  { pitch: -7, word: 'Fifth Down', genre: ['indie', 'ambient'], character: 'moody' },
  { pitch: -5, word: 'Fourth Down', genre: ['alternative', 'downtempo'], character: 'hollow' },
  { pitch: 5, word: 'Fourth Up', genre: ['pop', 'indie'], character: 'open' },
  { pitch: 7, word: 'Fifth Up', genre: ['edm', 'pop'], character: 'bright' },
  { pitch: 12, word: 'Octave Up', genre: ['pop', 'future bass'], character: 'sparkling' },
  { pitch: 19, word: 'Twelfth Up', genre: ['ambient', 'dream pop'], character: 'glassy' },
  { pitch: 24, word: 'Two Up', genre: ['ambient', 'experimental'], character: 'shimmering' },
  {
    pitch: 0,
    word: 'Detuned',
    genre: ['pop', 'r&b'],
    character: 'thick',
    extra: { pitch_offset: 18 },
  },
];

/** ⛔ The three feels every interval is put to. */
const FEELS = [
  {
    word: 'Echo',
    kind: 'pitch echo',
    macros: [PITCH, FEEDBACK, MIX],
    set: (k) =>
      splice({
        splice_sync: 3,
        sync: [5, 3, 4][k % 3],
        splice_fade: 20,
        feedback: 30,
        filter: 9000,
        low_cut: 150,
        mix: 35,
      }),
  },
  {
    word: 'Reverse',
    kind: 'reverse',
    macros: [PITCH, SPLICE, MIX],
    set: (k) =>
      splice({
        splice_sync: [5, 6, 5][k % 3],
        sync: 0,
        time: 30,
        reverse: 100,
        splice_fade: 60,
        feedback: 35,
        filter: 7000,
        low_cut: 200,
        mix: 40,
      }),
  },
  {
    word: 'Spiral',
    kind: 'spiral',
    macros: [PITCH, FEEDBACK, MIX],
    set: (k) =>
      splice({
        splice: [380, 450, 320][k % 3],
        time: [120, 200, 90][k % 3],
        splice_fade: 40,
        feedback: 62,
        feedback_mode: 1,
        filter: 6000,
        low_cut: 250,
        mix: 38,
      }),
  },
];

function intervals() {
  return INTERVALS.flatMap((interval, k) =>
    FEELS.map((feel) =>
      row(
        `${interval.word} ${feel.word}`,
        [feel.kind, 'vocal'],
        interval.genre,
        interval.character,
        interval.pitch === 0 ? [DETUNE, ...feel.macros.slice(1)] : feel.macros,
        { ...feel.set(k), pitch: interval.pitch, ...(interval.extra ?? {}) },
      ),
    ),
  );
}

// ── Backwards: reversed slices, the swell before every word ─────────────────────────────────
const BACKWARDS = [
  ['Backwards Sixteenths', 1, 0, 25, 4000, ['glitch hop', 'edm'], 'stuttering'],
  ['Backwards Eighths', 3, 0, 30, 6000, ['pop', 'edm'], 'rhythmic'],
  ['Backwards Triplets', 2, 0, 30, 6500, ['trap', 'hip hop'], 'rolling'],
  ['Backwards Quarters', 5, 0, 45, 8000, ['indie', 'pop'], 'swelling'],
  ['Backwards Halves', 6, 0, 50, 7000, ['ambient', 'post rock'], 'swelling'],
  ['Backwards Bar', 7, 0, 55, 5500, ['ambient', 'cinematic'], 'dreamy'],
  ['Backwards Wash', 7, 0, 75, 4000, ['ambient', 'shoegaze'], 'washy'],
  ['Backwards Dotted Trail', 5, 6, 50, 9000, ['pop', 'synthpop'], 'trailing'],
  ['Backwards Ghost Halo', 6, 7, 40, 12000, ['r&b', 'pop'], 'ghostly'],
  ['Backwards Dark Bloom', 6, 0, 60, 2500, ['downtempo', 'trip hop'], 'dark'],
  ['Backwards Air Bloom', 5, 0, 45, 16000, ['dream pop', 'indie'], 'airy'],
  ['Backwards Down Octave Bar', 7, 0, 50, 5000, ['cinematic', 'trailer'], 'ominous'],
].map(([name, spliceSync, sync, feedback, filter, genre, character]) =>
  row(name, ['reverse', 'vocal'], genre, character, [SPLICE, FEEDBACK, MIX], {
    ...splice({
      splice_sync: spliceSync,
      sync,
      time: sync === 0 ? 20 : 300,
      reverse: 100,
      splice_fade: [30, 60, 120][spliceSync % 3],
      feedback,
      filter,
      low_cut: 180,
      mix: 42,
    }),
    ...(name.includes('Down Octave') ? { pitch: -12 } : {}),
    ...(name.includes('Halo') ? { pitch: 12 } : {}),
  }),
);

// ── Spirals: every repeat shifted again ─────────────────────────────────────────────────────
const SPIRALS = [
  ['Climbing Semitones', 1, 70, 420, ['experimental', 'idm'], 'climbing'],
  ['Falling Semitones', -1, 70, 420, ['experimental', 'idm'], 'falling'],
  ['Climbing Whole Tones', 2, 66, 360, ['cinematic', 'sound design'], 'rising'],
  ['Falling Whole Tones', -2, 66, 360, ['cinematic', 'sound design'], 'sinking'],
  ['Climbing Thirds', 4, 60, 300, ['ambient', 'experimental'], 'cascading'],
  ['Falling Minor Thirds', -3, 62, 300, ['dark ambient', 'experimental'], 'tumbling'],
  ['Endless Fifths Up', 7, 58, 500, ['ambient', 'post rock'], 'soaring'],
  ['Endless Fourths Down', -5, 58, 500, ['drone', 'ambient'], 'descending'],
  ['Octave Ladder Up', 12, 55, 600, ['ambient', 'cinematic'], 'heavenly'],
  ['Octave Ladder Down', -12, 55, 600, ['drone', 'cinematic'], 'subterranean'],
  ['Microtone Drift Up', 0.3, 75, 260, ['psychedelic', 'experimental'], 'woozy'],
  ['Microtone Drift Down', -0.3, 75, 260, ['psychedelic', 'experimental'], 'seasick'],
].map(([name, pitch, feedback, spliceMs, genre, character]) =>
  row(name, ['spiral', 'fx'], genre, character, [PITCH, FEEDBACK, TONE], {
    ...splice({
      splice: spliceMs,
      time: Math.round(spliceMs / 3),
      splice_fade: 30,
      feedback,
      feedback_mode: 0,
      filter: pitch > 0 ? 7000 : 11000,
      low_cut: pitch > 0 ? 300 : 120,
      mix: 40,
    }),
    pitch,
  }),
);

// ── Short splices: the slice under 30 ms turns to a tone ────────────────────────────────────
const METALLIC = [
  ['Robot Tin', 8, 0, 20, ['electro', 'hip hop'], 'robotic'],
  ['Robot Octave Tin', 8, 12, 20, ['electro', 'idm'], 'robotic'],
  ['Comb Grit Voice', 4, 0, 35, ['industrial', 'experimental'], 'metallic'],
  ['Buzzing Splice', 3, -12, 30, ['industrial', 'techno'], 'buzzing'],
  ['Ring Splice Fifth', 12, 7, 25, ['idm', 'glitch'], 'ringing'],
  ['Short Splice Chorus', 25, 0, 15, ['pop', 'synthpop'], 'chorused'],
  ['Short Splice Octave Chorus', 22, 12, 15, ['dream pop', 'pop'], 'shimmering'],
  ['Granite Splice', 6, -5, 40, ['industrial', 'noise'], 'harsh'],
  ['Phone Splice', 15, 0, 25, ['lo-fi', 'hip hop'], 'thin'],
  ['Alien Transmission', 5, 19, 45, ['sci-fi', 'sound design'], 'alien'],
].map(([name, spliceMs, pitch, feedback, genre, character]) =>
  row(name, ['metallic', 'fx'], genre, character, [SPLICE, PITCH, MIX], {
    ...splice({
      splice: spliceMs,
      splice_fade: 2,
      time: 10,
      feedback,
      filter: name.startsWith('Phone') ? 3500 : 12000,
      low_cut: name.startsWith('Phone') ? 600 : 80,
      mix: 45,
    }),
    pitch,
  }),
);

// ── Stereo: the two sides at their own pitch, splice and delay ──────────────────────────────
const STEREO = [
  ['Wide Double Tight', 8, 0, 0, 0, 120, 25],
  ['Wide Double Loose', 22, 10, 15, 0, 220, 30],
  ['Wide Double Octaves', 12, 0, 0, 1, 300, 35],
  ['Spread Fifths', 7, 0, 25, 0, 375, 35],
  ['Ping Pong Octave Up', 12, 0, 0, 2, 250, 30],
  ['Ping Pong Octave Down', -12, 0, 0, 2, 250, 30],
  ['Ping Pong Reverse', 0, 0, 50, 2, 375, 30],
  ['Crossed Fifths Spiral', 7, 0, 50, 2, 300, 55],
  ['Stereo Splice Shuffle', 0, 35, 40, 0, 180, 35],
  ['Wide Detune Wash', 0, 0, 30, 1, 500, 50],
  ['Wide Fourths Shimmer', 5, 0, 20, 1, 400, 45],
  ['Split Octave Spread', 0, 0, 0, 0, 320, 25],
].map(([name, pitch, spliceOffset, delayOffset, mode, spliceMs, feedback], k) =>
  row(
    name,
    ['stereo', 'vocal'],
    [
      ['pop', 'r&b'],
      ['indie', 'alternative'],
      ['edm', 'house'],
    ][k % 3],
    ['wide', 'spacious', 'bouncing'][k % 3],
    [DETUNE, FEEDBACK, MIX],
    {
      ...splice({
        splice: spliceMs,
        time: Math.round(spliceMs / 2),
        splice_offset: spliceOffset,
        delay_offset: delayOffset,
        feedback_mode: mode,
        feedback,
        pitch_offset: name.startsWith('Split Octave')
          ? 1200
          : name.includes('Detune')
            ? 25
            : name.startsWith('Wide Double')
              ? [10, 16, 6][k % 3]
              : 0,
        reverse: name.includes('Reverse') ? 100 : 0,
        filter: 10000,
        low_cut: 150,
        mix: 38,
      }),
      pitch,
    },
  ),
);

// ── Ducked: the echoes wait for the voice to stop ───────────────────────────────────────────
const DUCKED = [
  ['Ducked Octave Up Echo', 12, 0, -70, 0, -30],
  ['Ducked Octave Down Echo', -12, 0, -70, 0, -30],
  ['Ducked Reverse Halo', 0, 100, -80, 0, -28],
  ['Ducked Fifth Trail', 7, 0, -60, 2, -32],
  ['Gated Splice Chop', 0, 0, 80, 0, -26],
  ['Gated Octave Sparks', 12, 0, 70, 0, -24],
  ['Ducked Spiral Tail', 5, 0, -75, 1, -30],
  ['Gated Reverse Pulses', -5, 100, 65, 0, -26],
].map(([name, pitch, reverse, duck, target, threshold], k) =>
  row(
    name,
    [duck < 0 ? 'ducked' : 'gated', 'vocal'],
    [
      ['pop', 'r&b'],
      ['hip hop', 'trap'],
      ['indie', 'pop'],
    ][k % 3],
    duck < 0 ? 'clean' : 'chopped',
    [DUCK, PITCH, MIX],
    {
      ...splice({
        splice_sync: 5,
        sync: 3,
        reverse,
        feedback: name.includes('Spiral') ? 60 : 40,
        gate_duck: duck,
        gate_target: target,
        threshold,
        gate_attack: 15,
        gate_release: 250,
        filter: 9000,
        low_cut: 180,
        input: 6,
        mix: 28,
      }),
      pitch,
    },
  ),
);

// ── Slots: Wavelyne's own devices after the splice ─────────────────────────────────────────
const SLOTTED = [
  ['Reverse Into Hall', 0, 100, 6, 60, 0, 0],
  ['Octave Up Into Hall', 12, 0, 6, 70, 0, 0],
  ['Fifth Up Phased', 7, 0, 5, 80, 0, 0],
  ['Octave Down Distorted', -12, 0, 3, 50, 0, 0],
  ['Crushed Reverse Echo', 0, 100, 1, 70, 0, 0],
  ['Chorused Octave Double', 12, 0, 2, 80, 0, 0],
  ['Filtered Reverse Pulse', 0, 100, 4, 90, 0, 0],
  ['Fourth Up Stereo Delay', 5, 0, 7, 60, 0, 0],
  ['Squashed Octave Splash', 12, 0, 6, 50, 1, 60],
  ['Glitched Reverse Room', -5, 100, 1, 60, 6, 50],
  ['Phased Spiral', 3, 0, 5, 70, 7, 40],
  ['Dirty Octave Down Tail', -12, 0, 3, 60, 6, 40],
  ['Chorus Reverse Haze', 0, 100, 2, 70, 6, 60],
  ['Compressed Fifth Bloom', 7, 0, 6, 60, 0, 0],
  ['Crushed Octave Sparkle', 12, 0, 1, 50, 2, 50],
].map(([name, pitch, reverse, effect1, mix1, effect2, mix2], k) =>
  row(
    name,
    ['slots', 'vocal'],
    [
      ['pop', 'edm'],
      ['ambient', 'cinematic'],
      ['hip hop', 'lo-fi'],
    ][k % 3],
    ['lush', 'glitchy', 'saturated'][k % 3],
    [PITCH, SLOT, MIX],
    {
      ...splice({
        splice_sync: [5, 3, 6][k % 3],
        sync: [3, 5, 0][k % 3],
        time: 250,
        reverse,
        feedback: name.includes('Spiral') ? 60 : 35,
        effect1,
        effect1_mix: mix1,
        effect2,
        effect2_mix: mix2,
        compressor: name.startsWith('Squashed') || name.startsWith('Compressed') ? 70 : 0,
        filter: 10000,
        low_cut: 160,
        mix: 32,
      }),
      pitch,
    },
  ),
);

// ── Grains: held to a scale, a chord or an interval ─────────────────────────────────────────
const SCALES = [
  { scale: 1, word: 'Major', genre: ['pop', 'ambient'], character: 'happy' },
  { scale: 2, word: 'Minor', genre: ['cinematic', 'ambient'], character: 'melancholic' },
  { scale: 3, word: 'Pentatonic', genre: ['world', 'ambient'], character: 'floating' },
  { scale: 4, word: 'Minor Pentatonic', genre: ['hip hop', 'neo-soul'], character: 'soulful' },
  { scale: 5, word: 'Octaves', genre: ['edm', 'ambient'], character: 'pure' },
  { scale: 6, word: 'Fifths', genre: ['cinematic', 'drone'], character: 'open' },
  { scale: 7, word: 'Major Chord', genre: ['pop', 'future bass'], character: 'bright' },
  { scale: 8, word: 'Minor Chord', genre: ['trap', 'cinematic'], character: 'dark' },
];
/** The cloud each scale is put to: a scatter, a sparse sparkle and a dense swarm. */
const CLOUDS = [
  { word: 'Scatter', spray: 12, density: 10, size: 120, feedback: 25, mix: 40 },
  { word: 'Sparkle', spray: 24, density: 4, size: 60, feedback: 15, mix: 30, pitch: 12 },
  { word: 'Swarm', spray: 7, density: 30, size: 200, feedback: 45, mix: 30 },
];

function scaled() {
  return SCALES.flatMap((s, k) =>
    CLOUDS.map((c, j) =>
      row(`${s.word} ${c.word}`, ['grains', 'scale'], s.genre, s.character, [SPRAY, DENSITY, MIX], {
        ...grains({
          scale: s.scale,
          pitch_spray: c.spray,
          density: c.density,
          grain_size: c.size,
          spray: 40 + 20 * ((k + j) % 3),
          feedback: c.feedback,
          time: [180, 250, 330][(k + j) % 3],
          pan_width: 70,
          filter: 11000,
          mix: c.mix,
        }),
        pitch: c.pitch ?? 0,
      }),
    ),
  );
}

const SHIMMER = [
  ['Grain Shimmer Octave', 12, 20, 160, 55, 6, 60],
  ['Grain Shimmer Twelfth', 19, 18, 180, 55, 6, 60],
  ['Grain Shimmer Two Octaves', 24, 14, 140, 50, 6, 70],
  ['Grain Shimmer Fifth', 7, 22, 200, 50, 6, 50],
  ['Grain Glass Octave', 12, 40, 50, 30, 2, 60],
  ['Grain Choir Octave Down', -12, 25, 220, 45, 6, 50],
  ['Grain Halo Fourth', 5, 18, 240, 55, 2, 50],
  ['Grain Angel Dust', 24, 60, 25, 20, 7, 40],
  ['Grain Shimmer Wash', 12, 30, 300, 70, 6, 80],
  ['Grain Shimmer Phased', 12, 20, 160, 50, 5, 70],
].map(([name, pitch, density, size, feedback, effect1, mix1], k) =>
  row(
    name,
    ['shimmer', 'grains'],
    [
      ['ambient', 'cinematic'],
      ['dream pop', 'shoegaze'],
      ['worship', 'ambient'],
    ][k % 3],
    ['heavenly', 'shimmering', 'ethereal'][k % 3],
    [PITCH, FEEDBACK, MIX],
    {
      ...grains({
        density,
        grain_size: size,
        spray: 80,
        spread: 12,
        feedback,
        time: 300,
        pan_width: 85,
        effect1,
        effect1_mix: mix1,
        filter: 12000,
        low_cut: 250,
        mix: 32,
      }),
      pitch,
    },
  ),
);

const STRETCHED = [
  ['Slow Grain Smear', 2, 0, 0, 80],
  ['Slower Grain Smear', 4, 0, 0, 120],
  ['Frozen Grain Pad', 8, 0, 0, 250],
  ['Stretched Quarter Repeats', 4, 5, 0, 150],
  ['Stretched Half Repeats', 4, 6, 0, 200],
  ['Stretched Bar Repeats', 8, 7, 0, 260],
  ['Stretched Eighth Stutter', 2, 3, 0, 60],
  ['Stretched Triplet Stutter', 3, 2, 0, 70],
  ['Stretched Octave Freeze', 8, 0, 12, 220],
  ['Stretched Octave Down Freeze', 8, 0, -12, 220],
  ['Stretched Dotted Glide', 3, 4, 7, 140],
  ['Stretched Sixteenth Glitch', 2, 1, 0, 40],
].map(([name, stretch, retrigger, pitch, size], k) =>
  row(
    name,
    ['stretch', 'grains'],
    [
      ['ambient', 'experimental'],
      ['glitch', 'idm'],
      ['cinematic', 'drone'],
    ][k % 3],
    ['smeared', 'frozen', 'stuttering'][k % 3],
    [STRETCH, SIZE, MIX],
    {
      ...grains({
        stretch,
        retrigger,
        grain_size: size,
        density: 16,
        size_lock: 0,
        spray: 15,
        feedback: 20,
        time: 120,
        pan_width: 60,
        filter: 12000,
        mix: 45,
      }),
      pitch,
    },
  ),
);

const REVERSED_CLOUDS = [
  ['Reverse Grain Cloud', 100, 12, 150, 0],
  ['Half Reverse Grain Cloud', 50, 14, 120, 0],
  ['Reverse Grain Octave', 100, 10, 180, 12],
  ['Reverse Grain Low', 100, 10, 250, -12],
  ['Reverse Grain Dust', 80, 40, 30, 0],
  ['Reverse Grain Fifths', 100, 12, 160, 7],
  ['Reverse Grain Swell', 100, 6, 400, 0],
  ['Reverse Grain Shiver', 70, 50, 20, 5],
].map(([name, reverse, density, size, pitch], k) =>
  row(
    name,
    ['reverse', 'grains'],
    [
      ['ambient', 'cinematic'],
      ['idm', 'glitch'],
      ['dream pop', 'indie'],
    ][k % 3],
    ['backwards', 'swirling', 'ghostly'][k % 3],
    [REVERSE, DENSITY, MIX],
    {
      ...grains({
        reverse,
        density,
        grain_size: size,
        spray: 60,
        feedback: 30,
        time: 220,
        pan_width: 75,
        filter: 10000,
        mix: 42,
      }),
      pitch,
    },
  ),
);

const SPARSE = [
  ['Grain Blips', 1.5, 30, 1, 0, 0, 0],
  ['Grain Blips Octave', 1.5, 30, 1, 12, 0, 0],
  ['Grain Pairs', 3, 50, 2, 0, 80, 0],
  ['Grain Triples', 2, 40, 3, 0, 60, 0],
  ['Grain Flock', 4, 45, 6, 0, 0, 1],
  ['Grain Quarter Ticks', 2, 25, 1, 0, 0, 0],
  ['Grain Eighth Ticks', 4, 25, 1, 7, 0, 0],
  ['Grain Rain', 8, 15, 4, 0, 0, 1],
  ['Grain Chirps', 6, 12, 2, 19, 30, 0],
  ['Grain Crickets', 12, 8, 3, 24, 20, 1],
  ['Grain Pebbles', 3, 35, 2, -12, 50, 0],
  ['Grain Morse', 5, 18, 1, 12, 0, 0],
].map(([name, density, size, count, pitch, offset, lock], k) =>
  row(
    name,
    ['sparse', 'grains'],
    [
      ['glitch', 'idm'],
      ['experimental', 'electronica'],
      ['hip hop', 'lo-fi'],
    ][k % 3],
    ['glitchy', 'sparse', 'playful'][k % 3],
    [DENSITY, SIZE, MIX],
    {
      ...grains({
        density,
        grain_size: size,
        grain_count: count,
        grain_offset: offset,
        offset_lock: lock,
        grain_shape: 20,
        spray: 150,
        feedback: 10,
        time: name.includes('Quarter') ? 500 : name.includes('Eighth') ? 250 : 150,
        pan_width: 90,
        filter: 14000,
        mix: 30,
      }),
      pitch,
    },
  ),
);

const TEXTURES = [
  ['Grain Fog', 30, 300, 400, 30, 100],
  ['Grain Velvet', 20, 250, 200, 15, 80],
  ['Grain Sand', 60, 25, 300, 40, 100],
  ['Grain Smoke', 25, 400, 500, 50, 90],
  ['Grain Silk', 18, 180, 120, 8, 60],
  ['Grain Static Field', 70, 15, 450, 60, 100],
  ['Grain Wide Haze', 22, 220, 350, 25, 100],
  ['Grain Narrow Haze', 22, 220, 350, 25, 10],
  ['Grain Soft Bed', 14, 320, 150, 10, 70],
  ['Grain Detuned Cloud', 16, 200, 100, 45, 85],
].map(([name, density, size, spray, spread, width], k) =>
  row(
    name,
    ['texture', 'grains'],
    [
      ['ambient', 'drone'],
      ['cinematic', 'soundtrack'],
      ['downtempo', 'chillout'],
    ][k % 3],
    ['soft', 'textured', 'diffuse'][k % 3],
    [DENSITY, SIZE, MIX],
    grains({
      density,
      grain_size: size,
      spray,
      spread,
      pan_width: width,
      grain_shape: 80,
      feedback: 35,
      time: 260,
      filter: name.includes('Sand') || name.includes('Static') ? 16000 : 8000,
      mix: 30,
    }),
  ),
);

const GRAIN_SLOTS = [
  ['Grain Crusher', 1, 0, 0, 12, 100],
  ['Grain Chorus Cloud', 2, 0, 0, 14, 160],
  ['Grain Fuzz', 3, 0, 0, 10, 120],
  ['Grain Filter Sweep', 4, 0, 0, 12, 140],
  ['Grain Phaser Cloud', 5, 0, 0, 14, 150],
  ['Grain Into Hall', 6, 0, 0, 12, 180],
  ['Grain Stereo Echoes', 7, 0, 0, 10, 120],
  ['Grain Crushed Hall', 1, 6, 0, 12, 140],
  ['Grain Fuzz Phaser', 3, 5, 0, 10, 110],
  ['Grain Compressed Bloom', 6, 0, 80, 16, 200],
  ['Grain Squashed Crush', 1, 0, 80, 20, 60],
  ['Grain Chorus Hall', 2, 6, 0, 12, 200],
  ['Grain Echo Phaser', 7, 5, 0, 10, 130],
  ['Grain Filtered Echoes', 4, 7, 0, 8, 110],
  ['Grain Grimy Cathedral', 3, 6, 40, 12, 170],
].map(([name, effect1, effect2, compressor, density, size], k) =>
  row(
    name,
    ['slots', 'grains'],
    [
      ['electronica', 'idm'],
      ['ambient', 'cinematic'],
      ['lo-fi', 'hip hop'],
    ][k % 3],
    ['processed', 'lush', 'gritty'][k % 3],
    [DENSITY, SLOT, MIX],
    grains({
      effect1,
      effect1_mix: 70,
      effect2,
      effect2_mix: effect2 ? 50 : 100,
      compressor,
      density,
      grain_size: size,
      spray: 80,
      pitch_spray: k % 2 ? 7 : 0,
      scale: k % 2 ? 6 : 0,
      feedback: 30,
      time: 240,
      pan_width: 70,
      filter: 11000,
      mix: 32,
    }),
  ),
);

// ── Written for one part each ───────────────────────────────────────────────────────────────
const WRITTEN = [
  row('Hook Octave Stack', ['pitch echo', 'vocal'], 'pop', 'polished', [PITCH, FEEDBACK, MIX], {
    ...splice({ splice_sync: 3, sync: 3, feedback: 20, filter: 12000, low_cut: 250, mix: 30 }),
    pitch: 12,
    octave: 0,
  }),
  row('Ad-Lib Octave Drop', ['pitch echo', 'vocal'], 'trap', 'dark', [PITCH, FEEDBACK, MIX], {
    ...splice({ splice_sync: 2, sync: 2, feedback: 25, filter: 5000, low_cut: 90, mix: 40 }),
    pitch: -12,
  }),
  row(
    'Guitar Reverse Bloom',
    ['reverse', 'guitar'],
    'post rock',
    'blooming',
    [SPLICE, FEEDBACK, MIX],
    splice({
      splice: 900,
      reverse: 100,
      splice_fade: 200,
      time: 40,
      feedback: 55,
      filter: 6000,
      low_cut: 120,
      mix: 45,
    }),
  ),
  row('Synth Arp Fifths', ['pitch echo', 'synth'], 'synthwave', 'retro', [PITCH, FEEDBACK, MIX], {
    ...splice({ splice_sync: 1, sync: 3, feedback: 45, feedback_mode: 2, filter: 9000, mix: 35 }),
    pitch: 7,
  }),
  row(
    'Keys Detune Halo',
    ['stereo', 'keys'],
    'neo-soul',
    'warm',
    [DETUNE, FEEDBACK, MIX],
    splice({
      splice: 180,
      time: 60,
      pitch_offset: 12,
      feedback: 25,
      filter: 6000,
      mix: 35,
    }),
  ),
  row(
    'Snare Reverse Pre-Echo',
    ['reverse', 'drums'],
    'pop',
    'sucking',
    [SPLICE, FEEDBACK, MIX],
    splice({
      splice_sync: 5,
      reverse: 100,
      splice_fade: 10,
      feedback: 20,
      filter: 8000,
      low_cut: 400,
      mix: 50,
    }),
  ),
  row('Vocal Chop Octaves', ['chop', 'vocal'], 'future bass', 'choppy', [PITCH, SPLICE, MIX], {
    ...splice({ splice_sync: 1, sync: 1, feedback: 15, splice_fade: 4, filter: 14000, mix: 45 }),
    pitch: 12,
    pitch_offset: 1200,
  }),
  row('Ambient Octave Cathedral', ['shimmer', 'pad'], 'ambient', 'vast', [PITCH, FEEDBACK, MIX], {
    ...splice({
      splice: 1400,
      splice_fade: 400,
      time: 600,
      feedback: 72,
      feedback_mode: 1,
      effect1: 6,
      effect1_mix: 80,
      filter: 7000,
      low_cut: 300,
      mix: 40,
    }),
    pitch: 12,
  }),
  row(
    'Lo-Fi Warble Echo',
    ['pitch echo', 'lo-fi'],
    'lo-fi',
    'wobbly',
    [DETUNE, FEEDBACK, MIX],
    splice({
      splice: 250,
      time: 330,
      pitch_offset: -30,
      feedback: 45,
      effect1: 1,
      effect1_mix: 40,
      filter: 4000,
      low_cut: 200,
      mix: 38,
    }),
  ),
  row('Horror Descent', ['spiral', 'fx'], 'horror', 'eerie', [PITCH, FEEDBACK, MIX], {
    ...splice({ splice: 700, time: 250, feedback: 80, reverse: 100, filter: 5000, mix: 40 }),
    pitch: -1,
  }),
  row('Bell Tower Grains', ['grains', 'fx'], 'cinematic', 'bell-like', [SPRAY, DENSITY, MIX], {
    ...grains({
      scale: 7,
      pitch_spray: 24,
      density: 5,
      grain_size: 300,
      grain_shape: 10,
      spray: 200,
      feedback: 40,
      time: 500,
      effect1: 6,
      effect1_mix: 60,
      pan_width: 90,
      filter: 9000,
      mix: 40,
    }),
    pitch: 12,
  }),
  row(
    'Choir Of One',
    ['grains', 'vocal'],
    'gospel',
    'choral',
    [SPRAY, DENSITY, MIX],
    grains({
      scale: 7,
      pitch_spray: 12,
      density: 24,
      grain_count: 4,
      grain_offset: 30,
      grain_size: 260,
      spray: 60,
      spread: 20,
      feedback: 20,
      time: 80,
      pan_width: 100,
      filter: 9000,
      mix: 30,
    }),
  ),
];

/**
 * ⛔ **Cut to the reference's count: the least distinct** — the gate heard every one of these as
 * its own preset, and the library was still over its count, so the closest pairs were taken
 * first (by the gate's own distance, `nearest` in its measure), the later of each pair going.
 * Each is named with the preset it sat closest to (`dry` where that was the device doing nothing).
 */
const LEAST_DISTINCT = [['Backwards Wash', 'Backwards Bar']];

/**
 * ⛔ **Sat lower in the crossfade** — presets whose wet the level match could not bring up to the
 * window inside its control's range (a ducked echo, sparse ticks, a dense slot chain whose tail
 * fills the phrase's own gaps and so lowers its gated loudness as it grows): each mixed at 22 %,
 * where the dry alone sits inside the window and the wet, trimmed up, is heard over it.
 */
const LOWER = new Set([
  'Ducked Octave Down Echo',
  'Dirty Octave Down Tail',
  'Grain Blips',
  'Grain Flock',
  'Grain Quarter Ticks',
  'Grain Filtered Echoes',
]);
const lower = (presets) =>
  presets.map((preset) =>
    LOWER.has(preset.name) ? { ...preset, set: { ...preset.set, mix: 22 } } : preset,
  );

const PRESETS = [
  ...intervals(),
  ...BACKWARDS,
  ...SPIRALS,
  ...METALLIC,
  ...STEREO,
  ...DUCKED,
  ...SLOTTED,
  ...scaled(),
  ...SHIMMER,
  ...STRETCHED,
  ...REVERSED_CLOUDS,
  ...SPARSE,
  ...TEXTURES,
  ...GRAIN_SLOTS,
  ...WRITTEN,
];

export default {
  device: 'pitch_delay',
  category: 'vocal',
  count: 201,
  dry: { mix: 0 },
  note: "Wavelyne Pitch Delay's factory library (TASK-653; the gate: TASK-604, crate::factory::gate). Its bar (201) is counted: see the register's crystallizer row.",
  level: { param: 'output', min: -24, max: 12, crossfade: true, window: 2.7, aim: 2.5 },
  presets: lower(without(PRESETS, LEAST_DISTINCT)),
};

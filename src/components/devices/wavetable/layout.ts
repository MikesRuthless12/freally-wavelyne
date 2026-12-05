/**
 * ⛔⛔ **WHERE EVERY CONTROL OF WAVELYNE WAVETABLE IS DRAWN** — TASK-674: the face's layout as
 * data, so a test can prove every control has a place (`layout.test.ts` against the roster's own
 * list, `controls.fixture.json`) and none is drawn twice.
 *
 * The face is laid out by how a producer works, never the reference's tabs: a rail of sections
 * down the start side — **Sources** (the three oscillators, the sub and the noise, one at a time,
 * each kind's own controls), **Shape** (the two filters and the mixer), **Motion** (envelopes,
 * LFOs, the multi-segment envelopes, random, math, trackers, the matrix, the variation),
 * **Sequence** (the arpeggiator and the clips), **Tuning** (the keyboard, the scale, the layers),
 * **Effects** (the three racks) and **Global** (voices, glide, quality, level) — with the macros
 * and the sources in a dock along the foot, in sight from every section.
 *
 * ⚠ No React here: asserted without mounting anything.
 */

/** The face's sections, in the rail's order. */
export const SECTIONS = [
  'sources',
  'shape',
  'motion',
  'sequence',
  'tuning',
  'effects',
  'global',
] as const;
export type Section = (typeof SECTIONS)[number];

/** The sources a producer opens one at a time. */
export const VOICES = ['osc1', 'osc2', 'osc3', 'sub', 'noise'] as const;
export type VoiceSource = (typeof VOICES)[number];

/** The oscillators' kinds, in their selector's order. */
export const KINDS = ['wavetable', 'sample', 'multisample', 'granular', 'spectral'] as const;
export type OscKind = (typeof KINDS)[number];

/** One group of controls: its key (its name's) and its control ids. */
export interface Block {
  readonly key: string;
  readonly ids: readonly string[];
  /** Its controls drawn large: the section's main ones. */
  readonly main?: boolean;
}

/** An oscillator's control, by its field. */
export const osc = (n: number, field: string): string => `osc${String(n)}_${field}`;

/** ⛔ An oscillator's head: on, kind, table. */
export const oscHead = (n: number): readonly string[] => [
  osc(n, 'on'),
  osc(n, 'kind'),
  osc(n, 'table'),
];

/** ⛔ The groups every oscillator has, whatever its kind. */
export const oscBlocks = (n: number): readonly Block[] => [
  {
    key: 'main',
    main: true,
    ids: ['position', 'level', 'pan', 'unison', 'detune', 'blend', 'width'].map((f) => osc(n, f)),
  },
  {
    key: 'pitch',
    ids: ['octave', 'semi', 'fine', 'coarse', 'pitch_mode', 'key_track', 'bend_track'].map((f) =>
      osc(n, f),
    ),
  },
  { key: 'warp1', ids: ['warp1', 'warp1_amount', 'warp1_source'].map((f) => osc(n, f)) },
  { key: 'warp2', ids: ['warp2', 'warp2_amount', 'warp2_source'].map((f) => osc(n, f)) },
  {
    key: 'unison',
    ids: ['spread', 'stack', 'position_spread', 'warp_spread'].map((f) => osc(n, f)),
  },
  { key: 'phase', ids: ['phase', 'random_phase', 'phase_mode'].map((f) => osc(n, f)) },
  { key: 'output', ids: ['route', 'bus1', 'bus2'].map((f) => osc(n, f)) },
];

/** ⛔ A kind's own groups, for oscillator `n`. */
export const kindBlocks = (n: number, kind: OscKind): readonly Block[] => {
  const of = (fields: readonly string[]) => fields.map((f) => osc(n, f));
  switch (kind) {
    case 'sample':
      return [
        {
          key: 'region',
          main: true,
          ids: of(['sample_start', 'sample_end', 'sample_speed', 'random_start']),
        },
        {
          key: 'loop',
          ids: of([
            'loop_mode',
            'loop_start',
            'loop_end',
            'loop_crossfade',
            'loop_relative',
            'loop_link',
          ]),
        },
        {
          key: 'speed',
          ids: of(['speed_range', 'sample_reverse', 'tempo_lock', 'sample_beats']),
        },
        { key: 'slices', ids: of(['slice_mode', 'slice']) },
      ];
    case 'multisample':
      return [
        { key: 'zones', main: true, ids: of(['timbre_shift', 'round_robin']) },
        {
          key: 'region',
          ids: of(['sample_start', 'sample_end', 'sample_speed', 'random_start']),
        },
        {
          key: 'loop',
          ids: of(['loop_mode', 'loop_start', 'loop_end', 'loop_crossfade']),
        },
      ];
    case 'granular':
      return [
        {
          key: 'grains',
          main: true,
          ids: of(['grain_size', 'grain_density', 'grain_scan', 'grain_spray']),
        },
        {
          key: 'timing',
          ids: of(['grain_sync', 'grain_freeze', 'grain_loop', 'grain_size_track']),
        },
        {
          key: 'sprays',
          ids: of([
            'grain_timing_spray',
            'grain_pitch_spray',
            'grain_pan_spray',
            'grain_level_spray',
            'grain_size_spray',
            'grain_reverse',
          ]),
        },
        {
          key: 'window',
          ids: of([
            'grain_window',
            'grain_window_amount',
            'grain_window_skew',
            'grain_window_spray',
          ]),
        },
        {
          key: 'chord',
          ids: of([
            'grain_chord',
            'grain_chord_range',
            'grain_chord_pattern',
            'grain_align',
            'grain_warm_start',
          ]),
        },
      ];
    case 'spectral':
      return [
        {
          key: 'resynthesis',
          main: true,
          // ⛔ No `spectral_transients`: retired 2026-12-05 (the owner: no live patent).
          ids: of(['spectral_source', 'spectral_scan', 'spectral_mix']),
        },
        {
          key: 'time',
          ids: of(['spectral_sync', 'spectral_loop', 'spectral_phase_lock']),
        },
        {
          key: 'band',
          ids: of([
            'spectral_low_cut',
            'spectral_high_cut',
            'spectral_filter',
            'spectral_cutoff',
            'spectral_width',
          ]),
        },
        {
          key: 'spectralWarps',
          ids: of([
            'spectral_warp1',
            'spectral_warp1_amount',
            'spectral_warp2',
            'spectral_warp2_amount',
          ]),
        },
      ];
    default:
      return [];
  }
};

/** ⛔ The sub's controls. */
export const SUB_BLOCKS: readonly Block[] = [
  { key: 'main', main: true, ids: ['sub_shape', 'sub_level', 'sub_pan', 'sub_octave'] },
  { key: 'pitch', ids: ['sub_coarse', 'sub_phase'] },
  { key: 'output', ids: ['sub_route', 'sub_bus1', 'sub_bus2'] },
];
export const SUB_HEAD = ['sub_on'] as const;

/** ⛔ The noise's controls. */
export const NOISE_BLOCKS: readonly Block[] = [
  { key: 'main', main: true, ids: ['noise_type', 'noise_level', 'noise_pan', 'noise_pitch'] },
  {
    key: 'playing',
    ids: ['noise_key_track', 'noise_start', 'noise_random_start', 'noise_loop'],
  },
  { key: 'output', ids: ['noise_route', 'noise_bus1', 'noise_bus2'] },
];
export const NOISE_HEAD = ['noise_on'] as const;

/** A filter's control, by its field. */
export const filter = (u: number, field: string): string => `filter${String(u)}_${field}`;

/** ⛔ A filter's controls. */
export const filterBlocks = (u: number): readonly Block[] => [
  {
    key: 'main',
    main: true,
    ids: ['cutoff', 'resonance', 'drive', 'mix'].map((f) => filter(u, f)),
  },
  { key: 'type', ids: ['type', 'key_track', 'shape', 'stereo', 'clean'].map((f) => filter(u, f)) },
  { key: 'morph', ids: ['morph_type', 'morph'].map((f) => filter(u, f)) },
];
export const filterHead = (u: number): readonly string[] => [filter(u, 'on')];

/** ⛔ The mixer: how the filters run, each filter's level, pan and sends, the buses. */
export const MIXER_BLOCKS: readonly Block[] = [
  { key: 'routing', ids: ['filter_routing', 'direct_level', 'direct_envelope'] },
  {
    key: 'filter1Out',
    ids: ['filter1_level', 'filter1_pan', 'filter1_bus1', 'filter1_bus2'],
  },
  {
    key: 'filter2Out',
    ids: ['filter2_level', 'filter2_pan', 'filter2_bus1', 'filter2_bus2'],
  },
  { key: 'buses', ids: ['bus1_level', 'bus2_level', 'bus1_route'] },
];

/** The modulation units of each kind, and how many. */
export const ENVELOPES = 4;
export const LFOS = 10;
export const UNITS = 4;

/** ⛔ Envelope `n`'s controls. */
export const envelopeBlocks = (n: number): readonly Block[] => {
  const of = (fields: readonly string[]) => fields.map((f) => `env${String(n)}_${f}`);
  return [
    { key: 'main', main: true, ids: of(['attack', 'hold', 'decay', 'sustain', 'release']) },
    { key: 'curves', ids: of(['delay', 'attack_curve', 'decay_curve', 'release_curve']) },
    { key: 'behaviour', ids: of(['mode', 'retrigger', 'tempo', 'velocity']) },
  ];
};

/** ⛔ LFO `n`'s controls. */
export const lfoBlocks = (n: number): readonly Block[] => {
  const of = (fields: readonly string[]) => fields.map((f) => `lfo${String(n)}_${f}`);
  return [
    { key: 'main', main: true, ids: of(['shape', 'rate', 'sync', 'mode']) },
    { key: 'start', ids: of(['phase', 'rise', 'delay', 'smooth']) },
    { key: 'behaviour', ids: of(['direction', 'voices', 'swing', 'loop_start']) },
  ];
};

/** ⛔ Each multi-segment envelope's, random source's, math unit's and tracker's controls. */
export const msegIds = (n: number): readonly string[] =>
  ['speed', 'tempo', 'loop'].map((f) => `mseg${String(n)}_${f}`);
export const randomIds = (n: number): readonly string[] =>
  ['kind', 'rate', 'sync', 'voices', 'input', 'character'].map((f) => `random${String(n)}_${f}`);
export const mathIds = (n: number): readonly string[] =>
  ['operation', 'input_a', 'input_b', 'amount'].map((f) => `math${String(n)}_${f}`);
export const trackerIds = (n: number): readonly string[] =>
  ['input', 'glide'].map((f) => `tracker${String(n)}_${f}`);

/** ⛔ The whole synth's scales, each voice's variation, and the shape buses. */
export const VARIATION_BLOCKS: readonly Block[] = [
  { key: 'scales', ids: ['envelope_time_scale', 'lfo_rate_scale'] },
  {
    key: 'variation',
    ids: [
      'voice_pan_variation',
      'voice_detune_variation',
      'voice_cutoff_variation',
      'voice_envelope_variation',
    ],
  },
  { key: 'buses', ids: ['shape_bus1', 'shape_bus2', 'shape_bus3', 'shape_bus4'] },
];

/** The macros (the dock's). */
export const MACROS = Array.from({ length: 8 }, (_, n) => `macro${String(n + 1)}`);

/** ⛔ The arpeggiator. */
export const ARP_BLOCKS: readonly Block[] = [
  { key: 'main', main: true, ids: ['arp_mode', 'arp_rate', 'arp_octaves', 'arp_gate'] },
  { key: 'switches', ids: ['arp', 'arp_latch', 'arp_pattern', 'arp_restart'] },
  {
    key: 'notes',
    ids: ['arp_octave_order', 'arp_interval', 'arp_transpose', 'arp_repeats', 'arp_offset'],
  },
  {
    key: 'velocity',
    ids: ['arp_velocity_mode', 'arp_velocity', 'arp_velocity_glide', 'arp_chance'],
  },
  {
    key: 'range',
    ids: ['arp_key_low', 'arp_key_high', 'arp_velocity_low', 'arp_velocity_high'],
  },
];

/** ⛔ The clip sequencer. */
export const CLIP_BLOCKS: readonly Block[] = [
  { key: 'main', main: true, ids: ['clip_root', 'clip_transpose', 'clip_rate', 'clip_start'] },
  { key: 'switches', ids: ['clips', 'clip_slot', 'clip_polyphony', 'clip_playback'] },
  {
    key: 'playing',
    ids: ['clip_launch', 'clip_retrigger', 'clip_stops', 'clip_loop', 'clip_velocity'],
  },
  { key: 'range', ids: ['clip_key_low', 'clip_key_high', 'key_switch'] },
];

/** ⛔ The keyboard, the tuning and the layers. */
export const KEYBOARD_BLOCKS: readonly Block[] = [
  { key: 'keyboard', main: true, ids: ['transpose', 'root', 'scale', 'scale_snap'] },
  { key: 'swing', ids: ['swing', 'swing_grid'] },
  { key: 'tuning', ids: ['tuning', 'concert_pitch', 'bend_smoothing'] },
];

export const layerIds = (n: number): readonly string[] =>
  ['key_low', 'key_high', 'velocity_low', 'velocity_high', 'transpose', 'level'].map(
    (f) => `layer${String(n)}_${f}`,
  );

export const LAYER_BLOCKS: readonly Block[] = [
  { key: 'layers', ids: ['layer_mode', 'split_key'] },
  { key: 'layer1', ids: layerIds(1) },
  { key: 'layer2', ids: layerIds(2) },
  {
    key: 'belong',
    ids: ['osc1_layer', 'osc2_layer', 'osc3_layer', 'sub_layer', 'noise_layer'],
  },
];

/** ⛔ The synth as a whole. */
export const GLOBAL_BLOCKS: readonly Block[] = [
  { key: 'voices', main: true, ids: ['voice_mode', 'voices', 'velocity', 'level'] },
  { key: 'glide', ids: ['glide', 'glide_curve', 'glide_legato', 'glide_scaled'] },
  { key: 'quality', ids: ['oversampling'] },
];

/** ⛔⛔ **Every control the face draws, in every state of every section** — what the coverage
 * test holds against the roster's list. */
export function everyIdDrawn(): readonly string[] {
  const ids: string[] = [];
  const push = (blocks: readonly Block[]) => blocks.forEach((block) => ids.push(...block.ids));
  for (let n = 1; n <= 3; n += 1) {
    ids.push(...oscHead(n));
    push(oscBlocks(n));
    // ⚠ Each kind's own controls are drawn while the oscillator is that kind — the kind is one
    // press away, so every one is reachable. A control two kinds share counts once.
    const kinds = new Set(KINDS.flatMap((kind) => kindBlocks(n, kind).flatMap((b) => b.ids)));
    ids.push(...kinds);
  }
  ids.push(...SUB_HEAD, ...NOISE_HEAD);
  push(SUB_BLOCKS);
  push(NOISE_BLOCKS);
  for (let u = 1; u <= 2; u += 1) {
    ids.push(...filterHead(u));
    push(filterBlocks(u));
  }
  push(MIXER_BLOCKS);
  for (let n = 1; n <= ENVELOPES; n += 1) push(envelopeBlocks(n));
  for (let n = 1; n <= LFOS; n += 1) push(lfoBlocks(n));
  for (let n = 1; n <= UNITS; n += 1) {
    ids.push(...msegIds(n), ...randomIds(n), ...mathIds(n), ...trackerIds(n));
  }
  push(VARIATION_BLOCKS);
  ids.push(...MACROS);
  push(ARP_BLOCKS);
  push(CLIP_BLOCKS);
  push(KEYBOARD_BLOCKS);
  push(LAYER_BLOCKS);
  push(GLOBAL_BLOCKS);
  return ids;
}

/**
 * ⛔⛔ **WHERE EVERY CONTROL OF FOUR FACES SITS** — TASK-654: Wavelyne Voice Changer, Reverb,
 * Plate and Room, each an original layout grouped the way a producer works.
 *
 * - **The head**: the choices that change what the device IS (its mode, its plate, its chamber)
 *   and its switches, first.
 * - **The main controls**: the four a producer reaches for, large.
 * - **The detail**: everything else in named sections behind a tab rail — and an equaliser's
 *   many bands one band at a time (`bands`), never a wall of knobs.
 *
 * ⛔ Every control the device has sits in exactly one place (`layouts.test.ts` holds each layout
 * against the device's own list), so every control stays reachable. ⚠ Data only: the labels are
 * `labels.ts`', the drawing `SectionRail.tsx`'s.
 */

/** A detail section's name — its label is `sectionLabel`'s. */
export type SectionKey =
  | 'scale'
  | 'output'
  | 'space'
  | 'early'
  | 'colour'
  | 'dynamics'
  | 'echoes'
  | 'sweep'
  | 'decayEq'
  | 'postEq'
  | 'match'
  | 'plate'
  | 'drive'
  | 'tone'
  | 'autoDecay'
  | 'chorus'
  | 'room'
  | 'chamber'
  | 'tape'
  | 'roomEq'
  | 'trim';

/** ⛔ **An equaliser's bands, one at a time**: band `n`'s controls are each pattern with `#` → `n`. */
export interface Bands {
  readonly count: number;
  readonly patterns: readonly string[];
}

export interface Section {
  readonly key: SectionKey;
  /** Its controls, in the order drawn (after a band's, where it has bands). */
  readonly ids: readonly string[];
  readonly bands?: Bands;
}

export interface Layout {
  /** The head: what the device is, and its switches. */
  readonly head: readonly string[];
  /** The main controls, large. */
  readonly main: readonly string[];
  /** The detail, a section at a time. */
  readonly sections: readonly Section[];
}

/** Band `band`'s (1-based) control ids. */
export function bandIds(bands: Bands, band: number): readonly string[] {
  return bands.patterns.map((pattern) => pattern.replace('#', String(band)));
}

/** ⛔ **Every control a layout places**, bands and all, in the order a producer meets them. */
export function placedIds(layout: Layout): readonly string[] {
  return [
    ...layout.head,
    ...layout.main,
    ...layout.sections.flatMap((section) => [
      ...(section.bands === undefined
        ? []
        : Array.from({ length: section.bands.count }, (_, at) =>
            bandIds(section.bands as Bands, at + 1),
          ).flat()),
      ...section.ids,
    ]),
  ];
}

/** ⛔ Wavelyne Voice Changer: the mode and its switches; pitch and formant, large. */
export const VOICE_CHANGER: Layout = {
  head: ['mode', 'formant_link', 'low_latency'],
  main: ['pitch', 'formant', 'drive', 'mix'],
  sections: [
    { key: 'scale', ids: ['root', 'scale'] },
    { key: 'output', ids: ['output'] },
  ],
};

/**
 * ⛔ Wavelyne Reverb — its mode, era and switches; decay, gap, tone and mix. ⛔ No Size, Early
 * Size, Decay Mode or Decay Scale: retired 2026-12-05 (no live patent), drawn nowhere.
 */
export const REVERB: Layout = {
  head: ['mode', 'era', 'freeze', 'bypass'],
  main: ['decay', 'predelay', 'damping', 'mix'],
  sections: [
    {
      key: 'space',
      ids: [
        'attack',
        'diffusion',
        'late_diffusion',
        'low_decay',
        'bass_crossover',
        'modulation',
        'rate',
        'width',
        'cross_feed',
      ],
    },
    {
      key: 'early',
      ids: [
        'early_level',
        'late_level',
        'early_pattern',
        'early_feedback',
        'reflection_spread',
        'early_tone',
        'distance',
      ],
    },
    {
      key: 'colour',
      ids: [
        'character',
        'thickness',
        'brightness',
        'drive',
        'analog',
        'bit_depth',
        'input_motion',
        'output_chorus',
      ],
    },
    {
      key: 'dynamics',
      ids: [
        'duck',
        'duck_release',
        'compression',
        'de_ess',
        // ⛔ No Auto Gate: retired 2026-12-05 (the owner: no live patent).
        'tail_shape',
        'break_time',
        'break_level',
      ],
    },
    {
      key: 'echoes',
      ids: [
        'predelay_sync',
        'predelay_offset',
        'dry_delay',
        'input_echoes',
        'echo_time',
        'echo_level',
        'echo_route',
        'output_echoes',
        'echo_spacing',
        'echo_tone',
      ],
    },
    {
      key: 'sweep',
      ids: ['sweep', 'sweep_frequency', 'resonance', 'sweep_depth', 'sweep_rate', 'sweep_sync'],
    },
    {
      key: 'decayEq',
      ids: [],
      bands: {
        count: 6,
        patterns: ['decay_eq#_shape', 'decay_eq#_frequency', 'decay_eq#_time', 'decay_eq#_q'],
      },
    },
    {
      key: 'postEq',
      ids: ['auto_gain'],
      bands: {
        count: 6,
        patterns: [
          'band#_shape',
          'band#_frequency',
          'band#_gain',
          'band#_q',
          'band#_slope',
          'band#_placement',
        ],
      },
    },
    { key: 'output', ids: ['low_cut', 'high_cut', 'input', 'output', 'pan', 'balance'] },
    { key: 'match', ids: [] },
  ],
};

/**
 * ⛔ Wavelyne Plate — the plate, its damper and switches; decay, gap, tone, mix. ⛔ No Size or
 * Tension: retired 2026-12-05 (no live patent), drawn nowhere.
 */
export const PLATE: Layout = {
  head: ['plate', 'damper', 'infinite', 'preamp', 'inputs'],
  main: ['decay', 'predelay', 'damping', 'mix'],
  sections: [
    {
      key: 'plate',
      ids: [
        'driver',
        'pickup_spread',
        'modulation',
        'rate',
        'warble',
        'cross_feed',
        'balance',
        'mix_law',
      ],
    },
    { key: 'drive', ids: ['input', 'drive', 'noise', 'output'] },
    {
      key: 'tone',
      ids: ['low_cut', 'low_cut_slope', 'high_cut', 'high_cut_slope', 'bass_cut', 'treble'],
    },
    {
      key: 'postEq',
      ids: [
        'post_eq',
        'band1_frequency',
        'band1_gain',
        'band1_q',
        'band2_frequency',
        'band2_gain',
        'band2_q',
        'band3_frequency',
        'band3_gain',
        'band3_q',
      ],
    },
    { key: 'autoDecay', ids: ['decay_ducking', 'threshold', 'target_decay', 'recovery'] },
    { key: 'chorus', ids: ['chorus', 'chorus_position'] },
  ],
};

/** ⛔ Wavelyne Room: 39 controls — the chamber; decay, gap, early/late and mix. */
export const ROOM: Layout = {
  head: ['chamber'],
  main: ['decay', 'predelay', 'early_late', 'mix'],
  sections: [
    {
      key: 'room',
      ids: [
        // ⛔ No Length, Width or Height: retired 2026-12-05 (no live patent); the room is one.
        'shape',
        'absorption',
        'air',
        'diffusion',
        'width_percent',
      ],
    },
    {
      key: 'chamber',
      ids: ['speaker', 'speaker_facing', 'mic_type', 'mic_position', 'mics', 'decay_scale'],
    },
    {
      key: 'tape',
      ids: [
        'echo',
        'echo_time',
        'sync',
        'echo_offset',
        'echo_feedback',
        'echo_blend',
        'loop_high_cut',
        'loop_low_cut',
        'loop_bell',
        'loop_drive',
        'amp_mod',
        'pitch_mod',
        'rate',
      ],
    },
    { key: 'roomEq', ids: ['room_eq', 'low_cut', 'high_cut', 'bell', 'bell_frequency'] },
    { key: 'trim', ids: ['input', 'output'] },
  ],
};

/** The four, by device id. */
export const LAYOUTS: Readonly<Record<string, Layout>> = {
  voice_changer: VOICE_CHANGER,
  reverb: REVERB,
  plate: PLATE,
  room: ROOM,
};

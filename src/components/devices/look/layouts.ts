/**
 * ⛔⛔ **WHERE EVERY CONTROL OF A LOOK FACE SITS** — TASK-679C (the look samples: Wavelyne
 * Reverb and Wavelyne Delay; the rule every other face follows).
 *
 * A face is read top to bottom, the way a producer works:
 *
 * 1. **the head** — what the device IS (its mode, era, style: a dropdown or a segmented switch)
 *    at the start, its switches at the end;
 * 2. **the picture** — one large display from the engine (`ReverbPicture`, `DelayPicture`);
 * 3. **the main row** — four to six fleet knobs, large, each named and its value shown;
 * 4. **the detail** — titled sections behind a tab rail, each section's controls in titled
 *    clusters split by rules, and a run of alike units (an EQ's bands, a matrix's LFOs and
 *    slots) shown one unit at a time.
 *
 * ⛔ Every control the device has sits in exactly one place (`look.test.tsx` holds each layout
 * against the device's own list), so every control stays reachable. ⚠ Data only: the words are
 * the `look` namespace's, the drawing `LookFace.tsx`'s.
 */

import type { Family } from './families';

/** ⛔ A main-row knob, and the tempo choice that rides under it (a delay's Sync under its Time). */
export interface MainCell {
  readonly id: string;
  /** A choice drawn under the knob, standing in for it while it is not its first (*Free*). */
  readonly sync?: string;
}

/** A titled run of controls within a section. Its title is `look.clusters.<key>`. */
export interface Cluster {
  readonly key: string;
  readonly ids: readonly string[];
}

/**
 * ⛔ **A run of alike units, one at a time** — `count` of them, each unit's controls the
 * `patterns` with `#` as its number. Its name is `look.pages.<key>`.
 */
export interface Pages {
  readonly key: string;
  readonly count: number;
  readonly patterns: readonly string[];
  /**
   * ⚠ The first unit's number, where it is not 1: a cabinet's first microphone is `mic_…` and
   * its others `mic2_…` to `mic5_…`, a run of four that starts at 2.
   */
  readonly first?: number;
}

/** A section behind the tab rail. Its name is `look.sections.<key>`. */
export interface Section {
  readonly key: string;
  readonly clusters?: readonly Cluster[];
  /** Units shown one at a time, after the clusters. */
  readonly pages?: readonly Pages[];
  /** ⚠ A gesture the section carries beside its controls: the reverb's impulse match. */
  readonly extra?: 'match';
}

export interface Look {
  /** The device's type. */
  readonly type: string;
  readonly family: Family;
  /** What the device is: its character choices, at the head's start. */
  readonly head: readonly string[];
  /** Its switches, at the head's end. */
  readonly switches: readonly string[];
  /** The main row. */
  readonly main: readonly MainCell[];
  /** The detail, a section at a time. */
  readonly sections: readonly Section[];
}

/** Unit `unit`'s (1-based) control ids of `pages`. */
export function unitIds(pages: Pages, unit: number): readonly string[] {
  const number = String((pages.first ?? 1) + unit - 1);
  return pages.patterns.map((pattern) => pattern.replace('#', number));
}

/** ⛔ **Every control a section places**, in the order a producer meets them. */
export function sectionIds(section: Section): readonly string[] {
  return [
    ...(section.clusters ?? []).flatMap((cluster) => cluster.ids),
    ...(section.pages ?? []).flatMap((pages) =>
      Array.from({ length: pages.count }, (_, at) => unitIds(pages, at + 1)).flat(),
    ),
  ];
}

/** ⛔ **Every control a look places**, head to detail. */
export function placedIds(look: Look): readonly string[] {
  return [
    ...look.head,
    ...look.switches,
    ...look.main.flatMap((cell) => (cell.sync === undefined ? [cell.id] : [cell.id, cell.sync])),
    ...look.sections.flatMap(sectionIds),
  ];
}

/**
 * ⛔⛔ **Wavelyne Reverb** — its mode and era; decay, gap, tone and mix. ⛔ No Size, Early Size,
 * Decay Mode or Decay Scale: retired 2026-12-05 (no live patent), drawn nowhere.
 */
export const REVERB: Look = {
  type: 'reverb',
  family: 'space',
  head: ['mode', 'era'],
  switches: ['freeze'],
  main: [{ id: 'decay' }, { id: 'predelay' }, { id: 'damping' }, { id: 'mix' }],
  sections: [
    {
      key: 'space',
      clusters: [
        { key: 'decay', ids: ['attack'] },
        { key: 'density', ids: ['diffusion', 'late_diffusion'] },
        { key: 'lowEnd', ids: ['low_decay', 'bass_crossover'] },
        { key: 'stereo', ids: ['width', 'cross_feed'] },
      ],
    },
    {
      key: 'early',
      clusters: [
        { key: 'balance', ids: ['early_level', 'late_level', 'distance'] },
        {
          key: 'walls',
          ids: ['early_pattern', 'early_feedback', 'reflection_spread', 'early_tone'],
        },
      ],
    },
    {
      key: 'colour',
      clusters: [
        { key: 'character', ids: ['character', 'thickness', 'brightness'] },
        { key: 'movement', ids: ['modulation', 'rate', 'output_chorus', 'input_motion'] },
        { key: 'grit', ids: ['drive', 'bit_depth', 'analog'] },
      ],
    },
    {
      key: 'dynamics',
      clusters: [
        { key: 'duck', ids: ['duck', 'duck_release'] },
        { key: 'squeeze', ids: ['compression', 'de_ess'] },
        // ⛔ No Auto Gate: retired 2026-12-05 (the owner: no live patent).
        { key: 'tailShape', ids: ['tail_shape', 'break_time', 'break_level'] },
      ],
    },
    {
      key: 'echoes',
      clusters: [
        { key: 'gap', ids: ['predelay_sync', 'predelay_offset'] },
        { key: 'inputEchoes', ids: ['input_echoes', 'echo_route', 'echo_time', 'echo_level'] },
        { key: 'outputEchoes', ids: ['output_echoes', 'echo_spacing', 'echo_tone'] },
      ],
    },
    {
      key: 'filters',
      clusters: [
        { key: 'cuts', ids: ['low_cut', 'high_cut'] },
        {
          key: 'sweep',
          ids: ['sweep', 'sweep_sync', 'sweep_frequency', 'resonance', 'sweep_depth', 'sweep_rate'],
        },
      ],
    },
    {
      key: 'eq',
      clusters: [{ key: 'post', ids: ['auto_gain'] }],
      pages: [
        {
          key: 'decayBand',
          count: 6,
          patterns: ['decay_eq#_shape', 'decay_eq#_frequency', 'decay_eq#_time', 'decay_eq#_q'],
        },
        {
          key: 'postBand',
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
      ],
    },
    {
      key: 'output',
      clusters: [
        { key: 'trim', ids: ['input', 'output', 'dry_delay'] },
        { key: 'image', ids: ['pan', 'balance'] },
        { key: 'bypass', ids: ['bypass'] },
      ],
      extra: 'match',
    },
  ],
};

/** The matrix's units, as Wavelyne Delay's controls name them (`devices::mod_matrix`). */
const MATRIX: readonly Pages[] = [
  {
    key: 'lfo',
    count: 4,
    patterns: [
      'lfo#_mode',
      'lfo#_sync',
      'lfo#_curve',
      'lfo#_snap',
      'lfo#_rate',
      'lfo#_steps',
      'lfo#_smooth',
      'lfo#_phase',
      'lfo#_balance',
      'lfo#_offset',
    ],
  },
  {
    key: 'envelope',
    count: 2,
    patterns: [
      'env#_trigger',
      'env#_delay',
      'env#_attack',
      'env#_hold',
      'env#_decay',
      'env#_sustain',
      'env#_release',
      'env#_threshold',
      'env#_curve',
      'env#_range',
    ],
  },
  {
    key: 'follower',
    count: 2,
    patterns: [
      'follower#_source',
      'follower#_mode',
      'follower#_attack',
      'follower#_release',
      'follower#_gain',
    ],
  },
  { key: 'midi', count: 2, patterns: ['midi#_kind', 'midi#_curve', 'midi#_controller'] },
  { key: 'macro', count: 6, patterns: ['macro#_polarity', 'macro#'] },
  { key: 'slot', count: 50, patterns: ['mod#_source', 'mod#_target', 'mod#_amount'] },
];

/** ⛔⛔ **Wavelyne Delay** — 328 controls: two lines, six filters, 64 taps and the matrix. */
export const DELAY: Look = {
  type: 'delay',
  family: 'time',
  head: ['channels', 'routing'],
  switches: ['freeze'],
  main: [
    { id: 'time', sync: 'sync' },
    { id: 'feedback' },
    { id: 'low_cut' },
    { id: 'high_cut' },
    { id: 'mix' },
  ],
  sections: [
    {
      key: 'lines',
      clusters: [
        { key: 'link', ids: ['link', 'time_offset'] },
        { key: 'lineTwo', ids: ['sync2', 'time2'] },
        { key: 'timing', ids: ['time_change', 'sync_offset'] },
        { key: 'feedback', ids: ['polarity', 'cross_feedback', 'feedback_balance'] },
      ],
    },
    {
      key: 'filters',
      clusters: [
        { key: 'filterPath', ids: ['filter_place', 'filter_routing', 'oscillation_mute'] },
      ],
      pages: [
        {
          key: 'filter',
          count: 6,
          patterns: [
            'filter#_type',
            'filter#_style',
            'filter#_slope',
            'filter#_cutoff',
            'filter#_gain',
            'filter#_q',
            'filter#_stereo',
          ],
        },
      ],
    },
    {
      key: 'character',
      clusters: [
        { key: 'grit', ids: ['drive', 'lo_fi'] },
        { key: 'density', ids: ['diffusion', 'diffusion_size'] },
        { key: 'squeeze', ids: ['dynamics'] },
        { key: 'pitch', ids: ['pitch_place', 'mirror', 'pitch'] },
      ],
    },
    {
      key: 'taps',
      clusters: [
        { key: 'pattern', ids: ['taps', 'pre_delay', 'spread', 'taper', 'tap_width'] },
        { key: 'tapTone', ids: ['tap_feedback', 'smear', 'tone'] },
      ],
    },
    {
      key: 'chop',
      clusters: [{ key: 'chop', ids: ['chop_shape', 'chop_sync', 'chop', 'chop_rate'] }],
    },
    {
      key: 'output',
      clusters: [
        { key: 'duck', ids: ['duck', 'duck_release'] },
        { key: 'image', ids: ['width', 'balance'] },
        { key: 'trim', ids: ['input', 'input_pan', 'output'] },
      ],
    },
    { key: 'modulation', pages: MATRIX },
  ],
};

// ─────────────────────────────────────────────────────────────────────────────────────────────
// ⛔⛔ **THE LARGE DEVICES, WRITTEN BY HAND** — TASK-991 (the owner, 2026-11-16: *"now can you have
// the rest of my stock plugins look that good? and can you create the face and UI cards of all of
// them"*). The look worked out from a device's own list (`auto.ts`) puts a large device's many
// controls behind two tabs in list order: a 77-control amp read as a wall of knobs. Each layout
// below groups a device the way a producer thinks of it — an amp's pedals in the order the
// signal meets them, a strip's EQ apart from its dynamics — under titles from one small
// vocabulary. ⚠ `auto.test.ts` holds every one to its device: each control placed exactly once.
// ─────────────────────────────────────────────────────────────────────────────────────────────

/** ⛔⛔ **Wavelyne Amp Head** — 20 controls: the amp alone. */
export const AMP_HEAD: Look = {
  type: 'amp_head',
  family: 'colour',
  head: ['model'],
  // ⚠ Its Power is a choice of two (full and half), not an on and off: it sits with the supply.
  switches: [],
  main: [
    { id: 'gain' },
    { id: 'bass' },
    { id: 'mid' },
    { id: 'treble' },
    { id: 'presence' },
    { id: 'master' },
  ],
  sections: [
    {
      key: 'amp',
      clusters: [
        { key: 'character', ids: ['bright', 'class', 'sag', 'bias'] },
        { key: 'power', ids: ['power', 'voltage', 'rectifier', 'supply', 'mains', 'ripple'] },
        { key: 'tremolo', ids: ['tremolo_depth', 'tremolo_rate'] },
        { key: 'trim', ids: ['output'] },
      ],
    },
  ],
};

/**
 * ⛔⛔ **Wavelyne Guitar Amp** — 77 controls: the amp, its pedals in the order the signal meets
 * them (before the amp, the drives, after the amp), its cabinet.
 */
export const GUITAR_AMP: Look = {
  type: 'guitar_amp',
  family: 'colour',
  head: ['model', 'input_channel'],
  switches: [],
  main: [
    { id: 'gain' },
    { id: 'bass' },
    { id: 'mid' },
    { id: 'treble' },
    { id: 'presence' },
    { id: 'master' },
  ],
  sections: [
    {
      key: 'amp',
      clusters: [
        { key: 'character', ids: ['bright', 'sag', 'bias'] },
        { key: 'power', ids: ['voltage', 'rectifier', 'supply', 'mains', 'ripple'] },
        { key: 'tremolo', ids: ['tremolo_depth', 'tremolo_rate'] },
        { key: 'trim', ids: ['input', 'output'] },
      ],
    },
    {
      key: 'pedals',
      clusters: [
        { key: 'gate', ids: ['noise_gate', 'gate_threshold'] },
        {
          key: 'tuner',
          ids: ['tuner', 'tuning', 'reference_pitch', 'tuner_transpose', 'reference_tone'],
        },
        { key: 'compressor', ids: ['compressor', 'compression', 'compressor_level'] },
        { key: 'wah', ids: ['wah', 'wah_pedal', 'wah_sensitivity'] },
        { key: 'octave', ids: ['octave', 'octave_mix'] },
        { key: 'boost', ids: ['boost', 'boost_level'] },
      ],
    },
    {
      key: 'drive',
      clusters: [
        { key: 'drive', ids: ['drive_pedal', 'drive_type', 'drive', 'drive_tone', 'drive_level'] },
        { key: 'fuzz', ids: ['fuzz_pedal', 'fuzz_type', 'fuzz', 'fuzz_tone', 'fuzz_level'] },
        {
          key: 'graphic',
          ids: [
            'eq_pedal',
            'eq_100',
            'eq_200',
            'eq_400',
            'eq_800',
            'eq_1600',
            'eq_3200',
            'eq_6400',
          ],
        },
      ],
    },
    {
      key: 'effects',
      clusters: [
        { key: 'chorus', ids: ['chorus_pedal', 'chorus_rate', 'chorus_depth', 'chorus_mix'] },
        { key: 'doubler', ids: ['doubler', 'doubler_width', 'doubler_mix'] },
        { key: 'delay', ids: ['delay_pedal', 'delay_time', 'delay_feedback', 'delay_mix'] },
        { key: 'reverb', ids: ['reverb_pedal', 'reverb_decay', 'reverb_mix'] },
      ],
    },
    {
      key: 'cabinet',
      clusters: [
        {
          key: 'cabinet',
          ids: ['cabinet', 'mic_type', 'mic_position', 'mic_distance', 'room_blend'],
        },
        { key: 'output', ids: ['sidechain', 'limiter', 'mix'] },
      ],
    },
  ],
};

/**
 * ⛔⛔ **Wavelyne Cabinet** — 83 controls: the box, its first microphone, and seven more one at a
 * time (they are `mic2_…` to `mic8_…`: a run that starts at 2).
 */
export const CABINET: Look = {
  type: 'cabinet',
  family: 'colour',
  head: ['cabinet', 'enclosure'],
  switches: [],
  main: [
    { id: 'driver_size' },
    { id: 'break_up' },
    { id: 'port_tune' },
    { id: 'damping' },
    { id: 'room_blend' },
    { id: 'output' },
  ],
  sections: [
    {
      key: 'mics',
      clusters: [
        {
          key: 'micOne',
          ids: [
            'mic_type',
            'mic_position',
            'mic_distance',
            'mic_axis',
            'mic_level',
            'mic_pan',
            'mic_polarity',
            'mic_solo',
          ],
        },
      ],
      pages: [
        {
          key: 'mic',
          count: 7,
          first: 2,
          patterns: [
            'mic#',
            'mic#_cabinet',
            'mic#_position',
            'mic#_distance',
            'mic#_level',
            'mic#_pan',
            'mic#_delay',
            'mic#_polarity',
            'mic#_solo',
          ],
        },
      ],
    },
    {
      key: 'tone',
      clusters: [
        // ⛔ No Room choice: retired 2026-12-05 (no live patent); the cabinet's room is one.
        { key: 'tone', ids: ['bass', 'treble', 'low_cut'] },
      ],
    },
  ],
};

/**
 * ⛔⛔ **Wavelyne Channel Strip** — 94 controls: a console channel read left to right as the
 * signal runs it: its EQ, its filters, its compressor, its gate, its two dynamic bands, its colour.
 */
export const CHANNEL_STRIP: Look = {
  type: 'channel_strip',
  family: 'tone',
  head: ['eq_family', 'eq_channels'],
  switches: [],
  main: [
    { id: 'high_pass' },
    { id: 'low_gain' },
    { id: 'low_mid_gain' },
    { id: 'high_mid_gain' },
    { id: 'high_gain' },
    { id: 'output' },
  ],
  sections: [
    {
      key: 'eq',
      clusters: [
        { key: 'low', ids: ['low_freq', 'low_shape', 'low_resonance'] },
        {
          key: 'mid',
          ids: [
            'low_mid_freq',
            'low_mid_range',
            'high_mid_freq',
            'high_mid_q',
            'high_mid_range',
            'mid_q',
          ],
        },
        { key: 'high', ids: ['high_freq', 'high_shape', 'outer_q', 'split_q'] },
      ],
    },
    {
      key: 'graphic',
      clusters: [
        {
          key: 'graphic',
          ids: [
            'graphic_31',
            'graphic_63',
            'graphic_125',
            'graphic_250',
            'graphic_500',
            'graphic_1k',
            'graphic_2k',
            'graphic_4k',
            'graphic_8k',
            'graphic_16k',
          ],
        },
      ],
    },
    {
      key: 'filters',
      clusters: [
        { key: 'cuts', ids: ['hp_slope', 'low_pass', 'lp_slope', 'filter_resonance'] },
        { key: 'routing', ids: ['section_order', 'eq_to_key'] },
      ],
    },
    {
      key: 'compressor',
      clusters: [
        {
          key: 'compressor',
          ids: [
            'comp_on',
            'comp_character',
            'comp_threshold',
            'comp_ratio',
            'comp_attack_mode',
            'comp_attack',
            'comp_release_mode',
            'comp_release',
            'comp_auto_makeup',
            'comp_output',
            'comp_mix',
          ],
        },
        {
          key: 'sidechain',
          ids: [
            'comp_key_hp',
            'comp_key_shelf',
            'comp_key_shelf_freq',
            'comp_key_bell',
            'comp_key_bell_freq',
          ],
        },
      ],
    },
    {
      key: 'gate',
      clusters: [
        {
          key: 'gate',
          ids: [
            'gate_on',
            'gate_mode',
            'gate_threshold',
            'gate_range',
            'gate_hysteresis',
            'gate_attack',
            'gate_release',
            'gate_invert',
          ],
        },
        {
          key: 'sidechain',
          ids: ['gate_key_hp', 'gate_key_lp', 'dyn_stereo', 'external_key', 'key_listen'],
        },
      ],
    },
    {
      key: 'dynamics',
      clusters: [{ key: 'trim', ids: ['dyn_output'] }],
      pages: [
        {
          key: 'dynamics',
          count: 2,
          patterns: [
            'dyn#_on',
            'dyn#_shape',
            'dyn#_freq',
            'dyn#_q',
            'dyn#_threshold',
            'dyn#_range',
          ],
        },
      ],
    },
    {
      key: 'colour',
      clusters: [
        { key: 'grit', ids: ['sat_character', 'sat_amount', 'drive', 'thd', 'hiss'] },
        {
          key: 'console',
          ids: [
            'console',
            'console_stage',
            'mic_input',
            'preamp_gain',
            'crosstalk',
            'console_channel',
            'matched_pair',
          ],
        },
        { key: 'trim', ids: ['input_trim', 'polarity', 'monitor'] },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Program EQ** — 44 controls: the two boost-and-cut bands large, the rest by stage. */
export const PROGRAM_EQ: Look = {
  type: 'program_eq',
  family: 'tone',
  head: [],
  switches: ['eq_in'],
  main: [
    { id: 'low_boost' },
    { id: 'low_cut' },
    { id: 'bandwidth' },
    { id: 'high_boost' },
    { id: 'high_cut' },
    { id: 'output' },
  ],
  sections: [
    {
      key: 'eq',
      clusters: [
        { key: 'low', ids: ['low_freq'] },
        { key: 'high', ids: ['boost_band', 'high_cut_freq'] },
        {
          key: 'mid',
          ids: ['low_peak', 'low_peak_freq', 'dip', 'dip_freq', 'high_peak', 'high_peak_freq'],
        },
      ],
    },
    {
      key: 'tone',
      clusters: [
        { key: 'low', ids: ['tone_low', 'tone_low_freq', 'tone_low_shape', 'tone_low_phase'] },
        { key: 'mid', ids: ['tone_mid', 'tone_mid_freq', 'tone_mid_width'] },
        { key: 'high', ids: ['tone_high', 'tone_high_freq', 'tone_high_shape'] },
        { key: 'character', ids: ['tone_curve', 'tone_steps'] },
      ],
    },
    {
      key: 'filters',
      clusters: [
        { key: 'cuts', ids: ['high_pass', 'high_pass_slope', 'low_pass', 'low_pass_slope'] },
        { key: 'air', ids: ['air', 'air_freq', 'tilt', 'tilt_mode'] },
      ],
    },
    {
      key: 'colour',
      clusters: [
        {
          key: 'grit',
          ids: ['drive', 'stage', 'hum', 'boost_saturation', 'variation', 'seed'],
        },
        { key: 'trim', ids: ['mid_side', 'auto_gain'] },
      ],
    },
  ],
};

/**
 * ⛔⛔ **Wavelyne Tape Echo** — 69 controls: its machine and its two lines, its taps, the filters
 * in its loop. ⚠ Its Sync rides under its Time, as Wavelyne Delay's does.
 */
export const TAPE_ECHO: Look = {
  type: 'tape_echo',
  family: 'time',
  head: ['style', 'mode'],
  switches: ['freeze'],
  main: [
    { id: 'time', sync: 'sync' },
    { id: 'feedback' },
    { id: 'wow' },
    { id: 'flutter' },
    { id: 'saturation' },
    { id: 'mix' },
  ],
  sections: [
    {
      key: 'lines',
      clusters: [
        { key: 'lineTwo', ids: ['time2', 'sync2'] },
        { key: 'link', ids: ['link', 'ratio', 'echo_offset'] },
        { key: 'feedback', ids: ['cross_feedback', 'feedback_balance', 'balance'] },
        { key: 'image', ids: ['routing', 'width', 'pan1', 'pan2'] },
      ],
    },
    {
      key: 'tape',
      clusters: [
        { key: 'machine', ids: ['medium', 'stages', 'heads', 'age', 'noise'] },
        {
          key: 'wobble',
          ids: [
            'wobble',
            'wobble_rate',
            'wobble_shape',
            'wobble_target',
            'wobble_sync',
            'wobble_balance',
          ],
        },
        { key: 'grit', ids: ['saturation_type', 'output_saturation'] },
      ],
    },
    {
      key: 'taps',
      clusters: [
        {
          key: 'pattern',
          ids: ['repeats', 'grid', 'pattern_length', 'tap_shape', 'shape_amount', 'tap_pan'],
        },
        { key: 'timing', ids: ['groove', 'feel', 'accent', 'accent2'] },
      ],
    },
    {
      key: 'filters',
      clusters: [
        { key: 'cuts', ids: ['low_cut', 'high_cut', 'cut_place'] },
        { key: 'post', ids: ['low_shelf', 'mid_gain', 'mid_frequency', 'high_shelf'] },
        { key: 'decay', ids: ['low_decay', 'mid_decay', 'high_decay'] },
        { key: 'density', ids: ['diffusion', 'diffusion_size', 'diffusion_place'] },
      ],
    },
    {
      key: 'output',
      clusters: [
        { key: 'trim', ids: ['input', 'output', 'auto_gain', 'polarity'] },
        { key: 'duck', ids: ['duck', 'duck_release'] },
        {
          key: 'timing',
          ids: ['prime', 'time_change', 'multiplier', 'adjust', 'midi_control'],
        },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Dispersion Delay** — 20 controls: its dispersion large, its echo behind it. */
export const DISPERSION_DELAY: Look = {
  type: 'dispersion_delay',
  family: 'time',
  head: ['curve'],
  switches: [],
  main: [
    { id: 'stages' },
    { id: 'low' },
    { id: 'high' },
    { id: 'feedback' },
    { id: 'damping' },
    { id: 'mix' },
  ],
  sections: [
    {
      key: 'echoes',
      clusters: [
        { key: 'timing', ids: ['time', 'sync'] },
        { key: 'feedback', ids: ['echo_feedback', 'echo_mix'] },
        { key: 'machine', ids: ['wow', 'flutter', 'hf_loss', 'saturation', 'head_bump'] },
        { key: 'image', ids: ['direction', 'stereo_offset', 'spread'] },
        { key: 'trim', ids: ['output'] },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Doubler** — 59 controls: the doubling large, its four voices one at a time. */
export const DOUBLER: Look = {
  type: 'doubler',
  family: 'motion',
  head: ['voices', 'stereo_mode'],
  switches: [],
  main: [{ id: 'detune' }, { id: 'delay' }, { id: 'spread' }, { id: 'mix' }, { id: 'output' }],
  sections: [
    {
      key: 'voices',
      pages: [
        {
          key: 'voice',
          count: 4,
          patterns: [
            'voice#',
            'voice#_gain',
            'voice#_pan',
            'voice#_delay',
            'voice#_detune',
            'voice#_mod_depth',
            'voice#_mod_rate',
            'voice#_feedback',
            'voice#_feedback_cut',
            'voice#_octave',
          ],
        },
      ],
    },
    {
      key: 'output',
      clusters: [
        {
          key: 'direct',
          ids: ['direct', 'direct_gain', 'direct_pan', 'align_direct', 'latency'],
        },
        {
          key: 'tone',
          ids: ['low_shelf_frequency', 'low_shelf_gain', 'high_shelf_frequency', 'high_shelf_gain'],
        },
        { key: 'movement', ids: ['seed', 'mode', 'mod_reset'] },
      ],
    },
  ],
};

/**
 * ⛔⛔ **Wavelyne Saturator** — 421 controls: its drive large, its six bands one at a time, and
 * the modulation matrix every flagship shares (`MATRIX`, as Wavelyne Delay's).
 */
export const SATURATOR: Look = {
  type: 'saturator',
  family: 'colour',
  head: [],
  switches: ['limiter', 'auto_gain'],
  main: [
    { id: 'drive' },
    { id: 'tone' },
    { id: 'dynamics' },
    { id: 'bias' },
    { id: 'output' },
    { id: 'mix' },
  ],
  sections: [
    {
      key: 'character',
      clusters: [
        { key: 'harmonics', ids: ['second', 'third', 'fifth', 'seventh'] },
        { key: 'trim', ids: ['input', 'pan'] },
        { key: 'quality', ids: ['oversample', 'channels', 'endless', 'order'] },
      ],
    },
    {
      key: 'bands',
      clusters: [
        {
          key: 'split',
          ids: [
            'bands',
            'crossover1',
            'crossover2',
            'crossover3',
            'crossover4',
            'crossover5',
            'slope',
            'crossover_mode',
          ],
        },
      ],
      pages: [
        {
          key: 'band',
          count: 6,
          patterns: [
            'band#_style',
            'band#_drive',
            'band#_mix',
            'band#_level',
            'band#_on',
            'band#_solo',
            'band#_mute',
            'band#_feedback',
            'band#_feedback_freq',
            'band#_dynamics',
            'band#_bass',
            'band#_mid',
            'band#_treble',
            'band#_presence',
            'band#_drive_balance',
            'band#_balance',
            'band#_style_b',
            'band#_style_c',
            'band#_style_d',
            'band#_blend_x',
            'band#_blend_y',
            'band#_character',
            'band#_tilt',
            'band#_tilt_freq',
          ],
        },
      ],
    },
    {
      key: 'colour',
      clusters: [
        {
          key: 'convolution',
          ids: [
            'convolution',
            'convolution_mix',
            'convolution_x',
            'convolution_y',
            'convolution_width',
          ],
        },
        {
          key: 'filter',
          ids: ['filter_on', 'filter_cutoff', 'filter_resonance', 'filter_drive'],
        },
        { key: 'air', ids: ['air', 'air_body', 'air_top', 'air_link'] },
      ],
    },
    { key: 'modulation', pages: MATRIX },
  ],
};

/** One of the modelled synth's four envelopes, as a section: its shape, then how it answers. */
function envelopeSection(key: string, name: string): Section {
  const id = (control: string) => `env_${name}_${control}`;
  return {
    key,
    clusters: [
      { key: 'envelope', ids: ['on', 'depth', 'shape_a', 'shape_b', 'morph'].map(id) },
      { key: 'response', ids: ['scale', 'velocity', 'key', 'sync', 'trigger'].map(id) },
    ],
  };
}

/**
 * ⛔⛔ **Wavelyne Modelled Synth, and every factory instrument** — 47 controls: its engine, its
 * macros large, and its four envelopes a tab each. ⚠ The 248 factory instruments are this
 * device with a patch installed, each under its own type: they wear this look by having exactly
 * its controls ([`lookFor`]).
 */
export const MODELLED_SYNTH: Look = {
  type: 'modelled_synth',
  family: 'instrument',
  head: ['engine'],
  switches: [],
  main: [
    { id: 'glide' },
    { id: 'output' },
    { id: 'macro_reverb' },
    { id: 'macro_delay' },
    { id: 'macro_drive' },
    { id: 'macro_pitch' },
  ],
  sections: [
    envelopeSection('volume', 'amp'),
    envelopeSection('filter', 'filter'),
    envelopeSection('pitch', 'pitch'),
    envelopeSection('pan', 'pan'),
  ],
};

/** ⛔⛔ **Wavelyne Siren** — 35 controls: its sweep large; its pitch, its envelopes, its pattern. */
export const SIREN: Look = {
  type: 'siren',
  family: 'instrument',
  head: ['type', 'shape'],
  switches: [],
  main: [
    { id: 'range' },
    { id: 'rate' },
    { id: 'spin_down' },
    { id: 'glide' },
    { id: 'tone' },
    { id: 'level' },
  ],
  sections: [
    {
      key: 'pitch',
      clusters: [
        {
          key: 'pitch',
          ids: ['rotor', 'mode', 'glide_mode', 'interval', 'pitch_env', 'pitch_env_time'],
        },
        {
          key: 'movement',
          ids: [
            'lfo_shape',
            'sync',
            'lfo2_rate',
            'lfo2_shape',
            'lfo3_rate',
            'lfo3_shape',
            'mod_seq_rate',
          ],
        },
      ],
    },
    {
      key: 'envelopes',
      clusters: [
        { key: 'envelope', ids: ['attack', 'decay', 'sustain', 'release'] },
        {
          key: 'envelopeTwo',
          ids: ['env2_attack', 'env2_decay', 'env2_sustain', 'env2_release'],
        },
      ],
    },
    {
      key: 'pattern',
      clusters: [
        { key: 'pattern', ids: ['pattern', 'steps', 'pattern_rate', 'swing'] },
        { key: 'quality', ids: ['velocity', 'oversampling'] },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Storm** — 27 controls: the weather large, each part of it under its name. */
export const STORM: Look = {
  type: 'storm',
  family: 'instrument',
  head: ['root', 'scale'],
  switches: [],
  // ⚠ Its card carries the first four of its list (rain, storm, drop size, bubbles): they are
  // the main row's first four, so the card is the face in small.
  main: [
    { id: 'rain' },
    { id: 'storm' },
    { id: 'drop_size' },
    { id: 'bubbles' },
    { id: 'wind' },
    { id: 'level' },
  ],
  sections: [
    {
      key: 'controls',
      clusters: [
        { key: 'rain', ids: ['storm_curve', 'key_snap'] },
        { key: 'wind', ids: ['direction', 'gust', 'whistle'] },
        {
          key: 'thunder',
          ids: ['rumble', 'flash_rate', 'distance', 'crackle', 'strokes', 'echo'],
        },
        { key: 'air', ids: ['temperature', 'humidity'] },
      ],
    },
    {
      key: 'more',
      clusters: [
        { key: 'quality', ids: ['split', 'layer', 'quality', 'release', 'width', 'seed'] },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Drum Machine** — 35 controls: its sixteen pads one at a time, level and choke. */
export const DRUM_MACHINE: Look = {
  type: 'drum_machine',
  family: 'instrument',
  head: [],
  switches: [],
  main: [{ id: 'root' }, { id: 'choke_fade' }, { id: 'level' }],
  sections: [{ key: 'units', pages: [{ key: 'pad', count: 16, patterns: ['level#', 'choke#'] }] }],
};

/** ⛔⛔ **Wavelyne Sub** — 32 controls: its two subs' levels large, each sub's own under its name. */
export const SUB: Look = {
  type: 'sub',
  family: 'utility',
  head: ['character', 'quality'],
  switches: ['bypass'],
  main: [
    { id: 'sub1_gain' },
    { id: 'sub2_gain' },
    { id: 'tone' },
    { id: 'steady' },
    { id: 'blend' },
    { id: 'output' },
  ],
  sections: [
    {
      key: 'subs',
      clusters: [
        { key: 'subOne', ids: ['sub1_on', 'sub1_mode', 'sub1_freq', 'sub1_solo'] },
        { key: 'subTwo', ids: ['sub2_on', 'sub2_freq', 'sub2_width', 'sub2_solo'] },
        { key: 'envelope', ids: ['attack', 'decay', 'smooth', 'shift'] },
      ],
    },
    {
      key: 'output',
      clusters: [
        { key: 'cuts', ids: ['high_pass', 'low_pass', 'crossover'] },
        { key: 'trim', ids: ['input', 'polarity', 'stereo', 'low_mute'] },
        { key: 'quality', ids: ['oversample', 'resolution', 'align', 'readout'] },
      ],
    },
  ],
};

/** ⛔⛔ **Wavelyne Utility** — 19 controls: gain, balance and width large; the image behind them. */
export const UTILITY: Look = {
  type: 'utility',
  family: 'utility',
  head: [],
  switches: [],
  main: [{ id: 'gain' }, { id: 'balance' }, { id: 'width' }],
  sections: [
    {
      key: 'controls',
      clusters: [
        {
          key: 'image',
          ids: ['mono_below', 'mid_trim', 'side_trim', 'mid_pan', 'side_pan', 'ms_matrix'],
        },
        { key: 'phase', ids: ['invert_l', 'invert_r', 'rotate', 'swap', 'dc_filter'] },
        { key: 'stereo', ids: ['spread', 'spread_style', 'asymmetry', 'image_rotation'] },
        { key: 'trim', ids: ['meter_time'] },
      ],
    },
  ],
};

/** The drums a groove moves, as its controls name them. */
const GROOVE_DRUMS: readonly string[] = [
  'kick',
  'snare',
  'clap',
  'rim',
  'closed_hat',
  'open_hat',
  'ride',
  'crash',
  'low_tom',
  'mid_tom',
  'high_tom',
  'percussion',
];

/** ⛔⛔ **Wavelyne Groove** — 30 controls: its two feels, and each drum's push and depth. */
export const GROOVE: Look = {
  type: 'groove',
  family: 'note',
  head: ['feel_a', 'feel_b'],
  // ⚠ Its Between is a choice of two ways to move between the feels, not an on and off.
  switches: [],
  main: [{ id: 'blend' }, { id: 'depth' }],
  sections: [
    {
      key: 'controls',
      clusters: [
        {
          key: 'timing',
          ids: ['between', 'lookahead', ...GROOVE_DRUMS.map((drum) => `${drum}_offset`)],
        },
        { key: 'depth', ids: GROOVE_DRUMS.map((drum) => `${drum}_depth`) },
      ],
    },
  ],
};

/** ⛔ **The look faces, by device type** — what `DeviceRack` draws in a panel's body. */
export const LOOKS: Readonly<Record<string, Look>> = {
  reverb: REVERB,
  delay: DELAY,
  amp_head: AMP_HEAD,
  guitar_amp: GUITAR_AMP,
  cabinet: CABINET,
  channel_strip: CHANNEL_STRIP,
  program_eq: PROGRAM_EQ,
  tape_echo: TAPE_ECHO,
  dispersion_delay: DISPERSION_DELAY,
  doubler: DOUBLER,
  saturator: SATURATOR,
  modelled_synth: MODELLED_SYNTH,
  siren: SIREN,
  storm: STORM,
  drum_machine: DRUM_MACHINE,
  sub: SUB,
  utility: UTILITY,
  groove: GROOVE,
};

/** Each written look's controls as one sorted line, by its type: what a device is matched by. */
const SIGNATURES: ReadonlyMap<string, string> = new Map(
  Object.entries(LOOKS).map(([type, look]) => [[...placedIds(look)].sort().join(' '), type]),
);

/**
 * ⛔ **The look written for a device, if one is** — the one under its type, else **the one whose
 * controls are exactly its own**, worn under the device's own type. `undefined` for a device
 * nobody has written a look for (its look is worked out: `auto.ts`).
 *
 * ▶ The 248 factory instruments are Wavelyne Modelled Synth with a patch installed
 * (`registry::build` resolves `factory.cello` to its spec): each has the synth's 47 controls
 * under a type of its own. Looked up by type alone they had no written look, and the most
 * played devices in the product drew the worked-out one.
 */
export function lookFor(type: string, ids: readonly string[]): Look | undefined {
  const own = LOOKS[type];
  if (own !== undefined) return own;
  const twin = SIGNATURES.get([...ids].sort().join(' '));
  const written = twin === undefined ? undefined : LOOKS[twin];
  return written === undefined ? undefined : { ...written, type };
}

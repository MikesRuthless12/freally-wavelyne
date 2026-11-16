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

/** ⛔⛔ **Wavelyne Reverb** — 129 controls: its mode and era; size, decay, gap, tone and mix. */
export const REVERB: Look = {
  type: 'reverb',
  family: 'space',
  head: ['mode', 'era'],
  switches: ['freeze'],
  main: [{ id: 'size' }, { id: 'decay' }, { id: 'predelay' }, { id: 'damping' }, { id: 'mix' }],
  sections: [
    {
      key: 'space',
      clusters: [
        { key: 'decay', ids: ['decay_mode', 'decay_scale', 'attack'] },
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
          ids: ['early_pattern', 'early_size', 'early_feedback', 'reflection_spread', 'early_tone'],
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
        { key: 'gate', ids: ['auto_gate', 'gate_hold', 'gate_sync'] },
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

/** ⛔ **The look faces, by device type** — what `DeviceRack` draws in a panel's body. */
export const LOOKS: Readonly<Record<string, Look>> = {
  reverb: REVERB,
  delay: DELAY,
};

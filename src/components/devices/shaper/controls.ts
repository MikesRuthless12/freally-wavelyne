/**
 * ⛔⛔ **WHERE EACH OF WAVELYNE SHAPER'S 335 CONTROLS IS DRAWN** — TASK-654.
 *
 * Every control has exactly one place on the face (`controls.test.ts` reads the device's own
 * control table and holds it): the stack's on and off, the shown shaper's timing, triggers, bands
 * and follower, the kind's own controls, the bank, and the whole device's. ⚠ No React: read by the
 * face and asserted without mounting anything.
 */

/** ⛔ The eleven kinds, in their blocks' order — `controls::KIND_IDS`. */
export const KIND_IDS = [
  'volume',
  'pan',
  'width',
  'filter',
  'time',
  'noise',
  'crush',
  'drive',
  'pitch',
  'comb',
  'reverb',
] as const;

export type KindId = (typeof KIND_IDS)[number];

/** ⛔ Each shaper's own block, by the suffix after `<kind>_`, grouped as the face draws them. */
export const KIND_GROUPS = {
  /** The stack's own toggle. */
  stack: ['on'],
  /** How long a cycle is and where it starts — and how deep and wet it plays. */
  timing: ['sync', 'rate', 'phase', 'smoothing', 'depth', 'mix'],
  /** What restarts it. */
  triggers: ['trigger', 'loop', 'end'],
  /** One band or three. */
  bands: [
    'bands',
    'crossover_1',
    'crossover_2',
    'band_slope',
    'low_mix',
    'mid_mix',
    'high_mix',
    'band_solo',
  ],
  /** Its envelope follower. */
  follower: ['follow', 'follow_attack', 'follow_release', 'follow_mode'],
} as const;

/** ⛔ The whole device's controls, by the group they are drawn in. */
export const DEVICE_GROUPS = {
  triggers: [
    'trigger_divide',
    'trigger_steps',
    'detector',
    // ⛔ No `detector_source`: retired 2026-12-05 (the owner: no live patent); the detector hears
    // the side-chain only, never the track's own input.
    'detector_threshold',
    'detector_low_cut',
    'detector_high_cut',
    'detector_shift',
    'detector_hold',
    'listen',
  ],
  follower: [
    'follow_source',
    'follow_threshold',
    'follow_response',
    'follow_offset',
    'follow_range',
    'follow_rate',
    'follow_hold',
  ],
  bank: ['bank', 'bank_sync', 'bank_slot', 'bank_restart'],
  device: [
    'master_mix',
    'output',
    'swing',
    'pulse_width',
    'velocity_width',
    'note_transpose',
    'accent',
    'seed',
  ],
} as const;

/** ⛔ Each kind's own controls (after every block), in the order the face draws them. */
export const KIND_OWN: Readonly<Record<KindId, readonly string[]>> = {
  volume: [
    'volume_duck',
    'volume_duck_length',
    'volume_trim',
    'volume_attack',
    'volume_release',
    'volume_tension',
  ],
  pan: ['pan_law', 'pan_offset', 'pan_random', 'pan_delay', 'pan_delay_mix'],
  width: ['width_compensation'],
  filter: [
    'filter_type',
    'filter_slope',
    'filter_character',
    'filter_low',
    'filter_high',
    'filter_resonance',
    'filter_peak_gain',
    'filter_spread',
    'filter_drive',
    'filter_key_track',
    'filter_self_oscillation',
  ],
  time: ['half_time', 'half_time_fade', 'time_range', 'time_fade', 'time_quality'],
  noise: [
    'noise_type',
    'noise_mid_type',
    'noise_high_type',
    'noise_trim',
    'noise_pitch',
    'noise_low_cut',
    'noise_high_cut',
    'noise_mono',
    'noise_only',
  ],
  crush: [
    'crush_bits',
    'crush_sample_rate',
    'crush_bias',
    'crush_dither',
    'crush_jitter',
    'crush_darken',
    'crush_anti_alias',
  ],
  drive: [
    'drive_curve',
    'drive_gain',
    'drive_output',
    'drive_bias',
    'drive_tone',
    'drive_accent',
    'drive_expand',
  ],
  pitch: ['pitch_range', 'pitch_grain', 'pitch_snap'],
  comb: ['comb_mode', 'comb_range', 'comb_feedback', 'comb_spread'],
  // ⛔ No Reverb Size: retired 2026-12-05 (no live patent).
  reverb: ['reverb_decay', 'reverb_pre_delay', 'reverb_width', 'reverb_dry', 'reverb_clear'],
};

/** ⛔ A kind's control by the suffix of its block: `volume` + `sync` is `volume_sync`. */
export function kindParam(kind: string, suffix: string): string {
  return `${kind}_${suffix}`;
}

/** ⛔ **Every control id the face draws** — what the test compares with the device's table. */
export function everyDrawnId(): string[] {
  const ids: string[] = [];
  for (const kind of KIND_IDS) {
    for (const group of Object.values(KIND_GROUPS)) {
      for (const suffix of group) ids.push(kindParam(kind, suffix));
    }
    ids.push(...KIND_OWN[kind]);
  }
  for (const group of Object.values(DEVICE_GROUPS)) ids.push(...group);
  return ids;
}

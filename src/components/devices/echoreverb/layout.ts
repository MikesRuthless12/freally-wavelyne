/**
 * ⛔⛔ **WHERE EVERY CONTROL OF WAVELYNE ECHO REVERB SITS** — TASK-654 (the device, TASK-651):
 * an original layout, grouped the way a producer plays it.
 *
 * - **The head**: what the network IS (its mode, of twenty-two), how it shimmers, and the three
 *   switches a performance reaches for: Freeze, Input Mute and Mono Input.
 * - **The main controls**, large: Mix, Delay, Feedback and Density; the Delay's own timing
 *   (Sync, Dotted) beside it, because a delay's length is one decision.
 * - **The detail**, a section at a time behind a tab rail: the space, its motion, its shimmer,
 *   its swell, the pre-delay and its echoes, the cuts, the output.
 *
 * ⛔ Every control the device has sits in exactly one place (`echoreverb.test.tsx` holds the
 * layout against the device's own list, `controls.fixture.json`). ⚠ Data only: the labels are
 * `labels.ts`', the drawing the face's.
 */

/** A detail section — its label is `sectionLabel`'s. */
export type SectionKey =
  | 'space'
  | 'modulation'
  | 'shimmer'
  | 'swellFreeze'
  | 'preDelay'
  | 'cuts'
  | 'output';

export interface Section {
  readonly key: SectionKey;
  /** Its controls, in the order drawn. */
  readonly ids: readonly string[];
}

/** The head: the mode, the shimmer's way, and the performance switches. */
export const HEAD: readonly string[] = [
  'mode',
  'shimmer_mode',
  'freeze',
  'input_mute',
  'mono_input',
];

/** ⛔ The four a producer reaches for, drawn large. */
export const MAIN: readonly string[] = ['mix', 'delay', 'feedback', 'density'];

/** ⚠ The Delay's own timing, drawn beside it. */
export const DELAY_TIMING: readonly string[] = ['sync', 'dotted'];

/** ⛔ The detail, a section at a time. */
export const SECTIONS: readonly Section[] = [
  { key: 'space', ids: ['warp', 'width', 'colour'] },
  { key: 'modulation', ids: ['mod_rate', 'mod_depth'] },
  { key: 'shimmer', ids: ['shimmer', 'shimmer_pitch'] },
  { key: 'swellFreeze', ids: ['swell'] },
  {
    key: 'preDelay',
    ids: ['predelay', 'predelay_sync', 'predelay_feedback', 'echo_path'],
  },
  { key: 'cuts', ids: ['low_cut', 'high_cut', 'resonance'] },
  { key: 'output', ids: ['space_level'] },
];

/** ⛔ **Every control the layout places**, in the order a producer meets them. */
export function placedIds(): readonly string[] {
  return [
    ...HEAD,
    ...MAIN,
    ...DELAY_TIMING,
    ...SECTIONS.flatMap((section) => section.ids),
  ];
}

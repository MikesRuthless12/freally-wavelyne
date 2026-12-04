/**
 * What every table of `scripts/presets/amp-libraries.mjs` shares: a preset row, a macro, the
 * phrases the gate has, and the cut list.
 */

export { without } from '../m13b/row.mjs';

/**
 * One preset: its name (ours), the source phrase its job is for (`guitar`, `bass`, `vocal`,
 * `keys` …: the gate holds its level and its render there), its tags (type, genre, character — a
 * word or a list each), its quick controls, the controls it sets (every other at its default)
 * and, where the device keeps what a control cannot hold (the Guitar Amp's pedal order), that
 * data as base64.
 */
export const row = (name, phrase, kind, genre, character, macros, set, state = null) => ({
  name,
  phrase,
  kind,
  genre,
  character,
  macros,
  set,
  state,
});

/** A quick control: a label of ours over one of the device's controls. */
export const knob = (label, param) => ({ label, param });

/** ⛔ The source phrases the gate has (`crate::factory::Category`, kebab-case). */
export const PHRASES = new Set([
  'mix',
  'master',
  'vocal',
  'drums',
  'bass',
  'guitar',
  'keys',
  'low-end',
  'stereo',
]);

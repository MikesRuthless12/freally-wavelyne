/**
 * What every table of `scripts/presets/m13c-libraries.mjs` shares: a preset row and a macro.
 */

/**
 * One preset: its name (ours), the source phrase its job is for (`drums`, `bass`, `guitar`,
 * `vocal`, `keys`, `mix`, `master`, `low-end`: the gate holds its level and its render there), its
 * tags (type, genre, character — a word or a list each), its quick controls, the controls it sets
 * (every other at its default) and, where the device keeps what a control cannot hold (the
 * Saturator's drawn LFO steps and its convolution corners), that data as base64.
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

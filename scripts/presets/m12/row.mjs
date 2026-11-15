/**
 * What every M12 table shares (`scripts/presets/m12-libraries.mjs`): a preset row and a macro.
 */

/**
 * One preset: its name (ours), its tags (type, genre, character — a word or a list each), its
 * quick controls, and the controls it sets (every other at its default).
 */
export const row = (name, kind, genre, character, macros, set) => ({
  name,
  kind,
  genre,
  character,
  macros,
  set,
});

/** A quick control: a label of ours over one of the device's controls. */
export const knob = (label, param) => ({ label, param });

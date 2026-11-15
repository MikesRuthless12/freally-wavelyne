/**
 * What every table of `scripts/presets/m13b-libraries.mjs` shares: a preset row, a macro, and the
 * base64 a preset's device data is written in.
 */

/**
 * One preset: its name (ours), its tags (type, genre, character — a word or a list each), its
 * quick controls, the controls it sets (every other at its default) and, where the device keeps
 * what a control cannot hold (the Shaper's curves, the Stutter's patterns), that data as bytes.
 */
export const row = (name, kind, genre, character, macros, set, state = null) => ({
  name,
  kind,
  genre,
  character,
  macros,
  set,
  state,
});

/** A quick control: a label of ours over one of the device's controls. */
export const knob = (label, param) => ({ label, param });

/** ⛔ Bytes as padded base64 (RFC 4648), what `crate::factory` reads a preset's `state` from. */
export const base64 = (bytes) => Buffer.from(bytes).toString('base64');

/**
 * ⛔ **The presets the gate heard as another, taken out** — each named with the one it rendered as
 * (`[name, heard as]`), so the reason stays beside the cut. A name not in the table is refused:
 * a stale cut would hide nothing and say something false.
 */
export function without(presets, cuts) {
  const names = new Set(presets.map((preset) => preset.name));
  for (const [name] of cuts)
    if (!names.has(name)) throw new Error(`a cut names no preset: ${name}`);
  const cut = new Set(cuts.map(([name]) => name));
  return presets.filter((preset) => !cut.has(preset.name));
}

/** A small seeded random walk (xorshift32), so a composed table is the same table every run. */
export function dice(seed) {
  let s = seed >>> 0 || 0x9e3779b9;
  return () => {
    s ^= s << 13;
    s >>>= 0;
    s ^= s >>> 17;
    s ^= s << 5;
    s >>>= 0;
    return s / 0x1_0000_0000;
  };
}

/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `multiband`, `de_esser`, `gate`, `smart_gate`, `transient_shaper` — Phase M12's band and
 *   gate devices (TASK-635): each its device now and every control, detail behind tabs.
 * - `eq`, `resonance`, `compressor`, `bus_compressor`, `limiter` — TASK-635's flagship faces
 *   (`m12faces/`): the main controls large and first, the detail behind tabs, and Wavelyne EQ's
 *   498 one band at a time.
 * - `tape`, `clipper`, `chorus`, `phaser`, `flanger`, `filter` — Phase M13's six (TASK-654), each
 *   from its layout in `flagship/`: the head, the main controls large, the detail behind tabs.
 * - `voice_changer`, `reverb`, `plate`, `room` — TASK-654's faces (`m13b/`): the head, the main
 *   controls large, the detail behind a tab rail, an equaliser one band at a time.
 * - `wavetable` — Wavelyne Wavetable (TASK-674): every one of its controls in its own sections
 *   (sources, shape, motion, sequence, tuning, effects, global), one source, envelope and LFO at
 *   a time, the macros in its dock (`wavetable/layout.ts`, held by `layout.test.ts`).
 * - `echo_reverb` — Wavelyne Echo Reverb (TASK-654, `echoreverb/`): the head, the four main
 *   controls large, the detail behind a tab rail.
 * - `shaper` — Wavelyne Shaper (TASK-654): its 335 controls, the stack's switches beside each
 *   shaper and the rest behind tabs, the shown shaper's at a time.
 * - `pitch_delay`, `lo_fi`, `stutter` — Wavelyne Pitch Delay, Lo-Fi and Stutter (TASK-654,
 *   `m13c/`): the main controls large, the rest a section at a time.
 * - `delay` (and `reverb`, now drawn by it) — TASK-679C's look (`look/`): the picture from the
 *   engine, the main row, every other control in titled sections.
 *
 * ⛔ TASK-679C: every one of these but the two the look draws whole is drawn in the look's frame
 * (`look/OwnFrame.tsx`, `look/wears.ts`'s `inTheFrame`): its face in its panel's body, the look's
 * display over it, each control a cell of the look's grid.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set([
  'grain_layers',
  'multiband',
  'de_esser',
  'gate',
  'smart_gate',
  'transient_shaper',
  'eq',
  'resonance',
  'compressor',
  'bus_compressor',
  'limiter',
  'tape',
  'clipper',
  'chorus',
  'phaser',
  'flanger',
  'filter',
  'voice_changer',
  'reverb',
  'plate',
  'room',
  'wavetable',
  'echo_reverb',
  'shaper',
  'pitch_delay',
  'lo_fi',
  'stutter',
  'delay',
]);

/**
 * ⛔ **The devices whose faces draw their own picture** — TASK-635: the panel's generic one
 * (`DeviceFace`: the curve, the level curve and trace, the spectrum) is not drawn above them as
 * a second copy of what their face measures. ⚠ Each such face shows itself to the engine
 * (`useLiveFace`), as the generic picture would have.
 */
export const OWN_PICTURE: ReadonlySet<string> = new Set([
  'eq',
  'resonance',
  'compressor',
  'bus_compressor',
  'limiter',
]);

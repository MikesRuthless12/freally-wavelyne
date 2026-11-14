/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `eq`, `resonance`, `compressor`, `bus_compressor`, `limiter` — TASK-635's flagship faces
 *   (`flagship/`): the main controls large and first, the detail behind tabs, and Wavelyne EQ's
 *   498 one band at a time.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set([
  'grain_layers',
  'eq',
  'resonance',
  'compressor',
  'bus_compressor',
  'limiter',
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

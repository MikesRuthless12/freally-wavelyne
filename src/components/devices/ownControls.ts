/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `tape`, `clipper`, `chorus`, `phaser`, `flanger`, `filter` — Phase M13's six (TASK-654), each
 *   from its layout in `flagship/`: the head, the main controls large, the detail behind tabs.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set([
  'grain_layers',
  'tape',
  'clipper',
  'chorus',
  'phaser',
  'flanger',
  'filter',
]);

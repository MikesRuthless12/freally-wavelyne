/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `pitch_delay`, `lo_fi`, `stutter` — Wavelyne Pitch Delay, Lo-Fi and Stutter (TASK-654,
 *   `m13c/`): the main controls large, the rest a section at a time.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set([
  'grain_layers',
  'pitch_delay',
  'lo_fi',
  'stutter',
]);

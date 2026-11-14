/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `multiband`, `de_esser`, `gate`, `smart_gate`, `transient_shaper` — Phase M12's band and
 *   gate devices (TASK-635): each its device now and every control, detail behind tabs.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set([
  'grain_layers',
  'multiband',
  'de_esser',
  'gate',
  'smart_gate',
  'transient_shaper',
]);

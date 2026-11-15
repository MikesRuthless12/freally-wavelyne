/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `shaper` — Wavelyne Shaper (TASK-654): its 335 controls, the stack's switches beside each
 *   shaper and the rest behind tabs, the shown shaper's at a time.
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set(['grain_layers', 'shaper']);

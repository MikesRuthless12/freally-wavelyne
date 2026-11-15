/**
 * ⛔ **The devices whose faces draw every control themselves** — so the panel's generic grid
 * is not drawn under them as a second copy of each. ⚠ No React: read by `DevicePanel` and
 * asserted without mounting anything.
 *
 * - `grain_layers` — Wavelyne Grain Layers (TASK-465): its 199 controls in its own groups,
 *   a layer, an LFO and an envelope at a time, the matrix behind a tab.
 * - `wavetable` — Wavelyne Wavetable (TASK-674): every one of its controls in its own sections
 *   (sources, shape, motion, sequence, tuning, effects, global), one source, envelope and LFO at
 *   a time, the macros in its dock (`wavetable/layout.ts`, held by `layout.test.ts`).
 */
export const OWN_CONTROLS: ReadonlySet<string> = new Set(['grain_layers', 'wavetable']);

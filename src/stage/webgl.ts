/**
 * ⛔ **Whether this window can draw WebGL2 at all** — Handscore's FR-045 fallback asks first.
 *
 * ▶ Freally Handscore's `webgl2Available`, which lived in `scene/Stage.ts`. ⛔ It moved out in
 * Phase M3 (TASK-371) because the view asks it **before** the stage loads: kept in `Stage.ts`, the
 * question alone would bring three into the page, and a window with no WebGL2 would pay for an
 * engine it can never use (`lazy.test.ts`).
 */
export function webgl2Available(): boolean {
  try {
    const gl = document.createElement('canvas').getContext('webgl2');
    // A probe: its context is let go at once, not left for the collector.
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
    return gl !== null;
  } catch {
    return false;
  }
}

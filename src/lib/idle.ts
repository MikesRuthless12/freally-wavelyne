/**
 * ⛔ **LONG WORK AT AN IDLE MOMENT, AND NEVER WHILE THE SONG PLAYS** — Phase M4 (TASK-397; the
 * `/simplify` pass's EFF#4): an engraving is one long task (four 16-bar sheets in ~100 ms, 200 bars
 * in ~300 ms), and a song playing has a playhead, a stage and meters to draw every frame. The
 * Sheets panel's desk (`components/sheets/engraving.ts`) and the stage's music desk (`StageView`)
 * both wait here.
 */

/** How long to wait before looking again while the song plays (ms). */
export const PLAYING_RETRY_MS = 500;

/** `run` when the page is idle (where the engine has no idle callback, a moment later). */
export function whenIdle(run: () => void, ms = 0): () => void {
  if (ms === 0 && typeof window.requestIdleCallback === 'function') {
    const id = window.requestIdleCallback(run, { timeout: 2000 });
    return () => window.cancelIdleCallback(id);
  }
  const id = window.setTimeout(run, Math.max(ms, 16));
  return () => window.clearTimeout(id);
}

/**
 * ⛔ **`run` at the next idle moment while `playing()` says the song is still** — looked at again
 * every [`PLAYING_RETRY_MS`] while it plays. Call what it returns to call it off.
 */
export function whenStill(run: () => void, playing: () => boolean): () => void {
  let cancel = () => {};
  let off = false;
  const turn = () => {
    if (off) return;
    if (playing()) cancel = whenIdle(() => (cancel = whenIdle(turn)), PLAYING_RETRY_MS);
    else run();
  };
  cancel = whenIdle(turn);
  return () => {
    off = true;
    cancel();
  };
}

/**
 * The Masking Radar's store — TASK-123, FR-037, § F-16.
 *
 * ⛔⛔ **NOTHING IS COMPUTED HERE.** The arithmetic is
 * `ronin_dsp::analysis::masking`, stepped on its own thread; this asks for the
 * matrix that thread last produced. A second opinion in TypeScript would be the
 * first thing to disagree with the first — the same rule
 * `state/lyrics.ts` follows about the playhead.
 *
 * ⛔ **It polls, and it polls slowly, and both are deliberate.** The radar is
 * *not* on the meter snapshot: the snapshot is read on the frame loop sixty
 * times a second, and a matrix of pair-band scores does not change meaningfully
 * inside a second — § F-16 smooths it over one. Putting it there would cost
 * sixty reads a second to redraw the same cells. ⚠ And the poll runs **only
 * while the panel is open**: `watchMasking` starts on the toggle and stops with
 * it, so a producer who never opens the Radar pays nothing at all.
 */

import { create } from 'zustand';

import type { MaskingView } from '../bindings/MaskingView';
import { callBackend } from '../lib/backend';

/**
 * ⚠ Twice the analysis thread's own tick. Polling faster cannot produce a newer
 * answer — the worker steps ten times a second — and would only add IPC.
 */
const POLL_MS = 200;

interface MaskingStore {
  /** The matrix, or `null` before the first answer. */
  view: MaskingView | null;
  /** Whether the producer has asked for it. */
  on: boolean;
}

export const useMasking = create<MaskingStore>(() => ({ view: null, on: false }));

/** Test seam: puts the store back the way it starts. */
export function resetMaskingForTest(): void {
  stopWatching();
  useMasking.setState({ view: null, on: false });
}

let timer: ReturnType<typeof setInterval> | null = null;

function stopWatching(): void {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

/**
 * ⛔ **Turns the radar on or off, and starts or stops the poll with it.**
 *
 * ▶ The backend builds its analysers on the way on and drops them on the way
 * off, so "off" really is off — § F-16's *"off by default, because it costs
 * CPU"* is a property of the process, not a hidden checkbox.
 */
export async function enableMasking(on: boolean): Promise<void> {
  const view = await callBackend<MaskingView>('masking_enable', { on });
  useMasking.setState({ on, view: view ?? null });
  stopWatching();
  if (!on) return;
  timer = setInterval(() => {
    void (async () => {
      const next = await callBackend<MaskingView>('masking_state');
      // ⚠ `undefined` means there is no backend — a browser-only render. Leaving
      // the last answer up beats blanking the panel on every tick.
      if (next !== undefined) useMasking.setState({ view: next });
    })();
  }, POLL_MS);
}

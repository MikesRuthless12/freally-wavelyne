/**
 * The master loudness store — TASK-124, FR-035, § F-17.
 *
 * ⛔⛔ **NOTHING IS COMPUTED HERE.** BS.1770-4 is
 * `ronin_dsp::analysis::loudness` and `ronin_dsp::level`, stepped on its own
 * thread. This asks for the figures that thread last produced. § F-17: *"never
 * let the meter and the number disagree — one source, one reader."*
 *
 * ⛔ **It polls only while the panel is open.** A producer who never opens
 * Loudness pays nothing: the tap bank stays off, no analysers exist, and no
 * interval runs.
 */

import { create } from 'zustand';

import type { LoudnessView } from '../bindings/LoudnessView';
import { callBackend } from '../lib/backend';

/**
 * ⚠ Four times a second. The meter thread ticks at ten; a producer riding a
 * master reads the short-term figure, which moves over three seconds, so faster
 * polling would only add IPC to redraw the same number.
 */
const POLL_MS = 250;

interface LoudnessStore {
  view: LoudnessView | null;
  on: boolean;
}

export const useLoudness = create<LoudnessStore>(() => ({ view: null, on: false }));

/** Test seam: puts the store back the way it starts. */
export function resetLoudnessForTest(): void {
  stopWatching();
  useLoudness.setState({ view: null, on: false });
}

let timer: ReturnType<typeof setInterval> | null = null;

function stopWatching(): void {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

/**
 * ⛔ **Turns the master measurement on or off.**
 *
 * ⚠ `slot` is the master strip's own meter slot, passed rather than guessed —
 * the mixer is already drawing it, and a backend that picked a channel itself
 * could label a track "master" with total confidence.
 */
export async function enableLoudness(on: boolean, slot: number): Promise<void> {
  const view = await callBackend<LoudnessView>('loudness_enable', { on, slot });
  useLoudness.setState({ on, view: view ?? null });
  stopWatching();
  if (!on) return;
  timer = setInterval(() => {
    void (async () => {
      const next = await callBackend<LoudnessView>('loudness_state');
      if (next !== undefined) useLoudness.setState({ view: next });
    })();
  }, POLL_MS);
}

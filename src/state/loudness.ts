/**
 * The master loudness store — TASK-124, FR-035, § F-17.
 *
 * ⛔⛔ **NOTHING IS COMPUTED HERE.** BS.1770-5 is `wavelyne_studio::loudness`
 * (the one meter since TASK-411, the masters' and the Spec Gate's too), stepped
 * on its own thread. This asks for the figures that thread has folded. § F-17:
 * *"never let the meter and the number disagree — one source, one reader."*
 *
 * ⚠ The lifecycle is [`polledPanel`], shared with the Masking Radar. This file
 * is the three facts that differ, plus the master's slot.
 */

import { polledPanel } from './polled';

import type { LoudnessView } from '../bindings/LoudnessView';

/**
 * ⚠ Four times a second. The meter thread ticks at ten; a producer riding a
 * master reads the short-term figure, which moves over three seconds, so faster
 * polling would only add IPC to redraw the same number.
 */
const POLL_MS = 250;

const panel = polledPanel<LoudnessView>('loudness_enable', 'loudness_state', POLL_MS);

/** The figures, and whether the meter is running. */
export const useLoudness = panel.use;

/**
 * ⛔ **Turns the master measurement on or off.**
 *
 * ⚠ `slot` is the master strip's own meter slot, passed rather than guessed —
 * the mixer is already drawing it, and a backend that picked a channel itself
 * could label a track "master" with total confidence.
 */
export async function enableLoudness(on: boolean, slot: number): Promise<void> {
  await panel.enable(on, { slot });
}

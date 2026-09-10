/**
 * The Masking Radar's store — TASK-123, FR-037, § F-16.
 *
 * ⛔⛔ **NOTHING IS COMPUTED HERE.** The arithmetic is
 * `wavelyne_dsp::analysis::masking`, stepped on its own thread; this asks for the
 * matrix that thread's scores reduce to. A second opinion in TypeScript would be
 * the first thing to disagree with the first — the same rule `state/lyrics.ts`
 * follows about the playhead.
 *
 * ⚠ The lifecycle — the interval, the stale-reply guard, trusting the backend's
 * own `on` — is [`polledPanel`]. This file is the three facts that differ.
 */

import { polledPanel } from './polled';

import type { MaskingView } from '../bindings/MaskingView';

/**
 * ⚠ Twice the analysis thread's own tick. Polling faster cannot produce a newer
 * answer — the worker steps ten times a second — and would only add IPC.
 */
const POLL_MS = 200;

const panel = polledPanel<MaskingView>('masking_enable', 'masking_state', POLL_MS);

/** The matrix, and whether the radar is running. */
export const useMasking = panel.use;

/**
 * ⛔ **Turns the radar on or off, and starts or stops the poll with it.**
 *
 * ▶ The backend builds its analysers on the way on and drops them on the way
 * off, so "off" really is off — § F-16's *"off by default, because it costs
 * CPU"* is a property of the process, not a hidden checkbox.
 */
export async function enableMasking(on: boolean): Promise<void> {
  await panel.enable(on);
}

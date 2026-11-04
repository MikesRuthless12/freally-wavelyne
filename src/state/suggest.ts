/**
 * ⛔⛔ **A SUGGESTION ON EVERY CARD — THE PAGE'S SIDE OF THE SEAM** — Phase M6,
 * TASK-420 (FR-128).
 *
 * ▶ *"Each card measures what it is given and suggests, with Apply."* The
 * measuring is Rust's (`wavelyne_app::suggest`): what arrives at the card is
 * rendered offline and read by the card's written rule — **by rule and
 * measurement, no model** — so the same mix gives the same suggestion every
 * time. This file asks for one and applies one; it never computes a setting
 * itself (a second answer to a question that already has one).
 *
 * ⛔ **Nothing changes until Apply**, and Apply is ONE `Operation` (one press of
 * undo), refused in words when the device or the track has gone.
 */

import { callBackendResult } from '../lib/backend';

import type { Applied } from '../bindings/Applied';
import type { Suggestion } from '../bindings/Suggestion';

import { commitSeam } from './commit';
import { openDevicePanel, refuseRack } from './plugins';

/** What a measurement answers: the suggestion, or the backend's sentence. */
export type Suggested = Suggestion | string;

/** ⚠ What a suggestion says when there is no engine here to ask. */
const NO_ENGINE = 'Wavelyne could not listen to this here. Nothing has changed.';

/** The changes a suggestion's Apply sends: each control and where it goes. */
export function changesOf(suggestion: Suggestion): Applied[] {
  return suggestion.changes.map((change) => ({ id: change.id, value: change.to }));
}

/** A measuring command's answer: the suggestion, or the backend's sentence. */
async function suggested(command: string, args: Record<string, unknown>): Promise<Suggested> {
  const answer = await callBackendResult<Suggestion>(command, args);
  if (answer.error !== undefined) return answer.error;
  return answer.value ?? NO_ENGINE;
}

/** ⛔ **A card's suggestion** — measured from what arrives at it. Changes nothing. */
export function suggestDevice(track: string, device: string): Promise<Suggested> {
  return suggested('device_suggest', { track, device });
}

/** ⛔⛔ **A card's suggestion, applied** — one undo step; the panel re-read. */
export async function applyDeviceSuggestion(
  track: string,
  device: string,
  suggestion: Suggestion,
): Promise<boolean> {
  const done = await commitSeam(
    'device_apply_suggestion',
    { track, device, changes: changesOf(suggestion) },
    refuseRack,
  );
  if (done) await openDevicePanel(track, device);
  return done;
}

/** ⛔ **The strip's knobs, suggested** — Low, High and the compressor. Changes nothing. */
export function suggestStrip(track: string): Promise<Suggested> {
  return suggested('strip_suggest', { track });
}

/** ⛔⛔ **The strip's suggestion, applied** — one undo step. */
export async function applyStripSuggestion(
  track: string,
  suggestion: Suggestion,
): Promise<boolean> {
  return commitSeam(
    'strip_apply_suggestion',
    { track, changes: changesOf(suggestion) },
    refuseRack,
  );
}

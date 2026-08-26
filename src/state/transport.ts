/**
 * The transport, and the take it writes.
 *
 * ⛔ **Every field here is what the engine reported, never what was asked
 * for.** `AudioStatus.transport` is published by the audio thread after the
 * block that acted on the request, so a button lights when the engine agrees it
 * is recording — not when the click happened. Build Philosophy §5: a UI drawing
 * its own request is a UI that lies for one block, and the block it lies in is
 * the one a producer is listening to.
 *
 * ⚠ **Record is two operations and they are ordered.** `record_start` opens the
 * file first and can fail — an unwritable folder, a disk with nothing left —
 * and only then does the transport roll. Rolling first and opening second is
 * how a performance happens with nowhere to put it.
 */

import { create } from 'zustand';

import type { RecordStatus } from '../bindings/RecordStatus';
import { callBackend, callBackendResult } from '../lib/backend';

interface Store {
  /** ⛔ What the last recording command answered, if it refused. */
  readonly error: string | null;
  /** What the recorder is doing, as the seam last reported it. */
  readonly record: RecordStatus | null;
}

export const useTransport = create<Store>(() => ({ error: null, record: null }));

/** Reads the recorder back. ⚠ Cheap; the status bar polls it. */
export async function refreshRecord(): Promise<void> {
  const status = await callBackend<RecordStatus>('record_status');
  if (status === undefined) return;
  useTransport.setState({ record: status });
}

/** Rolls. */
export async function play(): Promise<void> {
  await callBackend('transport_play');
}

/**
 * Stops, and closes the take if one is open.
 *
 * ⚠ **The transport stops first.** Closing the file while the engine is still
 * writing into the ring means the writer is chasing a producer that has not
 * stopped producing — the take's own tail is what it would lose.
 */
export async function stop(): Promise<void> {
  await callBackend('transport_stop');
  await callBackend('record_stop');
  await refreshRecord();
}

/**
 * Opens a take and rolls.
 *
 * ⛔ **The file is opened BEFORE the transport moves**, so an unwritable folder
 * is "choose another folder" rather than "that performance is gone". If
 * `record_start` refuses, nothing rolls and the reason is shown.
 */
export async function record(): Promise<void> {
  const { value, error } = await callBackendResult<string>('record_start');
  if (error !== undefined) {
    // ⛔ **Nothing rolls, and the reason is shown.** "No writable takes
    // folder" is a sentence a producer can act on; a Record button that
    // silently does nothing is not.
    useTransport.setState({ error });
    return;
  }
  if (value === undefined) {
    // ⚠ No backend at all — a browser or Playwright. Not an error.
    useTransport.setState({ error: null });
    return;
  }
  await callBackend('transport_record');
  useTransport.setState({ error: null });
  await refreshRecord();
}

/**
 * Arms a strip, or disarms it.
 *
 * ⚠ **One strip at a time in Phase 2**, because the engine takes one tap.
 * Arming a second disarms the first, and the rack redraws to say so.
 */
export async function setArmed(channel: number, armed: boolean): Promise<void> {
  await callBackend('record_arm', { channel, armed });
  await refreshRecord();
}

/** ⚠ Records why a command refused, for the strip to show. */
export function setTransportError(error: string | null): void {
  useTransport.setState({ error });
}

/** ⚠ Tests only. */
export function resetTransportForTest(): void {
  useTransport.setState({ error: null, record: null });
}

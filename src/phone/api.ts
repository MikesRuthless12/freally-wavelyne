/**
 * ⛔⛔ **MIXSIR'S SEAM** — TASK-437. One function per command of
 * `src-tauri/src/phone.rs`, typed by the binding the Rust generates, so the page
 * and the backend cannot disagree about a pairing's shape.
 *
 * ⛔ **The page never names a path, a port or a secret.** It asks for a pairing
 * and draws what comes back: the URL, its QR's modules, and the parts the phone
 * will see. A refusal is a catalogue key, said in the producer's language by
 * `callBackendResult` (`lib/refusal.ts`).
 */

import { callBackendResult, type BackendResult } from '../lib/backend';

import type { PhonePairing } from '../bindings/PhonePairing';

/** ⛔ *Send to my phone*: the render, the sidecar, and the pairing once it serves. */
export function pairPhone(): Promise<BackendResult<PhonePairing>> {
  return callBackendResult<PhonePairing>('phone_pair');
}

/** ⛔ Stop sending: the sidecar ends and the QR is dead. */
export function stopPhone(): Promise<BackendResult<null>> {
  return callBackendResult<null>('phone_stop');
}

/** The pairing while its sidecar serves, or `null` — five bad tokens end it from the inside. */
export function phoneState(): Promise<BackendResult<PhonePairing | null>> {
  return callBackendResult<PhonePairing | null>('phone_state');
}

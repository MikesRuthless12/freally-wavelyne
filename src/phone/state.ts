/**
 * ⛔⛔ **WHERE THE PHONE'S PAIRING IS** — TASK-437. One store, so the section
 * shows the same thing when the Room panel is closed and opened again in the
 * middle of a render (the render goes on in Rust either way).
 *
 * | Phase | What it means | The LED |
 * |---|---|---|
 * | `idle` | Nothing is being sent: never paired, stopped, or ended | off, *Stopped* |
 * | `rendering` | *Send to my phone* was pressed and has not answered | lit, *Rendering…* |
 * | `ready` | The sidecar serves this pairing | lit, *Ready on your network* |
 *
 * ⚠ **Only the newest press counts.** A second press while one renders is
 * refused by the key (disabled), but a stale answer — a pairing replaced in
 * Rust before it finished — must still never overwrite a newer one, so every
 * answer is matched to the press that asked for it.
 */

import { create } from 'zustand';

import type { PhonePairing } from '../bindings/PhonePairing';

import { pairPhone, phoneState, stopPhone } from './api';

export type PhonePhase = 'idle' | 'rendering' | 'ready';

interface PhoneStore {
  readonly phase: PhonePhase;
  /** ⚠ Present only while `ready`: the URL, the QR and the parts. */
  readonly pairing: PhonePairing | null;
  /** Why the last press did not pair, already in the producer's language. */
  readonly refusal: string | null;
}

const IDLE: PhoneStore = { phase: 'idle', pairing: null, refusal: null };

export const usePhone = create<PhoneStore>(() => IDLE);

/** ⚠ Which press is the newest; an answer to an older one is dropped. */
let press = 0;

/** ⛔ **Send to my phone.** Renders, starts the sidecar and shows the QR once it serves. */
export async function sendToPhone(): Promise<void> {
  press += 1;
  const mine = press;
  usePhone.setState({ phase: 'rendering', pairing: null, refusal: null });
  const answer = await pairPhone();
  if (mine !== press) return;
  if (answer.value !== undefined) {
    usePhone.setState({ phase: 'ready', pairing: answer.value, refusal: null });
  } else {
    // ⚠ No value and no error is "no backend" (a browser): back to idle, said by nothing.
    usePhone.setState({ phase: 'idle', pairing: null, refusal: answer.error ?? null });
  }
}

/** ⛔ **Stop.** The sidecar ends, the QR goes, and any render in flight is no longer awaited. */
export async function stopSending(): Promise<void> {
  press += 1;
  usePhone.setState(IDLE);
  await stopPhone();
}

/**
 * ⛔ **What Rust says is being served.**
 *
 * - `'learn'` — as the section opens: a pairing Rust still serves is shown (a window reloaded
 *   under a running sidecar), and one it does not is not.
 * - `'still'` — while a QR is on screen: ⚠ it can only END one, so a pairing that ended from the
 *   inside (five bad tokens, a sidecar that died) shows as *Stopped* instead of a QR that leads
 *   nowhere — and an answer that left Rust before a *Stop* can never bring a QR back.
 *
 * ⚠ Never while a press is rendering (Rust has no pairing to report until it answers), and an
 * answer to an ask older than the newest press or stop is dropped. No answer at all (no backend)
 * says nothing.
 */
export async function checkPhone(mode: 'learn' | 'still'): Promise<void> {
  if (usePhone.getState().phase === 'rendering') return;
  const asked = press;
  const answer = await phoneState();
  if (asked !== press || usePhone.getState().phase === 'rendering') return;
  if (answer.value === undefined) return;
  const phase = usePhone.getState().phase;
  if (answer.value === null) {
    if (phase === 'ready') usePhone.setState({ phase: 'idle', pairing: null });
    return;
  }
  if (mode === 'learn' && phase === 'idle') {
    usePhone.setState({ phase: 'ready', pairing: answer.value, refusal: null });
  }
}

/** ⚠ For a test that needs the store not to leak between cases. */
export function resetPhoneForTest(): void {
  press = 0;
  usePhone.setState(IDLE);
}

/**
 * What the engine is doing, polled for the status strip.
 *
 * ⛔ **Everything here is what happened, not what was asked for.** `Controls` in
 * Rust publishes rather than echoes — Build Philosophy §5 — so the position, the
 * xrun count and the device name are all facts the audio thread reported.
 *
 * ⚠ **Once a second, not at frame rate.** A device name and an xrun count do not
 * change 60 times a second, and this goes through `invoke` — which the meters
 * deliberately do not (`meterBridge.ts`). Polling a JSON command at frame rate
 * is exactly the load the meter path exists to avoid; there is no reason to
 * introduce it here for numbers that change once an hour.
 */

import { create } from 'zustand';

import type { AudioStatus } from '../bindings/AudioStatus';
import { callBackend } from '../lib/backend';
import { isPanelAwake } from './panels';

interface Store {
  /** `null` until the first read answers, and outside Tauri for ever. */
  readonly status: AudioStatus | null;
}

export const useAudioStatus = create<Store>(() => ({ status: null }));

/** How often the strip asks. See the module comment for why it is not faster. */
const POLL_MS = 1_000;

let timer: ReturnType<typeof setInterval> | undefined;
let watchers = 0;

// ⚠ **`refreshAudio` was here and is gone — 2026-09-15, the whole-tree sweep.**
//
// ▶ It existed because *"a poll is the wrong latency for a button press"*: at a
// one-second poll, Play stayed unlit for up to a second after it was pressed.
// ⛔ That problem is real and it is **already solved, better, somewhere else**:
// `state/transport.ts`'s `absorb` writes `useAudioStatus` straight from the
// `TransportState` every press returns, so the store is current the moment the
// command answers. ⚠ Nothing had called `refreshAudio` since.
//
// ⛔ A superseded function whose doc comment still argues for its own existence
// is worse than no function: the next reader believes the reason.

async function read(): Promise<void> {
  const status = await callBackend<AudioStatus>('audio_status');
  if (status !== undefined) useAudioStatus.setState({ status });
}

/**
 * Starts polling until the returned function is called.
 *
 * ⚠ Reference-counted, so two components showing engine state do not have the
 * first to unmount stop the poll for the other.
 */
export function watchAudio(): () => void {
  watchers += 1;
  if (timer === undefined) {
    void read();
    // ⛔ TASK-679D (L6): nothing asked while this window is out of sight — a
    // hidden panel window lives on by design, and this ran in every one of them.
    timer = setInterval(() => {
      if (isPanelAwake()) void read();
    }, POLL_MS);
  }
  return () => {
    watchers -= 1;
    if (watchers <= 0 && timer !== undefined) {
      clearInterval(timer);
      timer = undefined;
      watchers = 0;
    }
  };
}

/**
 * Asks the engine to close and reopen the device.
 *
 * ⚠ It reports nothing back on purpose: opening a device takes as long as the
 * driver takes, and the outcome arrives through the next poll — which is where
 * every other fact about the engine already comes from.
 */
export async function reopenDevice(): Promise<void> {
  await callBackend('audio_reopen');
  await read();
}

/**
 * ⛔⛔ **PUT THE DROPOUT COUNT BACK TO ZERO.**
 *
 * ▶ Wiring review, 2026-09-17. `audio_clear_xruns` was declared, registered
 * and handled, and **nothing called it**: the status bar showed the count — and
 * shows it *"never smoothed and never hidden at zero"*, deliberately — with no
 * way to reset it.
 *
 * ⛔ **Which made the readout worth less the longer a session ran.** A producer
 * who changes a buffer size to fix dropouts needs to know whether the NEW
 * setting drops anything, and a count that has been accumulating since the
 * application opened cannot tell them. Zeroing it is the whole gesture.
 *
 * ⚠ It does not pretend nothing happened: the engine keeps its own history and
 * this only moves the mark the readout counts from.
 */
export async function clearXruns(): Promise<void> {
  await callBackend('audio_clear_xruns');
}

/** ⚠ Tests only. */
export function resetAudioForTest(): void {
  useAudioStatus.setState({ status: null });
  if (timer !== undefined) clearInterval(timer);
  timer = undefined;
  watchers = 0;
}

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

interface Store {
  /** `null` until the first read answers, and outside Tauri for ever. */
  readonly status: AudioStatus | null;
}

export const useAudioStatus = create<Store>(() => ({ status: null }));

/** How often the strip asks. See the module comment for why it is not faster. */
const POLL_MS = 1_000;

let timer: ReturnType<typeof setInterval> | undefined;
let watchers = 0;

/**
 * Reads the engine once, now.
 *
 * ⛔ **Exported because a poll is the wrong latency for a button press.** The
 * transport draws the state the engine published, and at a one-second poll that
 * meant Play stayed unlit for up to a second after it was pressed — which
 * reads as a button that did not work, and is what a producer will press again.
 */
export async function refreshAudio(): Promise<void> {
  await read();
}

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
    timer = setInterval(() => void read(), POLL_MS);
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

/** ⚠ Tests only. */
export function resetAudioForTest(): void {
  useAudioStatus.setState({ status: null });
  if (timer !== undefined) clearInterval(timer);
  timer = undefined;
  watchers = 0;
}

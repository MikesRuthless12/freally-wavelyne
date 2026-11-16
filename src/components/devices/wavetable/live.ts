/**
 * ⛔⛔ **WAVELYNE WAVETABLE, NOW** — TASK-674: the synth's own glance (voices, the newest
 * voice's positions, envelopes, LFOs and cutoffs), read off the audio thread's copy of a shown
 * face (`wavetable_live`) while the face is mounted.
 *
 * ⛔ The face is shown to the engine through the faces' own watch (`useLiveFace`): the engine
 * copies a device's readings only for a face on screen. With no engine behind the page (a
 * browser, a test) nothing arrives and the live parts draw nothing — never a resting picture
 * that looks live.
 *
 * ⚠ Kept in a store of its own, so a poll re-renders the few parts that draw it (a selector
 * each), never the face's hundreds of knobs.
 */

import { useEffect } from 'react';
import { create } from 'zustand';

import type { WavetableLive } from '../../../bindings/WavetableLive';
import { watchAnswer } from '../../../state/faceAsk';
import { useLiveFace } from '../../../state/faces';

/** How often the glance is read while the face is shown, ms. */
export const LIVE_POLL_MS = 60;

interface LiveState {
  /** The newest glance by device, or nothing before one arrives. */
  readonly live: Readonly<Record<string, WavetableLive | null>>;
}

export const useWavetableLiveStore = create<LiveState>(() => ({ live: {} }));

/** ⛔ Folds one answer in (exported for tests: the path the poll takes). */
export function publishLive(device: string, glance: WavetableLive | null): void {
  useWavetableLiveStore.setState((state) => ({ live: { ...state.live, [device]: glance } }));
}

/** ⚠ For tests: forget every glance. */
export function resetLive(): void {
  useWavetableLiveStore.setState({ live: {} });
}

/**
 * ⛔ **Shows `device`'s face to the engine and polls its glance** while mounted. Mount it once,
 * at the face's root.
 */
export function useWavetableLivePoll(device: string): void {
  // ⛔ The watch: the engine copies this device's readings while the face is mounted.
  useLiveFace(device, 0);
  useEffect(() => {
    // ⛔ TASK-679D: the one ask every face shares (`state/faceAsk.ts`): every [[LIVE_POLL_MS]]
    // while the glance changes, once a second while it does not, never in a hidden window, and
    // published only when it differs.
    const stop = watchAnswer<WavetableLive>(
      'wavetable_live',
      { device },
      LIVE_POLL_MS,
      (glance) => {
        publishLive(device, glance);
      },
    );
    return () => {
      stop();
      publishLive(device, null);
    };
  }, [device]);
}

/** ⛔ A part of `device`'s glance — `undefined` while there is none. */
export function useLive<T>(device: string, pick: (live: WavetableLive) => T): T | undefined {
  return useWavetableLiveStore((state) => {
    const live = state.live[device];
    return live === null || live === undefined ? undefined : pick(live);
  });
}

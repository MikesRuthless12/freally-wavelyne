/**
 * ⛔ **The network's wiring, asked of the device** — TASK-654: `echo_reverb_view` (the mode's own
 * wiring from the device's table, at the Warp and Density stored). ⚠ Asked again when one of
 * those moves — one question in flight, the newest settings asked next — so a turning Density
 * redraws as fast as the device answers and no faster; a knob that changes no wiring asks nothing.
 */

import { useEffect, useRef, useState } from 'react';

import type { EchoReverbView } from '../../../bindings/EchoReverbView';
import { callBackend } from '../../../lib/backend';

/** ⛔ **The wiring of `device` on `track`**, asked again as `revision` moves. `null` until it answers. */
export function useNetworkView(
  track: string,
  device: string,
  revision: string,
): EchoReverbView | null {
  const [view, setView] = useState<EchoReverbView | null>(null);
  /** What to ask, as the newest render left it. */
  const asked = useRef({ track, device });
  /** A question in flight, and whether the settings moved while it was. */
  const flight = useRef({ asking: false, again: false, live: true });
  useEffect(() => {
    asked.current = { track, device };
  });
  useEffect(() => {
    const state = flight.current;
    state.live = true;
    return () => {
      state.live = false;
    };
  }, []);
  useEffect(() => {
    const state = flight.current;
    const ask = (): void => {
      if (state.asking) {
        state.again = true;
        return;
      }
      state.asking = true;
      const { track: on, device: which } = asked.current;
      void callBackend<EchoReverbView | null>('echo_reverb_view', {
        track: on,
        device: which,
      }).then((answer) => {
        state.asking = false;
        if (!state.live) return;
        if (answer !== undefined) setView(answer);
        if (state.again) {
          state.again = false;
          ask();
        }
      });
    };
    ask();
  }, [track, device, revision]);
  return view;
}

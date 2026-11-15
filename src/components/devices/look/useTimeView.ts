/**
 * ⛔ **A time device's picture, asked of the device** — TASK-679C: `time_view` (the device built
 * with the producer's controls and sent one hit, `wavelyne_app::lookview`). ⚠ Asked again when a
 * control moves — one question in flight, the newest settings asked next — so a turning knob
 * redraws as fast as the device answers and no faster. `null` until it answers, and with no
 * engine: the picture then draws nothing.
 */

import { useEffect, useRef, useState } from 'react';

import type { TimeView } from '../../../bindings/TimeView';
import { callBackend } from '../../../lib/backend';

export function useTimeView(
  track: string | undefined,
  device: string,
  revision: string,
): TimeView | null {
  const [view, setView] = useState<TimeView | null>(null);
  const asked = useRef({ track, device });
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
      const { track: on, device: which } = asked.current;
      if (on === undefined) return;
      if (state.asking) {
        state.again = true;
        return;
      }
      state.asking = true;
      void callBackend<TimeView | null>('time_view', { track: on, device: which }).then(
        (answer) => {
          state.asking = false;
          if (!state.live) return;
          if (answer !== undefined) setView(answer);
          if (state.again) {
            state.again = false;
            ask();
          }
        },
      );
    };
    ask();
  }, [track, device, revision]);
  return view;
}

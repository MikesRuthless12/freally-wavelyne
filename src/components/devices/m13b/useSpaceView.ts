/**
 * ⛔ **A space's curves, asked of the device** — TASK-654: `reverb_view`, `plate_view` or
 * `room_view` (the device built with the producer's controls, its tank and filters asked at each
 * frequency). ⚠ Asked again when a control moves — one question in flight, the newest settings
 * asked next — so a turning knob redraws as fast as the device answers and no faster.
 */

import { useEffect, useRef, useState } from 'react';

import type { SpaceView } from '../../../bindings/SpaceView';
import { callBackend } from '../../../lib/backend';

/**
 * ⛔ **`command`'s answer for `device` on `track`**, asked again as `revision` moves. `null` until
 * it answers, and with no engine.
 */
export function useSpaceView(
  command: 'reverb_view' | 'plate_view' | 'room_view',
  track: string,
  device: string,
  revision: string,
): SpaceView | null {
  const [view, setView] = useState<SpaceView | null>(null);
  /** What to ask, as the newest render left it. */
  const asked = useRef({ command, track, device });
  /** A question in flight, and whether the settings moved while it was. */
  const flight = useRef({ asking: false, again: false, live: true });
  useEffect(() => {
    asked.current = { command, track, device };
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
      const { command: name, track: on, device: which } = asked.current;
      void callBackend<SpaceView | null>(name, { track: on, device: which }).then((answer) => {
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
  }, [command, track, device, revision]);
  return view;
}

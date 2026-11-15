/**
 * ⛔ **A dragged value sent at most every [[SEND_MS]], and its last always** — a knob on the
 * patch's own data (a matrix slot's depth, a rack module's control) is one edit of the patch,
 * which rebuilds the synth off the audio thread: a drag must not send one a pointer move.
 */

import { useEffect, useRef } from 'react';

/** How often a dragged knob's value is sent, ms. */
export const SEND_MS = 120;

export function useThrottled(send: (value: number) => void): (value: number) => void {
  const last = useRef(0);
  const pending = useRef<number | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const sender = useRef(send);
  sender.current = send;
  useEffect(
    () => () => {
      if (timer.current !== null) clearTimeout(timer.current);
    },
    [],
  );
  return (value: number) => {
    pending.current = value;
    const flush = () => {
      timer.current = null;
      if (pending.current === null) return;
      last.current = Date.now();
      sender.current(pending.current);
      pending.current = null;
    };
    if (Date.now() - last.current >= SEND_MS) flush();
    else timer.current ??= setTimeout(flush, SEND_MS);
  };
}

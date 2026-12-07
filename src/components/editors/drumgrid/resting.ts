/**
 * ⛔⛔ **A WRITE THAT WAITS FOR A KNOB TO REST — ONE PER PATTERN** — F3P-1
 * (M3's closeout, round three), for the drum grid's Swing and the Pattern
 * Rack's (TASK-387B).
 *
 * ▶ The grid kept ONE resting turn for every pattern: turn clip A's swing, open
 * clip B and turn its swing inside A's rest, and B's timer replaced A's — A's
 * swing was drawn and never written. ⚠ So a resting write is held per key (the
 * pattern): a newer turn of the SAME key replaces its own, a turn of ANOTHER
 * key sends the others at once (their hand has moved on), and closing the
 * surface sends every one still resting (S5-2's rule, per key).
 */

import { useEffect, useMemo } from 'react';

/** What waits: its timer and the write it makes. */
interface Turn {
  readonly timer: ReturnType<typeof setTimeout>;
  readonly send: () => void;
}

/** ⛔ The resting writes of one surface. */
export interface Resting {
  /**
   * Rests `send` under `key` for the rest time. ⚠ Replaces `key`'s own resting
   * write; sends every other key's at once, first.
   */
  readonly rest: (key: string, send: () => void) => void;
  /** Whether a write is resting under `key`. */
  readonly holds: (key: string) => boolean;
  /** Sends every write still resting, now. */
  readonly flush: () => void;
}

/** ⚠ The arithmetic, outside React, so it can be read and tested alone. */
export function restingWrites(ms: number): Resting {
  const held = new Map<string, Turn>();
  /** Takes `key`'s write out and sends it. ⚠ Out first, so `holds` is false inside it. */
  const fire = (key: string): void => {
    const turn = held.get(key);
    if (turn === undefined) return;
    clearTimeout(turn.timer);
    held.delete(key);
    turn.send();
  };
  return {
    rest(key, send) {
      for (const other of [...held.keys()]) if (other !== key) fire(other);
      const own = held.get(key);
      if (own !== undefined) clearTimeout(own.timer);
      held.set(key, { timer: setTimeout(() => fire(key), ms), send });
    },
    holds: (key) => held.has(key),
    flush() {
      for (const key of [...held.keys()]) fire(key);
    },
  };
}

/**
 * ⛔ **[[restingWrites]] for one mounted surface** — and every write still
 * resting is SENT as it unmounts, never dropped (S5-2).
 */
export function useResting(ms: number): Resting {
  const resting = useMemo(() => restingWrites(ms), [ms]);
  useEffect(() => () => resting.flush(), [resting]);
  return resting;
}

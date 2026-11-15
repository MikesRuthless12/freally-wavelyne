/**
 * ⛔⛔ **A CANVAS PAINTS WHEN ITS PICTURE CHANGED, NOT ON EVERY FRAME** — TASK-679D
 * (the owner, 2026-11-14: *"i want this project to be fast and nimble, not slow
 * and hogging the ram and cpu usage across the board e2e"*).
 *
 * ▶ The arrangement, its ruler, the roll, its ruler and lanes, the audio editor
 * and the automation panel each run one `requestAnimationFrame` loop — right,
 * because a playhead and a drag move every frame whether or not React renders.
 * ⚠ But every loop painted its whole canvas **every frame, for ever**: a stopped
 * transport, no pointer anywhere, and the bars, the clips and their waveforms
 * were drawn again sixty times a second, in every window, for a picture that had
 * not changed since the last one.
 *
 * ⛔ **What decides is a key: everything the paint reads that React does not
 * already hand it.** Each surface lists, at the line before its paint, the
 * canvas's size and ratio, its palette, the playhead it read this frame, the
 * gesture refs it reads — and the gate paints when any of them is not the same
 * value (`Object.is`) as at the last paint. What React hands the frame is its
 * `useCallback`'s identity: a new one resets the gate ([[useFrameLoop]]), so a
 * changed project, selection or zoom paints on its first frame.
 *
 * ⚠ **Two nets under the key**, because a picture that silently stops following
 * is worse than one that costs a little:
 * - **any input in the window** — a pointer, a wheel, a key, a resize — paints
 *   once more: refs a gesture mutates in place (a `Map` of pending points) are
 *   only ever mutated by an input, so an input is when they can have moved;
 * - **a heartbeat** ([[HEARTBEAT_MS]]): an unchanged picture is painted again
 *   once a second anyway, so anything a key forgot is a second late, never
 *   lost. That is one paint where there were sixty.
 */

import { useEffect, useState } from 'react';

/** ⚠ The longest an unchanged picture goes without being painted again (ms). */
export const HEARTBEAT_MS = 1_000;

/**
 * ⚠ What counts as input. Capturing, on the window, so a handler that stops
 * propagation cannot hide a gesture from the gate; passive, so it never delays
 * one. `resize` is here because a window moved to a screen at another scale
 * changes the ratio a canvas is drawn at.
 */
const INPUTS = [
  'pointerdown',
  'pointermove',
  'pointerup',
  'pointercancel',
  'pointerout',
  'mousedown',
  'mousemove',
  'mouseup',
  'wheel',
  'keydown',
  'keyup',
  'contextmenu',
  'dragover',
  'drop',
  'focusin',
  'focusout',
  'resize',
] as const;

/** Bumped by every input this window receives. */
let inputs = 0;
let listening = false;

function bump(): void {
  inputs += 1;
}

/** ⚠ Once per window, the first time a gate is made. */
function listen(): void {
  if (listening || typeof window === 'undefined') return;
  listening = true;
  for (const type of INPUTS) {
    window.addEventListener(type, bump, { capture: true, passive: true });
  }
}

/** ⚠ How many inputs this window has received — what a gate compares. */
export function inputSerial(): number {
  return inputs;
}

/** ⛔ One surface's gate. */
export interface PaintGate {
  /**
   * ⛔ **Whether this frame must paint**: something in `key` is not what it was
   * at the last paint, an input arrived since, the heartbeat is due, or the gate
   * was reset. ⚠ Answering yes records `key` as painted — call it at the line
   * before the paint, after every early return that paints nothing.
   */
  due(key: readonly unknown[], now?: number): boolean;
  /** ⚠ Forgets the last paint, so the next frame paints whatever it holds. */
  reset(): void;
}

/** ⛔ A gate that has painted nothing, so its first frame paints. */
export function paintGate(): PaintGate {
  listen();
  let last: readonly unknown[] | null = null;
  let seenInputs = -1;
  let at = Number.NEGATIVE_INFINITY;
  return {
    due(key, now = performance.now()) {
      const held = last;
      if (
        held !== null &&
        seenInputs === inputs &&
        now - at < HEARTBEAT_MS &&
        held.length === key.length &&
        key.every((value, index) => Object.is(value, held[index]))
      ) {
        return false;
      }
      last = [...key];
      seenInputs = inputs;
      at = now;
      return true;
    },
    reset() {
      last = null;
    },
  };
}

/** ⛔ A component's gate, the same one for its whole life. */
export function usePaintGate(): PaintGate {
  const [gate] = useState(paintGate);
  return gate;
}

/**
 * ⛔ **The surface's one loop**: `frame` every animation frame, from mount to
 * unmount — and a new `frame` (React handed it something new) resets the gate,
 * so its first frame paints. ⚠ The loop itself still runs every frame; what
 * stops is the paint, which is where the cost was.
 */
export function useFrameLoop(frame: () => void, gate: PaintGate): void {
  useEffect(() => {
    gate.reset();
    let handle = 0;
    const tick = (): void => {
      frame();
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [frame, gate]);
}

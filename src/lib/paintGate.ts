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
 *
 * ⛔⛔ **AND A LOOP WITH NOTHING TO PAINT STOPS ASKING FOR FRAMES** — TASK-679D
 * (L8). ▶ With the gate, a still picture painted nothing, but its loop still
 * asked for every animation frame: sixty callbacks a second that compared a key
 * and returned, and the renderer, the GPU process and the browser kept producing
 * frames at 60 Hz for as long as a surface was mounted. Once a gate has answered
 * "nothing new" for [[SLEEP_AFTER_FRAMES]] frames in a row, [[useFrameLoop]]
 * sleeps, and whatever can change a picture wakes it ([[wakeFrameLoops]]): an
 * input in the window, a meter snapshot with news (the playhead, a level, a drag
 * — `state/meters.ts`), a drop let go (`state/drop.ts`), and a new `frame` from
 * React. ⚠ The heartbeat still comes round while it sleeps, one frame a second,
 * so a key that forgot something is a second late — ⛔ but only
 * [[HEARTBEATS_ASLEEP]] times (TASK-679O, the fleet's rule: nothing moves while
 * idle). After that, what a key forgot waits for the next thing that wakes the
 * loop: the pointer coming over the window is one.
 */

import { useEffect, useState } from 'react';
import { cancelFrame, requestFrame } from './frameClock';

/** ⚠ The longest an unchanged picture goes without being painted again (ms). */
export const HEARTBEAT_MS = 1_000;

/**
 * ⛔ TASK-679D (L8): **frames in a row with nothing new to paint before a loop
 * sleeps** — half a second at 60 Hz, so a drag's last frames and a playhead
 * coming to rest are all painted first.
 */
export const SLEEP_AFTER_FRAMES = 30;

/**
 * ⛔⛔ TASK-679O, the fleet's rule (the owner, 2026-11-22: nothing moves while idle): **how many
 * times the heartbeat comes round for a sleeping loop**, after which the loop asks for nothing
 * until something that can change its picture wakes it (and the beats start again). ▶ The beat was
 * for ever: one frame a second from every sleeping surface for as long as the window was open,
 * the one caller the release app's idle window still had. Five seconds keeps the net where it
 * catches anything (a result arriving just after a gesture or a load), and then the window is
 * still.
 */
export const HEARTBEATS_ASLEEP = 5;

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

/** ⛔ TASK-679D (L8): every sleeping loop's way back. */
const sleepers = new Set<() => void>();

/**
 * ⛔ **Wakes every sleeping canvas loop in this window**, for its next frame —
 * something its picture reads may have moved: an input, a snapshot with news, a
 * drop let go. ⚠ Nothing for a loop that is awake.
 */
export function wakeFrameLoops(): void {
  if (sleepers.size === 0) return;
  for (const wake of [...sleepers]) wake();
}

function bump(): void {
  inputs += 1;
  wakeFrameLoops();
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
  /**
   * ⛔ TASK-679D (L8): **how many frames in a row had nothing new to paint** —
   * none painted, or only the heartbeat's. Zero after a paint with news.
   */
  still(): number;
}

/** ⛔ A gate that has painted nothing, so its first frame paints. */
export function paintGate(): PaintGate {
  listen();
  let last: readonly unknown[] | null = null;
  let seenInputs = -1;
  let at = Number.NEGATIVE_INFINITY;
  let still = 0;
  return {
    due(key, now = performance.now()) {
      const held = last;
      const same =
        held !== null &&
        seenInputs === inputs &&
        held.length === key.length &&
        key.every((value, index) => Object.is(value, held[index]));
      if (same && now - at < HEARTBEAT_MS) {
        still += 1;
        return false;
      }
      // ⚠ The heartbeat's paint is no news: the count goes on.
      if (same) still += 1;
      else still = 0;
      last = [...key];
      seenInputs = inputs;
      at = now;
      return true;
    },
    reset() {
      last = null;
      still = 0;
    },
    still() {
      return still;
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
 * so its first frame paints.
 *
 * ⛔⛔ TASK-679D (L8): **it sleeps once its gate has had nothing new for
 * [[SLEEP_AFTER_FRAMES]] frames** — no frame asked for — and [[wakeFrameLoops]]
 * brings it back for the next frame. ⚠ Asleep, the heartbeat still asks for one
 * frame every [[HEARTBEAT_MS]], [[HEARTBEATS_ASLEEP]] times (TASK-679O), and
 * sleeps again after each if it was only the beat. A surface whose `frame`
 * returns before its gate (no canvas yet) never reaches the count, and runs
 * every frame as it did.
 */
export function useFrameLoop(frame: () => void, gate: PaintGate): void {
  useEffect(() => {
    gate.reset();
    let handle: number | undefined;
    let beat: ReturnType<typeof setTimeout> | undefined;
    let beats = 0;
    let stopped = false;
    const ask = (): void => {
      if (!stopped && handle === undefined) handle = requestFrame(tick);
    };
    const resume = (): void => {
      sleepers.delete(wake);
      if (beat !== undefined) clearTimeout(beat);
      beat = undefined;
      ask();
    };
    // ⚠ Something that can change the picture: the beats start again.
    const wake = (): void => {
      beats = 0;
      resume();
    };
    function tick(): void {
      handle = undefined;
      frame();
      if (gate.still() < SLEEP_AFTER_FRAMES) {
        ask();
        return;
      }
      // ⚠ Asleep: the next input, snapshot with news or drop wakes it; the beat
      // is the net, for [[HEARTBEATS_ASLEEP]] beats, and then nothing at all.
      sleepers.add(wake);
      if (beats < HEARTBEATS_ASLEEP) {
        beat = setTimeout(() => {
          beats += 1;
          resume();
        }, HEARTBEAT_MS);
      }
    }
    ask();
    return () => {
      stopped = true;
      sleepers.delete(wake);
      if (beat !== undefined) clearTimeout(beat);
      if (handle !== undefined) cancelFrame(handle);
    };
  }, [frame, gate]);
}

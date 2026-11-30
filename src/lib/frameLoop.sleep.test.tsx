/**
 * ⛔⛔ **A CANVAS LOOP WITH NOTHING TO PAINT STOPS ASKING FOR FRAMES** — TASK-679D (L8).
 *
 * ▶ After the paint gate, a surface with a still picture painted nothing, but its loop still asked
 * for every animation frame: sixty callbacks a second that compared a key and returned, and a
 * frame pipeline (renderer, GPU, browser) kept awake at 60 Hz for as long as the arrangement or an
 * editor was mounted. Now a loop whose gate has answered "nothing new" for [[SLEEP_AFTER_FRAMES]]
 * frames in a row sleeps, and anything that can change its picture wakes it: an input in the
 * window, a meter snapshot with news, a new `frame` from React, and the heartbeat as the net.
 * Coverage id: `@perf.idle`.
 */

import { act, render } from '@testing-library/react';
import { useCallback, useRef } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { idleSnapshot } from '../test/snapshot';

const { HEARTBEAT_MS, HEARTBEATS_ASLEEP, SLEEP_AFTER_FRAMES, useFrameLoop, usePaintGate } =
  await import('./paintGate');
const { publishSnapshot, resetMetersForTest } = await import('../state/meters');

let pending: FrameRequestCallback[] = [];
let asked = 0;
let painted = 0;

/** Runs the frames asked for so far, as the browser would on its next frame. */
function frame(): void {
  const due = pending;
  pending = [];
  act(() => {
    for (const run of due) run(performance.now());
  });
}

function frames(many: number): void {
  for (let at = 0; at < many; at += 1) frame();
}

/** A surface whose picture is `key`, painted through the gate as every canvas surface does. */
function Surface({ word }: { readonly word: string }) {
  const gate = usePaintGate();
  const key = useRef(0);
  const paint = useCallback(() => {
    if (!gate.due([key.current, word])) return;
    painted += 1;
  }, [gate, word]);
  useFrameLoop(paint, gate);
  return null;
}

beforeEach(() => {
  pending = [];
  asked = 0;
  painted = 0;
  resetMetersForTest();
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((run) => {
    asked += 1;
    pending.push(run);
    return asked;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  resetMetersForTest();
});

/** Mounts a surface and lets it settle into sleep. */
function settled() {
  const view = render(<Surface word="a" />);
  frames(SLEEP_AFTER_FRAMES + 5);
  return view;
}

describe('⛔ a still canvas loop sleeps', () => {
  it('⛔ asks for no frames once its picture has stood still', () => {
    settled();
    const before = asked;
    frames(60);
    // ⚠ A second of frames: the old loop asked sixty times.
    expect(asked - before).toBe(0);
    expect(painted).toBe(1);
  });

  it('⛔ an input in the window wakes it at once, and it paints the next frame', () => {
    settled();
    const before = asked;
    window.dispatchEvent(new Event('pointermove'));
    expect(asked - before).toBe(1);
    frame();
    expect(painted).toBe(2);
  });

  it('⛔ a meter snapshot with news wakes it — Play from another window, a level', () => {
    settled();
    const before = asked;
    act(() => {
      publishSnapshot(
        idleSnapshot(
          {},
          {
            transport: { position: 960, state: 'playing', xruns: 0, seconds: 0, countIn: 0 },
          },
        ),
      );
    });
    expect(asked - before).toBe(1);
  });

  it('⚠ a quiet snapshot does not wake it', () => {
    settled();
    act(() => {
      publishSnapshot(idleSnapshot());
    });
    const before = asked;
    act(() => {
      publishSnapshot(idleSnapshot());
    });
    expect(asked - before).toBe(0);
  });

  it('⛔ React handing it something new wakes it, and paints', () => {
    const view = settled();
    view.rerender(<Surface word="b" />);
    frame();
    expect(painted).toBe(2);
  });

  it('⚠ the heartbeat ticks it once a second, and it sleeps again after', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    settled();
    const before = asked;
    act(() => {
      vi.advanceTimersByTime(HEARTBEAT_MS);
    });
    expect(asked - before).toBe(1);
    frame();
    // ⚠ One frame for the beat, then asleep: no more frames until the next beat.
    const after = asked;
    frames(30);
    expect(asked - after).toBe(0);
  });

  /** Lets every beat still to come run, its frame answered; how many frames they asked for. */
  function beatsLeft(): number {
    const before = asked;
    for (let second = 0; second < 30; second += 1) {
      act(() => {
        vi.advanceTimersByTime(HEARTBEAT_MS);
      });
      frame();
    }
    return asked - before;
  }

  /**
   * ⛔⛔ TASK-679O, the fleet's rule (the owner, 2026-11-22: nothing moves while idle; the release
   * app's idle window asks for no frame at all over two seconds). The beat was for ever: one frame
   * a second from every sleeping surface for as long as the window was open. Now it is the net
   * just after something could have changed a picture, and then the loop asks for nothing.
   */
  it('⛔ the heartbeat beats only so many times, then asks for nothing until woken', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    settled();
    expect(HEARTBEATS_ASLEEP).toBeGreaterThan(0);
    expect(beatsLeft()).toBe(HEARTBEATS_ASLEEP);
    expect(beatsLeft()).toBe(0);
  });

  it('⛔ and whatever can change a picture starts the beats again', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    settled();
    beatsLeft();
    window.dispatchEvent(new Event('pointermove'));
    frames(SLEEP_AFTER_FRAMES + 5);
    expect(beatsLeft()).toBe(HEARTBEATS_ASLEEP);
  });
});

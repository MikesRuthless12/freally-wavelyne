/**
 * ⛔ **The loop brace, as the owner drew it (2026-08-26).**
 *
 * ```
 *         ┌────────── the connector ─────────┐
 *    bar 0 ◀────────────────────────────────▶ bar 4
 * ```
 *
 * Three controls on one brace: each handle moves its own end and leaves the
 * other, and the connector moves both and keeps the length. `Ctrl`/`Cmd`-click
 * turns it on and off.
 *
 * ⛔ **Every one of them is a project change**, so each is one operation and one
 * undo press — which is why these assert on the COMMAND rather than on anything
 * drawn. `LoopSpan` has existed since Phase 3 and the ruler has drawn something
 * since Phase 4; not one of these gestures existed.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({ value: undefined } as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { Ruler } = await import('./Ruler');

const PPQ = 960;
const BAR = PPQ * 4;
/** ⚠ The zoom the tests work at: one bar is 96 px, so a handle is findable. */
const PIXELS_PER_TICK = 96 / BAR;

function view(overrides: Partial<ArrangementView> = {}): ArrangementView {
  return {
    tracks: [],
    lengthTicks: BAR * 40,
    contentEndTicks: BAR * 40,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    // ⛔ Bar 0 to bar 4, off — what a new project opens with. See
    // `LoopSpan::default`.
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: BAR, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 80,
    ...overrides,
  };
}

function seed(overrides: Partial<ArrangementView> = {}): void {
  act(() => {
    useArrangement.setState({
      view: view(overrides),
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      snap: 'bar',
    });
  });
  setCanvasWidth(800);
}

/** The ruler, with a known left edge so a pixel is a tick. */
function ruler(): HTMLElement {
  const element = screen.getByTestId('arrangement-ruler');
  element.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 800, height: 22, right: 800, bottom: 22, x: 0, y: 0 }) as DOMRect;
  return element;
}

/** A press, a move and a release, in the ruler's top strip. */
function drag(element: HTMLElement, from: number, to: number, init: object = {}): void {
  act(() => {
    fireEvent.pointerDown(element, {
      clientX: from,
      clientY: 2,
      offsetY: 2,
      pointerId: 1,
      ...init,
    });
    fireEvent.pointerMove(element, { clientX: to, clientY: 2, offsetY: 2, pointerId: 1 });
    fireEvent.pointerUp(element, { clientX: to, clientY: 2, offsetY: 2, pointerId: 1, ...init });
  });
}

/** The last `setLoop` that was sent, if any. */
function sentLoop(): { start?: number; end?: number; enabled?: boolean } | null {
  const calls = callBackendResult.mock.calls.filter(
    ([command, args]) =>
      command === 'arrangement_edit' &&
      (args as { edit?: { do?: string } } | undefined)?.edit?.do === 'setLoop',
  );
  const last = calls[calls.length - 1];
  if (last === undefined) return null;
  return (last[1] as { edit: { start: number; end: number; enabled: boolean } }).edit;
}

beforeEach(() => {
  resetArrangementForTest();
  callBackendResult.mockClear();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('the loop brace', () => {
  it('⛔ dragging the connector moves both ends and keeps the length', () => {
    seed();
    render(<Ruler />);
    // Grab the middle of the brace — bar 2 — and pull it two bars right.
    drag(ruler(), 192, 384);

    const loop = sentLoop();
    expect(loop).not.toBeNull();
    expect(loop?.end ?? 0).toBeGreaterThan(loop?.start ?? 0);
    // ⛔ The length is untouched. That is what makes the connector a connector.
    expect((loop?.end ?? 0) - (loop?.start ?? 0)).toBe(BAR * 4);
    expect(loop?.start).toBe(BAR * 2);
  });

  it('⛔ dragging a handle moves that end and leaves the other', () => {
    seed();
    render(<Ruler />);
    // The right handle sits at bar 4 — 384 px — pulled out to bar 6.
    drag(ruler(), 384, 576);

    const loop = sentLoop();
    expect(loop?.start).toBe(0);
    expect(loop?.end).toBe(BAR * 6);
  });

  it('⛔ the two ends can never cross', () => {
    // Owner's requirement: dragging one handle past the other "must not invert
    // the loop — clamp at a one-bar minimum rather than letting start cross end".
    seed();
    render(<Ruler />);
    // The right handle dragged well past the left one.
    drag(ruler(), 384, -400);

    const loop = sentLoop();
    expect(loop).not.toBeNull();
    expect(loop?.end ?? 0).toBeGreaterThan(loop?.start ?? 0);
    // ⚠ One bar of the metre in force, not a fixed number of ticks.
    expect((loop?.end ?? 0) - (loop?.start ?? 0)).toBe(BAR);
  });

  it('⛔ Ctrl-click turns it on, and turns it off again', () => {
    seed();
    const { unmount } = render(<Ruler />);
    act(() => {
      fireEvent.pointerDown(ruler(), {
        clientX: 192,
        clientY: 2,
        offsetY: 2,
        pointerId: 1,
        ctrlKey: true,
      });
    });
    expect(sentLoop()?.enabled).toBe(true);
    // ⚠ And the span is left exactly as it was: a toggle is not a resize.
    expect(sentLoop()?.start).toBe(0);
    expect(sentLoop()?.end).toBe(BAR * 4);
    unmount();

    callBackendResult.mockClear();
    seed({ loopSpan: { start: 0, end: BAR * 4, enabled: true } });
    render(<Ruler />);
    act(() => {
      fireEvent.pointerDown(ruler(), {
        clientX: 192,
        clientY: 2,
        offsetY: 2,
        pointerId: 1,
        ctrlKey: true,
      });
    });
    expect(sentLoop()?.enabled).toBe(false);
  });

  it('⚠ a drag leaves the brace switched however it was', () => {
    // Resizing a loop that is running must not stop it, and resizing one that is
    // off must not start it.
    seed({ loopSpan: { start: 0, end: BAR * 4, enabled: true } });
    render(<Ruler />);
    drag(ruler(), 384, 576);
    expect(sentLoop()?.enabled).toBe(true);
  });

  it('⛔ dragging the LEFT handle clamps against the right one', () => {
    // ⚠ The mirror of the test above, and it is not the same code path: each
    // handle clamps against the room the other leaves, so each needs its own
    // assertion or half the rule is untested.
    seed();
    render(<Ruler />);
    // The left handle at bar 0, dragged well past the right one at bar 4.
    drag(ruler(), 0, 900);

    const loop = sentLoop();
    expect(loop).not.toBeNull();
    expect(loop?.end ?? 0).toBeGreaterThan(loop?.start ?? 0);
    expect(loop?.end).toBe(BAR * 4);
    expect((loop?.end ?? 0) - (loop?.start ?? 0)).toBe(BAR);
  });

  it('⚠ the bar numbers still scrub rather than moving the loop', () => {
    // The loop's controls live in the top strip only — a producer clicking the
    // numbers has not asked to move a loop.
    //
    // ⛔ **It has to MOVE**, or the assertion passes on a gesture that grabbed
    // the connector and simply landed where it started: `loopAfter` sends
    // nothing when the span is unchanged, so a still press proves nothing about
    // the strip at all. Found by sabotaging `inStrip` and watching this stay
    // green.
    seed();
    render(<Ruler />);
    act(() => {
      fireEvent.pointerDown(ruler(), { clientX: 192, clientY: 18, offsetY: 18, pointerId: 1 });
      fireEvent.pointerMove(ruler(), { clientX: 384, clientY: 18, offsetY: 18, pointerId: 1 });
      fireEvent.pointerUp(ruler(), { clientX: 384, clientY: 18, offsetY: 18, pointerId: 1 });
    });
    expect(sentLoop()).toBeNull();
  });
});

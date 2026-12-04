/**
 * ⛔⛔ **THE RULER AS A CONTROL: CANCELLED, DRIVEN BY KEYS, READ ALOUD, AND
 * DRAWN WHILE IT IS DRAGGED.**
 *
 * ▶ Four defects from the second code-review pass:
 *
 * - **IB2** — `pointercancel` was wired to `pointerup`, so a loop or an end
 *   drag the operating system took away was COMMITTED where it was dropped.
 * - **CRA8** — the ruler is a focusable `role="slider"` with no key handler, so
 *   an arrow pressed on it fell through to the window's shortcuts and nudged
 *   whatever clips were selected in the arrangement.
 * - **CRA14** — its `aria-valuetext` read the SONG's length, not where the
 *   playhead is: a screen reader heard "five minutes" wherever the slider was.
 * - **IB5** — a loop handle, the connector and the end marker committed on
 *   release and drew nothing while they moved.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { MeterSnapshot } from '../../lib/meterBridge';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';
import { idleSnapshot } from '../../test/snapshot';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({} as { value?: unknown; error?: string }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

/** Every `fillRect` the ruler asked for in the last frame. */
const rects = vi.hoisted(() => [] as [number, number, number, number][]);

vi.mock('./draw', async (original) => {
  // ⚠ A context that records `fillRect` and swallows everything else — the
  // brace and the end marker are both drawn as rectangles.
  const ctx = new Proxy(
    {},
    {
      get: (_target, key) =>
        key === 'fillRect'
          ? (x: number, y: number, width: number, height: number) => {
              rects.push([x, y, width, height]);
            }
          : () => undefined,
      set: () => true,
    },
  );
  return {
    ...(await original<Record<string, unknown>>()),
    prepareCanvas: vi.fn(() => ({ ctx, width: 800, height: 22 })),
    readPalette: vi.fn(() => ({})),
  };
});

const { SUBTICKS_PER_TICK, resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { publishSnapshot, useMeterState } = await import('../../state/meters');
const { Ruler } = await import('./Ruler');

/** ⚠ One bar is 96 px, so a handle is findable. */
const PIXELS_PER_TICK = 96 / FIXTURE_BAR;
const BAR_PX = 96;

function seed(over: Partial<ArrangementView> = {}): void {
  act(() => {
    useArrangement.setState({
      view: emptyView({
        settings: {
          snap: 'bar',
          metronome: false,
          scaleLock: false,
          scale: { root: 0, kind: 'major' },
          seed: 0,
          mixerView: 'full',
          masterEffectsOff: false,
        },
        ...over,
      }),
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      snap: 'bar',
    });
  });
  setCanvasWidth(800);
}

function ruler(): HTMLElement {
  const element = screen.getByTestId('arrangement-ruler');
  element.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 800, height: 22, right: 800, bottom: 22, x: 0, y: 0 }) as DOMRect;
  return element;
}

function press(element: HTMLElement, x: number): void {
  fireEvent.pointerDown(element, { clientX: x, clientY: 2, offsetY: 2, pointerId: 1 });
}

function move(element: HTMLElement, x: number): void {
  fireEvent.pointerMove(element, { clientX: x, clientY: 2, offsetY: 2, pointerId: 1 });
}

/** The edits sent, by verb. */
function sent(verb: string): unknown[] {
  return callBackendResult.mock.calls
    .filter(
      ([command, args]) =>
        command === 'arrangement_edit' &&
        (args as { edit?: { do?: string } } | undefined)?.edit?.do === verb,
    )
    .map(([, args]) => (args as { edit: unknown }).edit);
}

/** Where the playhead was asked to go, in ticks. */
function located(): number[] {
  return callBackend.mock.calls
    .filter(([command]) => command === 'transport_locate')
    .map(([, args]) => (args as { subticks: number }).subticks / SUBTICKS_PER_TICK);
}

function playheadAt(tick: number, seconds: number): MeterSnapshot {
  return idleSnapshot(
    {},
    {
      transport: {
        position: tick * SUBTICKS_PER_TICK,
        state: 'stopped',
        xruns: 0,
        seconds,
        countIn: 0,
      },
    },
  );
}

let frames: FrameRequestCallback[] = [];

/** Runs the newest frame and answers the rectangles it drew. */
function drawn(): [number, number, number, number][] {
  rects.length = 0;
  const next = frames.at(-1);
  frames = [];
  next?.(0);
  return [...rects];
}

beforeEach(() => {
  resetArrangementForTest();
  callBackend.mockClear();
  callBackendResult.mockClear();
  useMeterState.setState({ snapshot: null });
  frames = [];
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((callback) => {
    frames.push(callback);
    return frames.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  resetArrangementForTest();
});

describe('⛔ IB2 — a cancelled ruler drag commits nothing', () => {
  it('⛔ a loop handle the OS took away does not move the loop', () => {
    seed();
    render(<Ruler />);
    const element = ruler();
    press(element, BAR_PX * 4);
    move(element, BAR_PX * 6);
    fireEvent.pointerCancel(element, { clientX: BAR_PX * 6, clientY: 2, pointerId: 1 });
    expect(sent('setLoop')).toEqual([]);
  });

  it('⛔ nor does a cancelled drag of the end marker change the length', () => {
    seed({ lengthTicks: FIXTURE_BAR * 6, contentEndTicks: FIXTURE_BAR * 6 });
    render(<Ruler />);
    const element = ruler();
    press(element, BAR_PX * 6);
    move(element, BAR_PX * 7);
    fireEvent.pointerCancel(element, { clientX: BAR_PX * 7, clientY: 2, pointerId: 1 });
    expect(sent('setLength')).toEqual([]);
  });
});

describe('⛔ CRA8 — the ruler answers its own keys', () => {
  it('⛔ → moves the playhead one grid step, and the arrangement never hears it', () => {
    seed();
    render(<Ruler />);
    act(() => {
      publishSnapshot(playheadAt(FIXTURE_BAR, 2));
    });
    const window_ = vi.fn();
    window.addEventListener('keydown', window_);
    try {
      fireEvent.keyDown(ruler(), { key: 'ArrowRight' });
      expect(located()).toEqual([FIXTURE_BAR * 2]);
      fireEvent.keyDown(ruler(), { key: 'ArrowLeft' });
      expect(located()).toEqual([FIXTURE_BAR * 2, 0]);
      // ⛔ The window's shortcuts — which nudge the selected clips on an arrow
      // — never see a key the ruler took.
      expect(window_).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', window_);
    }
  });

  it('⛔ Home goes to the start and End to the end of the timeline', () => {
    seed({ lengthTicks: FIXTURE_BAR * 6, contentEndTicks: FIXTURE_BAR * 6 });
    render(<Ruler />);
    fireEvent.keyDown(ruler(), { key: 'End' });
    fireEvent.keyDown(ruler(), { key: 'Home' });
    expect(located()).toEqual([FIXTURE_BAR * 6, 0]);
  });
});

describe('⛔ CRA14 — the slider reads out where the playhead IS', () => {
  it('⛔ `aria-valuetext` follows the playhead, not the length of the song', () => {
    seed({ lengthSeconds: 300 });
    render(<Ruler />);
    act(() => {
      publishSnapshot(playheadAt(FIXTURE_BAR * 2, 4.25));
    });
    expect(ruler().getAttribute('aria-valuetext')).toBe('0:04.2');
  });
});

describe('⛔ IB5 — a dragged handle is drawn where it is, before it is let go', () => {
  it('⛔ the loop brace follows its end handle while it is dragged', () => {
    seed();
    render(<Ruler />);
    const element = ruler();
    // The connector: a 4 px bar from the left handle to the right one.
    const connector = (all: [number, number, number, number][]) =>
      all.find(([, y, , height]) => y === 0 && height === 4);
    expect(connector(drawn())?.[2]).toBe(BAR_PX * 4);

    press(element, BAR_PX * 4);
    move(element, BAR_PX * 6);
    expect(connector(drawn())?.[2]).toBe(BAR_PX * 6);
  });

  it('⛔ the end marker follows the pointer while it is dragged', () => {
    seed({ lengthTicks: FIXTURE_BAR * 6, contentEndTicks: FIXTURE_BAR * 6 });
    render(<Ruler />);
    const element = ruler();
    const marker = (all: [number, number, number, number][]) =>
      all.find(([, y, width, height]) => y === 0 && width === 2 && height === 22);
    expect(marker(drawn())?.[0]).toBe(BAR_PX * 6 - 1);

    press(element, BAR_PX * 6);
    move(element, BAR_PX * 7);
    expect(marker(drawn())?.[0]).toBe(BAR_PX * 7 - 1);
  });
});

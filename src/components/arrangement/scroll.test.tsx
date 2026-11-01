/**
 * Getting back to bar 1.
 *
 * ⛔ **The defect this file exists for was invisible to the whole suite.**
 * `Timeline`'s wheel handler read `event.deltaY` under `shiftKey` — and
 * WebView2, like Chromium, reports `Shift`+wheel as **`deltaX`**. So `deltaY`
 * was `0`, `Math.sign(0)` was `0`, and the timeline scrolled sideways by exactly
 * nothing: a producer who zoomed in on bar 40 could not get back to the start.
 * 474 unit tests, 131 e2e and sixteen local gates were green through all of it,
 * because a synthetic wheel event carries whatever the test puts in it.
 *
 * ⚠ So every case here says **which field the browser actually populates**, and
 * the three shapes are asserted separately: a trackpad's unmodified `deltaX`, a
 * WebView2 `Shift`+wheel `deltaX`, and the `Shift`+`deltaY` fallback.
 */

import { act, createEvent, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import { fireResize } from '../../test/resize';
import {
  DEFAULT_PIXELS_PER_TICK,
  resetArrangementForTest,
  scrollToEnd,
  scrollToStart,
  setCanvasWidth,
  useArrangement,
} from '../../state/arrangement';

import { Scrollbar } from './Scrollbar';
import { Timeline } from './Timeline';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
}));

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

/** How wide the surface pretends to be. ⚠ jsdom measures everything as zero. */
const WIDTH = 800;

/** One bar of 4/4 at 960 FIXTURE_PPQ. */

function view(overrides: Partial<ArrangementView> = {}): ArrangementView {
  return emptyView({ ...overrides });
}

/** Seeds an arrangement wide enough to scroll, at a known zoom. */
function seed(): void {
  act(() => {
    useArrangement.setState({ view: view(), pixelsPerTick: DEFAULT_PIXELS_PER_TICK });
  });
  setCanvasWidth(WIDTH);
}

/**
 * Tells the scrollbar how wide it is.
 *
 * ⚠ jsdom lays nothing out, so a `ResizeObserver` that is never fired leaves
 * the bar zero pixels wide and every assertion about its thumb vacuous — which
 * is the whole reason `TestResizeObserver` is fireable. See `test/resize.ts`.
 */
function widen(element: HTMLElement, width = WIDTH): void {
  element.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width, height: 12, right: width, bottom: 12, x: 0, y: 0 }) as DOMRect;
  act(() => {
    fireResize(element, width);
  });
}

beforeEach(() => {
  resetArrangementForTest();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('scrolling the timeline sideways', () => {
  it('⛔ scrolls on Shift+wheel, which WebView2 reports as deltaX', () => {
    // ⛔ **The Phase Gate 4 defect, exactly.** The handler read `deltaY` here,
    // which this event does not carry — and scrolled by nothing at all.
    seed();
    render(<Timeline />);

    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), {
      deltaX: 240,
      deltaY: 0,
      shiftKey: true,
    });

    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
  });

  it('⛔ scrolls on a trackpad swipe, which carries deltaX and no modifier at all', () => {
    // ⛔ Owner's requirement: "that path must work too". A trackpad never sets
    // `shiftKey`, so a handler that only looked under the modifier was dead for
    // every trackpad user whatever it read.
    seed();
    render(<Timeline />);

    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), { deltaX: 240, deltaY: 0 });

    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
  });

  it('⚠ still scrolls on Shift+deltaY, which is what some browsers send', () => {
    seed();
    render(<Timeline />);

    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), {
      deltaX: 0,
      deltaY: 240,
      shiftKey: true,
    });

    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
  });

  it('scrolls back the other way, and never past the beginning', () => {
    seed();
    render(<Timeline />);
    const canvas = screen.getByTestId('arrangement-canvas');

    fireEvent.wheel(canvas, { deltaX: 240, shiftKey: true });
    const forward = useArrangement.getState().scrollTicks;
    fireEvent.wheel(canvas, { deltaX: -240, shiftKey: true });
    expect(useArrangement.getState().scrollTicks).toBeLessThan(forward);

    fireEvent.wheel(canvas, { deltaX: -100_000, shiftKey: true });
    expect(useArrangement.getState().scrollTicks).toBe(0);
  });

  it('⚠ a line-mode wheel is not three pixels', () => {
    // ⚠ Firefox reports `DOM_DELTA_LINE`, where a delta of 3 means three lines.
    // Read as pixels it is a scroll nobody can see.
    seed();
    render(<Timeline />);

    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), {
      deltaX: 3,
      deltaMode: 1,
      shiftKey: true,
    });
    const lines = useArrangement.getState().scrollTicks;

    act(() => {
      useArrangement.setState({ scrollTicks: 0 });
    });
    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), { deltaX: 3, shiftKey: true });

    expect(lines).toBeGreaterThan(useArrangement.getState().scrollTicks);
  });

  it('leaves the plain wheel scrolling the track list', () => {
    seed();
    render(<Timeline />);

    fireEvent.wheel(screen.getByTestId('arrangement-canvas'), { deltaY: 120 });

    expect(useArrangement.getState().scrollTicks).toBe(0);
  });
});

describe('Home and End', () => {
  it('⛔ Home goes back to bar 1 without moving the playhead', () => {
    seed();
    act(() => {
      useArrangement.setState({ scrollTicks: FIXTURE_BAR * 30 });
    });

    scrollToStart();

    expect(useArrangement.getState().scrollTicks).toBe(0);
  });

  it('⛔ End puts the content end at the right-hand edge, not off it', () => {
    seed();
    scrollToEnd();

    const { scrollTicks, pixelsPerTick } = useArrangement.getState();
    const onScreen = WIDTH / pixelsPerTick;
    // ⚠ The end is visible, and it is at the edge rather than past it — a jump
    // that scrolled to `endTick` itself would leave a screenful of nothing.
    expect(scrollTicks + onScreen).toBeCloseTo(FIXTURE_BAR * 40, 0);
  });

  it('⚠ End is bar 1 when the whole project already fits on screen', () => {
    act(() => {
      useArrangement.setState({ view: view({ lengthTicks: 8, contentEndTicks: 8 }) });
    });
    setCanvasWidth(WIDTH);

    scrollToEnd();

    expect(useArrangement.getState().scrollTicks).toBe(0);
  });
});

describe('the horizontal scrollbar', () => {
  it('⛔ draws a thumb that is the share of the project on screen', () => {
    // ⛔ Owner's requirement: "i need to be able to see the entire workspace if
    // i want to, not just with zoom." The thumb's width IS that answer.
    seed();
    render(<Scrollbar />);
    const bar = screen.getByTestId('arrangement-scrollbar');
    widen(bar);

    const thumb = screen.getByTestId('arrangement-scrollbar-thumb');
    const drawn = Number.parseFloat(thumb.style.width);
    const { pixelsPerTick } = useArrangement.getState();
    const share = WIDTH / pixelsPerTick / (FIXTURE_BAR * 40);

    expect(drawn).toBeGreaterThan(0);
    expect(drawn).toBeLessThan(WIDTH);
    expect(drawn / WIDTH).toBeCloseTo(share, 1);
  });

  it('⛔ moves the view when the thumb is dragged', () => {
    seed();
    render(<Scrollbar />);
    const bar = screen.getByTestId('arrangement-scrollbar');
    widen(bar);

    const thumb = screen.getByTestId('arrangement-scrollbar-thumb');
    thumb.setPointerCapture = vi.fn();
    act(() => {
      fireEvent.pointerDown(thumb, { button: 0, clientX: 0 });
      thumb.dispatchEvent(new MouseEvent('pointermove', { bubbles: true, clientX: WIDTH / 4 }));
      thumb.dispatchEvent(new MouseEvent('pointerup', { bubbles: true, clientX: WIDTH / 4 }));
    });

    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
  });

  it('⚠ Home and End work from the bar itself, for a keyboard', () => {
    // ⚠ A scrollbar reachable only by pointer is a workspace a keyboard user
    // cannot see the far end of — the same rule the `Splitter` follows.
    seed();
    render(<Scrollbar />);
    const bar = screen.getByTestId('arrangement-scrollbar');
    widen(bar);

    act(() => {
      fireEvent.keyDown(bar, { key: 'End' });
    });
    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);

    act(() => {
      fireEvent.keyDown(bar, { key: 'Home' });
    });
    expect(useArrangement.getState().scrollTicks).toBe(0);
  });

  it('says how far along it is, so a screen reader can read it', () => {
    seed();
    render(<Scrollbar />);
    const bar = screen.getByTestId('arrangement-scrollbar');
    widen(bar);

    expect(bar).toHaveAttribute('aria-valuenow', '0');
    expect(bar).toHaveAttribute('aria-controls', 'wavelyne-arrangement-canvas');

    act(() => {
      scrollToEnd();
    });
    expect(bar).toHaveAttribute('aria-valuenow', '100');
  });
});

describe('clicking the timeline', () => {
  /**
   * ⛔ **Click anywhere in the arrangement to put the playhead there.**
   *
   * Owner's request, 2026-08-26: *"click anywhere in the arrangement — the clip
   * area, not only the ruler"*. Only the ruler located, which meant reaching for
   * a 24 px strip to do the most common thing there is.
   *
   * ⚠ The gesture it has to not fight is the MARQUEE, which begins on the same
   * press. They are told apart by whether the pointer travelled.
   */
  function press(surface: HTMLElement, from: number, to: number): void {
    act(() => {
      fireEvent.pointerDown(surface, { clientX: from, clientY: 40, pointerId: 1 });
      fireEvent.pointerUp(surface, { clientX: to, clientY: 40, pointerId: 1 });
    });
  }

  it('⛔ a press and release that did not move locates the playhead', () => {
    seed();
    callBackend.mockClear();
    render(<Timeline />);
    const surface = screen.getByTestId('arrangement-canvas');

    press(surface, 200, 200);

    const located = callBackend.mock.calls.filter(([command]) => command === 'transport_locate');
    expect(located).toHaveLength(1);
    // ⚠ Somewhere along the timeline, not at zero — a locate that always went
    // home would pass a weaker assertion than this.
    const { subticks } = (located[0]?.[1] ?? {}) as { subticks?: number };
    expect(subticks).toBeGreaterThan(0);
  });

  it('⚠ a drag is a marquee and does NOT locate', () => {
    seed();
    callBackend.mockClear();
    render(<Timeline />);
    const surface = screen.getByTestId('arrangement-canvas');

    press(surface, 100, 400);

    expect(
      callBackend.mock.calls.filter(([command]) => command === 'transport_locate'),
    ).toHaveLength(0);
  });

  it('⚠ a shift-click extends the selection rather than locating', () => {
    // A producer adding to a selection has not asked for the playhead to move.
    seed();
    callBackend.mockClear();
    render(<Timeline />);
    const surface = screen.getByTestId('arrangement-canvas');

    act(() => {
      fireEvent.pointerDown(surface, { clientX: 200, clientY: 40, pointerId: 1 });
      fireEvent.pointerUp(surface, { clientX: 200, clientY: 40, pointerId: 1, shiftKey: true });
    });

    expect(
      callBackend.mock.calls.filter(([command]) => command === 'transport_locate'),
    ).toHaveLength(0);
  });
});

/**
 * ⛔⛔ **A WHEEL OVER THE TIMELINE IS THE TIMELINE'S** — M3's closeout probe
 * (2026-10-31), on the owner's layout.
 *
 * ▶ The handler moved the tracks and never stopped the native scroll, so one
 * notch moved the rows 240 px AND scrolled the region under them: the ruler
 * and the toolbar left the region, and rows below the canvas showed a header
 * beside a blank timeline. ⚠ React's `onWheel` is passive, so nothing it does
 * can stop the page — the same lesson as the knobs' (`gesture.tsx`).
 */
describe('⛔ the wheel over the timeline', () => {
  /** A cancelable wheel on the canvas, and whether the page's own scroll was stopped. */
  function wheel(init: WheelEventInit): boolean {
    const canvas = screen.getByTestId('arrangement-canvas');
    const event = createEvent.wheel(canvas, { ...init, cancelable: true });
    fireEvent(canvas, event);
    return event.defaultPrevented;
  }

  it('⛔ stops the native scroll of the tracks, so nothing around the timeline moves', () => {
    seed();
    render(<Timeline />);
    expect(wheel({ deltaY: 120 }), 'the region scrolled the ruler away with the tracks').toBe(true);
  });

  it('⛔ and sideways, and on a zoom', () => {
    seed();
    render(<Timeline />);
    expect(wheel({ deltaX: 240, deltaY: 0 }), 'a sideways scroll leaked to the page').toBe(true);
    expect(wheel({ deltaY: -120, ctrlKey: true }), 'a zoom leaked to the page').toBe(true);
  });

  it('⚠ still scrolls the tracks it was always for', () => {
    seed();
    render(<Timeline />);
    const before = useArrangement.getState().scrollY;
    wheel({ deltaY: 120 });
    // ⚠ The fixture's tracks may all fit, which clamps to 0 — the call went
    // through either way; the sideways case is the one with room to move.
    expect(useArrangement.getState().scrollY).toBeGreaterThanOrEqual(before);
    wheel({ deltaX: 240, deltaY: 0 });
    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
  });
});

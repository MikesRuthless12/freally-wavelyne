/**
 * ⛔⛔ **THE ZOOM BAR ABOVE THE ARRANGEMENT** — TASK-437P (the owner, 2026-11-04:
 * *"a horizontal scrollbar above the arrangement view that you can click and
 * scroll into to enlarge and retract the size of the arrangement view's zoom"*).
 *
 * The thumb is the visible span: its body scrolls, either END zooms about the
 * other end, a double-click fits the song, the wheel over it zooms (488.6; Shift
 * and sideways travel scroll), and the keyboard reaches all of it (arrows scroll,
 * Ctrl+arrows zoom). The toolbar's zoom keys move it. Coverage id:
 * `@arrange.zoom-bar`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { fireResize } from '../../test/resize';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const {
  DEFAULT_PIXELS_PER_TICK,
  resetArrangementForTest,
  setCanvasWidth,
  useArrangement,
  visibleTickSpan,
  zoomAt,
} = await import('../../state/arrangement');
const { Scrollbar } = await import('./Scrollbar');
const { Arrangement } = await import('./Arrangement');
const { ZOOM_STEP } = await import('./wheel');

/** How wide the bar and the canvas pretend to be. ⚠ jsdom measures nothing. */
const WIDTH = 800;
/** The fixture's song: forty bars. */
const SONG = FIXTURE_BAR * 40;

function seed(scrollTicks = 0): void {
  act(() => {
    useArrangement.setState({
      view: emptyView(),
      pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
      scrollTicks,
    });
  });
  setCanvasWidth(WIDTH);
}

function widen(element: HTMLElement): void {
  element.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: WIDTH,
      height: 12,
      right: WIDTH,
      bottom: 12,
      x: 0,
      y: 0,
    }) as DOMRect;
  act(() => {
    fireResize(element, WIDTH);
  });
}

function bar(): HTMLElement {
  const element = screen.getByTestId('arrangement-scrollbar');
  widen(element);
  return element;
}

/** One wheel event over `element`. */
function wheel(element: HTMLElement, init: WheelEventInit): void {
  act(() => {
    element.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, ...init }));
  });
}

/** Drags `handle` by `dx` pixels, the way a hand does: press, move, release. */
function drag(handle: HTMLElement, dx: number, from = 100): void {
  handle.setPointerCapture = vi.fn();
  act(() => {
    fireEvent.pointerDown(handle, { button: 0, clientX: from, pointerId: 1 });
    handle.dispatchEvent(new MouseEvent('pointermove', { bubbles: true, clientX: from + dx }));
    handle.dispatchEvent(new MouseEvent('pointerup', { bubbles: true, clientX: from + dx }));
  });
}

beforeEach(() => {
  resetArrangementForTest();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('⛔ dragging an end of the thumb zooms about the other end', () => {
  it('⛔ the right end, dragged out, zooms out and keeps the left edge where it was', () => {
    seed(FIXTURE_BAR * 2);
    render(<Scrollbar />);
    bar();
    const before = useArrangement.getState();
    const right = before.scrollTicks + visibleTickSpan();

    // A tenth of the bar is a tenth of the song.
    drag(screen.getByTestId('arrangement-scrollbar-end'), WIDTH / 10);

    const after = useArrangement.getState();
    expect(after.scrollTicks).toBe(before.scrollTicks);
    expect(after.pixelsPerTick).toBeLessThan(before.pixelsPerTick);
    expect(after.scrollTicks + visibleTickSpan()).toBeCloseTo(right + SONG / 10, -1);
  });

  it('⛔ the right end, dragged in, zooms in', () => {
    seed();
    render(<Scrollbar />);
    bar();
    const before = useArrangement.getState().pixelsPerTick;
    drag(screen.getByTestId('arrangement-scrollbar-end'), -20);
    expect(useArrangement.getState().pixelsPerTick).toBeGreaterThan(before);
    expect(useArrangement.getState().scrollTicks).toBe(0);
  });

  it('⛔ the left end, dragged out, zooms out and keeps the RIGHT edge where it was', () => {
    seed(FIXTURE_BAR * 10);
    render(<Scrollbar />);
    bar();
    const before = useArrangement.getState();
    const right = before.scrollTicks + visibleTickSpan();

    drag(screen.getByTestId('arrangement-scrollbar-start'), -WIDTH / 20, 200);

    const after = useArrangement.getState();
    expect(after.pixelsPerTick).toBeLessThan(before.pixelsPerTick);
    expect(after.scrollTicks).toBeCloseTo(before.scrollTicks - SONG / 20, -1);
    expect(after.scrollTicks + visibleTickSpan()).toBeCloseTo(right, -1);
  });

  it('⚠ an end never crosses the other: the span keeps a floor', () => {
    seed(FIXTURE_BAR * 10);
    render(<Scrollbar />);
    bar();
    drag(screen.getByTestId('arrangement-scrollbar-end'), -WIDTH);
    expect(visibleTickSpan()).toBeGreaterThan(0);
    expect(useArrangement.getState().scrollTicks).toBe(FIXTURE_BAR * 10);
  });

  it('⚠ the body still scrolls without zooming', () => {
    seed();
    render(<Scrollbar />);
    bar();
    const before = useArrangement.getState().pixelsPerTick;
    drag(screen.getByTestId('arrangement-scrollbar-thumb'), WIDTH / 4);
    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
    expect(useArrangement.getState().pixelsPerTick).toBe(before);
  });
});

describe('⛔ the rest of the bar', () => {
  it('⛔ a double-click fits the whole song', () => {
    seed(FIXTURE_BAR * 10);
    render(<Scrollbar />);
    const element = bar();
    act(() => {
      fireEvent.doubleClick(element);
    });
    expect(useArrangement.getState().scrollTicks).toBe(0);
    expect(visibleTickSpan()).toBeGreaterThanOrEqual(SONG);
  });

  it('⛔ sideways travel and Shift+wheel over it still scroll, without zooming', () => {
    seed();
    render(<Scrollbar />);
    const element = bar();
    wheel(element, { deltaY: 100, shiftKey: true });
    expect(useArrangement.getState().scrollTicks).toBeCloseTo(100 / DEFAULT_PIXELS_PER_TICK, 3);
    wheel(element, { deltaX: 100 });
    expect(useArrangement.getState().scrollTicks).toBeCloseTo(200 / DEFAULT_PIXELS_PER_TICK, 3);
    expect(useArrangement.getState().pixelsPerTick).toBe(DEFAULT_PIXELS_PER_TICK);
  });

  it('⛔ Ctrl+arrows zoom from the keyboard; plain arrows still scroll', () => {
    seed();
    render(<Scrollbar />);
    const element = bar();
    const before = useArrangement.getState().pixelsPerTick;

    act(() => {
      fireEvent.keyDown(element, { key: 'ArrowRight', ctrlKey: true });
    });
    expect(useArrangement.getState().pixelsPerTick).toBeGreaterThan(before);

    act(() => {
      fireEvent.keyDown(element, { key: 'ArrowLeft', ctrlKey: true });
      fireEvent.keyDown(element, { key: 'ArrowLeft', ctrlKey: true });
    });
    expect(useArrangement.getState().pixelsPerTick).toBeLessThan(before);

    const zoomed = useArrangement.getState().pixelsPerTick;
    act(() => {
      fireEvent.keyDown(element, { key: 'ArrowRight' });
    });
    expect(useArrangement.getState().scrollTicks).toBeGreaterThan(0);
    expect(useArrangement.getState().pixelsPerTick).toBe(zoomed);
  });

  it('⛔ says its value and the span it shows', () => {
    seed();
    render(<Scrollbar />);
    const element = bar();
    expect(element).toHaveAttribute('role', 'scrollbar');
    expect(element).toHaveAttribute('aria-valuenow', '0');
    expect(element.getAttribute('aria-valuetext')).toMatch(/1/);
  });

  it('⛔ the zoom keys move it: a zoom in narrows the thumb', () => {
    seed();
    render(<Scrollbar />);
    bar();
    const thumb = screen.getByTestId('arrangement-scrollbar-thumb');
    const before = Number.parseFloat(thumb.style.width);
    act(() => {
      zoomAt(1.4, 0);
    });
    expect(Number.parseFloat(thumb.style.width)).toBeLessThan(before);
  });
});

/**
 * ⛔⛔ **THE WHEEL OVER THE BAR ZOOMS** — the owner, 2026-11-09, on 0.16.0's release build:
 * *"could you add a mouse scrollwheel zoom in and out as well as the drag to expand that you
 * already have in there"*. Up zooms in and down out, one notch the canvas's Ctrl+wheel step,
 * and the thumb's LEFT END holds wherever the pointer is (the owner, 2026-11-10: from bar 1, in
 * and back out, it stays on bar 1). Sideways travel and Shift+wheel still scroll (above).
 */
describe('⛔ the wheel over the bar zooms in and out (488.6)', () => {
  /** Where the thumb is drawn, in the bar's pixels. */
  function thumbAt(): { left: number; width: number } {
    const thumb = screen.getByTestId('arrangement-scrollbar-thumb');
    const shift = /translateX\((-?[\d.]+)px\)/.exec(thumb.style.transform)?.[1];
    return { left: Number(shift ?? 0), width: Number.parseFloat(thumb.style.width) };
  }

  it('⛔ up zooms in and down zooms out, a notch the canvas’s own step', () => {
    seed(FIXTURE_BAR * 10);
    render(<Scrollbar />);
    const element = bar();
    const { left, width } = thumbAt();
    const before = useArrangement.getState().pixelsPerTick;

    wheel(element, { deltaY: -100, clientX: left + width / 2 });
    const zoomedIn = useArrangement.getState().pixelsPerTick;
    expect(zoomedIn).toBeCloseTo(before * ZOOM_STEP, 9);

    wheel(element, { deltaY: 100, clientX: thumbAt().left + thumbAt().width / 2 });
    wheel(element, { deltaY: 100, clientX: thumbAt().left + thumbAt().width / 2 });
    expect(useArrangement.getState().pixelsPerTick).toBeCloseTo(before / ZOOM_STEP, 9);
  });

  /**
   * ⛔⛔ The owner, 2026-11-10: *"if you start with the scrollwheel of the mouse zooming in for
   * the arrangement view and the left side … starts on bar 1 and then you zoom in really far and
   * then zoom back out, that … the left side of the green zoom in bar still stays on bar 1 in the
   * same exact spot"*. The pointer sits where a hand puts it, on the middle of the thumb.
   */
  it('⛔ from bar 1, in really far and back out: the left end never leaves bar 1', () => {
    seed(0);
    render(<Scrollbar />);
    const element = bar();
    const onTheThumb = (): number => thumbAt().left + thumbAt().width / 2;
    const atBarOne = (when: string): void => {
      expect(useArrangement.getState().scrollTicks, when).toBe(0);
      expect(thumbAt().left, when).toBe(0);
    };

    // In and back out, short of the zoom's end: back to the very same zoom.
    for (let notch = 1; notch <= 16; notch += 1) {
      wheel(element, { deltaY: -100, clientX: onTheThumb() });
      atBarOne(`in, notch ${String(notch)}`);
    }
    expect(useArrangement.getState().pixelsPerTick).toBeGreaterThan(DEFAULT_PIXELS_PER_TICK * 10);
    for (let notch = 1; notch <= 16; notch += 1) {
      wheel(element, { deltaY: 100, clientX: onTheThumb() });
      atBarOne(`out, notch ${String(notch)}`);
    }
    expect(useArrangement.getState().pixelsPerTick).toBeCloseTo(DEFAULT_PIXELS_PER_TICK, 9);

    // As far in as it goes and as far out: still bar 1.
    for (let notch = 1; notch <= 40; notch += 1) {
      wheel(element, { deltaY: -100, clientX: onTheThumb() });
      atBarOne(`all the way in, notch ${String(notch)}`);
    }
    for (let notch = 1; notch <= 60; notch += 1) {
      wheel(element, { deltaY: 100, clientX: onTheThumb() });
      atBarOne(`all the way out, notch ${String(notch)}`);
    }
  });

  it('⛔ anywhere in the song, and wherever the pointer is, the bar the view starts on holds', () => {
    const start = FIXTURE_BAR * 10;
    seed(start);
    render(<Scrollbar />);
    const element = bar();
    const { left, width } = thumbAt();
    expect(left, 'the thumb must leave room on both sides').toBeGreaterThan(4);
    expect(left + width).toBeLessThan(WIDTH - 4);
    // A quarter along the thumb, its middle, its right end, and off it on either side.
    const places = [left + width / 4, left + width / 2, left + width - 1, 2, WIDTH - 2];

    for (const clientX of places) {
      for (let notch = 1; notch <= 12; notch += 1) {
        wheel(element, { deltaY: -100, clientX });
        expect(useArrangement.getState().scrollTicks, `in at ${String(clientX)}`).toBe(start);
      }
      for (let notch = 1; notch <= 12; notch += 1) {
        wheel(element, { deltaY: 100, clientX });
        expect(useArrangement.getState().scrollTicks, `out at ${String(clientX)}`).toBe(start);
      }
      expect(useArrangement.getState().pixelsPerTick).toBeCloseTo(DEFAULT_PIXELS_PER_TICK, 9);
    }
  });

  it('⛔ Ctrl+wheel over it zooms too, as it does over the canvas', () => {
    seed(FIXTURE_BAR * 10);
    render(<Scrollbar />);
    const element = bar();
    const before = useArrangement.getState().pixelsPerTick;
    wheel(element, { deltaY: -100, ctrlKey: true, clientX: thumbAt().left + 1 });
    expect(useArrangement.getState().pixelsPerTick).toBeGreaterThan(before);
  });

  it('⚠ a bar with no project does nothing with the wheel', () => {
    act(() => {
      useArrangement.setState({ view: undefined, pixelsPerTick: DEFAULT_PIXELS_PER_TICK });
    });
    render(<Scrollbar />);
    const element = bar();
    wheel(element, { deltaY: -100, clientX: 100 });
    expect(useArrangement.getState().pixelsPerTick).toBe(DEFAULT_PIXELS_PER_TICK);
  });
});

describe('⛔ where it sits', () => {
  it('⛔ ABOVE the timeline: before the ruler, not under the tracks', () => {
    seed();
    render(<Arrangement />);
    const zoomBar = screen.getByTestId('arrangement-scrollbar');
    const ruler = screen.getByTestId('arrangement-ruler');
    const canvas = screen.getByTestId('arrangement-canvas');
    expect(zoomBar.compareDocumentPosition(ruler) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(zoomBar.compareDocumentPosition(canvas) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

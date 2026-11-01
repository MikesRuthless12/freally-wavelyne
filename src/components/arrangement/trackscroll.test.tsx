/**
 * ⛔⛔ **SCROLLING THE TRACKS IS COMPLETE, AND IT IS ONE POSITION** — M3's
 * closeout (2026-10-31).
 *
 * ▶ The arrangement used to be as tall as its tracks, and the region around it
 * scrolled it natively: a scrollbar at the region's edge, the wheel anywhere.
 * Holding it to its region (`layout.holds.test.ts`) took that scroll away, and
 * left exactly one way to reach a track below the fold — the wheel over the
 * timeline. These give back what the region's scroll gave, through the
 * arrangement's own `scrollY`: the wheel over the headers, a vertical bar, and
 * a header control focused from the keyboard.
 */

import { act, createEvent, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { fireResize } from '../../test/resize';
import { emptyView } from '../../test/arrangement';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const { DEFAULT_PIXELS_PER_TICK, resetArrangementForTest, useArrangement } =
  await import('../../state/arrangement');
const { Arrangement } = await import('./Arrangement');

/** How tall each fixture track is, and how tall the tracks' viewport is. */
const ROW = 96;
const VIEWPORT = 300;

/** Track `index`'s id: a real UUID, which Rust would insist on. */
function idOf(index: number): string {
  return `00000000-0000-4000-8000-${String(index).padStart(12, '0')}`;
}

function track(index: number): ArrangementTrack {
  return {
    id: idOf(index),
    kind: 'midi',
    name: `Track ${index + 1}`,
    color: 0x00c8_5a5a,
    height: ROW,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
  };
}

/** The real arrangement, with `count` tracks, its tracks' viewport `VIEWPORT` tall. */
function show(count: number): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: Array.from({ length: count }, (_, index) => track(index)) }),
      pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
      scrollTicks: 0,
      scrollY: 0,
    });
  });
  render(<Arrangement />);
  const headers = screen.getByTestId('arrangement-headers');
  // ⚠ jsdom lays nothing out: the column is as tall as the test says, the way
  // the shipped window measures it.
  Object.defineProperty(headers, 'clientHeight', { configurable: true, value: VIEWPORT });
  const canvas = screen.getByTestId('arrangement-canvas');
  Object.defineProperty(canvas, 'clientHeight', { configurable: true, value: VIEWPORT });
  act(() => {
    fireResize(headers, 200, VIEWPORT);
  });
  return headers;
}

/** A cancelable wheel on `element`; whether the page's own scroll was stopped. */
function wheel(element: HTMLElement, init: WheelEventInit): boolean {
  const event = createEvent.wheel(element, { ...init, cancelable: true });
  fireEvent(element, event);
  return event.defaultPrevented;
}

const scrollY = (): number => useArrangement.getState().scrollY;

/** The vertical bar, if it is drawn. */
const bar = (): HTMLElement | null =>
  screen.queryByRole('scrollbar', { name: 'Scroll the tracks' });

beforeEach(() => {
  resetArrangementForTest();
});

afterEach(() => {
  resetArrangementForTest();
});

describe('⛔ the wheel over the track headers', () => {
  it('⛔ scrolls the tracks, and stops the native scroll', () => {
    const headers = show(12);
    expect(wheel(headers, { deltaY: 120 }), 'the wheel leaked to the region').toBe(true);
    expect(scrollY(), 'the headers did not scroll the tracks').toBe(120);
  });

  it('⛔ by the same step as the wheel over the timeline, from the same position', () => {
    const headers = show(12);
    wheel(screen.getByTestId('arrangement-canvas'), { deltaY: 120 });
    const byTimeline = scrollY();
    wheel(headers, { deltaY: 120 });
    expect(scrollY()).toBe(byTimeline * 2);
    wheel(headers, { deltaY: 3, deltaMode: 1 });
    wheel(screen.getByTestId('arrangement-canvas'), { deltaY: -3, deltaMode: 1 });
    expect(scrollY(), 'a line is not the same distance over the headers').toBe(byTimeline * 2);
  });

  it('⚠ never past the last track', () => {
    const headers = show(12);
    wheel(headers, { deltaY: 100_000 });
    expect(scrollY()).toBe(12 * ROW - VIEWPORT);
  });
});

describe('⛔ the vertical scrollbar', () => {
  it('⛔ is drawn when the tracks overflow, and not when they fit', () => {
    show(12);
    expect(bar(), 'twelve tracks in a 300 px viewport, and no way to drag to them').not.toBeNull();
  });

  it('⚠ is not drawn when every track fits', () => {
    show(2);
    expect(bar()).toBeNull();
  });

  it('⛔ moves the tracks when its thumb is dragged', () => {
    show(12);
    const thumb = screen.getByTestId('arrangement-vscrollbar-thumb');
    act(() => {
      fireEvent.pointerDown(thumb, { button: 0, clientY: 0, pointerId: 1 });
      thumb.dispatchEvent(new MouseEvent('pointermove', { bubbles: true, clientY: 60 }));
      thumb.dispatchEvent(new MouseEvent('pointerup', { bubbles: true, clientY: 60 }));
    });
    expect(scrollY()).toBeGreaterThan(0);
  });

  it('⛔ steps with the arrow keys, pages, and goes to either end', () => {
    show(12);
    const scrollbar = bar() as HTMLElement;
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'ArrowDown' });
    });
    const stepped = scrollY();
    expect(stepped).toBeGreaterThan(0);
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'PageDown' });
    });
    expect(scrollY()).toBeGreaterThan(stepped);
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'End' });
    });
    expect(scrollY()).toBe(12 * ROW - VIEWPORT);
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'ArrowUp' });
    });
    expect(scrollY()).toBeLessThan(12 * ROW - VIEWPORT);
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'Home' });
    });
    expect(scrollY()).toBe(0);
  });

  it('says what it is and how far down it is, as the horizontal one does', () => {
    show(12);
    const scrollbar = bar() as HTMLElement;
    expect(scrollbar).toHaveAttribute('aria-orientation', 'vertical');
    expect(scrollbar).toHaveAttribute('aria-controls', 'wavelyne-arrangement-canvas');
    expect(scrollbar).toHaveAttribute('tabindex', '0');
    expect(scrollbar).toHaveAttribute('aria-valuenow', '0');
    expect(scrollbar.dataset.hint).toBeTruthy();
    act(() => {
      fireEvent.keyDown(scrollbar, { key: 'End' });
    });
    expect(scrollbar).toHaveAttribute('aria-valuenow', '100');
  });
});

describe('⛔ a header control reached from the keyboard', () => {
  it('⛔ scrolls its track into view, through the same position', () => {
    show(12);
    const last = screen.getByTestId(`track-mute-${idOf(10)}`);
    act(() => {
      last.focus();
    });
    // ⚠ Row 11 runs from 960 to 1 056 px; in a 300 px viewport that is a
    // position of at least 756, and the canvas reads the same number.
    expect(scrollY(), 'the track the focus went to is still below the fold').toBeGreaterThanOrEqual(
      11 * ROW - VIEWPORT,
    );
    expect(scrollY()).toBeLessThanOrEqual(10 * ROW);
  });

  it('⚠ but a pointer’s press does not move the row out from under the pointer', () => {
    // ⚠ A press focuses what it lands on, which is already on screen; moving the
    // row then would take the button away before the release, and the click
    // with it. Keyboard focus is told by the press (the fleet's rule), never by
    // `:focus-visible`.
    show(12);
    const half = screen.getByTestId(`track-mute-${idOf(3)}`);
    act(() => {
      fireEvent.pointerDown(half, { button: 0, pointerId: 1 });
      half.focus();
      fireEvent.pointerUp(half, { button: 0, pointerId: 1 });
    });
    expect(scrollY()).toBe(0);
  });
});

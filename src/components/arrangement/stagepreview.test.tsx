/**
 * ⛔⛔ **THE RULER'S HOVER PREVIEW OF THE STAGE** — Phase M3, TASK-372 (Handscore's transport
 * preview, its owner instruction 57).
 *
 * Hovering the ruler — or dragging it, which scrubs — shows the stage at the tick under the
 * pointer, 280 CSS px wide, while the stage panel is open. ⛔ And before the stage has ever
 * opened it shows nothing and fetches nothing: three is the stage's door's (`stage/open.ts`).
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult, door } = vi.hoisted(() => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({} as { value?: unknown; error?: string })),
  door: { loadStage: vi.fn() },
}));

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend: () => true }));
vi.mock('../../stage/open', () => door);
vi.mock('./draw', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  prepareCanvas: vi.fn(() => null),
  readPalette: vi.fn(() => ({})),
}));

const { resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { useLiveStage } = await import('../../stage/live');
const { PREVIEW_W } = await import('../../stage/Preview');
const { Ruler } = await import('./Ruler');

/** One bar is 96 px. */
const PIXELS_PER_TICK = 96 / FIXTURE_BAR;

function seed(): void {
  act(() => {
    useArrangement.setState({ view: emptyView(), pixelsPerTick: PIXELS_PER_TICK, scrollTicks: 0 });
  });
  setCanvasWidth(800);
}

function ruler(): HTMLElement {
  const element = screen.getByTestId('arrangement-ruler');
  element.getBoundingClientRect = () =>
    ({ left: 0, top: 40, width: 800, height: 22, right: 800, bottom: 62, x: 0, y: 40 }) as DOMRect;
  return element;
}

const hover = (element: HTMLElement, x: number) =>
  fireEvent.pointerMove(element, { clientX: x, clientY: 50, pointerId: 1 });

beforeEach(() => {
  resetArrangementForTest();
  door.loadStage.mockReset();
  useLiveStage.setState({ stage: null });
  seed();
});

describe('⛔ the stage at the tick under the pointer (TASK-372)', () => {
  it('⛔ shows nothing and loads nothing before the stage has opened', () => {
    render(<Ruler />);
    hover(ruler(), 3 * 96);
    expect(screen.queryByTestId('stage-preview')).toBeNull();
    expect(document.querySelector('canvas[width="280"]')).toBeNull();
    // ⛔ three is fetched by the stage's door alone, the first time the stage opens.
    expect(door.loadStage).not.toHaveBeenCalled();
  });

  it('draws the stage at the hovered tick, 280 px wide, under the ruler — and goes as the pointer does', () => {
    const previewTick = vi.fn();
    useLiveStage.setState({ stage: { previewTick } });
    render(<Ruler />);
    const element = ruler();
    // Two bars and a half in.
    hover(element, 2.5 * 96);
    const preview = screen.getByTestId('stage-preview');
    expect(preview).toHaveAttribute('data-tick', String(2.5 * FIXTURE_BAR));
    expect(preview).toHaveAttribute('aria-hidden', 'true');
    const canvas = preview.querySelector('canvas')!;
    expect(canvas.width).toBe(PREVIEW_W);
    expect(PREVIEW_W).toBe(280);
    // Hanging from the ruler's bottom, kept inside its ends.
    expect(preview.style.top).toBe('62px');
    expect(preview.style.left).toBe(`${2.5 * 96}px`);
    expect(previewTick).toHaveBeenLastCalledWith(2.5 * FIXTURE_BAR, canvas);
    // Near the start, the window stays inside the ruler.
    hover(element, 10);
    expect(screen.getByTestId('stage-preview').style.left).toBe(`${PREVIEW_W / 2}px`);
    fireEvent.pointerLeave(element);
    expect(screen.queryByTestId('stage-preview')).toBeNull();
    expect(door.loadStage).not.toHaveBeenCalled();
  });

  it('follows a drag too, which scrubs', () => {
    const previewTick = vi.fn();
    useLiveStage.setState({ stage: { previewTick } });
    render(<Ruler />);
    const element = ruler();
    fireEvent.pointerDown(element, { clientX: 96, clientY: 50, pointerId: 1 });
    hover(element, 4 * 96);
    expect(previewTick).toHaveBeenLastCalledWith(4 * FIXTURE_BAR, expect.any(HTMLCanvasElement));
    expect(callBackend).toHaveBeenCalledWith('transport_locate', {
      subticks: expect.any(Number) as number,
    });
  });
});

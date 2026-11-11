/**
 * ⛔⛔ **THE RULER'S OWN MENU: A METRE CHANGE MID-SONG** — TASK-437S (FL Studio places a time
 * signature marker on the playlist's ruler; Wavelyne's model has carried the whole map since
 * Phase 3 and only its first mark could be set). A right-click on the ruler offers each stock
 * metre *from bar N* — the bar the pointer is in — and *Take the metre change off* where one
 * is; each ONE `setTimeSigMap` edit, so one undo. ⚠ The first mark is the toolbar's.
 * Coverage id: `@arrange.metre-change`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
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

vi.mock('./draw', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  prepareCanvas: vi.fn(() => null),
  readPalette: vi.fn(() => ({})),
}));

const { resetArrangementForTest, useArrangement } = await import('../../state/arrangement');
const { Ruler } = await import('./Ruler');

const PIXELS_PER_TICK = 0.05;
const BAR_PX = FIXTURE_BAR * PIXELS_PER_TICK;

function ruler(over: Partial<ArrangementView> = {}): HTMLElement {
  act(() => {
    useArrangement.setState({
      view: emptyView(over),
      pixelsPerTick: PIXELS_PER_TICK,
      scrollTicks: 0,
      snap: 'bar',
    });
  });
  render(<Ruler />);
  const element = screen.getByTestId('arrangement-ruler');
  element.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 800, height: 24, right: 800, bottom: 24, x: 0, y: 0 }) as DOMRect;
  return element;
}

function edits(): { do: string; [key: string]: unknown }[] {
  return callBackendResult.mock.calls
    .filter(([command]) => command === 'arrangement_edit')
    .map(([, args]) => (args as { edit: { do: string } }).edit);
}

beforeEach(() => {
  resetArrangementForTest();
  callBackendResult.mockClear();
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 1);
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
  resetArrangementForTest();
});

/**
 * ⛔⛔ **A MARKER'S ACTION** — TASK-437S (FL Studio's time-marker actions, by function): a
 * right-click on a marker offers what the transport does on reaching it — nothing, the song's
 * start, loop back from the next marker, skip on to it, stop — the current one checked; a choice
 * is ONE `setMarkers` edit. The engine's half is `wavelyne_audio::transport`'s tests. Coverage
 * id: `@arrange.marker-actions`.
 */
describe('⛔ a marker’s action, from the ruler', () => {
  const MARKERS = [
    { tick: FIXTURE_BAR * 2, name: 'Verse', color: 0 },
    { tick: FIXTURE_BAR * 6, name: 'Hook', color: 0, action: 'skip' as const },
  ];

  it('⛔ a right-click on a marker offers its actions, the current one checked', () => {
    const element = ruler({ markers: MARKERS });
    act(() => {
      fireEvent.contextMenu(element, { clientX: BAR_PX * 6 + 2, clientY: 10 });
    });
    expect(screen.getByTestId('ruler-menu-action-skip')).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByTestId('ruler-menu-action-none')).toHaveAttribute('aria-checked', 'false');
    act(() => {
      fireEvent.click(screen.getByTestId('ruler-menu-action-loop'));
    });
    expect(edits()).toEqual([
      {
        do: 'setMarkers',
        markers: [MARKERS[0], { ...MARKERS[1], action: 'loop' }],
      },
    ]);
  });

  it('⚠ away from a marker there is no action to offer', () => {
    const element = ruler({ markers: MARKERS });
    act(() => {
      fireEvent.contextMenu(element, { clientX: BAR_PX * 4, clientY: 10 });
    });
    expect(screen.queryByTestId('ruler-menu-action-none')).toBeNull();
  });
});

describe('⛔ a metre change mid-song, from the ruler', () => {
  it('⛔ a right-click in bar 5 offers each metre from bar 5, and one sets it', () => {
    const element = ruler();
    act(() => {
      fireEvent.contextMenu(element, { clientX: BAR_PX * 4 + 30, clientY: 10 });
    });
    expect(screen.getByTestId('ruler-menu')).toBeInTheDocument();
    act(() => {
      fireEvent.click(screen.getByTestId('ruler-menu-metre-6/8'));
    });
    expect(edits()).toEqual([
      {
        do: 'setTimeSigMap',
        map: [
          { tick: 0, numerator: 4, denominator: 4 },
          { tick: FIXTURE_BAR * 4, numerator: 6, denominator: 8 },
        ],
      },
    ]);
  });

  it('⛔ where a change is, it can be taken off — the first mark never', () => {
    const element = ruler({
      timeSigMap: [
        { tick: 0, numerator: 4, denominator: 4 },
        { tick: FIXTURE_BAR * 4, numerator: 6, denominator: 8 },
      ],
    });
    act(() => {
      fireEvent.contextMenu(element, { clientX: BAR_PX * 4 + 10, clientY: 10 });
    });
    act(() => {
      fireEvent.click(screen.getByTestId('ruler-menu-metre-remove'));
    });
    expect(edits()).toEqual([
      { do: 'setTimeSigMap', map: [{ tick: 0, numerator: 4, denominator: 4 }] },
    ]);
    // ⚠ On bar 1 there is nothing to take off: the first mark is the toolbar's.
    act(() => {
      fireEvent.contextMenu(element, { clientX: 20, clientY: 10 });
    });
    expect(screen.queryByTestId('ruler-menu-metre-remove')).toBeNull();
  });
});

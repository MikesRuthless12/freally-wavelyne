/**
 * ⛔⛔ **A DEVICE CAN BE DRAGGED FROM THE BROWSER INTO THE RACK** — TASK-103D.
 *
 * ▶ **Found by `/code-review` at the Phase 8 closeout, 2026-09-04.**
 * `pickUpPlugin` had **zero callers** anywhere in `src/`; nothing called
 * `startPointerDrag` in `PLUGIN_DRAG_GROUP`; the browser rows carried no drag
 * handlers at all. So `ChainDropTarget` computed a refusal on every rack
 * refresh and threw it away, because `picked` was never set and `active` was
 * never true — **the whole drop apparatus was unreachable**, and the *Add*
 * button was the only way into `add_device`.
 *
 * ⛔ **This is the gate that would have caught it**, and it drives the same
 * pointer events WebView2 delivers: `draggable` is dead in the shipped
 * application, so a test that dispatched `dragstart` would be green over a
 * feature that does nothing. See `lib/pointerDrag.ts`.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceRow } from '../../bindings/DeviceRow';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetAddGuardForTest, resetPluginsForTest, useRack } from '../../state/plugins';
import { resetPreviewForTest } from '../../state/preview';
import { useMixer } from '../../state/seam';

import { Browser } from './Browser';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const REVERB: DeviceRow = {
  typeId: 'chamber',
  name: 'Chamber',
  whatItIs: 'algorithmic room and hall reverb',
  domain: 'audio',
  canHear: true,
  needsSample: false,
  pitchMod: false,
  family: '',
  roles: [],
};

/** ⚠ The rack the drag lands in: two devices, so there are three gaps. */
function rackWithTwo(refusals: { index: number; refusal: string }[] = []): void {
  useRack.setState({
    view: {
      track: 'track-1',
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [
        {
          domain: 'audio',
          // ⚠ **One entry per gap**, with the refusal REPLACING the open one —
          // `gapRefusal` finds the first match, so appending a second entry for
          // the same index would be a fixture that quietly tests nothing.
          gaps: [0, 1, 2].map((index) => ({
            index,
            refusal: refusals.find((one) => one.index === index)?.refusal ?? null,
          })),
        },
      ],
    },
  });
}

function inInstruments(): void {
  // ⚠ Only the selection: a full `ChannelStrip` is fourteen fields this test
  // has no opinion about, and the lane filter is 's job in Rust.
  useMixer.setState({ selected: 'track-1' });
  useBrowser.setState({
    home: { places: [], roots: [], kits: [] },
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'audioEffects' }],
      cursor: 1,
    },
    devices: [REVERB],
    listing: { path: '', parent: null, entries: [], hasRoot: false },
  });
}

/** Drags a row and releases it over a gap, the way a pointer really does. */
function dragTo(row: HTMLElement, gapId: string): void {
  fireEvent.pointerDown(row, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
  // ⚠ Past `THRESHOLD_PX`, or the press is still a click.
  fireEvent.pointerMove(window, { pointerId: 1, clientX: 40, clientY: 40 });
  const gap = document.createElement('div');
  gap.setAttribute('data-drag-group', 'plugin');
  gap.setAttribute('data-drag-id', gapId);
  document.body.append(gap);
  fireEvent.pointerUp(gap, { pointerId: 1, clientX: 40, clientY: 40 });
  gap.remove();
}

/** What `device_add` was asked for, if it was asked at all. */
function askedToAdd(): Record<string, unknown> | undefined {
  // ⚠ `addDevice` goes through `callBackendResult`, because a refusal is a
  // sentence the rack shows rather than a thrown error.
  return vi.mocked(callBackendResult).mock.calls.find(([command]) => command === 'device_add')?.[1];
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetPluginsForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  resetAddGuardForTest();
});

describe('dragging a device out of the browser', () => {
  it('⛔⛔ lands it in the rack, at the gap it was dropped on', () => {
    rackWithTwo();
    inInstruments();
    render(<Browser />);

    dragTo(screen.getByTestId('browser-device-chamber'), 'gap:2');

    const asked = askedToAdd();
    expect(asked, 'the drag reached nothing — TASK-103D all over again').toBeDefined();
    expect(asked?.uid).toBe('chamber');
    expect(asked?.at).toBe(2);
  });

  it('⛔ picks the device up, so the rack can light its gaps', () => {
    // ⚠ `picked` is what `ChainDropTarget` reads. Without it every gap stays
    // dark and a producer is dragging at nothing.
    rackWithTwo();
    inInstruments();
    render(<Browser />);

    const row = screen.getByTestId('browser-device-chamber');
    fireEvent.pointerDown(row, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 40, clientY: 40 });

    expect(useRack.getState().picked?.uid).toBe('chamber');
    expect(useRack.getState().picked?.domain).toBe('audio');

    fireEvent.pointerUp(window, { pointerId: 1, clientX: 40, clientY: 40 });
    // ⛔ And it puts it down again: a cancelled drag that left this set would
    // leave every gap lit for the rest of the session.
    expect(useRack.getState().picked).toBeUndefined();
  });

  it('⛔ a gap that refuses this device takes nothing', () => {
    // ⚠ **Asked again at the drop**, not trusted from the drawing: a producer
    // can release over a gap that lit red, and § 2.4a's rule is one rule — in
    // Rust — asked twice rather than two rules that can disagree.
    rackWithTwo([{ index: 2, refusal: 'an audio effect cannot go before the instrument' }]);
    inInstruments();
    render(<Browser />);

    dragTo(screen.getByTestId('browser-device-chamber'), 'gap:2');

    expect(askedToAdd()).toBeUndefined();
  });

  it('a drop on nothing adds nothing', () => {
    rackWithTwo();
    inInstruments();
    render(<Browser />);

    const row = screen.getByTestId('browser-device-chamber');
    fireEvent.pointerDown(row, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 40, clientY: 40 });
    fireEvent.pointerUp(window, { pointerId: 1, clientX: 40, clientY: 40 });

    expect(askedToAdd()).toBeUndefined();
  });

  it('⛔ a press that never moves is a click, not a drag', () => {
    // ⚠ The row is also a selection target. A gesture that dragged on the first
    // pixel would eat every click on the list.
    rackWithTwo();
    inInstruments();
    render(<Browser />);

    const row = screen.getByTestId('browser-device-chamber');
    fireEvent.pointerDown(row, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerUp(row, { pointerId: 1, clientX: 1, clientY: 1 });

    expect(useRack.getState().picked).toBeUndefined();
    expect(askedToAdd()).toBeUndefined();
  });
});

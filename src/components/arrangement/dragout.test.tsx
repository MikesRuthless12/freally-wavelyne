/**
 * ⛔⛔ **THE HANDLES A TRACK LEAVES THE WINDOW BY** — TASK-367.
 *
 * ▶ A track's header carries a handle, the toolbar carries one for the whole
 * arrangement beside the MIDI-or-audio choice, and every one of them is made
 * of POINTER events: an HTML5 drag never leaves the webview, and inside
 * WebView2 it never reaches the page either (`lib/pointerDrag.ts`).
 *
 * ⚠ What these hold: a handle is drawn only where Rust says there is a drag
 * source; a click picks a track (the toggle's look: lit green when picked); a
 * press that travels prepares and starts a drag of the right tracks in the
 * right format; a press that does not travel is cancelled; and a handle's
 * press never starts the header's own regrouping drag underneath it.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, onTestFinished, vi } from 'vitest';

import '../../i18n';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((command: string, _args?: Record<string, unknown>) => {
    if (command === 'drag_status') return Promise.resolve({ value: { state: 'ready' } });
    if (command === 'drag_start') return Promise.resolve({ value: 'copied' });
    return Promise.resolve({ value: null });
  }),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { resetDragOutForTest, useDragOut } from '../../state/dragout';
import { useArrangement } from '../../state/seam';
import { emptyView } from '../../test/arrangement';

import { DragOutBar, TrackDragHandle } from './DragOut';
import { TrackHeader } from './TrackHeader';

const TRACK_A = '11111111-1111-4111-8111-111111111111';
const TRACK_B = '22222222-2222-4222-8222-222222222222';

function track(overrides: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: TRACK_A,
    kind: 'midi',
    name: 'Bass',
    color: 0x00c8_5a5a,
    height: 96,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: true,
    clipCount: 2,
    drumKit: false,
    comp: [],
    ...overrides,
  };
}

const TRACKS = [track(), track({ id: TRACK_B, name: 'Keys' })];

const called = (command: string) =>
  callBackendResult.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

/** Press, travel past the threshold, and hold. */
function dragFrom(handle: HTMLElement): void {
  act(() => {
    fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(handle, { clientX: 40, clientY: 10, pointerId: 1 });
  });
}

beforeEach(() => {
  resetDragOutForTest();
  useDragOut.setState({ supported: true });
  // ⚠ The handle reads the arrangement's tracks from the store at the press.
  useArrangement.setState({ view: emptyView({ tracks: TRACKS }) });
  callBackend.mockClear();
  callBackendResult.mockClear();
  // ⚠ jsdom draws nothing: the picture is `null`, which is a drag with a plain
  // cursor — the case `drawDragPreview` promises never stops one.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
});

describe('⛔ a track’s drag handle', () => {
  it('⛔ is not drawn where this build has no drag source', () => {
    useDragOut.setState({ supported: false });
    render(<TrackDragHandle track={TRACKS[0]!} />);
    expect(screen.queryByTestId(`drag-handle-${TRACK_A}`)).toBeNull();
  });

  it('⛔ a click picks the track to go with others, and the handle says so', () => {
    render(<TrackDragHandle track={TRACKS[0]!} />);
    const handle = screen.getByTestId(`drag-handle-${TRACK_A}`);
    // ⚠ A toggle: gray off, lit green when on — `aria-pressed` is what the
    // strip button's on rule reads (`toggles.test.ts`).
    expect(handle).toHaveAttribute('aria-pressed', 'false');
    fireEvent.click(handle);
    expect(handle).toHaveAttribute('aria-pressed', 'true');
    expect(useDragOut.getState().picked).toEqual([TRACK_A]);
    fireEvent.click(handle);
    expect(handle).toHaveAttribute('aria-pressed', 'false');
  });

  it('⛔⛔ a press that travels drags the picked tracks, in the chosen format', async () => {
    useDragOut.setState({ picked: [TRACK_A, TRACK_B], format: 'audio' });
    render(<TrackDragHandle track={TRACKS[1]!} />);

    dragFrom(screen.getByTestId(`drag-handle-${TRACK_B}`));

    await waitFor(() => {
      expect(called('drag_start')).toHaveLength(1);
    });
    expect(called('drag_prepare')).toEqual([
      { tracks: [TRACK_A, TRACK_B], whole: false, format: 'audio' },
    ]);
    // ⚠ Two files, so the shell is told what Ctrl changes.
    const told = called('drag_start')[0]?.told as { plain?: unknown; stacked?: unknown } | null;
    expect(typeof told?.plain).toBe('string');
    expect(typeof told?.stacked).toBe('string');
    expect(told?.plain).not.toBe(told?.stacked);
  });

  it('⚠ a press on a handle that is not picked drags that track alone', async () => {
    useDragOut.setState({ picked: [TRACK_B] });
    render(<TrackDragHandle track={TRACKS[0]!} />);

    dragFrom(screen.getByTestId(`drag-handle-${TRACK_A}`));

    await waitFor(() => {
      expect(called('drag_start')).toHaveLength(1);
    });
    expect(called('drag_prepare')).toEqual([{ tracks: [TRACK_A], whole: false, format: 'midi' }]);
    // ⚠ One file has one layout: nothing for the shell to say about Ctrl.
    expect(called('drag_start')[0]?.told).toBeNull();
  });

  it('⛔ the click that ends a drag does not pick the track as well', async () => {
    // ▶ The pointer is captured, so a drag released over another window still
    // delivers a `click` to the handle — which would pick the track every
    // time a producer finished dragging it out.
    render(<TrackDragHandle track={TRACKS[0]!} />);
    const handle = screen.getByTestId(`drag-handle-${TRACK_A}`);
    dragFrom(handle);
    await waitFor(() => {
      expect(called('drag_start')).toHaveLength(1);
    });
    act(() => {
      fireEvent.pointerUp(handle, { clientX: 40, clientY: 10, pointerId: 1 });
      fireEvent.click(handle);
    });
    expect(useDragOut.getState().picked).toEqual([]);
  });

  it('⛔⛔ a press that never travels prepares nothing: a click is a pick, never a render', async () => {
    // ▶ Review, 2026-10-30 (C-3, B-4): every press ran `drag_prepare`, and in
    // Audio mode that captured every hosted plugin's state and started an
    // export sandbox for each, for a click that only picked the track.
    useDragOut.setState({ format: 'audio' });
    render(<TrackDragHandle track={TRACKS[0]!} />);
    const handle = screen.getByTestId(`drag-handle-${TRACK_A}`);
    act(() => {
      fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.pointerUp(handle, { clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.click(handle);
    });
    await act(async () => {
      await new Promise((settle) => setTimeout(settle, 50));
    });
    expect(called('drag_prepare')).toHaveLength(0);
    expect(called('drag_start')).toHaveLength(0);
    expect(handle).toHaveAttribute('aria-pressed', 'true');
  });

  it('⛔ a click on a track with nothing to drag shows no failure', async () => {
    // ▶ Review, 2026-10-30 (C-2): picking an audio track in MIDI mode by a
    // click ran a prepare that Rust refused at once (*none of these tracks
    // hold notes*), and the bar kept saying so until it was dismissed.
    const usual = callBackendResult.getMockImplementation();
    callBackendResult.mockImplementation((command: string) =>
      command === 'drag_status'
        ? Promise.resolve({ value: { state: 'failed', reason: 'none of these tracks hold notes' } })
        : Promise.resolve({ value: null }),
    );
    onTestFinished(() => {
      if (usual !== undefined) callBackendResult.mockImplementation(usual);
    });
    const audio = track({ kind: 'audio' });
    render(
      <>
        <TrackDragHandle track={audio} />
        <DragOutBar tracks={[audio]} />
      </>,
    );
    const handle = screen.getByTestId(`drag-handle-${TRACK_A}`);
    act(() => {
      fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10, pointerId: 1 });
    });
    await act(async () => {
      await new Promise((settle) => setTimeout(settle, 100));
    });
    act(() => {
      fireEvent.pointerUp(handle, { clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.click(handle);
    });
    expect(screen.queryByTestId('drag-problem')).toBeNull();
    expect(useDragOut.getState().phase).not.toBe('failed');
    expect(handle).toHaveAttribute('aria-pressed', 'true');
  });

  it('⛔ lives in the track’s header, and its press is not the header’s regrouping drag', () => {
    const onStart = vi.fn();
    render(<TrackHeader track={TRACKS[0]!} regroup={{ group: 'track-header', onStart }} />);
    const handle = screen.getByTestId(`drag-handle-${TRACK_A}`);
    act(() => {
      fireEvent.pointerDown(handle, { button: 0, clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.pointerMove(handle, { clientX: 10, clientY: 80, pointerId: 1 });
      fireEvent.pointerUp(handle, { clientX: 10, clientY: 80, pointerId: 1 });
    });
    expect(onStart).not.toHaveBeenCalled();
  });
});

describe('⛔ the toolbar’s drag-out controls', () => {
  it('⛔ MIDI or audio is a segmented switch, one chosen', () => {
    render(<DragOutBar tracks={TRACKS} />);
    const midi = screen.getByTestId('drag-format-midi');
    const audio = screen.getByTestId('drag-format-audio');
    // ⛔ THE LAYOUT PASS (TASK-437I): one of two is a segmented switch — radios.
    expect(midi).toHaveAttribute('aria-checked', 'true');
    expect(audio).toHaveAttribute('aria-checked', 'false');

    fireEvent.click(audio);

    expect(useDragOut.getState().format).toBe('audio');
    expect(midi).toHaveAttribute('aria-checked', 'false');
    expect(audio).toHaveAttribute('aria-checked', 'true');
  });

  it('⛔ the arrangement’s handle drags the whole arrangement', async () => {
    render(<DragOutBar tracks={TRACKS} />);

    dragFrom(screen.getByTestId('drag-arrangement'));

    await waitFor(() => {
      expect(called('drag_start')).toHaveLength(1);
    });
    expect(called('drag_prepare')).toEqual([{ tracks: [], whole: true, format: 'midi' }]);
  });

  it('⚠ shows what Rust refused, in its own words', () => {
    useDragOut.setState({ phase: 'failed', problem: 'that track is not in this project' });
    render(<DragOutBar tracks={TRACKS} />);
    expect(screen.getByTestId('drag-problem')).toHaveTextContent(
      'that track is not in this project',
    );
  });

  it('⚠ draws nothing where this build has no drag source', () => {
    useDragOut.setState({ supported: false });
    render(<DragOutBar tracks={TRACKS} />);
    expect(screen.queryByTestId('drag-arrangement')).toBeNull();
    expect(screen.queryByTestId('drag-format-midi')).toBeNull();
  });
});

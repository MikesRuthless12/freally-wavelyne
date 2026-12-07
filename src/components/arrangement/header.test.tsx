/**
 * The arrangement's track headers.
 *
 * ⛔ **Two claims here, and both were found by driving the shipped binary
 * rather than by any gate.**
 *
 *   1. The grouping drag is made of **pointer** events. The HTML5 version was
 *      wired, correct, covered by a passing test and completely dead inside
 *      WebView2, which gives every in-page drag to Tauri's file-drop handler
 *      before the page sees it. See `lib/pointerDrag.ts`.
 *   2. **The name is legible.** Six 24 px hit targets in a 196 px header left
 *      about ten pixels for a track name, so the headers shipped drawing an
 *      ellipsis and nothing else — the name now has its own line above them.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import { MAX_TRACK_NAME_LEN } from '../../state/mixer';
import type { PointerDrag } from '../../lib/pointerDrag';

import { TrackHeader } from './TrackHeader';

const edits = vi.hoisted(() => vi.fn(() => Promise.resolve()));

vi.mock('../../state/arrangement', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  edit: edits,
}));

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** ⚠ Real UUIDs: Rust parses these and refuses anything that is not one. */
const TRACK_A = '11111111-1111-4111-8111-111111111111';
const TRACK_B = '22222222-2222-4222-8222-222222222222';

function track(overrides: Partial<ArrangementTrack> = {}): ArrangementTrack {
  return {
    id: TRACK_A,
    kind: 'audio',
    name: 'Kick',
    color: 0x00c8_5a5a,
    height: 96,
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
    ...overrides,
  };
}

/** Both headers, in one document, so a drag between them has somewhere to land. */
function pair(regroup: PointerDrag): void {
  render(
    <>
      <TrackHeader track={track()} regroup={regroup} />
      <TrackHeader track={track({ id: TRACK_B, name: 'Bus', kind: 'group' })} regroup={regroup} />
    </>,
  );
}

beforeEach(() => {
  document.documentElement.removeAttribute('data-dragging');
});

describe('a track header', () => {
  it('⛔ folds one track into another through POINTER events, never drag events', () => {
    const onEnd = vi.fn();
    pair({ group: 'track-header', onEnd });

    const from = screen.getByTestId(`track-header-${TRACK_A}`);
    const onto = screen.getByTestId(`track-header-${TRACK_B}`);
    act(() => {
      fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(onto, { clientX: 0, clientY: 100 });
      fireEvent.pointerUp(onto, { clientX: 0, clientY: 100 });
    });

    expect(onEnd).toHaveBeenCalledWith(TRACK_A, TRACK_B);
  });

  it('⚠ a press that never travels is a selection, not a fold', () => {
    const onEnd = vi.fn();
    pair({ group: 'track-header', onEnd });

    const from = screen.getByTestId(`track-header-${TRACK_A}`);
    act(() => {
      fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerUp(from, { clientX: 0, clientY: 0 });
    });

    expect(onEnd).not.toHaveBeenCalled();
  });

  it('⛔ draws the name on a line of its own, above the buttons', () => {
    // ⛔ **The regression this exists for.** The name and six hit targets shared
    // one flex row, so the name was allotted about ten pixels and every header
    // in the arrangement drew an ellipsis. A producer cannot find a track they
    // cannot read the name of.
    render(<TrackHeader track={track()} />);

    const name = screen.getByText('Kick');
    const line = name.closest('.wavelyne-track-line');
    expect(line).not.toBeNull();
    // ⚠ The buttons are a SIBLING of the name's line, not a neighbour inside it.
    expect(line?.querySelector('.wavelyne-track-buttons')).toBeNull();
    expect(line?.parentElement?.querySelector('.wavelyne-track-buttons')).not.toBeNull();
  });

  it('⛔ caps how long a track may be named', () => {
    // ⛔ Owner's requirement, and the same constant the mixer's field reads.
    render(<TrackHeader track={track()} />);

    fireEvent.doubleClick(screen.getByText('Kick'));
    expect(screen.getByTestId(`track-rename-${TRACK_A}`)).toHaveAttribute(
      'maxlength',
      String(MAX_TRACK_NAME_LEN),
    );
  });

  it('⚠ a short row keeps the name and drops the buttons, not the other way round', () => {
    // ⚠ A row 28 px tall has room for a name or for six buttons, and the name is
    // the one that identifies the track. The mixer strip is where those buttons
    // live at any height.
    render(<TrackHeader track={track({ height: 30 })} />);

    expect(screen.getByText('Kick')).toBeInTheDocument();
    expect(screen.queryByTestId(`track-mute-${TRACK_A}`)).toBeNull();
  });

  it('⛔ a cancelled height drag commits nothing and puts the header back', () => {
    // ⛔ The browser cancels a pointer when the OS takes it — a touch that
    // becomes a scroll, a window that loses capture, the shell drawing over the
    // top. Without a handler the listeners LEAK and the inline height stays where
    // the drag left it while the project keeps the old one: a header the wrong
    // size for the rest of the session, and a next press that resumes a gesture
    // the producer already abandoned.
    edits.mockClear();
    render(<TrackHeader track={track()} />);
    const grip = screen.getByTestId(`track-resize-${TRACK_A}`);
    const row = grip.parentElement;
    expect(row).not.toBeNull();

    fireEvent.pointerDown(grip, { clientY: 100, pointerId: 1 });
    fireEvent.pointerMove(grip, { clientY: 160, pointerId: 1 });
    expect(row?.style.height).not.toBe('');

    fireEvent.pointerCancel(grip, { clientY: 160, pointerId: 1 });
    // ⛔ CRA16: back to the height the project HAS — not to no height at all.
    // ▶ This asserted `''`, which is the header with React's own inline height
    // stripped off: a row sized by its content, out of line with the canvas.
    expect(row?.style.height).toBe('96px');
    expect(edits).not.toHaveBeenCalled();

    // ⚠ And the listeners are gone: a stray move after the cancel must not
    // resize anything.
    fireEvent.pointerMove(grip, { clientY: 400, pointerId: 1 });
    expect(row?.style.height).toBe('96px');
    expect(edits).not.toHaveBeenCalled();
  });

  it('⛔ CRA16 — a height the model REFUSED is put back, not left where the drag was', async () => {
    // ▶ The drag writes the header's height straight onto the element, and a
    // landed edit re-renders it with the project's new height. A refused one
    // re-rendered nothing — so the header stayed at the dragged height while
    // the project, and the canvas row beside it, kept the old one.
    edits.mockClear();
    edits.mockImplementationOnce(() => Promise.resolve(false as unknown as undefined));
    render(<TrackHeader track={track()} />);
    const grip = screen.getByTestId(`track-resize-${TRACK_A}`);
    const row = grip.parentElement;

    fireEvent.pointerDown(grip, { clientY: 100, pointerId: 1 });
    fireEvent.pointerMove(grip, { clientY: 160, pointerId: 1 });
    expect(row?.style.height).toBe('156px');
    await act(async () => {
      fireEvent.pointerUp(grip, { clientY: 160, pointerId: 1 });
      await Promise.resolve();
    });

    expect(edits).toHaveBeenCalledTimes(1);
    expect(row?.style.height).toBe('96px');
  });
});

/**
 * ⛔⛔ **THE DROP HAS A CALLER** — TASK-049.
 *
 * ▶ **This project's signature defect, fourteen instances deep**: a correct
 * mechanism with nothing calling it. `state/drop.ts` is a courier, `dropTarget.ts`
 * is arithmetic, and both have gates of their own — and a producer would still
 * drag a file onto the arrangement and watch nothing happen if the frame loop
 * never asked. ⛔ **A test is not a caller**, so this one renders the real
 * `Timeline` and drives the real snapshot.
 *
 * ⚠ **It is exactly the check TASK-049 has failed twice.** The first version of
 * this feature was forty lines of `onDragOver`/`onDrop` that cannot fire in a
 * Tauri window, and the only test that touched it passed `dropAt: null` — so the
 * drop target had never been drawn once in three phases.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { DROP_DROPPED, DROP_NONE, DROP_OVER, type MeterSnapshot } from '../../lib/meterBridge';
import { resetArrangementForTest, setCanvasWidth, useArrangement } from '../../state/arrangement';
import { absorb, resetDropForTest, watchDrops } from '../../state/drop';

import { Timeline } from './Timeline';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { ArrangementView } from '../../bindings/ArrangementView';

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

const PPQ = 960;
const BAR = PPQ * 4;
/** ⚠ The canvas is offset from the window's corner, the way a real one is. */
const LEFT = 200;
const TOP = 100;

function track(id: string, kind: string): ArrangementTrack {
  return {
    id,
    kind,
    name: id,
    color: 0,
    height: 100,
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

function view(tracks: ArrangementTrack[]): ArrangementView {
  return {
    tracks,
    lengthTicks: BAR * 40,
    contentEndTicks: BAR * 40,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: 0, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 80,
  };
}

function snapshot(signals: Partial<MeterSnapshot['signals']>): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    signals: {
      seam: 0,
      attention: 0,
      panels: 0,
      dropSerial: 0,
      dropState: DROP_NONE,
      dropX: 0,
      dropY: 0,
      convertState: 0,
      convertPermille: 0,

      ...signals,
    },
  };
}

/** Puts the canvas somewhere, since jsdom lays nothing out. */
function place(): void {
  const canvas = screen.getByTestId('arrangement-canvas');
  canvas.getBoundingClientRect = () =>
    ({
      left: LEFT,
      top: TOP,
      width: 800,
      height: 400,
      right: LEFT + 800,
      bottom: TOP + 400,
      x: LEFT,
      y: TOP,
    }) as DOMRect;
}

/** Lets the pending fetches land and the frame loop run at least once. */
async function frames(): Promise<void> {
  await act(async () => {
    await new Promise((done) => {
      setTimeout(done, 40);
    });
  });
}

/** What `arrangement_drop` was asked for, if it was asked at all. */
function askedToDrop(): Record<string, unknown> | undefined {
  const call = vi
    .mocked(callBackendResult)
    .mock.calls.find(([command]) => command === 'arrangement_drop');
  return call?.[1];
}

beforeEach(() => {
  resetArrangementForTest();
  resetDropForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackendResult).mockImplementation((command: string) =>
    Promise.resolve(
      command === 'drop_candidates'
        ? { value: { window: 'main', files: [{ name: 'Kick.wav', kind: 'audio' }] } }
        : { value: undefined },
    ),
  );
  act(() => {
    useArrangement.setState({ view: view([track('audio-a', 'audio'), track('midi-b', 'midi')]) });
  });
  setCanvasWidth(800);
});

afterEach(() => {
  resetArrangementForTest();
  resetDropForTest();
});

describe('a file released on the arrangement', () => {
  it('⛔⛔ reaches the seam, on the track it was released over', async () => {
    watchDrops(undefined);
    render(<Timeline />);
    place();

    // A drag over the first row, then released there.
    act(() => {
      absorb(snapshot({ dropSerial: 1, dropState: DROP_OVER, dropX: LEFT + 400, dropY: TOP + 50 }));
    });
    await frames();
    act(() => {
      absorb(
        snapshot({ dropSerial: 2, dropState: DROP_DROPPED, dropX: LEFT + 400, dropY: TOP + 50 }),
      );
    });
    await frames();

    const asked = askedToDrop();
    expect(asked, 'nothing asked the seam to land the drop').toBeDefined();
    expect(asked?.track).toBe('audio-a');
    expect(typeof asked?.startTick).toBe('number');
  });

  it('⛔ a MIDI file released on an audio lane asks for nothing at all', async () => {
    // ▶ *"It does not create a track silently."* The refusal is the whole
    // feature here: a drop that quietly made a fourteenth track is worse than
    // one that does nothing.
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        command === 'drop_candidates'
          ? { value: { window: 'main', files: [{ name: 'Verse.mid', kind: 'midi' }] } }
          : { value: undefined },
      ),
    );
    watchDrops(undefined);
    render(<Timeline />);
    place();

    act(() => {
      absorb(snapshot({ dropSerial: 3, dropState: DROP_OVER, dropX: LEFT + 100, dropY: TOP + 50 }));
    });
    await frames();
    act(() => {
      absorb(
        snapshot({ dropSerial: 4, dropState: DROP_DROPPED, dropX: LEFT + 100, dropY: TOP + 50 }),
      );
    });
    await frames();

    expect(askedToDrop()).toBeUndefined();
    // ⛔⛔ **AND IT IS DISMISSED, NOT LEFT LYING THERE** — found by the security
    // review. A refused drop that stayed in the seam kept the operating
    // system's paths resident with the state still *dropped*, and the page's
    // latch re-armed every frame: a later scroll that put an accepting lane
    // under the same coordinates would land those files with no new gesture.
    const dismissed = vi
      .mocked(callBackendResult)
      .mock.calls.some(([command]) => command === 'drop_dismiss');
    expect(dismissed, 'the refused drop was left in the seam').toBe(true);
  });

  it('⛔ released below the last track, it asks for a NEW one', async () => {
    // ▶ *"Dropping into empty space DOES create the correct track kind, named
    // after the file."* `track: null` is how the seam is told that.
    watchDrops(undefined);
    render(<Timeline />);
    place();

    act(() => {
      absorb(
        snapshot({ dropSerial: 5, dropState: DROP_OVER, dropX: LEFT + 300, dropY: TOP + 350 }),
      );
    });
    await frames();
    act(() => {
      absorb(
        snapshot({ dropSerial: 6, dropState: DROP_DROPPED, dropX: LEFT + 300, dropY: TOP + 350 }),
      );
    });
    await frames();

    const asked = askedToDrop();
    expect(asked, 'empty ground asked for nothing').toBeDefined();
    expect(asked?.track).toBeNull();
  });

  it('⛔⛔ asks ONCE, however many frames go by', async () => {
    // ⚠ The frame loop runs sixty times a second. A drop read as a level rather
    // than an edge is sixty imports of the same file.
    watchDrops(undefined);
    render(<Timeline />);
    place();

    act(() => {
      absorb(snapshot({ dropSerial: 7, dropState: DROP_OVER, dropX: LEFT + 200, dropY: TOP + 50 }));
    });
    await frames();
    act(() => {
      absorb(
        snapshot({ dropSerial: 8, dropState: DROP_DROPPED, dropX: LEFT + 200, dropY: TOP + 50 }),
      );
    });
    await frames();
    await frames();
    await frames();

    const asks = vi
      .mocked(callBackendResult)
      .mock.calls.filter(([command]) => command === 'arrangement_drop');
    expect(asks).toHaveLength(1);
  });
});

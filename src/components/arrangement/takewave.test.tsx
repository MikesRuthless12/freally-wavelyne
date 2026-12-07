/**
 * ⛔⛔ **THE ARRANGEMENT DRAWS A TAKE'S OWN WAVEFORM WHILE IT IS WRITTEN** — TASK-900 (the
 * owner, 2026-11-16: *"ensure that when you record a vocal take, that it shows the waveform as
 * it is recording it, not waiting until after the vocal take is done recording to show you the
 * waveform that is being drawn"*).
 *
 * The whole path on the page, with the real surface: the recorder says a take is open, the
 * page reads its shape (`record_shape`), and the frame the arrangement paints carries those
 * peaks on the armed track — with no input monitoring anywhere, which is the case he reported.
 * `takeScope.test.ts` holds the reads and `waveformscroll.test.ts` the drawing; this is the
 * wire between them, which is where a mechanism nobody calls would hide.
 *
 * Coverage id: `@record.live-waveform`.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { RecordStatus } from '../../bindings/RecordStatus';
import type { TakeShape } from '../../bindings/TakeShape';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';
import { countPaints, type PaintCount } from '../../test/paintCount';

import type * as Draw from './draw';

/** What the recorder says. */
const recorder = {
  status: null as RecordStatus | null,
  shape: null as TakeShape | null,
  asked: [] as number[],
};

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn((name: string, args?: { from?: number }) => {
    if (name === 'record_status') return Promise.resolve(recorder.status ?? undefined);
    if (name === 'record_shape') {
      recorder.asked.push(args?.from ?? -1);
      return Promise.resolve(recorder.shape ?? undefined);
    }
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

/** ⚠ The real painter, watched: what the arrangement hands it is the claim. */
const paint = vi.fn();
vi.mock('./draw', async (actual) => {
  const real = await actual<typeof Draw>();
  return {
    ...real,
    paint: (ctx: CanvasRenderingContext2D, frame: Draw.Frame) => {
      paint(frame);
      real.paint(ctx, frame);
    },
  };
});

const { resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { resetMetersForTest } = await import('../../state/meters');
const { useMixer } = await import('../../state/seam');
const { TAKE_SHAPE_POLL_MS, resetLiveTakeForTest } = await import('../../state/takeScope');
const { refreshRecord, useTransport } = await import('../../state/transport');
const { Timeline } = await import('./Timeline');

const VOCAL: ArrangementTrack = {
  id: 'vocal',
  kind: 'audio',
  name: 'Vocal',
  color: 0,
  height: 100,
  parentId: null,
  depth: 0,
  muted: false,
  soloed: false,
  armed: true,
  // ⛔ Not monitored: the take the owner watched grow as a flat line.
  monitor: false,
  frozen: false,
  hasGenerator: false,
  clipCount: 0,
  drumKit: false,
  comp: [],
};

function status(over: Partial<RecordStatus> = {}): RecordStatus {
  return {
    armed: true,
    writing: true,
    lastTake: null,
    lastFrames: 0,
    truncatedBy: null,
    dropped: 0,
    recordFromTick: FIXTURE_BAR,
    finishing: false,
    placedOn: null,
    placementProblem: null,
    ...over,
  };
}

function shape(high: number[]): TakeShape {
  return {
    framesPerPeak: 512,
    sampleRate: 48_000,
    frames: high.length * 512,
    startTick: FIXTURE_BAR,
    lengthTicks: FIXTURE_BAR,
    closed: high.length,
    from: 0,
    low: high.map((value) => 255 - value),
    high,
    rms: [],
  };
}

/** The take the last painted frame carried. */
function painted(): Draw.Frame['recording'] {
  const frame = paint.mock.calls.at(-1)?.[0] as Draw.Frame | undefined;
  return frame?.recording ?? null;
}

let count: PaintCount;

beforeEach(() => {
  vi.useFakeTimers();
  resetArrangementForTest();
  resetMetersForTest();
  resetLiveTakeForTest();
  useTransport.setState({ record: null });
  recorder.status = null;
  recorder.shape = null;
  recorder.asked = [];
  paint.mockClear();
  count = countPaints();
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [VOCAL] }),
      clips: [],
      pixelsPerTick: 0.05,
      scrollTicks: 0,
    });
    useMixer.setState({
      strips: [{ id: 'strip', trackId: 'vocal', armed: true, meter: 3 } as unknown as ChannelStrip],
    });
  });
  setCanvasWidth(800);
});

afterEach(() => {
  count.restore();
  resetLiveTakeForTest();
  resetArrangementForTest();
  resetMetersForTest();
  vi.useRealTimers();
});

/** A take opens, as the recorder's answer to the page's own read says. */
async function open(): Promise<void> {
  recorder.status = status();
  await act(async () => {
    await refreshRecord();
  });
}

describe('⛔ a take being written, on the arrangement', () => {
  it('⛔ the growing clip carries the take’s own peaks before the take has ended', async () => {
    render(<Timeline />);
    count.frame();
    recorder.shape = shape([150, 190, 240, 170]);
    await open();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(TAKE_SHAPE_POLL_MS);
    });
    count.frame();
    const take = painted();
    expect(take, 'no take was painted while it was open').not.toBeNull();
    expect(take?.trackId).toBe('vocal');
    expect(take?.startTick).toBe(FIXTURE_BAR);
    // ⛔ The take's own waveform, with the track not monitoring anything.
    expect(take?.shape?.high).toEqual([150, 190, 240, 170]);
    expect(take?.shape?.lengthTicks).toBe(FIXTURE_BAR);
    expect(screen.getByTestId('arrangement-canvas')).toBeTruthy();
  });

  it('⛔ a read that brought new peaks is painted on the next frame, and a quiet one is not', async () => {
    render(<Timeline />);
    recorder.shape = shape([150]);
    await open();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(TAKE_SHAPE_POLL_MS);
    });
    count.frame();
    paint.mockClear();
    // ⚠ Nothing new from the recorder: the same peaks, the playhead where it was.
    count.frames(3);
    expect(paint).not.toHaveBeenCalled();
    recorder.shape = { ...shape([150, 200]), from: 1, low: [55], high: [200] };
    await act(async () => {
      await vi.advanceTimersByTimeAsync(TAKE_SHAPE_POLL_MS);
    });
    count.frame();
    expect(painted()?.shape?.high).toEqual([150, 200]);
  });

  it('⛔ keeps the shape through the finish, and lets it go once the clip has landed', async () => {
    render(<Timeline />);
    recorder.shape = shape([150, 190]);
    await open();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(TAKE_SHAPE_POLL_MS);
    });
    // Stop: the file is being closed and placed.
    recorder.status = status({ writing: false, finishing: true });
    await act(async () => {
      await refreshRecord();
    });
    count.frame();
    expect(painted()?.shape?.high, 'the take vanished while it was still being placed').toEqual([
      150, 190,
    ]);
    // Landed: the clip draws from its own scan now, and nothing of the live shape is kept.
    recorder.status = status({
      writing: false,
      finishing: false,
      placedOn: 'Vocal',
      lastTake: 'take-1.wav',
    });
    await act(async () => {
      await refreshRecord();
    });
    count.frame();
    expect(painted()).toBeNull();
  });
});

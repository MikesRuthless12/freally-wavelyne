/**
 * ⛔⛔ **THE ARRANGEMENT PAINTS WHEN ITS PICTURE CHANGED, NOT EVERY FRAME** —
 * TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
 * ram and cpu usage"*).
 *
 * ▶ The timeline and the ruler each painted their whole canvas sixty times a
 * second for as long as they were mounted — the transport stopped, nothing
 * under the pointer, every bar, clip and waveform drawn again for a picture
 * that had not changed. See `lib/paintGate.ts`.
 *
 * Each case drives the real surface with a counting 2D context
 * (`test/paintCount.ts`): what is asserted is how many drawing calls reached the
 * canvas, frame by frame. Coverage id: `@perf.idle`.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';
import { countPaints, type PaintCount } from '../../test/paintCount';
import { idleSnapshot } from '../../test/snapshot';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { HEARTBEAT_MS } = await import('../../lib/paintGate');
const { SUBTICKS_PER_TICK, resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('../../state/arrangement');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { Timeline } = await import('./Timeline');
const { Ruler } = await import('./Ruler');

function track(id: string): ArrangementTrack {
  return {
    id,
    kind: 'midi',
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
    clipCount: 1,
    drumKit: false,
    comp: [],
  };
}

function clip(id: string, startTick: number): ArrangementClip {
  return {
    id,
    trackId: 'midi',
    startTick,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: true,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

let count: PaintCount;

/** The two canvases, mounted, their first frame painted. */
function surfaces(): { timeline: Element; ruler: Element } {
  act(() => {
    useArrangement.setState({
      view: emptyView({ tracks: [track('midi')] }),
      clips: [clip('a', 0), clip('b', FIXTURE_BAR * 2)],
      pixelsPerTick: 0.05,
      scrollTicks: 0,
    });
  });
  setCanvasWidth(800);
  render(
    <>
      <Ruler />
      <Timeline />
    </>,
  );
  const timeline = screen.getByTestId('arrangement-canvas').querySelector('canvas');
  const ruler = screen.getByTestId('arrangement-ruler').querySelector('canvas');
  if (timeline === null || ruler === null) throw new Error('a surface drew no canvas');
  count.frame();
  return { timeline, ruler };
}

function playheadAt(tick: number): void {
  act(() => {
    publishSnapshot(
      idleSnapshot(
        {},
        {
          transport: {
            position: tick * SUBTICKS_PER_TICK,
            state: 'playing',
            xruns: 0,
            seconds: 0,
            countIn: 0,
          },
        },
      ),
    );
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetMetersForTest();
  count = countPaints();
});

afterEach(() => {
  count.restore();
  vi.restoreAllMocks();
  resetArrangementForTest();
  resetMetersForTest();
});

describe('⛔ an arrangement with nothing moving is not painted again', () => {
  it('⛔ the first frame paints both canvases, and thirty still frames paint neither', () => {
    const { timeline, ruler } = surfaces();
    expect(count.paints(timeline)).toBeGreaterThan(0);
    expect(count.paints(ruler)).toBeGreaterThan(0);
    count.clear();
    count.frames(30);
    expect(count.paints(timeline)).toBe(0);
    expect(count.paints(ruler)).toBe(0);
  });

  it('⛔ a playhead that moved is painted on the next frame — both canvases', () => {
    const { timeline, ruler } = surfaces();
    count.clear();
    playheadAt(FIXTURE_BAR);
    count.frame();
    expect(count.paints(timeline)).toBeGreaterThan(0);
    expect(count.paints(ruler)).toBeGreaterThan(0);
    // ⚠ And held there, it is not painted again.
    count.clear();
    count.frames(5);
    expect(count.total()).toBe(0);
  });

  it('⛔ a pointer moving over the window paints the next frame', () => {
    const { timeline } = surfaces();
    count.clear();
    fireEvent.pointerMove(screen.getByTestId('arrangement-canvas'), { clientX: 40, clientY: 20 });
    count.frame();
    expect(count.paints(timeline)).toBeGreaterThan(0);
  });

  it('⛔ a project that changed is painted on the next frame', () => {
    const { timeline } = surfaces();
    count.clear();
    act(() => {
      useArrangement.setState({ clips: [clip('a', 0)] });
    });
    count.frame();
    expect(count.paints(timeline)).toBeGreaterThan(0);
  });

  it('⚠ an unchanged picture is painted again once the heartbeat comes round, and only then', () => {
    const clock = vi.spyOn(performance, 'now').mockReturnValue(10_000);
    const { timeline } = surfaces();
    count.clear();
    clock.mockReturnValue(10_000 + HEARTBEAT_MS - 1);
    count.frame();
    expect(count.paints(timeline)).toBe(0);
    clock.mockReturnValue(10_000 + HEARTBEAT_MS);
    count.frame();
    expect(count.paints(timeline)).toBeGreaterThan(0);
  });
});

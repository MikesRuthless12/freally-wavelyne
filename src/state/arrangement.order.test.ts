/**
 * ⛔ **Two clip requests in flight, answered in the wrong order.**
 *
 * Scrolling fast issues one `arrangement_clips` per window, and the backend does
 * not answer in a fixed time — a screenful of a forty-thousand-clip project is
 * not the same work as a screenful of an empty one. So an earlier, narrower
 * request can land AFTER a later one and overwrite the clips with the span the
 * producer has already scrolled away from.
 *
 * ⛔ **And the window it writes is what makes that permanent.** `reloadClips`
 * returns early when the window already covers the span asked for, so a window
 * that claims ticks whose clips were never loaded stays wrong until something
 * else forces a reload. Found by the Phase Gate review, below the cut.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';

const backend = vi.hoisted(() => ({
  callBackend: vi.fn(),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../lib/backend', () => backend);

const { reloadClips, setCanvasWidth, scrollToTick } = await import('./arrangement');
const { useArrangement } = await import('./seam');

const TRACK = '11111111-1111-4111-8111-111111111111';

/** A clip whose id says which request produced it. */
function clip(id: string, startTick: number): ArrangementClip {
  return {
    id,
    trackId: TRACK,
    name: id,
    startTick,
    lengthTicks: 960,
    contentOffsetTicks: 0,
    colour: null,
    muted: false,
    gainDb: 0,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    kind: 'audio',
    sourceId: null,
  } as unknown as ArrangementClip;
}

describe('the clip window', () => {
  beforeEach(() => {
    backend.callBackend.mockReset();
    setCanvasWidth(1000);
    useArrangement.setState({
      view: {
        tracks: [{ id: TRACK, kind: 'audio', name: 'Vocal', height: 80 }],
      } as never,
      clips: [],
      window: { from: 0, to: 0 },
      scrollTicks: 0,
    });
  });

  it('⛔ drops a clip reply that is no longer the newest', async () => {
    // Two requests: the first for the span at tick 0, the second after a scroll.
    // ⚠ The FIRST one answers second, which is the whole failure.
    let releaseFirst: (clips: ArrangementClip[]) => void = () => undefined;
    const first = new Promise<ArrangementClip[]>((resolve) => {
      releaseFirst = resolve;
    });

    backend.callBackend.mockImplementationOnce(() => first);
    const early = reloadClips(true);

    scrollToTick(500_000);
    backend.callBackend.mockImplementationOnce(() =>
      Promise.resolve([clip('late-and-correct', 500_000)]),
    );
    await reloadClips(true);

    expect(useArrangement.getState().clips.map((found) => found.id)).toEqual(['late-and-correct']);
    const settled = useArrangement.getState().window;

    releaseFirst([clip('early-and-stale', 0)]);
    await early;

    expect(useArrangement.getState().clips.map((found) => found.id)).toEqual(['late-and-correct']);
    // ⛔ And the window still describes the span that was actually loaded.
    expect(useArrangement.getState().window).toEqual(settled);
  });
});

/**
 * ⛔⛔ **THE SAMPLE WINDOW IS THE NEWEST ONE, AND A REVERSED CLIP'S IS MIRRORED**
 * — CRS5.
 *
 * ▶ A window read had no ticket. Zooming in started a read; zooming back out
 * past the threshold dropped the window; then the read landed and put the
 * fine-zoom picture back over a coarse view it no longer matched. ▶ And a
 * reversed clip read its FORWARD span, so at sample zoom it drew the wrong end
 * of its own take while the peak path, one zoom out, drew the right one.
 *
 * ⚠ **Replies are held open by hand**, so the order they land in is the test's
 * decision rather than the microtask queue's.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { AudioEditorView } from '../bindings/AudioEditorView';
import type { WaveWindow } from '../bindings/WaveWindow';

/** Every window asked for, with the handle that answers it. */
const windows = vi.hoisted(
  () => [] as { args: Record<string, unknown>; answer: (window: WaveWindow) => void }[],
);

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn((name: string, args: Record<string, unknown>) =>
    name === 'audio_editor_window'
      ? new Promise<WaveWindow>((resolve) => {
          windows.push({ args, answer: resolve });
        })
      : Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { refreshWindow, resetAudioEditorForTest, useAudioEditor } = await import('./audioEditor');

/** A four-bar clip over two seconds of 48 kHz audio: 25 frames a tick. */
function view(over: Partial<AudioEditorView> = {}): AudioEditorView {
  return {
    clip: 'clip-1',
    sourceId: 'take-1',
    name: 'Vocal',
    lengthTicks: 3840,
    startTick: 0,
    looping: false,
    clipFrames: 96_000,
    sourceStartFrame: 0,
    contentOffsetTicks: 0,
    sourceFrames: 96_000,
    sourceRate: 48_000,
    sessionRate: 48_000,
    ppq: 960,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    gainDb: 0,
    reversed: false,
    normalized: false,
    gainPoints: [],
    dcOffset: 0,
    stretch: 'off',
    warpBars: 0,
    canRepitch: true,
    pitchMoves: [],
    ...over,
  };
}

const FINE: WaveWindow = { fromFrame: 0, frames: 2_500, low: [-0.5], high: [0.5] };

beforeEach(() => {
  windows.length = 0;
  resetAudioEditorForTest();
});

describe('⛔ CRS5 — the sample window', () => {
  it('⛔ a read that lands after the zoom went back out does not come back', async () => {
    // 100 ticks across 1 000 px is 2.5 frames a pixel: sample zoom, so a read.
    useAudioEditor.setState({ view: view(), width: 1_000, scrollTicks: 0, shownTicks: 100 });
    const zoomedIn = refreshWindow();
    expect(windows).toHaveLength(1);

    // The whole clip across 1 000 px is 96 frames a pixel… still fine. Four
    // bars at 100 px is 960 — past the threshold, so the window is dropped.
    useAudioEditor.setState({ width: 100, shownTicks: 0 });
    await refreshWindow();
    expect(useAudioEditor.getState().window).toBeUndefined();

    windows[0]?.answer(FINE);
    await zoomedIn;
    expect(useAudioEditor.getState().window).toBeUndefined();
  });

  it('⛔ of two reads in flight, the OLDER one landing last is dropped', async () => {
    useAudioEditor.setState({ view: view(), width: 1_000, scrollTicks: 0, shownTicks: 100 });
    const first = refreshWindow();
    useAudioEditor.setState({ scrollTicks: 200 });
    const second = refreshWindow();

    const newest: WaveWindow = { ...FINE, fromFrame: 5_000 };
    windows[1]?.answer(newest);
    await second;
    windows[0]?.answer(FINE);
    await first;
    expect(useAudioEditor.getState().window).toEqual(newest);
  });

  it('⚠ the negative control — a lone read still lands', async () => {
    useAudioEditor.setState({ view: view(), width: 1_000, scrollTicks: 0, shownTicks: 100 });
    const reading = refreshWindow();
    windows[0]?.answer(FINE);
    await reading;
    expect(useAudioEditor.getState().window).toEqual(FINE);
  });

  it('⛔ a REVERSED clip reads the mirrored span — the end of the take plays first', () => {
    // The first 100 ticks of a reversed clip are the LAST 100 ticks of the
    // take: frames 93 500 to 96 000.
    useAudioEditor.setState({
      view: view({ reversed: true }),
      width: 1_000,
      scrollTicks: 0,
      shownTicks: 100,
    });
    void refreshWindow();
    expect(windows[0]?.args.fromFrame).toBe(93_500);
    expect(windows[0]?.args.frames).toBe(2_500);
  });
});

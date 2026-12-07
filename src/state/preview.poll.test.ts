/**
 * ⛔⛔ **A SILENT PREVIEW PLAYER IS ASKED FOUR TIMES A SECOND, NOT THIRTY** —
 * TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
 * ram and cpu usage"*).
 *
 * ▶ The player under the File Explorer asked `preview_state` through `invoke`
 * thirty times a second for as long as it was on screen — and the Explorer is
 * open by default — whether or not anything was sounding. ⛔ Now a player that
 * is not sounding is asked every [[IDLE_POLL_MS]]; a sound playing is followed
 * at frame-ish rate, and a press that starts, seeks or scrubs one brings the
 * fast poll back at once and holds it a moment while the sound loads.
 */

import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PreviewState } from '../bindings/PreviewState';

/** What `preview_state` answers. */
let playing = false;

const callBackend = vi.hoisted(() => vi.fn());

vi.mock('../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { IDLE_POLL_MS, previewFile, previewScrub, usePreviewPolling } = await import('./preview');

function state(): PreviewState {
  return {
    playing,
    looping: false,
    reverse: false,
    position: 0,
    frames: 48_000,
    sampleRate: 48_000,
    generation: 1,
  };
}

/** How many times the player was asked where it is. */
function asked(): number {
  return callBackend.mock.calls.filter(([command]) => command === 'preview_state').length;
}

beforeEach(() => {
  vi.useFakeTimers();
  playing = false;
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) => {
    if (command === 'preview_state') return Promise.resolve(state());
    if (command === 'preview_file') return Promise.resolve(true);
    if (command === 'preview_shape') return Promise.resolve({ low: [], high: [] });
    return Promise.resolve(undefined);
  });
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ the preview player, polled', () => {
  it('⛔ not sounding, it is asked every IDLE_POLL_MS — a few times a second, not thirty', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    // ⚠ A moment to settle from opening.
    await vi.advanceTimersByTimeAsync(2_000);
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(asked()).toBeLessThanOrEqual(Math.ceil(1_000 / IDLE_POLL_MS));
    unmount();
  });

  it('⛔ a sound playing is followed many times a second', async () => {
    playing = true;
    const { unmount } = renderHook(() => usePreviewPolling());
    await vi.advanceTimersByTimeAsync(2_000);
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(asked()).toBeGreaterThanOrEqual(25);
    unmount();
  });

  it('⛔ a press that sounds a file brings the fast poll back at once', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    await vi.advanceTimersByTimeAsync(2_000);
    await previewFile('C:/kick.wav', 'kick');
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(100);
    expect(asked()).toBeGreaterThanOrEqual(2);
    unmount();
  });

  it('⛔ a scrub of a paused sound is read back at once', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    await vi.advanceTimersByTimeAsync(2_000);
    await previewScrub(0.5);
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(50);
    expect(asked()).toBeGreaterThanOrEqual(1);
    unmount();
  });

  it('⚠ a sound another window started is caught within the idle beat, then followed', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    await vi.advanceTimersByTimeAsync(2_000);
    playing = true;
    await vi.advanceTimersByTimeAsync(IDLE_POLL_MS);
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(asked()).toBeGreaterThanOrEqual(25);
    unmount();
  });

  it('⚠ unmounted, it is not asked at all', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    unmount();
    callBackend.mockClear();
    await vi.advanceTimersByTimeAsync(1_000);
    expect(asked()).toBe(0);
  });
});

/**
 * ⛔⛔ **A HIDDEN WINDOW ASKS THE ENGINE NOTHING** — TASK-679D (L6; the owner, 2026-11-14: *"fast
 * and nimble, not slow and hogging the ram and cpu usage across the board e2e"*).
 *
 * ▶ A panel window closed by its ✕ is hidden, never destroyed (TASK-063A: it comes back where it
 * was, at once), and a minimised main window is out of sight too. The meters and the faces already
 * rested there; every other poller went on asking for nobody: the status bar's engine state once a
 * second (in every window), the preview player four times a second (the Explorer is a window of
 * its own by default), the launcher, the masking radar and the loudness meter's panels, the
 * performance meter and the MIDI settings. Now each skips its ask while `isPanelAwake()` says the
 * window is out of sight, and asks again as it shows. Coverage id: `@perf.idle-hidden`.
 */

import { act, render, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';

import type { LaunchView } from '../bindings/LaunchView';

const callBackend = vi.hoisted(() => vi.fn());

vi.mock('../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { resetPanelsForTest, usePanels } = await import('./panels');
const { watchAudio } = await import('./audio');
const { watchPerf } = await import('./perf');
const { watchMidi } = await import('./midi');
const { polledPanel } = await import('./polled');
const { usePreviewPolling } = await import('./preview');
const { resetLaunchForTest } = await import('./launch');
const { Launcher } = await import('../components/launch/Launcher');

const LAUNCH: LaunchView = {
  quantize: 'bar',
  active: false,
  rolling: false,
  playhead: 0,
  recording: false,
  taking: false,
  lastTake: null,
  tracks: [],
  scenes: [],
};

/** How many times `command` was asked. */
function asked(command: string): number {
  return callBackend.mock.calls.filter(([name]) => name === command).length;
}

function hidden(yes: boolean): void {
  act(() => {
    usePanels.setState({ awake: !yes });
  });
}

async function wait(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  resetPanelsForTest();
  resetLaunchForTest();
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) => {
    if (command === 'preview_state') {
      return Promise.resolve({
        playing: false,
        looping: false,
        reverse: false,
        position: 0,
        frames: 0,
        sampleRate: 48_000,
        generation: 0,
      });
    }
    if (command === 'launch_view') return Promise.resolve(LAUNCH);
    if (command === 'masking_enable' || command === 'masking_state') {
      return Promise.resolve({ on: true });
    }
    return Promise.resolve(undefined);
  });
});

afterEach(() => {
  resetPanelsForTest();
  vi.useRealTimers();
});

describe('⛔ out of sight, nothing is asked', () => {
  it('⛔ the status bar’s engine state', async () => {
    const stop = watchAudio();
    await wait(100);
    hidden(true);
    callBackend.mockClear();
    await wait(5_000);
    expect(asked('audio_status')).toBe(0);
    hidden(false);
    await wait(1_100);
    expect(asked('audio_status')).toBeGreaterThan(0);
    stop();
  });

  it('⛔ the performance meter', async () => {
    const stop = watchPerf();
    await wait(100);
    hidden(true);
    callBackend.mockClear();
    await wait(5_000);
    expect(asked('perf_reading')).toBe(0);
    stop();
  });

  it('⛔ the MIDI settings’ status and ports', async () => {
    const stop = watchMidi();
    await wait(100);
    hidden(true);
    callBackend.mockClear();
    await wait(5_000);
    expect(callBackend.mock.calls.length).toBe(0);
    stop();
  });

  it('⛔ a polled panel switched on (the masking radar, the loudness meter)', async () => {
    const panel = polledPanel<{ on: boolean }>('masking_enable', 'masking_state', 250);
    await act(async () => {
      await panel.enable(true);
    });
    hidden(true);
    callBackend.mockClear();
    await wait(2_000);
    expect(asked('masking_state')).toBe(0);
    hidden(false);
    await wait(500);
    expect(asked('masking_state')).toBeGreaterThan(0);
    await act(async () => {
      await panel.enable(false);
    });
  });

  it('⛔ the preview player', async () => {
    const { unmount } = renderHook(() => usePreviewPolling());
    await wait(2_000);
    hidden(true);
    callBackend.mockClear();
    await wait(2_000);
    expect(asked('preview_state')).toBe(0);
    unmount();
  });

  it('⛔ the launcher', async () => {
    render(<Launcher atTick={() => 0} />);
    await wait(500);
    hidden(true);
    callBackend.mockClear();
    await wait(3_000);
    expect(asked('launch_view')).toBe(0);
  });
});

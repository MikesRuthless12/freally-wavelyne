/**
 * ⛔⛔ **AN OPEN LAUNCHER WITH NOTHING TO LIGHT IS ASKED ONCE A SECOND** —
 * TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
 * ram and cpu usage"*).
 *
 * ▶ The launcher re-read `launch_view` every 150 ms for as long as it was open,
 * so a queued slot lights on its boundary — and with the transport stopped and
 * nothing queued, there is no boundary to light on. ⛔ Fast while the transport
 * rolls or anything is queued, taking or recording; once a second otherwise.
 */

import { act, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LaunchView } from '../../bindings/LaunchView';

const callBackend = vi.hoisted(() => vi.fn());

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { resetLaunchForTest } = await import('../../state/launch');
const { Launcher } = await import('./Launcher');

let answer: LaunchView;

function view(over: Partial<LaunchView> = {}): LaunchView {
  return {
    quantize: 'bar',
    active: false,
    rolling: false,
    playhead: 0,
    recording: false,
    taking: false,
    lastTake: null,
    tracks: [
      {
        track: 'keys',
        name: 'Keys',
        color: 0,
        kind: 'midi',
        playing: 'song',
        clip: null,
        queued: null,
      },
    ],
    scenes: [],
    ...over,
  };
}

/** How many times the launcher was re-read. */
function reads(): number {
  return callBackend.mock.calls.filter(([command]) => command === 'launch_view').length;
}

beforeEach(() => {
  vi.useFakeTimers();
  resetLaunchForTest();
  answer = view();
  callBackend.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'launch_view' ? answer : undefined),
  );
});

afterEach(() => {
  vi.useRealTimers();
});

describe('⛔ the launcher, polled', () => {
  it('⛔ stopped with nothing queued, it is re-read about once a second', async () => {
    render(<Launcher atTick={() => 0} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    callBackend.mockClear();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2_000);
    });
    expect(reads()).toBeLessThanOrEqual(2);
  });

  it('⛔ with a slot queued, it is re-read fast enough to light it on its boundary', async () => {
    answer = view({
      tracks: [
        {
          track: 'keys',
          name: 'Keys',
          color: 0,
          kind: 'midi',
          playing: 'song',
          clip: null,
          queued: { plays: 'clip', clip: 'hook', at: 3840 },
        },
      ],
    });
    render(<Launcher atTick={() => 0} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    callBackend.mockClear();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_500);
    });
    expect(reads()).toBeGreaterThanOrEqual(8);
  });

  it('⛔ rolling, it is re-read fast', async () => {
    answer = view({ rolling: true });
    render(<Launcher atTick={() => 0} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });
    callBackend.mockClear();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_500);
    });
    expect(reads()).toBeGreaterThanOrEqual(8);
  });
});

/**
 * ⛔⛔ **HAMMERING *ADD* MUST NOT SPAWN FIFTEEN PLUGIN PROCESSES.**
 *
 * ▶ Owner report: *"if i add a plugin over and over again really fast it
 * crashes the app, it shouldn't try to load it 15 times really fast into the
 * same audio/midi track and then crash the app"*.
 *
 * ⚠ **This is about the process count, not the click count.** `device_add`
 * starts a `wavelyne-hostproc` sandbox and waits for it; fifteen of those racing
 * on the UI thread is what took the app down. The guard drops the extras rather
 * than queueing them, because a producer leaning on the button wants one more
 * device and not fifteen.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackendResult, callBackend } = vi.hoisted(() => ({
  callBackendResult: vi.fn(),
  callBackend: vi.fn(),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

const { addDevice, resetAddGuardForTest } = await import('./plugins');

describe('adding a device', () => {
  beforeEach(() => {
    resetAddGuardForTest();
    vi.clearAllMocks();
    callBackend.mockResolvedValue(undefined);
  });

  it('⛔ drops the extras when the button is hammered', async () => {
    // ⚠ The backend is deliberately SLOW, which is the real case: an add that
    // returned instantly would never overlap and the guard would look
    // unnecessary. A sandbox spawn is tens of milliseconds at best.
    let release: (() => void) | undefined;
    const inFlight = new Promise<void>((resolve) => {
      release = resolve;
    });
    callBackendResult.mockImplementation(async () => {
      await inFlight;
      return { value: undefined, error: undefined };
    });

    // Fifteen clicks, as fast as the machine allows.
    const clicks = Array.from({ length: 15 }, () => addDevice('track-1', 'org.surge.xt', 0));

    expect(
      callBackendResult.mock.calls.filter((c) => c[0] === 'device_add'),
      'fifteen clicks reached the backend as fifteen sandbox spawns',
    ).toHaveLength(1);

    release?.();
    await Promise.all(clicks);
  });

  it('⚠ and takes the next one once the first has finished', async () => {
    // ⛔ **The guard must not latch.** A one-shot flag that is never cleared
    // would fix the crash by making the button work exactly once, which is a
    // worse bug and one a hurried fix produces.
    callBackendResult.mockResolvedValue({ value: undefined, error: undefined });

    await addDevice('track-1', 'org.surge.xt', 0);
    await addDevice('track-1', 'org.surge.xt', 1);

    expect(callBackendResult.mock.calls.filter((c) => c[0] === 'device_add')).toHaveLength(2);
  });
});

/**
 * ⛔ **Handscore's stores, mounted beside Wavelyne's** (TASK-352): in Phase M2
 * mounting asks `app_info` once and follows the grade while its panel is open
 * — and unmounting lets go of it.
 *
 * ⛔⛔ **M2's `/simplify`, 2026-10-30.** ▶ Mounting started the transport feed
 * and the song as well, with nothing reading either: every project change — a
 * fader's every frame moves the session's serial — was a `transport_get` and
 * then an `arrangement_get`, every placed note of four tracks across the seam.
 * They wait for Phase M3's stage now.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type * as IpcModule from './lib/ipc';
import { mountScore } from './mount';
import { useScoreApp } from './state/app';
import { closeGrade, openGrade } from './state/grade';

const { invoke, listeners } = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Set<(snapshot: unknown) => void>(),
}));

vi.mock('./lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../state/meters', () => ({
  onSnapshot: (listener: (snapshot: unknown) => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  useMeterState: { getState: () => ({ snapshot: null }) },
}));

/** A meter snapshot whose seam serial is `seam`. */
const snapshot = (seam: number) => ({
  transport: { state: 'stopped', position: 0 },
  signals: { seam },
});

/** Every snapshot listener hears `seam`. */
function publish(seam: number): void {
  for (const listener of listeners) listener(snapshot(seam));
}

const asked = (command: string) => invoke.mock.calls.filter(([name]) => name === command).length;

/** `app_info`'s answer; every other command answers an empty grade. */
const APP_INFO = {
  product: 'Freally Wavelyne',
  version: '0.7.0',
  build: 'debug',
  surface: 'standalone',
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((command: string) =>
    Promise.resolve(command === 'app_info' ? APP_INFO : { title: null }),
  );
  listeners.clear();
  closeGrade();
});

describe('mountScore (TASK-352)', () => {
  it('⛔⛔ asks app_info once, and nothing for a project change in Phase M2', async () => {
    const unmount = mountScore();
    await vi.waitFor(() => expect(useScoreApp.getState().info?.surface).toBe('standalone'));
    for (let seam = 1; seam <= 30; seam += 1) publish(seam);
    await Promise.resolve();
    expect(
      invoke.mock.calls.map(([command]) => command as string),
      'a project change asked the bridge for a store nothing reads',
    ).toEqual(['app_info']);
    expect(listeners.size, 'no snapshot listener while nothing is open').toBe(0);
    unmount();
  });

  it('⛔ follows the grade only while its panel is open, and not once unmounted (TASK-364)', async () => {
    const unmount = mountScore();
    expect(asked('song_craft')).toBe(0);
    openGrade();
    await vi.waitFor(() => expect(asked('song_craft')).toBe(1));
    closeGrade();
    unmount();
    openGrade();
    await Promise.resolve();
    expect(asked('song_craft')).toBe(1);
    expect(listeners.size).toBe(0);
    closeGrade();
  });
});

/**
 * The grade follows the project while its panel is open (TASK-364): asked of
 * the bridge's `song_craft` when the panel opens, and again when the project
 * changes — never while it is closed, one ask out at a time, and the newest
 * answer is always the one kept.
 *
 * ⛔⛔ **M2's `/simplify`, 2026-10-30.** ▶ The grade heard of a change through
 * `transport_get`'s arrangement id, a round trip after the snapshot that
 * already carried it, and asked `song_craft` — three passes over the song —
 * for every answer, a fader's every frame included, with as many out at once
 * as answers came. ⚠ It reads the snapshot's seam serial itself now, only
 * while the panel is open, and asks through `lib/coalesced.ts`.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { SongCraft } from '../lib/bridge-types';
import type * as IpcModule from '../lib/ipc';
import {
  closeGrade,
  followGrade,
  openGrade,
  refreshGrade,
  resetGradeForTest,
  toggleGrade,
  useGrade,
} from './grade';

const { invoke, listeners } = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Set<(snapshot: unknown) => void>(),
}));

// ⚠ Only `invoke` is replaced: `BridgeRefusal` stays the real class the store tells apart.
vi.mock('../lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));
vi.mock('../../state/meters', () => ({
  onSnapshot: (listener: (snapshot: unknown) => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  useMeterState: { getState: () => ({ snapshot: null }) },
}));

/** A grade answer told apart by its title (only the title is read here). */
const craft = (title: string) => ({ title }) as unknown as SongCraft;

/** Every snapshot listener hears a project at seam serial `seam`. */
function publish(seam: number): void {
  for (const listener of listeners) listener({ signals: { seam } });
}

const asked = () => invoke.mock.calls.filter(([command]) => command === 'song_craft').length;

/** Lets every settled promise run its continuation. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
}

beforeEach(() => {
  invoke.mockReset();
  listeners.clear();
  resetGradeForTest();
});

describe('the grade on the page (TASK-364)', () => {
  it('asks only while open: when it opens, and when the project changes', async () => {
    invoke.mockResolvedValue(craft('one'));
    const stop = followGrade();
    publish(1);
    expect(asked()).toBe(0);
    expect(listeners.size, '⚠ a closed panel does not even listen').toBe(0);
    openGrade();
    await vi.waitFor(() => expect(useGrade.getState().craft?.title).toBe('one'));
    expect(asked()).toBe(1);
    // The same serial again asks nothing; another one asks once.
    publish(1);
    publish(1);
    await settle();
    expect(asked()).toBe(1);
    publish(2);
    await settle();
    expect(asked()).toBe(2);
    // Closed, a change asks nothing.
    closeGrade();
    publish(3);
    await settle();
    expect(asked()).toBe(2);
    expect(listeners.size).toBe(0);
    stop();
    toggleGrade();
    expect(useGrade.getState().open).toBe(true);
    expect(asked()).toBe(2);
  });

  it('⛔⛔ a fader drag is one ask out and one owed, never one per frame', async () => {
    const held: ((value: SongCraft) => void)[] = [];
    invoke.mockImplementation(
      () =>
        new Promise<SongCraft>((resolve) => {
          held.push(resolve);
        }),
    );
    const stop = followGrade();
    openGrade();
    await settle();
    expect(asked()).toBe(1);
    // ⚠ Sixty frames of a drag, each a new serial, while the first ask is out.
    for (let seam = 1; seam <= 60; seam += 1) publish(seam);
    await settle();
    expect(asked(), 'a fader frame asked for the grade while one ask was out').toBe(1);
    held[0]?.(craft('first'));
    await settle();
    expect(asked(), '⚠ the frames that landed while it was out owe exactly one more').toBe(2);
    held[1]?.(craft('after the drag'));
    await settle();
    expect(useGrade.getState().craft?.title).toBe('after the drag');
    stop();
  });

  it('keeps the newest answer: the ask owed answers last', async () => {
    let first: (value: SongCraft) => void = () => undefined;
    invoke
      .mockImplementationOnce(() => new Promise<SongCraft>((resolve) => (first = resolve)))
      .mockResolvedValueOnce(craft('newer'));
    const older = refreshGrade();
    const newer = refreshGrade();
    first(craft('older'));
    await Promise.all([older, newer]);
    expect(useGrade.getState().craft?.title).toBe('newer');
  });

  it('keeps the last grade and says why when the bridge cannot be reached', async () => {
    invoke.mockResolvedValueOnce(craft('kept'));
    await refreshGrade();
    invoke.mockRejectedValueOnce(new Error('no backend'));
    await refreshGrade();
    expect(useGrade.getState().craft?.title).toBe('kept');
    expect(useGrade.getState().refusal).toEqual({
      key: 'bridge.unavailable',
      args: { command: 'song_craft' },
    });
    invoke.mockResolvedValueOnce(craft('back'));
    await refreshGrade();
    expect(useGrade.getState().refusal).toBeNull();
  });
});

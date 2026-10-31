/**
 * The song on stage follows the project (TASK-352): asked of the bridge's
 * `arrangement_get`, and asked again exactly when `transport_get` names
 * another arrangement — the project's serial, which a read never moves.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Loaded } from '../lib/bridge-types';
import { followSong, refreshSong, resetSongForTest, useSong } from './song';
import { useScoreTransport } from './transport';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('../lib/ipc', () => ({ invoke }));

/** A song on stage with id `id` (only the id is read here). */
const song = (id: string) =>
  ({ arrangement: { id }, handPlan: null, match: null }) as unknown as Loaded;

const NOTHING = { arrangement: null, handPlan: null, match: null };

const asked = () => invoke.mock.calls.filter(([command]) => command === 'arrangement_get').length;

beforeEach(() => {
  invoke.mockReset();
  resetSongForTest();
  useScoreTransport.setState({ state: null });
});

describe('the song on stage (TASK-352)', () => {
  it('takes what arrangement_get answers, and nothing on stage as none', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await refreshSong();
    expect(useSong.getState().loaded?.arrangement.id).toBe('4');
    invoke.mockResolvedValueOnce(NOTHING);
    await refreshSong();
    expect(useSong.getState().loaded).toBeNull();
  });

  it('keeps the song it has when the bridge cannot be reached', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await refreshSong();
    invoke.mockRejectedValueOnce(new Error('bridge.unavailable'));
    await refreshSong();
    expect(useSong.getState().loaded?.arrangement.id).toBe('4');
  });

  it('⛔⛔ a burst of changes is one ask out and one owed, and the newest is kept', async () => {
    // ▶ M2's `/simplify`, 2026-10-30: every arrangement id asked at once, so
    // an older answer could land over a newer one, and a burst of edits was a
    // burst of whole songs across the seam.
    const held: ((value: Loaded) => void)[] = [];
    invoke.mockImplementation(
      () =>
        new Promise<Loaded>((resolve) => {
          held.push(resolve);
        }),
    );
    const out = [refreshSong(), refreshSong(), refreshSong()];
    await Promise.resolve();
    expect(asked(), 'three changes sent three asks at once').toBe(1);
    held[0]?.(song('old'));
    await vi.waitFor(() => expect(asked()).toBe(2));
    held[1]?.(song('new'));
    await Promise.all(out);
    expect(asked()).toBe(2);
    expect(useSong.getState().loaded?.arrangement.id).toBe('new');
  });

  it('⛔ asks again exactly when transport_get names another arrangement', async () => {
    invoke.mockResolvedValue(song('1'));
    const stop = followSong();
    await vi.waitFor(() => expect(asked()).toBe(1));
    const transport = { playing: false, tick: 0, bpm: 120, loopStart: 0, loopTicks: 0 };
    useScoreTransport.setState({ state: { ...transport, arrangementId: '1' } });
    await vi.waitFor(() => expect(asked()).toBe(2));
    // The same id again — a read moved nothing: not asked.
    useScoreTransport.setState({ state: { ...transport, tick: 960, arrangementId: '1' } });
    expect(asked()).toBe(2);
    useScoreTransport.setState({ state: { ...transport, arrangementId: '2' } });
    await vi.waitFor(() => expect(asked()).toBe(3));
    stop();
    useScoreTransport.setState({ state: { ...transport, arrangementId: '3' } });
    expect(asked()).toBe(3);
  });
});

/**
 * ⛔⛔ **ONE RULE FOR WHEN A REFUSAL GOES AWAY, AND EVERY GESTURE KEEPS IT.**
 *
 * ▶ The code review's DRIFT finding, 2026-09-24: *invoke, keep the refusal,
 * absorb* had been written out at every call site and the copies disagreed.
 * `mixer` and `arrangement` never cleared their own refusal — `absorb` did it
 * for them, on ANY newer answer. So:
 *
 * - a gesture sent BEFORE the refused one, answering after it, wiped the
 *   sentence about the gesture that failed — the producer saw it flash and go;
 * - a peer's edit, or another window's, wiped it too: nothing this producer did
 *   had succeeded, and the reason their drag did nothing was gone.
 *
 * ⛔ **The rule, now `commitSeam`'s and nobody else's:** a refusal stays until a
 * gesture on the same surface that was SENT AFTER it succeeds, or until it is
 * dismissed. `absorb` clears nothing.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then(
      (value) => ({ value }),
      (error: unknown) => ({ error: error instanceof Error ? error.message : String(error) }),
    ),
  hasBackend: () => true,
}));

import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { SeamState } from '../bindings/SeamState';

import { emptyView } from '../test/arrangement';
import { edit, dropFiles, importAudio, resetArrangementForTest } from './arrangement';
import { resetMixerForTest, setMute } from './mixer';
import { absorb, resetSeamForTest, useArrangement, useMixer } from './seam';

const TRACK = '11111111-1111-4111-8111-111111111111';

const SUMMARY: ProjectSummary = {
  name: 'Untitled',
  path: null,
  dirty: true,
  readOnly: false,
  trackCount: 0,
  clipCount: 0,
  patternCount: 0,
  canUndo: true,
  canRedo: false,
  undoLabelKey: 'gesture.addTrack',
  redoLabelKey: null,
  operations: 1,
  flushIntervalMs: 2000,
};

let serial = 0;

/** A fresh whole-seam answer, each with a newer serial. */
function answer(): SeamState {
  serial += 1;
  return { serial, summary: SUMMARY, arrangement: emptyView(), mixer: { strips: [] } };
}

/** A promise and the hand that settles it. */
function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (why: Error) => void;
} {
  let resolve: (value: T) => void = () => undefined;
  let reject: (why: Error) => void = () => undefined;
  const promise = new Promise<T>((settle, fail) => {
    resolve = settle;
    reject = fail;
  });
  return { promise, resolve, reject };
}

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  resetSeamForTest();
  resetMixerForTest();
  resetArrangementForTest();
});

describe('⛔ a stale success does not wipe a later refusal', () => {
  it('⛔ in the mixer', async () => {
    const early = deferred<SeamState>();
    const late = deferred<SeamState>();
    const queue = [early, late];
    callBackend.mockImplementation((command: string) =>
      command === 'mixer_set_mute'
        ? (queue.shift()?.promise ?? Promise.resolve(undefined))
        : Promise.resolve(undefined),
    );

    const first = setMute(TRACK, true);
    const second = setMute(TRACK, false);
    late.reject(new Error('that track is frozen'));
    await second;
    expect(useMixer.getState().problem).toBe('that track is frozen');

    // ⛔ The first press answers now, AFTER the refusal of the second.
    early.resolve(answer());
    await first;

    expect(
      useMixer.getState().problem,
      '⛔ a success for an EARLIER press wiped the sentence about the later one',
    ).toBe('that track is frozen');
  });

  it('⛔ in the arrangement', async () => {
    const early = deferred<SeamState>();
    const late = deferred<SeamState>();
    const queue = [early, late];
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_edit'
        ? (queue.shift()?.promise ?? Promise.resolve(undefined))
        : Promise.resolve(undefined),
    );

    const first = edit({ do: 'rerollSeed', seed: 1 });
    const second = edit({ do: 'rerollSeed', seed: 2 });
    late.reject(new Error('118.4 minutes in, and a project runs to 120'));
    await second;

    early.resolve(answer());
    await first;

    expect(useArrangement.getState().problem).toBe('118.4 minutes in, and a project runs to 120');
  });
});

describe('⛔ an absorb from elsewhere does not wipe a refusal', () => {
  it('⛔ a peer’s edit leaves the mixer’s refusal on screen', async () => {
    callBackend.mockImplementation(() => Promise.reject(new Error('that track is frozen')));
    await setMute(TRACK, true);

    // ⚠ A peer's operation, applied — `local: false`.
    absorb(answer(), false);

    expect(useMixer.getState().problem).toBe('that track is frozen');
  });

  it('⛔ another window’s edit leaves the arrangement’s refusal on screen', async () => {
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_edit'
        ? Promise.reject(new Error('a pattern cannot go on an audio track'))
        : Promise.resolve(undefined),
    );
    await edit({ do: 'rerollSeed', seed: 3 });

    absorb(answer());

    expect(useArrangement.getState().problem).toBe('a pattern cannot go on an audio track');
  });
});

describe('⚠ the refusal still goes when it should', () => {
  it('⚠ a press sent after the refused one clears it', async () => {
    callBackend.mockImplementationOnce(() => Promise.reject(new Error('that track is frozen')));
    await setMute(TRACK, true);
    callBackend.mockImplementation(() => Promise.resolve(answer()));

    await setMute(TRACK, false);

    expect(useMixer.getState().problem).toBeUndefined();
  });

  it('⚠ no backend at all is not a success and clears nothing', async () => {
    useArrangement.setState({ problem: 'still true' });

    expect(await importAudio(TRACK, 0)).toBe(false);
    expect(await dropFiles(TRACK, 0)).toBe(false);

    expect(useArrangement.getState().problem).toBe('still true');
  });

  it('⚠ a refused drop says why, and a drop that lands afterwards clears it', async () => {
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_drop'
        ? Promise.reject(new Error('a .mid cannot land on an audio track'))
        : Promise.resolve(undefined),
    );
    expect(await dropFiles(TRACK, 0)).toBe(false);
    expect(useArrangement.getState().problem).toBe('a .mid cannot land on an audio track');

    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'arrangement_drop' ? answer() : undefined),
    );
    expect(await dropFiles(TRACK, 0)).toBe(true);

    expect(useArrangement.getState().problem).toBeUndefined();
  });
});

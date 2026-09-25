/**
 * ⛔ **A summary read back on its own does not overwrite a newer seam answer.**
 *
 * ▶ Found by reading, 2026-09-24. `refreshProject` wrote `project_summary`'s
 * reply straight into `useProject`, around `absorb`'s serial ordering — so a
 * File menu opened while an edit was in flight could land its read AFTER the
 * edit's answer and put the old summary back: Undo greyed out over an edit that
 * had happened, the unsaved dot dark over unsaved work.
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
      (error: unknown) => ({ error: String(error) }),
    ),
  hasBackend: () => true,
}));

import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { SeamState } from '../bindings/SeamState';

import { emptyView } from '../test/arrangement';
import { refreshProject } from './project';
import { absorb, resetSeamForTest, useProject } from './seam';

function summary(name: string, dirty: boolean): ProjectSummary {
  return {
    name,
    path: null,
    dirty,
    readOnly: false,
    trackCount: 0,
    clipCount: 0,
    patternCount: 0,
    canUndo: dirty,
    canRedo: false,
    undoLabelKey: dirty ? 'gesture.addTrack' : null,
    redoLabelKey: null,
    operations: dirty ? 1 : 0,
    flushIntervalMs: 2000,
  };
}

function seam(serial: number, name: string): SeamState {
  return {
    serial,
    summary: summary(name, true),
    arrangement: emptyView(),
    mixer: { strips: [] },
  };
}

/** A promise and the hand that settles it. */
function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  resetSeamForTest();
  useProject.setState({ summary: undefined, problem: undefined });
});

describe('refreshProject', () => {
  it('⛔ a read that was in flight when an edit landed does not put the old summary back', async () => {
    const slow = deferred<ProjectSummary>();
    callBackend.mockImplementation((command: string) =>
      command === 'project_summary' ? slow.promise : Promise.resolve(undefined),
    );

    const reading = refreshProject();
    // ⚠ An edit lands while the read is still out: Undo is available now.
    absorb(seam(1, 'After'), false);
    slow.resolve(summary('Before', false));
    await reading;

    expect(useProject.getState().summary?.name).toBe('After');
    expect(useProject.getState().summary?.canUndo).toBe(true);
  });

  it('⚠ still lands when nothing newer arrived meanwhile', async () => {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'project_summary' ? summary('Fresh', false) : undefined),
    );

    await refreshProject();

    expect(useProject.getState().summary?.name).toBe('Fresh');
  });

  it('⚠ of two reads in flight, the later one wins', async () => {
    const first = deferred<ProjectSummary>();
    const second = deferred<ProjectSummary>();
    const queue = [first, second];
    callBackend.mockImplementation((command: string) =>
      command === 'project_summary'
        ? (queue.shift()?.promise ?? Promise.resolve(undefined))
        : Promise.resolve(undefined),
    );

    const a = refreshProject();
    const b = refreshProject();
    second.resolve(summary('Second', false));
    await b;
    first.resolve(summary('First', false));
    await a;

    expect(useProject.getState().summary?.name).toBe('Second');
  });
});

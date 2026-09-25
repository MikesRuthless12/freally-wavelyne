/**
 * ⛔ **Two more copies of *invoke, keep the refusal, absorb* that had drifted.**
 *
 * ▶ The code review's DRIFT finding, 2026-09-24:
 *
 * - `lyrics.importLyrics` never cleared `problem` when an import worked, so the
 *   sentence about a `.lrc` it could not read sat under the words it just did.
 * - `transport.setArmed` cleared the Record refusal BEFORE asking — so "nothing
 *   is armed" vanished while the arm was still in flight, and stayed gone when
 *   there was no backend to arm anything — and then re-read the recorder as if
 *   an arm had happened.
 *
 * ⛔ Both go through `commitSeam` now; `commit.test.ts` holds its rule.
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
import { importLyrics, resetLyricsForTest, useLyrics } from './lyrics';
import { resetSeamForTest } from './seam';
import { resetTransportForTest, setArmed, useTransport } from './transport';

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
  undoLabelKey: null,
  redoLabelKey: null,
  operations: 1,
  flushIntervalMs: 2000,
};

let serial = 0;
function answer(): SeamState {
  serial += 1;
  return { serial, summary: SUMMARY, arrangement: emptyView(), mixer: { strips: [] } };
}

const asked = (command: string): number =>
  callBackend.mock.calls.filter(([name]) => name === command).length;

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  resetSeamForTest();
  resetLyricsForTest();
  resetTransportForTest();
});

describe('importLyrics', () => {
  it('⛔ an import that lands clears the refusal about the one that did not', async () => {
    useLyrics.setState({ problem: 'that .lrc has no timings Wavelyne can read' });
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'lyrics_import' ? answer() : undefined),
    );

    expect(await importLyrics('track-1', 0, 3840)).toBe(true);

    expect(useLyrics.getState().problem).toBeUndefined();
  });

  it('⚠ a cancelled picker clears nothing and says nothing', async () => {
    useLyrics.setState({ problem: 'still true' });
    callBackend.mockImplementation(() => Promise.resolve(null));

    expect(await importLyrics('track-1', 0, 3840)).toBe(false);

    expect(useLyrics.getState().problem).toBe('still true');
  });
});

describe('setArmed', () => {
  it('⛔ with no backend, the Record refusal stays and nothing is re-read', async () => {
    useTransport.setState({ error: 'nothing is armed' });

    await setArmed('track-1', true);

    expect(useTransport.getState().error).toBe('nothing is armed');
    expect(
      asked('record_status'),
      'the recorder was re-read after an arm that never happened',
    ).toBe(0);
  });

  it('⛔ the refusal stays while the arm is still in flight', async () => {
    useTransport.setState({ error: 'nothing is armed' });
    let release = (): void => undefined;
    callBackend.mockImplementation((command: string) =>
      command === 'record_arm'
        ? new Promise((resolve) => {
            release = () => {
              resolve(answer());
            };
          })
        : Promise.resolve(undefined),
    );

    const arming = setArmed('track-1', true);
    await Promise.resolve();
    expect(useTransport.getState().error).toBe('nothing is armed');

    release();
    await arming;
    // ⚠ And the arm that landed is what answers it.
    expect(useTransport.getState().error).toBeNull();
  });

  it('⚠ a refused arm says why', async () => {
    callBackend.mockImplementation(() => Promise.reject(new Error('that track has no input')));

    await setArmed('track-1', true);

    expect(useTransport.getState().error).toBe('that track has no input');
  });
});

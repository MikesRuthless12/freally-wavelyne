/**
 * ⛔⛔ **THE PAGE TELLS RUST WHEN SOMETHING FINISHED, SO THE JOURNAL REACHES
 * THE DISK THEN.**
 *
 * ▶ SS4, 2026-09-24: `flushJournal` — the page's door to `project_flush` — had
 * **zero callers**. `FlushReason` names the boundaries where losing the last few
 * seconds of work is not acceptable (*transport stopped*, *take finished*,
 * *closing*), and not one of them was ever sent: the journal synced on its
 * interval and nothing else, so a crash two seconds after a take landed could
 * lose the take's placement.
 *
 * ⚠ These assert the COMMAND and its REASON, because the reason is what decides
 * whether Rust syncs — a flush sent as `interval` is a flush that does nothing.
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

import type { AudioStatus } from '../bindings/AudioStatus';
import type { RecordStatus } from '../bindings/RecordStatus';
import type { TransportState } from '../bindings/TransportState';

import './project';
import { refreshRecord, resetTransportForTest, stop, useTransport } from './transport';

const RECORD: RecordStatus = {
  armed: true,
  writing: false,
  lastTake: null,
  lastFrames: 0,
  truncatedBy: null,
  dropped: 0,
  recordFromTick: 0,
  finishing: false,
  placedOn: null,
  placementProblem: null,
};

const AUDIO: AudioStatus = {
  running: true,
  failure: null,
  device: 'Scarlett 2i2',
  sampleRate: 48_000,
  position: 0,
  xruns: 0,
  stopped: false,
  inputChannels: 2,
  transport: 'stopped',
};

/** Every reason `project_flush` was sent with, in order. */
const flushed = (): unknown[] =>
  callBackend.mock.calls
    .filter(([command]) => command === 'project_flush')
    .map(([, args]) => args?.reason);

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  resetTransportForTest();
});

describe('⛔ the journal is flushed at the boundaries the page sees', () => {
  it('⛔ stopping the transport sends `transportStopped`', async () => {
    const answer: TransportState = { audio: AUDIO, record: RECORD };
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'transport_stop' ? answer : undefined),
    );

    await stop();

    expect(flushed()).toEqual(['transportStopped']);
  });

  it('⚠ a stop that never reached an engine flushes nothing', async () => {
    await stop();

    expect(flushed()).toEqual([]);
  });

  it('⛔ a take landing on a track sends `takeFinished`', async () => {
    useTransport.setState({ record: { ...RECORD, writing: true } });
    const placed: RecordStatus = { ...RECORD, lastTake: 'take-1.wav', placedOn: 'track-1' };
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'record_status' ? placed : undefined),
    );

    await refreshRecord();

    expect(flushed()).toEqual(['takeFinished']);
  });

  it('⚠ a poll that finds the same take again does not flush again', async () => {
    const placed: RecordStatus = { ...RECORD, lastTake: 'take-1.wav', placedOn: 'track-1' };
    useTransport.setState({ record: placed });
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'record_status' ? placed : undefined),
    );

    await refreshRecord();

    expect(flushed()).toEqual([]);
  });

  it('⛔ the page going away sends `closing`', () => {
    window.dispatchEvent(new Event('pagehide'));

    expect(flushed()).toEqual(['closing']);
  });
});

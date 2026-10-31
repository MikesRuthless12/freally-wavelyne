/**
 * ⛔⛔ **A TRACK'S SIDE CHAIN IS NAMED THROUGH ONE COMMAND, AND THE RACK
 * READS IT BACK** — TASK-361H.
 *
 * ▶ `mixer_set_key_from` is the only door: it refuses a loop with a sentence,
 * and this page keeps no second opinion about the routing — the sentence lands
 * where every refused rack gesture's does.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn(
    (_command: string, _args?: Record<string, unknown>) =>
      Promise.resolve({}) as Promise<{ value?: unknown; error?: string }>,
  ),
}));

vi.mock('../lib/backend', () => ({ callBackend, callBackendResult, hasBackend: () => true }));
vi.mock('./seam', () => ({ absorb: vi.fn() }));

import { resetPluginsForTest, setKeyFrom, useRack } from './plugins';

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  callBackendResult.mockReset();
  resetPluginsForTest();
});

describe('⛔ setKeyFrom', () => {
  it('⛔ names the source through `mixer_set_key_from` and reads the rack back', async () => {
    callBackendResult.mockImplementation(() => Promise.resolve({ value: {} }));

    await setKeyFrom('vocal', 'beat');

    expect(callBackendResult).toHaveBeenCalledWith('mixer_set_key_from', {
      track: 'vocal',
      source: 'beat',
    });
    // ⚠ The card's picker reads `keyFrom` off the rack, so the rack is re-read.
    expect(callBackend).toHaveBeenCalledWith('device_rack', { track: 'vocal' });
  });

  it('⛔ None clears it', async () => {
    callBackendResult.mockImplementation(() => Promise.resolve({ value: {} }));
    await setKeyFrom('vocal', null);
    expect(callBackendResult).toHaveBeenCalledWith('mixer_set_key_from', {
      track: 'vocal',
      source: null,
    });
  });

  it('⛔ a loop is refused with the backend’s sentence, and nothing is re-read', async () => {
    const sentence = 'a track cannot hear a track that already hears it — that would make a loop';
    callBackendResult.mockImplementation(() => Promise.resolve({ error: sentence }));

    await setKeyFrom('beat', 'vocal');

    expect(useRack.getState().refusal).toBe(sentence);
    expect(callBackend).not.toHaveBeenCalledWith('device_rack', expect.anything());
  });
});

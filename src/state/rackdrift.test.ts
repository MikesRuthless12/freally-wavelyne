/**
 * ⛔⛔ **THE RACK'S GESTURES KEEP ONE RULE FOR A REFUSAL AND FOR "NO BACKEND".**
 *
 * ▶ The code review's DRIFT finding, 2026-09-24. Four rack gestures had each
 * spelled *invoke, keep the refusal, absorb* by hand, and they disagreed:
 *
 * - `moveDevice` and `locateDevice` took `undefined` — no backend, nothing left
 *   the page — as a success: they cleared the refusal and re-read the rack.
 * - `applyDeviceRecipe` did the same, and never cleared its refusal on a real
 *   success either — a pasted recipe that worked sat under the sentence about
 *   the one that had not.
 * - `previewDeviceRecipe` answered `undefined` typed as a `RecipePreview`.
 *
 * ⛔ They go through `commitSeam` now, whose rule `commit.test.ts` holds.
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

/** ⚠ `absorb` writes the whole seam; a bare object would fail its own shape. */
vi.mock('./seam', () => ({ absorb: vi.fn() }));

import {
  applyDeviceRecipe,
  locateDevice,
  moveDevice,
  previewDeviceRecipe,
  resetAddGuardForTest,
  resetPluginsForTest,
  useRack,
} from './plugins';

/** Every command either door was asked for, in order. */
const asked = (): string[] => [
  ...callBackend.mock.calls.map(([command]) => command),
  ...callBackendResult.mock.calls.map(([command]) => command),
];

beforeEach(() => {
  callBackend.mockReset();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  callBackendResult.mockReset();
  callBackendResult.mockImplementation(() => Promise.resolve({}));
  resetPluginsForTest();
  resetAddGuardForTest();
});

describe('⛔ no backend is not a success', () => {
  it.each([
    ['moveDevice', () => moveDevice('track-1', 'device-1', 2)],
    ['locateDevice', () => locateDevice('track-1', 'device-1')],
    ['applyDeviceRecipe', () => applyDeviceRecipe('track-1', 'device-1', 'compressor gain=3')],
  ])('⛔ %s keeps the refusal and reads nothing back', async (_name, gesture) => {
    useRack.setState({ refusal: 'the last thing that was refused' });

    await gesture();

    expect(useRack.getState().refusal).toBe('the last thing that was refused');
    // ⚠ Neither the rack nor the panel is re-read for a gesture that went nowhere.
    expect(asked()).not.toContain('device_rack');
    expect(asked()).not.toContain('device_panel');
  });

  it('⛔ a recipe preview with no backend says so, rather than answering nothing', async () => {
    const answer = await previewDeviceRecipe('track-1', 'device-1', 'compressor gain=3');

    // ⚠ The panel draws a string as the refusal and anything else as a preview —
    // `undefined` drew an empty preview of nothing.
    expect(typeof answer).toBe('string');
  });
});

describe('⛔ a recipe that lands clears the refusal about the one that did not', () => {
  it('⛔ applyDeviceRecipe', async () => {
    useRack.setState({ refusal: 'that recipe sets Threshold to 12' });
    callBackendResult.mockImplementation((command: string) =>
      Promise.resolve(command === 'device_apply_recipe' ? { value: {} } : { value: null }),
    );

    await applyDeviceRecipe('track-1', 'device-1', 'compressor gain=3');

    expect(useRack.getState().refusal).toBeUndefined();
    expect(asked()).toContain('device_panel');
  });

  it('⚠ a refused one still says why', async () => {
    callBackendResult.mockImplementation(() =>
      Promise.resolve({ error: 'that recipe is for another device' }),
    );

    await applyDeviceRecipe('track-1', 'device-1', 'bus_compressor mix=1');

    expect(useRack.getState().refusal).toBe('that recipe is for another device');
  });
});

/**
 * ⛔⛔ **ADDING A DEVICE SHOWS THE RACK IT WENT INTO.**
 *
 * ▶ Owner report, 2026-09-05: *"i don't know why, but when i add a plugin, it
 * should show the device rack, not the clip rack."*
 *
 * ## ⛔ Why nothing could have done this before
 *
 * The editor region's tab was `useState` **inside `Editor.tsx`**. That makes the
 * tab strip its only possible writer — so the one gesture with an obvious answer
 * to *"which face does the producer want now?"* had no way to say it. ⚠ The same
 * defect this repository keeps recording, seen from the other side: not a
 * mechanism with no caller, but a caller with no mechanism to reach.
 *
 * ## ⚠ What these assert, and what they deliberately do not
 *
 * They assert the **effect a producer sees**: after a successful add the region
 * is on `rack`, and after a refused one it has not moved. ⛔ They do not assert
 * that `addDevice` calls a particular function — that would pass over a
 * `revealDeviceRack` whose body had been emptied, which is exactly the shape of
 * gate this codebase has been burned by.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackendResult } from '../lib/backend';
import { showEditorFace, useEditorFace } from './layout';
import { addDevice, resetAddGuardForTest } from './plugins';

vi.mock('../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

/** ⚠ `absorb` writes the whole seam; a bare object would fail its own shape. */
vi.mock('./seam', () => ({ absorb: vi.fn() }));

const backend = vi.mocked(callBackendResult);

describe('⛔ adding a device reveals the rack', () => {
  beforeEach(() => {
    resetAddGuardForTest();
    backend.mockReset();
    // ⚠ The face a producer is on when they reach for a device: the clip.
    showEditorFace('clip');
  });

  it('⛔⛔ puts the editor region on the rack after a device is added', async () => {
    backend.mockResolvedValue({ value: {} });

    expect(useEditorFace.getState().face).toBe('clip');
    await addDevice('track-1', 'compressor', 0);

    expect(useEditorFace.getState().face).toBe('rack');
  });

  it('⚠ leaves the producer where they were when the add is REFUSED', async () => {
    // ⛔ **The half a careless fix gets wrong.** Moving somebody to a rack that
    // did not change is worse than not moving them: the refusal message is on
    // the face they just left.
    backend.mockResolvedValue({ error: 'that lane cannot take an instrument' });

    await addDevice('track-1', 'compressor', 0);

    expect(useEditorFace.getState().face).toBe('clip');
  });

  it('⛔ reveals nothing when there is no backend to have added anything', async () => {
    // ▶ DRIFT, 2026-09-24: `addDeviceOnce` took `undefined` — `vite dev`,
    // Playwright, a command that never answered — as a success: it absorbed
    // nothing, cleared the refusal, re-read the rack and moved the producer to
    // it. Nothing had been added.
    backend.mockResolvedValue({});

    await addDevice('track-1', 'compressor', 0);

    expect(useEditorFace.getState().face).toBe('clip');
  });

  it('⚠ does not drag a producer off the rack once they are on it', async () => {
    // A second add while already looking at the rack is a no-op for the face,
    // which is what "reveal" means as opposed to "toggle".
    backend.mockResolvedValue({ value: {} });
    showEditorFace('rack');

    await addDevice('track-1', 'bus_compressor', 1);

    expect(useEditorFace.getState().face).toBe('rack');
  });
});

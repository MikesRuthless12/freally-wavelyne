/**
 * ⛔ **A device's preview holds a ticket too.**
 *
 * ▶ Found by reading, 2026-09-24. `previewFile` and `previewMidi` claim the
 * ticket that makes a slow answer lose to a later press — TASK-091's first
 * recorded bug — and `previewDevice` did not. So a slow `.wav` in flight when
 * the producer clicked *Wavelyne Modelled Synth* landed afterwards and put the file's label and
 * waveform over the instrument that was actually sounding.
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
    callBackend(command, args).then((value) => ({ value })),
  hasBackend: () => true,
}));

import type { PreviewShape } from '../bindings/PreviewShape';

import { previewDevice, previewFile, resetPreviewTicketForTest, usePreview } from './preview';

/** A promise and the hand that settles it. */
function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

/** A waveform that says which sound it was drawn for, by its length. */
const shapeOf = (seconds: number): PreviewShape => ({ low: [], high: [], rms: [], seconds });

beforeEach(() => {
  callBackend.mockReset();
  resetPreviewTicketForTest();
  usePreview.setState({
    loaded: null,
    refusal: null,
    shape: { low: [], high: [], rms: [], seconds: 0 },
  });
});

describe('a device preview and a file preview in flight together', () => {
  it('⛔ a slow file does not paint over the device pressed after it', async () => {
    const slowFile = deferred<boolean>();
    let shapes = 0;
    callBackend.mockImplementation((command: string) => {
      if (command === 'preview_file') return slowFile.promise;
      if (command === 'preview_device') return Promise.resolve(true);
      if (command === 'preview_shape') {
        shapes += 1;
        return Promise.resolve(shapeOf(shapes));
      }
      return Promise.resolve(undefined);
    });

    const file = previewFile('D:\\kick.wav', 'kick.wav');
    await previewDevice('stock.modelled_synth', 'Wavelyne Modelled Synth');
    expect(usePreview.getState().loaded).toEqual({
      label: 'Wavelyne Modelled Synth',
      kind: 'device',
    });

    slowFile.resolve(true);
    await file;

    expect(usePreview.getState().loaded).toEqual({
      label: 'Wavelyne Modelled Synth',
      kind: 'device',
    });
    // ⚠ And the waveform is still the device's, not the file's.
    expect(usePreview.getState().shape.seconds).toBe(1);
  });

  it('⛔ a slow device does not paint over the file pressed after it', async () => {
    const slowDevice = deferred<boolean>();
    callBackend.mockImplementation((command: string) => {
      if (command === 'preview_device') return slowDevice.promise;
      if (command === 'preview_file') return Promise.resolve(true);
      if (command === 'preview_shape') return Promise.resolve(shapeOf(7));
      return Promise.resolve(undefined);
    });

    const device = previewDevice('stock.modelled_synth', 'Wavelyne Modelled Synth');
    await previewFile('D:\\kick.wav', 'kick.wav');

    // ⚠ Refused, even: a late "no voice" must not wipe the file that is playing.
    slowDevice.resolve(false);
    await device;

    // ⚠ The file it plays, with its path (TASK-466: what Grain Layers puts on a layer).
    expect(usePreview.getState().loaded).toEqual({
      label: 'kick.wav',
      kind: 'file',
      path: 'D:\\kick.wav',
    });
    expect(usePreview.getState().refusal).toBeNull();
  });
});

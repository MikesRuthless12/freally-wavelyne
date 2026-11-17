/**
 * ⛔⛔ **THE PICTURE NEVER WAITS ON THE SOUND** (2026-11-17, the closeout's review of the intro).
 *
 * ▶ The intro runs on its sound's clock. A sound device that will not start (none plugged in,
 * one held by another application) left `context.resume()` pending and the picture never began:
 * the window sat on the icon until Rust's watchdog closed it. The splash gives the sound
 * `RESUME_WAIT_MS` and then plays the intro without it (the engine's own half is `introClock`,
 * in the kit's tests).
 */

import { render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Backend from '../lib/backend';

const played = vi.fn<(options: { context: unknown }) => Promise<void>>(() => Promise.resolve());
vi.mock('../intro-kit/core/intro.js', () => ({
  createIntro: () => ({
    duration: 8127,
    draw: () => {},
    play: played,
    still: () => {},
    destroy: () => {},
  }),
  loadImage: () => Promise.resolve({}),
}));
const backend = vi.fn<(command: string) => Promise<null>>(() => Promise.resolve(null));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<typeof Backend>()),
  callBackend: (command: string) => backend(command),
}));
import { Splash } from './Splash';

/** A sound device that never starts: suspended, and its resume never answers. */
class StuckContext {
  state = 'suspended';
  resume() {
    return new Promise<void>(() => {});
  }
  decodeAudioData() {
    return Promise.reject(new Error('nothing to decode'));
  }
  close() {
    return Promise.resolve();
  }
}

beforeEach(() => {
  vi.stubGlobal('AudioContext', StuckContext);
  vi.stubGlobal('fetch', () => Promise.reject(new Error('no sound here')));
  played.mockClear();
  backend.mockClear();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('the intro, with a sound device that will not start', () => {
  it('⛔⛔ plays the picture anyway, and hands over at its end', async () => {
    render(<Splash />);
    await waitFor(
      () => {
        expect(played).toHaveBeenCalledTimes(1);
      },
      { timeout: 2000 },
    );
    expect(played.mock.calls[0]?.[0].context).toBeInstanceOf(StuckContext);
    await waitFor(
      () => {
        expect(backend).toHaveBeenCalledWith('splash_finished');
      },
      { timeout: 2000 },
    );
  });
});

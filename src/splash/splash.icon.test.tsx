/**
 * ⛔⛔ **THE INTRO IS THE ICON ALONE, AND IT NEVER WAITS ON ANYTHING** (the owner, 2026-11-30: the
 * scene and its beat removed; its beat was made from purchased sample packs). No sound to start,
 * no WebGL, no face to decode: the icon shows once the producer's Reduce is known, and the page
 * tells Rust it is done after the still and the fade.
 */

import { render, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Backend from '../lib/backend';

const backend = vi.fn<(command: string) => Promise<null>>(() => Promise.resolve(null));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<typeof Backend>()),
  callBackend: (command: string) => backend(command),
}));
import { Splash } from './Splash';

beforeEach(() => {
  backend.mockClear();
});

describe('the intro, the icon alone', () => {
  it('⛔⛔ shows the icon, then hands over after the still and the fade', async () => {
    render(<Splash />);
    await waitFor(() => {
      expect(document.querySelector('.wavelyne-splash-stage')).toHaveAttribute('data-playing', 'true');
    });
    expect(document.querySelector('img.wavelyne-splash-icon')).not.toBeNull();
    expect(document.querySelector('canvas')).toBeNull();
    expect(backend).not.toHaveBeenCalled();
    await waitFor(
      () => {
        expect(backend).toHaveBeenCalledWith('splash_finished');
      },
      { timeout: 3000 },
    );
  });
});

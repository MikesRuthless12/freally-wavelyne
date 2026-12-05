/**
 * ⛔⛔ **THE INTRO IS THE KIT'S SCANNER OVER THE ICON, AND IT NEVER WAITS ON ANYTHING** (the owner,
 * 2026-12-04: the website's scanner sweeping down the logo twice, 2 s each, silent, first run
 * only). No sound to start, no WebGL: the icon and its band show once the producer's Reduce is
 * known, and the page tells Rust it is done after the two sweeps and the fade.
 */

import { act, render, waitFor } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { LEAVE_MS, SCAN_MS, STILL_MS } from '../intro-kit/scan/scan.js';
import type * as Backend from '../lib/backend';

const backend = vi.fn<(command: string) => Promise<null>>(() => Promise.resolve(null));
const reduces = vi.fn(() => Promise.resolve(false));
vi.mock('./reduce', () => ({ producerReduces: () => reduces() }));
vi.mock('../lib/backend', async (importOriginal) => ({
  ...(await importOriginal<typeof Backend>()),
  callBackend: (command: string) => backend(command),
}));
import { Splash } from './Splash';

beforeEach(() => {
  backend.mockClear();
  reduces.mockReset();
  reduces.mockResolvedValue(false);
});

afterEach(() => {
  vi.useRealTimers();
});

describe('the intro, the scanner over the icon', () => {
  it('⛔⛔ shows the icon under the band, and hands over only after the sweeps and the fade', async () => {
    render(<Splash />);
    await waitFor(() => {
      expect(document.querySelector('.wavelyne-splash-stage')).toHaveAttribute(
        'data-playing',
        'true',
      );
    });
    expect(
      document.querySelector('.freally-scan .freally-scan__frame img.freally-scan__logo'),
    ).not.toBeNull();
    expect(document.querySelectorAll('.freally-scan')).toHaveLength(1);
    expect(document.querySelector('canvas, audio, video')).toBeNull();
    expect(backend).not.toHaveBeenCalled();
  });
});

/**
 * ⛔⛔ **TWO SWEEPS, THEN THE APP** (the owner, 2026-12-04: *"2 times … 2 seconds for each one,
 * that would be 4 seconds"*). The length is the intro kit's `SCAN_MS`, never a number of
 * Wavelyne's own; only Reduce shows the kit's still (`STILL_MS`), with no sweep. (Until then it
 * held the icon for the old intro's 8,409 ms.)
 */
describe('⛔⛔ the length, from the intro-kit', () => {
  /** Renders the splash under fake time and tells how long it took to say it is done. */
  async function handsOverAfter(): Promise<number> {
    vi.useFakeTimers();
    render(<Splash />);
    await act(async () => {
      await Promise.resolve();
    });
    let elapsed = 0;
    while (!backend.mock.calls.some(([command]) => command === 'splash_finished')) {
      if (elapsed > 20_000) throw new Error('the splash never handed over');
      await act(async () => {
        await vi.advanceTimersByTimeAsync(10);
      });
      elapsed += 10;
    }
    return elapsed;
  }

  it("⛔⛔ sweeps for the kit's SCAN_MS (4 s), then fades", async () => {
    const took = await handsOverAfter();
    expect(took).toBeGreaterThanOrEqual(SCAN_MS + LEAVE_MS);
    expect(took).toBeLessThan(SCAN_MS + LEAVE_MS + 100);
  });

  it("⛔ under Reduce, the kit's still, then the hand-over", async () => {
    reduces.mockResolvedValue(true);
    const took = await handsOverAfter();
    expect(took).toBeGreaterThanOrEqual(STILL_MS + LEAVE_MS);
    expect(took).toBeLessThan(STILL_MS + LEAVE_MS + 100);
  });

  it('⛔ takes the length from the kit, never a number of its own', () => {
    const source = readFileSync(join(__dirname, 'Splash.tsx'), 'utf8');
    expect(source).toMatch(/scanLength\(/);
    expect(source).not.toMatch(/const (STILL_MS|SCAN_MS|LEAVE_MS|PLAY_MS) = /);
  });

  it('⛔ under Reduce, the band does not sweep', async () => {
    reduces.mockResolvedValue(true);
    render(<Splash />);
    await waitFor(() => {
      expect(document.documentElement.dataset.motion).toBe('reduce');
    });
    // The kit stills its band under `html[data-motion='reduce']`; the page must set it, and
    // mount the logo only once it has.
    await waitFor(() => {
      expect(document.querySelector('.freally-scan')).not.toBeNull();
    });
    expect(document.querySelector('.wavelyne-splash-stage')).toHaveAttribute(
      'data-reduced',
      'true',
    );
  });
});

/**
 * ⛔⛔ **THE INTRO IS THE ICON ALONE, AND IT NEVER WAITS ON ANYTHING** (the owner, 2026-11-30: the
 * scene and its beat removed; its beat was made from purchased sample packs). No sound to start,
 * no WebGL, no face to decode: the icon shows once the producer's Reduce is known, and the page
 * tells Rust it is done after the hold and the fade.
 */

import { act, render, waitFor } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { HOLD_MS, LEAVE_MS, STILL_MS } from '../intro-kit/core/intro.js';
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

describe('the intro, the icon alone', () => {
  it('⛔⛔ shows the icon, and hands over only after the hold and the fade (below)', async () => {
    render(<Splash />);
    await waitFor(() => {
      expect(document.querySelector('.wavelyne-splash-stage')).toHaveAttribute(
        'data-playing',
        'true',
      );
    });
    expect(document.querySelector('img.wavelyne-splash-icon')).not.toBeNull();
    expect(document.querySelector('canvas')).toBeNull();
    expect(backend).not.toHaveBeenCalled();
  });
});

/**
 * ⛔⛔ **THE ICON STAYS AS LONG AS THE OLD INTRO PLAYED** (the owner, 2026-12-01: *"stay there … as
 * long as the intro was before … and then go to the app"*). The hold is the intro-kit's
 * `HOLD_MS.wavelyne` (8,409 ms), never a number of Wavelyne's own; only Reduce shows the kit's
 * short still (`STILL_MS`).
 */
describe('⛔⛔ the hold, from the intro-kit', () => {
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

  it("⛔⛔ holds the icon for the kit's HOLD_MS.wavelyne, then fades", async () => {
    const took = await handsOverAfter();
    expect(took).toBeGreaterThanOrEqual(HOLD_MS.wavelyne + LEAVE_MS);
    expect(took).toBeLessThan(HOLD_MS.wavelyne + LEAVE_MS + 100);
  });

  it("⛔ under Reduce, the kit's still, then the hand-over", async () => {
    reduces.mockResolvedValue(true);
    const took = await handsOverAfter();
    expect(took).toBeGreaterThanOrEqual(STILL_MS + LEAVE_MS);
    expect(took).toBeLessThan(STILL_MS + LEAVE_MS + 100);
  });

  it('⛔ takes the hold from the kit, never a number of its own', () => {
    const source = readFileSync(join(__dirname, 'Splash.tsx'), 'utf8');
    expect(source).toMatch(/HOLD_MS\.wavelyne/);
    expect(source).not.toMatch(/const STILL_MS = /);
  });
});

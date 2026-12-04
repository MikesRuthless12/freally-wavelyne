/**
 * ⛔⛔ **THE STAIRCASE IN THE FLEET'S PEN** — TASK-679I (the owner, 2026-11-16: *"can you have my
 * whole app look that good … and all my lines that crisp and clean for my entire UI?"*).
 *
 * ▶ The song's short-term loudness was a 1 px line of the theme's green, and each section's
 * measured step a flat stroke. In the pen: the line smooth through every measured second (never
 * overshooting), lit, over a fill of light that is gone by the floor; each measured step a lit line
 * (the warning's ink where it misses its step). The target bands stay flat zones: they are what is
 * asked, not what was measured.
 */
import { act, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { StaircaseView } from '../../bindings/StaircaseView';

import { StaircaseChart } from './StaircaseTab';

/** A 2D context that records what is filled and which kept paths are stroked. */
function recorder() {
  const fills: unknown[] = [];
  const lit: unknown[] = [];
  const gradients: number[] = [];
  const store: Record<string | symbol, unknown> = {};
  const context = new Proxy(store, {
    get: (target, key) => {
      if (key in target) return target[key];
      if (key === 'fill') return (path?: unknown) => fills.push(path);
      if (key === 'stroke') {
        return (path?: unknown) => {
          if (path !== undefined) lit.push(path);
        };
      }
      if (key === 'createLinearGradient') {
        return () => {
          gradients.push(1);
          return { addColorStop: () => {} };
        };
      }
      if (key === 'measureText') return () => ({ width: 10 });
      return () => {};
    },
    set: (target, key, value) => {
      target[key] = value;
      return true;
    },
  });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    (() => context) as unknown as HTMLCanvasElement['getContext'],
  );
  return { fills, lit, gradients };
}

const VIEW = {
  sections: [
    {
      name: 'Verse',
      kind: 'verse',
      startSeconds: 0,
      endSeconds: 20,
      targetLufs: -16,
      toleranceLu: 1,
      measuredLufs: -15.6,
      step: 'on',
    },
    {
      name: 'Chorus',
      kind: 'chorus',
      startSeconds: 20,
      endSeconds: 40,
      targetLufs: -12,
      toleranceLu: 1,
      measuredLufs: -15,
      step: 'under',
    },
  ],
  line: Array.from({ length: 40 }, (_, second) => (second === 7 ? null : -18 + (second % 9))),
  seconds: 40,
  integratedLufs: -15,
} as unknown as StaircaseView;

afterEach(() => {
  vi.restoreAllMocks();
});

describe('⛔ the staircase, in the fleet’s pen', () => {
  it('⛔ fills the song’s short-term line with light, and lights its line and each measured step', () => {
    const painted = recorder();
    render(<StaircaseChart view={VIEW} />);
    // The light under the line (one shape a run: the second with no reading breaks it).
    expect(painted.fills.filter((path) => path instanceof Path2D).length).toBeGreaterThanOrEqual(2);
    expect(painted.gradients.length).toBeGreaterThan(0);
    // The line itself (two runs) and the two measured steps, each a kept, lit path.
    expect(painted.lit.filter((path) => path instanceof Path2D).length).toBeGreaterThanOrEqual(4);
  });

  it('⛔ draws again in the new theme’s inks when the theme changes', async () => {
    const painted = recorder();
    render(<StaircaseChart view={VIEW} />);
    const before = painted.lit.length;
    await act(async () => {
      document.documentElement.setAttribute('data-theme', 'light');
      await Promise.resolve();
    });
    expect(painted.lit.length).toBeGreaterThan(before);
    document.documentElement.removeAttribute('data-theme');
  });
});

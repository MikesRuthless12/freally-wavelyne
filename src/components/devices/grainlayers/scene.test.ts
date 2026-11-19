/**
 * ⛔ **WHAT THE CROSS-SECTION DRAWS** — TASK-465: the column as bands, the drill where the solver
 * puts it, the glints only where a layer weighs and only as loud as the engine measured — and
 * fast enough to draw every frame (`@perf.grain-layers-face`: the picture's own work, far under
 * the 4 ms the plan gives a frame).
 */
import { describe, expect, it, vi } from 'vitest';

import { drillAt, glPainter, MOST_GLINTS, rgb, scene } from './scene';
import { section, type Section } from './section';

const DEFAULTS: Record<string, number> = {
  drill: 25,
  kernel: 0,
  kernel_width: 15,
  normalise: 0,
  erosion: 0,
  erosion_time: 60,
  erosion_bars: 16,
  erosion_clock: 0,
  uplift: 0,
  uplift_rate: 0,
  fold: 0,
  fold_count: 1,
  fault: 50,
  throw: 0,
  sharpness: 0,
};

function column(
  change: Record<string, number> = {},
  present = [true, true, true, true, false, false, false, false],
): Section {
  const value = (id: string): number => {
    if (id in change) return change[id] ?? 0;
    if (id in DEFAULTS) return DEFAULTS[id] ?? 0;
    if (id.endsWith('_thickness') || id.endsWith('_hardness')) return 1;
    return 0;
  };
  return section(value, present, 0, 0);
}

const LOOK = { fold: 0, foldCount: 1, fault: 0.5, throw: 0, width: 0.15, level: 1, time: 0 };

describe('the cross-section’s picture', () => {
  it('stacks the layers there from the top to the floor, the drill where the solver puts it', () => {
    const picture = scene(column(), LOOK);
    expect(picture.bands.map((band) => band.layer)).toEqual([0, 1, 2, 3]);
    expect(picture.bands[0]?.top).toBeCloseTo(0);
    expect(picture.bands[3]?.bottom).toBeCloseTo(1);
    expect(picture.drill).toBeCloseTo(0.25);
    expect(picture.empty).toBe(false);
    // ⚠ The layer the drill is in weighs the most, and glows the most.
    const heaviest = [...picture.bands].sort((a, b) => b.weight - a.weight)[0];
    expect(heaviest?.layer).toBe(0);
  });

  it('draws an empty column as empty, and erosion as air above what is left', () => {
    expect(
      scene(column({}, [false, false, false, false, false, false, false, false]), LOOK).empty,
    ).toBe(true);
    const value = (id: string): number =>
      ({ erosion: 100, erosion_time: 10, drill: 50 })[id] ??
      (id.endsWith('_thickness') || id.endsWith('_hardness') ? 1 : (DEFAULTS[id] ?? 0));
    const worn = section(value, [true, true, true, true, false, false, false, false], 5, 0);
    const picture = scene(worn, LOOK);
    expect(picture.air).toBeCloseTo(0.5);
    expect(picture.bands[0]?.top).toBeCloseTo(0.5);
    expect(picture.drill).toBeGreaterThan(0.5);
  });

  it('glints only where a layer weighs, as bright as the measured level', () => {
    const loud = scene(column({ kernel_width: 2 }), LOOK);
    const quiet = scene(column({ kernel_width: 2 }), { ...LOOK, level: 0 });
    expect(loud.glints.length).toBeGreaterThan(0);
    expect(loud.glints.length).toBeLessThanOrEqual(MOST_GLINTS * 4);
    expect(quiet.glints.every((glint) => glint.brightness === 0)).toBe(true);
    // ⚠ A layer far from a narrow drill shows none.
    expect(loud.glints.every((glint) => glint.y < 0.5)).toBe(true);
  });

  it('turns a press on the picture back into the drill, the one the solver reads', () => {
    const at = column();
    expect(drillAt(0, at)).toBe(0);
    expect(drillAt(0.5, at)).toBe(50);
    expect(drillAt(1, at)).toBe(100);
    expect(drillAt(2, at)).toBe(100);
    expect(rgb('not a colour')).toEqual([0.5, 0.5, 0.5]);
  });

  it('⛔ @perf.grain-layers-face: the picture of eight layers costs far under a frame', () => {
    const full = column({ fold: 60, fold_count: 3, throw: 30, sharpness: 40 }, [
      true,
      true,
      true,
      true,
      true,
      true,
      true,
      true,
    ]);
    const frames = 1_000;
    const started = performance.now();
    for (let frame = 0; frame < frames; frame += 1) {
      scene(full, { ...LOOK, time: frame / 60 });
    }
    const each = (performance.now() - started) / frames;
    // ⚠ The plan's frame is 4 ms; the picture's own work is a small part of it.
    expect(each).toBeLessThan(1);
  });
});

describe('⛔ the cross-section painter lets its WebGL context go (TASK-679F: memory let go when a panel closes)', () => {
  it('loses its context on dispose, not when the collector gets round to the canvas', () => {
    // ▶ A WebGL context holds its GPU and process memory until its canvas is collected, and
    // Chromium keeps about sixteen alive: every face opened and closed left one behind.
    const lose = vi.fn();
    const objects = new Set([
      'createShader',
      'createProgram',
      'createBuffer',
      'getUniformLocation',
    ]);
    const gl = new Proxy(
      {},
      {
        get: (_target, name: string) => {
          if (name === 'getExtension') {
            return (extension: string) =>
              extension === 'WEBGL_lose_context' ? { loseContext: lose } : null;
          }
          if (name === 'getShaderParameter' || name === 'getProgramParameter') return () => true;
          if (name === 'getAttribLocation') return () => 0;
          if (objects.has(name)) return () => ({});
          if (/^[A-Z_]+$/.test(name)) return 0;
          return () => undefined;
        },
      },
    );
    const canvas = { getContext: () => gl } as unknown as HTMLCanvasElement;
    const painter = glPainter(canvas);
    expect(painter).not.toBeNull();
    painter?.dispose();
    expect(lose).toHaveBeenCalledTimes(1);
  });
});

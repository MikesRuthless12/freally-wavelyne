import { describe, expect, it } from 'vitest';

import { progressAt, smootherstep } from './focus';

describe("the camera's easing", () => {
  it('eases from rest to rest', () => {
    expect(smootherstep(0)).toBe(0);
    expect(smootherstep(1)).toBe(1);
    expect(smootherstep(0.5)).toBeCloseTo(0.5, 10);
    // No jolt: barely moving just after the start and just before the end.
    expect(smootherstep(0.02)).toBeLessThan(0.001);
    expect(1 - smootherstep(0.98)).toBeLessThan(0.001);
  });

  it('a move of no length is done at once', () => {
    expect(progressAt(1000, 1000, 0)).toBe(1);
    expect(progressAt(1300, 1000, 600)).toBeCloseTo(0.5, 10);
    expect(progressAt(5000, 1000, 600)).toBe(1);
  });
});

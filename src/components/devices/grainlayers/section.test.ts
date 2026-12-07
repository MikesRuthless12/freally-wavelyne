/**
 * ⛔⛔ **THE FACE'S COLUMN IS THE ONE A VOICE IS SOLVED WITH** — TASK-465. `section.fixture.json`
 * is what `wavelyne_dsp`'s `section` answers for nine settings (written and checked by its
 * `the_faces_column_is_the_one_a_voice_is_solved_with`); this holds the TypeScript port to it.
 */
import { describe, expect, it } from 'vitest';

import fixture from './section.fixture.json';
import { coordinate, fold, reflect, section, tri, type Section } from './section';

interface Case {
  readonly values: readonly number[];
  readonly present: readonly boolean[];
  readonly seconds: number;
  readonly beats: number;
  readonly section: Section;
}

const cases = fixture.cases as unknown as readonly Case[];
const ids = fixture.ids as readonly string[];

function near(a: readonly number[], b: readonly number[], what: string): void {
  expect(a.length, what).toBe(b.length);
  a.forEach((value, index) => {
    expect(
      Math.abs(value - (b[index] ?? Number.NaN)),
      `${what}[${index}]: ${value} vs ${b[index]}`,
    ).toBeLessThan(1e-9);
  });
}

describe('the cross-section’s column', () => {
  it('holds every one of the fixture’s settings to what Rust answers', () => {
    expect(cases.length).toBeGreaterThanOrEqual(9);
    expect(ids).toContain('drill');
    for (const [at, held] of cases.entries()) {
      const value = (id: string): number => {
        const index = ids.indexOf(id);
        if (index < 0) throw new Error(`${id} is not a control`);
        return held.values[index] ?? Number.NaN;
      };
      const drawn = section(value, held.present, held.seconds, held.beats);
      near(drawn.thickness, held.section.thickness, `case ${at} thickness`);
      near(drawn.worn, held.section.worn, `case ${at} worn`);
      near(drawn.weights, held.section.weights, `case ${at} weights`);
      near(
        [drawn.whole, drawn.total, drawn.drill],
        [held.section.whole, held.section.total, held.section.drill],
        `case ${at}`,
      );
    }
  });

  it('folds, reflects and faults as the plan’s closed forms say', () => {
    expect(tri(0.5)).toBeCloseTo(0.5);
    expect(tri(1.5)).toBeCloseTo(0.5);
    expect(reflect(-1, 4)).toBeCloseTo(1);
    expect(reflect(9, 4)).toBeCloseTo(1);
    expect(fold(3, 6, 1, 1)).toBeCloseTo(6);
    expect(fold(1.5, 6, 0, 3)).toBeCloseTo(1.5);
    const shape = {
      drill: 0.5,
      uplift: 0,
      fold: 0,
      foldCount: 1,
      fault: 0.4,
      throw: 0.25,
      kernel: 0,
      width: 0.2,
      sharpness: 0,
      normalise: 0,
    };
    // ⚠ Below the fault, thrown by a quarter of the column.
    expect(coordinate(shape, 4)).toBeCloseTo(3);
  });
});

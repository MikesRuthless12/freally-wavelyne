/**
 * ⛔ **The pad controller's Learn** — TASK-380C: a test per rule.
 */
import { describe, expect, it } from 'vitest';

import { PADS, asking, begin, heard, type Learned, type Learning } from './padLearn';

/** Strikes `notes` one after another from `learning`, the counter moving each time. */
function strike(learning: Learning, notes: readonly number[], from: number): Learned {
  let now: Learned = { kind: 'asking', learning };
  let count = from;
  for (const note of notes) {
    if (now.kind === 'done') break;
    count += 1;
    now = heard(now.learning, { count, note });
  }
  return now;
}

describe('the pad controller’s Learn', () => {
  it('⛔ asks sixteen times, pad 1 first, and the sixteenth finishes', () => {
    const start = begin({ count: 40, note: 60 });
    expect(asking(start)).toBe(1);
    const notes = Array.from({ length: PADS }, (_, pad) => 60 + pad);
    const fifteen = strike(start, notes.slice(0, 15), 40);
    expect(fifteen.kind === 'asking' && asking(fifteen.learning)).toBe(16);
    const done = strike(start, notes, 40);
    expect(done).toEqual({ kind: 'done', notes });
  });

  it('⛔ a note another pad has is asked for again', () => {
    const start = begin({ count: 0, note: 0 });
    const twice = strike(start, [36, 37, 36], 0);
    expect(twice.kind).toBe('asking');
    if (twice.kind !== 'asking') return;
    expect(twice.learning.again, 'the repeated note was not refused').toBe('taken');
    expect(asking(twice.learning), 'the repeat moved on to the next pad').toBe(3);
    const next = heard(twice.learning, { count: 4, note: 38 });
    expect(next.kind === 'asking' && next.learning.notes).toEqual([36, 37, 38]);
    expect(next.kind === 'asking' && next.learning.again).toBe(null);
  });

  it('⛔ a strike from before Learn began is not pad 1’s, and no change is no strike', () => {
    const start = begin({ count: 7, note: 36 });
    expect(heard(start, { count: 7, note: 36 })).toEqual({ kind: 'asking', learning: start });
  });

  // ⛔ R5-5, M3's closeout (2026-10-31). ▶ The counter is read every 40 ms and
  // carries only the LAST note: two pads struck inside one reading moved it
  // by two, and the second's note was given to the pad asked for — the first
  // strike lost, and the map one pad out from there on.
  it('⛔ two strikes inside one reading are asked for again, and neither is kept', () => {
    const start = begin({ count: 10, note: 0 });
    const first = heard(start, { count: 11, note: 36 });
    expect(first.kind).toBe('asking');
    if (first.kind !== 'asking') return;
    const both = heard(first.learning, { count: 13, note: 38 });
    expect(both.kind).toBe('asking');
    if (both.kind !== 'asking') return;
    expect(both.learning.notes, 'one of two strikes was kept as the pad’s').toEqual([36]);
    expect(both.learning.again, 'the producer was not told to strike again').toBe('twice');
    expect(asking(both.learning), 'the pad asked for moved on').toBe(2);
    // ⚠ The counter is caught up: the next strike alone is pad 2's.
    const next = heard(both.learning, { count: 14, note: 37 });
    expect(next.kind === 'asking' && next.learning.notes).toEqual([36, 37]);
    expect(next.kind === 'asking' && next.learning.again).toBe(null);
  });

  // ⛔ F2P-6, M3's closeout round two (2026-10-31; decided by the main session). ▶ A
  // controller that sends two notes for every strike moved the counter by two each time, and
  // the pad was asked for again — forever: Learn could never finish on it.
  it('⛔ three strikes in a row that each sent two notes: the pad takes the last, and says why', () => {
    const start = begin({ count: 10, note: 0 });
    let now: Learned = heard(start, { count: 12, note: 37 });
    now = now.kind === 'asking' ? heard(now.learning, { count: 14, note: 37 }) : now;
    expect(now.kind === 'asking' && now.learning.again, 'two in a row is still asked again').toBe(
      'twice',
    );
    now = now.kind === 'asking' ? heard(now.learning, { count: 16, note: 37 }) : now;
    expect(now.kind).toBe('asking');
    if (now.kind !== 'asking') return;
    expect(now.learning.notes, 'the third time, the last note heard is the pad’s').toEqual([37]);
    expect(now.learning.again, 'the producer was not told why').toBe('double');
    expect(asking(now.learning)).toBe(2);
    // ⚠ The next pad starts its own count: one double strike is asked again.
    const next = heard(now.learning, { count: 18, note: 39 });
    expect(next.kind === 'asking' && next.learning.again).toBe('twice');
    expect(next.kind === 'asking' && next.learning.notes).toEqual([37]);
  });

  it('⚠ a strike on its own between doubles starts the count again', () => {
    const start = begin({ count: 0, note: 0 });
    const twice = heard(start, { count: 2, note: 36 });
    const alone = twice.kind === 'asking' ? heard(twice.learning, { count: 3, note: 36 }) : twice;
    expect(alone.kind === 'asking' && alone.learning.notes).toEqual([36]);
    // Pad 2: two doubles, then a note another pad has, then one double — never three in a row.
    let now: Learned = alone;
    for (const [count, note] of [
      [5, 38],
      [7, 38],
      [8, 36],
      [10, 38],
    ] as const) {
      now = now.kind === 'asking' ? heard(now.learning, { count, note }) : now;
    }
    expect(now.kind === 'asking' && now.learning.notes, 'three not in a row were taken').toEqual([
      36,
    ]);
    expect(now.kind === 'asking' && now.learning.again).toBe('twice');
  });

  it('⚠ the counter wrapping is one strike, not sixteen million', () => {
    // ⚠ `midiin::last_struck` counts in 24 bits.
    const start = begin({ count: 0xff_ffff, note: 0 });
    const wrapped = heard(start, { count: 0, note: 36 });
    expect(wrapped.kind === 'asking' && wrapped.learning.notes).toEqual([36]);
  });
});

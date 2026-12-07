/**
 * ⛔ **A resting write per pattern** — F3P-1 (M3's closeout, round three): the
 * drum grid's Swing, and the Pattern Rack's (TASK-387B).
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { restingWrites } from './resting';

describe('⛔ restingWrites', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('sends a write once its key has rested, and only the newest turn of it', () => {
    const sent: string[] = [];
    const resting = restingWrites(250);
    resting.rest('a', () => sent.push('a1'));
    resting.rest('a', () => sent.push('a2'));
    expect(resting.holds('a')).toBe(true);
    vi.advanceTimersByTime(249);
    expect(sent).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(sent).toEqual(['a2']);
    expect(resting.holds('a')).toBe(false);
  });

  it('⛔ a turn of ANOTHER key sends the first at once — never drops it', () => {
    const sent: string[] = [];
    const resting = restingWrites(250);
    resting.rest('a', () => sent.push('a'));
    resting.rest('b', () => sent.push('b'));
    expect(sent, 'pattern A’s turn was dropped').toEqual(['a']);
    vi.advanceTimersByTime(250);
    expect(sent).toEqual(['a', 'b']);
  });

  it('⛔ flush sends every write still resting (the surface closing)', () => {
    const sent: string[] = [];
    const resting = restingWrites(250);
    resting.rest('a', () => sent.push('a'));
    resting.flush();
    expect(sent).toEqual(['a']);
    vi.advanceTimersByTime(500);
    expect(sent, 'a flushed write was sent twice').toEqual(['a']);
  });
});

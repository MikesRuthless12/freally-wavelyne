/**
 * The lesson clocks (TASK-407; Handscore's TASK-276) — carried from Freally Handscore's
 * `src/lessons/lessonClock.test.ts` at `7949472`, unchanged.
 */

import { describe, expect, it } from 'vitest';

import { ActivityClock, IDLE_MS, localDay } from './lessonClock';

describe('the lesson clocks (TASK-407)', () => {
  it('count while the lesson is open, in view and in use', () => {
    const clock = new ActivityClock(0);
    clock.activity(10_000);
    expect(clock.take(30_500)).toBe(30);
    // The half second is kept for next time.
    expect(clock.take(31_000)).toBe(1);
  });

  it('pause while the window is hidden', () => {
    const clock = new ActivityClock(0);
    clock.setVisible(false, 10_000);
    expect(clock.running(20_000)).toBe(false);
    clock.setVisible(true, 60_000);
    clock.activity(60_000);
    expect(clock.take(70_000)).toBe(20);
  });

  it('pause two minutes after the last key, note or click, and start again with the next', () => {
    const clock = new ActivityClock(0);
    expect(clock.running(IDLE_MS)).toBe(true);
    expect(clock.running(IDLE_MS + 1)).toBe(false);
    // Ten minutes away: only the two minutes before the pause count.
    expect(clock.take(600_000)).toBe(120);
    clock.activity(600_000);
    expect(clock.take(605_000)).toBe(5);
  });

  it('change the day practised at local midnight', () => {
    const before = new Date(2026, 9, 15, 23, 59, 59);
    const after = new Date(2026, 9, 16, 0, 0, 1);
    expect(localDay(after) - localDay(before)).toBe(1);
    expect(localDay(new Date(2026, 9, 15, 0, 0, 1))).toBe(localDay(before));
  });
});

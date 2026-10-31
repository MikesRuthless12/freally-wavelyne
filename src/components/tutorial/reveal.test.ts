/**
 * ⛔ **A ringed control below the fold is brought into view in its own list —
 * and under reduced motion it jumps, never glides** — TASK-361G.
 *
 * ⚠ And only that list moves: never `scrollIntoView`, which would also scroll
 * the frame's `overflow: hidden` regions (`target.ts`).
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { reveal } from './target';

/** A list that scrolls, 200 px tall, and a row 300 px down it. */
function belowTheFold() {
  const list = document.createElement('div');
  list.style.overflowY = 'auto';
  const row = document.createElement('button');
  list.append(row);
  document.body.append(list);
  vi.spyOn(list, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 300, 200));
  vi.spyOn(row, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 300, 300, 30));
  const scrollBy = vi.fn();
  list.scrollBy = scrollBy;
  return { list, row, scrollBy };
}

afterEach(() => {
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

describe('reveal', () => {
  it('scrolls the list by just enough, gliding when motion is welcome', () => {
    const { row, scrollBy } = belowTheFold();
    reveal(row, false);
    expect(scrollBy).toHaveBeenCalledWith({ top: 130, behavior: 'smooth' });
  });

  it('⛔ jumps under reduced motion — the system’s or Settings ▸ Appearance ▸ Reduce', () => {
    const { row, scrollBy } = belowTheFold();
    reveal(row, true);
    expect(scrollBy).toHaveBeenCalledWith({ top: 130, behavior: 'auto' });
  });

  it('leaves a list alone when the control is already in view', () => {
    const { row, scrollBy } = belowTheFold();
    vi.spyOn(row, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 40, 300, 30));
    reveal(row, false);
    expect(scrollBy).not.toHaveBeenCalled();
  });

  it('moves nothing that does not scroll on purpose', () => {
    const frame = document.createElement('main');
    frame.style.overflow = 'hidden';
    const control = document.createElement('button');
    frame.append(control);
    document.body.append(frame);
    const scrollBy = vi.fn();
    frame.scrollBy = scrollBy;
    reveal(control, false);
    expect(scrollBy).not.toHaveBeenCalled();
  });
});

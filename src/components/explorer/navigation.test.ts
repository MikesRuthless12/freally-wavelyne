/**
 * The explorer's history cursor — EXP-01, and every numbered rule in
 * `docs/build-explorer-prompts.md` § 2.
 *
 * ⛔ **The history is a cursor into a list, not a stack of one.** That sentence
 * is the whole design, and rules 2 and 3 are the two that fall out of it and get
 * skipped: a `pop`-shaped Back passes rules 1, 4, 5 and 6 and fails these two.
 * They are written first here for that reason.
 */

import { describe, expect, it } from 'vitest';

import {
  HISTORY_LIMIT,
  atCategories,
  canGoBack,
  canGoForward,
  current,
  forward,
  goBack,
  initialHistory,
  navigate,
  sameDestination,
  type Destination,
} from './navigation';
import type { Place } from '../../bindings/Place';

const CATEGORIES: Destination = { kind: 'categories' };
const folder = (path: string): Destination => ({ kind: 'folder', path });
const category = (place: Place): Destination => ({ kind: 'place', place });

describe('rule 2 — a new destination truncates everything after the cursor', () => {
  it('drops the branch the user is no longer on', () => {
    // Categories → alpha → back to Categories → beta.
    let h = initialHistory();
    h = navigate(h, folder('alpha'));
    h = goBack(h);
    h = navigate(h, folder('beta'));

    expect(current(h)).toEqual(folder('beta'));
    // ⛔ `alpha` was forward a moment ago and must not be any more — Forward
    // would send the producer somewhere they have never been on this branch.
    expect(canGoForward(h)).toBe(false);
    expect(h.entries).toEqual([CATEGORIES, folder('beta')]);
  });

  it('a pop-shaped Back would pass every other rule and fail this one', () => {
    let h = initialHistory();
    h = navigate(h, folder('alpha'));
    h = navigate(h, folder('beta'));
    h = goBack(h);

    // Back must NOT have discarded beta — rule 1.
    expect(canGoForward(h)).toBe(true);
    expect(forward(h)).toEqual(expect.objectContaining({ cursor: 2 }));
    expect(current(forward(h))).toEqual(folder('beta'));
  });
});

describe('rule 3 — navigating to where you already are is not a new entry', () => {
  it('clicking the same folder twice leaves Back one press away', () => {
    let h = initialHistory();
    h = navigate(h, folder('alpha'));
    const once = h.entries.length;
    h = navigate(h, folder('alpha'));

    expect(h.entries.length).toBe(once);
    expect(current(goBack(h))).toEqual(CATEGORIES);
  });

  it('is by value, not by identity — a rebuilt destination is the same place', () => {
    let h = initialHistory();
    h = navigate(h, folder('alpha'));
    h = navigate(h, { kind: 'folder', path: 'alpha' });

    expect(h.entries.length).toBe(2);
    expect(sameDestination(folder('alpha'), { kind: 'folder', path: 'alpha' })).toBe(true);
    expect(sameDestination(folder('alpha'), folder('beta'))).toBe(false);
  });
});

describe('rule 1 — Back moves the cursor and leaves forward in place', () => {
  it('returns to where you were, and Forward comes back', () => {
    let h = initialHistory();
    h = navigate(h, folder('alpha'));
    h = navigate(h, category('instruments'));

    h = goBack(h);
    expect(current(h)).toEqual(folder('alpha'));
    h = goBack(h);
    expect(current(h)).toEqual(CATEGORIES);

    h = forward(h);
    expect(current(h)).toEqual(folder('alpha'));
    h = forward(h);
    expect(current(h)).toEqual(category('instruments'));
  });
});

describe('rule 4 — both arrows always exist, disabled at the ends', () => {
  it('is false at the ends rather than absent', () => {
    const home = initialHistory();
    expect(canGoBack(home)).toBe(false);
    expect(canGoForward(home)).toBe(false);

    const deep = navigate(home, folder('alpha'));
    expect(canGoBack(deep)).toBe(true);
    expect(canGoForward(deep)).toBe(false);
  });

  it('a Back at the start and a Forward at the end change nothing', () => {
    const home = initialHistory();
    expect(goBack(home)).toEqual(home);
    expect(forward(home)).toEqual(home);
  });
});

describe('rule 5 — bounded, dropping the oldest first', () => {
  it(`keeps ${HISTORY_LIMIT} and no more`, () => {
    let h = initialHistory();
    for (let i = 0; i < HISTORY_LIMIT + 20; i += 1) h = navigate(h, folder(`f${i}`));

    expect(h.entries.length).toBe(HISTORY_LIMIT);
    // The newest survives and the oldest is gone.
    expect(current(h)).toEqual(folder(`f${HISTORY_LIMIT + 19}`));
    expect(h.entries).not.toContainEqual(CATEGORIES);
    // ⛔ The cursor must still point at the last entry after the shift; an
    // unadjusted cursor walks off the end and Back stops working.
    expect(h.cursor).toBe(HISTORY_LIMIT - 1);
  });
});

describe('rule 6 — the pane names where it is', () => {
  it('starts at Categories', () => {
    expect(current(initialHistory())).toEqual(CATEGORIES);
    expect(atCategories(initialHistory())).toBe(true);
    expect(atCategories(navigate(initialHistory(), folder('alpha')))).toBe(false);
  });
});

describe('the history is immutable', () => {
  it('never mutates the value it was handed', () => {
    const h = navigate(initialHistory(), folder('alpha'));
    const before = structuredClone(h);
    navigate(h, folder('beta'));
    goBack(h);
    forward(h);
    expect(h).toEqual(before);
  });
});

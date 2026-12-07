/**
 * ⛔⛔ **ONE NAME AND ONE COLOUR PER PEER, AND THE REFLOW THAT EVERY PRODUCER
 * PAID FOR** — TASK-150.
 *
 * ▶ The map of what is untested found this module **dark**: no vitest file, no
 * Playwright spec, nothing naming it. ⚠ That matters more here than almost
 * anywhere, because `cursor.ts` exists *because of two bugs that shipped* and
 * its own header records both:
 *
 * 1. ⛔ **Two labels for one person.** The "what to call a peer with no name"
 *    rule was written three times — twice in `Roster`, once in `Chat`, and
 *    Chat's was a different expression — so a silent peer read as `0000` in one
 *    surface and *Unnamed* in another.
 * 2. ⛔⛔ **A forced synchronous layout at pointer rate, for everybody.**
 *    `reportCursor` measured the arrangement *before* checking whether anything
 *    was due, so **every producer**, including the overwhelming majority who
 *    never open a room, paid a `getBoundingClientRect` on the largest element in
 *    the application on every `pointermove` — during clip drags, while layout
 *    was already dirty.
 *
 * ▶ Both are fixed. Neither had a gate. A fix with no gate is a fix waiting to
 * be undone by somebody who does not know it happened.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { due, sent } = vi.hoisted(() => ({
  due: { current: true },
  sent: [] as { x: number; y: number }[],
}));

vi.mock('../../state/room', () => ({
  cursorIsDue: vi.fn(() => due.current),
  sendCursor: vi.fn((x: number, y: number) => {
    sent.push({ x, y });
  }),
}));

const { CURSOR_STALE_MS, displayName, peerColour, reportCursor } = await import('./cursor');

/** An element of a known size, counting how often it is measured. */
function surface(width: number, height: number, left = 0, top = 0) {
  const measured = { count: 0 };
  const element = {
    getBoundingClientRect() {
      measured.count += 1;
      return { width, height, left, top, right: left + width, bottom: top + height };
    },
  } as unknown as HTMLElement;
  return { element, measured };
}

describe('⛔ displayName — one label per peer, in every surface', () => {
  it('uses the handle a peer typed', () => {
    expect(displayName({ id: 'abcdef01', handle: 'Mike' })).toBe('Mike');
  });

  it('⛔⛔ falls back to the SHORT ID, which is what the roster shows', () => {
    // ⛔ **The bug this function exists to prevent.** ▶ Chat had its own
    // expression and answered *Unnamed*; the roster answered the first four
    // characters of the id. The same silent person appeared twice under two
    // names in one room. ⚠ Four characters, and that is asserted rather than
    // assumed — a fallback of a different LENGTH is the same bug again.
    expect(displayName({ id: '0000abcd', handle: '' })).toBe('0000');
    expect(displayName({ id: 'deadbeef', handle: '' })).toBe('dead');
  });

  it('⚠ treats whitespace as no name at all', () => {
    // A handle of spaces is not a name, and a row of blank space in the roster
    // is a person nobody can refer to.
    expect(displayName({ id: '0000abcd', handle: '   ' })).toBe('0000');
    expect(displayName({ id: '0000abcd', handle: '\t\n' })).toBe('0000');
  });

  it('⚠ does NOT fall back to a word like "Anonymous"', () => {
    // ▶ `cursor.ts` says why: a word would read as an account somebody chose not
    // to make, rather than as a person who has not typed a name yet.
    const found = displayName({ id: '0000abcd', handle: '' });
    expect(found.toLowerCase()).not.toContain('anon');
    expect(found.toLowerCase()).not.toContain('unnamed');
  });

  it('⚠ keeps a handle with spaces inside it', () => {
    expect(displayName({ id: 'abcdef01', handle: 'Mike W' })).toBe('Mike W');
  });
});

describe('⛔ peerColour — the single mapping', () => {
  it('answers the four peer tokens, spelled out', () => {
    expect(peerColour(1)).toBe('var(--peer-1)');
    expect(peerColour(2)).toBe('var(--peer-2)');
    expect(peerColour(3)).toBe('var(--peer-3)');
    expect(peerColour(4)).toBe('var(--peer-4)');
  });

  it('⛔ writes each `var()` out in full, so the token gate can read it', () => {
    // ⛔ **Not taste — a gate.** `tokens.defined.test.ts` reads every `var()` in
    // `src/` and checks it against `tokens.css`. An interpolated
    // `` `var(--peer-${colour})` `` appears to it as `--peer-`, which does not
    // exist, so it turned a real gate red AND would have hidden a genuine typo
    // behind the same failure. ▶ This asserts the four are distinct and complete.
    const all = [peerColour(1), peerColour(2), peerColour(3), peerColour(4)];
    expect(new Set(all).size, 'two peers share a colour').toBe(4);
    for (const value of all) {
      expect(value).toMatch(/^var\(--peer-[1-4]\)$/);
    }
  });
});

describe('⛔⛔ reportCursor — the guard comes BEFORE the measurement', () => {
  beforeEach(() => {
    due.current = true;
    sent.length = 0;
  });

  it('sends a position as a FRACTION of the surface, never pixels', () => {
    // ⚠ Two producers at different zooms on different-sized windows share a
    // position in the arrangement and share no pixel at all.
    const { element } = surface(1000, 500);
    reportCursor(element, 250, 100);
    expect(sent).toEqual([{ x: 0.25, y: 0.2 }]);
  });

  it('accounts for where the surface is on screen', () => {
    const { element } = surface(200, 100, 500, 300);
    reportCursor(element, 600, 350);
    expect(sent).toEqual([{ x: 0.5, y: 0.5 }]);
  });

  it('⛔⛔ DOES NOT MEASURE when nothing is due — the reflow every producer paid', () => {
    // ⛔ **The performance bug, as a behavioural assertion.**
    // `getBoundingClientRect` forces a synchronous layout of the largest element
    // in the application, and this runs on `pointermove` over an arrangement
    // that is always mounted. ▶ The first version measured first and checked
    // afterwards, so the throttle protected the IPC and not the half that costs.
    //
    // ⚠ **Counting the MEASUREMENT, not the send.** A test that only checked
    // `sent` is empty passes on the broken version — which is exactly why the
    // bug survived to be found by reading.
    due.current = false;
    const { element, measured } = surface(1000, 500);
    reportCursor(element, 250, 100);
    expect(sent, 'a throttled move was sent anyway').toEqual([]);
    expect(
      measured.count,
      'the surface was measured despite nothing being due — that is a forced ' +
        'reflow at pointer rate, for every producer, room or no room',
    ).toBe(0);
  });

  it('⚠ the negative control — when it IS due, it really does measure', () => {
    // ⛔ Without this the case above passes on a `reportCursor` that never
    // measures anything at all, which is trap 15.
    due.current = true;
    const { element, measured } = surface(1000, 500);
    reportCursor(element, 250, 100);
    expect(measured.count).toBe(1);
    expect(sent).toHaveLength(1);
  });

  it('⚠ does nothing without a surface, and never measures null', () => {
    reportCursor(null, 10, 10);
    expect(sent).toEqual([]);
  });

  it('⛔ a pointer OUTSIDE the surface is not a position, and is not clamped', () => {
    // ▶ Clamping would pin somebody's cursor to an edge they are nowhere near,
    // which reads as presence rather than as absence.
    const { element } = surface(1000, 500);
    reportCursor(element, -1, 100);
    reportCursor(element, 1001, 100);
    reportCursor(element, 250, -5);
    reportCursor(element, 250, 501);
    expect(sent).toEqual([]);
  });

  it('⚠ the edges themselves ARE positions', () => {
    const { element } = surface(1000, 500);
    reportCursor(element, 0, 0);
    reportCursor(element, 1000, 500);
    expect(sent).toEqual([
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ]);
  });

  it('⛔ a surface with no size is not divided by zero', () => {
    // A panel that is closed, or one measured before layout, has a zero box —
    // and `0 / 0` is `NaN`, which would travel to every peer as a position.
    const { element } = surface(0, 0);
    reportCursor(element, 10, 10);
    expect(sent).toEqual([]);
  });
});

describe('CURSOR_STALE_MS', () => {
  it('⚠ is long enough to survive a pause and short enough not to lie', () => {
    // ▶ Without it a peer who alt-tabs leaves their pointer frozen on somebody
    // else's timeline for the rest of the session, which reads as presence that
    // is not there.
    expect(CURSOR_STALE_MS).toBe(3_000);
  });
});

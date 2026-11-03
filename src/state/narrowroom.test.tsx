/**
 * ⛔⛔ **A COLLAPSED REGION IS HIDDEN, NEVER UNREACHABLE** — TASK-116.
 *
 * # ⛔⛔ THE DEFECT THIS PINS
 *
 * `layout.ts` collapses the room first, below **1180 CSS px**, and its titlebar
 * button was **disabled with a reason** — which is § F-34's own disabled state
 * and the right shape for a control that can do nothing.
 *
 * ▶ **But it was the only opener.** A 1280-*physical*-pixel laptop at the 150 %
 * scaling Windows ships with is about **853 CSS px** — a number `layout.ts`
 * computes itself — so on an ordinary machine there was **no way to open a room
 * at all**. ⚠ That makes § F-07's sixty-second target *unreachable*, not slow,
 * and no test in the tree could see it because nothing tested this file.
 *
 * # ⚠ WHAT IS AND IS NOT CHANGED
 *
 * ⛔ **The collapse ORDER is untouched** — peers → explorer → mixer → editor,
 * fixed by `product-vision.md` § Layout system for a reason: the thing a
 * producer can least afford to lose as the window narrows is the arrangement.
 * ▶ What changed is that the automatic hiding is a **default a producer can
 * overrule** rather than a lock. Cramped and usable beats correct and
 * unreachable.
 */

import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

const {
  COLLAPSE_BREAKPOINTS,
  collapsedAt,
  togglePanel,
  useCollapsedPanels,
  useShownPanels,
  useViewport,
} = await import('./layout');
const { usePanels } = await import('./panels');
const { usePreferences } = await import('./preferences');

/**
 * ⚠ **Rendered rather than called.** ▶ These are zustand hooks, so they only run
 * inside React — and rendering them is what makes this gate drive the same path
 * the titlebar and the frame do, rather than a copy of the rule.
 */
const shown = () => renderHook(() => useShownPanels()).result.current;
const collapsedFor = () => renderHook(() => useCollapsedPanels()).result.current;

/** ⚠ A 1280-physical-pixel laptop at Windows' default 150 % scaling. */
const A_REAL_LAPTOP = Math.round(1280 / 1.5);

beforeEach(() => {
  usePanels.setState({
    insisted: { room: false, explorer: false, mixer: false, editor: false },
  } as never);
  usePreferences.setState({
    panels: { room: false, explorer: false, mixer: false, editor: false },
    // ⚠ **Docked**, since TASK-398B: the first-run layout puts these four in
    // windows of their own, and the main window's width collapses only what is
    // drawn in it — `popped.test.ts` holds the windows' half.
    poppedOut: { explorer: false, patterns: false, editor: false, mixer: false, room: false },
  } as never);
  useViewport.setState({ width: 1920 } as never);
});

describe('⛔ a panel in a window of its own (TASK-398B)', () => {
  it('is never "too narrow" for the main window', () => {
    // ⚠ The main window's width says nothing about a panel that is not in it.
    useViewport.setState({ width: A_REAL_LAPTOP });
    usePreferences.setState({
      poppedOut: { explorer: true, patterns: false, editor: false, mixer: false, room: true },
    } as never);
    expect(collapsedAt(A_REAL_LAPTOP)).toContain('room');
    expect(collapsedFor()).not.toContain('room');
    expect(collapsedFor()).not.toContain('explorer');
  });
});

describe('the width a real laptop actually reports', () => {
  it('⛔⛔ is inside the collapse table, which is why this matters at all', () => {
    // ▶ ~853. If this ever stops being true the defect stops being reachable
    // and this whole file can go — but nobody should discover that by accident.
    expect(A_REAL_LAPTOP).toBeLessThan(1180);
    expect(collapsedAt(A_REAL_LAPTOP)).toContain('room');
  });

  it('⚠ THE NEGATIVE CONTROL — a wide window collapses nothing', () => {
    // ⛔ A `collapsedAt` that answered "everything" would satisfy the case
    // above and hide every region on every machine.
    expect(collapsedAt(1920)).toEqual([]);
  });

  it('⛔ the documented order is peers → explorer → mixer → editor', () => {
    // ⚠ `product-vision.md` § Layout system fixes this, and the reason is that
    // the arrangement is the last thing a producer can afford to lose.
    expect(COLLAPSE_BREAKPOINTS.map((entry) => entry.id)).toEqual([
      'room',
      'explorer',
      'mixer',
      'editor',
    ]);
    // ▶ And the widths descend, or a narrower window would collapse FEWER
    // regions than a wider one.
    const widths = COLLAPSE_BREAKPOINTS.map((entry) => entry.below);
    expect([...widths].sort((a, b) => b - a)).toEqual(widths);
  });
});

describe('opening a region the window says is too narrow', () => {
  it('⛔⛔ makes it actually SHOWN — which is the property that was broken', () => {
    // ⛔ **Driven through `togglePanel`, not through `insistOnPanel`.** ▶ A gate
    // that called the mechanism it is testing would measure the mechanism, not
    // the product: the defect was that the *caller* could not reach the region,
    // and the fix is that writing the preference insists. ⚠ Point this at the
    // internal and the day a third opener forgets the second call, this stays
    // green while a laptop cannot open a room.
    useViewport.setState({ width: A_REAL_LAPTOP });
    usePreferences.setState({ panels: { ...usePreferences.getState().panels, room: false } });

    // ▶ Hidden, and the window is too narrow for it.
    expect(shown().room).toBe(false);
    expect(collapsedAt(A_REAL_LAPTOP)).toContain('room');

    act(() => {
      togglePanel('room');
    });

    expect(shown().room).toBe(true);
    // ⚠ And it no longer counts as collapsed, so its button stops carrying the
    // "too narrow" sentence — the rule is answered in one place.
    expect(collapsedFor()).not.toContain('room');
  });

  it('⚠ THE NEGATIVE CONTROL — a region nobody asked for stays hidden', () => {
    useViewport.setState({ width: A_REAL_LAPTOP });
    // ⛔ An `insisted` that defaulted to true, or a `useShownPanels` that ignored
    // the collapse entirely, would pass the case above and put every region on a
    // 853 px screen at once.
    //
    // ⚠ **The explorer, because it is the one that IS collapsed at this width.**
    // ▶ 853 is below the explorer's 980 and above the mixer's 820 — asserting
    // about the mixer here would be asserting about a region the table never
    // collapses at this size, which is a control that proves nothing.
    expect(shown().explorer).toBe(false);
    expect(collapsedFor()).toContain('explorer');
  });

  it('⛔ and hiding it again does not leave it insisted', () => {
    useViewport.setState({ width: A_REAL_LAPTOP });
    act(() => {
      togglePanel('room');
    });
    expect(shown().room).toBe(true);
    act(() => {
      togglePanel('room');
    });
    // ⚠ Off is off: a producer who closes the room panel on a narrow screen has
    // asked for it to be gone, not for it to reappear.
    expect(shown().room).toBe(false);
  });
});

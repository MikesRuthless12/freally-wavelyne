/**
 * ⛔⛔ **THE SNAP GRID IS A PROJECT SETTING, AND IT WAS A LOCAL VARIABLE.**
 *
 * ▶ Wiring review, 2026-09-17. The `<select>` in `Arrangement.tsx` calls
 * `setSnap`, which wrote `useArrangement.snap` and **nothing else**.
 *
 * ⛔ `ArrangementEdit::SetSnap` was declared, validated and handled in Rust;
 * `ProjectSettings::snap_ticks` was written by it and had **zero readers
 * anywhere in the product**; `ProjectSettings.snapTicks` was read by no
 * TypeScript at all. So the grid a producer chose:
 *
 * - reverted to *Adaptive* on every restart, because nothing saved it;
 * - differed between the main window and each detached panel, because each
 *   holds its own store;
 * - and was not what a peer in a room was snapping to either.
 *
 * ## ⚠ AND A TICK COUNT COULD NOT HAVE HELD THE ANSWER
 *
 * ⛔ The modes are `adaptive`, `bar`, `half`, `quarter`, `eighth`, `sixteenth`,
 * `triplet` and `off`. *Adaptive* is a rule about zoom and has no fixed tick
 * count; *bar* and *triplet* follow the time signature in force, which changes
 * down the timeline. ▶ So `snap_ticks: u64` became `snap: String`, a token —
 * the same shape `Format` uses, and for the same reason.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { SeamState } from '../bindings/SeamState';
import { emptyView } from '../test/arrangement';

import { resetArrangementForTest, setSnap, useArrangement } from './arrangement';
import { absorb, resetSeamForTest } from './seam';

const asked: { name: string; args: Record<string, unknown> }[] = [];

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/** A whole seam answer whose project carries one snap mode. */
function seam(serial: number, snap: string): SeamState {
  return {
    serial,
    summary: { name: 'Session', dirty: false } as SeamState['summary'],
    arrangement: {
      ...emptyView(),
      settings: { ...emptyView().settings, snap },
    },
    mixer: { strips: [] },
  };
}

beforeEach(() => {
  asked.length = 0;
  resetArrangementForTest();
  // ⛔ **The serial high-water mark is MODULE state and outlives a test.**
  // `absorb` drops anything not newer than what it has taken, so without this
  // the second case's serial 1 is refused by the first case's serial 2 — and
  // the failure reads as the snap not being taken rather than as the answer
  // being dropped, which is a different bug entirely.
  resetSeamForTest();
});

describe('the snap grid', () => {
  it('⚠ starts adaptive, which is what somebody who has not chosen has asked for', () => {
    expect(useArrangement.getState().snap).toBe('adaptive');
  });

  /**
   * ⛔⛔ **THE DEFECT.** Choosing a grid has to reach the project, or it is a
   * choice the producer makes again every time they open the session.
   */
  it('⛔⛔ sends the choice to the project, as a mode', () => {
    setSnap('sixteenth');
    const sent = asked.find((call) => call.name === 'arrangement_edit');
    expect(sent, 'choosing a grid reached no backend at all').toBeDefined();
    expect(sent?.args).toEqual({ edit: { do: 'setSnap', mode: 'sixteenth' } });
  });

  /**
   * ⚠ **And the picker moves at once**, before the round trip. A grid that
   * waited for the backend would lag a keystroke behind a control a producer
   * changes mid-drag.
   */
  it('⚠ moves the picker before the answer comes back', () => {
    setSnap('triplet');
    expect(useArrangement.getState().snap).toBe('triplet');
  });

  /**
   * ⛔⛔ **AND THE PROJECT IS WHAT THE PICKER FOLLOWS.**
   *
   * ▶ This is the half that makes it survive a restart: the grid is read out of
   * every seam answer, so opening a session, taking a peer's edit and scrubbing
   * the session rewind all put the picker where the project says.
   */
  it('⛔⛔ takes the grid from the project on every answer', () => {
    absorb(seam(1, 'bar'));
    expect(useArrangement.getState().snap).toBe('bar');

    absorb(seam(2, 'eighth'));
    expect(useArrangement.getState().snap).toBe('eighth');
  });

  /**
   * ⛔ **A token nothing knows is adaptive, not a picker with nothing in it.**
   *
   * ⚠ Three real sources: a `.wavelyne` written before the field existed (the
   * empty string), a newer version's mode, and a hand-edited file. ▶ Adaptive is
   * never *wrong* — only unasked-for — which is the right failure for a grid.
   */
  it('⛔ falls back to adaptive for a token it does not know', () => {
    absorb(seam(1, 'bar'));
    expect(useArrangement.getState().snap).toBe('bar');

    absorb(seam(2, ''));
    expect(useArrangement.getState().snap, 'an empty token left the picker empty').toBe('adaptive');

    absorb(seam(3, 'quantum'));
    expect(useArrangement.getState().snap).toBe('adaptive');
  });

  /**
   * ⛔⛔ **AN ANSWER WITH NO SETTINGS AT ALL MUST NOT THROW.**
   *
   * ▶ `isSeamState` checks the top three keys and no deeper, so an arrangement
   * carrying no `settings` is reachable — from a Rust build older or newer than
   * this page. ⛔ Reading `.settings.snap` off one threw a `TypeError` inside an
   * un-awaited promise, which is the exact Phase Gate 4 defect `absorb`'s own
   * header records: the press does nothing and nothing says why.
   */
  it('⛔⛔ survives an answer whose arrangement has no settings', () => {
    const bare = {
      serial: 9,
      summary: { name: 'Session', dirty: false },
      arrangement: { tracks: [] },
      mixer: { strips: [] },
    } as unknown as SeamState;

    expect(() => {
      absorb(bare);
    }).not.toThrow();
    expect(useArrangement.getState().snap).toBe('adaptive');
  });
});

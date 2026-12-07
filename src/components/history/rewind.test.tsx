/**
 * ⛔ **Session Rewind and Branch, as a producer uses it** — TASK-063, FR-024.
 *
 * ⚠ Trap 8: the replay is tested and the branch is tested, and neither proves a
 * producer can scrub or fork. These are about the strip.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Moment } from '../../bindings/Moment';
import type { SeamState } from '../../bindings/SeamState';
import { SessionRewind } from './SessionRewind';
import { hueOf } from './hueOf';
import { reloadClips, resetArrangementForTest, useArrangement } from '../../state/arrangement';
import { absorb, resetSeamForTest, useProject } from '../../state/seam';
import { emptyView } from '../../test/arrangement';

const asked: { name: string; args: Record<string, unknown> }[] = [];
/** ⚠ `undefined` is what `callBackend` hands back for a failed read — see its
 *  own header. It is a different situation from `[]` and the panel must say so. */
let moments: Moment[] | undefined = [];
/** ⛔ When set, `session_moments` never settles — the "still asking" state. */
let hold = false;
/**
 * ⛔ What `arrangement_state` answers — the LIVE session, at the serial the
 * window already holds. ⚠ `undefined` unless a case sets it, which is what the
 * older cases were written against.
 */
let live: SeamState | undefined;
/** ⛔ What `session_branch` answers. */
let branchReply: { value?: SeamState; error?: string } = {};
/** ⛔ What `project_undo_to` answers — CRB10. */
let undoToReply: { value?: SeamState; error?: string } = {};
/**
 * ⛔⛔ **EVERY SCRUB STILL IN FLIGHT, SO A TEST CAN ANSWER THEM OUT OF ORDER.**
 *
 * ▶ `session_rewind` replays the log into a shadow project, so a scrub further
 * back costs more. Dragging backwards issues progressively cheaper requests, and
 * the real engine can absolutely answer a later one first. ⚠ Nothing else in
 * this file needs it, so it is off unless a case turns it on.
 */
const scrubs: { lamport: number; settle: (view: ArrangementView | undefined) => void }[] = [];
let holdScrubs = false;
/**
 * ⚠ What the clip window and a pattern's outline answer. `undefined` unless a
 * case sets them, which is what the older cases were written against.
 */
let clipsReply: ArrangementClip[] | undefined;
let outlineReply: unknown;

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    if (name === 'session_moments') {
      return hold ? new Promise(() => {}) : Promise.resolve(moments);
    }
    if (name === 'session_rewind') {
      if (!holdScrubs) return Promise.resolve(undefined);
      return new Promise<ArrangementView | undefined>((settle) => {
        scrubs.push({ lamport: Number(args.lamport), settle });
      });
    }
    if (name === 'arrangement_state') return Promise.resolve(live);
    if (name === 'arrangement_clips') return Promise.resolve(clipsReply);
    if (name === 'arrangement_outline') return Promise.resolve(outlineReply);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    if (name === 'session_branch') return Promise.resolve(branchReply);
    if (name === 'project_undo_to') return Promise.resolve(undoToReply);
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/**
 * A whole-seam answer, as `absorb` reads it. ⚠ Only the fields it reads.
 *
 * ⛔ **The serial is the point.** Rust counts EDITS, and a scrub is not one — so
 * the live session read back after a scrub carries the serial the window already
 * absorbed, and `absorb` drops it as stale. That is the mechanism CRB1 is about,
 * and a fixture without a serial could not reproduce it.
 */
function seam(serial: number, view: ArrangementView): SeamState {
  return {
    serial,
    summary: { name: 'Session', dirty: false, operations: 3 } as SeamState['summary'],
    arrangement: view,
    mixer: { strips: [] },
  };
}

/** Scrubs to `index`, answers the replay with `rebuilt`, and waits for it to land. */
async function scrubAndShow(index: string, rebuilt: ArrangementView): Promise<void> {
  holdScrubs = true;
  const before = scrubs.length;
  fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: index } });
  await waitFor(() => {
    expect(scrubs.length).toBe(before + 1);
  });
  scrubs[before]?.settle(rebuilt);
  await waitFor(() => {
    expect(useArrangement.getState().view).toBe(rebuilt);
  });
}

/** How many times the strip has read the log. */
function reads(): number {
  return asked.filter((call) => call.name === 'session_moments').length;
}

function moment(lamport: number, author = 'author-1'): Moment {
  return {
    id: `op-${lamport}`,
    lamport,
    author,
    kind: 'AddTrack',
    at: 1_000 + lamport,
  };
}

/** Opens the strip and waits for its moments to arrive. */
async function open(): Promise<void> {
  render(<SessionRewind />);
  fireEvent.click(screen.getByTestId('rewind-toggle'));
  await waitFor(() => {
    expect(screen.getByTestId('rewind-slider')).toBeInTheDocument();
  });
  // ⛔⛔ **AND THE MOMENTS, WHICH ARRIVE IN A LATER UPDATE THAN THE SLIDER.**
  //
  // ⚠ Waiting only for the slider made `draws a mark per moment in the session`
  // **flaky**: it passed alone and failed inside the full 68-file run, because
  // the panel opens before the log has been read and the marks are painted a
  // tick after the control that scrubs them. Under load that gap widens.
  //
  // ⛔ **Wait for what the tests actually assert on.** A helper that settles on a
  // different element than the assertions read is a race the assertions cannot
  // see — and an intermittent red is worse than a steady one, because it teaches
  // people to re-run rather than to look.
  //
  // ⚠ **The COUNT, not a mark**, because one test opens a session with no
  // history at all and legitimately has no marks to wait for. The count is
  // painted from the same update the marks are, and it is there either way — so
  // it settles the race without assuming what is in the log.
  await waitFor(() => {
    expect(screen.getByTestId('rewind-count').textContent ?? '').not.toBe('');
  });
}

describe('session rewind', () => {
  beforeEach(() => {
    asked.length = 0;
    moments = [moment(1), moment(2), moment(3)];
    hold = false;
    scrubs.length = 0;
    holdScrubs = false;
    live = undefined;
    branchReply = {};
    clipsReply = undefined;
    outlineReply = undefined;
    resetArrangementForTest();
    resetSeamForTest();
  });

  it('⚠ is collapsed until it is asked for', () => {
    // ⚠ Most sessions never open it, and a ten-thousand-operation list on every
    // seam reply would be paid for by every producer who does not.
    render(<SessionRewind />);
    expect(screen.queryByTestId('rewind-slider')).toBeNull();
    expect(asked).toEqual([]);
  });

  it('draws a mark per moment in the session', async () => {
    await open();
    expect(screen.getByTestId('rewind-moment-1')).toBeInTheDocument();
    expect(screen.getByTestId('rewind-moment-3')).toBeInTheDocument();
    expect(screen.getByTestId('rewind-count').textContent).toContain('3');
  });

  it('⛔ scrubbing asks for a REPLAY and never for an edit', async () => {
    // ⛔ § F-10: *"Never mutate the log while scrubbing. Scrubbing is a view."*
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    await waitFor(() => {
      expect(asked.some((call) => call.name === 'session_rewind')).toBe(true);
    });
    expect(asked.every((call) => call.name !== 'arrangement_edit')).toBe(true);
    expect(asked.every((call) => call.name !== 'session_branch')).toBe(true);
  });

  it('⛔ stops playback while scrubbing', async () => {
    // ⛔ § F-10: *"Playback stops while scrubbing."* A transport rolling through
    // a session being rebuilt behind it would play clips about to stop existing.
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '1' } });
    await waitFor(() => {
      expect(asked.some((call) => call.name === 'transport_stop')).toBe(true);
    });
  });

  it('⛔ offers NOTHING until the handle is released', async () => {
    // ⛔ § F-10: *"Release offers three actions, and does nothing until one is
    // chosen."* A scrub that quietly rewound a session would be the most
    // frightening gesture in the product.
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    expect(screen.queryByTestId('rewind-branch')).toBeNull();

    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-branch')).toBeInTheDocument();
    });
    expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
    expect(screen.getByTestId('rewind-undo')).toBeInTheDocument();
  });

  it('⛔ branches from the moment the handle stopped at', async () => {
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '1' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-branch')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('rewind-branch'));
    await waitFor(() => {
      expect(asked.some((call) => call.name === 'session_branch')).toBe(true);
    });
    const forked = asked.find((call) => call.name === 'session_branch');
    expect(forked?.args.lamport).toBe(2);
  });

  it('⚠ returning to now puts the real arrangement back', async () => {
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('rewind-return'));
    await waitFor(() => {
      expect(asked.some((call) => call.name === 'arrangement_state')).toBe(true);
    });
    expect(screen.queryByTestId('rewind-branch')).toBeNull();
  });

  it('⚠ the rebuilt arrangement is what is shown while scrubbing', async () => {
    // ⛔ **This case used to assert `view` was `undefined` without ever
    // scrubbing** — true of a strip that did nothing at all. It now drags the
    // handle and reads what the store holds.
    act(() => {
      absorb(seam(5, emptyView({ lengthSeconds: 7 })));
    });
    await open();
    const rebuilt = emptyView({ lengthSeconds: 3 });
    await scrubAndShow('0', rebuilt);
    // ⚠ The store holds whatever the replay answered — a scrub that showed the
    // live arrangement would be a slider that appears to do nothing.
    expect(useArrangement.getState().view?.lengthSeconds).toBe(3);
  });

  /**
   * ⛔⛔ **CRB1 — RETURN TO NOW PUT NOTHING BACK.**
   *
   * ▶ A scrub writes the replay straight into the arrangement store, and *Return
   * to now* re-read the live session through `absorb` — whose serial guard drops
   * any answer not newer than the last one taken. ⛔ **A scrub is not an edit**,
   * so the live answer carried the very serial the window already held and was
   * thrown away: the producer "returned" and kept looking at the past, with the
   * handle saying they were at now. Every later edit then landed on top of it.
   */
  describe('⛔⛔ the live arrangement comes back', () => {
    beforeEach(() => {
      live = seam(5, emptyView({ lengthSeconds: 7 }));
      act(() => {
        absorb(live);
      });
    });

    it('⛔ on Return to now', async () => {
      await open();
      await scrubAndShow('0', emptyView({ lengthSeconds: 3 }));
      fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
      await waitFor(() => {
        expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
      });

      fireEvent.click(screen.getByTestId('rewind-return'));
      await waitFor(() => {
        expect(asked.some((call) => call.name === 'arrangement_state')).toBe(true);
      });
      expect(
        useArrangement.getState().view?.lengthSeconds,
        'Return to now left the rebuilt past on screen',
      ).toBe(7);
    });

    it('⛔ when the strip is closed mid-scrub', async () => {
      await open();
      await scrubAndShow('1', emptyView({ lengthSeconds: 3 }));
      fireEvent.click(screen.getByTestId('rewind-toggle'));
      await waitFor(() => {
        expect(screen.queryByTestId('rewind-slider')).toBeNull();
      });
      expect(useArrangement.getState().view?.lengthSeconds).toBe(7);
    });

    it('⛔ when the strip goes away mid-scrub', async () => {
      await open();
      await scrubAndShow('1', emptyView({ lengthSeconds: 3 }));
      cleanup();
      expect(useArrangement.getState().view?.lengthSeconds).toBe(7);
    });

    it('⚠ and a live edit that landed DURING the scrub is the one that comes back', async () => {
      // ⚠ A peer's edit is absorbed while the handle is in the past. Putting back
      // the view saved before the scrub would un-draw it.
      await open();
      await scrubAndShow('1', emptyView({ lengthSeconds: 3 }));
      act(() => {
        absorb(seam(6, emptyView({ lengthSeconds: 8 })), false);
      });
      await scrubAndShow('0', emptyView({ lengthSeconds: 2 }));
      fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
      await waitFor(() => {
        expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
      });
      fireEvent.click(screen.getByTestId('rewind-return'));
      expect(useArrangement.getState().view?.lengthSeconds).toBe(8);
    });
  });

  /**
   * ⛔⛔ **SB3 — EVERY STEP OF A DRAG RE-READ THE WHOLE LOG, AND TOOK THE HANDLE
   * AWAY.**
   *
   * ▶ The read depended on the arrangement view, and a scrub REPLACES the view —
   * so each step issued `session_moments` again, flipped the strip back to
   * *"Reading…"*, and unmounted the range input under the producer's pointer.
   */
  it('⛔⛔ a scrub does not re-read the log, and the handle stays under the pointer', async () => {
    await open();
    expect(reads()).toBe(1);
    await scrubAndShow('1', emptyView({ lengthSeconds: 3 }));
    await scrubAndShow('0', emptyView({ lengthSeconds: 2 }));
    expect(reads(), 'a scrub step re-read the whole log').toBe(1);
    expect(screen.getByTestId('rewind-slider')).toBeInTheDocument();
    expect(screen.queryByTestId('rewind-asking')).toBeNull();
  });

  it('⚠ but an edit that moves the log IS read in, without hiding the strip', async () => {
    await open();
    moments = [moment(1), moment(2), moment(3), moment(4)];
    act(() => {
      useProject.setState({
        summary: { name: 'Session', dirty: true, operations: 4 } as SeamState['summary'],
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId('rewind-moment-4')).toBeInTheDocument();
    });
    expect(reads()).toBe(2);
  });

  /**
   * ⛔⛔ **CRB10 — THE TWO ACTIONS THAT SAID MORE THAN THEY DID.**
   *
   * ▶ *Undo to here* ran ONE ordinary undo, whichever moment the handle was on;
   * *Branch from here* returned to now whether or not the branch was made, so a
   * refusal looked exactly like success.
   */
  it('⛔ a refused branch says so, and leaves the handle where it was', async () => {
    branchReply = { error: 'The project is read-only.' };
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '1' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-branch')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('rewind-branch'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-problem')).toHaveTextContent('The project is read-only.');
    });
    expect(screen.getByTestId('rewind-problem')).toHaveAttribute('role', 'alert');
    // ⚠ Still at the moment, so a producer can try again or choose otherwise.
    expect(screen.getByTestId('rewind-branch')).toBeInTheDocument();
    expect(screen.getByTestId('rewind-moment-2')).toHaveAttribute('data-here', 'true');
  });

  /**
   * ⛔⛔ **A BRANCH IS A WHOLE OTHER PROJECT, AND ITS OUTLINES ARE ASKED FOR
   * AGAIN** — `/code-review`, 2026-10-28.
   *
   * ▶ The branch is rebuilt from the log, so its pattern keeps the source id
   * it had — and the outline cached under that id is the session's as it is
   * now, with every note written after the moment. ⚠ An open forgets what it
   * fetched; the branch did not, and drew the later notes on its clip.
   */
  it('⛔ a branch asks again for an outline whose source id it shares', async () => {
    const view = emptyView({ tracks: [{ id: 'keys' } as ArrangementView['tracks'][number]] });
    const pattern: ArrangementClip = {
      id: 'clip-1',
      trackId: 'keys',
      startTick: 0,
      lengthTicks: 960,
      contentOffsetTicks: 0,
      name: 'Hook',
      color: null,
      muted: false,
      gainDb: 0,
      loopEnabled: false,
      fadeInTicks: 0,
      fadeOutTicks: 0,
      content: 'midi',
      sourceId: 'pattern-1',
      transposeSemis: 0,
      placements: 1,
      takeLane: 0,
    };
    const outlineAsks = (): number =>
      asked.filter((call) => call.name === 'arrangement_outline').length;
    const clipReads = (): number =>
      asked.filter((call) => call.name === 'arrangement_clips').length;
    clipsReply = [pattern];
    outlineReply = { sourceId: 'pattern-1', lengthTicks: 960, lowPitch: 60, highPitch: 64 };
    absorb(seam(1, view));
    await reloadClips(true);
    await waitFor(() => {
      expect(outlineAsks()).toBe(1);
    });

    branchReply = { value: seam(5, emptyView({ tracks: view.tracks })) };
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '1' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-branch')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('rewind-branch'));

    // ⚠ The branch's clips are read, so a miss below is the cache, not the read.
    await waitFor(() => {
      expect(clipReads()).toBeGreaterThanOrEqual(2);
    });
    await waitFor(() => {
      expect(outlineAsks(), 'the branch drew the outline of the session it left').toBe(2);
    });
  });

  /**
   * ⛔⛔ **CRB10 — UNDO TO HERE UNDOES BACK TO THE MOMENT.** ▶ It ran ONE undo
   * whichever moment the handle was on, and was then disabled with a reason
   * (FE-2) — which is what this case used to assert. ⚠ Rust has
   * `project_undo_to(lamport)` now: the moment goes with the press, and the
   * strip returns to now with the answer on screen.
   */
  it('⛔ Undo to here asks Rust to undo back to THIS moment', async () => {
    undoToReply = { value: seam(7, emptyView()) };
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-undo')).toBeInTheDocument();
    });
    const button = screen.getByTestId('rewind-undo');
    expect(button).toBeEnabled();
    fireEvent.click(button);
    await waitFor(() => {
      expect(asked.find((call) => call.name === 'project_undo_to')?.args).toEqual({
        lamport: 1,
      });
    });
    // ⚠ Not one plain undo, whatever the moment.
    expect(asked.some((call) => call.name === 'project_undo')).toBe(false);
    // ⚠ And back to now, so the answer is what is on screen.
    await waitFor(() => {
      expect(screen.queryByTestId('rewind-undo')).toBeNull();
    });
  });

  it('⛔ a refused Undo to here says so', async () => {
    undoToReply = { error: 'you handed that track over — take it back to edit it again' };
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-undo')).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTestId('rewind-undo'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-problem')).toHaveTextContent('you handed that track over');
    });
  });

  it("⚠ draws a template's scaffolding as nobody's, not as a person's", async () => {
    // ▶ A new project's tracks are committed as the nil author; colouring them
    // by that id drew them as somebody's work (RC review item 20).
    moments = [moment(1, '00000000-0000-0000-0000-000000000000'), moment(2)];
    await open();
    const scaffold = screen.getByTestId('rewind-moment-1');
    expect(scaffold).toHaveAttribute('data-nobody', 'true');
    expect(scaffold.style.getPropertyValue('--rewind-hue')).toBe('');
    expect(screen.getByTestId('rewind-moment-2').style.getPropertyValue('--rewind-hue')).not.toBe(
      '',
    );
  });

  it('gives each author a stable colour, from the id alone', () => {
    // ⚠ The same person is the same colour in every session and on every
    // machine, with no table to keep in step and no round trip to ask.
    expect(hueOf('author-1')).toBe(hueOf('author-1'));
    expect(hueOf('author-1')).not.toBe(hueOf('author-2'));
    expect(Number(hueOf('author-1'))).toBeGreaterThanOrEqual(0);
    expect(Number(hueOf('author-1'))).toBeLessThan(360);
  });

  /**
   * ⛔⛔ **THE FOUR STATES** — Build Philosophy §9, TASK-142.
   *
   * ⚠ **The test that used to stand here asserted the defect.** *"says zero
   * rather than breaking on a session with no history"* passed on a panel that
   * said *"0 moments"* for a session with no history, for a read still in
   * flight, AND for a read that had failed — three situations drawn as one, on
   * the surface whose whole job is to say what happened.
   */
  describe('⛔ the four states, each drawn as itself', () => {
    it('populated — a scrubber and a mark per moment', async () => {
      await open();
      expect(screen.getByTestId('rewind-slider')).toBeInTheDocument();
      expect(screen.getAllByTestId(/^rewind-moment-/)).toHaveLength(3);
      expect(screen.queryByTestId('rewind-empty')).toBeNull();
    });

    it('empty — says nothing has happened, and offers no scrubber', async () => {
      moments = [];
      render(<SessionRewind />);
      fireEvent.click(screen.getByTestId('rewind-toggle'));
      await waitFor(() => {
        expect(screen.getByTestId('rewind-empty')).toBeInTheDocument();
      });
      // ⛔ **A scrubber over nothing is not neutral** — it is a control that
      // answers every gesture with silence.
      expect(screen.queryByTestId('rewind-slider')).toBeNull();
      expect(screen.getByTestId('rewind-count').textContent).toContain('0');
    });

    it('error — a failed read is NOT a session in which nothing happened', async () => {
      moments = undefined;
      render(<SessionRewind />);
      fireEvent.click(screen.getByTestId('rewind-toggle'));
      await waitFor(() => {
        expect(screen.getByTestId('rewind-no-engine')).toBeInTheDocument();
      });
      expect(screen.queryByTestId('rewind-slider')).toBeNull();
      expect(screen.queryByTestId('rewind-empty')).toBeNull();
      // ⚠ Announced, because it appears without a gesture asking for it.
      expect(screen.getByTestId('rewind-no-engine')).toHaveAttribute('role', 'alert');
    });

    it('loading — a read in flight says so, and does not claim zero', async () => {
      hold = true;
      render(<SessionRewind />);
      fireEvent.click(screen.getByTestId('rewind-toggle'));
      await waitFor(() => {
        expect(screen.getByTestId('rewind-asking')).toBeInTheDocument();
      });
      expect(screen.queryByTestId('rewind-slider')).toBeNull();
      // ⛔⛔ **THE ASSERTION THAT WOULD HAVE CAUGHT THE ORIGINAL DEFECT.** The
      // old panel printed "0 moments" here, which is a claim about the session
      // that nothing had yet established.
      expect(screen.getByTestId('rewind-count').textContent).not.toContain('0');
    });

    it('⛔ and the three silent states are TOLD APART, not merely present', async () => {
      // ⚠ **Trap 15.** Each case above passes on a panel that renders all three
      // messages at once, or that gives them the same words. ▶ This reads what
      // a producer would actually see in each state and requires three
      // different sentences.
      const seen: string[] = [];
      for (const [reply, holding, id] of [
        [[], false, 'rewind-empty'],
        [undefined, false, 'rewind-no-engine'],
        [[], true, 'rewind-asking'],
      ] as const) {
        moments = reply as Moment[] | undefined;
        hold = holding;
        const panel = render(<SessionRewind />);
        fireEvent.click(screen.getAllByTestId('rewind-toggle')[0]!);
        await waitFor(() => {
          expect(panel.getByTestId(id)).toBeInTheDocument();
        });
        seen.push(panel.getByTestId(id).textContent ?? '');
        panel.unmount();
      }
      expect(seen.every((words) => words.trim().length > 0)).toBe(true);
      expect(
        new Set(seen).size,
        `three states, ${new Set(seen).size} distinct sentences: ${seen.join(' | ')}`,
      ).toBe(3);
    });
  });

  /**
   * ⛔⛔ **A SLOW SCRUB THAT ANSWERS LATE DOES NOT OVERWRITE A FAST ONE.**
   *
   * ▶ `session_rewind` replays the log into a shadow project, so the further
   * back the handle goes the longer the answer takes. Dragging **backwards**
   * therefore issues requests that get progressively cheaper — and the cheap
   * later one can land first.
   *
   * ⛔ There was no guard at all. The stale answer arrived last and won, so
   * the arrangement showed a moment the handle was not on, and stayed that way
   * until the producer moved it again. On the one surface whose whole job is to
   * say what the session looked like at a moment.
   *
   * ⚠ `state/audition.ts` and `state/preview.ts` both hold a ticket counter
   * for exactly this; the strip now does too.
   */
  it('⛔⛔ drops a scrub answer that a newer scrub has overtaken', async () => {
    await open();
    holdScrubs = true;

    const slider = screen.getByTestId('rewind-slider');
    // ⚠ **Backwards, and starting from index 1.** The handle already sits at
    // the newest moment (index 2) with `at === null`, and `fireEvent.change` to
    // the value an input already holds fires nothing — React's value tracker
    // sees no change. ⛔ A first scrub that silently never happened would make
    // this whole case a tautology.
    fireEvent.change(slider, { target: { value: '1' } });
    fireEvent.change(slider, { target: { value: '0' } });
    await waitFor(() => {
      expect(scrubs.length).toBe(2);
    });

    const stale = scrubs[0];
    const newest = scrubs[1];
    expect(stale, 'the first scrub never reached the backend').toBeDefined();
    expect(newest, 'the second scrub never reached the backend').toBeDefined();

    // ⛔ The NEWEST answers first, because it had less log to replay — then
    // the older, slower one lands on top of it.
    const wanted = emptyView({ lengthSeconds: 11 });
    const overtaken = emptyView({ lengthSeconds: 99 });
    newest?.settle(wanted);
    await waitFor(() => {
      expect(useArrangement.getState().view?.lengthSeconds).toBe(11);
    });

    stale?.settle(overtaken);
    // ⚠ Given a turn to land, so this is not just testing that promises are
    // asynchronous.
    await Promise.resolve();
    await Promise.resolve();

    expect(
      useArrangement.getState().view?.lengthSeconds,
      'a scrub the producer has already dragged past wrote itself over the one they are on',
    ).toBe(11);
  });

  /**
   * ⛔ **And *Return to now* cannot be lost the same way.** ⚠ It is the way
   * out of a scrub; a rebuild still in flight landing after it would put the
   * producer back in the past they had just left, with the handle saying
   * otherwise.
   */
  it('⛔ drops a scrub that lands after Return to now', async () => {
    await open();
    holdScrubs = true;

    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '0' } });
    await waitFor(() => {
      expect(scrubs.length).toBe(1);
    });

    // ⚠ The three actions only appear once the handle is RELEASED — § F-10's
    // *"release offers three actions"*, which is why this is not a click alone.
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
    });

    useArrangement.setState({ view: emptyView({ lengthSeconds: 7 }) });
    fireEvent.click(screen.getByTestId('rewind-return'));

    scrubs[0]?.settle(emptyView({ lengthSeconds: 99 }));
    await Promise.resolve();
    await Promise.resolve();

    expect(
      useArrangement.getState().view?.lengthSeconds,
      'the scrub still in flight overwrote the arrangement after Return to now',
    ).not.toBe(99);
  });
});

/**
 * ⛔⛔ **THE STRIP, LAID OUT** — THE LAYOUT PASS, TASK-437I (the owner, 2026-11-04:
 * *"the whole layout of all panels could be "WAAAAYYYY better"*). Session Rewind
 * opens from a small icon toggle (its LED lit while open), and once the handle is
 * released its ONE rendered key is *Return to now*; *Undo to here* and *Branch from
 * here* are icons with their names as tooltips. Nothing lost: the same test ids,
 * the same names, the same three actions.
 */
describe('the strip, laid out (TASK-437I)', () => {
  beforeEach(() => {
    asked.length = 0;
    moments = [moment(1), moment(2), moment(3)];
    hold = false;
    scrubs.length = 0;
    holdScrubs = false;
    live = undefined;
    branchReply = {};
    clipsReply = undefined;
    outlineReply = undefined;
    resetArrangementForTest();
    resetSeamForTest();
  });

  /** The rendered keys in the strip. */
  const keys = (): Element[] => [...document.querySelectorAll('.wavelyne-hard-button')];

  it('⛔ opens from an icon toggle, not a long key — off while closed, on while open', async () => {
    render(<SessionRewind />);
    const toggle = screen.getByTestId('rewind-toggle');
    expect(toggle).toHaveClass('wavelyne-kit-cap');
    expect(toggle).toHaveAccessibleName('Session Rewind');
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    expect(toggle.getAttribute('data-tip')).toBe('Session Rewind');
    expect(keys()).toHaveLength(0);

    fireEvent.click(toggle);
    await waitFor(() => {
      expect(screen.getByTestId('rewind-toggle')).toHaveAttribute('aria-pressed', 'true');
    });
    expect(keys()).toHaveLength(0);

    // ⚠ Pressed again, it closes, as the long key did.
    fireEvent.click(screen.getByTestId('rewind-toggle'));
    expect(screen.getByTestId('rewind-toggle')).toHaveAttribute('aria-pressed', 'false');
    expect(screen.queryByTestId('rewind-slider')).toBeNull();
  });

  it('⛔ once released: ONE rendered key, Return to now; Undo and Branch are named icons', async () => {
    await open();
    fireEvent.change(screen.getByTestId('rewind-slider'), { target: { value: '1' } });
    fireEvent.pointerUp(screen.getByTestId('rewind-slider'));
    await waitFor(() => {
      expect(screen.getByTestId('rewind-return')).toBeInTheDocument();
    });

    expect(keys()).toEqual([screen.getByTestId('rewind-return')]);
    expect(screen.getByTestId('rewind-return')).toHaveAttribute('data-primary', 'true');
    expect(screen.getByTestId('rewind-return')).toHaveTextContent('Return to now');

    for (const [id, name] of [
      ['rewind-undo', 'Undo to here'],
      ['rewind-branch', 'Branch from here'],
    ] as const) {
      const icon = screen.getByTestId(id);
      expect(icon, id).toHaveClass('wavelyne-kit-cap');
      expect(icon, id).toHaveAccessibleName(name);
      expect(icon.getAttribute('data-tip'), id).toBe(name);
    }
  });

  it('⚠ a moment says what it was through the kit tooltip, not a native title', async () => {
    await open();
    const mark = screen.getByTestId('rewind-moment-2');
    expect(mark.getAttribute('data-tip')).toBe('AddTrack');
    expect(mark.hasAttribute('title')).toBe(false);
  });
});

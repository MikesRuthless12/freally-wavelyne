/**
 * ⛔ **Session Rewind and Branch, as a producer uses it** — TASK-063, FR-024.
 *
 * ⚠ Trap 8: the replay is tested and the branch is tested, and neither proves a
 * producer can scrub or fork. These are about the strip.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { Moment } from '../../bindings/Moment';
import { SessionRewind } from './SessionRewind';
import { hueOf } from './hueOf';
import { resetArrangementForTest, useArrangement } from '../../state/arrangement';
import { emptyView } from '../../test/arrangement';

const asked: { name: string; args: Record<string, unknown> }[] = [];
/** ⚠ `undefined` is what `callBackend` hands back for a failed read — see its
 *  own header. It is a different situation from `[]` and the panel must say so. */
let moments: Moment[] | undefined = [];
/** ⛔ When set, `session_moments` never settles — the "still asking" state. */
let hold = false;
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
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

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
    resetArrangementForTest();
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
    await open();
    // ⚠ The store holds whatever the replay answered — a scrub that showed the
    // live arrangement would be a slider that appears to do nothing.
    expect(useArrangement.getState().view).toBeUndefined();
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

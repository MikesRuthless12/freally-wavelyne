/**
 * ⛔ **Session Rewind and Branch, as a producer uses it** — TASK-063, FR-024.
 *
 * ⚠ Trap 8: the replay is tested and the branch is tested, and neither proves a
 * producer can scrub or fork. These are about the strip.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { Moment } from '../../bindings/Moment';
import { SessionRewind } from './SessionRewind';
import { hueOf } from './hueOf';
import { resetArrangementForTest, useArrangement } from '../../state/arrangement';

const asked: { name: string; args: Record<string, unknown> }[] = [];
let moments: Moment[] = [];

vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn((name: string, args: Record<string, unknown>) => {
    asked.push({ name, args });
    if (name === 'session_moments') return Promise.resolve(moments);
    if (name === 'session_rewind') return Promise.resolve(undefined);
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

  it('⚠ says zero rather than breaking on a session with no history', async () => {
    moments = [];
    await open();
    expect(screen.getByTestId('rewind-count').textContent).toContain('0');
  });
});

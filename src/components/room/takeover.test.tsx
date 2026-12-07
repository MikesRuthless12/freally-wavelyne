/**
 * ⛔⛔ **THE TAKEOVER PANEL DOES WHAT ITS BUTTONS SAY** — TASK-112's gate.
 *
 * # ⛔ WHAT THIS ASSERTS, AND WHY EACH ONE IS BEHAVIOUR
 *
 * | **The commands are actually invoked, with the right arguments** | ⚠ not that `takeover_grant` appears in the file — a grep would match the import and pass over a select that never called it |
 * | ⛔⛔ **A grant is sent keyed on the `PeerId`** | the whole of TASK-112A: an `AuthorId` cannot be produced on this side of the seam at all, so a panel that sent one would send `undefined` and refuse every write in the room |
 * | ⛔⛔ **`Escape` takes every track back** | § F-02's *"revoke is one key"*, and the handler is on a `div` — without `tabIndex` it is unreachable, which is this project's signature defect wearing a keyboard |
 * | **A departed holder's grant is released** | § F-02's *"never leave a grant live after the holder disconnects"* — the failure locks the producer out of their own track for the rest of the session |
 * | ⚠ **The store is written from the REPLY, never optimistically** | two pictures of one table drift, and the one on screen is the one that is wrong |
 *
 * ⚠ **This harness renders i18n keys, not prose**, so every assertion is a
 * `data-testid` or a recorded call. A `getByText(/hand over/i)` would match
 * nothing whatever the panel drew — see `splitsheet.test.tsx`'s note.
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Grant } from '../../bindings/Grant';
import type { Member } from '../../state/room';

const { calls, reply, callBackendResult } = vi.hoisted(() => {
  const calls: { name: string; args: Record<string, unknown> | undefined }[] = [];
  const reply: Record<string, unknown> = {};
  return {
    calls,
    reply,
    callBackendResult: vi.fn((name: string, args?: Record<string, unknown>) => {
      calls.push({ name, args });
      return Promise.resolve({ value: reply[name] });
    }),
  };
});

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

// ⚠ After the mock, which `vi.hoisted` is what makes safe.
const { Takeover } = await import('./Takeover');
const { useArrangement } = await import('../../state/arrangement');
const { forgetGrants, releaseTheDeparted, useTakeover } = await import('../../state/takeover');

/** ⚠ Two tracks, because "the one I granted" and "the others" is the whole rule. */
function twoTracks() {
  useArrangement.setState({
    view: {
      ...(useArrangement.getState().view ?? ({} as never)),
      tracks: [
        { id: 'track-a', name: 'Bass', kind: 'midi', color: 1, height: 64, parentId: null },
        { id: 'track-b', name: 'Drums', kind: 'midi', color: 2, height: 64, parentId: null },
      ],
    } as never,
  });
}

const ME: Member = { id: 'me00000000000000', handle: 'me', colour: 1, link: 'open' as const };
const ADA: Member = { id: 'ada0000000000000', handle: 'Ada', colour: 2, link: 'open' as const };
const MEMBERS: readonly Member[] = [ME, ADA];

function grant(track: string, holder: string): Grant {
  // ⚠ `revokedAt` is `number | null` since the bindings gate caught it going
  // over the wire as a `bigint` — Tauri IPC is JSON, so a Rust `u64` arrives as
  // a JavaScript number whatever the binding claimed.
  return { track, holder, revokedAt: null };
}

afterEach(() => {
  calls.length = 0;
  for (const key of Object.keys(reply)) delete reply[key];
  forgetGrants();
  vi.clearAllMocks();
});

describe('the Takeover panel', () => {
  it('⛔ draws nothing in a room of one — a handover needs somebody to hand to', () => {
    twoTracks();
    render(<Takeover members={[ME]} />);
    expect(screen.queryByTestId('room-takeover')).toBeNull();
  });

  it('⛔ reads the table when it appears, so a grant made elsewhere is on screen', async () => {
    twoTracks();
    reply['takeover_grants'] = [grant('track-a', 'ada0000000000000')];
    render(<Takeover members={MEMBERS} />);
    await waitFor(() => {
      expect(calls.map((call) => call.name)).toContain('takeover_grants');
    });
    // ⚠ And the reply is what the store holds — not an optimistic guess.
    await waitFor(() => {
      expect(useTakeover.getState().grants).toHaveLength(1);
    });
  });

  it('⛔⛔ hands a track over keyed on the PeerId, not on an AuthorId', async () => {
    twoTracks();
    reply['takeover_grants'] = [];
    reply['takeover_grant'] = [grant('track-a', 'ada0000000000000')];
    render(<Takeover members={MEMBERS} />);

    // ⛔ TASK-437I: an icon that opens the room's people as a menu — an action
    // with options — where a native select sat.
    const pick = await screen.findByTestId('room-takeover-pick-track-a');
    expect(pick).toHaveClass('wavelyne-kit-cap');
    expect(pick).toHaveAttribute('aria-haspopup', 'menu');
    expect(pick).toHaveAccessibleName('room.handTo');
    await userEvent.click(pick);
    await userEvent.click(await screen.findByTestId('room-takeover-pick-track-a-ada0000000000000'));

    await waitFor(() => {
      const sent = calls.find((call) => call.name === 'takeover_grant');
      // ⛔⛔ **THE ARGUMENTS ARE THE ASSERTION.** A panel that sent
      // `{ track, holder: undefined }` would still call the command, and Rust
      // would take `PeerId::new("undefined")` — a grant nobody can ever
      // satisfy, which refuses every write to that track for the session.
      expect(sent?.args).toEqual({ track: 'track-a', holder: 'ada0000000000000' });
    });
  });

  it('⛔ takes one track back with the button beside it', async () => {
    twoTracks();
    reply['takeover_grants'] = [grant('track-a', 'ada0000000000000')];
    reply['takeover_revoke'] = [];
    render(<Takeover members={MEMBERS} />);

    // ⛔ TASK-437I: a named icon, not a long key.
    const back = await screen.findByTestId('room-takeover-revoke-track-a');
    expect(back).toHaveClass('wavelyne-kit-cap');
    expect(back).toHaveAccessibleName('room.takeBack');
    await userEvent.click(back);
    await waitFor(() => {
      expect(calls.find((call) => call.name === 'takeover_revoke')?.args).toEqual({
        track: 'track-a',
      });
    });
  });

  it('⛔⛔ Escape takes back EVERY track — § F-02, "revoke is one key"', async () => {
    twoTracks();
    reply['takeover_grants'] = [
      grant('track-a', 'ada0000000000000'),
      grant('track-b', 'ada0000000000000'),
    ];
    reply['takeover_revoke'] = [];
    render(<Takeover members={MEMBERS} />);

    // ⚠ Wait for the table, or the handler reads an empty list and stands down
    // — which would make this pass for the wrong reason.
    await screen.findByTestId('room-takeover-revoke-track-a');

    const panel = screen.getByTestId('room-takeover');
    // ⛔⛔ **FOCUS FIRST, AND THAT IS THE POINT.** A `keydown` on a plain `div`
    // never fires. If `tabIndex` is ever dropped from `Takeover.tsx` this line
    // cannot focus the panel, the key goes nowhere and this goes red.
    panel.focus();
    expect(document.activeElement).toBe(panel);
    await userEvent.keyboard('{Escape}');

    await waitFor(() => {
      const revoked = calls
        .filter((call) => call.name === 'takeover_revoke')
        .map((call) => call.args?.['track']);
      expect(revoked).toEqual(['track-a', 'track-b']);
    });
  });

  it('⚠ Escape with nothing handed out sends nothing — the key is not a trap', async () => {
    twoTracks();
    reply['takeover_grants'] = [];
    render(<Takeover members={MEMBERS} />);
    await screen.findByTestId('room-takeover-pick-track-a');

    screen.getByTestId('room-takeover').focus();
    await userEvent.keyboard('{Escape}');

    expect(calls.filter((call) => call.name === 'takeover_revoke')).toHaveLength(0);
  });
});

describe('a peer who leaves', () => {
  it('⛔⛔ is released and forgotten, or their next connection is read as forgery', async () => {
    reply['takeover_release'] = [];

    // ▶ **The roster arrives first**, which is what `onRoster` does on a join.
    // ⚠ Without this the diff has nothing to compare against and nobody has
    // left — which is correct, and is why the sequence matters.
    await releaseTheDeparted([ME.id, ADA.id]);
    expect(calls.filter((call) => call.name === 'takeover_release')).toHaveLength(0);

    // ▶ Now Ada goes.
    await releaseTheDeparted([ME.id]);

    expect(calls.find((call) => call.name === 'takeover_release')?.args).toEqual({
      peer: ADA.id,
    });
  });

  it('⛔⛔ is released even holding NOTHING — which is nearly everybody', async () => {
    // ⛔ **The bug this pins.** The departed list was built from `grants`, which
    // is live grants only — so a peer who held nothing, or whose grant had been
    // revoked, was never released and Rust kept their channel→author row for the
    // life of the room. ▶ An `AuthorId` is stable across launches and a `PeerId`
    // is not, so that producer's next connection looked like somebody else
    // claiming their identity: `WrongAuthor`, a strike, three times, gone.
    reply['takeover_release'] = [];
    expect(useTakeover.getState().grants).toHaveLength(0);

    await releaseTheDeparted([ME.id, ADA.id]);
    await releaseTheDeparted([ME.id]);

    expect(calls.find((call) => call.name === 'takeover_release')?.args).toEqual({
      peer: ADA.id,
    });
  });

  it('⚠ THE NEGATIVE CONTROL — a peer who is still here is not released', async () => {
    reply['takeover_release'] = [];
    await releaseTheDeparted([ME.id, ADA.id]);
    await releaseTheDeparted([ME.id, ADA.id]);

    // ⛔ A diff that released everybody would pass both cases above and forget
    // every peer on every roster change — which fires on every join.
    expect(calls.filter((call) => call.name === 'takeover_release')).toHaveLength(0);
  });
});

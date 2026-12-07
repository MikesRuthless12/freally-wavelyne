/**
 * ⛔⛔ **HAND A TRACK TO SOMEBODY, AND MEAN IT** — TASK-112, FR-C10, § F-02.
 *
 * ▶ § F-02: *"While held, they are the **only** writer for that scope, including
 * the owner, who sees their own edits refused."*
 *
 * # ⛔⛔ NOTHING HERE ENFORCES ANYTHING, AND THAT IS DELIBERATE
 *
 * ⚠ **This module draws a picture and sends four commands.** Every refusal
 * happens in `wavelyne_project::takeover`, reached from `Sync::admit` for a peer's
 * operation and from `Session::commit` for this producer's own. ▶ A check here
 * would be a **second, looser opinion** than the one that is enforced — and the
 * two would disagree the first time somebody edited one of them.
 *
 * ⛔ So the panel may show a stale grant for one frame after a revoke and it
 * costs nothing: the write was already refused by the time the pixel was wrong.
 *
 * # ⛔ A GRANT IS KEYED ON THE CHANNEL
 *
 * [`Grant.holder`] is a `PeerId` — the same id the roster, the cursors and the
 * handles are keyed by. ⚠ **There is no `AuthorId` anywhere on this side of the
 * seam**, and a grant keyed on one could not be issued from this panel at all
 * without inventing a second peer→author table beside the one Rust already
 * keeps. See `crates/wavelyne-project/src/takeover.rs`'s header.
 */

import { create } from 'zustand';

import type { Grant } from '../bindings/Grant';
import type { TrackId } from '../bindings/TrackId';
import { callBackendResult } from '../lib/backend';

/** ⛔ What the panel and the rails read. */
export interface TakeoverState {
  /**
   * ⚠ **Live grants only.** Rust keeps a revoked row so an in-flight write can
   * still land against its stamp; that row is session bookkeeping and is not
   * something to draw.
   */
  readonly grants: readonly Grant[];
}

export const useTakeover = create<TakeoverState>(() => ({ grants: [] }));

/*
 * ⛔⛔ **THERE IS NO `refused` SLOT HERE, AND THAT IS A DECISION.**
 *
 * ⚠ A producer editing a track they handed away sees
 * `SessionError::HandedOver` — *"you handed that track over — take it back to
 * edit it again"* — and it already reaches them: `arrangement.ts`'s `edit`
 * puts every refusal in `useArrangement.problem`, which is rendered as a
 * dismissable sentence beside the gesture.
 *
 * ▶ A second slot here would be a **second banner for the same refusal**, and
 * this project has the scar: `useProject.problem` and the mixer's were cleared
 * by different code and disagreed about whether an offer was still on screen.
 * ⛔ One refusal, one sentence, one owner.
 */

/**
 * ⛔ **Every command answers with the whole table**, so there is one way the
 * store is written and no path that updates it optimistically and then drifts.
 */
async function apply(command: string, args: Record<string, unknown>): Promise<void> {
  const answer = await callBackendResult<Grant[]>(command, args);
  if (answer.value === undefined) return;
  useTakeover.setState({ grants: answer.value });
}

/** ⛔ Hand `track` to the peer on `holder`'s channel. */
export async function give(track: TrackId, holder: string): Promise<void> {
  await apply('takeover_grant', { track, holder });
}

/**
 * ⛔ **Take it back.** ⚠ At the current Lamport stamp rather than instantly —
 * an operation the holder minted before they could have known is still theirs.
 */
export async function takeBack(track: TrackId): Promise<void> {
  await apply('takeover_revoke', { track });
}

/** ⚠ Read the table without changing it — on opening the panel, and on adopt. */
export async function refreshGrants(): Promise<void> {
  await apply('takeover_grants', {});
}

/**
 * ⛔⛔ **A PEER WHO HAS GONE HOLDS NOTHING — AND IS FORGOTTEN** — § F-02.
 *
 * ⚠ **Driven by the roster, because the roster is the only thing this product
 * has.** `onRoster` fires for a `bye`, for a dead channel and for three strikes;
 * there is no fourth door and no per-peer callback to forget to wire.
 *
 * # ⛔⛔ IT USED TO ASK THE GRANTS WHO HAD LEFT, AND THAT WAS THE BUG
 *
 * ▶ The departed list was built from `grants` — which is `Grants::live()`, so
 * **only holders of a live, unrevoked grant**. For everybody else, and that is
 * nearly everybody, `takeover_release` never ran and Rust's channel→author
 * binding kept their row for the life of the room.
 *
 * ⛔ **So a producer who reconnected was disconnected as a forger.** An
 * `AuthorId` is stable across launches; a `PeerId` is minted fresh every time.
 * A dropped connection means the same author arriving on a new channel — which
 * the binding correctly reads as *this author already speaks on another channel*
 * and refuses as `WrongAuthor`, a **strike**. Three edits later they are gone
 * again, permanently, for the rest of the host's session. ⚠ And a hostile peer
 * could arrange it: get somebody struck out once, and their return is
 * indistinguishable from an impersonation.
 *
 * ▶ **Now every departure is released**, whether or not they held anything.
 * `Session::release_peer` was always correct — it does both halves — and it was
 * simply not being called.
 */
export async function releaseTheDeparted(present: readonly string[]): Promise<void> {
  const here = new Set(present);
  const gone = [...seen].filter((peer) => !here.has(peer));
  // ⚠ The roster is what we remember for next time, whatever happens below.
  seen = here;
  for (const peer of gone) {
    await apply('takeover_release', { peer });
  }
}

/**
 * ⛔ **Who was in the room last time the roster changed.**
 *
 * ⚠ Module state rather than store state: it is not drawn, and putting it in the
 * store would invite a component to subscribe to a set that changes on every
 * join.
 */
let seen: ReadonlySet<string> = new Set();

/** ⛔ The room closed. Rust drops its table too — see `Session::set_sharing`. */
export function forgetGrants(): void {
  useTakeover.setState({ grants: [] });
  // ⚠ And the roster we were diffing against: the next room starts from nobody,
  // or its first `onRoster` would report the last room's members as departed.
  seen = new Set();
}

/** ⚠ Who holds this track right now, if anybody. For the track rail. */
export function holderOf(grants: readonly Grant[], track: TrackId): string | null {
  return grants.find((grant) => grant.track === track)?.holder ?? null;
}

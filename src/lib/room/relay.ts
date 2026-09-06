/**
 * ⛔⛔ **THE RELAY — TASK-102, and it is what makes a room bigger than two.**
 *
 * ▶ `build-prompts-guide.md` § F-07: *"Once two peers hold a data channel, that
 * channel relays signalling for peers three and four. A four-person room
 * therefore costs **one paste per joiner**, not six exchanges."*
 *
 * ## ⛔ The arithmetic, and what the claim actually is
 *
 * Four peers in a mesh is **six** pairwise links. Negotiating each by copy-paste
 * is six exchanges, which nobody would do. With a relay it is **three** — one
 * per joiner, each with the host — and the other three are negotiated over
 * channels that already exist. ▶ `room_relay.spec.ts` drives four peers and
 * counts both numbers.
 *
 * ## ⛔⛔ THE ROUTING RULES ARE NOT IN THIS FILE, AND THAT IS DELIBERATE
 *
 * ⚠ **Every inbound message goes to the sidecar and comes back with a verdict.**
 * The one-hop rule that stops a broadcast circulating for ever lives in
 * `crates/ronin-link/src/relay.rs`, where `the_relay_does_not_loop` watches it —
 * and it failed on its first run, which is exactly why it must not be
 * reimplemented here from the same reasoning that got it wrong.
 *
 * ▶ This project has fourteen recorded instances of a mechanism drifting from
 * the thing meant to be checking it. A second router in TypeScript would be the
 * fifteenth, and the copy without the gate in front of it is the one that ships.
 *
 * ## ⛔ What a peer is trusted with, which is nothing
 *
 * ⚠ **A relayed envelope may come from somebody this machine never agreed to
 * hear from** — the host forwards on their behalf. So every message is parsed in
 * the sidecar, and ⛔ **three malformed messages from one peer disconnects
 * them** (TASK-106's rule, enforced on the inbound path because that is where
 * inbound messages are).
 *
 * ## ⚠ Why this file knows nothing about `RTCPeerConnection`
 *
 * ⛔ **So that a four-peer room can be tested at all.** jsdom has no WebRTC, so
 * a mesh whose rules were tangled with `RTCPeerConnection` would have exactly
 * the coverage this project has been bitten by before: green unit tests over the
 * pieces and nothing over the seam. [`Transport`] is the seam, `peer.ts` is the
 * real one, and the spec drives a fake.
 */

import { callBackendResult } from '../backend';

import type { PeerId } from './peer';

/** ⛔ What one relayed envelope is for. ⚠ `relay.rs`'s `Kind`, and it agrees. */
export type RelayKind = 'hello' | 'offer' | 'answer' | 'bye' | 'roster' | 'chat' | 'cursor' | 'op';

/** ⛔ Three, and then they are gone. ▶ TASK-106: *"a peer is not trusted."* */
export const STRIKES_ALLOWED = 3;

/**
 * ⛔ **The address that means *everyone else in the room*.** ⚠ `relay.rs`'s
 * `EVERYONE`, and it must stay the same character.
 *
 * ⚠ **A constant rather than the type `PeerId | '*'`.** `PeerId` is a string
 * alias, so that union collapses to `string` and says nothing — it reads like a
 * constraint the compiler is enforcing and is not one. ▶ What actually enforces
 * it is `check_address` in the sidecar, which refuses anything that is neither
 * this nor sixteen hex characters.
 */
export const EVERYONE = '*';

/** One validated envelope, as the sidecar handed it back. */
export interface Envelope {
  readonly from: PeerId;
  /** ⚠ A peer id, or [`EVERYONE`]. */
  readonly to: PeerId;
  readonly kind: RelayKind;
  readonly body: string;
}

/** ⛔ What the sidecar said to do with it. ⚠ `relay.rs`'s `Route`, by name. */
export type Verdict = 'mine' | 'forward' | 'broadcast' | 'unknown' | 'forged';

/**
 * ⛔ **The most peers a room holds.** ▶ `prd.md` § 8.7: four producers.
 *
 * ⛔⛔ **It is a BOUND, not a preference.** A `roster` body is bounded only by
 * the relay's 256 KiB, which is about fifteen thousand peer ids — and every one
 * this machine did not already hold became an `RTCPeerConnection` that gathered
 * ICE and was never closed, because there is no channel to close and no `bye`
 * coming for a peer that does not exist. ▶ One envelope, fifteen thousand
 * connections and fifteen thousand STUN transactions. Found by the Phase 9
 * security review.
 */
export const MAX_PEERS = 4;

/**
 * ⛔ **How long an unanswered offer holds a peer's slot.**
 *
 * ⚠ Comfortably past `GATHER_TIMEOUT_MS` on the far side plus a relayed round
 * trip, so a slow-but-working answer is never thrown away — and short enough
 * that a pair which lost one exchange tries again in the same session.
 */
export const OFFER_TIMEOUT_MS = 30_000;

/**
 * ⛔ **The longest handle this will accept FROM a peer.**
 *
 * ⚠ **The same 40 characters `preferences.ts` bounds your own to**, and it has
 * to be checked on both sides: that one stops a hand-edited settings file, and
 * this one stops a stranger — a handle arrives inside a 256 KiB body and is
 * drawn in a roster row, a chat line and a cursor label, two of which have no
 * width guard.
 */
export const MAX_HANDLE_CHARS = 40;

/** A validated envelope and its routing decision. */
export interface Routed {
  readonly verdict: Verdict;
  /** ⚠ Whom to pass it to, and nobody else. */
  readonly onward: readonly PeerId[];
  readonly envelope: Envelope;
}

/** ⛔ Either the sidecar understood it, or it said why not. */
export type Read = { readonly routed: Routed } | { readonly refusal: string };

/**
 * ⛔ **Everything the relay needs that is not its own rules.**
 *
 * ⚠ Injected as one object rather than four callbacks, so a test's fake is a
 * single readable thing and a missing method is a type error.
 */
export interface Transport {
  /** ⛔ Validate and route, through the sidecar. Never in the page. */
  read(me: PeerId, via: PeerId, members: readonly PeerId[], raw: string): Promise<Read>;
  /** ⛔ Build an envelope, through the sidecar — see `Envelope::write`. */
  write(from: PeerId, to: PeerId, kind: RelayKind, body: string): Promise<string | null>;
  /** Put raw text on the channel to a peer this machine holds. */
  send(to: PeerId, raw: string): void;
  /** ⛔ Offer to a peer we have not met. Resolves with a **gathered** SDP. */
  offer(to: PeerId): Promise<string | null>;
  /** ⛔ Answer somebody's offer. Resolves with a **gathered** SDP. */
  answer(to: PeerId, offer: string): Promise<string | null>;
  /** Take the answer to an offer this machine made. */
  settle(to: PeerId, answer: string): Promise<boolean>;
  /** ⛔ Close a peer's connection and forget it. */
  drop(to: PeerId): void;
}

/** What the room looks like to whatever is drawing it. */
export interface RoomView {
  /** ⚠ Peer ids this machine holds a channel to. */
  readonly members: readonly PeerId[];
  /** ⛔ Handles are **user-typed and unverified** — TASK-105 never implies otherwise. */
  readonly handles: ReadonlyMap<PeerId, string>;
}

/** One line of chat — TASK-107. */
export interface ChatLine {
  readonly from: PeerId;
  readonly text: string;
  /** ⚠ For ordering on screen only. Never for anything that must be agreed. */
  readonly at: number;
}

/** What the room tells its owner about, as it happens. */
export interface RoomEvents {
  /** A peer arrived, left, or renamed itself. */
  readonly onRoster?: (view: RoomView) => void;
  /** ⛔ Text chat — TASK-107. */
  readonly onChat?: (line: ChatLine) => void;
  /**
   * ⛔ **A peer's pointer moved** — TASK-105's live cursors.
   *
   * ⚠ `x` and `y` are fractions of the timeline, never pixels — see
   * `relay.rs`'s `Kind::Cursor`. A cursor sent in pixels lands somewhere else on
   * every screen.
   */
  readonly onCursor?: (from: PeerId, x: number, y: number) => void;
  /**
   * ⛔⛔ **A PROJECT OPERATION FROM A PEER** — TASK-106.
   *
   * ⚠ **Handed over as the raw string it arrived as.** Nothing in the page reads
   * an operation: it goes straight to `sync_admit`, where
   * `ronin_project::sync` bounds it, orders it and decides whether anything
   * newer has already written to its targets. ▶ A page that peeked inside would
   * be a second parser for the most untrusted input that reaches the model.
   */
  /**
   * ⛔⛔ **IT ANSWERS, AND THAT IS WHAT MAKES IT A STRIKE.**
   *
   * ⚠ Resolve with a sentence when the operation was refused, or `null` when it
   * was taken. ▶ The first version returned `void`, so `SessionError::Sync` —
   * introduced expressly to be a strike — was counted by nobody: the envelope
   * layer and the operation layer were two disconnect regimes and only one was
   * wired. A peer could send unlimited rubbish through the `op` verb.
   */
  readonly onOperation?: (from: PeerId, raw: string) => Promise<string | null>;
  /** An operation arrived for TASK-106. ⚠ Carried as `chat`'s sibling, not as chat. */
  readonly onRefused?: (from: PeerId, why: string) => void;
}

/**
 * ⛔⛔ **ONE ROOM, AS SEEN FROM ONE MACHINE.**
 *
 * ⚠ **There is no "host" in this class and that is on purpose.** The peer who
 * minted the code is the one everybody's first link is *with*, and that is the
 * only asymmetry — it falls out of who holds whom, not out of a role anybody is
 * told about. ▶ A room whose host disconnects therefore keeps working for
 * everyone already in it, which is the whole point of a mesh.
 */
export class Room {
  /** ⚠ Peers this machine holds a direct channel to. */
  private readonly held: PeerId[] = [];

  private readonly handles = new Map<PeerId, string>();

  /** ⛔ Malformed messages per peer. Three, and they are dropped. */
  private readonly strikes = new Map<PeerId, number>();

  /**
   * ⚠ Peers an offer has already gone out to.
   *
   * ⛔ **Without this, two peers that learn of each other simultaneously each
   * offer to the other and end up with two half-open connections** — the
   * "glare" case. The lower id wins: see [`shouldOffer`].
   */
  private readonly offered = new Set<PeerId>();

  constructor(
    readonly me: PeerId,
    private readonly transport: Transport,
    private handle: string,
    private readonly events: RoomEvents = {},
  ) {}

  /** What is currently held. ⚠ Copied, so a caller cannot mutate the room. */
  view(): RoomView {
    return { members: [...this.held], handles: new Map(this.handles) };
  }

  /** ⚠ The handle this machine announces. User-typed and unverified. */
  setHandle(handle: string): void {
    this.handle = handle;
  }

  /**
   * ⛔⛔ **A DIRECT LINK CAME UP — the one thing a paste buys.**
   *
   * ▶ Everything after this is relayed. The new peer is greeted, and told who
   * else is here; TASK-102's *"one paste per joiner"* is that second half.
   *
   * Returns `false` when the room is full — see [`MAX_PEERS`].
   */
  async admit(peer: PeerId): Promise<boolean> {
    // ⛔⛔ **FOUR, AND THE PASTE PATH IS WHERE THIS WAS MISSING.**
    //
    // ⚠ `reach` capped the *relayed* path, and nothing capped a paste — so a
    // fifth person could be let in, and the only thing that noticed was the
    // colour assignment, which truncates at four. ▶ They were absent from the
    // roster, had no cursor and were labelled *Unnamed* in chat, while their
    // operations applied to the project like anybody else's.
    if (!this.held.includes(peer) && this.held.length >= MAX_PEERS - 1) return false;
    if (!this.held.includes(peer)) this.held.push(peer);
    this.offered.delete(peer);
    this.announce();
    await this.greet();
    // ⛔ **And the roster, which is what starts the relayed half.** ⚠ Sent even
    // when it is empty: a joiner that never hears one cannot tell "you are the
    // second person here" from "the roster is still coming".
    await this.sayTo(peer, 'roster', this.held.filter((id) => id !== peer).join('\n'));
    return true;
  }

  /**
   * ⛔⛔ **SAY WHO I AM, TO THE ROOM.** Sent whenever a link comes up — a paste
   * or a relayed one.
   *
   * ⛔ **A `hello` is a BROADCAST and cannot be addressed to one peer**;
   * `relay.rs` refuses that, and rightly — the first version of `admit` greeted
   * only the peer it had just admitted, and the room's existing members were
   * therefore never told a joiner had arrived. ▶ `reaches a full four-peer mesh`
   * failed on it: C and D were connected to the host and invisible to each other.
   *
   * ⚠ **Discovery runs in both directions and needs to.** The roster tells a
   * *joiner* who is already here; this tells everyone *already here* that a
   * joiner exists. Neither alone builds a mesh — the roster reaches only the new
   * peer, and a `hello` is missed by anybody who had not connected when it went
   * out.
   */
  private async greet(): Promise<void> {
    await this.say('hello', this.handle);
  }

  /**
   * ⛔ **Say who I am to ONE peer**, over a link that has just come up.
   *
   * ⚠ **The room does not need telling again.** Everyone else already heard the
   * broadcast; only the peer at the far end of this new link has not. ▶ Greeting
   * the whole room per link took a four-peer mesh from 39 messages to 73, which
   * is what `does not flood a four-peer room` is there to notice.
   */
  private async greetOne(peer: PeerId): Promise<void> {
    await this.sayTo(peer, 'hello', this.handle);
  }

  /** ⛔ Say something to one peer. */
  async sayTo(peer: PeerId, kind: RelayKind, body: string): Promise<void> {
    const wire = await this.transport.write(this.me, peer, kind, body);
    if (wire !== null) this.transport.send(peer, wire);
  }

  /**
   * ⛔ Say something to the room.
   *
   * ⚠ **Sent to every held peer individually**, because "broadcast" is an
   * addressing mode on the envelope, not something a data channel can do.
   */
  async say(kind: RelayKind, body: string): Promise<void> {
    const wire = await this.transport.write(this.me, EVERYONE, kind, body);
    if (wire === null) return;
    for (const peer of this.held) this.transport.send(peer, wire);
  }

  /**
   * ⛔⛔ **SOMETHING ARRIVED ON A CHANNEL.** The whole inbound path.
   *
   * `via` is the peer whose channel it came in on, which is **not** necessarily
   * who sent it — that is what relaying means, and it is what the one-hop rule
   * needs to know.
   */
  async receive(via: PeerId, raw: string): Promise<void> {
    const read = await this.transport.read(this.me, via, this.held, raw);
    if ('refusal' in read) {
      this.strike(via, read.refusal);
      return;
    }
    const { verdict, onward, envelope } = read.routed;

    // ⛔⛔ **SOMEBODY SPOKE IN ANOTHER PEER'S NAME.** ⚠ The strike is against
    // `via` — the peer that actually handed it over — and never against the id
    // on the envelope, because striking the claimed sender is precisely the
    // poisoning this check exists to stop: three forged operations carrying a
    // victim's id would otherwise have the victim dropped.
    if (verdict === 'forged') {
      this.strike(via, 'that message claims to come from somebody else');
      return;
    }

    // ⛔ **Passed on before it is acted on**, so a slow local reaction — opening
    // a connection takes seconds — does not hold up somebody else's signalling.
    if (verdict === 'forward' || verdict === 'broadcast') {
      for (const peer of onward) this.transport.send(peer, raw);
    }
    // ⛔ Addressed to somebody this machine does not hold. Dropped, never
    // flooded — see `Envelope::route`.
    if (verdict === 'unknown' || verdict === 'forward') return;

    await this.act(via, envelope);
  }

  /** ⛔ What each verb means. ⚠ Every arm is reachable; there is no default. */
  private async act(via: PeerId, envelope: Envelope): Promise<void> {
    switch (envelope.kind) {
      case 'hello':
        // ⛔⛔ **A RELAYED GREETING MAY INTRODUCE A STRANGER, NEVER RENAME A
        // PEER THIS MACHINE ALREADY HOLDS.**
        //
        // ⚠ `hello` has to stay relayable or discovery does not work — a joiner
        // is only connected to one peer, and everybody else learns of them
        // second-hand. ▶ But that is exactly what let any peer rewrite any other
        // peer's roster name: the handle of somebody we hold **directly** is a
        // thing only they may say, and they can, because we hold them.
        if (via === envelope.from || !this.held.includes(envelope.from)) {
          this.handles.set(envelope.from, envelope.body.slice(0, MAX_HANDLE_CHARS));
        }
        this.announce();
        // ⛔⛔ **AND THIS IS HALF OF HOW THE MESH FORMS.** A peer this machine
        // has heard of and does not hold is a peer to connect to — relayed
        // through whoever passed the greeting on. ⚠ [`shouldOffer`] decides
        // which of the two does the offering, without them talking.
        await this.reach(via, envelope.from);
        break;

      case 'roster':
        await this.meet(via, envelope.body);
        break;

      case 'offer':
        await this.takeOffer(via, envelope);
        break;

      case 'answer':
        if (await this.transport.settle(envelope.from, envelope.body)) {
          if (!this.held.includes(envelope.from)) this.held.push(envelope.from);
          this.offered.delete(envelope.from);
          this.announce();
          // ⚠ **Greeted over the new link**, because a peer met by relay never
          // heard the `hello` that went out before they arrived — so without
          // this the connection forms and the roster shows an unnamed member.
          await this.greetOne(envelope.from);
        }
        break;

      case 'bye':
        this.forget(envelope.from);
        break;

      case 'chat':
        this.events.onChat?.({ from: envelope.from, text: envelope.body, at: Date.now() });
        break;

      case 'op': {
        // ⛔ **The answer comes back to the same counter the envelope layer
        // uses**, so three refusals of any kind disconnects a peer — see
        // `onOperation`.
        const refused = await this.events.onOperation?.(envelope.from, envelope.body);
        if (typeof refused === 'string') this.strike(envelope.from, refused);
        break;
      }

      case 'cursor': {
        // ⚠ **Two finite numbers in 0..1, or nothing happens.** This body
        // came from a peer, and `Number('')` is 0 — so a malformed cursor
        // would silently park somebody's pointer in the top-left corner rather
        // than being ignored.
        const [rawX = '', rawY = ''] = envelope.body.split(',');
        const x = Number(rawX);
        const y = Number(rawY);
        if (rawX === '' || rawY === '' || !Number.isFinite(x) || !Number.isFinite(y)) break;
        if (x < 0 || x > 1 || y < 0 || y > 1) break;
        this.events.onCursor?.(envelope.from, x, y);
        break;
      }
    }
  }

  /**
   * ⛔⛔ **THE RELAYED HALF: OFFER TO EVERYONE ON THE ROSTER.**
   *
   * ⚠ **This is the whole of "one paste per joiner".** A roster arrives over the
   * one link a paste bought, and every name on it that this machine does not
   * already hold gets an offer — relayed through the peer that sent the roster.
   */
  private async meet(via: PeerId, body: string): Promise<void> {
    const names = body
      .split('\n')
      .map((id) => id.trim())
      .filter((id) => id !== '');

    for (const peer of names) await this.reach(via, peer);
  }

  /**
   * ⛔ **Open a link to a peer this machine knows of and does not hold**, with
   * the signalling relayed through `via`.
   *
   * ⚠ **One function for both discovery paths.** A roster and a `hello` learn of
   * a peer differently and need exactly the same thing done about it, and two
   * copies of "offer to them unless they should offer to me" is two places for
   * the glare rule to be subtly different.
   */
  private async reach(via: PeerId, peer: PeerId): Promise<void> {
    if (peer === this.me || this.held.includes(peer)) return;
    // ⛔⛔ **A ROOM IS FOUR PEOPLE.** See [`MAX_PEERS`]: without this a single
    // `roster` body could name fifteen thousand peers and every one became a
    // connection that gathered ICE and was never closed.
    if (this.held.length + this.offered.size >= MAX_PEERS) return;
    if (!this.shouldOffer(peer)) return;

    this.offered.add(peer);
    const sdp = await this.transport.offer(peer);
    if (sdp === null) {
      this.offered.delete(peer);
      return;
    }
    // ⛔⛔ **AN OFFER THAT IS NEVER ANSWERED MUST NOT BLOCK THE PAIR FOR EVER.**
    //
    // ⚠ `offered` was cleared only when an answer arrived, when the peer was
    // admitted, or when they were forgotten. ▶ So one timed-out gathering on the
    // *answering* side left the entry standing: `shouldOffer` refused for the
    // rest of the session, and the other peer never offers because `me < peer`
    // is one-sided. A permanent hole in the mesh with nothing on screen to say
    // so. ⚠ Clearing it lets the next `hello` or roster try again.
    setTimeout(() => {
      if (!this.held.includes(peer)) this.offered.delete(peer);
    }, OFFER_TIMEOUT_MS);
    // ⚠ **Addressed to the peer and sent down `via`'s channel** — that is what
    // relaying is, and why the envelope's `to` and the channel it travels on
    // are two different things.
    const wire = await this.transport.write(this.me, peer, 'offer', sdp);
    if (wire !== null) this.transport.send(via, wire);
  }

  /** ⛔ Somebody offered. Answer it, back the way it came. */
  private async takeOffer(via: PeerId, envelope: Envelope): Promise<void> {
    // ⚠ **Glare.** If this machine has already offered to them, one of the two
    // offers must lose or both sides end up half-connected. See [`shouldOffer`].
    if (this.offered.has(envelope.from) && this.me < envelope.from) return;

    const sdp = await this.transport.answer(envelope.from, envelope.body);
    if (sdp === null) return;
    const wire = await this.transport.write(this.me, envelope.from, 'answer', sdp);
    if (wire !== null) this.transport.send(via, wire);
    if (!this.held.includes(envelope.from)) this.held.push(envelope.from);
    this.offered.delete(envelope.from);
    this.announce();
    await this.greetOne(envelope.from);
  }

  /**
   * ⛔⛔ **WHO OFFERS, WHEN BOTH SIDES LEARN OF EACH OTHER AT ONCE.**
   *
   * ⚠ **The lower peer id offers; the higher waits.** Any total order would do —
   * what matters is that both sides compute the *same* answer without talking,
   * because talking is the thing they cannot yet do. ▶ Without it, C and D each
   * offer to the other on the same roster and each answers the other's offer,
   * which is two connections where the mesh wanted one.
   */
  private shouldOffer(peer: PeerId): boolean {
    return !this.offered.has(peer) && this.me < peer;
  }

  /** ⛔ A peer sent something that is not a message. Three, and they are gone. */
  private strike(peer: PeerId, why: string): void {
    const count = (this.strikes.get(peer) ?? 0) + 1;
    this.strikes.set(peer, count);
    this.events.onRefused?.(peer, why);
    if (count >= STRIKES_ALLOWED) this.forget(peer);
  }

  /** Close a peer out. ⚠ Idempotent: a `bye` and a dead channel both land here. */
  forget(peer: PeerId): void {
    const at = this.held.indexOf(peer);
    if (at >= 0) this.held.splice(at, 1);
    this.handles.delete(peer);
    this.strikes.delete(peer);
    this.offered.delete(peer);
    this.transport.drop(peer);
    this.announce();
  }

  /** ⛔ Leave, and say so, rather than going quiet. */
  async leave(): Promise<void> {
    await this.say('bye', '');
    for (const peer of [...this.held]) this.forget(peer);
  }

  private announce(): void {
    this.events.onRoster?.(this.view());
  }
}

/**
 * ⛔ **The real transport's two sidecar calls**, so `peer.ts` does not need to
 * know the relay's wire shape and this file does not need to know WebRTC's.
 */
export async function readThroughSidecar(
  me: PeerId,
  via: PeerId,
  members: readonly PeerId[],
  raw: string,
): Promise<Read> {
  const answer = await callBackendResult<string>('relay_read', {
    me,
    via,
    members: [...members],
    raw,
  });
  if (answer.error !== undefined) return { refusal: answer.error };
  return parseRouted(answer.value ?? '');
}

/** ⛔ Ask the sidecar to build one. ⚠ A refusal comes back rather than a throw. */
export async function writeThroughSidecar(
  from: PeerId,
  to: PeerId,
  kind: RelayKind,
  body: string,
): Promise<string | null> {
  const answer = await callBackendResult<string>('relay_make', { from, to, kind, body });
  // ⚠ **`null` rather than a refusal object.** The sidecar's sentence has
  // nowhere useful to go here: this is *our own* message being refused, so it is
  // a bug in this build rather than something to tell a producer or to hold
  // against a peer. ▶ The previous signature returned the whole `Read` union,
  // whose `{routed}` half this function could never produce, and every one of
  // the four call sites wrote `typeof wire === 'string'` to work around it.
  if (answer.error !== undefined || answer.value === undefined) return null;
  return answer.value;
}

/**
 * ⛔ **Split what the sidecar answered.**
 *
 * ⚠ **A split, not a parse.** These bytes have already been through
 * `relay::parse` — bounded, checked and rewritten in canonical form — so the
 * page is reading its own process's output, not a stranger's. ▶ That is the
 * difference between this being three `indexOf` calls and it being a second
 * hostile parser.
 */
export function parseRouted(said: string): Read {
  const firstBreak = said.indexOf('\n');
  const secondBreak = said.indexOf('\n', firstBreak + 1);
  if (firstBreak < 0 || secondBreak < 0) return { refusal: said };

  const verdict = said.slice(0, firstBreak) as Verdict;
  const onward = said
    .slice(firstBreak + 1, secondBreak)
    .split(',')
    .filter((id) => id !== '');
  const wire = said.slice(secondBreak + 1);

  // ⚠ `splitn(5)` in Rust; the same shape here, and the body is the rest.
  const parts: string[] = [];
  let at = 0;
  for (let field = 0; field < 4; field += 1) {
    const next = wire.indexOf('\n', at);
    if (next < 0) return { refusal: said };
    parts.push(wire.slice(at, next));
    at = next + 1;
  }
  return {
    routed: {
      verdict,
      onward,
      envelope: {
        from: parts[1] ?? '',
        to: parts[2] ?? '',
        kind: (parts[3] ?? '') as RelayKind,
        body: wire.slice(at),
      },
    },
  };
}

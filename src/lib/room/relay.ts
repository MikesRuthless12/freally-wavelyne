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
 * `crates/wavelyne-link/src/relay.rs`, where `the_relay_does_not_loop` watches it —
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

import { Assembly, readPiece, splitAtMost, writePieces } from './pieces';
import { callBackendResult } from '../backend';

import type { PeerId } from './peer';

/** ⛔ What one relayed envelope is for. ⚠ `relay.rs`'s `Kind`, and it agrees. */
export type RelayKind =
  | 'hello'
  | 'offer'
  | 'answer'
  | 'bye'
  | 'roster'
  | 'chat'
  | 'cursor'
  | 'op'
  /** ⛔ One piece of a project — TASK-106A. See `relay.rs`'s `Kind::Snapshot`. */
  | 'snapshot'
  /**
   * ⛔ **Which sample packs this peer holds, as digests** — TASK-106C.
   *
   * ⚠ Digests, never listings: two hashes per folder say *the same* or *not the
   * same* and disclose neither what is in it nor where it sits.
   */
  | 'packs'
  /**
   * ⛔⛔ **ONE PIECE OF A TAKE THE SENDER RECORDED** — TASK-106D.
   *
   * ⛔⛔ **THE ONE KIND THAT CARRIES AUDIO, AND THE ONLY ONE THAT EVER WILL.**
   * ▶ Owner, 2026-09-07: a room sends the reference to a sample and never the
   * sample — except a take the sending machine recorded itself, which is the one
   * thing a producer unambiguously owns. Everything that decides which those are
   * lives in Rust, in `Session::takes_to_send`.
   *
   * ⚠ Addressed and never relayed, like `snapshot`: the body asserts *"I
   * recorded this"*, so it must come from whoever says it.
   */
  | 'take'
  /**
   * ⛔⛔ **WHICH AUTHOR THE SENDER IS** — CRB5, RC review of 2026-09-24.
   *
   * ▶ A Kumite battle seats AUTHORS — it is project state every machine holds —
   * and the only way a channel's author was ever learned was its first
   * operation, so a producer who had joined and not yet edited could not be
   * given a turn. ⚠ Addressed and never relayed: it binds the channel it
   * arrives on in Rust (`Sync::introduce`), exactly as a first operation does.
   */
  | 'author';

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
 * ⚠ **The same number `preferences.ts` bounds your own to — it imports this
 * one** — and it has to be checked on both sides: that one stops a hand-edited
 * settings file, and this one stops a stranger — a handle arrives inside a
 * 256 KiB body and is drawn in a roster row, a chat line and a cursor label,
 * two of which have no width guard.
 */
export const MAX_HANDLE_CHARS = 40;

/**
 * ⛔ **How much of a project goes in one envelope** — TASK-106A.
 *
 * ⚠ Comfortably inside `relay.rs`'s 256 KiB `MAX_BODY_BYTES`, with room for the
 * three header lines the piece carries in front of it.
 */
export const SNAPSHOT_PIECE_CHARS = 200_000;

/**
 * ⛔⛔ **THE MOST OF SOMEBODY ELSE'S PROJECT THIS WILL HOLD.**
 *
 * ⚠ **Reassembly is the one place in this protocol that keeps state between
 * envelopes**, which makes it the one place a peer can make this machine
 * remember something. ▶ Sixty-four megabytes is far beyond any real arrangement
 * and is a hard ceiling rather than a hope: past it the transfer is abandoned
 * and the peer is struck.
 */
export const MAX_SNAPSHOT_CHARS = 64 * 1024 * 1024;

/** ⚠ Derived, so the two bounds cannot disagree. */
export const MAX_SNAPSHOT_PIECES = Math.ceil(MAX_SNAPSHOT_CHARS / SNAPSHOT_PIECE_CHARS);

/**
 * ⛔ **How much of a take goes in one envelope** — TASK-106D. ⚠ The same slice a
 * snapshot uses, and for the same reason: comfortably inside `relay.rs`'s 256
 * KiB `MAX_BODY_BYTES`, with room for the three header lines in front of it.
 */
export const TAKE_PIECE_CHARS = 200_000;

/**
 * ⛔ **The largest take a room carries, in bytes.**
 *
 * ⛔⛔ **`wavelyne_app::takewire::MAX_TAKE_BYTES` MIRRORS THIS EXACTLY**, the way
 * `MAX_BODY_BYTES` and `sync::MAX_MESSAGE_BYTES` mirror each other. ⚠ The page
 * cannot import a Rust constant and Rust cannot import this one, so the number
 * is written down twice on purpose — and `the_page_and_the_crate_agree_on_the_take_bound`
 * in `relay.test.ts` reads both files and requires them equal, because two
 * bounds that disagree means a take that the sender chunks and the receiver
 * refuses, with nothing on screen to say why.
 */
export const MAX_TAKE_BYTES = 32 * 1024 * 1024;

/**
 * ⚠ **Derived from the encoding, not chosen.** Base64 is four characters per
 * three bytes with the last group padded, so this is exactly what
 * `takewire::encode` produces for a take at the bound — a hand-picked number
 * would be either a ceiling the sender can exceed or one no take can reach.
 */
export const MAX_TAKE_CHARS = Math.ceil(MAX_TAKE_BYTES / 3) * 4;

/** ⚠ Derived, so the two bounds cannot disagree. */
export const MAX_TAKE_PIECES = Math.ceil(MAX_TAKE_CHARS / TAKE_PIECE_CHARS);

/**
 * ⛔⛔ **THE MOST TAKE AUDIO THIS MACHINE WILL TAKE IN FOR THE LIFE OF A ROOM.**
 *
 * ⛔⛔ **A PER-TRANSFER BOUND IS NOT ENOUGH, AND THAT IS THE WHOLE REASON THIS
 * EXISTS.** `MAX_TAKE_CHARS` bounds one take; a room holds four peers and a
 * session lasts hours. Four peers each sending takes at the ceiling, repeatedly,
 * is unbounded writing onto a producer's disk with every individual message
 * inside every existing bound — the same shape as the repeated-index growth the
 * snapshot half was found doing.
 *
 * ⚠ **Four takes at the ceiling**, which is about twelve minutes of stereo
 * 16-bit audio and far beyond a jam. ▶ It is a running total across every peer
 * and it is never reset while the room is open: a peer that leaves and rejoins
 * does not get a fresh allowance, because that is exactly what a peer trying to
 * exceed it would do.
 */
export const MAX_TAKES_CHARS_PER_ROOM = 4 * MAX_TAKE_CHARS;

/**
 * ⛔ **How many takes may be half-assembled at once** — CRS2, 2026-09-24.
 *
 * ⚠ Reassembly used to hold ONE take, and a piece of any other abandoned it —
 * so two takes whose pieces crossed were both lost, silently. It is keyed by
 * transfer now, and this bounds the keys the way [`MAX_TAKES_CHARS_PER_ROOM`]
 * bounds the characters: **four**, the same four takes the room ceiling is
 * sized from. ▶ A sender that is serialised per peer (see `state/room.ts`'s
 * `listen`) never has more than one in flight; past four is a strike.
 */
export const MAX_TAKES_IN_FLIGHT = 4;

/**
 * ⛔⛔ **WHAT BECAME OF A PROJECT OR A TAKE THIS MACHINE WAS HANDED** — CRS1,
 * 2026-09-24.
 *
 * ▶ **Three outcomes, and the third is nobody's fault.** `Admitted` has always
 * said so — *taken*, *refused* (the peer's doing, a strike) and *failed* (this
 * machine's own disk or model said no) — and the relay heard only two. So a
 * project that failed HERE came back as *taken*: the wait cleared, the host was
 * named as its owner and every held take replayed against a project that was
 * never replaced; and a take that failed here was counted as taken.
 *
 * - `null` — **taken**.
 * - a `string` — **refused**: the sentence, and a strike.
 * - `{ failed }` — **failed here**: never a strike, never counted as taken, and
 *   for a project, the wait is abandoned.
 */
export type Receipt = null | string | { readonly failed: string };

/** ⚠ Whether a receipt is *failed here* — see [`Receipt`]. */
function failedHere(receipt: Receipt | undefined): receipt is { readonly failed: string } {
  return typeof receipt === 'object' && receipt !== null;
}

/**
 * ⛔ **How many operations are held while a project is still arriving.**
 *
 * ⚠ A joiner cannot apply an operation before it has the arrangement that
 * operation names — every one would fail `NoSuchTarget`. ▶ So they are queued
 * and replayed in arrival order once the snapshot lands, which is a second or
 * two. Past this the oldest go: last-writer-wins settles the state on the next
 * write to the same target, and an unbounded queue would be worse.
 */
export const MAX_HELD_OPERATIONS = 500;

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
   * ⛔⛔ **THIS MACHINE'S SAMPLE PACK DIGESTS, TO SEND** — TASK-106C.
   *
   * ⚠ Answers `null` when there is nothing to say. The body is opaque here: the
   * relay carries it and the application decides what a digest means, the same
   * division `op` keeps.
   */
  readonly providePacks?: () => Promise<string | null>;
  /**
   * ⛔ **A peer said which packs they hold.** Answers a refusal sentence, or
   * `null`. ⚠ A refusal is a strike, like any other malformed body.
   */
  readonly onPacks?: (from: PeerId, body: string) => Promise<string | null>;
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
   * `wavelyne_project::sync` bounds it, orders it and decides whether anything
   * newer has already written to its targets. ▶ A page that peeked inside would
   * be a second parser for the most untrusted input that reaches the model.
   *
   * ⛔⛔ **IT ANSWERS, AND THAT IS WHAT MAKES IT A STRIKE.**
   *
   * ⚠ Resolve with a sentence when the operation was refused, or `null` when it
   * was taken. ▶ The first version returned `void`, so `SessionError::Sync` —
   * introduced expressly to be a strike — was counted by nobody: the envelope
   * layer and the operation layer were two disconnect regimes and only one was
   * wired. A peer could send unlimited rubbish through the `op` verb.
   */
  readonly onOperation?: (from: PeerId, raw: string) => Promise<string | null>;
  /**
   * ⛔⛔ **WHAT THIS MACHINE WOULD HAND A JOINER** — TASK-106A.
   *
   * ⚠ Returns the project as text, or `null` when this peer has nothing to give
   * — which is every peer except the one who minted the code. ▶ A joiner must
   * not send a snapshot back to the host: it would replace the host's song with
   * the empty template the joiner happened to have open.
   */
  readonly provideProject?: () => Promise<string | null>;
  /**
   * ⛔⛔ **A PROJECT ARRIVED FROM A PEER.** Resolve with a sentence to refuse it
   * — a strike, like a malformed operation — `null` when it was taken, or
   * `{ failed }` when THIS machine could not adopt it: no strike, and the wait
   * is abandoned. See [`Receipt`].
   */
  readonly onProject?: (from: PeerId, snapshot: string) => Promise<Receipt>;
  /**
   * ⛔⛔ **THE TAKES THIS MACHINE MAY HAND A JOINER** — TASK-106D.
   *
   * ⚠ **Two calls, not one, and deliberately.** This answers the *ids*; the
   * bytes come one at a time through [`provideTakeText`], because a single
   * answer carrying four takes at the ceiling would be a hundred and eighty
   * megabytes of base64 in one IPC reply.
   *
   * ⚠ Answers an empty list on a joiner, for the reason `provideProject`
   * answers `null`: the peer who minted the code is the one with the song.
   */
  readonly provideTakes?: () => Promise<readonly string[]>;
  /**
   * ⛔ **One take, as the text an envelope carries.** ⚠ `null` when this machine
   * will not send it after all — the containment check lives in Rust and is
   * re-asked on the read, so a take that moved out of the takes folder between
   * the listing and the read is refused here rather than sent.
   */
  readonly provideTakeText?: (id: string) => Promise<string | null>;
  /**
   * ⛔⛔ **A TAKE ARRIVED FROM A PEER.** Resolve with a sentence to refuse it — a
   * strike, like a malformed operation — or `null` when it was taken.
   *
   * ⚠ **The page never looks inside it.** The text goes straight to
   * `room_take_in`, where the id is parsed into a UUID, the bytes are decoded,
   * the file is written with `create_new` and the audio that landed is hashed
   * against what the project already records. ▶ A page that decoded it first
   * would be a second decoder for the most untrusted input in the product.
   *
   * ⚠ `{ failed }` when it failed HERE — already in the takes folder, a disk
   * that said no — which is never the peer's strike. See [`Receipt`].
   */
  readonly onTake?: (from: PeerId, id: string, text: string) => Promise<Receipt>;
  /**
   * ⛔ **This machine's own author id, to introduce itself with** — CRB5.
   * ⚠ `null` when there is none to give (no engine).
   */
  readonly provideAuthor?: () => Promise<string | null>;
  /**
   * ⛔⛔ **A PEER SAID WHICH AUTHOR THEY ARE** — CRB5. Resolve with a sentence
   * to refuse it — a strike: a channel that renamed itself, or claimed this
   * machine's author — or `null` when it was taken.
   */
  readonly onAuthor?: (from: PeerId, body: string) => Promise<string | null>;
  /**
   * ⚠ **A peer sent something this machine refused** — a strike, with the
   * sentence that says why. `STRIKES_ALLOWED` of them and the peer is forgotten.
   */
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

  /**
   * ⛔⛔ **A PROJECT BEING PUT BACK TOGETHER**, by the peer sending it.
   *
   * ⚠ **One at a time, per peer.** A second `id` from the same peer abandons the
   * first — a transfer that was interrupted is not one to keep half of.
   */
  private assembling: Assembly<PeerId> | null = null;

  /**
   * ⛔⛔ **OPERATIONS THAT ARRIVED BEFORE THE PROJECT DID.**
   *
   * ⚠ A joiner holds no arrangement until the snapshot lands, so an operation
   * naming a track would fail `NoSuchTarget` — and, before the seam learned to
   * tell whose fault that is, would have disconnected the sender on their third
   * edit. ▶ Held in arrival order and replayed once the project is adopted.
   */
  private readonly heldOps: { from: PeerId; raw: string }[] = [];

  /**
   * ⛔⛔ **A TAKE BEING PUT BACK TOGETHER** — TASK-106D. Same shape as
   * [`assembling`], including the counted `have`, because `new Array(n)` is
   * sparse and `.some()` skips holes — the defect that handed a project over
   * after its first envelope.
   *
   * ⚠ **The transfer id IS the audio source id**, unlike a snapshot's random
   * one. There is exactly one take per sample, so a second transfer for the same
   * sample is a retry and abandoning the first is right; and the id has to
   * travel anyway, so a separate random one would be a second thing to carry and
   * to get wrong.
   *
   * ⛔⛔ **KEYED BY TRANSFER, NOT ONE SLOT** — CRS2, 2026-09-24. A piece of any
   * other take used to abandon the one in flight, so two takes whose pieces
   * crossed were BOTH lost with nothing said. ⚠ Bounded by
   * [`MAX_TAKES_IN_FLIGHT`]; keyed by sender AND id, so one peer cannot finish
   * another's transfer.
   */
  private readonly takeAssemblies = new Map<string, Assembly<PeerId>>();

  /**
   * ⛔ **The peer whose project failed HERE**, so the takes that follow it are
   * dropped without a strike — CRS1. ⚠ They name samples in a project that never
   * landed, and the host sends them in good faith: striking each would drop the
   * host on its third take for a failure on this machine.
   */
  private projectFailedFrom: PeerId | null = null;

  /**
   * ⛔⛔ **TAKE PIECES THAT ARRIVED BEFORE THE PROJECT DID.**
   *
   * ⚠ **The `heldOps` problem again.** The sender chunks the project and then
   * the takes, and until CRS2 (2026-09-24) `state/room.ts` started each
   * `receive` without awaiting the last one — so a take piece could reach this
   * class while `room_adopt_snapshot` was still running, and the sample it named
   * was not in the project yet. ▶ `listen` now serialises each peer's messages;
   * this stays as the defence for any other caller of `receive`. Held in arrival
   * order and replayed once the project lands, exactly as operations are.
   *
   * ⚠ Bounded by [`takeChars`] rather than by a count of its own: what a peer
   * can make this machine hold is measured in characters, and one bound over
   * both the held and the assembled is one bound to keep right.
   */
  private readonly heldTakes: { from: PeerId; body: string }[] = [];

  /**
   * ⛔⛔ **HOW MUCH TAKE AUDIO THIS ROOM HAS PUT IN FRONT OF THIS MACHINE.**
   *
   * ⚠ **Running, across every peer, for the life of the room** — see
   * [`MAX_TAKES_CHARS_PER_ROOM`]. It is never reduced when a transfer completes
   * or when a peer leaves, because a bound that a peer can clear by leaving and
   * rejoining is not a bound.
   */
  private takeChars = 0;

  /**
   * ⛔⛔ **WHOSE PROJECT THIS MACHINE IS HOLDING.**
   *
   * ⚠ **`awaitingProject` says who owes us one; this says who already gave us
   * one**, and a take may only come from that peer. ▶ Without it, `snapshot`'s
   * whole finding comes back under a new verb: in a mesh every member holds a
   * direct channel to every other, so *"it came from the peer whose id is on
   * it"* is satisfied by anybody in the room, and any of them could write files
   * into this producer's takes folder.
   */
  private tookProjectFrom: PeerId | null = null;

  /**
   * ⛔ **Whether this machine is still waiting for a project.**
   *
   * ⚠ Set the moment a joiner is admitted by somebody who has one, and cleared
   * when it arrives or when the transfer is abandoned. While it is set, inbound
   * operations queue rather than apply.
   */
  private awaitingProject: PeerId | null = null;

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

    // ⛔⛔ **AND THE PROJECT ITSELF** — TASK-106A, and it is what makes every
    // operation after it mean the same thing on both machines.
    //
    // ⚠ **Only the peer that HAS one sends it.** `provideProject` answers `null`
    // on a joiner, because a joiner sending their own empty template back would
    // replace the host's song with it.
    await this.handOverProject(peer);

    // ⛔⛔ **AND THE TAKES THIS MACHINE RECORDED** — TASK-106D, owner's rule of
    // 2026-09-07: *recordings travel; bought samples do not*. ⚠ **After the
    // project, never before**: a take names a sample the far side does not hold
    // until the snapshot has landed.
    await this.handOverTakes(peer);

    // ⛔⛔ **AND WHO THIS MACHINE IS** — CRB5. ⚠ Both sides, and after the
    // project: nothing about it depends on the snapshot, but the far side
    // adopting one must not be the thing that forgets it — Rust keeps the
    // binding across an adopt either way.
    await this.sayAuthor(peer);

    // ⛔⛔ **AND WHICH SAMPLE PACKS THIS MACHINE HOLDS** — TASK-106C, so both
    // producers can see which of their own folders the other also owns.
    //
    // ⚠ **Sent by BOTH sides**, unlike the project: the question is symmetric,
    // and each of them draws the badge on their own library.
    await this.sayPacks(peer);
    return true;
  }

  /**
   * ⛔⛔ **SAY WHICH AUTHOR THIS MACHINE IS, TO ONE PEER** — CRB5.
   *
   * ⚠ Addressed to the peer at the far end of a link that has just come up,
   * the way [`sayPacks`] is: `author` is non-relayable, so each peer has to
   * hear it over its own channel with this machine.
   */
  private async sayAuthor(peer: PeerId): Promise<void> {
    const author = await this.events.provideAuthor?.();
    if (author === undefined || author === null || author === '') return;
    await this.sayTo(peer, 'author', author);
  }

  /**
   * ⛔ **Say which sample packs this machine holds** — TASK-106C.
   *
   * ⚠ Addressed to the peer that just arrived rather than broadcast, because
   * that is who has not heard it; the room's existing members already have.
   */
  private async sayPacks(peer: PeerId): Promise<void> {
    const packs = await this.events.providePacks?.();
    if (packs === undefined || packs === null || packs === '') return;
    await this.sayTo(peer, 'packs', packs);
  }

  /**
   * ⛔⛔ **CUT A PROJECT INTO PIECES AND SEND THEM.**
   *
   * ⚠ **A project does not fit in an envelope.** `MAX_BODY_BYTES` is sized for
   * the largest *gesture*; a real arrangement is megabytes. ▶ Each piece carries
   * an id, its index and the total, so a receiver can refuse a mixture of two
   * transfers rather than splicing them into one project that never existed.
   */
  private async handOverProject(peer: PeerId): Promise<void> {
    const project = await this.events.provideProject?.();
    if (project === undefined || project === null) return;

    // ⚠ Random, so two transfers from one peer cannot be taken for one.
    const id = Math.random().toString(36).slice(2, 10);
    for (const piece of writePieces(id, project, SNAPSHOT_PIECE_CHARS)) {
      await this.sayTo(peer, 'snapshot', piece);
    }
  }

  /**
   * ⛔⛔ **PUT A PROJECT BACK TOGETHER, AND REFUSE ANYTHING THAT IS NOT ONE.**
   *
   * ⚠ **This is the only state in the protocol that spans envelopes**, which
   * makes it the only place a peer can make this machine remember something —
   * so every bound is here, and every one of them is a strike.
   */
  private async takeProjectPiece(from: PeerId, body: string): Promise<void> {
    // ⛔⛔ **NOBODY GETS TO REPLACE YOUR SONG UNASKED** — found by the security
    // review, and it was the worst thing in this feature.
    //
    // ⛔⛔ **The only guard used to be on the SENDER**: `provideProject` answers
    // `null` unless this machine is hosting. That is client-side politeness, and
    // a hostile peer runs its own client. `Kind::Snapshot` being non-relayable
    // proves only that the envelope came directly from the peer whose id is on
    // it — and in a mesh every member holds a direct channel to every other
    // member, so any member satisfies it.
    //
    // ▶ The decision belongs on the receiving side: a project is taken only when
    // this machine **asked for one**, and only **from the peer whose code the
    // producer pasted**. A second is a strike, because the wait is cleared the
    // moment the first is adopted.
    //
    // ⚠ What it prevented: `adopt_snapshot` replaces the project wholesale and
    // rebuilds the undo history from the sender's log — an unsaved session gone
    // with no prompt, and `Ctrl+Z` unable to bring it back.
    if (this.awaitingProject === null || this.awaitingProject !== from) {
      this.strike(from, 'nobody here asked you for a project');
      return;
    }

    const piece = readPiece(body, MAX_SNAPSHOT_PIECES);
    if (piece === null) {
      this.strike(from, 'that piece of a project does not say where it goes');
      return;
    }

    // ⚠ A new id, or a different sender, abandons whatever was in flight: a
    // transfer that was interrupted is not one to keep half of.
    if (this.assembling === null || !this.assembling.continues(from, piece)) {
      this.assembling = new Assembly(from, piece, MAX_SNAPSHOT_CHARS);
    }
    const outcome = this.assembling.absorb(piece);
    if (outcome.refused !== null) {
      this.strike(
        from,
        outcome.refused === 'changedLength'
          ? 'that transfer changed its own length'
          : 'that project is larger than this room carries',
      );
      await this.abandonProject();
      return;
    }
    if (!outcome.done) return;

    this.assembling = null;
    const receipt = await this.events.onProject?.(from, outcome.text);
    // ⛔⛔ **FAILED HERE: THE WAIT GOES, AND NOBODY IS STRUCK** — CRS1. It used to
    // read as *taken*: the host was named as this project's owner and every held
    // take replayed against a project that was never replaced. ⚠ And the takes
    // the host sends after it are dropped quietly — see [`projectFailedFrom`].
    if (failedHere(receipt)) {
      this.projectFailedFrom = from;
      await this.abandonProject();
      return;
    }
    if (typeof receipt === 'string') {
      this.strike(from, receipt);
      // ⛔⛔ **A REFUSED PROJECT ABANDONS THE WAIT.** ▶ Found by review: this
      // returned with `awaitingProject` still set, and a wait that is never
      // cleared silently swallows every peer operation for the rest of the
      // session — no error, no clue, an arrangement that stops changing.
      await this.abandonProject();
      return;
    }
    // ⛔ The project is here, so everything that was waiting on it can land.
    this.awaitingProject = null;
    // ⛔⛔ **AND A TAKE MAY NOW COME FROM THIS PEER, AND ONLY THIS PEER** —
    // TASK-106D. See [`tookProjectFrom`].
    this.tookProjectFrom = from;
    if (this.projectFailedFrom === from) this.projectFailedFrom = null;
    await this.replayHeldOperations();
    await this.replayHeldTakes();
  }

  /**
   * ⛔⛔ **AND THE TAKES THIS MACHINE RECORDED** — TASK-106D.
   *
   * ⛔⛔ **AFTER THE PROJECT, ALWAYS.** A take names an audio source, and the
   * far side has no such source until the snapshot has landed — so a take sent
   * first is a take for a sample that does not exist yet. ▶ The ordering is
   * asserted by `sends every recorded take after the project, in pieces`, and
   * the receiver holds pieces that arrive early anyway — see [`heldTakes`].
   *
   * ⚠ **The bytes are read one take at a time**, so a producer with four long
   * takes never has all four in memory at once.
   */
  private async handOverTakes(peer: PeerId): Promise<void> {
    const ids = await this.events.provideTakes?.();
    if (ids === undefined) return;
    for (const id of ids) {
      const text = await this.events.provideTakeText?.(id);
      // ⚠ `null` is this machine changing its mind — the containment check is
      // re-asked on the read — and it must not stop the takes after it.
      if (text === undefined || text === null || text === '') continue;
      for (const piece of writePieces(id, text, TAKE_PIECE_CHARS)) {
        await this.sayTo(peer, 'take', piece);
      }
    }
  }

  /**
   * ⛔⛔ **PUT A TAKE BACK TOGETHER, AND REFUSE ANYTHING THAT IS NOT ONE.**
   *
   * ⛔⛔ **THIS IS THE ONLY PLACE IN THE PRODUCT WHERE A PEER'S BYTES BECOME A
   * FILE**, so every bound here is a strike and none is a best effort. The page
   * bounds the *transfer*; `Session::take_in` bounds what the bytes are allowed
   * to be.
   */
  private async takeTakePiece(from: PeerId, body: string): Promise<void> {
    // ⛔⛔ **ONLY FROM THE PEER WHOSE PROJECT THIS IS.** ⚠ A take names a sample
    // in the project this machine adopted; a take from anybody else is a peer
    // writing files into a producer's takes folder for a song they had no part
    // in. ▶ `Kind::Take` being non-relayable proves only that the envelope came
    // directly from the peer whose id is on it, and in a mesh that is everybody.
    if (this.tookProjectFrom === null || this.tookProjectFrom !== from) {
      // ⚠ Unless the project from that same peer is still on its way, in which
      // case this is early rather than wrong — see [`heldTakes`].
      if (this.awaitingProject === from) {
        this.takeChars += body.length;
        if (this.takeChars > MAX_TAKES_CHARS_PER_ROOM) {
          this.strike(from, 'that is more take audio than this room carries');
          return;
        }
        this.heldTakes.push({ from, body });
        return;
      }
      // ⛔ **The project from this peer failed HERE**, so its takes name samples
      // that never landed — dropped, never a strike: the host sent them in good
      // faith — CRS1, see [`projectFailedFrom`]. ⚠ Still counted against the
      // room's ceiling, so nothing about this path is unbounded.
      if (this.projectFailedFrom === from) {
        this.takeChars += body.length;
        if (this.takeChars > MAX_TAKES_CHARS_PER_ROOM) {
          this.strike(from, 'that is more take audio than this room carries');
        }
        return;
      }
      this.strike(from, 'nobody here took a project from you');
      return;
    }

    const piece = readPiece(body, MAX_TAKE_PIECES);
    if (piece === null) {
      this.strike(from, 'that piece of a take does not say where it goes');
      return;
    }

    // ⛔⛔ **THE ROOM'S RUNNING TOTAL, COUNTED BEFORE ANYTHING IS KEPT.** ⚠ A
    // per-transfer ceiling bounds one take; four peers sending takes for hours
    // is unbounded with every message inside every other bound.
    //
    // ⛔ **Counted here and never refunded**, which is why it is not inside
    // `Assembly`: the per-transfer total there DOES refund a replaced index, and
    // that refund is exactly what a peer sending one index for ever would be
    // relying on. Two totals, two rules, and the difference is the defence.
    this.takeChars += piece.body.length;
    if (this.takeChars > MAX_TAKES_CHARS_PER_ROOM) {
      this.strike(from, 'that is more take audio than this room carries');
      this.dropTakesFrom(from);
      return;
    }

    // ⛔⛔ **ITS OWN TRANSFER, NOT THE ONE SLOT** — CRS2. A piece of another take
    // no longer abandons this one. ⚠ The same sample again from the same peer is
    // a retry, and `continues` is what decides that — the count is its own
    // check, inside `absorb`.
    const key = `${from} ${piece.id}`;
    let assembly = this.takeAssemblies.get(key);
    if (assembly === undefined || !assembly.continues(from, piece)) {
      if (assembly === undefined && this.takeAssemblies.size >= MAX_TAKES_IN_FLIGHT) {
        this.strike(from, 'that is more takes at once than this room carries');
        return;
      }
      assembly = new Assembly(from, piece, MAX_TAKE_CHARS);
      this.takeAssemblies.set(key, assembly);
    }
    const outcome = assembly.absorb(piece);
    if (outcome.refused !== null) {
      this.strike(
        from,
        outcome.refused === 'changedLength'
          ? 'that take changed its own length'
          : 'that take is larger than this room carries',
      );
      this.takeAssemblies.delete(key);
      return;
    }
    if (!outcome.done) return;

    this.takeAssemblies.delete(key);
    const receipt = await this.events.onTake?.(from, piece.id, outcome.text);
    // ⚠ Only a REFUSAL is the peer's. A take that failed HERE — already in the
    // takes folder, a disk that said no — is nobody's strike — CRS1.
    if (typeof receipt === 'string') this.strike(from, receipt);
  }

  /** ⚠ Every half-assembled take from one peer goes — a ceiling, or a departure. */
  private dropTakesFrom(peer: PeerId): void {
    for (const [key, assembly] of this.takeAssemblies) {
      if (assembly.from === peer) this.takeAssemblies.delete(key);
    }
  }

  /** ⛔ Every take piece that arrived while the project was still on its way. */
  private async replayHeldTakes(): Promise<void> {
    const waiting = this.heldTakes.splice(0, this.heldTakes.length);
    for (const { from, body } of waiting) {
      // ⚠ Their length was counted when they were held; counting it again on
      // the replay would charge a peer twice for the same bytes.
      this.takeChars -= body.length;
      await this.takeTakePiece(from, body);
    }
  }

  /**
   * ⛔⛔ **GIVE UP ON A PROJECT, AND LET WHAT WAS WAITING THROUGH.**
   *
   * ⚠ **Every abandon path has to come here.** A half-transfer left in
   * `assembling` pins its pieces for the life of the session, and an
   * `awaitingProject` never cleared queues every later operation for ever.
   */
  private async abandonProject(): Promise<void> {
    this.assembling = null;
    this.awaitingProject = null;
    // ⛔⛔ **AND THE TAKES HELD FOR IT.** ⚠ They name samples in a project that
    // is not coming, so replaying them would be a refusal each and three strikes
    // for a peer whose only mistake was a transfer this machine gave up on.
    this.heldTakes.splice(0, this.heldTakes.length);
    // ▶ What was held was held for a project that is not coming. Replaying it
    // is honest: each operation is judged on its own, and one naming a track
    // this machine does not have is refused as it should be.
    await this.replayHeldOperations();
  }

  /** ⛔ Everything that arrived while the project was still on its way. */
  private async replayHeldOperations(): Promise<void> {
    const waiting = this.heldOps.splice(0, this.heldOps.length);
    for (const { from, raw } of waiting) {
      const refused = await this.events.onOperation?.(from, raw);
      if (typeof refused === 'string') this.strike(from, refused);
    }
  }

  /**
   * ⛔ **Say that a project is expected**, so operations queue rather than fail.
   *
   * ⚠ Called by the joiner's half the moment it pastes a code — before the link
   * has even opened — because an operation can arrive the instant it does.
   */
  expectProject(from: PeerId): void {
    this.awaitingProject = from;
    // ⚠ A fresh wait: whatever failed before is not what is coming now.
    if (this.projectFailedFrom === from) this.projectFailedFrom = null;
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
    // ⛔⛔ **AND WHO THIS MACHINE IS** — CRB5. The relayed half of the mesh is
    // most of the room, and a battle must be able to seat all of it.
    await this.sayAuthor(peer);
    // ⛔⛔ **AND THE PACK DIGESTS** — TASK-106C. ▶ Found by review: `sayPacks`
    // lived only in `admit`, which is the *pasted* path, so peers introduced by
    // the relay — the whole point of "one paste per joiner" — never compared
    // packs with anybody but the host.
    await this.sayPacks(peer);
  }

  /**
   * ⛔⛔ **THE SECOND ROUND OF PACK DIGESTS** — TASK-106C.
   *
   * ⚠ **Without it the badge can never say "the same".** The first round carries
   * cheap digests only; a verdict needs the byte-for-byte digest from *both*
   * sides, so a peer that has just computed its own sends them back.
   *
   * ▶ It terminates because a machine only answers prints that told it something
   * it did not already have.
   */
  async tellPacks(peer: PeerId, digests: string): Promise<void> {
    await this.sayTo(peer, 'packs', digests);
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

    // ⛔ **Never handed back to the peer that handed it over** (Gemini's review, S-16): it
    // could have sent it itself, so this machine is being used as a mirror. The sidecar answers
    // `forged` (`relay.rs`); the page refuses it too rather than trusting it never sees one.
    if (onward.includes(via)) {
      this.strike(via, 'that message was handed back to its sender');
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
        // ⛔ **From its own sender, on its own channel, or it is nothing** (Gemini's review,
        // S-16): a roster says whom its sender holds, and goes out only over its own link
        // (`sayTo`). The sidecar answers `forged` for a relayed one (`Kind::Roster` is not
        // relayable); this is the page saying the same thing.
        if (via !== envelope.from) {
          this.strike(via, 'that roster claims to come from somebody else');
          break;
        }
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

      case 'snapshot':
        await this.takeProjectPiece(envelope.from, envelope.body);
        break;

      case 'packs': {
        const refused = await this.events.onPacks?.(envelope.from, envelope.body);
        if (typeof refused === 'string') this.strike(envelope.from, refused);
        break;
      }

      case 'op': {
        // ⛔⛔ **HELD WHILE THE PROJECT IS STILL ARRIVING** — TASK-106A. A joiner
        // has no arrangement yet, so every operation would name a track that is
        // not there.
        if (this.awaitingProject !== null) {
          // ⚠ Bounded: the oldest go rather than the queue growing. See
          // `MAX_HELD_OPERATIONS`.
          if (this.heldOps.length >= MAX_HELD_OPERATIONS) this.heldOps.shift();
          this.heldOps.push({ from: envelope.from, raw: envelope.body });
          break;
        }
        // ⛔ **The answer comes back to the same counter the envelope layer
        // uses**, so three refusals of any kind disconnects a peer — see
        // `onOperation`.
        const refused = await this.events.onOperation?.(envelope.from, envelope.body);
        if (typeof refused === 'string') this.strike(envelope.from, refused);
        break;
      }

      case 'take':
        await this.takeTakePiece(envelope.from, envelope.body);
        break;

      case 'author': {
        // ⛔ **From its own sender, on its own channel, or it is nothing.** The
        // sidecar already answers `forged` for a relayed one (`Kind::Author` is
        // not relayable); this is the page saying the same thing rather than
        // trusting that it never sees one.
        if (via !== envelope.from) {
          this.strike(via, 'that introduction claims to come from somebody else');
          break;
        }
        const refused = await this.events.onAuthor?.(envelope.from, envelope.body);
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

      default: {
        // ⛔⛔ **A KIND ADDED TO `RelayKind` AND FORGOTTEN HERE IS A COMPILE
        // ERROR NOW.** ▶ This switch's own comment said *"every arm is
        // reachable; there is no default"*, which was true and was not a
        // guarantee: there is no `switch-exhaustiveness-check` in
        // `eslint.config.js`, so a new verb compiled fine and was handled by
        // nobody — a whole feature that sends and is never received, which is
        // this project's most-recorded defect wearing a protocol's clothes.
        // ⚠ The `never` binding is the TypeScript half of `relay.rs`'s exhaustive
        // `match`, and it costs nothing at runtime.
        const unreachable: never = envelope.kind;
        void unreachable;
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
    // connection that gathered ICE and was never closed. ⚠ `MAX_PEERS - 1`,
    // because this machine is one of the four — the count `admit` and
    // `takeOffer` use. `>= MAX_PEERS` let a full room offer to a fifth.
    if (this.held.length + this.offered.size >= MAX_PEERS - 1) return;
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
    // ⛔⛔ **AN OFFER CANNOT REPLACE A LINK THIS MACHINE ALREADY HOLDS** —
    // security review, 2026-09-24.
    //
    // ▶ The answer goes back down `via`'s channel, and the transport keys a link
    // by the id the ENVELOPE names. So a member relaying an offer that claims to
    // be somebody already held got answered, got the handshake, and replaced the
    // real link — after which it *was* that peer on this machine: its edits in
    // their name on the Split Sheet, inside the tracks handed to them, in their
    // colour in chat. ⚠ Nothing here renegotiates an existing link, so an offer
    // from a held peer has no honest reading. **The relayer is struck**, not the
    // peer it named — the same rule as a forged envelope.
    if (this.held.includes(envelope.from)) {
      this.strike(via, 'that offer claims to come from somebody already in this room');
      return;
    }
    // ⛔ **A ROOM IS FOUR PEOPLE**, on the answering side too — `admit` and
    // `reach` both refuse the fifth, and this was the one door without the rule.
    if (!this.offered.has(envelope.from) && this.held.length >= MAX_PEERS - 1) return;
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
    // ⛔⛔ **A PEER THAT LEAVES TAKES ITS HALF-TRANSFER WITH IT** — found by
    // review. 300 of 336 pieces of a 60 MB project stayed pinned for the life of
    // the session, and operations held from that peer were replayed later as
    // though it were still in the room.
    if (this.assembling?.from === peer) this.assembling = null;
    if (this.awaitingProject === peer) this.awaitingProject = null;
    // ⛔⛔ **AND THE TAKE HALF, FOR THE SAME REASON** — 300 of 336 pieces of a
    // project stayed pinned for the life of the session when this was missing on
    // the snapshot side. ⚠ `takeChars` is deliberately NOT reduced: a peer that
    // left and rejoined would otherwise get a fresh allowance, which is exactly
    // what a peer trying to exceed the room's ceiling would do.
    this.dropTakesFrom(peer);
    if (this.tookProjectFrom === peer) this.tookProjectFrom = null;
    if (this.projectFailedFrom === peer) this.projectFailedFrom = null;
    for (let at = this.heldTakes.length - 1; at >= 0; at -= 1) {
      if (this.heldTakes[at]?.from === peer) this.heldTakes.splice(at, 1);
    }
    for (let at = this.heldOps.length - 1; at >= 0; at -= 1) {
      if (this.heldOps[at]?.from === peer) this.heldOps.splice(at, 1);
    }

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
  const parts = splitAtMost(wire, 5);
  if (parts === null) return { refusal: said };
  return {
    routed: {
      verdict,
      onward,
      envelope: {
        from: parts[1] ?? '',
        to: parts[2] ?? '',
        kind: (parts[3] ?? '') as RelayKind,
        body: parts[4] ?? '',
      },
    },
  };
}

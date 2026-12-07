/**
 * ⛔⛔ **THE ROOM, AS THE PAGE HOLDS IT — TASK-101 through TASK-107.**
 *
 * ▶ `build-prompts-guide.md` § F-07: *"One producer copies a room code into
 * Discord. Everyone else pastes it in. **No account, no login, no signalling
 * server that can go down, nothing to keep running and nothing anybody can
 * switch off.** This is what makes collaboration free forever."*
 *
 * ## ⛔ What lives where
 *
 * | `lib/room/peer.ts` | `RTCPeerConnection`, ICE gathering, the codes |
 * | `lib/room/relay.ts` | ⛔ the mesh — who offers to whom, and when |
 * | `crates/wavelyne-link/src/relay.rs` | ⛔⛔ the routing rules and every parser |
 * | **this file** | the store a panel draws, and the connections nobody else owns |
 *
 * ## ⛔⛔ ONE CODE PER JOINER, AND THAT IS A DEVIATION WORTH READING
 *
 * ⚠ **§ F-07 says "One producer copies a room code into Discord. Everyone else
 * pastes it in", and this build cannot honour that sentence literally.** An SDP
 * offer is single-use: it carries one ICE ufrag, one password and one DTLS
 * fingerprint, all belonging to one `RTCPeerConnection`. Two people answering
 * the same offer is not something WebRTC has a meaning for, and the second
 * answer is refused by the browser rather than by us.
 *
 * ▶ **So the host mints a fresh code for each joiner**, and [`makeRoomCode`] is
 * called again after each one is admitted — the panel keeps a ready code on
 * screen, so the producer's experience is *"copy this to the next person"*
 * rather than *"go and make another"*.
 *
 * ⛔ **What is NOT compromised is the number that matters.** § F-07's measurable
 * claim is *"one paste per joiner, not six exchanges"*, and that holds exactly:
 * a four-person room costs three exchanges, because peers three and four reach
 * each other over the relay and never paste anything at each other. ▶ The
 * alternative — bundling three pre-gathered offers into one code — was
 * considered and rejected here: it triples the length of a string somebody has
 * to paste into Discord, and *"a code nobody will paste is a feature nobody will
 * use"* is one of this feature's own gates. **It is the owner's call to reverse
 * this, and it is reversible: nothing outside this file knows how many offers a
 * code carries.**
 */

import { create } from 'zustand';

import type { Admitted } from '../bindings/Admitted';
import type { Introduced } from '../bindings/Introduced';
import type { PackAnswer } from '../bindings/PackAnswer';
import type { PackBadge } from '../bindings/PackBadge';
import type { Print as PackPrint } from '../bindings/Print';
import type { Wanted } from '../bindings/Wanted';
import type { SeamState } from '../bindings/SeamState';
import { callBackendResult } from '../lib/backend';

import {
  STUN_SERVERS,
  answerFor,
  codeFor,
  contactedIn,
  effectiveStun,
  newPeerId,
  offerTo,
  readCode,
  settle,
  watchLink,
} from '../lib/room/peer';
import type {
  Half,
  IceConfig,
  LinkState,
  MediaSlot,
  PeerId,
  PeerMedia,
  PeerProblem,
  RoomMedia,
} from '../lib/room/peer';
import { Room, readThroughSidecar, writeThroughSidecar } from '../lib/room/relay';
import type { ChatLine, Receipt, RelayKind, RoomView, Transport } from '../lib/room/relay';
import type { PeerColour } from '../lib/room/cursor';
import { diagnose } from '../lib/room/diagnose';
import type { Diagnosis } from '../lib/room/diagnose';
import { CURSOR_STALE_MS } from '../lib/room/cursor';
import { usePreferences } from './preferences';
import { closeCapture, placeLocal } from './capture';
import { forgetBattle } from './kumite';
import { forgetGrants, releaseTheDeparted } from './takeover';

export { STUN_SERVERS };

/** Where making or taking a code has got to. */
export type RoomPhase =
  /** Nothing has been asked for. */
  | 'idle'
  /**
   * ⛔ **Gathering.** The producer is told this and told why — § F-07's *"the UI
   * says 'preparing your code…' and why"*.
   */
  | 'preparing'
  /** A code exists and may be copied. */
  | 'ready'
  /** ⛔ A specific diagnosis, never a spinner. */
  | 'failed';

/**
 * ⛔⛔ **WHY A CODE COULD NOT BE MADE — AS A UNION, NOT A STRING.**
 *
 * ⚠ **This was one `problem: string` holding either a locale key or a
 * sentence**, told apart by whether it started with `room.problem.`. That is a
 * type doing two jobs, and it defeated the locale gate: nothing built a key by
 * template, so the gate could not see that these needed translating.
 */
export type RoomProblem = PeerProblem;

/**
 * ⛔ **Where a peer's pointer is, and when it was last there.**
 *
 * ⚠ **`at` lives here rather than in the component**, because the store is what
 * learns the fact. `PeerCursors` used to keep a parallel `Map` of last-seen
 * times, mutate it during render, and rewrite it from an effect — three
 * mechanisms kept in step with this one to answer a question this one already
 * knew the answer to.
 */
export interface PeerCursorAt {
  /** ⚠ A fraction of the **sender's visible** timeline width. See `cursors`. */
  readonly x: number;
  /** ⚠ A fraction of the **sender's visible** timeline height. */
  readonly y: number;
  /** ⛔ When it arrived, so a peer who stopped moving can be forgotten. */
  readonly at: number;
}

/** One entry in what this machine can see of the room — TASK-105. */
export interface Member {
  readonly id: PeerId;
  /** ⛔ **User-typed and unverified.** The roster never implies otherwise. */
  readonly handle: string;
  /**
   * ⛔ **1–4, and the same number in every surface** — TASK-105's rule: cursor,
   * camera ring, chat, Split Sheet row, Kumite indicator all read `--peer-N`.
   */
  readonly colour: PeerColour;
  /**
   * ⛔⛔ **WHAT THEIR LINK IS DOING** — Open, Wobbling or Down.
   *
   * ▶ **The room's dead-peer reporting**, and the owner's instruction was
   * explicit: *build the reporting, not a re-dial*. Nothing in `src/` watched
   * any ICE state until this existed, so a producer whose collaborator's network
   * died went on seeing them here — with a cursor frozen mid-timeline — for the
   * rest of the session.
   *
   * ⚠ **This machine's own row is always `open`.** There is no connection to
   * itself to have a state, and drawing one would be a claim about nothing.
   */
  readonly link: LinkState;
}

interface RoomState {
  readonly phase: RoomPhase;
  /** ⛔ **Never set before gathering completes** — § F-07's first prohibition. */
  readonly code: string | null;
  /** ⛔ **Which of this build's own failures happened**, or `null`. */
  readonly problem: RoomProblem | null;
  /**
   * ⛔ **A sentence the SIDECAR sent back**, kept apart from [`problem`].
   *
   * ⚠ **Two fields because they are two things.** One is a failure this file
   * enumerated and translated; the other is prose from another process, which
   * cannot be translated here and must not be mistaken for a key.
   */
  readonly refusal: string | null;
  /**
   * ⛔⛔ **WHICH STUN SERVERS WERE ACTUALLY REACHED.**
   *
   * ⚠ **Reached, not offered.** The settings say what was *tried*; this is what
   * answered, read off the candidates that came back — the only honest answer to
   * *"did this product talk to anybody?"*
   */
  readonly contacted: readonly string[];
  /** ⚠ Whether a `relay` candidate came back — i.e. the producer's own TURN worked. */
  readonly relayed: boolean;
  /** ⛔ The joiner's half: the answer code to send back, once one exists. */
  readonly answerCode: string | null;
  /** ⚠ Whether this machine minted the code everybody else pasted. */
  readonly hosting: boolean;
  /**
   * ⛔⛔ **A PROJECT IS ON ITS WAY FROM THE HOST** — TASK-106A.
   *
   * ⚠ **The panel says so**, because a joiner whose arrangement is about to be
   * replaced should not be told they are connected and then watch their window
   * change under them with no explanation.
   */
  readonly waitingForProject: boolean;
  /**
   * ⛔⛔ **WHAT THE ARRIVED PROJECT NEEDS AND THIS MACHINE HAS NOT GOT** —
   * TASK-106B.
   *
   * ⚠ A room sends the reference to a sample and never the sample. A producer
   * who does not own the pack must be **told which sounds and what they are**,
   * or silent clips read as a broken app rather than as the licence boundary
   * they are.
   */
  readonly wanted: readonly Wanted[];
  /**
   * ⛔⛔ **WHICH OF THIS MACHINE'S SAMPLE PACKS THE ROOM ALSO HAS** — TASK-106C.
   *
   * ▶ Owner: *"put a symbol next to the sample packs that both of them own that
   * are the same"*. ⚠ One row per folder this producer has added; the browser
   * draws the mark beside each.
   */
  readonly packs: readonly PackBadge[];
  /**
   * ⛔⛔ **HOW MANY OF THE HOST'S TAKES HAVE LANDED, AND HOW MANY ARE COMING** —
   * TASK-106D.
   *
   * ⚠ **Without this the feature is invisible and reads as a bug.** A clip that
   * was silent starts playing a few seconds after a producer joined, with
   * nothing on screen to say why — and, worse, the `Needed` panel is the only
   * thing talking about missing audio, so the obvious reading is that the
   * licence boundary is broken. ▶ A take is not something to go and buy, and
   * this is where it is accounted for instead.
   */
  readonly takesExpected: number;
  /** ⚠ How many of [`takesExpected`] have been written and linked. */
  readonly takesTaken: number;
  /**
   * ⛔ **A pasted answer was taken**, so the panel may clear its box.
   *
   * ⚠ **A signal rather than the panel guessing.** The box must survive a
   * refusal — that is the whole point — so only the one path that succeeded can
   * say when it is safe to empty it.
   */
  readonly answerTaken: boolean;
  /** ⛔ Who is here — TASK-105. */
  readonly members: readonly Member[];
  /** ⛔ Chat for this session — TASK-107. */
  readonly chat: readonly ChatLine[];
  /**
   * ⛔ **Where everybody else's pointer is** — TASK-105's live cursors.
   *
   * ⚠ **A fraction of the sender's VISIBLE timeline, and that is a weaker claim
   * than this used to make.** It said *"a position in the arrangement"*, which
   * would survive different zooms — and it does not: zoom and scroll are
   * per-machine state, so a peer zoomed in on bar 33 pointing at the middle of
   * their view draws at the middle of yours, wherever that is.
   *
   * ⛔ **It is presence, not pointing.** Good enough to see somebody is working
   * and roughly where; not good enough to say *"this clip here"*. ▶ Sending the
   * tick and the track instead would make the stronger claim true, and is
   * recorded in the roadmap rather than pretended.
   */
  readonly cursors: ReadonlyMap<PeerId, PeerCursorAt>;
  /**
   * ⛔⛔ **WHAT EACH PEER IS SENDING, BY SLOT** — TASK-109A.
   *
   * ▶ Filled by the one `track` listener in [`listen`]. ⚠ A peer appears here
   * the moment their connection forms, with all three slots `null`, because the
   * transceivers are declared in the very first offer whether or not anything
   * will ever be sent on them — see `RoomMedia`.
   *
   * ⛔ **`null` means *not sending*, not *not connected*.** The far side turning
   * a camera off calls `replaceTrack(null)`, which **mutes** the track rather
   * than ending it, so the listener follows `mute`/`unmute` and writes `null`
   * here. A consumer that watched `track.readyState` would show a frozen last
   * frame for ever.
   */
  readonly media: ReadonlyMap<PeerId, PeerMedia>;
  /** ⛔ FR-C09: what went wrong, named — never a spinner. TASK-104. */
  readonly diagnosis: Diagnosis | null;
  /** This machine's own id, once a room exists. */
  readonly me: PeerId | null;
  /**
   * ⛔⛔ **THIS MACHINE'S AUTHOR ID** — CRB5, CRB13, RC review of 2026-09-24.
   *
   * ▶ The log is keyed by author and the roster by channel, and the page never
   * knew which author was its own — so the Split Sheet printed this producer's
   * own row as a hex id, and a battle's seats could not say "you". ⚠ A random
   * id from this machine's data directory, not an account.
   */
  readonly myAuthor: string | null;
  /**
   * ⛔⛔ **WHICH CHANNEL EACH AUTHOR SPEAKS ON, AS INTRODUCED** — CRB5.
   *
   * ⚠ Filled only by an introduction Rust ACCEPTED (`sync_introduce`), which
   * binds the channel exactly as a first operation would — so a name drawn from
   * it is the same claim the Split Sheet already makes: unverified, but never
   * somebody else's. For LABELS only; nothing is decided by it.
   */
  readonly authors: ReadonlyMap<string, PeerId>;
}

/**
 * ⛔⛔ **EVERYTHING ABOUT *THIS ATTEMPT AT A ROOM*, AS ONE VALUE.**
 *
 * ▶ **`resetRoom` used to enumerate a hand-picked subset of these**, and the bug
 * it kept getting was *somebody forgot a field*: `waitingForProject` left a
 * *"receiving the project"* warning over an idle panel, `answerTaken` left the
 * paste box holding a joiner's stale text. ⚠ Both were fixed by adding one more
 * name to a list — and three more were still stranded: `wanted`, `takesExpected`
 * and `takesTaken` render at the **top level** of the panel with no phase guard,
 * so a joiner who adopted a project, lost the room and pressed *Try again* saw
 * *"this project needs these samples"* and *"N takes arriving"* for a room that
 * no longer existed.
 *
 * ⛔ **So the question is asked once, here, at the declaration.** A new field has
 * to go in this half or the next; there is no third place, and no reset to
 * forget it in.
 */
const EMPTY_ATTEMPT = {
  phase: 'idle',
  code: null,
  problem: null,
  refusal: null,
  contacted: [],
  relayed: false,
  answerCode: null,
  hosting: false,
  waitingForProject: false,
  wanted: [],
  packs: [],
  takesExpected: 0,
  takesTaken: 0,
  answerTaken: false,
  diagnosis: null,
} as const satisfies Partial<RoomState>;

/**
 * ⛔ **Everything about the ROOM, which `resetRoom` deliberately keeps.**
 *
 * ⚠ *Try again* tidies a half-made attempt; it does not tear a live room down.
 * ▶ Dropping the roster here would silently evict a producer from a session they
 * are still in — which is why `resetRoom` and `leaveRoom` are two functions.
 */
const EMPTY_ROOM = {
  members: [],
  chat: [],
  me: null,
  myAuthor: null,
  authors: new Map(),
  cursors: new Map(),
  media: new Map(),
} satisfies Partial<RoomState>;

const EMPTY: RoomState = { ...EMPTY_ATTEMPT, ...EMPTY_ROOM };

export const useRoom = create<RoomState>(() => EMPTY);

/**
 * ⛔ **The live connections.**
 *
 * ⚠ **Module state, not store state, and the distinction matters.** An
 * `RTCPeerConnection` is not serialisable, is not comparable, and re-rendering
 * on it would redraw the panel on every ICE state change. The store holds what
 * a panel draws; this holds what has to be closed.
 */
interface Session {
  readonly me: PeerId;
  readonly room: Room;
  /** ⚠ Peer id → the connection and channel to them. */
  readonly halves: Map<PeerId, Half>;
  /**
   * ⛔ **Offers this machine has made and not yet had answered**, by peer.
   *
   * ⚠ Kept apart from [`halves`] because a pending offer has a connection and no
   * agreed peer at the other end — putting it in `halves` would make the roster
   * show somebody who has not arrived.
   */
  readonly pending: Map<PeerId, Half>;
  /**
   * ⛔ **The offer waiting for a pasted answer code** — the host's own half.
   *
   * ⚠ Just the half: who will answer it is not known until their code arrives,
   * and it arrives *in* that code.
   */
  outstanding: Half | null;
}

let session: Session | null = null;

/**
 * ⛔ Gemini's review (2026-12-01), B-18: **how many times the room has been left**, so a setup
 * that was waiting (on the network or the sidecar) when the producer left can tell, and give up
 * rather than bring the left room back as `ready` with a connection nothing can reach.
 */
let left = 0;

/** Whether the room was left since `since`; the connection a setup made is closed if so. */
function leftSince(since: number, connection?: RTCPeerConnection): boolean {
  if (left === since) return false;
  connection?.close();
  return true;
}

/**
 * ⛔ **Timers waiting for a channel to open.** ⚠ Held so `leaveRoom` can clear
 * them — see there for what one firing after a room closed looks like.
 */
const connecting = new Set<ReturnType<typeof setTimeout>>();

/** ⚠ What the room is currently allowed to contact. See `CollaborationSettings`. */
function ice(): IceConfig {
  const chosen = usePreferences.getState().collaboration;
  return { stun: effectiveStun(chosen), turn: chosen.turn };
}

/** ⚠ The handle this machine announces, or its own short id if none was typed. */
function handle(me: PeerId): string {
  const typed = usePreferences.getState().collaboration.handle.trim();
  return typed === '' ? me.slice(0, 4) : typed;
}

/**
 * ⛔ **Colours are assigned by ARRIVAL ORDER and never reused while somebody
 * holds one** — TASK-105.
 *
 * ⚠ **Four, because `--peer-1..4` is four.** A fifth peer is not something this
 * phase builds (§ 8.7's room is four), and giving them a fifth colour that no
 * token defines would draw them in whatever the browser makes of `var()` with
 * no fallback — which is nothing at all.
 */
function withColours(view: RoomView, me: PeerId): Member[] {
  const ids = [me, ...view.members.filter((id) => id !== me)];
  return ids.slice(0, 4).map((id, index) => ({
    id,
    handle: id === me ? handle(me) : (view.handles.get(id) ?? ''),
    colour: (index + 1) as PeerColour,
    // ⚠ **`open` for this machine and for a peer nothing has reported yet.**
    // A peer reaches the roster only once their channel opens — see `hold` —
    // so "no report" means "it opened and has not changed since", which is
    // exactly `open`. ⛔ A `wobbling` default would make every healthy room
    // announce a problem it does not have.
    link: id === me ? 'open' : (links.get(id) ?? 'open'),
  }));
}

/**
 * ⛔ **What each peer's link is doing**, by peer.
 *
 * ⚠ **Module state, like `session`, and for the same reason the connections
 * are**: this is written from an event handler at whatever rate the network
 * moves, and `publish` is what turns it into something a panel redraws on.
 */
const links = new Map<PeerId, LinkState>();

/**
 * ⛔ **The tail of each peer's inbound chain** — CRS2, see `listen`. ⚠ An entry
 * lives only while something from that peer is still being handled.
 */
const inbound = new Map<PeerId, Promise<void>>();

/** ⚠ The links `listen` has already wired, so a second call is a no-op. */
const listened = new WeakSet<Half>();

/** ⚠ Pushes the room's view into the store, which is the only thing that redraws. */
function publish(): void {
  if (session === null) return;
  useRoom.setState({ members: withColours(session.room.view(), session.me) });
}

/**
 * ⛔⛔ **THE REAL TRANSPORT.** Everything `relay.ts` is not allowed to know.
 *
 * ⚠ **`offer` and `answer` keep the connection in `pending`**, because the relay
 * hands back only an SDP — the object it belongs to has to be findable when the
 * reply arrives, and there is exactly one place that can hold it.
 */
function transportFor(halves: Map<PeerId, Half>, pending: Map<PeerId, Half>): Transport {
  // ⚠ Messages written before a channel opened, by peer. See `send`.
  const queued = new Map<PeerId, string[]>();
  return {
    read: (self, via, members, raw) => readThroughSidecar(self, via, members, raw),
    write: (from, to, kind, body) => writeThroughSidecar(from, to, kind, body),

    send: (to, raw) => {
      const half = halves.get(to);
      if (half === undefined) return;
      if (half.channel.readyState === 'open') {
        half.channel.send(raw);
        return;
      }
      // ⛔⛔ **A CHANNEL THAT IS NOT OPEN YET QUEUES, IT DOES NOT DROP.**
      //
      // ⚠ **Dropping is what it used to do, and it lost every greeting on a
      // relay-formed link.** `takeOffer` and the `answer` arm add the peer and
      // greet them in the same breath — and a channel cannot possibly be open
      // at that instant, because the answer has not even been delivered yet. ▶ So
      // peers introduced by the relay never learned each other's names: a
      // four-person room showed two of its members as `0000` for ever, and the
      // fake transport in `relay.test.ts` had no `readyState` so the test that
      // covers exactly this was green.
      //
      // ⚠ **`closing`/`closed` still drop**, because there is nothing to wait
      // for — a peer that went away is discovered by the channel's own `close`.
      if (half.channel.readyState !== 'connecting') return;
      queued.set(to, [...(queued.get(to) ?? []), raw]);
    },

    offer: async (to) => {
      const made = await offerTo(ice());
      if ('problem' in made) return null;
      flushWhenOpen(to, made.half, queued);
      // ⚠ Listened to but **not** in `halves`: an offer with no answer yet is
      // not a member, and putting it there would show somebody in the roster
      // who has not arrived.
      listen(to, made.half);
      pending.set(to, made.half);
      return made.half.sdp;
    },

    answer: async (to, offer) => {
      // ⛔⛔ **NEVER ANSWER FOR A PEER WHO ALREADY HAS A LINK** — security
      // review, 2026-09-24. ▶ `hold` below would REPLACE it, and whoever is on
      // the new connection would then be that peer on this machine. `Room`
      // refuses this first; this is the transport refusing it again, before an
      // answer exists to be sent anywhere.
      if (session?.halves.has(to) === true) return null;
      const made = await answerFor(offer, ice());
      if ('problem' in made) return null;
      hold(to, made.half);
      flushWhenOpen(to, made.half, queued);
      return made.half.sdp;
    },

    settle: async (to, answer) => {
      const half = pending.get(to);
      if (half === undefined) return false;
      if (!(await settle(half.connection, answer))) return false;
      pending.delete(to);
      // ⛔⛔ **THROUGH `hold`, NOT `halves.set`.** ▶ `hold` is documented as the
      // only writer of `halves` precisely so that everything a live link needs
      // happens in one place — and since the cleanup pass that includes
      // `placeLocal`, the send direction. ⚠ Writing the map directly here meant
      // a relay-formed link this machine OFFERED never got the local tracks: a
      // third peer joined and never heard or saw the offerer, permanently,
      // because there is no renegotiation path to recover it.
      hold(to, half);
      return true;
    },

    drop: (to) => {
      halves.get(to)?.connection.close();
      halves.delete(to);
      pending.get(to)?.connection.close();
      pending.delete(to);
      queued.delete(to);
    },
  };
}

/**
 * ⛔⛔ **THE ONLY WAY A LINK IS LISTENED TO.**
 *
 * ⛔⛔ **THE FIRST DRAFT CALLED THIS FROM THE RELAY'S TWO PATHS AND NOWHERE
 * ELSE — SO EVERY LINK ESTABLISHED BY A PASTE WAS DEAF.** ▶ `joinWithCode` and
 * `takeAnswer` build their `Half` by calling `offerTo`/`answerFor` directly, so
 * they never went through the transport; the connection formed, the roster
 * showed the peer, and **not one byte they sent was ever read**. Every
 * downstream invariant — `receive`, `forget`-on-close, the strike count — was
 * missing for exactly the one link every room starts with.
 *
 * ⚠ **So a `Half` may not enter `halves` by any other route**, and [`hold`] is
 * the one that puts it there. That is what makes "a link exists" a single fact
 * rather than something three call sites each have to remember to arrange.
 */
function listen(peer: PeerId, half: Half): void {
  // ⛔ **Once per link** — found 2026-09-24 beside CRS2. `transport.offer`
  // listens to a half it is still waiting on and `settle` hands that SAME half
  // to `hold`, which listened again: every message on a link this machine
  // offered was read twice, and its roster state and media wired twice.
  if (listened.has(half)) return;
  listened.add(half);
  half.channel.addEventListener('message', (event: MessageEvent<unknown>) => {
    if (typeof event.data !== 'string') return;
    const data = event.data;
    const live = session;
    // ⛔⛔ **ONE AT A TIME, IN THE ORDER THEY ARRIVED** — CRS2, 2026-09-24.
    // This was `void session?.room.receive(...)` per message, and `relay_read`
    // is async behind a sidecar mutex that is not FIFO — so the pieces of one
    // peer's takes could be handled out of order, and a take whose pieces
    // crossed another's was lost with nothing said. A data channel is ordered;
    // this keeps the order it gave. ⚠ Per PEER, so a slow peer holds up nobody
    // else; and a failure is swallowed so it cannot stall the chain behind it.
    const next = (inbound.get(peer) ?? Promise.resolve())
      .then(() => live?.room.receive(peer, data))
      .catch(() => undefined);
    inbound.set(peer, next);
    void next.then(() => {
      if (inbound.get(peer) === next) inbound.delete(peer);
    });
  });
  // ⛔ **The unsubscribe is KEPT, and `close` calls it.** ▶ Found by
  // `/code-review`: the first version threw it away, so every dead
  // `RTCPeerConnection` kept its two listeners for the life of the session —
  // and worse, a `connectionstatechange` arriving AFTER `close` had emptied the
  // map put the peer straight back into it and republished a roster entry for
  // somebody who had left.
  let stopWatching: (() => void) | null = null;

  half.channel.addEventListener('close', () => {
    session?.room.forget(peer);
    forgetMedia(peer);
    links.delete(peer);
    stopWatching?.();
    stopWatching = null;
  });

  // ⛔⛔ **THE DEAD-PEER REPORTING** — Open / Wobbling / Down.
  //
  // ▶ Owner's instruction: *build the REPORTING, not a re-dial.* Nothing here
  // tears a connection down, re-offers, or touches the roster's membership: it
  // says what the link is doing and lets the producer decide.
  //
  // ⚠ **It has to be here rather than beside the `close` handler's intent**,
  // because the two answer different questions at very different speeds. SCTP's
  // timeouts are minutes; `connectionState` reaches `disconnected` in seconds.
  // A pulled cable is a *wobble* long before it is a close, and it was neither
  // for the whole of Phase 9.
  stopWatching = watchLink(half.connection, (state) => {
    // ⛔⛔ **Only for a peer this session still holds.**
    //
    // ⚠ **The first version's guard was `links.get(peer) === state`, which is a
    // DEDUPE and not this check** — its comment claimed to stop a forgotten peer
    // being re-added and did nothing of the kind, because `undefined` never
    // equals `'down'`. ▶ A pulled cable closes the channel, `close` empties the
    // map, and the `failed` edge that follows put the peer back. Found by
    // `/code-review`.
    if (session?.halves.has(peer) !== true) return;
    if (links.get(peer) === state) return;
    links.set(peer, state);
    publish();
  });

  // ⛔⛔ **THE ONE `track` LISTENER IN THE PRODUCT, AND IT IS ON THE
  // CONNECTION** — TASK-109A.
  //
  // ⚠ **`half.connection`, not `half.channel`.** A data channel has no `track`
  // event at all, so the mistake is silent: it attaches, it never fires, and
  // every camera in the room is invisible with nothing in the log. ▶ This
  // function's own header records the same shape one layer up — every link
  // established by a paste was deaf because `listen` was called from two paths
  // and not from the other two.
  //
  // ⛔ **Here and nowhere else**, for the reason that header gives: a `Half` may
  // not enter `halves` by any route but `hold`, so this is the single place that
  // can promise every link is heard.
  updateMedia(peer, () => NO_MEDIA);

  const receive = (event: RTCTrackEvent) => {
    // ⛔ **Routed by transceiver identity, not by track kind.** Two of the three
    // slots are `video`, so `kind` cannot tell a camera from a screen share —
    // and guessing would put a face where a presentation belongs.
    const slot = slotOf(half.media, event.transceiver);
    if (slot === null) return;

    const { track } = event;
    const write = (live: boolean) => {
      updateMedia(peer, (had) => ({ ...had, [slot]: live ? track : null }));
    };
    // ⚠ `muted` is true at the moment a track arrives on a transceiver the far
    // side has not put anything on yet — which is every slot, on every
    // connection, until somebody switches something on.
    write(!track.muted);
    track.addEventListener('mute', () => {
      write(false);
    });
    track.addEventListener('unmute', () => {
      write(true);
    });
    track.addEventListener('ended', () => {
      write(false);
    });
  };

  // ⛔⛔ **THE ALREADY-FIRED EVENTS FIRST.** ▶ `track` fires inside the task that
  // resolves `setRemoteDescription`, so on every path where the link is built
  // before `hold` runs — `answerFor`, `joinWithCode`, `takeAnswer` — they have
  // ALL fired by now. ⚠ Subscribing without draining meant no remote camera or
  // voice ever appeared, for the life of the connection, on three of the four
  // paths. See `Half.arrived`.
  //
  // ⚠ Both statements are synchronous, so no event can slip between them — and
  // `receive` is idempotent per slot in any case.
  for (const event of half.arrived) receive(event);
  half.connection.addEventListener('track', receive);
}

/** ⛔ Which slot a transceiver is, or `null` when it is none of them. */
function slotOf(media: RoomMedia, transceiver: RTCRtpTransceiver): MediaSlot | null {
  if (transceiver === media.voice) return 'voice';
  if (transceiver === media.camera) return 'camera';
  if (transceiver === media.screen) return 'screen';
  return null;
}

/** ⛔ The three slots, before anybody has put anything on them. Named once. */
const NO_MEDIA: PeerMedia = { voice: null, camera: null, screen: null };

/**
 * Changes one peer's media in the store.
 *
 * ⚠ A new `Map` every time rather than a mutated one: zustand compares by
 * reference, and a mutated map is a change no subscriber ever sees.
 */
function updateMedia(peer: PeerId, change: (had: PeerMedia) => PeerMedia): void {
  useRoom.setState((state) => {
    const media = new Map(state.media);
    media.set(peer, change(media.get(peer) ?? NO_MEDIA));
    return { media };
  });
}

/** ⛔ A peer who has gone is not a peer sending nothing. */
function forgetMedia(peer: PeerId): void {
  useRoom.setState((state) => {
    const media = new Map(state.media);
    media.delete(peer);
    return { media };
  });
}

/**
 * ⛔ **Send what was written before the channel opened, once it opens.**
 *
 * ⚠ **And a link is not a member until then.** A relay-formed link used to join
 * the roster the moment the SDP was exchanged, with no timeout and no
 * diagnosis — so two peers behind symmetric NATs showed each other as present
 * for ever, every broadcast between them was silently dropped, and any third
 * peer's signalling relayed through that link vanished with no error anywhere.
 * ▶ The pasted path already waited for `open`; this is the same rule for the
 * other one.
 */
function flushWhenOpen(peer: PeerId, half: Half, queued: Map<PeerId, string[]>): void {
  if (half.channel.readyState === 'open') return;
  half.channel.addEventListener(
    'open',
    () => {
      for (const raw of queued.get(peer) ?? []) half.channel.send(raw);
      queued.delete(peer);
    },
    { once: true },
  );
}

/**
 * ⛔ **THE LIVE LINKS, FOR ANYTHING THAT NEEDS TO SEND ON THEM** — TASK-109.
 *
 * ⚠ **Read-only, and a snapshot.** Voice needs the halves to `replaceTrack` on
 * each one and needs nothing else about how they were made; handing back the map
 * itself would let a caller write to `halves`, which [`hold`] is the only thing
 * allowed to do.
 */
export function liveHalves(): readonly Half[] {
  return [...(session?.halves.values() ?? [])];
}

/**
 * ⛔ **For `remotemedia.test.ts` only** — `hold` is private and must stay so.
 *
 * ⚠ It exists because the defect it gates could not be reached any other way:
 * `track` fires inside `setRemoteDescription`, so the ordering only shows up
 * when a `Half` whose events have ALREADY fired is handed to `hold`. ▶ Not a
 * backdoor into `halves`: it takes a half and returns nothing, exactly as `hold`
 * does, and there is no session behind it in a test.
 */
export function holdForTest(peer: PeerId, half: Half): void {
  hold(peer, half);
}

/** ⛔ Listen to a link **and** hold it. The only writer of `halves`. */
function hold(peer: PeerId, half: Half): void {
  listen(peer, half);
  session?.halves.set(peer, half);
  // ⛔⛔ **THE SEND DIRECTION'S HALF OF THE SAME PROMISE** — the cleanup pass,
  // 2026-09-10. ▶ `listen` above wires what arrives; without this line a peer
  // who joins **after** the microphone or camera is already on gets a sender
  // with no track — and there is no renegotiation path in this product, so it
  // never recovers. ⚠ Here for exactly the reason `listen` is here: `hold` is
  // the only writer of `halves`, so it is the only place that can promise it.
  void placeLocal(half);
}

/**
 * ⚠ **The longest an author id may be as text.** A UUID is thirty-six
 * characters; this refuses a stranger's megabyte before it crosses to Rust,
 * which bounds it again by parsing it.
 */
const MAX_AUTHOR_CHARS = 64;

/**
 * ⛔ **This machine's author id**, asked of Rust once — CRB5, CRB13. ⚠ `null`
 * with no engine. The room's own, and the sheets' PDF credits'
 * (`pdf/credits.ts`).
 */
export async function ownAuthor(): Promise<string | null> {
  const held = useRoom.getState().myAuthor;
  if (held !== null) return held;
  const answer = await callBackendResult<string>('session_author');
  const author = answer.value ?? null;
  if (author !== null) useRoom.setState({ myAuthor: author });
  return author;
}

/**
 * ⛔⛔ **WHO WROTE AS `author`: THE ROOM'S MEMBER, OR NOBODY** — CRB5, CRB13.
 * The Split Sheet's answer and the sheets' PDF credits' (`pdf/credits.ts`),
 * one rule: author → channel → roster. This machine's own author (`own`)
 * speaks on this machine's channel (`me`); another on the channel the binding
 * (`channels`, `split_sheet_channels`) or an introduction Rust accepted ties it
 * to. ⚠ **Never a guess**: an author with no channel here is nobody, and each
 * caller says so its own way (the sheet a shortened id, the PDF no name).
 */
export function memberOf(
  author: string,
  own: string | null,
  channels: ReadonlyMap<string, PeerId>,
  room: Pick<RoomState, 'me' | 'members' | 'authors'> = useRoom.getState(),
): Member | undefined {
  const peer =
    author === own && room.me !== null
      ? room.me
      : (channels.get(author) ?? room.authors.get(author));
  return peer === undefined ? undefined : room.members.find((one) => one.id === peer);
}

/** ⛔ Starts a session if there is not one, so both halves share one room. */
function begin(): Session {
  if (session !== null) return session;
  const me = newPeerId();
  const halves = new Map<PeerId, Half>();
  const pending = new Map<PeerId, Half>();
  const room = new Room(me, transportFor(halves, pending), handle(me), {
    onRoster: () => {
      publish();
      const held = new Set(session?.room.view().members ?? []);
      // ⛔ **A peer who has gone is owed the pack digests again when they come
      // back** — CRS8, 2026-09-24. `toldPacks` was never cleared, so a peer who
      // reconnected, or met this machine in a later room, never heard them and
      // neither side could reach a verdict. ⚠ Here because this is the one
      // departure hook — see the grants below.
      for (const peer of toldPacks) if (!held.has(peer)) toldPacks.delete(peer);
      // ⚠ A peer who has gone leaves no pointer behind — and no name: Rust
      // forgets their channel's binding in `release_peer`.
      useRoom.setState((state) => {
        const cursorsStay = [...state.cursors.keys()].every((peer) => held.has(peer));
        const authorsStay = [...state.authors.values()].every((peer) => held.has(peer));
        if (cursorsStay && authorsStay) return {};
        return {
          cursors: cursorsStay
            ? state.cursors
            : new Map([...state.cursors].filter(([peer]) => held.has(peer))),
          authors: authorsStay
            ? state.authors
            : new Map([...state.authors].filter(([, peer]) => held.has(peer))),
        };
      });
      // ⛔⛔ **AND THEY HOLD NOTHING** — TASK-112, § F-02: *"never leave a grant
      // live after the holder disconnects."*
      //
      // ▶ **Here because this is the only departure hook this product has.** It
      // fires for a `bye`, for a dead channel and for three strikes; there is no
      // per-peer callback that could be wired for two of those and forgotten for
      // the third. ⚠ Without it everybody leaves and this producer is locked out
      // of their own track for the rest of the session, by somebody who is no
      // longer there and cannot give it back.
      //
      // ⛔ **And who took a departed producer's place** — F1, final review of
      // 2026-09-25 (B #10). ▶ A producer who rejoined before their old link
      // was released is bound by Rust the moment it is (`Binding::forget`),
      // and this page never heard: their seat and their Split Sheet name
      // stayed missing. ⚠ Asked AFTER the release, which is what binds them.
      void releaseTheDeparted([...held]).then(learnChannels);
    },
    onChat: (line) => {
      useRoom.setState((state) => ({ chat: keepRecent(state.chat, line) }));
    },
    // ⛔⛔ **THE SENDER GOES WITH IT** — TASK-112A. ▶ This line used to read
    // `async (_from, raw)` and throw the sender away, which left
    // `Sync::admit` with nothing to key a permission on but `operation.author`
    // — a JSON field the sender chose. ⚠ `op` is non-relayable, so
    // `Envelope::route` guarantees this `from` is the peer whose data channel
    // it physically arrived on, and that channel is the only identity a room
    // has: there is no server, no accounts and nothing that could sign.
    onOperation: async (from, raw) => (peerEdits === null ? null : peerEdits(from, raw)),

    /**
     * ⛔⛔ **ONLY THE PEER WHO MINTED THE CODE HANDS OVER A PROJECT** —
     * TASK-106A.
     *
     * ⚠ **A joiner answers `null`, and that is the whole safety of it.** Both
     * sides of a paste call `admit`; if a joiner also sent a snapshot, the empty
     * template they happened to have open would replace the host's song the
     * instant they connected.
     */
    provideProject: async () => {
      if (!useRoom.getState().hosting) return null;
      const answer = await callBackendResult<string>('room_snapshot');
      return answer.value ?? null;
    },

    /**
     * ⛔⛔ **THE TAKES THIS MACHINE RECORDED, TO HAND A JOINER** — TASK-106D.
     *
     * ▶ **Owner, 2026-09-07:** a room sends the reference to a sample and never
     * the sample — **except** a take this producer recorded, which is the one
     * thing they unambiguously own.
     *
     * ⛔ **Hosting only, exactly like `provideProject`.** A joiner sending their
     * own takes back would be writing files into the host's takes folder for a
     * project the host already has.
     *
     * ⚠ Everything that decides which sources qualify — the `recorded` marker
     * AND the check that the file really is inside this machine's own takes
     * folder — is in `Session::takes_to_send`. Nothing here judges anything.
     */
    provideTakes: async () => {
      if (!useRoom.getState().hosting) return [];
      const mine = await callBackendResult<string[]>('room_takes_to_send');
      return mine.value ?? [];
    },

    /** ⛔ One take's bytes as text. ⚠ `null` when Rust will not send it. */
    provideTakeText: async (id) => {
      const text = await callBackendResult<string>('room_take_text', { id });
      return text.value ?? null;
    },

    /**
     * ⛔⛔ **A TAKE ARRIVED FROM THE PEER WHOSE PROJECT THIS IS** — TASK-106D.
     *
     * ⛔⛔ **THE ANSWER COMES BACK AS THE COMMAND'S RETURN VALUE, NOT AS AN
     * EVENT.** ▶ `app.emit` reaches nobody in this product — no capabilities are
     * granted — so a push would be the seventeenth dead mechanism. The new
     * arrangement rides `Admitted.state` into `absorbProject`, the same route
     * `onProject` uses.
     */
    onTake: (_from, id, text) => takeIn(id, text),

    /**
     * ⛔⛔ **A PROJECT ARRIVED.** It goes through `manifest::read` in Rust — the
     * same reader a downloaded `.wavelyne` goes through — and a refusal comes back
     * as a sentence, which the room counts as a strike.
     */
    onProject: (_from, snapshot) => adoptProject(snapshot),

    /**
     * ⛔⛔ **WHICH SAMPLE PACKS THIS MACHINE HOLDS** — TASK-106C.
     *
     * ⚠ **The cheap pass only.** `room_pack_prints` reads no file contents; the
     * byte-for-byte comparison happens in `onPacks` below, and only for the
     * packs the peer turns out to have too.
     */
    providePacks: async () => {
      const mine = await callBackendResult<PackPrint[]>('room_pack_prints');
      if (mine.value === undefined || mine.value.length === 0) return null;
      return JSON.stringify(mine.value);
    },

    /**
     * ⛔⛔ **A PEER SAID WHICH PACKS THEY HOLD.**
     *
     * ⚠ **These bytes are a stranger's**, so they are bounded and parsed
     * defensively before they reach Rust — a refusal is a strike, exactly like a
     * malformed operation.
     */
    /**
     * ⛔⛔ **WHO THIS MACHINE IS, TO EACH PEER A LINK COMES UP WITH** — CRB5.
     *
     * ⚠ Asked of Rust once and kept: it is a fact about this machine that does
     * not change while the application runs.
     */
    provideAuthor: () => ownAuthor(),

    /**
     * ⛔⛔ **A PEER SAID WHICH AUTHOR THEY ARE.** ⛔ Rust decides — it binds the
     * channel exactly as a first operation would, and refuses a channel that
     * renames itself or claims this machine's author: those are strikes. ⚠ The
     * page records the pair only when Rust took it.
     */
    onAuthor: async (from, body) => {
      if (body.length > MAX_AUTHOR_CHARS) return 'that is not an author';
      const answer = await callBackendResult<Introduced>('sync_introduce', { from, author: body });
      if (answer.error !== undefined || answer.value === undefined) return null;
      if (answer.value.refused !== null) return answer.value.refused;
      // ⛔⛔ **KEYED BY THE ID RUST UNDERSTOOD, NOT BY THE PEER'S TEXT** — #16,
      // sync/session review of 2026-09-25. ▶ Rust takes a braced, `urn:` or
      // upper-case UUID and binds the canonical one; kept under the raw text,
      // every lookup by the id the log carries — the Split Sheet's names, a
      // battle's seats — missed this peer.
      const author = answer.value.author;
      if (answer.value.failed !== null || author === null) return null;
      useRoom.setState((state) => ({ authors: new Map(state.authors).set(author, from) }));
      return null;
    },

    onPacks: async (from, body) => {
      if (body.length > MAX_PACKS_CHARS) return 'that is more packs than a library holds';
      let theirs: unknown;
      try {
        theirs = JSON.parse(body);
      } catch {
        return 'that is not a list of sample packs';
      }
      if (!Array.isArray(theirs) || theirs.length > MAX_PACKS) {
        return 'that is not a list of sample packs';
      }
      const answer = await callBackendResult<PackAnswer>('room_pack_verdicts', { theirs });
      if (answer.value === undefined) return null;

      // ⛔⛔ **MERGED, NEVER REPLACED** — found by review. Each call compares this
      // machine against **one** peer's digests, so writing the result over the
      // whole map made the last message win: with three in the room, a pack the
      // first peer matched flipped to "only yours" the moment somebody who does
      // not own it said so.
      //
      // ⚠ The better verdict wins, which is why `Verdict` is ordered.
      useRoom.setState((state) => ({ packs: bestOf(state.packs, answer.value?.badges ?? []) }));

      // ⛔⛔ **AND ANSWER WITH THIS MACHINE'S DEEP DIGESTS**, or neither side can
      // ever reach a real verdict — a cheap digest against a deep one is only
      // ever "probably". ⚠ Sent only when there is something new to say, which is
      // what makes the exchange terminate.
      const mine = answer.value.mine;
      if (mine.length > 0 && !toldPacks.has(from)) {
        toldPacks.add(from);
        await session?.room.tellPacks(from, JSON.stringify(mine));
      }
      return null;
    },
    onCursor: (from, x, y) => {
      useRoom.setState((state) => {
        const now = Date.now();
        const next = new Map(state.cursors);
        next.set(from, { x, y, at: now });
        // ⛔ **Stale entries are REMOVED, not merely skipped when drawing.**
        // ⚠ `PeerCursors` keeps its timer alive while the map is non-empty, and
        // a map that only ever grew meant the once-a-second re-render came back
        // for the rest of the session the moment anybody moved once.
        for (const [peer, seen] of next) {
          if (peer !== from && now - seen.at > CURSOR_STALE_MS) next.delete(peer);
        }
        return { cursors: next };
      });
    },
    onRefused: () => {
      // ⚠ **Not surfaced as an error.** A refused envelope is a peer being
      // wrong, and three of them disconnects them — which the roster shows. A
      // toast per malformed message would be a peer's own denial of service.
    },
  });
  session = { me, room, halves, pending, outstanding: null };
  useRoom.setState({ me });
  // ⚠ Read now, so the Split Sheet and the battle panel can say "you" before
  // the first link has even come up.
  void ownAuthor();
  // ⛔ **The session starts queueing operations only now.** See `Session::outbox`:
  // a producer working alone commits thousands and none has anywhere to go.
  void callBackendResult('sync_sharing', { sharing: true });
  return session;
}

/**
 * ⚠ Sets the failure fields together, so no arm can leave a stale one behind.
 *
 * ⛔ **The diagnosis is asked for and not waited on.** § F-07's *"never spin
 * forever"* is about what the producer sees: the failure and its sentence are on
 * screen immediately, and the named cause — which costs a pipe round trip —
 * arrives beside it a moment later. ▶ Awaiting it would make every failure feel
 * like one more thing that hung.
 */
function failed(problem: RoomProblem | null, refusal: string | null, sdp = ''): void {
  useRoom.setState({
    phase: 'failed',
    code: null,
    problem,
    refusal,
    contacted: [],
    diagnosis: null,
  });
  // ⛔ **Only when there is evidence to read.** ⚠ `failed(null, refusal)` — a
  // refused paste, a sidecar that said no — has no SDP, and asking the sidecar
  // to diagnose an empty string comes back *"No network was found"*. That was
  // drawn under every refusal: a producer with a working connection who mistyped
  // one character was told their network was gone. FR-C09 asks for a measured
  // cause; that was a measurement of nothing.
  if (problem === null && sdp === '') return;
  void diagnose(problem, sdp).then((diagnosis) => {
    // ⚠ Only if nothing has moved on since. A diagnosis landing after the
    // producer pressed *try again* would draw a cause for a failure that is no
    // longer on screen.
    if (useRoom.getState().phase === 'failed') useRoom.setState({ diagnosis });
  });
}

/**
 * ⛔⛔ **MAKE A ROOM CODE.** The gesture the whole feature hangs off.
 *
 * ⚠ **The connection is kept, not closed.** TASK-101 closed it in a `finally`
 * and said so — *"until something is waiting for one, a connection left open is
 * a webview holding sockets for a room nobody joined"*. ▶ Something is waiting
 * for one now: [`takeAnswer`] is what a host does with the code that comes back,
 * and a closed connection cannot take it.
 */
export async function makeRoomCode(): Promise<void> {
  if (useRoom.getState().phase === 'preparing') return;
  useRoom.setState({
    phase: 'preparing',
    code: null,
    problem: null,
    refusal: null,
    contacted: [],
    diagnosis: null,
    hosting: true,
  });

  const since = left;
  const live = begin();
  // ⛔ **The previous offer is closed before a new one replaces it.** ⚠ Otherwise
  // it is an `RTCPeerConnection` nothing can reach — and worse, an answer to the
  // *old* code could still be pasted and would be taken against the new one:
  // `setRemoteDescription` accepts an answer with the right shape, so the link
  // is made, the ICE credentials do not match, and fifteen seconds later a
  // diagnosis blames the network.
  live.outstanding?.connection.close();
  live.outstanding = null;

  const made = await offerTo(ice());
  if (leftSince(since, 'problem' in made ? undefined : made.half.connection)) return;
  if ('problem' in made) {
    failed(made.problem, null);
    return;
  }

  const { code, refusal } = await codeFor(live.me, made.half.sdp);
  if (leftSince(since, made.half.connection)) return;
  if (refusal !== undefined) {
    made.half.connection.close();
    failed(null, refusal);
    return;
  }

  // ⚠ **Held against the answer that has to come back**, which is what makes
  // this connection worth keeping open — see this function's own note.
  live.outstanding = made.half;
  useRoom.setState({
    phase: 'ready',
    code: code ?? null,
    problem: null,
    refusal: null,
    contacted: contactedIn(made.half.sdp, ice()),
  });
  // ⚠ **Asked, not parsed here.** Whether a relay candidate came back is a
  // question about candidate lines, and `wavelyne_link::diagnose` is the one thing
  // that reads those — see the note where `relayedIn` used to be.
  noteWhetherRelayed(made.half.sdp);
}

/**
 * ⛔ **Whether the producer's own TURN server actually answered.**
 *
 * ⚠ Asked of the sidecar and not waited on: it is a line in Settings, and a code
 * must not wait on a pipe round trip to appear.
 */
function noteWhetherRelayed(sdp: string): void {
  void diagnose(null, sdp).then((diagnosis) => {
    useRoom.setState({ relayed: diagnosis.cause === 'relaying' });
  });
}

/**
 * ⛔⛔ **JOIN A ROOM** — TASK-102's other half, and the reason a room could be
 * created and never entered.
 *
 * ⚠ **The answer is a code of exactly the same kind**, made by the same encoder:
 * an answer is an SDP, and an SDP is a string. ▶ So the joiner copies one string
 * back, and § F-07's *"their answer comes back the same way"* is one command,
 * not a second format.
 */
export async function joinWithCode(pasted: string): Promise<void> {
  if (useRoom.getState().phase === 'preparing') return;
  useRoom.setState({
    phase: 'preparing',
    code: null,
    answerCode: null,
    problem: null,
    refusal: null,
    contacted: [],
    diagnosis: null,
    hosting: false,
  });

  const since = left;
  const { peer, sdp, refusal } = await readCode(pasted.trim());
  if (leftSince(since)) return;
  if (refusal !== undefined || peer === undefined || sdp === undefined) {
    failed(null, refusal ?? 'that code carried no offer');
    return;
  }

  const live = begin();
  // ⛔ **The same rule on the joining side**: a second code carrying the id of
  // a peer this machine already holds would replace that link. See
  // [[alreadyHere]].
  if (alreadyHere(live, peer)) {
    failed(null, ALREADY_HERE);
    return;
  }
  const made = await answerFor(sdp, ice());
  if (leftSince(since, 'problem' in made ? undefined : made.half.connection)) return;
  if ('problem' in made) {
    failed(made.problem, null);
    return;
  }

  const { code, refusal: sealed } = await codeFor(live.me, made.half.sdp);
  if (leftSince(since, made.half.connection)) return;
  if (sealed !== undefined) {
    made.half.connection.close();
    failed(null, sealed);
    return;
  }

  // ⛔⛔ **SAY THAT A PROJECT IS COMING, BEFORE THE LINK EVEN OPENS** —
  // TASK-106A. An operation can arrive the instant the channel does, and a
  // joiner holds no arrangement yet, so anything that lands first is queued
  // rather than refused.
  // ⛔⛔ **NAMED, so only the peer whose code was pasted may send one.** A
  // project is the one message that replaces everything on screen; without the
  // peer id any member of the room could push their song over this producer's.
  live.room.expectProject(peer);
  useRoom.setState({ waitingForProject: true });

  // ⛔ **The host's id came out of the code**, so the link is keyed by the peer
  // it actually reaches from the moment it exists — see `readCode` for what the
  // placeholder that used to be here got wrong.
  awaitOpen(live, peer, made.half);

  useRoom.setState({
    phase: 'ready',
    answerCode: code ?? null,
    contacted: contactedIn(made.half.sdp, ice()),
  });
  noteWhetherRelayed(made.half.sdp);
}

/** The sentence a code naming a present peer is refused with. */
const ALREADY_HERE = 'that code names somebody already in this room';

/**
 * ⛔⛔ **Whether a code names this machine or a peer it already holds.**
 *
 * ▶ Every path that turns a pasted code into a link ends in `hold`, which keys
 * the link by the id the CODE carries and replaces whatever was there. So a
 * code naming a present member is refused before it is settled — the relayed
 * path has the same rule in `Room.takeOffer`, and `transport.answer` repeats it.
 */
function alreadyHere(live: Session, peer: PeerId): boolean {
  return peer === live.me || live.halves.has(peer);
}

/**
 * ⛔⛔ **THE HOST TAKES THE ANSWER THAT CAME BACK.** The last step of a paste.
 *
 * ⚠ **`makeRoomCode` is called again on success**, so the panel always has a
 * fresh code for the next person — see this module's note on why there is one
 * code per joiner.
 */
export async function takeAnswer(pasted: string): Promise<void> {
  const live = session;
  const waiting = live?.outstanding;
  if (live === null || waiting === null || waiting === undefined) {
    failed(null, 'there is no code waiting for an answer');
    return;
  }

  // ⛔⛔ **A REFUSAL HERE LEAVES THE PHASE ALONE AND IS DRAWN ANYWAY.**
  //
  // ⚠ **It used to set `refusal` and stay `ready` — and the panel only drew
  // `refusal` inside its `failed` block.** So a host who pasted an answer with
  // one character missing saw *nothing at all* change, and the button had
  // already cleared the box, so their paste was gone too. ▶ `RoomPanel` now
  // draws this beside the answer field, where the mistake was made.
  const since = left;
  const { peer, sdp, refusal } = await readCode(pasted.trim());
  if (leftSince(since)) return;
  if (refusal !== undefined || peer === undefined || sdp === undefined) {
    useRoom.setState({ refusal: refusal ?? 'that code carried no answer', problem: null });
    return;
  }
  // ⛔⛔ **A CODE CANNOT NAME SOMEBODY ALREADY HERE** — security review,
  // 2026-09-24. ▶ The id in an answer code is whatever its maker wrote, and every
  // member's id is in the roster. `hold` would REPLACE the real link, and the
  // code's maker would then be that member on this machine. See [[alreadyHere]].
  if (alreadyHere(live, peer)) {
    useRoom.setState({ refusal: ALREADY_HERE, problem: null });
    return;
  }
  if (!(await settle(waiting.connection, sdp))) {
    useRoom.setState({
      refusal: 'that answer was not one this code was waiting for',
      problem: null,
    });
    return;
  }

  live.outstanding = null;
  awaitOpen(live, peer, waiting);
  // ⚠ **Cleared here, on success only** — see `RoomPanel`: clearing it in the
  // button destroyed the producer's paste on every refusal.
  useRoom.setState({ refusal: null, problem: null, answerCode: null, answerTaken: true });

  // ⚠ And a fresh code, ready for the next person.
  await makeRoomCode();
}

/**
 * ⛔⛔ **A LINK IS NOT A MEMBER UNTIL ITS CHANNEL OPENS.**
 *
 * ⚠ **`peer` came out of the code**, so this link is keyed by the peer it
 * actually reaches from the moment it exists. ▶ See `readCode` for the
 * placeholder that used to be here and the three things it broke.
 *
 * ⚠ **Admitted on `open`, not on `settle`.** A connection that negotiates and
 * never opens a channel must not appear in a roster — that is precisely the
 * symmetric-NAT case, and showing somebody as present who cannot be reached is
 * worse than showing the failure.
 */
function awaitOpen(live: Session, peer: PeerId, half: Half): void {
  // ⛔ **Through `hold`, so the link is LISTENED TO.** See its own note: the
  // first draft set `halves` here directly and the pasted link was deaf.
  hold(peer, half);

  const open = () => {
    void live.room.admit(peer).then((admitted) => {
      // ⛔ **A room that is full says so and closes the connection**, rather
      // than holding a peer nobody can see — see `Room.admit`.
      if (!admitted) {
        half.connection.close();
        live.halves.delete(peer);
        useRoom.setState({ refusal: 'this room is full', problem: null });
        return;
      }
      useRoom.setState({ diagnosis: null, refusal: null });
    });
  };
  if (half.channel.readyState === 'open') {
    open();
  } else {
    half.channel.addEventListener('open', open, { once: true });
  }

  // ⛔⛔ **FR-C09: NEVER A SPINNER.** If the channel has not opened by the time
  // ICE has had its say, the producer is told what actually failed — read off
  // the candidates this machine gathered, not guessed at.
  const failing: ReturnType<typeof setTimeout> = setTimeout(() => {
    connecting.delete(failing);
    if (half.channel.readyState === 'open') return;
    void diagnose(null, half.sdp).then((diagnosis) => {
      if (half.channel.readyState === 'open') return;
      // ⛔⛔ **AND THE PHASE MOVES TO `failed`** — TASK-116.
      //
      // ⚠ **It used to set only the diagnosis and leave the phase at
      // `ready`.** ▶ So the panel drew a named cause — *"the network gave
      // every server a different address"* — with **no button underneath it**,
      // because `Try again` renders on `failed`. A producer read an accurate
      // explanation of a permanent failure and had nothing to press: *"a
      // spinner with extra steps"*, in this panel's own words, which is exactly
      // what FR-C09 forbids.
      useRoom.setState({ diagnosis, phase: 'failed' });
    });
  }, CONNECT_TIMEOUT_MS);
  connecting.add(failing);
  half.channel.addEventListener(
    'open',
    () => {
      clearTimeout(failing);
      connecting.delete(failing);
    },
    { once: true },
  );
}

/**
 * ⛔ **How long a connection is given after both sides have their SDP.**
 *
 * ⚠ Gathering is already bounded; this is the second half — two peers that both
 * gathered and still cannot reach each other. ▶ That is the symmetric-NAT case
 * FR-C09 exists for, and fifteen seconds is long enough to rule out a slow
 * network and short enough that nobody concludes the feature is broken.
 */
export const CONNECT_TIMEOUT_MS = 15_000;

/**
 * ⛔ **How often a pointer position goes out**, at most.
 *
 * ⛔⛔ **A pointer moves at the display's refresh rate, and every one of these
 * crosses a process boundary** — `relay_make` is a pipe round trip. ▶ This
 * project has already had one control that wrote a whole track to disk per
 * `pointermove` and froze the application; the shape is the same and the
 * throttle is why it is not the same bug.
 *
 * ⚠ Twenty a second is smooth to a human eye and is two orders of magnitude
 * below a frame-rate send.
 */
export const CURSOR_INTERVAL_MS = 50;

let cursorSentAt = 0;

/** ⛔ Whether there is anybody to tell. ⚠ Cheap: a null check and a length. */
export function roomIsLive(): boolean {
  return session !== null && useRoom.getState().members.length > 1;
}

/**
 * ⛔⛔ **WHETHER A CURSOR MAY GO OUT RIGHT NOW** — the room is live *and* the
 * throttle has elapsed.
 *
 * ⚠ **Exported so a caller can ask BEFORE measuring anything.** The expensive
 * part of reporting a pointer is `getBoundingClientRect`, not the send — see
 * `reportCursor`. A guard that only protected the send protected the cheap half,
 * and left every producer who never opens a room paying a forced layout at
 * pointer rate.
 */
export function cursorIsDue(): boolean {
  return roomIsLive() && Date.now() - cursorSentAt >= CURSOR_INTERVAL_MS;
}

/**
 * ⛔ **Tell the room where this pointer is** — TASK-105.
 *
 * `x` and `y` are fractions of the timeline. ⚠ Silently dropped when there is no
 * room: the arrangement calls this on every pointer move whether or not anybody
 * is collaborating, and a guard here is cheaper than one at every call site.
 */
export function sendCursor(x: number, y: number): void {
  const live = session;
  if (live === null || !cursorIsDue()) return;
  cursorSentAt = Date.now();
  // ⚠ Three decimals is about a pixel on a 4K timeline and keeps the body tiny.
  void live.room.say('cursor', `${x.toFixed(3)},${y.toFixed(3)}`);
}

/**
 * ⛔ **The most chat lines a session keeps.**
 *
 * ⛔⛔ **The log was unbounded and every line was copied into a new array**, so a
 * peer could grow a victim's memory without limit and make each message cost
 * more than the last. ⚠ `MAX_CHAT_CHARS` bounds the composer, which is *your*
 * input; it says nothing about what arrives. ▶ Found by the Phase 9 security
 * review.
 *
 * ⚠ Five hundred lines is far more than a session's conversation and is what a
 * scrolling panel can hold without the copy mattering.
 */
export const MAX_CHAT_LINES = 500;

/**
 * ⛔ **How many packs a peer may claim, and how much text it may take.**
 *
 * ⚠ A producer may add 128 folders (`MAX_ROOTS_ADDED`), and each row is a name
 * and two 64-character hashes. These bound a hostile peer rather than a real
 * library — the same distinction every other bound in this protocol draws.
 */
export const MAX_PACKS = 256;

/** ⚠ See [`MAX_PACKS`]. Comfortably above 256 real rows, far below a flood. */
export const MAX_PACKS_CHARS = 128 * 1024;

/**
 * ⚠ **Who has already been told this machine's deep digests.**
 *
 * ⛔ One reply per peer, and that is what makes the two-round exchange
 * terminate rather than ping-pong.
 */
const toldPacks = new Set<PeerId>();

/**
 * ⛔ **The better verdict wins**, pack by pack.
 *
 * ⚠ `Verdict` is declared worst-to-best in `pack.rs`, so this is a rank lookup
 * rather than a judgement — one peer having a different release must not
 * un-match the peer who has the same one.
 */
function bestOf(held: readonly PackBadge[], fresh: readonly PackBadge[]): PackBadge[] {
  const rank: Record<string, number> = { alone: 0, differs: 1, probably: 2, same: 3 };
  const by = new Map(held.map((each) => [each.root, each]));
  for (const each of fresh) {
    const already = by.get(each.root);
    if (already === undefined || (rank[each.verdict] ?? 0) > (rank[already.verdict] ?? 0)) {
      by.set(each.root, each);
    }
  }
  return [...by.values()];
}

/** ⚠ Appends, dropping the oldest past [`MAX_CHAT_LINES`]. */
function keepRecent(lines: readonly ChatLine[], line: ChatLine): ChatLine[] {
  const next = [...lines, line];
  return next.length > MAX_CHAT_LINES ? next.slice(next.length - MAX_CHAT_LINES) : next;
}

/** ⛔ Say something in the room — TASK-107. */
export async function sendChat(text: string): Promise<void> {
  const live = session;
  const trimmed = text.trim();
  if (live === null || trimmed === '') return;
  await live.room.say('chat', trimmed);
  // ⚠ **Echoed locally**, because a broadcast is not delivered back to its
  // sender — see `Envelope::route`. A producer whose own messages did not appear
  // would think chat was broken.
  useRoom.setState((state) => ({
    chat: keepRecent(state.chat, { from: live.me, text: trimmed, at: Date.now() }),
  }));
}

/**
 * ⛔⛔ **WHERE A PEER'S OPERATION GOES** — TASK-106.
 *
 * ⚠ **Registered by `state/arrangement.ts` rather than imported from it** — it
 * moved there from `state/seam.ts` with the door a change lands through. That is
 * what knows how to absorb a `SeamState`, and this module is what receives the
 * bytes; importing it here would make the two a cycle. ▶ One line of
 * indirection, and it is the line that keeps the dependency pointing one way.
 */
let peerEdits: ((from: string, raw: string) => Promise<string | null>) | null = null;

/**
 * ⛔ **Where an adopted project's new state goes** — TASK-106A.
 *
 * ⚠ Registered by `state/arrangement.ts` for the same reason `peerEdits` is:
 * this module receives the bytes and that one knows how to land a `SeamState`,
 * clip window and all, and importing it here would make the two a cycle.
 *
 * ⛔ **`replaced` says the project is a whole other one** — `/code-review`,
 * 2026-10-28. ▶ Only [[adoptProject]] says so: its source ids are the peer's,
 * and one that matches this project's drew this project's outline, so what was
 * fetched is forgotten, as an open does. ⚠ A take or a battle's end changes
 * THIS project, and forgetting there would draw every clip blank for a round
 * trip and read every file on screen again.
 */
let absorbProject: ((state: SeamState | undefined, replaced: boolean) => void) | null = null;

/** ⛔ Tells this module how to apply a project that arrived from a peer. */
export function whenProjectArrives(
  handler: (state: SeamState | undefined, replaced: boolean) => void,
): void {
  absorbProject = handler;
}

/**
 * ⛔⛔ **A TAKE ARRIVED FROM THE PEER WHOSE PROJECT THIS IS** — TASK-106D. The
 * room's `onTake`.
 *
 * ⛔⛔ **THE ANSWER COMES BACK AS THE COMMAND'S RETURN VALUE, NOT AS AN
 * EVENT.** ▶ `app.emit` reaches nobody in this product — no capabilities are
 * granted — so a push would be the seventeenth dead mechanism. The new
 * arrangement rides `Admitted.state` into `absorbProject`, the same route
 * [[adoptProject]] uses.
 *
 * ⚠ Exported so a test drives the real handler rather than a copy of it.
 */
export async function takeIn(id: string, text: string): Promise<Receipt> {
  useRoom.setState((state) => ({ takesExpected: state.takesExpected + 1 }));
  const answer = await callBackendResult<Admitted>('room_take_in', { id, text });
  // ⚠ **A failure here is not the peer's fault and not their strike** — the
  // same distinction `onProject` had to learn. The take is simply not there.
  //
  // ⛔⛔ **AND IT IS NOT A TAKE THAT LANDED** — CRS1, 2026-09-24. This answered
  // `null`, which the relay reads as *taken*, and `Admitted.failed` was not read
  // at all: a take already in the folder, or a disk that said no, was counted
  // under "takes arrived". ⚠ `{ failed }` is the relay's third outcome — no
  // strike, nothing counted.
  if (answer.error !== undefined) return { failed: answer.error };
  if (answer.value === undefined) return { failed: 'there is no engine here to write it' };
  if (answer.value.refused !== null) return answer.value.refused;
  if (answer.value.failed !== null) return { failed: answer.value.failed };
  absorbProject?.(answer.value.state ?? undefined, false);
  useRoom.setState((state) => ({ takesTaken: state.takesTaken + 1 }));
  // ⛔ **And the wanted list is re-read**, because a take that landed is no
  // longer something the producer is being told to go and get.
  const needs = await callBackendResult<Wanted[]>('room_needs');
  useRoom.setState({ wanted: needs.value ?? [] });
  return null;
}

/**
 * ⛔⛔ **A PROJECT ARRIVED.** The room's `onProject`. It goes through
 * `manifest::read` in Rust — the same reader a downloaded `.wavelyne` goes
 * through — and a refusal comes back as a sentence, which the room counts as a
 * strike.
 *
 * ⚠ Exported so a test drives the real handler rather than a copy of it.
 */
export async function adoptProject(snapshot: string): Promise<Receipt> {
  const answer = await callBackendResult<Admitted>('room_adopt_snapshot', { snapshot });
  // ⛔⛔ **A FAILURE HERE IS NOT ACCEPTANCE** — found by review. `null` means
  // *"taken"* to the relay, which then clears the wait and replays every held
  // operation against the project that was **not** replaced. Each names a
  // track that does not exist, each is refused, and three refusals
  // disconnects the host — all while the panel still says a project is
  // arriving. ⚠ It is not the peer's fault, so it is not their strike: the
  // wait is abandoned and the producer is told.
  //
  // ⛔⛔ **AND THE RELAY IS TOLD IT FAILED, NOT THAT IT WAS TAKEN** — CRS1,
  // 2026-09-24. This returned `null` — *taken* — so the relay named the host as
  // this project's owner and replayed every held take against a project that
  // was never replaced. `{ failed }` abandons the wait there without a strike.
  if (answer.error !== undefined || answer.value === undefined) {
    useRoom.setState({ waitingForProject: false, problem: 'projectFailed' });
    return { failed: answer.error ?? 'there is no engine here to adopt it' };
  }
  if (answer.value.refused !== null) {
    // ⚠ **The wait ends on screen too** — found beside CRS1, 2026-09-24. The
    // relay strikes the sender and abandons the wait, and the panel went on
    // saying a project was arriving, for ever.
    useRoom.setState({ waitingForProject: false, problem: 'projectFailed' });
    return answer.value.refused;
  }
  if (answer.value.failed !== null) {
    useRoom.setState({ waitingForProject: false, problem: 'projectFailed' });
    return { failed: answer.value.failed };
  }
  absorbProject?.(answer.value.state ?? undefined, true);
  useRoom.setState({ waitingForProject: false });
  // ⛔⛔ **ASK WHAT IS MISSING, THE MOMENT THE PROJECT LANDS** — TASK-106B.
  // ⚠ The adopt already matched every sample against this machine's own
  // library; this reads the answer. Nothing is walked here.
  const needs = await callBackendResult<Wanted[]>('room_needs');
  useRoom.setState({ wanted: needs.value ?? [] });
  return null;
}

/**
 * ⛔ Tells this module where a peer's operations should go.
 *
 * ⚠ **`from` is the peer id of the channel it arrived on**, not a name the
 * operation claims — see `RoomEvents.onOperation` and TASK-112A.
 *
 * ⚠ **The handler answers**: a sentence when the operation was refused, `null`
 * when it was taken. ▶ That answer is what lets an operation-layer refusal be a
 * strike against the peer that sent it, counted by the same counter the envelope
 * layer uses — see `RoomEvents.onOperation`.
 */
export function whenPeerEdits(
  handler: (from: string, raw: string) => Promise<string | null>,
): void {
  peerEdits = handler;
}

/**
 * ⛔⛔ **SEND EVERY LOCAL OPERATION THE SESSION HAS QUEUED.**
 *
 * ⚠ **Drained from Rust rather than collected here.** `Session::commit` is *"the
 * one way an edit reaches the project from the application"* — so the queue is
 * filled at the only place that cannot be bypassed, and this side never has to
 * know which of the fourteen commands happened to be an edit.
 *
 * ⚠ Does nothing when there is no room; see `sync_sharing`.
 */
export async function pumpOutbox(): Promise<void> {
  if (session === null) return;
  const answer = await callBackendResult<string[]>('sync_outbox');
  for (const operation of answer.value ?? []) {
    await session.room.say('op', operation);
  }
}

/** ⛔ Broadcast anything the room carries — TASK-106's operations use this. */
export async function broadcast(kind: RelayKind, body: string): Promise<void> {
  await session?.room.say(kind, body);
}

/**
 * ⛔⛔ **WAKE THE ROOM SIDECAR, AND SAY WHETHER IT ANSWERED.**
 *
 * ▶ Wiring review, 2026-09-17. `room_running` was declared, registered and
 * handled, and **nothing called it** — so the one thing that could start the
 * sidecar before a producer needed it, and the one thing that proves a reconnect
 * works, was unreachable.
 *
 * ⛔ **Asked when the Room panel opens, not when a code is wanted.** Starting
 * a process is the slowest thing in the room path; doing it at the moment a
 * producer presses *Create a room* puts that wait inside the gesture. Doing it
 * when they open the panel puts it in the seconds they spend reading it.
 *
 * ⚠ **Its answer is deliberately not shown.** A red *sidecar down* light on a
 * panel a producer opened out of curiosity is alarming and actionable by nobody;
 * the refusals that already exist — `room.problem` — are where a real failure
 * belongs, and they say what could not be done rather than which process is
 * missing. ⛔ What this is for is the WAKING.
 */
export async function wakeSidecar(): Promise<boolean> {
  // ⚠ `callBackendResult`, which is what this module already uses: a sidecar
  // that will not start is a refusal, and swallowing it into `undefined` would
  // lose the only thing this could ever have to say.
  return (await callBackendResult<boolean>('room_running')).value ?? false;
}

/**
 * ⛔ **Which author each channel speaks for, as Rust holds it** — F1, final
 * review of 2026-09-25 (B #10). ⚠ Asked after every departure has been
 * released, so what Rust answers is the room as it stands: merged into
 * `authors`, never subtracted from it — only a departure removes an entry
 * (see `onRoster`).
 */
async function learnChannels(): Promise<void> {
  const answer = await callBackendResult<[string, string][]>('split_sheet_channels');
  const pairs: unknown = answer.value;
  if (!Array.isArray(pairs)) return;
  const found: [string, string][] = [];
  for (const entry of pairs as unknown[]) {
    if (!Array.isArray(entry)) continue;
    const author: unknown = entry[0];
    const peer: unknown = entry[1];
    if (typeof author === 'string' && typeof peer === 'string') found.push([author, peer]);
  }
  useRoom.setState((state) => {
    const next = new Map(state.authors);
    let changed = false;
    for (const [author, peer] of found) {
      if (next.get(author) === peer) continue;
      next.set(author, peer);
      changed = true;
    }
    return changed ? { authors: next } : {};
  });
}

/**
 * ⛔ **Whether the battle the project holds was opened here** — F1, final
 * review of 2026-09-25 (B #3). ⚠ `false` with no battle, no engine, or no
 * author to compare: ending a battle is never the safe guess.
 */
async function hostingTheBattle(): Promise<boolean> {
  const mine = await ownAuthor();
  if (mine === null) return false;
  const view = await callBackendResult<SeamState>('arrangement_state');
  const host = view.value?.arrangement?.battle?.host;
  return host !== undefined && host === mine;
}

/** ⛔ Leave, saying so rather than going quiet. */
export async function leaveRoom(): Promise<void> {
  // ⛔ B-18: any setup still waiting gives up (`leftSince`).
  left += 1;
  // ⛔⛔ **THE MICROPHONE GOES OFF WITH THE ROOM** — TASK-109. ⚠ Leaving a room
  // with a live capture is the one failure this feature must never have: the
  // light stays on, the producer has no control that turns it off, and the
  // obvious reading is that the application is listening to them.
  void closeCapture();
  // ⛔⛔ **A HOST'S BATTLE ENDS WHEN THE HOST LEAVES** — CRB5. ▶ The battle is
  // project state on every machine now, so a host who left without pressing
  // *End* left everybody else inside turns. ⚠ Asked BEFORE `sync_sharing` goes
  // off, so the close is queued and pumped to the room while there is still a
  // room.
  //
  // ⛔⛔ **ONLY THE HOST'S LEAVING ENDS IT** — F1, final review of 2026-09-25
  // (B #3). ▶ Since S1 anybody may end a battle, so Rust no longer refused this
  // close from a guest — and any guest who left ended the battle for everyone
  // still in it. ⚠ The battle's host is read from the project, as the panel
  // reads it, and compared with this machine's own author.
  if (session !== null && (await hostingTheBattle())) {
    const ended = await callBackendResult<SeamState>('kumite_stop');
    if (ended.value !== undefined) absorbProject?.(ended.value, false);
    await pumpOutbox();
  }
  void callBackendResult('sync_sharing', { sharing: false });
  const live = session;
  await live?.room.leave();
  // ⛔⛔ **EVERYTHING, NOT JUST WHAT THE ROOM KNEW ABOUT.** ⚠ `room.leave` only
  // forgets peers it *holds*, so an offer awaiting an answer — and the one
  // waiting for a pasted code — survived `session = null` as an
  // `RTCPeerConnection` nothing could ever reach again.
  live?.outstanding?.connection.close();
  for (const half of live?.pending.values() ?? []) half.connection.close();
  for (const half of live?.halves.values() ?? []) half.connection.close();
  live?.pending.clear();
  live?.halves.clear();
  // ⛔ **And the armed timers**, or a diagnosis fires into an empty store ten
  // seconds later and the idle panel says the network gave every server a
  // different address, for a room that no longer exists.
  for (const timer of connecting) clearTimeout(timer);
  connecting.clear();
  // ⛔ **And what every link was doing**, or the next room opens carrying the
  // last one's report — the same class of leak `connecting` is cleared for.
  links.clear();
  // ⛔ **And who was told the pack digests** — CRS8 — or a peer met again in
  // the next room is never told them; and the inbound chains, which belong to
  // links that are gone.
  toldPacks.clear();
  inbound.clear();
  session = null;
  useRoom.setState(EMPTY);
  // ⛔ **The grants go with the room.** ⚠ Rust drops its own table in
  // `Session::set_sharing(false)`, which `sync_sharing` above just called — this
  // is the picture catching up, so the panel does not show a handover into a
  // room that is gone.
  forgetGrants();
  // ⛔ **And the battle's refusal**, which named a room that is gone.
  forgetBattle();
}

/**
 * ⛔ **Back to the beginning, without tearing down a room.**
 *
 * ⚠ **For a joiner whose paste was refused.** The panel's *Try again* has to
 * return them to the state where a code can be pasted, which is `idle` — it
 * used to call `makeRoomCode` and make them a **host**: a code on screen, no
 * join field (that exists only at `idle`) and no *Leave* button (that appears
 * only once somebody is in the room). There was no way back without restarting
 * the application.
 *
 * ⚠ **The session and its connections are left alone**, because this is a
 * failed *attempt*, not a departure — anybody already in the room stays.
 */
export function resetRoom(): void {
  // ⛔⛔ **THE ATTEMPT, WHOLE — NOT A LIST OF FIELDS.** ▶ See `EMPTY_ATTEMPT`:
  // every bug this function ever had was one somebody forgot to add, and a
  // subset written by hand is a list that goes stale the next time a field is
  // added. ⚠ The room half is deliberately kept — this tidies a half-made
  // attempt, it does not evict anybody from a live session.
  useRoom.setState(EMPTY_ATTEMPT);
  // ⛔ **And the grants and the battle**, which are Rust's tables mirrored here.
  // ⚠ They belong to a room this attempt never joined.
  forgetGrants();
  forgetBattle();
}

/** ⚠ Test seam: forgets everything, the way a fresh window has nothing. */
export function resetRoomForTest(): void {
  session = null;
  links.clear();
  toldPacks.clear();
  inbound.clear();
  useRoom.setState(EMPTY);
  forgetGrants();
  forgetBattle();
}

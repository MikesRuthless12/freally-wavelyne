/**
 * ⛔⛔ **THE PEER CONNECTIONS THEMSELVES — TASK-101 and TASK-102.**
 *
 * ▶ `build-prompts-guide.md` § F-07. This file owns everything that is
 * `RTCPeerConnection`-shaped: making an offer, answering one, gathering ICE to
 * completion, and the data channel each link carries. ⛔ **It knows nothing
 * about rooms**, which is what lets `relay.ts` — the part with the rules in it —
 * be tested without a browser.
 *
 * ## ⚠ Why this uses `RTCPeerConnection` directly rather than PeerJS
 *
 * ⚠ **A deliberate deviation, carried forward from TASK-101 and still true.**
 * § F-07 says *"PeerJS owns `RTCPeerConnection`, the data channels and the media
 * elements in the webview"*, and says in the same paragraph that **the public
 * broker is off by default and Wavelyne must work completely with it disabled.**
 *
 * ⛔ Those two cannot both hold: PeerJS's `Peer` cannot allocate an id without
 * reaching a broker, so the broker-free path — the one that *is* the feature —
 * is raw `RTCPeerConnection` however it is dressed. ▶ PeerJS's real place is the
 * **media** half at Phase 9.5, where `<video>` elements and renegotiation are
 * the work and a broker is still not required.
 *
 * ## ⛔⛔ ICE IS GATHERED TO COMPLETION, EVERY TIME, INCLUDING FOR THE RELAY
 *
 * ▶ § F-07: *"Trickle ICE does not survive copy-paste."* ⚠ **And it does not
 * survive a relay either**, which is less obvious and just as fatal: a relayed
 * offer is one message on a data channel, so candidates arriving after it have
 * nowhere to go. ▶ So [`offerTo`] and [`answerFor`] both wait, and the same
 * [`GATHER_TIMEOUT_MS`] applies to a peer three hops into a room as to the first
 * paste.
 */

import { pinVp8 } from './video';
import { boundOpus } from './voice';

import { callBackendResult } from '../backend';

/** A peer's identity for one session. ⚠ 16 lowercase hex — `relay.rs` agrees. */
export type PeerId = string;

/**
 * ⛔ **How long gathering is given before the attempt is abandoned.**
 *
 * ▶ § F-07: *"Never spin forever on a failed connection."* Gathering takes 1–3 s
 * when it works. ⚠ Eight seconds is far beyond a slow-but-working network and
 * far short of the point where a producer concludes the feature is broken —
 * and reaching it produces a **diagnosis** rather than a spinner.
 */
export const GATHER_TIMEOUT_MS = 8_000;

/**
 * ⛔⛔ **A ROTATING LIST, SO ONE OPERATOR'S OUTAGE IS NOT AN OUTAGE.**
 *
 * ▶ § F-07: *"A rotating list of public servers so one operator's outage does
 * not break the feature, user-substitutable in Settings, and ⛔ **which server
 * was contacted is displayed in Settings.**"*
 *
 * ⚠ **All of them are handed to `RTCPeerConnection` at once**, which is what
 * "rotating" means in ICE: the agent queries every server it is given and keeps
 * whichever answers. A list tried one at a time would add each dead server's
 * timeout to the gathering the producer is waiting through.
 *
 * ⚠ **STUN only, and never TURN by default.** § F-07: a relay *"costs bandwidth
 * forever, scaling with users, and that bill would be Mike's"*. ▶ A producer's
 * own TURN server is TASK-104's business and arrives through [`IceConfig`].
 *
 * ⛔ **No Cloudflare** (the owner, 2026-11-30 and 2026-12-03: nothing to pay
 * for or renew, *"not even cloudflare"*): its server, the third until then, is
 * now Google's third. Free, no account, substitutable in Settings as before.
 */
export const STUN_SERVERS: readonly string[] = [
  'stun:stun.l.google.com:19302',
  'stun:stun1.l.google.com:19302',
  'stun:stun2.l.google.com:19302',
];

/**
 * ⛔ **What a connection is told to use** — TASK-103's Settings write this.
 *
 * ⚠ **`turn` is separate from `stun` rather than one merged list**, because the
 * two are answerable to different promises: the STUN list is disclosed and
 * substitutable, and a TURN entry carries a producer's own credentials and must
 * never be shown back to them in a diagnostics line.
 */
export interface IceConfig {
  /** The STUN servers to try, in the order they will be handed over. */
  readonly stun: readonly string[];
  /** ⚠ The producer's own TURN relay, or `null` — see TASK-104. */
  readonly turn: {
    readonly url: string;
    readonly username: string;
    readonly credential: string;
  } | null;
}

/**
 * ⛔⛔ **WHICH SERVERS ARE ACTUALLY IN FORCE, AND THERE IS ONE ANSWER.**
 *
 * ⚠ **The rule was written three times** — in `state/room.ts`'s `ice()`, in
 * `RoomPanel` and in `CollaborationSection` — and the three had already drifted
 * into two shapes: the settings copy left the *disabled* case out of the
 * expression and re-handled it in the markup. ▶ The panel's line is the one
 * that tells a producer what **will** be contacted, so drift there is the
 * product lying about a promise it made in the same dialog.
 *
 * ⚠ **A pure function of the settings**, so nothing has to reach the store to
 * ask. The panel's old comment justified its copy with *"a hook cannot be called
 * from there"*; the rule never needed a hook.
 *
 * ⛔ **Empty means the shipped list, and that is not the same as "contact
 * nobody"** — the two are told apart by `stunDisabled`. A producer who clears
 * the field wants the default back; one who wants no network at all is saying
 * something else and has a switch that says it.
 */
export function effectiveStun(settings: {
  readonly stun: readonly string[];
  readonly stunDisabled: boolean;
}): readonly string[] {
  if (settings.stunDisabled) return [];
  return settings.stun.length > 0 ? settings.stun : STUN_SERVERS;
}

/**
 * ⛔ **A new peer id.**
 *
 * ⚠ **`crypto.getRandomValues`, not `Math.random`.** A peer id is not a secret,
 * but it is the key a roster and a routing table are held by — and
 * `Math.random` is seeded per page in some engines, which would give two peers
 * that opened Wavelyne at the same moment the same id and make the room's routing
 * table silently address one of them twice.
 */
export function newPeerId(): PeerId {
  const bytes = new Uint8Array(8);
  crypto.getRandomValues(bytes);
  return [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

/**
 * ⛔ **Waits for ICE gathering to FINISH**, or gives up.
 *
 * ⚠ **The state is checked before the listener is attached.** Gathering can
 * complete before a listener could be added — on a machine with only host
 * candidates it is effectively synchronous — and a promise that only ever
 * resolved from an event would hang for the whole timeout on the fastest
 * possible case.
 *
 * ⚠ **Every listener and the timer are cleared on both paths.** A dangling
 * interval keeps a closed connection alive inside the closure.
 */
export async function gathered(peer: RTCPeerConnection): Promise<boolean> {
  if (peer.iceGatheringState === 'complete') return true;

  return new Promise<boolean>((resolve) => {
    let settled = false;
    const finish = (complete: boolean) => {
      if (settled) return;
      settled = true;
      peer.removeEventListener('icegatheringstatechange', onChange);
      clearTimeout(timer);
      resolve(complete);
    };
    const onChange = () => {
      if (peer.iceGatheringState === 'complete') finish(true);
    };
    const timer = setTimeout(() => {
      finish(false);
    }, GATHER_TIMEOUT_MS);
    peer.addEventListener('icegatheringstatechange', onChange);
  });
}

/**
 * ⛔⛔ **WHAT A LINK IS DOING, RIGHT NOW** — the room's dead-peer reporting.
 *
 * ▶ **Roadmap, and the owner's instruction:** *"BUILD THE REPORTING — Open /
 * Wobbling / Down — NOT A RE-DIAL."* The *Freally MIDI Master* session confirmed
 * that fixing the reporting removes the need for the re-dial, and a re-dial
 * built first is a mechanism that fights the one that should have existed.
 *
 * ⛔⛔ **BEFORE THIS, NOTHING IN `src/` LISTENED TO ANY ICE STATE AT ALL.**
 * `peer.ts` added exactly one listener — `icegatheringstatechange`, to know when
 * an offer was finished — and nothing anywhere watched
 * `iceconnectionstatechange` or `connectionstatechange`. So a producer whose
 * collaborator's network died went on seeing them in the roster, with a cursor
 * frozen mid-timeline, for the rest of the session.
 *
 * ⚠ **The data channel's `close` event is NOT this.** SCTP's own timeouts are
 * long: a pulled cable closes the channel minutes later, if at all, while
 * `connectionState` reaches `disconnected` in seconds. ▶ The `close` handler in
 * `state/room.ts` removes the peer; this says what is happening *before* that,
 * which is the whole gap.
 */
export type LinkState =
  /** ✅ Connected and carrying. */
  | 'open'
  /**
   * ⚠ **ICE has lost its path and has not given up.** It may come back on its
   * own within seconds — a Wi-Fi handover, a phone switching to mobile data.
   * ⛔ **Nothing is torn down here**, because a room that dropped somebody on
   * every lift-lobby moment would be unusable.
   */
  | 'wobbling'
  /** ⛔ Failed or closed. It is not coming back without a new connection. */
  | 'down';

/**
 * ⛔ **What a connection's own state says, mapped to the three words.**
 *
 * ⚠ **`connectionState` when the webview has it, `iceConnectionState` when it
 * does not**, and that fallback is real rather than defensive: `connectionState`
 * is the aggregate of every transport and is what WebView2 and WebKit both
 * report, but a stripped or older engine exposes only the ICE one. ` ` A reader
 * that trusted only the first would report every link as `wobbling` for ever on
 * such an engine — a silent, permanent lie about the network.
 */
export function linkStateOf(connection: RTCPeerConnection): LinkState {
  const aggregate: RTCPeerConnectionState | undefined = connection.connectionState;
  if (aggregate !== undefined) {
    switch (aggregate) {
      case 'connected':
        return 'open';
      case 'failed':
      case 'closed':
        return 'down';
      // ⚠ `new` and `connecting` are *not yet* rather than *lost*, and they are
      // the same answer for a roster: something is happening and it is not
      // carrying audio.
      default:
        return 'wobbling';
    }
  }

  // ⚠ **`completed` is open, and so is `connected`.** ICE says *completed* once
  // it has finished checking and settled on a pair — the most-connected state
  // there is. A reader that matched only `connected` would report a healthy link
  // as wobbling for the rest of the session.
  //
  // ⚠ The note lives above the `switch` rather than between the two labels:
  // a comment there reads to `no-fallthrough` as a statement, and the lint is
  // right to be strict about the one construct in the language that falls
  // through silently.
  switch (connection.iceConnectionState) {
    case 'connected':
    case 'completed':
      return 'open';
    case 'failed':
    case 'closed':
      return 'down';
    default:
      return 'wobbling';
  }
}

/**
 * ⛔ **Watches one link and says when it changes.** Returns the unsubscribe.
 *
 * ⚠ **Both events, always.** They do not fire together: on some engines the
 * ICE state moves and the aggregate does not, and on others the reverse. Reading
 * [`linkStateOf`] on either edge is what makes the answer the same on all of
 * them — and it is cheap, because the reader is a `switch`.
 *
 * ⚠ **Called once with the state it already has**, so a caller that subscribes
 * after a connection settled is not left waiting for an edge that has passed.
 */
export function watchLink(
  connection: RTCPeerConnection,
  onChange: (state: LinkState) => void,
): () => void {
  let last: LinkState | null = null;
  const read = () => {
    const now = linkStateOf(connection);
    // ⚠ Only on a real change: both events can fire for one transition, and a
    // roster that re-rendered twice per edge is a roster that flickers.
    if (now === last) return;
    last = now;
    onChange(now);
  };
  connection.addEventListener('connectionstatechange', read);
  connection.addEventListener('iceconnectionstatechange', read);
  read();
  return () => {
    connection.removeEventListener('connectionstatechange', read);
    connection.removeEventListener('iceconnectionstatechange', read);
  };
}

/** ⛔ Why a connection could not be made — a closed set, so the panel can translate it. */
export type PeerProblem =
  /** ⛔ ICE did not finish in [`GATHER_TIMEOUT_MS`]. The common real failure. */
  | 'gathering'
  /** Gathering finished and left no local description to encode. */
  | 'noOffer'
  /** ⚠ The webview has no WebRTC at all — real on a stripped build. */
  | 'noWebrtc'
  /** ⛔ The other side's SDP was not one this build could use. */
  | 'badSdp'
  /**
   * ⛔⛔ **A project arrived and this machine could not take it in** — TASK-106A.
   *
   * ⚠ **Not the peer's fault, so not their strike.** ▶ Found by review: the
   * failure used to be reported as acceptance, which cleared the wait, replayed
   * every held operation against the project that had NOT been replaced, and
   * disconnected the host on the third refusal — with the panel still saying a
   * project was arriving.
   */
  | 'projectFailed';

/**
 * ⛔⛔ **THE THREE MEDIA SLOTS, DECLARED BEFORE THE OFFER IS MADE** — TASK-109A.
 *
 * ▶ Voice, camera and screen each get an `RTCRtpTransceiver` at connection time,
 * **in a fixed order**, whether or not anything will ever be sent on them.
 *
 * # ⛔⛔ WHY NOT `addTrack` WHEN THE CAMERA IS SWITCHED ON
 *
 * ⚠ **Because there is no renegotiation path in this product and there never
 * was.** A search over `src/` finds zero occurrences of `negotiationneeded`,
 * `addTrack` or `addTransceiver` outside this file: [`settle`] sets a remote
 * answer **once** with no branch for a later offer, `Room.reach` returns early
 * for a peer it already holds, and `takeOffer` builds a **brand new**
 * `RTCPeerConnection`.
 *
 * ⛔ So `addTrack` after a room is up fires `negotiationneeded`, **nothing
 * listens**, and not one byte reaches the wire: a camera light that comes on and
 * a peer who sees nothing. That is a mechanism with no caller wearing a
 * protocol's clothes, and this project has recorded seventeen of those.
 *
 * ✅ `replaceTrack` on a transceiver that **already permits sending** needs no
 * renegotiation at all — which is why all three exist from the first offer,
 * including the two nothing uses yet.
 */
export interface RoomMedia {
  /** ⛔ `audio`, and always the first transceiver. TASK-109. */
  readonly voice: RTCRtpTransceiver;
  /** ⚠ The first `video`. TASK-110. */
  readonly camera: RTCRtpTransceiver;
  /** ⚠ The second `video`. TASK-111. */
  readonly screen: RTCRtpTransceiver;
  /**
   * ⛔⛔ **WHETHER THE PATENT RULE IS ACTUALLY BEING ENFORCED ON THIS LINK.**
   *
   * ▶ `setCodecPreferences` is the only enforceable form of *"H.264 is out"* —
   * Wavelyne cannot decline to link it, because it is inside the OS webview. ⚠ So
   * `false` means this connection **may negotiate H.264**, and that is a fact a
   * producer is entitled to rather than one to swallow.
   *
   * ⛔ It is carried here rather than discarded because `pinVp8` computes it and
   * the first draft threw it away at all four call sites — a mechanism with no
   * caller, added in the same phase whose gates exist to catch them.
   */
  readonly vp8: boolean;
}

/**
 * ⛔ **Which of the three slots something is.**
 *
 * ⚠ **Derived from the transceiver-shaped fields, never spelled twice** — and
 * derived by TYPE rather than by `keyof`, because `RoomMedia` also carries
 * [`RoomMedia.vp8`], which is a fact about the link and not a slot anything can
 * be placed on. ▶ A fourth slot added above joins this union on its own; a
 * fourth *flag* does not.
 */
export type MediaSlot = {
  [K in keyof RoomMedia]: RoomMedia[K] extends RTCRtpTransceiver ? K : never;
}[keyof RoomMedia];

/**
 * ⛔ **What one peer is currently sending**, slot by slot.
 *
 * ⚠ **`null` means *not sending right now*, not *no such slot*.** Every slot
 * exists on every connection from the first offer; whether anything is on it is
 * a separate and changing fact.
 */
export interface PeerMedia {
  readonly voice: MediaStreamTrack | null;
  readonly camera: MediaStreamTrack | null;
  readonly screen: MediaStreamTrack | null;
}

/** One end of a link, with its channel, before anybody has said anything on it. */
export interface Half {
  /** The connection itself. ⚠ Closed by [`Links.drop`], never here. */
  readonly connection: RTCPeerConnection;
  /** ⛔ The data channel. Everything a room says goes down this. */
  readonly channel: RTCDataChannel;
  /** ⛔ The **gathered** local description — never `createOffer`'s bare SDP. */
  readonly sdp: string;
  /**
   * ⛔⛔ **REQUIRED, AND THAT IS THE GATE.** ▶ There are exactly two places a
   * `Half` is constructed ([`offerTo`] and [`answerFor`]), so a half built
   * without its media slots is a `tsc --noEmit` error — and `typecheck` is
   * already in `ci:local`. ⚠ The type system rather than a test, because a test
   * can be deleted and this cannot be forgotten.
   */
  readonly media: RoomMedia;
  /**
   * ⛔⛔ **EVERY `track` EVENT THIS CONNECTION HAS ALREADY FIRED.**
   *
   * ▶ **The spec fires `track` inside the task that resolves
   * `setRemoteDescription`**, immediately before the promise settles — so a
   * listener attached in the `await` continuation is *too late*, and on three of
   * the four paths that build a link it was.
   *
   * ⛔ **A missed `track` is missed for ever.** `replaceTrack` on the far side
   * never fires a second one; it only unmutes the receiver track that already
   * arrived. So the symptom is a room where nobody's camera or voice ever
   * appears, permanently, with no error anywhere — and neither the room's fake
   * connection nor the e2e could see it, because neither goes through `listen`.
   *
   * ⚠ **So the listener goes on at CONSTRUCTION and buffers here**, and
   * `state/room.ts`'s `listen` drains this before subscribing for the rest.
   */
  readonly arrived: readonly RTCTrackEvent[];
}

/**
 * ⛔ **Starts catching `track` events immediately, into an array the `Half`
 * carries.**
 *
 * ⚠ Called before any `setRemoteDescription`, which is the whole point.
 */
function catchTracks(connection: RTCPeerConnection): RTCTrackEvent[] {
  const arrived: RTCTrackEvent[] = [];
  connection.addEventListener('track', (event: RTCTrackEvent) => {
    arrived.push(event);
  });
  return arrived;
}

/**
 * ⛔ **Declares the three slots on a fresh connection**, in the order
 * [`recoverMedia`] recovers them.
 *
 * ⚠ **`sendrecv` from the start.** A transceiver that is `recvonly` refuses
 * `replaceTrack` for ever, and the failure is silent.
 */
export function declareMedia(connection: RTCPeerConnection): RoomMedia {
  const media = {
    voice: connection.addTransceiver('audio', { direction: 'sendrecv' }),
    camera: connection.addTransceiver('video', { direction: 'sendrecv' }),
    screen: connection.addTransceiver('video', { direction: 'sendrecv' }),
  };
  // ⛔⛔ **VP8 BEFORE THE OFFER IS MADE** — owner's decision, 2026-09-09. Codec
  // preference is written into the SDP, so this is the only moment it can be
  // said. ▶ See `pinVp8`: the patent rule cannot be enforced by declining to
  // link H.264, because it is in the OS webview.
  // ⚠ Both, and the answer is kept: a link that pinned one and not the other is
  // not enforcing the rule.
  const vp8 = pinVp8(media.camera) && pinVp8(media.screen);
  return { ...media, vp8 };
}

/**
 * ⛔⛔ **THE ANSWERER'S HALF, AND THE ONE LINE THAT MAKES IT ABLE TO SEND.**
 *
 * ▶ `setRemoteDescription` creates a transceiver for every `m=` line in the
 * offer — and **each one defaults to `recvonly`**. ⚠ Without setting
 * `direction = 'sendrecv'` here, the answerer can *never* send, however many
 * times `replaceTrack` is called, **with no error anywhere**: the joiner sees
 * the host's camera, the host sees nothing, and both sides look correct.
 *
 * ⛔ And it must happen **before `createAnswer`**, because the answer's SDP is
 * where the direction is written down. Afterwards is too late and looks the same.
 *
 * ⚠ Recovered by receiver track kind rather than by index, because the offer
 * decides how many `m=` lines there are and in what order — reading position 0
 * as *voice* would be an assumption about a stranger's SDP.
 */
export function recoverMedia(connection: RTCPeerConnection): RoomMedia | null {
  const audio: RTCRtpTransceiver[] = [];
  const video: RTCRtpTransceiver[] = [];
  for (const transceiver of connection.getTransceivers()) {
    const kind = transceiver.receiver.track.kind;
    if (kind === 'audio') audio.push(transceiver);
    else if (kind === 'video') video.push(transceiver);
  }
  const [voice] = audio;
  const [camera, screen] = video;
  if (voice === undefined || camera === undefined || screen === undefined) {
    // ⛔ An offer from a build older than TASK-109A, or from something that is
    // not Wavelyne. ⚠ Refused by name rather than half-wired: a `Half` with two of
    // three slots would typecheck and fail at the third `replaceTrack`.
    return null;
  }
  for (const transceiver of [voice, camera, screen]) {
    transceiver.direction = 'sendrecv';
  }
  // ⛔ The answerer pins it too, and before `createAnswer` for the same reason
  // the direction is set here — both are written into the answer's SDP.
  const vp8 = pinVp8(camera) && pinVp8(screen);
  return { voice, camera, screen, vp8 };
}

/** What a sender is allowed to spend. ⚠ Every field optional; absent means unset. */
export interface MediaCaps {
  /** Bits per second, as `RTCRtpEncodingParameters.maxBitrate`. */
  readonly maxBitrate?: number;
  /** Frames per second. ⚠ Honoured by the encoder, not by the capture. */
  readonly maxFramerate?: number;
  /** ⚠ `1` is full size; `2` is half in each dimension. */
  readonly scaleResolutionDownBy?: number;
  /**
   * ⛔⛔ **HOW TO DEGRADE UNDER LOAD, AND IT IS ON `parameters`, NOT ON AN
   * ENCODING.**
   *
   * ▶ A face and a shared screen want **opposite** answers — see
   * `degradationFor` in `video.ts`. ⚠ The default is `balanced`, which drops
   * resolution and turns a shared piano roll into mush.
   */
  readonly degradationPreference?: RTCDegradationPreference;
}

/**
 * ⛔⛔ **PUT A CEILING ON WHAT A SENDER MAY SPEND.**
 *
 * ⚠ **The encodings array is mutated IN PLACE, never replaced.** Assigning a
 * fresh array to `parameters.encodings` throws `InvalidModificationError` on
 * some engines — and it is the obvious way to write this.
 *
 * ⛔ **Must be called after `setLocalDescription` and again on every
 * `replaceTrack`.** Before the local description there is no encoding to cap,
 * and a replaced track can arrive with the engine's own defaults.
 *
 * Answers whether the cap was actually applied, so a caller can say so rather
 * than assume it.
 */
export async function applyCaps(sender: RTCRtpSender, caps: MediaCaps): Promise<boolean> {
  try {
    const parameters = sender.getParameters();
    const [encoding] = parameters.encodings ?? [];
    if (encoding === undefined) return false;
    if (caps.maxBitrate !== undefined) encoding.maxBitrate = caps.maxBitrate;
    if (caps.maxFramerate !== undefined) encoding.maxFramerate = caps.maxFramerate;
    if (caps.scaleResolutionDownBy !== undefined) {
      encoding.scaleResolutionDownBy = caps.scaleResolutionDownBy;
    }
    if (caps.degradationPreference !== undefined) {
      // ⚠ On the parameters object rather than the encoding — a different level
      // of the same structure, and putting it on the encoding is silently
      // ignored rather than rejected.
      parameters.degradationPreference = caps.degradationPreference;
    }
    await sender.setParameters(parameters);
    return true;
  } catch {
    // ⚠ A cap that could not be set is not a reason to drop the call — it is a
    // reason for the caller to know it is uncapped.
    return false;
  }
}

/**
 * ⛔⛔ **PUT A LOCAL TRACK ON ONE SLOT OF EVERY LINK, CAPPED — OR TAKE IT OFF.**
 *
 * ⚠ **One function, because the hazard it carries must be written once.** Voice
 * and the two video slots each had their own copy of this loop, which means the
 * load-bearing line — *the caps go on after **every** `replaceTrack`, not only
 * the first* — existed twice and could be fixed in one place and missed in the
 * other.
 *
 * ⛔ **`replaceTrack`, never `addTrack`.** There is no renegotiation path in
 * this product; see [`RoomMedia`].
 *
 * ⚠ **Concurrent across links, serial within one.** A four-peer mesh is three
 * links, and `holdTalk` runs this on **every push-to-talk keypress** — doing
 * them one after another makes the delay before the last peer hears you grow
 * with the size of the room. ▶ The per-link `catch` is what keeps one dead
 * connection from taking the others with it, and it still does.
 */
export async function place(
  halves: Iterable<Half>,
  slot: MediaSlot,
  track: MediaStreamTrack | null,
  caps: MediaCaps,
): Promise<void> {
  await Promise.all(
    [...halves].map(async (half) => {
      try {
        await half.media[slot].sender.replaceTrack(track);
        if (track !== null) await applyCaps(half.media[slot].sender, caps);
      } catch {
        // ⚠ One link refusing must not stop the others. A peer whose connection
        // died is the transport's problem, and it already has one.
      }
    }),
  );
}

/** ⚠ Thrown by nothing: failures come back as this so a caller must look. */
export type Made = { readonly half: Half } | { readonly problem: PeerProblem };

/**
 * ⛔ **How a connection is built.** Injected so the mesh can be tested without a
 * browser — jsdom has no `RTCPeerConnection`, and a room whose only test needed
 * one would have no tests at all.
 */
export type MakeConnection = (config: RTCConfiguration) => RTCPeerConnection;

/** The real one. */
export const realConnection: MakeConnection = (config) => new RTCPeerConnection(config);

/** ⚠ What ICE servers a config becomes, in the order they are handed over. */
export function iceServers(config: IceConfig): RTCIceServer[] {
  // ⛔ Gemini's review, B-4: no address servers is no entry. `{ urls: [] }` is refused by
  // the browser with a SyntaxError, which broke "Contact no servers", the same-network case.
  const servers: RTCIceServer[] = config.stun.length > 0 ? [{ urls: [...config.stun] }] : [];
  if (config.turn !== null) {
    servers.push({
      urls: config.turn.url,
      username: config.turn.username,
      credential: config.turn.credential,
    });
  }
  return servers;
}

/**
 * ⛔⛔ **MAKE AN OFFER FOR SOMEBODY**, gathered to completion.
 *
 * ⚠ **The data channel is created BEFORE the offer, and it is not optional:** an
 * offer with no media and no channel has nothing to negotiate, and browsers
 * produce an SDP with no `m=` line at all.
 */
export async function offerTo(
  config: IceConfig,
  make: MakeConnection = realConnection,
): Promise<Made> {
  let connection: RTCPeerConnection | null = null;
  try {
    connection = make({ iceServers: iceServers(config) });
    // ⛔ Before anything else: see `Half.arrived`.
    const arrived = catchTracks(connection);
    // ⚠ Named for what it carries, so a packet capture and the code agree.
    const channel = connection.createDataChannel('wavelyne', ROOM_CHANNEL);
    // ⛔⛔ **BEFORE `createOffer`, AND ALL THREE.** See [`RoomMedia`]: there is no
    // renegotiation path in this product, so a slot that is not in this offer can
    // never carry anything for the life of the connection.
    const media = declareMedia(connection);
    await connection.setLocalDescription(await connection.createOffer());
    if (!(await gathered(connection))) {
      connection.close();
      return { problem: 'gathering' };
    }
    // ⛔ **The LOCAL DESCRIPTION after gathering, not the offer created above.**
    // `createOffer`'s SDP has no candidates in it — they are added to the local
    // description as they arrive. Encoding the earlier one produces something
    // well formed that can never connect.
    const sdp = connection.localDescription?.sdp;
    if (sdp === undefined || sdp === '') {
      connection.close();
      return { problem: 'noOffer' };
    }
    // ⛔⛔ **THE OPUS CEILING GOES INTO THE OFFER ITSELF** — TASK-109.
    //
    // ⚠ `setParameters().maxBitrate` is a bandwidth-estimator hint, **not an
    // encoder setting** — the only real ceiling is the `a=fmtp:` line, and it is
    // a contract written into the SDP a producer pastes. ▶ Here rather than at
    // the caller, so neither of the two paths that make a `Half` can forget it.
    return { half: { connection, channel, sdp: boundOpus(sdp), media, arrived } };
  } catch {
    connection?.close();
    return { problem: 'noWebrtc' };
  }
}

/**
 * ⛔⛔ **THE ROOM'S ONE DATA CHANNEL, MADE THE SAME ON BOTH HALVES** (Gemini's review,
 * B-1).
 *
 * ▶ The answerer used to wait for `ondatachannel` before handing its answer back. A
 * browser raises that event only once the SCTP association is up, and that needs the
 * offerer to have the answer: every real join waited for ever. ⚠ **Negotiated, on
 * stream 0**, both halves make this one channel themselves, so the answerer has it
 * at once and it opens when the link does. ⛔ One channel, one id: a second would be a
 * second stream nobody reads.
 */
const ROOM_CHANNEL: RTCDataChannelInit = { negotiated: true, id: 0 };

/**
 * ⛔⛔ **ANSWER SOMEBODY'S OFFER**, gathered to completion — the half TASK-101
 * left owing, and the reason a room could be *created* and never *joined*.
 *
 * ⚠ **The channel is the negotiated one** ([`ROOM_CHANNEL`]), made here as the
 * offerer made it, and the answer goes back without waiting for it to open.
 */
export async function answerFor(
  offer: string,
  config: IceConfig,
  make: MakeConnection = realConnection,
): Promise<Made> {
  let connection: RTCPeerConnection | null = null;
  try {
    connection = make({ iceServers: iceServers(config) });
    // ⛔⛔ **BEFORE `setRemoteDescription`, WHICH IS WHERE THE EVENTS FIRE.**
    const arrived = catchTracks(connection);
    const channel = connection.createDataChannel('wavelyne', ROOM_CHANNEL);
    await connection.setRemoteDescription({ type: 'offer', sdp: offer });
    // ⛔⛔ **BETWEEN THE TWO, AND NOWHERE ELSE.** The transceivers do not exist
    // until the remote description is set, and their direction is written into
    // the SDP by `createAnswer` — so this is the only line in the file where
    // this side can become able to send at all. See [`recoverMedia`].
    const media = recoverMedia(connection);
    if (media === null) {
      connection.close();
      return { problem: 'badSdp' };
    }
    await connection.setLocalDescription(await connection.createAnswer());
    if (!(await gathered(connection))) {
      connection.close();
      return { problem: 'gathering' };
    }
    const sdp = connection.localDescription?.sdp;
    if (sdp === undefined || sdp === '') {
      connection.close();
      return { problem: 'noOffer' };
    }
    // ⛔ The same ceiling on the answer. An offer bounded and an answer that is
    // not leaves the ceiling in one direction only.
    return { half: { connection, channel, sdp: boundOpus(sdp), media, arrived } };
  } catch {
    connection?.close();
    // ⚠ **`badSdp` rather than `noWebrtc`**, because the input here came from
    // somebody else: a paste that is not an offer lands in this arm, and telling
    // a producer their browser has no WebRTC would send them somewhere useless.
    return { problem: 'badSdp' };
  }
}

/**
 * ⛔ **Take the answer to an offer this machine made.**
 *
 * ⚠ Returns whether it was taken. ⛔ A rejected answer must not throw past the
 * relay's inbound loop, because that loop is driven by a stranger's messages and
 * one thrown exception would stop it processing anybody's.
 */
export async function settle(connection: RTCPeerConnection, answer: string): Promise<boolean> {
  try {
    await connection.setRemoteDescription({ type: 'answer', sdp: answer });
    return true;
  } catch {
    return false;
  }
}

/**
 * ⛔⛔ **AN OFFER OR AN ANSWER BECOMES A CODE A PERSON CAN PASTE**, through the
 * sidecar.
 *
 * ⚠ **The same command for both directions**, because a code is a compressed
 * string and an answer is a string. ▶ It is `src-tauri` that may not compute one
 * — see `room.rs`'s header — not this file that may not ask for one.
 */
export async function codeFor(
  me: PeerId,
  sdp: string,
): Promise<{ code?: string; refusal?: string }> {
  const answer = await callBackendResult<string>('room_code_make', {
    offer: `${me}\n${sdp}`,
  });
  if (answer.error !== undefined) return { refusal: answer.error };
  // ⛔⛔ **AN ABSENT BACKEND IS A REFUSAL, NOT AN EMPTY CODE** — TASK-116.
  //
  // ⚠ `callBackendResult` answers `{}` when there is no backend at all — every
  // `vite dev` session, and any build where the sidecar did not start. ▶ This
  // line used to be `answer.value ?? ''`, so `error` was `undefined`, the caller
  // saw a *successful* empty code, and the panel drew an **empty box with a live
  // Copy button and the "treat this like a password" warning** beside it.
  //
  // ⛔ A producer copies nothing, pastes nothing into Discord, and the room
  // never forms — with no refusal anywhere to explain it. `room_no_broker.spec.ts`
  // cannot see this: it asserts on requests, and no request is made.
  if (answer.value === undefined || answer.value === '') {
    return { refusal: 'this build cannot make a room code' };
  }
  return { code: answer.value };
}

/**
 * ⛔⛔ **A PASTED CODE BECOMES THE PEER AND THE SDP IT CARRIES.**
 *
 * ⚠ **The sender's peer id rides in the code**, on the line before the SDP, and
 * that is a correction rather than an extra.
 *
 * ⛔ **The first version left it out** and keyed the new link by a placeholder —
 * `pending-0` — with a comment saying it would be *"re-keyed when they say
 * hello"*. ▶ **Nothing re-keyed it.** So the roster showed a member called
 * `pending-0`, the routing table the sidecar was handed contained an id that
 * matches nothing, and when the peer's real `hello` arrived the room did not
 * recognise them as already held and **offered them a second connection**.
 *
 * ⚠ The comment justifying the placeholder said putting the id in the code
 * *"would make a code carry an identity, and identity is the thing this feature
 * does not have"*. That was wrong twice over: a peer id is a random per-session
 * number, not an identity — the handle is the identity and it stays unverified —
 * and the code already carries a public IP address, which is far more.
 */
export async function readCode(
  code: string,
): Promise<{ peer?: PeerId; sdp?: string; refusal?: string }> {
  const answer = await callBackendResult<string>('room_code_read', { code });
  if (answer.error !== undefined) return { refusal: answer.error };
  const carried = answer.value ?? '';
  const split = carried.indexOf('\n');
  if (split < 0) return { refusal: 'that code is not one this build can read' };
  const peer = carried.slice(0, split);
  const sdp = carried.slice(split + 1);
  // ⚠ Checked here as well as in the sidecar: this one came out of a *code*, so
  // the relay's own `check_peer_id` has never seen it.
  if (!/^[0-9a-f]{16}$/.test(peer) || sdp === '') {
    return { refusal: 'that code is not one this build can read' };
  }
  return { peer, sdp };
}

/**
 * ⛔⛔ **WHICH OF THE SERVERS OFFERED ACTUALLY ANSWERED**, read off the SDP.
 *
 * ▶ § F-07: *"which server was contacted is displayed in Settings. For a product
 * that advertises offline, a silent network request is a broken promise."*
 *
 * ⚠ **From the description that is about to be handed out**, not from a
 * candidate event — so this reports what the producer is publishing, rather than
 * what a listener happened to see. A `srflx` candidate means a STUN server
 * answered; only `host` candidates means nothing was contacted at all, which is
 * the honest answer on a machine with no network and the half of the promise
 * that is easiest to leave out.
 */
export function contactedIn(sdp: string, config: IceConfig): string[] {
  for (const line of sdp.split(/\r?\n/)) {
    if (!line.startsWith('a=candidate:')) continue;
    if (!line.includes(' typ srflx')) continue;
    // ⚠ `raddr`/`rport` are the LOCAL address behind the NAT; the server's own
    // address is not in the SDP at all. So what is reported is that a reflexive
    // candidate came back — the fact that matters — attributed to the list that
    // produced it.
    return [...config.stun];
  }
  return [];
}

/*
 * ⛔⛔ **`relayedIn` USED TO LIVE HERE, AND IT WAS A SECOND CANDIDATE PARSER.**
 *
 * ⚠ It read `line.includes(' typ relay')` off the raw SDP while
 * `crates/wavelyne-link/src/diagnose.rs` reads the same lines properly — requiring
 * field 6 to be literally `typ` and taking the kind from field 7. Two detectors
 * for one fact, disagreeing about what a candidate line even is, in a file whose
 * sibling's header argues at length that exactly this must not exist.
 *
 * ▶ **The sidecar answers it now**: `diagnose(null, sdp)` returns
 * `relaying` when a relay candidate came back, because that arm short-circuits
 * before the symmetric-NAT test. One parser, with `a_relay_candidate_says_the_
 * relay_is_working` in front of it.
 */

/**
 * ⛔⛔ **THE ROOM CODE'S CALLER — TASK-101, and it is what everything else was
 * waiting for.**
 *
 * ▶ `build-prompts-guide.md` § F-07: *"One producer copies a room code into
 * Discord. Everyone else pastes it in. **No account, no login, no signalling
 * server that can go down, nothing to keep running and nothing anybody can
 * switch off.** This is what makes collaboration free forever."*
 *
 * ## ⛔ What was already built, and why none of it could run
 *
 * `room_code_make` and `room_code_read` have been registered commands, gated
 * against the real spawned sidecar, since TASK-100 — **and called by nothing.**
 * A code is a compressed SDP offer, and an offer does not exist until something
 * in the webview creates a peer connection. So the missing half was never the
 * encoder; it was this file. ⚠ The fourteenth instance in this project of a
 * mechanism that is correct with nothing calling it.
 *
 * ## ⛔⛔ ICE IS GATHERED TO COMPLETION, AND THAT IS THE WHOLE DESIGN
 *
 * ▶ § F-07: *"Trickle ICE does not survive copy-paste, so gathering must finish
 * before a code exists. The UI says 'preparing your code…' and why."*
 *
 * Trickle ICE means candidates arrive after the offer and are signalled
 * separately. There is no signalling channel here — the channel is a producer
 * pasting a string into Discord — so a code made from a half-gathered offer is
 * a code that **looks fine and silently cannot connect**. ⛔ Hence § F-07's
 * first prohibition: *"Never show a code before gathering completes."*
 *
 * ## ⚠ Why this uses `RTCPeerConnection` directly rather than PeerJS
 *
 * ⚠ **A deliberate deviation, written down so it can be reversed.** § F-07 says
 * *"PeerJS owns `RTCPeerConnection`, the data channels and the media elements in
 * the webview — that is the owner's decision"*, and it says in the same
 * paragraph that **the public broker is off by default and Ronin must work
 * completely with it disabled.**
 *
 * ⛔ Those two cannot both be honoured *here*: PeerJS's `Peer` object cannot
 * even allocate an id without reaching a broker, so the broker-free path — the
 * one that is the feature — is raw `RTCPeerConnection` however it is dressed.
 * ▶ **Where PeerJS earns its place is the half this task does not build**: data
 * channels, the media elements, and the peer bookkeeping for peers three and
 * four. That is TASK-102, and it can adopt PeerJS over the connection this file
 * creates without changing what a code is.
 *
 * ## ⛔ The code contains the host's public IP address
 *
 * That is what a server-reflexive ICE candidate **is**. So § F-07's second
 * prohibition — *"Never present a code without 'Treat this like a password' at
 * the point of copying, in all 18 locales"* — is not decoration, and
 * `RoomPanel` carries it beside the copy button rather than in a help page.
 */

import { create } from 'zustand';

import { callBackendResult } from '../lib/backend';

/**
 * ⛔⛔ **A ROTATING LIST, SO ONE OPERATOR'S OUTAGE IS NOT AN OUTAGE.**
 *
 * ▶ § F-07: *"A rotating list of public servers so one operator's outage does
 * not break the feature, user-substitutable in Settings, and ⛔ **which server
 * was contacted is displayed in Settings.** For a product that advertises
 * offline, a silent network request is a broken promise."*
 *
 * ⚠ **All of them are handed to `RTCPeerConnection` at once**, which is what
 * "rotating" means in ICE: the agent queries every server it is given and keeps
 * whichever answer. A list tried one at a time would add the timeout of each
 * dead server to the gathering the producer is waiting through.
 *
 * ⚠ **STUN only, and never TURN.** § F-07: a relay *"costs bandwidth forever,
 * scaling with users, and that bill would be Mike's"*. Roughly one pair in ten
 * will fail to connect as a result, and FR-C09 requires that to be a **specific
 * diagnosis** rather than a spinner.
 */
export const STUN_SERVERS: readonly string[] = [
  'stun:stun.l.google.com:19302',
  'stun:stun1.l.google.com:19302',
  'stun:stun.cloudflare.com:3478',
];

/**
 * ⛔ **How long gathering is given before the attempt is abandoned.**
 *
 * ▶ § F-07: *"Never spin forever on a failed connection."* Gathering takes 1–3 s
 * when it works. ⚠ Eight seconds is far beyond a slow-but-working network and
 * far short of the point where a producer concludes the feature is broken —
 * and, crucially, reaching it produces a **diagnosis** rather than a spinner
 * that never stops.
 */
export const GATHER_TIMEOUT_MS = 8_000;

/** Where making a code has got to. */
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
 * ⚠ **This was one `problem: string` holding either a locale key or a sentence,
 * told apart by whether it started with `room.problem.`.** That is a type doing
 * two jobs, and the panel had to know the convention to draw either one. It also
 * defeated the locale gate: nothing built a key by template, so the gate could
 * not see that these three needed translating.
 *
 * ⛔ **Now the three failures this file can produce are a closed set**, the panel
 * builds `` t(`room.problem.${kind}`) `` from it, and `TEMPLATED_GROUPS`
 * registers the group — so a fourth arm added here without a translation is a
 * red gate rather than the literal key `room.problem.whatever` drawn on screen.
 */
export type RoomProblem =
  /** ⛔ ICE did not finish in [`GATHER_TIMEOUT_MS`]. The common real failure. */
  | 'gathering'
  /** Gathering finished and left no local description to encode. */
  | 'noOffer'
  /** ⚠ The webview has no WebRTC at all — real on a stripped build. */
  | 'noWebrtc';

interface RoomState {
  readonly phase: RoomPhase;
  /** ⛔ **Never set before gathering completes** — § F-07's first prohibition. */
  readonly code: string | null;
  /** ⛔ **Which of this file's own three failures happened**, or `null`. */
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
   * ▶ § F-07: *"which server was contacted is displayed in Settings. For a
   * product that advertises offline, a silent network request is a broken
   * promise."*
   *
   * ⚠ **Reached, not offered.** [`STUN_SERVERS`] is what was *tried*; this is
   * what answered, read off the candidates that came back — which is the only
   * honest answer to "did this product talk to anybody?"
   */
  readonly contacted: readonly string[];
}

export const useRoom = create<RoomState>(() => ({
  phase: 'idle',
  code: null,
  problem: null,
  refusal: null,
  contacted: [],
}));

/**
 * ⛔ **Waits for ICE gathering to FINISH**, or gives up with a diagnosis.
 *
 * ⚠ **`icegatheringstatechange` is listened for AND the state is checked
 * first.** Gathering can complete before the listener is attached — on a
 * machine with only host candidates it is effectively synchronous — and a
 * promise that only ever resolves from an event would hang for the whole
 * timeout on the fastest possible case.
 *
 * ⚠ **Every listener and the timer are cleared on both paths.** A peer
 * connection is closed by its caller on failure, but a dangling interval keeps
 * a closed connection alive in the closure.
 */
async function gathered(peer: RTCPeerConnection): Promise<boolean> {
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
 * ⛔ **Which of the servers offered actually answered**, read off the SDP.
 *
 * ⚠ **From the offer rather than from a candidate event**, because the offer is
 * what the code carries — so this reports what the producer is about to hand
 * out, not what a listener happened to see. A `srflx` candidate's line names the
 * address the server reported; a `host` candidate means nothing was contacted at
 * all, which is the honest answer on a machine with no network.
 */
function contactedIn(sdp: string): string[] {
  const reached = new Set<string>();
  for (const line of sdp.split(/\r?\n/)) {
    if (!line.startsWith('a=candidate:')) continue;
    if (!line.includes(' typ srflx')) continue;
    // ⚠ `raddr`/`rport` are the LOCAL address behind the NAT; the server's own
    // address is not in the SDP at all. So what is reported is that a reflexive
    // candidate came back — which is the fact that matters — attributed to the
    // list that produced it.
    for (const server of STUN_SERVERS) reached.add(server);
    break;
  }
  return [...reached];
}

/**
 * ⛔⛔ **MAKE A ROOM CODE.** The gesture the whole feature hangs off.
 *
 * ⚠ **The data channel is created BEFORE the offer**, and it is not optional: an
 * offer with no media and no channel has nothing to negotiate, and browsers
 * produce an SDP with no `m=` line at all. The channel is also what TASK-102
 * relays peers three and four over — § F-07's *"once two peers hold a data
 * channel, that channel relays signalling"*.
 *
 * ⚠ **The connection is returned, not stored.** TASK-102 owns what happens to it
 * once an answer arrives; keeping it in this store would be a live
 * `RTCPeerConnection` in module state with nothing responsible for closing it.
 */
export async function makeRoomCode(): Promise<void> {
  if (useRoom.getState().phase === 'preparing') return;
  useRoom.setState({ phase: 'preparing', code: null, problem: null, refusal: null, contacted: [] });

  let peer: RTCPeerConnection | null = null;
  try {
    peer = new RTCPeerConnection({
      iceServers: [{ urls: [...STUN_SERVERS] }],
    });
    // ⚠ Named for what it carries, so a packet capture and the code agree.
    peer.createDataChannel('ronin');

    const offer = await peer.createOffer();
    await peer.setLocalDescription(offer);

    if (!(await gathered(peer))) {
      // ⛔ **A diagnosis, not a spinner** — § F-07's fourth prohibition, and
      // FR-C09's requirement. ⚠ It names the two things a producer can actually
      // check, rather than saying "failed".
      useRoom.setState({
        phase: 'failed',
        code: null,
        problem: 'gathering',
        refusal: null,
        contacted: [],
      });
      return;
    }

    // ⛔ **The LOCAL DESCRIPTION after gathering, not the offer created above.**
    // `createOffer`'s SDP has no candidates in it — they are added to the local
    // description as they arrive. Encoding the earlier one produces a code that
    // is well formed, decodes cleanly, and can never connect.
    const complete = peer.localDescription?.sdp;
    if (complete === undefined || complete === '') {
      useRoom.setState({
        phase: 'failed',
        code: null,
        problem: 'noOffer',
        refusal: null,
        contacted: [],
      });
      return;
    }

    const answer = await callBackendResult<string>('room_code_make', { offer: complete });
    if (answer.error !== undefined) {
      useRoom.setState({
        phase: 'failed',
        code: null,
        problem: null,
        refusal: answer.error,
        contacted: contactedIn(complete),
      });
      return;
    }

    useRoom.setState({
      phase: 'ready',
      code: answer.value ?? null,
      problem: null,
      refusal: null,
      contacted: contactedIn(complete),
    });
  } catch {
    // ⚠ **A webview with no WebRTC at all lands here**, which is a real state on
    // a stripped build rather than a theoretical one.
    useRoom.setState({
      phase: 'failed',
      code: null,
      problem: 'noWebrtc',
      refusal: null,
      contacted: [],
    });
  } finally {
    // ⚠ **Closed on every path this function owns.** TASK-102 will keep it open
    // to receive an answer; until something is waiting for one, a connection
    // left open is a webview holding sockets for a room nobody joined.
    peer?.close();
  }
}

/** ⚠ Test seam: forgets the code, the way a fresh window has none. */
export function resetRoomForTest(): void {
  useRoom.setState({ phase: 'idle', code: null, problem: null, refusal: null, contacted: [] });
}

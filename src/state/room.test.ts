/**
 * ⛔⛔ **TASK-101: A ROOM CODE IS MADE FROM A FINISHED OFFER, OR NOT AT ALL.**
 *
 * ▶ `build-prompts-guide.md` § F-07 lists four things this feature must never
 * do. Three of them are properties of `state/room.ts` and they are asserted
 * here; the fourth — *"never present a code without 'Treat this like a
 * password'"* — is a property of the panel and of the eighteen catalogues, and
 * the locale gate already holds that end.
 *
 * ## ⚠ Why `RTCPeerConnection` is faked rather than driven
 *
 * ⛔ **jsdom has no WebRTC at all**, so there is nothing real to drive: a test
 * that used the browser's own object would assert on `undefined`. The fake here
 * is deliberately *hostile in the way a real network is* — it can complete
 * gathering late, never, or immediately — because those three are the cases the
 * feature exists to handle and the ones a happy-path fake would hide.
 *
 * ⚠ **What is NOT faked is the rule under test.** The assertions are about what
 * reaches `room_code_make` and what the store holds afterwards, which is the
 * behaviour a producer sees.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackendResult } from '../lib/backend';
import { GATHER_TIMEOUT_MS } from '../lib/room/peer';
import {
  adoptProject,
  holdForTest,
  leaveRoom,
  makeRoomCode,
  resetRoomForTest,
  takeAnswer,
  takeIn,
  useRoom,
} from './room';

vi.mock('../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: 'WAVELYNE1 TEST' })),
}));

const backend = vi.mocked(callBackendResult);

/** The SDP `createOffer` hands back — ⛔ **no candidates in it**, as in life. */
const BARE_OFFER = 'v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\n';

/**
 * The local description AFTER gathering — the one with candidates.
 *
 * ⚠ **A `srflx` line, because that is what a STUN server answering looks like**
 * and what `contactedIn` reads. `raddr` is the local address behind the NAT.
 */
const GATHERED_SDP = `${BARE_OFFER}a=candidate:1 1 udp 1686052607 203.0.113.7 54321 typ srflx raddr 192.168.1.5 rport 54321\r\n`;

/** An SDP with only host candidates — a machine that reached nobody. */
const LOCAL_ONLY_SDP = `${BARE_OFFER}a=candidate:1 1 udp 2130706431 192.168.1.5 54321 typ host\r\n`;

interface FakeOptions {
  /** How gathering behaves: at once, after a tick, or never. */
  readonly gathering: 'immediate' | 'later' | 'never';
  /** What `localDescription.sdp` answers once gathering is done. */
  readonly sdp?: string;
  /** ⛔ Throw on construction — a webview with no WebRTC. */
  readonly absent?: boolean;
}

let closed = 0;

function install(options: FakeOptions): void {
  closed = 0;
  if (options.absent === true) {
    // ⚠ A constructor that throws is what a stripped webview actually does.
    vi.stubGlobal(
      'RTCPeerConnection',
      class {
        constructor() {
          throw new Error('RTCPeerConnection is not defined');
        }
      },
    );
    return;
  }

  vi.stubGlobal(
    'RTCPeerConnection',
    class {
      iceGatheringState = options.gathering === 'immediate' ? 'complete' : 'gathering';
      localDescription: { sdp: string } | null = null;
      private listeners: (() => void)[] = [];

      createDataChannel(): void {
        // ⚠ Present so the call is legal; the channel itself is TASK-102's.
      }

      // ⛔⛔ **THE THREE MEDIA SLOTS — TASK-109A.** ⚠ Modelled rather than
      // stubbed away: `offerTo` declares all three before `createOffer` and
      // `answerFor` recovers them by receiver track kind, so a fake that
      // returned `undefined` would make every room test fail for a reason that
      // has nothing to do with what it is testing.
      //
      // ⚠ The transceivers carry a `receiver.track.kind` because that is what
      // `recoverMedia` routes on — two of the three are `video`, so `kind` is
      // the only thing that distinguishes audio from the rest, and identity is
      // what separates camera from screen.
      private transceivers: { direction: string; receiver: { track: { kind: string } } }[] = [];

      addTransceiver(kind: string, init: { direction: string }): unknown {
        const transceiver = {
          direction: init.direction,
          receiver: { track: { kind } },
          sender: {
            replaceTrack: () => Promise.resolve(),
            getParameters: () => ({ encodings: [{}] }),
          },
        };
        this.transceivers.push(transceiver);
        return transceiver;
      }

      getTransceivers(): unknown[] {
        return this.transceivers;
      }

      createOffer(): Promise<{ sdp: string; type: string }> {
        return Promise.resolve({ sdp: BARE_OFFER, type: 'offer' });
      }

      setLocalDescription(): Promise<void> {
        // ⛔ **The bare offer first**, exactly as a browser does: candidates are
        // appended to the local description as they arrive.
        this.localDescription = { sdp: BARE_OFFER };
        if (options.gathering === 'immediate') {
          this.localDescription = { sdp: options.sdp ?? GATHERED_SDP };
        }
        if (options.gathering === 'later') {
          // ⚠ On a later turn, so `gathered()` has attached its listener — the
          // ordering the real event has.
          setTimeout(() => {
            this.localDescription = { sdp: options.sdp ?? GATHERED_SDP };
            this.iceGatheringState = 'complete';
            for (const fire of this.listeners) fire();
          }, 5);
        }
        return Promise.resolve();
      }

      addEventListener(_name: string, fire: () => void): void {
        this.listeners.push(fire);
      }

      removeEventListener(_name: string, fire: () => void): void {
        this.listeners = this.listeners.filter((each) => each !== fire);
      }

      close(): void {
        closed += 1;
      }
    },
  );
}

describe('⛔ TASK-101 — the room code', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
    backend.mockResolvedValue({ value: 'WAVELYNE1 TEST' });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  /**
   * ⛔ Gemini's review (2026-12-01), B-18: leaving while the code was still being made let the
   * setup finish afterwards: the left room came back as `ready` with a code, its connection kept
   * open and reachable by nothing.
   */
  it('⛔ a room left while its code was being made stays left, its connection closed', async () => {
    install({ gathering: 'later' });
    const making = makeRoomCode();
    await leaveRoom();
    await making;
    expect(useRoom.getState().phase).not.toBe('ready');
    expect(useRoom.getState().code).toBeNull();
    expect(closed).toBeGreaterThan(0);
  });

  it('⛔⛔ sends the offer WITH its candidates, never the bare one', async () => {
    // ⛔ **The defect this whole task is about.** `createOffer`'s SDP has no
    // candidates; they are added to the local description as they arrive. A code
    // made from the earlier one is well formed, decodes cleanly, and can never
    // connect — and nothing downstream can tell the difference.
    install({ gathering: 'later' });

    await makeRoomCode();

    const call = backend.mock.calls.find(([command]) => command === 'room_code_make');
    expect(call).toBeDefined();
    const sent = (call?.[1] as { offer: string }).offer;
    expect(sent).toContain('typ srflx');
    expect(sent).not.toBe(BARE_OFFER);
  });

  it('⛔ never asks for a code when gathering does not finish', async () => {
    // ▶ § F-07: *"Never show a code before gathering completes."* ⚠ The strong
    // form: not "shows no code", but **does not ask** — a backend that was asked
    // would have made one.
    vi.useFakeTimers();
    install({ gathering: 'never' });

    const making = makeRoomCode();
    await vi.advanceTimersByTimeAsync(GATHER_TIMEOUT_MS + 100);
    await making;

    expect(backend.mock.calls.filter(([command]) => command === 'room_code_make')).toHaveLength(0);
    expect(useRoom.getState().phase).toBe('failed');
    expect(useRoom.getState().problem).toBe('gathering');
    expect(useRoom.getState().code).toBeNull();
  });

  it('⛔ ends in a diagnosis rather than spinning for ever', async () => {
    // ▶ § F-07: *"Never spin forever on a failed connection."* ⚠ The assertion
    // that matters is `phase !== 'preparing'` — a store left preparing IS the
    // spinner, whatever the screen draws.
    vi.useFakeTimers();
    install({ gathering: 'never' });

    const making = makeRoomCode();
    await vi.advanceTimersByTimeAsync(GATHER_TIMEOUT_MS + 100);
    await making;

    expect(useRoom.getState().phase).not.toBe('preparing');
  });

  it('holds the code the sidecar answers with once gathering completes', async () => {
    install({ gathering: 'immediate' });

    await makeRoomCode();

    expect(useRoom.getState().phase).toBe('ready');
    expect(useRoom.getState().code).toBe('WAVELYNE1 TEST');
    expect(useRoom.getState().problem).toBeNull();
  });

  it('⛔ says a server was contacted only when one actually answered', async () => {
    // ▶ § F-07: *"which server was contacted is displayed… a silent network
    // request is a broken promise."* ⚠ **Both halves.** A panel that always
    // listed the servers it was configured with would be a promise kept by
    // coincidence, and would lie on a machine that reached nobody.
    install({ gathering: 'immediate', sdp: GATHERED_SDP });
    await makeRoomCode();
    expect(useRoom.getState().contacted.length).toBeGreaterThan(0);

    resetRoomForTest();
    install({ gathering: 'immediate', sdp: LOCAL_ONLY_SDP });
    await makeRoomCode();
    expect(useRoom.getState().contacted).toEqual([]);
  });

  it("⚠ keeps the sidecar's own refusal apart from our own failures", async () => {
    // ⛔ Two fields, two meanings — see `RoomProblem`. A sentence from another
    // process must never be drawn through `t()`.
    install({ gathering: 'immediate' });
    backend.mockResolvedValue({ error: 'the room sidecar is not running' });

    await makeRoomCode();

    expect(useRoom.getState().phase).toBe('failed');
    expect(useRoom.getState().problem).toBeNull();
    expect(useRoom.getState().refusal).toBe('the room sidecar is not running');
  });

  it('⚠ a webview with no WebRTC is a diagnosis, not a crash', async () => {
    install({ gathering: 'immediate', absent: true });

    await makeRoomCode();

    expect(useRoom.getState().phase).toBe('failed');
    expect(useRoom.getState().problem).toBe('noWebrtc');
  });

  it('⛔⛔ KEEPS the connection open on success, and closes it on every failure', async () => {
    // ⛔⛔ **THIS ASSERTION IS THE REVERSE OF WHAT IT WAS, AND DELIBERATELY.**
    //
    // ⚠ TASK-101 closed the connection in a `finally` and said why: *"until
    // something is waiting for one, a connection left open is a webview holding
    // sockets for a room nobody joined."* ▶ **Something is waiting for one
    // now.** `takeAnswer` is what a host does with the code that comes back, and
    // a closed connection cannot take it — so a code that succeeded must leave
    // its offer alive, and one that failed must not.
    install({ gathering: 'immediate' });
    await makeRoomCode();
    expect(closed, 'a code waiting for an answer must stay open').toBe(0);

    // ⚠ And the failure path still closes: a refused code has nothing to wait for.
    resetRoomForTest();
    install({ gathering: 'immediate' });
    backend.mockResolvedValue({ error: 'refused' });
    await makeRoomCode();
    expect(closed, 'a refused code leaves nothing to hold open').toBe(1);
  });

  it('⛔ closes the connection when gathering never finishes', async () => {
    vi.useFakeTimers();
    install({ gathering: 'never' });

    const making = makeRoomCode();
    await vi.advanceTimersByTimeAsync(GATHER_TIMEOUT_MS + 100);
    await making;

    expect(closed).toBe(1);
  });

  it('⚠ a second press while preparing does not start a second attempt', async () => {
    vi.useFakeTimers();
    install({ gathering: 'later' });

    const first = makeRoomCode();
    const second = makeRoomCode();
    await vi.advanceTimersByTimeAsync(50);
    await Promise.all([first, second]);

    expect(backend.mock.calls.filter(([command]) => command === 'room_code_make')).toHaveLength(1);
  });
});

describe('⛔⛔ a pasted code cannot take over somebody already in the room', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
    backend.mockResolvedValue({ value: 'WAVELYNE1 TEST' });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /**
   * ⛔⛔ **Security review, 2026-09-24 — the paste path's half of the takeover.**
   *
   * ▶ An answer code carries the id of the peer who made it, and that id is
   * whatever the code says. M, invited by this host, can write B's id into the
   * answer — B is in the roster, so the id is public. ⚠ `takeAnswer` used to
   * settle it and hand the link to `hold`, which REPLACED B's: from then on M
   * *was* B on this machine. The relayed path refuses an offer from a held peer;
   * this is the same rule on the path a human pastes.
   */
  it('refuses an answer code that names a peer this machine already holds', async () => {
    install({ gathering: 'immediate' });
    await makeRoomCode();

    const B = '0000000000000b22';
    let heldClosed = 0;
    holdForTest(B, {
      connection: {
        addEventListener: () => undefined,
        close: () => {
          heldClosed += 1;
        },
      },
      channel: { addEventListener: () => undefined, readyState: 'open', send: () => undefined },
      sdp: 'v=0',
      media: {
        voice: { receiver: {}, sender: {} },
        camera: { receiver: {}, sender: {} },
        screen: { receiver: {}, sender: {} },
        vp8: true,
      },
      arrived: [],
    } as unknown as Parameters<typeof holdForTest>[1]);

    backend.mockImplementation((command) =>
      Promise.resolve(
        command === 'room_code_read' ? { value: `${B}\nv=0\r\n` } : { value: 'WAVELYNE1 TEST' },
      ),
    );

    await takeAnswer('a crafted answer code');

    expect(useRoom.getState().refusal).toBe('that code names somebody already in this room');
    expect(heldClosed, "the real peer's link was touched").toBe(0);
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// What arrives over a link — CRS1, CRS2, CRS8, 2026-09-24.
// ─────────────────────────────────────────────────────────────────────────────

const B = '0000000000000b22';

/** ⚠ The same five-part line `relay.rs` writes. */
function wire(from: string, to: string, kind: string, body: string): string {
  return `OSCILLATER1\n${from}\n${to}\n${kind}\n${body}`;
}

/**
 * A link whose channel and connection are real `EventTarget`s, so a test can
 * deliver a message — and close it — the way the browser does.
 */
function fakeHalf() {
  const channel = Object.assign(new EventTarget(), {
    readyState: 'open',
    send: () => undefined,
  });
  const connection = Object.assign(new EventTarget(), {
    connectionState: 'connected',
    iceConnectionState: 'connected',
    close: () => undefined,
  });
  const half = {
    connection,
    channel,
    sdp: 'v=0',
    media: {
      voice: { receiver: {}, sender: {} },
      camera: { receiver: {}, sender: {} },
      screen: { receiver: {}, sender: {} },
      vp8: true,
    },
    arrived: [],
  } as unknown as Parameters<typeof holdForTest>[1];
  const deliver = (raw: string): void => {
    channel.dispatchEvent(new MessageEvent('message', { data: raw }));
  };
  return { half, deliver, close: () => channel.dispatchEvent(new Event('close')) };
}

/** Lets every queued continuation run. */
const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

/** How many times a command was asked for. */
const asked = (command: string): number =>
  backend.mock.calls.filter(([name]) => name === command).length;

describe('⛔ a link is read one message at a time — CRS2', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
    backend.mockResolvedValue({ value: 'WAVELYNE1 TEST' });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /**
   * ⛔⛔ **A PEER'S MESSAGES ARE HANDLED IN THE ORDER THEY ARRIVED.**
   *
   * ▶ `listen` did `void session?.room.receive(...)` per message, and
   * `relay_read` is async behind a sidecar mutex that is not FIFO — so the
   * pieces of one peer's takes could be handled out of order, and a take whose
   * pieces crossed another's was lost. A data channel is ordered; the page was
   * throwing that order away.
   */
  it('⛔ does not start reading the second before the first is done', async () => {
    install({ gathering: 'immediate' });
    await makeRoomCode();
    const { half, deliver } = fakeHalf();
    holdForTest(B, half);

    let release = (): void => undefined;
    const first = new Promise<{ value: string }>((resolve) => {
      release = () => {
        resolve({ value: '' });
      };
    });
    let reads = 0;
    backend.mockImplementation((command) => {
      if (command !== 'relay_read') return Promise.resolve({ value: 'WAVELYNE1 TEST' });
      reads += 1;
      return reads === 1 ? first : Promise.resolve({ value: '' });
    });

    deliver(wire(B, '*', 'chat', 'one'));
    deliver(wire(B, '*', 'chat', 'two'));
    await settle();
    expect(reads, '⛔ the second message was read while the first was still in flight').toBe(1);

    release();
    await settle();
    expect(reads).toBe(2);
  });

  it('⚠ a link that is listened to twice is still read once per message', async () => {
    // ⚠ `transport.offer` listens to a half it is still waiting on, and `settle`
    // hands the SAME half to `hold` — which listened again, so every message on
    // a link this machine offered was read twice.
    install({ gathering: 'immediate' });
    await makeRoomCode();
    const { half, deliver } = fakeHalf();
    holdForTest(B, half);
    holdForTest(B, half);
    backend.mockResolvedValue({ value: '' });
    backend.mockClear();

    deliver(wire(B, '*', 'chat', 'once'));
    await settle();

    expect(asked('relay_read')).toBe(1);
  });
});

describe('⛔ a take or a project that failed HERE is nobody’s strike — CRS1', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
  });

  it('⛔ a take the model could not write here is failed, and not counted as taken', async () => {
    backend.mockImplementation((command) =>
      Promise.resolve(
        command === 'room_take_in'
          ? { value: { state: null, refused: null, failed: 'that take is already here' } }
          : { value: [] },
      ),
    );

    const receipt = await takeIn('0f9a2b1c-3d4e-4f50-8a6b-7c8d9e0f1a2b', 'Zm9v');

    expect(receipt).toEqual({ failed: 'that take is already here' });
    expect(useRoom.getState().takesTaken, 'a take that never landed was counted').toBe(0);
  });

  it('⚠ a take the command could not even reach is failed, not taken', async () => {
    backend.mockResolvedValue({ error: 'the session lock is poisoned' });

    const receipt = await takeIn('0f9a2b1c-3d4e-4f50-8a6b-7c8d9e0f1a2b', 'Zm9v');

    expect(receipt).toEqual({ failed: 'the session lock is poisoned' });
    expect(useRoom.getState().takesTaken).toBe(0);
  });

  it('⚠ a take the model refused is still the peer’s refusal', async () => {
    backend.mockResolvedValue({
      value: { state: null, refused: 'that is not a WAV file', failed: null },
    });

    expect(await takeIn('0f9a2b1c-3d4e-4f50-8a6b-7c8d9e0f1a2b', 'Zm9v')).toBe(
      'that is not a WAV file',
    );
  });

  it('⛔ a project that could not be adopted here is failed — and the panel says so', async () => {
    useRoom.setState({ waitingForProject: true });
    backend.mockResolvedValue({ error: 'no space left on the device' });

    const receipt = await adoptProject('{"schemaVersion":1}');

    expect(receipt, '⛔ a project that never landed was reported as taken').toEqual({
      failed: 'no space left on the device',
    });
    expect(useRoom.getState().waitingForProject).toBe(false);
    expect(useRoom.getState().problem).toBe('projectFailed');
  });

  it('⚠ a project the model REFUSED still ends the wait on screen', async () => {
    // ⚠ The relay strikes the sender and abandons the wait; the panel went on
    // saying a project was arriving, for ever.
    useRoom.setState({ waitingForProject: true });
    backend.mockResolvedValue({
      value: { state: null, refused: 'saved by a newer Wavelyne', failed: null },
    });

    expect(await adoptProject('{}')).toBe('saved by a newer Wavelyne');
    expect(useRoom.getState().waitingForProject).toBe(false);
    expect(useRoom.getState().problem).toBe('projectFailed');
  });

  it('⚠ and the same when the model answers `failed`', async () => {
    useRoom.setState({ waitingForProject: true });
    backend.mockResolvedValue({
      value: { state: null, refused: null, failed: 'this machine could not write it' },
    });

    expect(await adoptProject('{}')).toEqual({ failed: 'this machine could not write it' });
    expect(useRoom.getState().waitingForProject).toBe(false);
  });
});

describe('⛔ who has been told this machine’s pack digests — CRS8', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /** Answers the sidecar and the pack comparison the way Rust would. */
  function answering(): void {
    backend.mockImplementation((command, args) => {
      if (command === 'relay_read') {
        return Promise.resolve({ value: `mine\n\n${String(args?.raw)}` });
      }
      if (command === 'relay_make') return Promise.resolve({ value: 'made' });
      if (command === 'room_pack_verdicts') {
        return Promise.resolve({ value: { badges: [], mine: [{ name: 'Kit', deep: 'x' }] } });
      }
      return Promise.resolve({ value: 'WAVELYNE1 TEST' });
    });
  }

  /** How many `packs` envelopes this machine wrote. */
  const packsTold = (): number =>
    backend.mock.calls.filter(
      ([name, args]) => name === 'relay_make' && (args as { kind?: string }).kind === 'packs',
    ).length;

  it('⛔ a peer who left and came back is told again', async () => {
    install({ gathering: 'immediate' });
    answering();
    await makeRoomCode();
    const first = fakeHalf();
    holdForTest(B, first.half);
    first.deliver(wire(B, '0000000000000a11', 'packs', '[]'));
    await settle();
    // ⚠ The sender's own id is whatever `makeRoomCode` minted; the double reads
    // any envelope as addressed here.
    const once = packsTold();
    expect(once, 'the first comparison was never answered').toBe(1);

    await leaveRoom();
    answering();
    await makeRoomCode();
    const second = fakeHalf();
    holdForTest(B, second.half);
    second.deliver(wire(B, '0000000000000a11', 'packs', '[]'));
    await settle();

    expect(packsTold(), '⛔ a peer in a NEW room was never told this machine’s digests').toBe(2);
  });

  it('⚠ and so is one whose link closed and was made again', async () => {
    install({ gathering: 'immediate' });
    answering();
    await makeRoomCode();
    const first = fakeHalf();
    holdForTest(B, first.half);
    first.deliver(wire(B, '0000000000000a11', 'packs', '[]'));
    await settle();
    first.close();
    await settle();

    const second = fakeHalf();
    holdForTest(B, second.half);
    second.deliver(wire(B, '0000000000000a11', 'packs', '[]'));
    await settle();

    expect(packsTold()).toBe(2);
  });
});

describe('⛔ #16 — an introduced author is kept under the id Rust understood', () => {
  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /**
   * ⛔⛔ **Keyed by the canonical id, not by the peer's text.** ▶ Rust accepts a
   * braced, `urn:` or upper-case UUID and binds the canonical one; the page
   * kept the raw text, so every lookup by the id the log carries — the Split
   * Sheet's names, a battle's seats — missed that peer.
   */
  it('⛔ a braced, upper-case id is recorded as the canonical one', async () => {
    install({ gathering: 'immediate' });
    const canonical = '6f1c2d3e-0000-4000-8000-00000000abcd';
    backend.mockImplementation((command, args) => {
      if (command === 'relay_read') {
        return Promise.resolve({ value: `mine\n\n${String(args?.raw)}` });
      }
      if (command === 'relay_make') return Promise.resolve({ value: 'made' });
      if (command === 'sync_introduce') {
        return Promise.resolve({ value: { author: canonical, refused: null, failed: null } });
      }
      return Promise.resolve({ value: 'WAVELYNE1 TEST' });
    });
    await makeRoomCode();
    const { half, deliver } = fakeHalf();
    holdForTest(B, half);

    deliver(wire(B, '0000000000000a11', 'author', `{${canonical.toUpperCase()}}`));
    await settle();

    const authors = useRoom.getState().authors;
    expect(authors.get(canonical), '⛔ the peer was kept under the text they sent').toBe(B);
    expect([...authors.keys()]).toEqual([canonical]);
  });

  it('⚠ an introduction Rust did not take records nothing', async () => {
    install({ gathering: 'immediate' });
    backend.mockImplementation((command, args) => {
      if (command === 'relay_read') {
        return Promise.resolve({ value: `mine\n\n${String(args?.raw)}` });
      }
      if (command === 'relay_make') return Promise.resolve({ value: 'made' });
      if (command === 'sync_introduce') {
        return Promise.resolve({ value: { author: null, refused: null, failed: 'not now' } });
      }
      return Promise.resolve({ value: 'WAVELYNE1 TEST' });
    });
    await makeRoomCode();
    const { half, deliver } = fakeHalf();
    holdForTest(B, half);

    deliver(wire(B, '0000000000000a11', 'author', '6f1c2d3e-0000-4000-8000-00000000abcd'));
    await settle();

    expect(useRoom.getState().authors.size).toBe(0);
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// F1, final review of 2026-09-25 — leaving a battle, and who took a seat.
// ─────────────────────────────────────────────────────────────────────────────

describe('⛔ F1 — leaving ends only this machine’s battle, and a rebound seat is learned', () => {
  const MINE = '11111111-1111-4111-8111-111111111111';
  const THEIRS = '22222222-2222-4222-8222-222222222222';

  beforeEach(() => {
    resetRoomForTest();
    backend.mockReset();
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  /** Rust's answers, with a battle in the project hosted by `host`. */
  function aBattleHostedBy(host: string): void {
    backend.mockImplementation((command) => {
      if (command === 'session_author') return Promise.resolve({ value: MINE });
      if (command === 'arrangement_state') {
        return Promise.resolve({ value: { arrangement: { battle: { host, seats: [] } } } });
      }
      return Promise.resolve({ value: 'WAVELYNE1 TEST' });
    });
  }

  /**
   * ⛔⛔ **B #3 — A GUEST LEAVING DOES NOT END THE HOST'S BATTLE.** ▶ Since
   * anybody may end a battle, Rust no longer refused the close `leaveRoom`
   * sent on every machine — so any guest who left ended it for everybody.
   */
  it('⛔ a guest leaving leaves the battle running', async () => {
    install({ gathering: 'immediate' });
    aBattleHostedBy(THEIRS);
    await makeRoomCode();
    await leaveRoom();
    expect(asked('kumite_stop'), '⛔⛔ a guest leaving ended the battle for everybody').toBe(0);
  });

  it('⚠ the host leaving still ends it', async () => {
    install({ gathering: 'immediate' });
    aBattleHostedBy(MINE);
    await makeRoomCode();
    await leaveRoom();
    expect(asked('kumite_stop')).toBe(1);
  });

  /**
   * ⛔⛔ **B #10 — A PRODUCER BOUND WHEN A DEPARTED LINK IS RELEASED IS
   * LEARNED.** ▶ Rust binds a rejoined producer the moment their old link is
   * released, and the page only ever learned authors from introductions it
   * was answered — so their seat and their Split Sheet name stayed missing.
   */
  it('⛔ the room’s channels are read again after a departure is released', async () => {
    install({ gathering: 'immediate' });
    backend.mockImplementation((command, args) => {
      if (command === 'relay_read') {
        return Promise.resolve({ value: `mine\n\n${String(args?.raw)}` });
      }
      if (command === 'relay_make') return Promise.resolve({ value: 'made' });
      if (command === 'split_sheet_channels') return Promise.resolve({ value: [[THEIRS, B]] });
      return Promise.resolve({ value: 'WAVELYNE1 TEST' });
    });
    await makeRoomCode();
    const { half, deliver } = fakeHalf();
    holdForTest(B, half);
    // ⚠ Any roster change runs the departure hook; a greeting is one.
    deliver(wire(B, '0000000000000a11', 'hello', 'Ada'));
    await settle();
    await settle();

    expect(
      useRoom.getState().authors.get(THEIRS),
      '⛔ the page never learned who took the seat',
    ).toBe(B);
  });
});

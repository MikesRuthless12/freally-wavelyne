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
import { makeRoomCode, resetRoomForTest, useRoom } from './room';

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

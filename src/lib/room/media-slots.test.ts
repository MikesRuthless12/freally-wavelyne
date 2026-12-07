/**
 * ⛔⛔ **THE TWO FUNCTIONS THE WHOLE MEDIA HALF HANGS OFF** — TASK-109A.
 *
 * ▶ `e2e/media_no_renegotiation.spec.ts` proves the *technique* in a real
 * Chromium: a transceiver made by `setRemoteDescription` really does default to
 * `recvonly`, and `replaceTrack` really does need no renegotiation. ⛔ **What it
 * cannot prove is that Wavelyne does it** — it retypes the sequence rather than
 * calling `declareMedia` and `recoverMedia`, so those two could drift and it
 * would stay green. That is the *"a STUB is not the code under test"* lesson
 * this repository has already recorded.
 *
 * ⚠ **So this drives the real functions.** They take nothing but an
 * `RTCPeerConnection`, so a fake is enough to check the two decisions that are
 * theirs — the fixed order and the direction — while the engine facts stay in
 * the e2e where a real engine can answer them.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import { declareMedia, recoverMedia } from './peer';

/** A codec, as `getCapabilities` reports one. */
interface Codec {
  readonly mimeType: string;
}

/**
 * A transceiver that remembers what was asked of it.
 *
 * ⚠ It records into a plain array rather than a `vi.fn()`: the assertion is
 * about the ORDER of the list handed over, and reading that out of a mock's
 * internals needs casts that defeat the point of typing the fake at all.
 */
function transceiver(kind: string, direction: string) {
  const preferred: Codec[][] = [];
  return {
    direction,
    receiver: { track: { kind } },
    sender: {},
    preferred,
    setCodecPreferences: (codecs: Codec[]) => {
      preferred.push(codecs);
    },
  };
}

/** ⚠ Enough `RTCPeerConnection` for these two functions and nothing more. */
function connection(existing: ReturnType<typeof transceiver>[] = []) {
  const made: ReturnType<typeof transceiver>[] = [...existing];
  return {
    made,
    addTransceiver: (kind: string, init: { direction: string }) => {
      const one = transceiver(kind, init.direction);
      made.push(one);
      return one;
    },
    getTransceivers: () => made,
  } as unknown as RTCPeerConnection & { made: ReturnType<typeof transceiver>[] };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('declaring the three slots', () => {
  it('⛔⛔ makes them in a FIXED order: audio, video, video', () => {
    // ▶ The order is the contract `recoverMedia` reads on the far side, and it
    // is written into the offer. ⚠ A build that declared video first would hand
    // a joiner a camera on the voice slot, silently.
    const peer = connection();
    const media = declareMedia(peer);
    expect(peer.made.map((one) => one.receiver.track.kind)).toEqual(['audio', 'video', 'video']);
    expect(media.voice).toBe(peer.made[0]);
    expect(media.camera).toBe(peer.made[1]);
    expect(media.screen).toBe(peer.made[2]);
  });

  it('⛔⛔ every slot is SENDRECV from the very first offer', () => {
    // ▶ There is no renegotiation path in this product, so a slot that is not in
    // this offer can never carry anything for the life of the connection — and a
    // `recvonly` one refuses `replaceTrack` for ever, silently.
    const media = declareMedia(connection());
    for (const slot of [media.voice, media.camera, media.screen]) {
      expect(slot.direction).toBe('sendrecv');
    }
  });
});

describe('recovering them on the answering side', () => {
  it('⛔⛔ OPENS every one, because setRemoteDescription made them recvonly', () => {
    // ▶ **The single most load-bearing line in the media half.** Without it the
    // answerer can never send, however many times `replaceTrack` is called, with
    // no error anywhere: the joiner sees the host's camera and the host sees
    // nothing, and both sides look correct.
    const peer = connection([
      transceiver('audio', 'recvonly'),
      transceiver('video', 'recvonly'),
      transceiver('video', 'recvonly'),
    ]);
    const media = recoverMedia(peer);
    expect(media).not.toBeNull();
    for (const slot of [media?.voice, media?.camera, media?.screen]) {
      expect(slot?.direction).toBe('sendrecv');
    }
  });

  it('⛔ routes by TRACK KIND, not by position', () => {
    // ⚠ The offer decides how many `m=` lines there are and in what order.
    // Reading index 0 as *voice* would be an assumption about a stranger's SDP.
    const peer = connection([
      transceiver('video', 'recvonly'),
      transceiver('audio', 'recvonly'),
      transceiver('video', 'recvonly'),
    ]);
    const media = recoverMedia(peer);
    expect(media?.voice.receiver.track.kind).toBe('audio');
    expect(media?.camera.receiver.track.kind).toBe('video');
    expect(media?.screen.receiver.track.kind).toBe('video');
    // ⚠ And the two video slots are DIFFERENT transceivers — a build that
    // returned the same one twice would put a screen share into a face tile.
    expect(media?.camera).not.toBe(media?.screen);
  });

  it('⛔ refuses an offer that is missing a slot, rather than half-wiring one', () => {
    // ▶ An offer from a build older than TASK-109A, or from something that is not
    // Wavelyne. ⚠ A `Half` with two of three slots would typecheck and fail at the
    // third `replaceTrack`.
    const peer = connection([transceiver('audio', 'recvonly'), transceiver('video', 'recvonly')]);
    expect(recoverMedia(peer)).toBeNull();
  });
});

describe('the codec preference both sides express', () => {
  it('⛔⛔ VP8 is asked for on BOTH video slots, in both directions', () => {
    // ▶ `setCodecPreferences` is the only enforceable form of "H.264 is out",
    // and it is written into the SDP — so it has to happen on the offer AND on
    // the answer, or the ceiling holds in one direction only.
    vi.stubGlobal('RTCRtpSender', {
      getCapabilities: () => ({ codecs: [{ mimeType: 'video/H264' }, { mimeType: 'video/VP8' }] }),
    });

    const peer = connection();
    const offered = declareMedia(peer);
    expect(offered.vp8).toBe(true);
    for (const slot of [peer.made[1], peer.made[2]]) {
      // ⚠ VP8 FIRST, and the rest KEPT — a list with one codec in it means a
      // peer whose build lacks it negotiates nothing at all and sees a black
      // tile with no explanation.
      const asked = slot?.preferred[0] ?? [];
      expect(asked[0]?.mimeType).toBe('video/VP8');
      expect(asked).toHaveLength(2);
    }

    const answered = recoverMedia(
      connection([
        transceiver('audio', 'recvonly'),
        transceiver('video', 'recvonly'),
        transceiver('video', 'recvonly'),
      ]),
    );
    expect(answered?.vp8).toBe(true);
  });

  it('⛔ reports vp8: false when the build has no VP8 to prefer', () => {
    // ⚠ The panel draws this. Staying silent would imply the patent rule held
    // when it did not.
    vi.stubGlobal('RTCRtpSender', {
      getCapabilities: () => ({ codecs: [{ mimeType: 'video/H264' }] }),
    });
    expect(declareMedia(connection()).vp8).toBe(false);
  });
});

/**
 * ⛔⛔ **THE REMOTE HALF ARRIVES, AND IT ARRIVES EARLY** — TASK-109A, and the
 * gate for the defect that would have made every room silent and blank.
 *
 * # ▶ WHAT WENT WRONG
 *
 * The spec fires `track` **inside the task that resolves
 * `setRemoteDescription`**, immediately before the promise settles. Three of the
 * four paths that build a link — `answerFor`, `joinWithCode`, `takeAnswer` —
 * set the remote description *before* `hold` runs, so a listener attached in
 * `listen` was always too late.
 *
 * ⛔ **And a missed `track` is missed for ever.** `replaceTrack` on the far side
 * never fires a second one; it unmutes the receiver track that already arrived.
 * So the symptom was a room where no camera and no voice ever appeared,
 * permanently, with nothing in any log.
 *
 * ⚠ **Nothing in the suite could see it.** `room.test.ts`'s fake connection has
 * no `track` event, and `e2e/media_no_renegotiation.spec.ts` builds its own
 * connections in `page.evaluate` and never goes through `listen`.
 *
 * ✅ The fix is `Half.arrived`: the listener goes on at **construction** and
 * buffers, and `listen` drains the buffer before subscribing.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const { holdForTest, resetRoomForTest, useRoom } = await import('./room');

/** A track that can be muted and unmuted, like a real receiver's. */
function remoteTrack(kind: string, muted: boolean) {
  const listeners = new Map<string, () => void>();
  return {
    kind,
    muted,
    enabled: true,
    addEventListener: (name: string, fire: () => void) => listeners.set(name, fire),
    fire: (name: string) => listeners.get(name)?.(),
  };
}

/** A `Half` whose `track` events have ALREADY fired — the real ordering. */
function halfThatAlreadyReceived(tracks: ReturnType<typeof remoteTrack>[]) {
  const media = {
    voice: { receiver: {}, sender: {} },
    camera: { receiver: {}, sender: {} },
    screen: { receiver: {}, sender: {} },
    vp8: true,
  };
  const slots = [media.voice, media.camera, media.screen];
  return {
    connection: { addEventListener: () => undefined, close: () => undefined },
    channel: { addEventListener: () => undefined, readyState: 'open', send: () => undefined },
    sdp: 'v=0',
    media,
    // ⛔ The events, already delivered — which is what `setRemoteDescription`
    // leaves behind by the time any of the three late paths calls `hold`.
    arrived: tracks.map((track, index) => ({ track, transceiver: slots[index] })),
  } as unknown as Parameters<typeof holdForTest>[1];
}

beforeEach(() => {
  resetRoomForTest();
});

describe('a link whose track events fired before it was held', () => {
  it('⛔⛔ still shows the peer as sending — the buffer is drained', () => {
    // ▶ `muted: false` is a track the far side has put something on.
    holdForTest(
      'peer-1',
      halfThatAlreadyReceived([
        remoteTrack('audio', false),
        remoteTrack('video', false),
        remoteTrack('video', true),
      ]),
    );

    const media = useRoom.getState().media.get('peer-1');
    expect(media?.voice, '⛔⛔ the voice track was missed, so the room is silent').not.toBeNull();
    expect(
      media?.camera,
      '⛔⛔ the camera track was missed, so the tile never appears',
    ).not.toBeNull();
    // ⚠ The third arrived MUTED — a slot the far side has not used. It must read
    // as "not sending", not as "here is a frozen frame".
    expect(media?.screen).toBeNull();
  });

  it('⛔ a peer who turns something on later still appears', () => {
    // ▶ `replaceTrack` on the far side UNMUTES the track that already arrived —
    // it does not fire a second `track` event. So following `mute`/`unmute` is
    // the only way a camera switched on mid-session is ever seen.
    const camera = remoteTrack('video', true);
    holdForTest(
      'peer-2',
      halfThatAlreadyReceived([remoteTrack('audio', true), camera, remoteTrack('video', true)]),
    );
    expect(useRoom.getState().media.get('peer-2')?.camera).toBeNull();

    camera.muted = false;
    camera.fire('unmute');
    expect(
      useRoom.getState().media.get('peer-2')?.camera,
      '⛔ unmuting is how a camera switched on mid-session arrives',
    ).not.toBeNull();

    camera.fire('mute');
    expect(
      useRoom.getState().media.get('peer-2')?.camera,
      '⛔ and muting is how it goes away — a frozen last frame is worse than nothing',
    ).toBeNull();
  });

  it('⛔ a slot the peer never used stays null rather than becoming a black tile', () => {
    holdForTest(
      'peer-3',
      halfThatAlreadyReceived([
        remoteTrack('audio', false),
        remoteTrack('video', true),
        remoteTrack('video', true),
      ]),
    );
    const media = useRoom.getState().media.get('peer-3');
    expect(media?.voice).not.toBeNull();
    expect(media?.camera).toBeNull();
    expect(media?.screen).toBeNull();
  });
});

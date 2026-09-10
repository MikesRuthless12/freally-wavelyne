/**
 * ⛔⛔ **THE VIDEO CAPS, AND THE TWO THAT ARE OPPOSITE ON PURPOSE** — TASK-110
 * and TASK-111.
 *
 * ⚠ Every case here drives a **computed value**. ▶ The one that matters most is
 * `degradationFor`: `maintain-resolution` for a shared screen is the line most
 * likely to be *"cleaned up"* by somebody later, because `balanced` looks like
 * the sensible default — and it turns a shared piano roll into mush.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  CAMERA_BITRATE,
  CAMERA_FPS,
  CAMERA_HEIGHT,
  CAMERA_WIDTH,
  SCREEN_BITRATE,
  SCREEN_FPS,
  cameraCaps,
  cameraConstraints,
  degradationFor,
  pinVp8,
  screenCaps,
  screenConstraints,
} from './video';

describe('what a camera is asked for', () => {
  it('⛔⛔ uses `max`, NEVER `exact`', () => {
    // ▶ **The bug this prevents.** `exact: 320` throws OverconstrainedError on
    // any camera with no 320×180 mode — which is most of them — and the room
    // would report "no camera" to a producer holding a working one.
    const video = cameraConstraints().video as MediaTrackConstraints;
    expect(video.width).toEqual({ ideal: CAMERA_WIDTH, max: CAMERA_WIDTH });
    expect(video.height).toEqual({ ideal: CAMERA_HEIGHT, max: CAMERA_HEIGHT });
    expect(JSON.stringify(video)).not.toContain('exact');
  });

  it('⛔ never turns on a microphone', () => {
    // ⚠ Voice is its own control with its own consent. A camera button that
    // opened a microphone would be a consent nobody gave.
    expect(cameraConstraints().audio).toBe(false);
  });

  it('⚠ names a device only when one was chosen', () => {
    const picked = cameraConstraints('cam-2').video as MediaTrackConstraints;
    expect(picked.deviceId).toEqual({ exact: 'cam-2' });
  });
});

describe('what a shared screen is asked for', () => {
  it('⛔⛔ never asks for system audio', () => {
    // ▶ **§ F-06's licence boundary reaches here.** A shared desktop's audio is
    // whatever is playing on it, including somebody else's copyrighted music,
    // and this product does not put that on a wire.
    expect(screenConstraints().audio).toBe(false);
  });

  it('⚠ caps the frame rate low, because legibility is the point', () => {
    const video = screenConstraints().video as MediaTrackConstraints;
    expect(video.frameRate).toEqual({ max: SCREEN_FPS });
    expect(SCREEN_FPS).toBeLessThan(CAMERA_FPS);
  });
});

describe('what the encoder may spend', () => {
  it('⛔ a face is cheap and a screen is not, and both are capped', () => {
    expect(cameraCaps().maxBitrate).toBe(CAMERA_BITRATE);
    expect(screenCaps().maxBitrate).toBe(SCREEN_BITRATE);
    // ⚠ A relationship rather than two constants: a screen carries far more
    // pixels, and a build where these crossed would be sending a face at
    // presentation bitrate.
    expect(screenCaps().maxBitrate ?? 0).toBeGreaterThan(cameraCaps().maxBitrate ?? 0);
  });

  it('⛔⛔ the two degrade in OPPOSITE directions, and that is the point', () => {
    // ▶ `prd.md` § 2.5: *"sharing a DAW is sharing text and grid lines.
    // Legibility matters; motion does not."*
    expect(degradationFor('camera')).toBe('maintain-framerate');
    expect(degradationFor('screen')).toBe('maintain-resolution');
    // ⛔ And neither is `balanced`, which is the default and is wrong for both.
    expect(degradationFor('camera')).not.toBe('balanced');
    expect(degradationFor('screen')).not.toBe('balanced');
  });
});

/** ⚠ jsdom has no `RTCRtpSender` at all, so it is stubbed rather than spied on. */
function withCodecs(codecs: { mimeType: string }[]): void {
  vi.stubGlobal('RTCRtpSender', { getCapabilities: () => ({ codecs }) });
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('pinning VP8', () => {
  it('⛔⛔ moves VP8 to the FRONT and keeps the rest', () => {
    // ▶ **The only enforceable form of the patent rule** — Wavelyne cannot decline
    // to link H.264 because it is in the OS webview.
    //
    // ⚠ **A preference, not a lone entry.** A list with only VP8 in it means a
    // peer whose build lacks it negotiates NOTHING and sees a black tile with no
    // explanation.
    const codecs = [
      { mimeType: 'video/H264' },
      { mimeType: 'video/VP8' },
      { mimeType: 'video/VP9' },
    ];
    withCodecs(codecs);

    let asked: { mimeType: string }[] = [];
    const transceiver = {
      setCodecPreferences: (list: { mimeType: string }[]) => {
        asked = list;
      },
    } as unknown as RTCRtpTransceiver;

    expect(pinVp8(transceiver)).toBe(true);
    expect(asked[0]?.mimeType).toBe('video/VP8');
    expect(asked).toHaveLength(3);
    expect(asked.map((c) => c.mimeType)).toContain('video/H264');
  });

  it('⛔ says FALSE when it could not pin, rather than pretending', () => {
    // ⚠ A room that refused to form because a codec could not be *preferred*
    // would be worse than one that negotiated H.264 — but the panel is entitled
    // to know the rule is not being enforced here.
    withCodecs([{ mimeType: 'video/H264' }]);
    const transceiver = { setCodecPreferences: () => {} } as unknown as RTCRtpTransceiver;
    expect(pinVp8(transceiver)).toBe(false);
  });

  it('⛔ never throws when the engine has no setCodecPreferences at all', () => {
    withCodecs([{ mimeType: 'video/VP8' }]);
    const transceiver = {} as unknown as RTCRtpTransceiver;
    expect(() => pinVp8(transceiver)).not.toThrow();
    expect(pinVp8(transceiver)).toBe(false);
  });

  it('⛔⛔ never throws when RTCRtpSender does not exist at all', () => {
    // ▶ The shape of a build with no WebRTC — and of jsdom. ⚠ A ReferenceError
    // here would propagate out of `offerTo` and turn "this webview has no video"
    // into "a room cannot be created", which are very different sentences.
    const transceiver = { setCodecPreferences: () => {} } as unknown as RTCRtpTransceiver;
    expect(() => pinVp8(transceiver)).not.toThrow();
    expect(pinVp8(transceiver)).toBe(false);
  });
});

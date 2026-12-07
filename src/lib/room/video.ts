/**
 * ⛔⛔ **THE VIDEO RULES — CAMERA AND SCREEN** — TASK-110 and TASK-111.
 *
 * ▶ `prd.md` § 2.5:
 *
 * | **Camera** | VP8, 320 × 180 at 15 fps, ~150 kbps | FR-C07 |
 * | **Screen** | VP8, 1440 × 900 at 6–8 fps, ~800 kbps | FR-C08 |
 *
 * # ⛔⛔ TWO LAYERS OF CAP, AND NEITHER IS ENOUGH ALONE
 *
 * ⚠ `getUserMedia` constraints bound what the **camera produces**.
 * `setParameters` encodings bound what the **encoder sends**. ▶ Constraints
 * alone let the encoder spend 800 kbps on a 320 × 180 stream; `setParameters`
 * alone lets a 1080p sensor burn CPU scaling every frame.
 *
 * ⛔ And `maxFramerate` in the encoding parameters is honoured by Chromium and
 * **not reliably by WebKit** — which is exactly why the capture-side frame-rate
 * cap is not redundant. **Write both, every time.**
 *
 * # ⛔⛔ `max:` AND NEVER `exact:`
 *
 * ⚠ `exact: 320` throws `OverconstrainedError` on any camera with no 320 × 180
 * mode — which is most of them — and the room would report *"no camera"* to a
 * producer holding a working one. ▶ `max` lets the engine pick a mode it has and
 * scale down.
 *
 * # ⛔⛔ VP8 IS PINNED, AND THE COST IS ACCEPTED
 *
 * ▶ Owner's decision, 2026-09-09. The roadmap forbids H.264 on patent grounds,
 * and under the webview architecture **Wavelyne cannot decline to link it** — it is
 * in the OS webview, and two Windows peers will very likely negotiate it because
 * both have hardware for it. ⚠ `setCodecPreferences` is **the only enforceable
 * form of that rule**.
 *
 * ⛔ **The cost is real and it is accepted:** on a machine with H.264 hardware
 * and no VP8 hardware this forces a software encode, three times over in a
 * four-peer mesh, on the box already running the audio thread. ▶ If that proves
 * unaffordable, the reversal is a *product* decision — cap the mesh or shrink
 * the tiles — **not** a quiet unpinning of the codec.
 */

import type { MediaCaps } from './peer';

// ─────────────────────────────────────────────────────────────────────────────
// Camera — FR-C07
// ─────────────────────────────────────────────────────────────────────────────

/** ⚠ A face at conversational size. Big enough to read, small enough for four. */
export const CAMERA_WIDTH = 320;
export const CAMERA_HEIGHT = 180;
export const CAMERA_FPS = 15;
/** ⚠ § 2.5's figure. A ceiling, not a target. */
export const CAMERA_BITRATE = 150_000;

/** ⛔ What to ask a camera for. See the header on `max` versus `exact`. */
export function cameraConstraints(deviceId?: string): MediaStreamConstraints {
  return {
    video: {
      width: { ideal: CAMERA_WIDTH, max: CAMERA_WIDTH },
      height: { ideal: CAMERA_HEIGHT, max: CAMERA_HEIGHT },
      frameRate: { ideal: CAMERA_FPS, max: CAMERA_FPS },
      facingMode: 'user',
      ...(deviceId === undefined ? {} : { deviceId: { exact: deviceId } }),
    },
    // ⛔ The camera button turns on a camera. Voice is its own control and its
    // own consent.
    audio: false,
  };
}

/** ⚠ Re-applied to the track itself, because a camera can change mode. */
export const CAMERA_TRACK_CAPS: MediaTrackConstraints = {
  width: { max: CAMERA_WIDTH },
  height: { max: CAMERA_HEIGHT },
  frameRate: { max: CAMERA_FPS },
};

/** ⛔ What the encoder may spend on a face. */
export function cameraCaps(): MediaCaps {
  return {
    maxBitrate: CAMERA_BITRATE,
    maxFramerate: CAMERA_FPS,
    scaleResolutionDownBy: 1,
  };
}

// ─────────────────────────────────────────────────────────────────────────────
// Screen — FR-C08
// ─────────────────────────────────────────────────────────────────────────────

export const SCREEN_WIDTH = 1440;
export const SCREEN_HEIGHT = 900;
/** ⚠ § 2.5 says 6–8; the cap is the top of that range. */
export const SCREEN_FPS = 8;
export const SCREEN_BITRATE = 800_000;

/** ⛔ What to ask for when sharing a screen. */
export function screenConstraints(): DisplayMediaStreamOptions {
  return {
    video: {
      width: { max: SCREEN_WIDTH },
      height: { max: SCREEN_HEIGHT },
      frameRate: { max: SCREEN_FPS },
    },
    // ⛔ **No system audio.** § F-06's licence boundary reaches here too: a
    // shared desktop's audio is whatever is playing on it, including somebody
    // else's copyrighted music, and this product does not put that on a wire.
    audio: false,
  };
}

export function screenCaps(): MediaCaps {
  return {
    maxBitrate: SCREEN_BITRATE,
    maxFramerate: SCREEN_FPS,
    scaleResolutionDownBy: 1,
  };
}

/**
 * ⛔⛔ **HOW A STREAM SHOULD DEGRADE UNDER LOAD, AND THE TWO ANSWERS ARE
 * OPPOSITE.**
 *
 * ▶ `prd.md` § 2.5: *"sharing a DAW is sharing text and grid lines. Legibility
 * matters; motion does not."*
 *
 * | **camera** | `maintain-framerate` — a face is motion; a blurry moving face still reads |
 * | **screen** | `maintain-resolution` — a sharp slow piano roll is legible; a smooth blurry one is not |
 *
 * ⛔ **`maintain-resolution` is the line most likely to be "cleaned up" by
 * somebody later**, because the default `balanced` looks like the sensible
 * choice. It drops resolution under load and turns a shared piano roll into mush.
 */
export function degradationFor(slot: 'camera' | 'screen'): RTCDegradationPreference {
  return slot === 'camera' ? 'maintain-framerate' : 'maintain-resolution';
}

/**
 * ⛔⛔ **PIN VP8, WHICH IS THE ONLY ENFORCEABLE FORM OF THE PATENT RULE.**
 *
 * ⚠ **Called before the offer or answer is created**, because codec preference
 * is written into the SDP. ▶ Afterwards is too late and looks identical.
 *
 * ⚠ **VP8 is moved to the FRONT rather than being the only entry.** A list with
 * one codec in it means a peer whose build has no VP8 negotiates *nothing* and
 * sees a black tile with no explanation; a preference means Wavelyne's choice wins
 * wherever both ends can honour it, which is every ordinary case.
 *
 * Answers whether the preference could be expressed at all, so a caller can say
 * *"this build could not pin the codec"* rather than assume it did.
 */
export function pinVp8(transceiver: RTCRtpTransceiver): boolean {
  try {
    // ⚠ `getCapabilities` is static and can be `null` in a build without video.
    const capabilities = RTCRtpSender.getCapabilities('video');
    if (capabilities === null) return false;
    const codecs = [...capabilities.codecs];
    const vp8 = codecs.filter((codec) => /vp8/i.test(codec.mimeType));
    if (vp8.length === 0) return false;
    const rest = codecs.filter((codec) => !/vp8/i.test(codec.mimeType));
    transceiver.setCodecPreferences([...vp8, ...rest]);
    return true;
  } catch {
    // ⚠ Not every engine implements `setCodecPreferences`, and a room that
    // refused to form because a codec could not be *preferred* would be worse
    // than one that negotiated H.264.
    return false;
  }
}

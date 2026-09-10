/**
 * ⛔⛔ **THE CAMERA AND THE SHARED SCREEN** — TASK-110 (FR-C07) and TASK-111
 * (FR-C08).
 *
 * ▶ Both are the same shape: ask for a stream, put it on its own transceiver,
 * cap it twice, and take it off again. ⚠ They live together because the two
 * differ in **exactly three things** — the constraints, the caps, and how they
 * degrade — and two files would let those three drift into six.
 *
 * # ⛔ ONE PRESENTER, AND THAT IS A ROOM RULE RATHER THAN A UI ONE
 *
 * § F-08: one screen share at a time. ⚠ Enforced here by the fact that this
 * machine can only be sending one — **it does not stop somebody else starting
 * one**, and it must not pretend to: there is no server to arbitrate and a
 * client-side claim would be a lie about a distributed fact. ▶ What a producer
 * sees is whoever's screen actually arrives.
 *
 * # ⛔⛔ macOS SCREEN SHARE IS OUT BY DECISION
 *
 * Owner, 2026-09-09: `objc2-web-kit`'s `WKMediaCaptureType` has no display-capture
 * variant and the Cocoa route is private SPI in a notarised binary. ▶ TASK-111
 * ships on **two platforms with a named sentence where the button would be**.
 * ✅ Camera and microphone on macOS are fine — `wry` already grants those.
 */

import { create } from 'zustand';

import { applyCaps } from '../lib/room/peer';
import type { Half } from '../lib/room/peer';
import {
  CAMERA_TRACK_CAPS,
  cameraCaps,
  cameraConstraints,
  degradationFor,
  screenCaps,
  screenConstraints,
} from '../lib/room/video';
import { problemFor } from '../lib/room/voice';
import type { VoiceProblem } from '../lib/room/voice';

/** ⚠ The same six causes voice uses — a camera fails the same ways a mic does. */
export type TileProblem = VoiceProblem;

export interface TileState {
  readonly cameraOn: boolean;
  readonly screenOn: boolean;
  readonly cameraProblem: TileProblem | null;
  readonly screenProblem: TileProblem | null;
  /**
   * ⛔ **Whether VP8 could actually be pinned on this build.**
   *
   * ⚠ `false` means the patent rule is **not being enforced here** and a room
   * may negotiate H.264. ▶ That is a fact a producer is entitled to, and hiding
   * it would make the rule look enforced when it is not.
   */
  readonly vp8Pinned: boolean;
}

const EMPTY: TileState = {
  cameraOn: false,
  screenOn: false,
  cameraProblem: null,
  screenProblem: null,
  vp8Pinned: true,
};

export const useTiles = create<TileState>(() => EMPTY);

let camera: MediaStream | null = null;
let screen: MediaStream | null = null;

/** ⛔ Put a track on one slot of every link, capped, or take it off. */
async function place(
  halves: Iterable<Half>,
  slot: 'camera' | 'screen',
  track: MediaStreamTrack | null,
): Promise<void> {
  for (const half of halves) {
    try {
      await half.media[slot].sender.replaceTrack(track);
      if (track !== null) {
        // ⛔ **Both layers, every time.** Constraints bound what the camera
        // produces; these bound what the encoder sends. Neither is sufficient
        // alone — see `lib/room/video.ts`.
        await applyCaps(half.media[slot].sender, {
          ...(slot === 'camera' ? cameraCaps() : screenCaps()),
          degradationPreference: degradationFor(slot),
        });
      }
    } catch {
      // ⚠ One dead link must not stop the others.
    }
  }
}

/** ⛔ Turn the camera on: 320 × 180 at 15 fps, capped at capture and at encode. */
export async function startCamera(
  halves: Iterable<Half>,
  consent: (yes: boolean) => Promise<void>,
  deviceId?: string,
): Promise<void> {
  if (useTiles.getState().cameraOn) return;
  useTiles.setState({ cameraProblem: null });
  await consent(true);
  try {
    if (typeof navigator === 'undefined' || navigator.mediaDevices === undefined) {
      throw new TypeError('navigator.mediaDevices is undefined');
    }
    camera = await navigator.mediaDevices.getUserMedia(cameraConstraints(deviceId));
  } catch (error) {
    await consent(false);
    useTiles.setState({ cameraOn: false, cameraProblem: problemFor(error) });
    return;
  }
  const track = camera.getVideoTracks()[0];
  if (track === undefined) {
    await consent(false);
    useTiles.setState({ cameraOn: false, cameraProblem: 'noDevice' });
    return;
  }
  // ⚠ **Applied to the track as well as asked for in the constraints.** A camera
  // can change mode after it opens, and the second call is what holds the cap
  // when it does.
  try {
    await track.applyConstraints(CAMERA_TRACK_CAPS);
  } catch {
    // ⚠ A camera that cannot narrow further still sends; the encoder cap below
    // is what bounds the wire, and refusing here would turn a working camera
    // into "no camera".
  }
  await place(halves, 'camera', track);
  useTiles.setState({ cameraOn: true, cameraProblem: null });
}

/** ⛔ Turn it off, and stop the track so the light goes out. */
export async function stopCamera(
  halves: Iterable<Half>,
  consent: (yes: boolean) => Promise<void>,
): Promise<void> {
  await place(halves, 'camera', null);
  for (const track of camera?.getTracks() ?? []) track.stop();
  camera = null;
  await consent(false);
  useTiles.setState({ cameraOn: false });
}

/**
 * ⛔ **Share a screen** — one presenter, 1440 × 900 at up to 8 fps.
 *
 * ⚠ **No consent call.** `getDisplayMedia` shows the OS's own picker, and a
 * producer choosing a window in that picker *is* the consent — Ronin's
 * permission gate is for devices it can open without being asked.
 */
export async function startScreen(halves: Iterable<Half>): Promise<void> {
  if (useTiles.getState().screenOn) return;
  useTiles.setState({ screenProblem: null });
  try {
    if (typeof navigator === 'undefined' || navigator.mediaDevices?.getDisplayMedia === undefined) {
      throw new TypeError('getDisplayMedia is undefined');
    }
    screen = await navigator.mediaDevices.getDisplayMedia(screenConstraints());
  } catch (error) {
    useTiles.setState({ screenOn: false, screenProblem: problemFor(error) });
    return;
  }
  const track = screen.getVideoTracks()[0];
  if (track === undefined) {
    useTiles.setState({ screenOn: false, screenProblem: 'noDevice' });
    return;
  }
  // ⛔⛔ **THE OS's OWN "STOP SHARING" IS A REAL CONTROL AND IT IS NOT OURS.**
  // ▶ Every platform puts a stop button somewhere Ronin cannot see. Without this
  // the track ends, the tile goes black, and this application still believes it
  // is presenting — which is the worst possible state to be wrong about.
  track.addEventListener('ended', () => {
    void stopScreen(halves);
  });
  await place(halves, 'screen', track);
  useTiles.setState({ screenOn: true, screenProblem: null });
}

/** ⛔ Stop presenting. */
export async function stopScreen(halves: Iterable<Half>): Promise<void> {
  await place(halves, 'screen', null);
  for (const track of screen?.getTracks() ?? []) track.stop();
  screen = null;
  useTiles.setState({ screenOn: false });
}

/**
 * ⛔ **Everything off, with no links to send on.**
 *
 * ⚠ Called by `leaveRoom` for the same reason `closeVoice` is: leaving a room
 * with a live capture leaves the camera light on and no control that turns it
 * off.
 */
export function closeTiles(): void {
  for (const track of camera?.getTracks() ?? []) track.stop();
  for (const track of screen?.getTracks() ?? []) track.stop();
  camera = null;
  screen = null;
  useTiles.setState({ ...EMPTY });
}

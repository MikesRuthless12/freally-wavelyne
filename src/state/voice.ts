/**
 * ⛔⛔ **TURNING THE MICROPHONE ON, AND WHAT THAT REACHES** — TASK-109, FR-C06.
 *
 * ▶ **A separate module from `state/room.ts` on purpose.** That file is 1,200
 * lines and owns the transport; voice is a *consumer* of it — it needs the
 * halves and nothing else about how they were made. ⚠ Keeping it here means the
 * room's own tests cannot accidentally depend on a microphone, and this file's
 * tests need no transport.
 *
 * # ⛔ THE ONE TRACK GOES TO EVERY HALF, ON THE VOICE SLOT
 *
 * `replaceTrack` on the `voice` transceiver of each half — **never `addTrack`**.
 * ▶ There is no renegotiation path in this product, so `addTrack` after the room
 * is up fires `negotiationneeded`, nothing listens, and the camera light comes on
 * while nobody hears anything. See `RoomMedia` in `lib/room/peer.ts`.
 *
 * # ⚠ MUTING SOMEBODY IS A LOCAL ACT
 *
 * ⛔ **Silencing a peer does not tell them.** It sets `enabled = false` on the
 * track *this machine received*, which stops their audio here and sends nothing
 * anywhere. ▶ A "you have been muted" message would be a different feature with
 * different consent, and § F-07 does not ask for one.
 */

import { create } from 'zustand';

import { attachGate } from '../lib/room/gate';
import type { GatedMic } from '../lib/room/gate';
import { applyCaps } from '../lib/room/peer';
import type { Half, PeerId } from '../lib/room/peer';
import { VOICE_BITRATE, grantedFrom, problemFor, voiceConstraints } from '../lib/room/voice';
import type { VoiceGranted, VoiceProblem } from '../lib/room/voice';

export interface VoiceState {
  /** ⛔ Is the microphone open at all? */
  readonly on: boolean;
  /**
   * ⛔⛔ **WHY IT IS NOT.** ⚠ Named rather than a spinner — the same rule
   * FR-C09's diagnosis follows, for the same reason: *"never spin forever"*.
   */
  readonly problem: VoiceProblem | null;
  /**
   * ⛔ **What the engine ACTUALLY gave**, from `getSettings()`.
   *
   * ⚠ This is the only honest evidence this product has about echo
   * cancellation — see `lib/room/voice.ts`. `null` until a track exists.
   */
  readonly granted: VoiceGranted | null;
  /** ⚠ dBFS, for the meter. `-Infinity` when nothing is being sent. */
  readonly level: number;
  /** ⛔ Hold a key to talk, rather than being open all the time. */
  readonly pushToTalk: boolean;
  /** ⚠ Whether the key is down right now. Meaningless unless `pushToTalk`. */
  readonly talking: boolean;
  /** ⛔ The noise gate. Off by default — see `lib/room/gate.ts`. */
  readonly noiseGate: boolean;
  /** ⛔ Peers this machine has silenced. ⚠ Local; they are never told. */
  readonly muted: ReadonlySet<PeerId>;
}

const EMPTY: VoiceState = {
  on: false,
  problem: null,
  granted: null,
  level: Number.NEGATIVE_INFINITY,
  pushToTalk: false,
  talking: false,
  noiseGate: false,
  muted: new Set(),
};

export const useVoice = create<VoiceState>(() => EMPTY);

/** ⚠ Held outside the store: these are not values a component should re-render on. */
let microphone: MediaStream | null = null;
let gated: GatedMic | null = null;
let context: AudioContext | null = null;
let metering: ReturnType<typeof setInterval> | null = null;

/** ⛔ What is actually on the wire — the gated track when gating, else the raw one. */
function outgoing(): MediaStreamTrack | null {
  if (gated !== null) return gated.track;
  return microphone?.getAudioTracks()[0] ?? null;
}

/**
 * ⛔⛔ **PUT THE TRACK ON EVERY LINK'S VOICE SLOT.**
 *
 * ⚠ `replaceTrack(null)` is how a track is taken *off* — it mutes the
 * transceiver rather than ending it, which is why the receiving side follows
 * `mute`/`unmute` rather than `ended`.
 */
async function sendToAll(halves: Iterable<Half>, track: MediaStreamTrack | null): Promise<void> {
  for (const half of halves) {
    try {
      await half.media.voice.sender.replaceTrack(track);
      if (track !== null) {
        // ⛔ **After every replaceTrack, not only after the first.** A replaced
        // track can arrive carrying the engine's own defaults.
        await applyCaps(half.media.voice.sender, { maxBitrate: VOICE_BITRATE });
      }
    } catch {
      // ⚠ One link refusing must not stop the others. A peer whose connection
      // died is the transport's problem, and it already has one.
    }
  }
}

/**
 * ⛔⛔ **OPEN THE MICROPHONE.**
 *
 * ▶ The consent goes to Rust **first**: `webview.rs`'s permission handler is
 * gated on it and denies by default, so calling `getUserMedia` before saying yes
 * gets an immediate `NotAllowedError`. ⚠ Measured on 2026-09-10 — see that
 * file's header for what happens with no handler at all.
 */
export async function startVoice(
  halves: Iterable<Half>,
  consent: (yes: boolean) => Promise<void>,
  deviceId?: string,
): Promise<void> {
  if (useVoice.getState().on) return;
  useVoice.setState({ problem: null });

  // ⛔ Ronin's own consent, before the OS is asked anything.
  await consent(true);

  let stream: MediaStream;
  try {
    if (typeof navigator === 'undefined' || navigator.mediaDevices === undefined) {
      // ⚠ Thrown rather than returned so there is exactly one failure path.
      throw new TypeError('navigator.mediaDevices is undefined');
    }
    stream = await navigator.mediaDevices.getUserMedia(voiceConstraints(deviceId));
  } catch (error) {
    await consent(false);
    useVoice.setState({ on: false, problem: problemFor(error) });
    return;
  }

  microphone = stream;
  const raw = stream.getAudioTracks()[0];
  if (raw === undefined) {
    await consent(false);
    useVoice.setState({ on: false, problem: 'noDevice' });
    return;
  }

  // ⛔ What was granted, not what was asked for.
  useVoice.setState({ granted: grantedFrom(raw) });

  if (useVoice.getState().noiseGate) {
    context = new AudioContext();
    gated = attachGate(context, stream);
  }

  await sendToAll(halves, live() ? outgoing() : null);
  useVoice.setState({ on: true, problem: null });

  // ⚠ The meter, and the gate's own level when it is running.
  metering = setInterval(() => {
    useVoice.setState({ level: gated?.level() ?? Number.NEGATIVE_INFINITY });
  }, 100);
}

/** ⛔ Should anything be going out right now? */
function live(): boolean {
  const state = useVoice.getState();
  if (!state.pushToTalk) return true;
  return state.talking;
}

/** ⛔ Close the microphone and take the track off every link. */
export async function stopVoice(halves: Iterable<Half>, consent: (yes: boolean) => Promise<void>) {
  await sendToAll(halves, null);
  if (metering !== null) {
    clearInterval(metering);
    metering = null;
  }
  gated?.stop();
  gated = null;
  void context?.close();
  context = null;
  // ⛔ **Stopping the tracks is what turns the light off.** Dropping the
  // reference alone leaves the microphone open until the garbage collector
  // happens to run, which a producer reads as the application spying on them.
  for (const track of microphone?.getTracks() ?? []) track.stop();
  microphone = null;
  await consent(false);
  useVoice.setState({
    on: false,
    granted: null,
    level: Number.NEGATIVE_INFINITY,
    talking: false,
  });
}

/**
 * ⛔ **Push-to-talk: the key went down or up.**
 *
 * ⚠ It replaces the track rather than toggling `enabled`, so a key that is up
 * sends **nothing at all** rather than sending silence at 32 kbps. ▶ That is the
 * difference `usedtx=1` cannot make on its own.
 */
export async function holdTalk(halves: Iterable<Half>, down: boolean): Promise<void> {
  const state = useVoice.getState();
  if (!state.pushToTalk || !state.on) return;
  if (state.talking === down) return;
  useVoice.setState({ talking: down });
  await sendToAll(halves, down ? outgoing() : null);
}

/** ⛔ Turn push-to-talk on or off. ⚠ Turning it OFF opens the microphone again. */
export async function setPushToTalk(halves: Iterable<Half>, on: boolean): Promise<void> {
  useVoice.setState({ pushToTalk: on, talking: false });
  if (!useVoice.getState().on) return;
  // ⚠ Off means always live; on means silent until a key is held.
  await sendToAll(halves, on ? null : outgoing());
}

/**
 * ⛔⛔ **SILENCE ONE PERSON, HERE AND ONLY HERE.**
 *
 * ⚠ `enabled = false` on the track **this machine received**. Nothing is sent,
 * so the peer is not told — see this module's header.
 */
export function mutePeer(track: MediaStreamTrack | null, peer: PeerId, yes: boolean): void {
  if (track !== null) track.enabled = !yes;
  useVoice.setState((state) => {
    const muted = new Set(state.muted);
    if (yes) muted.add(peer);
    else muted.delete(peer);
    return { muted };
  });
}

/**
 * ⛔⛔ **EVERYTHING OFF, WITH NO LINKS TO SEND ON.**
 *
 * ⚠ **Not named `resetVoiceForTest`.** It is called by `leaveRoom` in
 * production — a name that says *for test* over a function the product depends
 * on is how somebody later deletes it. ▶ The difference from [`stopVoice`] is
 * that this one takes no halves and tells nobody: by the time a room is being
 * left there is nothing to `replaceTrack` on.
 */
export function closeVoice(): void {
  gated?.stop();
  gated = null;
  if (metering !== null) clearInterval(metering);
  metering = null;
  for (const track of microphone?.getTracks() ?? []) track.stop();
  microphone = null;
  useVoice.setState({ ...EMPTY, muted: new Set() });
}

/**
 * ⛔⛔ **EVERYTHING THIS MACHINE SENDS** — TASK-109, TASK-110, TASK-111.
 *
 * ▶ **One module, because consent is a function of what is capturing.** The
 * first draft had `state/voice.ts` and `state/tiles.ts` with a near-identical
 * lifecycle each, a `consent` callback threaded through eight call sites, and
 * `halves` passed in as an argument. Four defects came out of that shape, and
 * every one of them is the shape rather than a slip:
 *
 * | ⛔⛔ **Turning the camera off revoked the MICROPHONE's permission** | `MediaConsent.wanted` is one boolean and two callers owned it |
 * | ⛔⛔ **`leaveRoom` left `wanted = true` in Rust with nothing capturing** | the teardown paths took no callback, so the next `getUserMedia` from anywhere was granted with nobody pressing anything |
 * | ⛔⛔ **A peer who joined after the camera was on never got the track** | every caller captured `liveHalves()` at button-press time |
 * | ⚠ The `place` loop, and its load-bearing "caps after **every** replaceTrack" | written twice |
 *
 * # ⛔ SO THE RULES ARE STRUCTURAL NOW
 *
 * 1. **Nothing takes `halves`.** Every function reads [`liveHalves`] itself, at
 *    the moment it acts.
 * 2. **Nothing takes a `consent` callback.** [`tellRust`] is the only writer,
 *    and it sends `live.size > 0` — so consent is *derived from what is
 *    actually open* and cannot be left true by a path that forgot.
 * 3. ⛔⛔ **[`placeLocal`] is called by `hold` in `state/room.ts`**, beside
 *    `listen`. ▶ `listen` wires the receive direction; this wires the send
 *    direction. There is no renegotiation path in this product, so a link that
 *    misses its tracks at join time **never recovers them**.
 */

import { create } from 'zustand';

import { attachGate, attachMeter } from '../lib/room/gate';
import type { GatedMic, MicMeter } from '../lib/room/gate';
import { requireMediaDevices } from '../lib/room/media';
import { place } from '../lib/room/peer';
import type { Half, MediaSlot, PeerId } from '../lib/room/peer';
import {
  CAMERA_TRACK_CAPS,
  cameraCaps,
  cameraConstraints,
  degradationFor,
  screenCaps,
  screenConstraints,
} from '../lib/room/video';
import { VOICE_BITRATE, grantedFrom, problemFor, voiceConstraints } from '../lib/room/voice';
import type { VoiceGranted, VoiceProblem } from '../lib/room/voice';
import { callBackend } from '../lib/backend';
import { liveHalves } from './room';

/** ⚠ A camera and a screen fail the same six ways a microphone does. */
export type CaptureProblem = VoiceProblem;

export interface CaptureState {
  /** ⛔ Which slots are open right now. */
  readonly on: Readonly<Record<MediaSlot, boolean>>;
  /** ⛔ Why one is not, named — never a spinner. `null` per slot when fine. */
  readonly problem: Readonly<Record<MediaSlot, CaptureProblem | null>>;
  /**
   * ⛔ **What the engine ACTUALLY gave the microphone**, from `getSettings()`.
   *
   * ⚠ The only honest evidence this product has about echo cancellation — the
   * canceller is inside the webview where no test can reach it.
   */
  readonly granted: VoiceGranted | null;
  /** ⛔ The noise gate. **Off by default** — see `lib/room/gate.ts`. */
  readonly noiseGate: boolean;
  /** ⛔ Hold a key to talk rather than being open all the time. */
  readonly pushToTalk: boolean;
  /** ⚠ Whether the key is down. Meaningless unless `pushToTalk`. */
  readonly talking: boolean;
  /**
   * ⛔⛔ **WHETHER VP8 IS ACTUALLY PINNED ON THE LINKS THIS MACHINE HOLDS.**
   *
   * ⚠ `false` means a room **may negotiate H.264**, and `setCodecPreferences` is
   * the only enforceable form of the patent rule. ▶ A producer is entitled to
   * know the rule is not being enforced rather than to assume it is.
   */
  readonly vp8: boolean;
  /** ⛔ Peers this machine has silenced. ⚠ Local; they are never told. */
  readonly muted: ReadonlySet<PeerId>;
}

const NOTHING_ON = { voice: false, camera: false, screen: false } as const;
const NO_PROBLEM = { voice: null, camera: null, screen: null } as const;

const EMPTY: CaptureState = {
  on: NOTHING_ON,
  problem: NO_PROBLEM,
  granted: null,
  noiseGate: false,
  pushToTalk: false,
  talking: false,
  vp8: true,
  muted: new Set(),
};

export const useCapture = create<CaptureState>(() => EMPTY);

// ─────────────────────────────────────────────────────────────────────────────
// What is actually open — held outside the store, because a component must not
// re-render when a `MediaStream` identity changes.
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ The one source of truth for "is anything capturing". */
const live = new Map<MediaSlot, MediaStream>();
let context: AudioContext | null = null;
let meter: MicMeter | GatedMic | null = null;
/** ⚠ Set BEFORE the first await, so a double click cannot open two of anything. */
const starting = new Set<MediaSlot>();

/**
 * ⛔ **Bumped by every teardown, so an in-flight `startCapture` knows it lost.**
 *
 * ⚠ A slot awaiting `getUserMedia` is in [`starting`], not in `live`, so
 * `closeCapture` cannot stop it by iterating what is open. ▶ This is how a
 * capture that resolves *after* the room closed learns not to become live.
 *
 * ⛔⛔ **ONE PER SLOT** — CRS3, a privacy defect, 2026-09-24. It was one number
 * for all three, so turning the CAMERA off while the MICROPHONE was opening made
 * the microphone's start believe it had been stopped: it returned without
 * marking the slot on and without taking its stream back out of `live`. The mic
 * stayed open and on the wire under a panel that said it was off, and pressing
 * it again opened a second stream nothing could stop. ⚠ [[stopCapture]] bumps
 * its own slot; [[closeCapture]] bumps all three.
 */
const generation: Record<MediaSlot, number> = { voice: 0, camera: 0, screen: 0 };

/** ⚠ Every slot's era moves — the room ended, so every start in flight lost. */
function bumpAll(): void {
  for (const slot of ['voice', 'camera', 'screen'] as const) generation[slot] += 1;
}

/**
 * ⛔⛔ **THE ONLY WRITER OF WAVELYNE'S CONSENT, AND IT IS DERIVED.**
 *
 * ▶ `webview.rs`'s permission handler is gated on this. ⚠ Sending `live.size > 0`
 * rather than a value a caller chose is what makes *"the camera stopped, so
 * revoke the microphone"* unrepresentable — and what stops `leaveRoom` leaving a
 * standing grant behind it.
 *
 * ⛔ `getDisplayMedia` is excluded on purpose: it shows the OS's own picker, so
 * choosing a window **is** the consent, and a screen share must not hold the
 * device permission open.
 */
async function tellRust(): Promise<void> {
  // ⛔⛔ **`starting` COUNTS, AND THAT IS THE WHOLE FIX.** ▶ The permission
  // handler reads this **during** `getUserMedia`, so a consent pushed after the
  // call resolves is a consent the handler never saw: it took the DENY branch
  // every time and the device could **never** open in an installed build.
  //
  // ⚠ Counting what is *being asked for* as well as what is open keeps the
  // value derived — nobody passes it in — while making it true at the moment it
  // is read. `startCapture` adds to `starting` synchronously, before any await.
  const devices = [...live.keys(), ...starting].some((slot) => slot !== 'screen');
  await callBackend('media_consent_set', { yes: devices });
}

/** ⛔ The track that should be on the wire for a slot right now, or `null`. */
function outgoing(slot: MediaSlot): MediaStreamTrack | null {
  const stream = live.get(slot);
  if (stream === undefined) return null;
  if (slot === 'voice') {
    // ⚠ The gated track when gating, the raw one otherwise — and push-to-talk
    // with the key up sends **nothing at all** rather than silence at 32 kbps.
    const state = useCapture.getState();
    if (state.pushToTalk && !state.talking) return null;
    if (meter !== null && 'track' in meter) return meter.track;
  }
  return stream.getTracks()[0] ?? null;
}

/** ⚠ What each slot is allowed to spend. One table, read by everything. */
function capsFor(slot: MediaSlot) {
  if (slot === 'voice') return { maxBitrate: VOICE_BITRATE };
  return {
    ...(slot === 'camera' ? cameraCaps() : screenCaps()),
    degradationPreference: degradationFor(slot),
  };
}

/**
 * ⛔⛔ **PUT EVERY LIVE TRACK ON A LINK THAT HAS JUST BEEN HELD.**
 *
 * ▶ Called by `hold` in `state/room.ts`, beside `listen`. ⚠ **This is the send
 * direction's half of the same promise**: a peer who joins after the microphone
 * is already on would otherwise get a sender with no track for the life of the
 * connection, because there is no renegotiation path to recover it.
 */
export async function placeLocal(half: Half): Promise<void> {
  const one = [half];
  await Promise.all(
    (['voice', 'camera', 'screen'] as const).map(async (slot) => {
      const track = outgoing(slot);
      if (track === null) return;
      await place(one, slot, track, capsFor(slot));
    }),
  );
  // ⚠ One dissenting link is enough to say the rule is not enforced everywhere.
  if (!half.media.vp8) useCapture.setState({ vp8: false });
}

/** Writes one slot's flags without disturbing the other two. */
function mark(slot: MediaSlot, on: boolean, problem: CaptureProblem | null): void {
  useCapture.setState((state) => ({
    on: { ...state.on, [slot]: on },
    problem: { ...state.problem, [slot]: problem },
  }));
}

/**
 * ⛔ **OPEN A SLOT.**
 *
 * ⚠ **The in-flight guard is synchronous and comes first.** The button has no
 * disabled state, and two fast clicks used to pass a guard that sat behind two
 * awaits — leaving the first call's stream, `AudioContext` and intervals
 * orphaned and unstoppable, with the hardware light on.
 */
export async function startCapture(slot: MediaSlot, deviceId?: string): Promise<void> {
  if (useCapture.getState().on[slot] || starting.has(slot)) return;
  starting.add(slot);
  // ⛔⛔ **THE ERA, SO A TEARDOWN CANNOT BE OVERTAKEN.** ▶ `closeCapture` only
  // knows about what is in `live`, and a slot still awaiting `getUserMedia` is
  // not. ⚠ Without this, clicking the camera and leaving the room before the
  // stream resolved left the hardware light on **outside any room, with no
  // control in the interface that could turn it off** — the panel is only
  // mounted inside a room.
  const era = generation[slot];
  let stream: MediaStream | null = null;
  try {
    useCapture.setState((state) => ({ problem: { ...state.problem, [slot]: null } }));

    // ⛔⛔ **CONSENT FIRST, BEFORE THE OS IS ASKED ANYTHING.** See `tellRust`.
    await tellRust();

    try {
      const devices = requireMediaDevices();
      stream =
        slot === 'screen'
          ? await devices.getDisplayMedia(screenConstraints())
          : await devices.getUserMedia(
              slot === 'voice' ? voiceConstraints(deviceId) : cameraConstraints(deviceId),
            );
    } catch (error) {
      mark(slot, false, problemFor(error));
      return;
    }

    const track = stream.getTracks()[0];
    if (track === undefined) {
      mark(slot, false, 'noDevice');
      return;
    }

    // ⚠ **Everything from here can throw**, and an orphaned stream is a light
    // that stays on — so the `catch` below stops the tracks rather than letting
    // the reference go.
    if (era !== generation[slot]) return;
    live.set(slot, stream);

    if (slot === 'voice') openMicExtras(stream, track);
    if (slot === 'camera') await narrowCamera(track);
    if (slot === 'screen') {
      // ⛔⛔ **THE OS's OWN "STOP SHARING" IS A REAL CONTROL AND IT IS NOT
      // OURS.** ▶ Without this the track ends, the tile goes black, and this
      // application still believes it is presenting.
      track.addEventListener('ended', () => {
        void stopCapture('screen');
      });
    }

    await place(liveHalves(), slot, outgoing(slot), capsFor(slot));

    // ⛔ **Re-checked after the awaits.** The producer may have pressed stop, or
    // left the room, while this was in flight — and marking the slot on then
    // would leave the panel saying it is sending with nothing in `live`.
    if (era !== generation[slot] || live.get(slot) !== stream) return;
    mark(slot, true, null);
    stream = null;
  } catch (problem) {
    mark(slot, false, problemFor(problem));
  } finally {
    starting.delete(slot);
    // ⛔ **Anything still held here never became ON, so ALL of it goes** —
    // CRS3. It used to stop the tracks only when the stream was NOT in `live`,
    // so a start that had already put it there and then lost its race — or
    // threw — left it open, on the wire, under a slot shown as off.
    if (stream !== null) {
      if (live.get(slot) === stream) await dropLive(slot);
      for (const track of stream.getTracks()) track.stop();
    }
    await tellRust();
  }
}

/**
 * ⛔ **Takes a slot's stream out of `live` completely** — its tracks stopped
 * (the light out) FIRST, then the mic's extras, then the links told.
 *
 * ⚠ For a start that lost its race after it had gone live, which no
 * [[stopCapture]] will ever come for: the panel never showed it on.
 */
async function dropLive(slot: MediaSlot): Promise<void> {
  const stream = live.get(slot);
  live.delete(slot);
  for (const track of stream?.getTracks() ?? []) track.stop();
  if (slot === 'voice') releaseMic();
  try {
    await place(liveHalves(), slot, null, capsFor(slot));
  } catch {
    // ⚠ A link that cannot take the track down is a link on its way out; the
    // track is already stopped, which is what sends nothing.
  }
}

/** ⚠ The meter, the gate, and what the engine actually granted. */
function openMicExtras(stream: MediaStream, track: MediaStreamTrack): void {
  useCapture.setState({ granted: grantedFrom(track) });
  context = new AudioContext();
  meter = useCapture.getState().noiseGate
    ? attachGate(context, stream)
    : attachMeter(context, stream);
}

/** ⚠ Re-applied to the track: a camera can change mode after it opens. */
async function narrowCamera(track: MediaStreamTrack): Promise<void> {
  try {
    await track.applyConstraints(CAMERA_TRACK_CAPS);
  } catch {
    // ⚠ A camera that cannot narrow further still sends; the encoder cap is what
    // bounds the wire, and refusing here would turn a working camera into
    // "no camera".
  }
}

/** ⛔ Close a slot, stop its tracks — which is what turns the light out. */
export async function stopCapture(slot: MediaSlot): Promise<void> {
  // ⛔ **This slot's era only** — CRS3. See `generation`.
  generation[slot] += 1;
  await place(liveHalves(), slot, null, capsFor(slot));
  if (slot === 'voice') releaseMic();
  for (const track of live.get(slot)?.getTracks() ?? []) track.stop();
  live.delete(slot);
  await tellRust();
  mark(slot, false, useCapture.getState().problem[slot]);
}

/**
 * ⚠ **One teardown for the microphone's extras, called by both paths.**
 *
 * ⛔ The first draft had this inline in two functions and they had already
 * drifted: one closed the `AudioContext` and the other did not, so leaving a
 * room leaked it.
 */
function releaseMic(): void {
  meter?.stop();
  meter = null;
  void context?.close();
  context = null;
  useCapture.setState({ granted: null, talking: false });
}

/**
 * ⛔ **Everything off, because the room ended.**
 *
 * ⚠ Called by `leaveRoom`. ▶ It goes through [`stopCapture`], so the consent
 * push and the track stops happen exactly as they do for a button press —
 * which is what stops `wanted` being left true in Rust with nothing open.
 */
export async function closeCapture(): Promise<void> {
  // ⛔ **First**, so anything still awaiting `getUserMedia` never becomes live
  // — in every slot, not just the ones open now.
  bumpAll();
  for (const slot of [...live.keys()]) await stopCapture(slot);
  // ⚠ **The producer's own choices survive the room.** Only what is *capturing*
  // is reset — the noise gate and push-to-talk are settings they chose, and
  // silently discarding them on leaving would be a preference that forgets.
  useCapture.setState({
    on: NOTHING_ON,
    problem: NO_PROBLEM,
    granted: null,
    talking: false,
    muted: new Set(),
  });
  await tellRust();
}

// ─────────────────────────────────────────────────────────────────────────────
// The controls
// ─────────────────────────────────────────────────────────────────────────────

/** ⛔ Turn the noise gate on or off. ⚠ Rebuilds the mic graph if one is open. */
export async function setNoiseGate(on: boolean): Promise<void> {
  useCapture.setState({ noiseGate: on });
  const stream = live.get('voice');
  if (stream === undefined || context === null) return;
  meter?.stop();
  meter = on ? attachGate(context, stream) : attachMeter(context, stream);
  // ⛔ The track on the wire CHANGES when gating is switched — the gated one is
  // the destination node's, not the microphone's.
  await place(liveHalves(), 'voice', outgoing('voice'), capsFor('voice'));
}

/** ⛔ Push-to-talk on or off. ⚠ Turning it OFF opens the microphone again. */
export async function setPushToTalk(on: boolean): Promise<void> {
  useCapture.setState({ pushToTalk: on, talking: false });
  if (!useCapture.getState().on.voice) return;
  await place(liveHalves(), 'voice', outgoing('voice'), capsFor('voice'));
}

/** ⛔ The key went down or up. */
export async function holdTalk(down: boolean): Promise<void> {
  const state = useCapture.getState();
  if (!state.pushToTalk || !state.on.voice || state.talking === down) return;
  useCapture.setState({ talking: down });
  await place(liveHalves(), 'voice', outgoing('voice'), capsFor('voice'));
}

/**
 * ⛔⛔ **SILENCE ONE PERSON, HERE AND ONLY HERE.**
 *
 * ⚠ `enabled = false` on the track **this machine received**. Nothing is sent,
 * so the peer is not told.
 */
export function mutePeer(track: MediaStreamTrack | null, peer: PeerId, yes: boolean): void {
  if (track !== null) track.enabled = !yes;
  useCapture.setState((state) => {
    const muted = new Set(state.muted);
    if (yes) muted.add(peer);
    else muted.delete(peer);
    return { muted };
  });
}

/**
 * ⚠ **The meter's own read, for a component to poll on an animation frame.**
 *
 * ⛔ **Deliberately NOT a store field written by a timer.** The first draft
 * pushed a level into zustand ten times a second, which re-ran every selector in
 * two components to produce a number one element draws — and, because the gate
 * was unreachable, always the same number.
 */
export function micLevel(): number {
  return meter?.level() ?? Number.NEGATIVE_INFINITY;
}

/** ⚠ Whether the gate is passing sound. `true` when there is no gate. */
export function gateIsOpen(): boolean {
  if (meter !== null && 'open' in meter) return meter.open();
  return true;
}

/** ⚠ For tests: forget everything without touching a device that is not there. */
export function resetCaptureForTest(): void {
  bumpAll();
  meter?.stop();
  meter = null;
  context = null;
  live.clear();
  starting.clear();
  useCapture.setState({ ...EMPTY, muted: new Set() });
}

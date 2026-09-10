/**
 * The transport, and the take it writes.
 *
 * ⛔ **Every field here is what the engine reported, never what was asked
 * for.** The transport state is published by the audio thread after the block
 * that acted on the request, so a button lights when the engine agrees it is
 * recording — not when the click happened. Build Philosophy §5: a UI drawing
 * its own request is a UI that lies for one block, and the block it lies in is
 * the one a producer is listening to.
 *
 * ⛔ **`pending` is the one exception, and it is not a lie.** Owner's
 * requirement, 2026-08-26: Play, Stop and Record must feel instantaneous. So
 * the button acknowledges the **press** immediately — "I heard you" — while the
 * state it *draws* still comes from the engine. The two are different claims,
 * and only the second one could be wrong.
 *
 * ⚠ **Record is a toggle and it starts on the press.** Pressing Record while a
 * take is being written stops it. One command opens the file and rolls the
 * transport, so there is no IPC round trip inside the gap between the press and
 * the first captured sample — that gap is what a producer was hearing.
 *
 * ⚠ **The take file is still opened BEFORE the transport rolls.** An unwritable
 * folder has to be "choose another folder", never "that performance is gone".
 */

import { create } from 'zustand';

import type { RecordStatus } from '../bindings/RecordStatus';
import type { SeamState } from '../bindings/SeamState';
import type { TransportState } from '../bindings/TransportState';
import { callBackend, callBackendResult } from '../lib/backend';
import { TRANSPORT_CODES, type TransportCode } from '../lib/meterBridge';

import {
  SUBTICKS_PER_TICK,
  refreshArrangement,
  scrollToTick,
  useArrangement,
  useFollowPlayhead,
  visibleTickSpan,
} from './arrangement';
import { collectTakeEnvelope, playheadNow } from './meters';
import { useMixer } from './seam';
import { clearTakeEnvelope } from './takeScope';
import { useAudioStatus } from './audio';
import { absorb as absorbSeam } from './seam';

/** ⛔ What a producer just asked the transport to do. */
export type Pending = 'playing' | 'stopped' | 'recording';

interface Store {
  /** ⛔ What the last recording command answered, if it refused. */
  readonly error: string | null;
  /** What the recorder is doing, as the seam last reported it. */
  readonly record: RecordStatus | null;
  /**
   * ⛔ The state the press asked for, until the engine publishes one that
   * matches.
   *
   * ⚠ **An acknowledgement, not a prediction.** The button draws it as its own
   * pressed state; the transport readout and the playhead never read it.
   */
  readonly pending: Pending | null;
}

export const useTransport = create<Store>(() => ({ error: null, record: null, pending: null }));

/**
 * Reads the recorder back. ⚠ Cheap; the status bar polls it.
 *
 * ⛔ **And it is what makes a finished take appear on the track.** The clip is
 * committed by the thread that closes the file, which is after Stop has already
 * answered — so nothing the press itself returns can carry it. When the recorder
 * reports a take that has landed somewhere new, the arrangement is re-read once.
 *
 * ⚠ On the transition, not on every poll: `placedOn` stays set for the whole
 * of the next take, and refreshing the arrangement once a second for the life of
 * a session would be a round trip nobody asked for.
 */
export async function refreshRecord(): Promise<void> {
  const status = await callBackend<RecordStatus>('record_status');
  if (status === undefined) return;
  const before = useTransport.getState().record;
  useTransport.setState({ record: status });
  syncTakeEnvelope(before, status);

  const landed =
    status.placedOn !== null &&
    (before?.placedOn !== status.placedOn || before?.lastTake !== status.lastTake);
  if (landed) {
    // ⚠ **Cleared only once the real clip exists.** The finished clip redraws
    // from `peaks::scan` at full resolution; holding the envelope past that
    // would draw the same take twice, and dropping it any earlier would leave a
    // gap where the take was while the worker is still placing it.
    clearTakeEnvelope();
    await refreshArrangement();
  }
}

/**
 * ⛔ **Starts and stops the take's live envelope, on the EDGE.**
 *
 * While a take is open the meter poller appends the armed channel's peak every
 * frame, and that is what the arrangement draws inside the growing clip —
 * owner's requirement: *"I want to see what my vocal levels are as I am
 * recording."*
 *
 * ⛔ **It keys on the take STARTING, not on a take having finished before.**
 * The first version asked `record_status` for `lastTake`, which the recorder
 * only fills in once a take has been *closed* — so on the first take of a
 * session there was no path yet, collection never began, and the waveform
 * appeared only when Stop was pressed. The second take drew live, because by
 * then a path existed. Owner's report, 2026-08-27.
 *
 * ⚠ **Called from every path a transport answer arrives on**, because a press
 * answers through `absorb` and a poll answers through `refreshRecord`, and the
 * edge can fall on either.
 */
function syncTakeEnvelope(before: RecordStatus | null, now: RecordStatus): void {
  const was = before?.writing === true;
  if (now.writing === was) return;
  if (now.writing) {
    clearTakeEnvelope();
    const slot = useMixer.getState().strips.find((strip) => strip.armed)?.meter ?? null;
    collectTakeEnvelope(slot === null ? null : { slot });
    return;
  }
  // ⚠ Stop appending, but keep what was collected: the clip is still on
  // screen while the worker closes the file and places it.
  collectTakeEnvelope(null);
}

/**
 * Takes a transport answer apart.
 *
 * ⚠ One command, one answer, both stores updated — see the module comment on
 * why a press must not cost three sequential round trips.
 */
function absorb(state: TransportState | undefined): void {
  // ⛔ **Both halves or neither.** `TransportState` always carries both from
  // Rust, so a value missing one is not a transport answer at all — a stubbed
  // command, a command renamed out from under the front end. Writing
  // `state.record` unchecked put `undefined` into a slot typed `RecordStatus |
  // null`, and the next render read `.writing` off it. ⚠ A type that says
  // `| null` is a promise this function is the only thing that can break.
  if (state === undefined || state.audio === undefined || state.record === undefined) return;
  useAudioStatus.setState({ status: state.audio });
  // ⛔ **A press answers here, not through the poll.** `record()` gets the
  // whole transport state back and writes it straight into the store, so the
  // moment a take opens is *this* call — a poll a second later would already
  // see `writing` true and miss the edge entirely.
  syncTakeEnvelope(useTransport.getState().record, state.record);
  useTransport.setState({ record: state.record });
}

/**
 * ⛔ **Clears the pending acknowledgement once the engine agrees.**
 *
 * ⚠ Called from the component that watches the playhead, which arrives at frame
 * rate in the meter snapshot — so the acknowledgement lasts about one audio
 * block rather than up to a second. ⛔ It also clears when the engine reaches a
 * *different* rolling state than the one asked for, because that is the engine's
 * answer too and the button must draw it rather than keep waiting.
 */
export function settlePending(published: TransportCode): void {
  const { pending } = useTransport.getState();
  if (pending === null) return;
  const reached =
    (pending === 'playing' && published === 'playing') ||
    (pending === 'stopped' && published === 'stopped') ||
    (pending === 'recording' && (published === 'recording' || published === 'countingIn'));
  if (reached) useTransport.setState({ pending: null });
}

/** Gives up on an acknowledgement the engine never answered. */
export function abandonPending(): void {
  useTransport.setState({ pending: null });
}

/**
 * ⛔⛔ **WHERE THIS PASS OF PLAYBACK BEGAN, IN SUBTICKS.**
 *
 * ▶ **Owner's report, 2026-09-05:** *"pressing 'Spacebar' should also be a
 * 'Stop' button as well, not just play"* — and, choosing between the two
 * conventions, *"or you can do it however commercial DAW's do it, if Spacebar
 * goes back to the beginning of where they started, then that is fine too and
 * then pressing spacebar again can start it from where it first started last
 * time."* The second is what is built: it is what Ableton and Logic do, and the
 * owner said it is fine.
 *
 * ⛔ **The engine will not do this on its own.** `Controls::stop` posts a
 * request and nothing else, so the return is a `transport_locate` issued
 * **after** the stop, from here.
 *
 * ⛔⛔ **AND IT BELONGS TO THE SPACE BAR ALONE — see {@link togglePlayback}.**
 * ▶ Owner's requirement, 2026-08-27, written into
 * `wavelyne_audio::transport::Transport::press_stop`: *"once stops, twice goes
 * home. The first press leaves the playhead where it stopped, which is what
 * makes 'listen to that again' work."* `Controls::stop` maps to `press_stop`,
 * not to `Transport::stop`, so the engine has a decided position on the Stop
 * **button** and this file does not get to overrule it from a report that only
 * ever mentioned the space bar. Putting the return inside {@link stop} — which
 * the Stop button, `SessionRewind` and Record-as-Stop all call — reversed that
 * requirement for every one of them.
 *
 * ⛔ **It is NOT an "a pass is in flight" flag.** It was, and keying it on
 * module state rather than on what the engine published broke this file's own
 * header rule and with it two real sessions: a `play()` the engine never acted
 * on (no device open yet — `Space` is not gated on `running`) froze the mark at
 * wherever the playhead happened to be, and a device that dropped out mid-pass
 * stopped the transport with no `stop()` of ours to clear it. Both aimed the
 * next return at a tick from minutes earlier. {@link play} now re-takes it
 * whenever **the engine** says it is not already playing, so it cannot go
 * stale.
 */
let startedFrom: number | null = null;

/**
 * ⛔ **Whether {@link startedFrom} is where the producer PUT the playhead**,
 * rather than where the engine last said it had got to.
 *
 * ⛔ **The hand beats the poll, and this is the whole reason it exists.** A
 * locate is in the atomic the instant it is posted, but the position only
 * changes once the audio callback has consumed it and published — one frame
 * with a device open, and up to a **whole second** in a window running on the
 * `audio_status` poll alone. A producer who clicks the ruler at bar 50 and
 * reaches for the space bar is well inside that second, and {@link play}
 * re-taking the mark from the published playhead would begin the pass at the
 * bar they had just left and return them to it.
 *
 * ⚠ Cleared by the pass that consumes it, so it is one answer to one gesture
 * and never a mode.
 */
let placedByHand = false;

/**
 * ⚠ **A toggle whose round trip is still open.** See {@link togglePlayback}.
 */
let toggling = false;

/**
 * ⚠ **When a stop was sent that the engine has not published yet**, or `null`.
 * See {@link togglePlayback}.
 */
let stopSentAt: number | null = null;

/**
 * ⛔ **How long a stop is given to appear in what the engine publishes.**
 *
 * ⚠ The same number and the same reasoning as `TransportBar`'s `PENDING_MS`:
 * far longer than one audio block, and short enough that a producer reads a
 * dead key as *"that did not work"* rather than as a stuck control. It only
 * ever bites when the engine is not answering at all — with a device open the
 * meter snapshot confirms within about 16 ms.
 */
const STOP_SETTLE_MS = 500;

/**
 * ⚠ How far in from the left edge a returned playhead is put, as a fraction of
 * the visible span. The same lead `arrangement.ts` uses when the follow pages
 * the view, so the two do not disagree about where "just come into view" is.
 */
const RETURN_LEAD = 0.08;

/**
 * ⛔ **What the transport is doing, as the ENGINE published it.**
 *
 * ⛔ **The frame-rate snapshot FIRST, because it is the only fresh one.**
 * `AudioStatus.transport` has two writers: the once-a-second `audio_status`
 * poll, and the answer a press absorbs — and **that answer carries the state
 * from before the press**, because `Controls::stop` stores a request into an
 * atomic and the audio callback publishes the new state a block later. So
 * `transport_stop` genuinely replies `playing`, and for up to a second after
 * `Space` stopped the transport a toggle reading only that field stopped it
 * again: the owner's *"only continue if you press the 'Spacebar' again"* simply
 * not happening. The snapshot carries the same published state at frame rate
 * over a channel with no round trip at all (`lib/meterBridge.ts`).
 *
 * ⚠ **Narrowed against the one table, not cast.** `AudioStatus.transport`
 * crosses `ts-rs` as a bare `string`; a cast would let a code Rust renamed
 * compile here and then silently never match.
 */
function enginePhase(): TransportCode {
  const reading = playheadNow();
  if (reading !== null) return reading.state;
  const polled = useAudioStatus.getState().status?.transport;
  return TRANSPORT_CODES.find((code) => code === polled) ?? 'stopped';
}

/**
 * Where the playhead is, as the engine last published it, in subticks.
 *
 * ⛔ **The meter snapshot FIRST**, for the reason {@link enginePhase} gives at
 * length. A mark built on the poll would put the playhead back at wherever that
 * poll happened to land, which at 120 BPM is up to two bars away from where
 * Play was actually pressed.
 *
 * ⚠ The poll is still the fallback, for the window before the first snapshot
 * has been decoded. ⚠ `null` is "no engine at all" — a browser, Playwright —
 * and nothing is remembered and nothing is moved.
 */
function playheadSubticks(): number | null {
  const reading = playheadNow();
  if (reading !== null) return reading.position;
  return useAudioStatus.getState().status?.position ?? null;
}

/**
 * ⛔⛔ **THE PLAYHEAD WAS MOVED; THIS PASS NOW STARTS THERE.**
 *
 * ⛔ **Every gesture that locates a ROLLING transport must call this**, and
 * there are exactly two in the product: `arrangement.ts`'s `locateTick` — the
 * ruler's click and every pointer-move of a scrub drag — and `editor.ts`'s
 * `playFrom`. In Ableton and Logic a timeline click during playback becomes the
 * new return point; without this the producer who scrubs to the chorus at bar
 * 40 gets thrown back to bar 9 by the next `Space`, and the scrub is
 * unrecoverable except by scrubbing again.
 *
 * ⚠ **In subticks**, like `transport_locate` itself — `locateTick` takes ticks
 * and multiplies by `SUBTICKS_PER_TICK`, so it must pass what it *sent*, not
 * what it was given.
 *
 * ⚠ Good while stopped too, and better than the playhead: see
 * {@link placedByHand}.
 *
 * ⛔⛔ **NOT WIRED YET — THIS EXPORT HAS NO PRODUCTION CALLER.** Five agents were
 * editing this tree on disjoint file sets and `state/arrangement.ts` and
 * `state/editor.ts` were not mine to touch, so the door is built, gated and
 * shut. ⛔ **Until those two lines land, a scrub during playback is silently
 * undone by the next `Space`** — the producer who moves to the chorus at bar 40
 * is thrown back to bar 9. The whole change is:
 *
 * ```ts
 * // state/arrangement.ts, in locateTick, after the callBackend:
 * markPass(Math.max(0, Math.round(tick)) * SUBTICKS_PER_TICK);
 * // state/editor.ts, in playFrom, after the callBackend:
 * markPass(Math.max(0, Math.round(tick)));
 * ```
 *
 * ⚠ **Note the two different units.** `locateTick` takes ticks and multiplies;
 * `playFrom`'s parameter is named `tick` but is already subticks and is passed
 * straight through. Each must mark what it **sent**, not what it was given — an
 * unconverted tick is 65 536 times too small, which is the mistake
 * `spacebarreturn.test.ts` asserts an exact subtick value to catch.
 */
export function markPass(subticks: number): void {
  startedFrom = Math.max(0, Math.round(subticks));
  placedByHand = true;
}

/**
 * ⛔ **Brings a returned playhead back into view.**
 *
 * ▶ *"THE VIEW FOLLOWS THE PLAYHEAD"* — owner's report, 2026-09-05, the same
 * day as the space bar. `keepPlayheadInView` declines whenever the transport is
 * not rolling, and both surfaces draw the playhead with an unclamped `tickToX`,
 * so a playhead behind `scrollTicks` is painted off the canvas entirely. Before
 * the return existed a stop always left the playhead inside the view that had
 * been following it; a return of more than one screen would otherwise leave a
 * producer with no way to see where their next `Space` will start from.
 *
 * ⚠ **Only when it is actually off screen**, mirroring `keepPlayheadInView`: a
 * view that jumped on every stop would move while nobody asked for anything.
 *
 * ⚠ **And only if the producer left the follow on.** With it off the view never
 * moved during the pass either, so nothing here is making anything worse —
 * jumping now would be the same unasked-for change, pointing the other way.
 */
function revealPass(subticks: number): void {
  if (!useFollowPlayhead.getState().following) return;
  const span = visibleTickSpan();
  if (!(span > 0)) return;
  const tick = subticks / SUBTICKS_PER_TICK;
  const from = useArrangement.getState().scrollTicks;
  if (tick >= from && tick < from + span) return;
  // ⚠ `scrollToTick` is the exported door and it arms the follow hold. That is
  // right here: this is a deliberate move to a stopped playhead, and the follow
  // fighting it a frame later would be the view arguing with itself.
  scrollToTick(Math.max(0, tick - span * RETURN_LEAD));
}

/**
 * ⛔ **Stops, and puts the playhead back where the pass began.** The space
 * bar's gesture and nothing else's — see {@link startedFrom}.
 *
 * ⚠ **After the stop has been sent, never before.** A locate issued while the
 * transport is still rolling moves the playhead and keeps rolling — a jump in
 * the middle of the music instead of a return at the end of it.
 *
 * ⛔ **The answer is deliberately THROWN AWAY, unlike every other press's.**
 * `Controls::locate` stores into an atomic and `audio_status_of` reads
 * `controls.position()`, which the audio callback publishes only *after* it has
 * consumed that atomic — so the reply carries the position from **before** the
 * locate. Absorbing it wrote a stale position into `AudioStatus.position`, the
 * one field {@link playheadSubticks} falls back to, and the next pass anchored
 * itself to a tick the producer never started from and drifted further forward
 * every cycle. The snapshot reports the new position within a frame; this is
 * the same shape `arrangement.ts`'s `locateTick` has always had.
 *
 * ⚠ Nothing was marked, so there is nothing to come back from: the playhead
 * stays where the music reached, which is the old behaviour and a safe one.
 */
async function stopAndReturn(): Promise<void> {
  const from = startedFrom;
  await stop();
  if (from === null) return;
  await callBackend('transport_locate', { subticks: from });
  revealPass(from);
}

/**
 * ⛔⛔ **THE SPACE BAR'S TRANSPORT TOGGLE.**
 *
 * ▶ Owner, 2026-09-05: *"pressing 'Spacebar' should also be a 'Stop' button as
 * well, not just play … pressing spacebar again can start it from where it
 * first started last time."*
 *
 * ⛔ **It lives here rather than in `useShortcuts`** because it is transport
 * policy, not keyboard policy — and because both of the guards below are about
 * what the engine does with a command, which a shortcut table has no business
 * knowing.
 *
 * ⛔ **Recording is deliberately untouched.** A producer reaching for pause
 * mid-take must not lose the take; Stop and Record are the two gestures that
 * close one, and neither of them is the space bar. A count-in is the same take
 * one beat earlier.
 *
 * # ⛔⛔ Why a duplicate stop is not a no-op
 *
 * `transport_stop` reaches `Transport::press_stop`, and `press_stop` on an
 * **already-stopped** transport is `self.locate(0)` — *"once stops, twice goes
 * home"*, owner 2026-08-27. So a second stop this side sends throws the playhead
 * to bar 1, which is the exact position this whole feature exists to preserve.
 * Two windows produce one, and both are guarded:
 *
 * 1. ⛔ **A press arriving inside the previous one's round trip.** The engine
 *    consumes the request on the next audio callback — about 10 ms at 512
 *    frames — while the *reply* must additionally cross Tauri IPC and close the
 *    take file. So the snapshot can already say `stopped` while `transport_stop`
 *    is still in flight, and a second press read that as *"not rolling, so
 *    play"* — after which the first press's return landed and jumped the
 *    playhead backwards in the middle of the music.
 * 2. ⛔ **A press arriving before the engine has published the stop at all.**
 *    One frame with a device open; up to a second in a window whose meter
 *    poller has not produced a frame, where {@link enginePhase} is on the
 *    once-a-second poll.
 *
 * ⚠ **The guard is on the stop half only, and that asymmetry is the engine's.**
 * A second `REQUEST_PLAY` re-enters `Transport::play` on a rolling transport and
 * changes nothing; a second `REQUEST_STOP` goes home. Guarding the play half
 * too would have made the *"the device was still opening, press it again"* case
 * dead, which is a real thing producers do.
 */
export async function togglePlayback(): Promise<void> {
  if (toggling) return;
  const phase = enginePhase();
  // ⚠ The engine has published something other than the phase the last stop was
  // sent against, so that stop has landed and the guard is spent.
  if (phase !== 'playing') stopSentAt = null;
  if (phase === 'recording' || phase === 'countingIn') return;
  if (phase === 'playing') {
    if (stopSentAt !== null && Date.now() - stopSentAt < STOP_SETTLE_MS) return;
    stopSentAt = Date.now();
  }
  toggling = true;
  try {
    if (phase === 'playing') await stopAndReturn();
    else await play();
  } finally {
    toggling = false;
  }
}

/**
 * Rolls.
 *
 * ⚠ **It also clears a previous refusal.** "Nothing is armed" is about the
 * press that produced it; leaving it on screen through the next action makes it
 * look like a permanent fault.
 */
export async function play(): Promise<void> {
  // ⛔ **The pass begins where the producer last PUT the playhead, or where the
  // engine says it is if they have not put it anywhere since.** That is the
  // whole rule, and both halves of it are load-bearing:
  //
  // ⚠ Pressing Play while it is already playing must not move the mark — the
  // pass began where it began — but every other phase is the start of one,
  // including a `stopped` that a previous `play()` failed to move. ⛔ Keyed on
  // what the ENGINE published rather than on a flag of ours: see `startedFrom`
  // for the two sessions the flag broke.
  //
  // ⛔ And a locate the producer just issued outranks all of it, because the
  // engine has not had time to publish it yet — see `placedByHand`.
  if (enginePhase() !== 'playing' && !placedByHand) startedFrom = playheadSubticks();
  // ⚠ Consumed by this pass, whichever way it went.
  placedByHand = false;
  useTransport.setState({ error: null, pending: 'playing' });
  absorb(await callBackend<TransportState>('transport_play'));
}

/**
 * Stops, and closes the take if one is open.
 *
 * ⛔ **One command.** The transport stops and the take closes inside it, in that
 * order — closing the file while the engine is still writing into the ring
 * means the writer is chasing a producer who has not stopped producing, and the
 * take's own tail is what it would lose. It used to be two commands with a
 * JavaScript `await` between them, which is a round trip of audio nobody asked
 * to keep.
 *
 * ⛔⛔ **IT LEAVES THE PLAYHEAD WHERE IT STOPPED, AND THAT IS A REQUIREMENT.**
 * ▶ Owner, 2026-08-27, in `Transport::press_stop`: *"once stops, twice goes
 * home. The first press leaves the playhead where it stopped, which is what
 * makes 'listen to that again' work."* The space bar's return is deliberately
 * **not** here — see {@link togglePlayback} and {@link startedFrom} — because
 * the Stop button, `SessionRewind`'s per-drag stop (§ F-10) and Record-as-Stop
 * all come through this function, and a return would have reversed a decided
 * requirement for all three.
 */
export async function stop(): Promise<void> {
  useTransport.setState({ error: null, pending: 'stopped' });
  absorb(await callBackend<TransportState>('transport_stop'));
}

/**
 * ⛔ **Record, as a toggle** — owner's requirement.
 *
 * Pressing it while a take is being written stops that take, exactly as Stop
 * does. ⚠ **One command opens the file and rolls the transport**, so recording
 * begins on the press rather than an IPC round trip later.
 *
 * ⛔ **A refusal rolls nothing and says why.** "No writable takes folder" and
 * "nothing is armed" are each a sentence a producer can act on; a Record button
 * that silently does nothing is not.
 *
 * ⛔ **It touches the pass mark at neither end, and that is the point.**
 * *"Pressing it while a take is being written stops that take, exactly as Stop
 * does"* — and {@link stop} leaves the playhead where it stopped, owner
 * 2026-08-27. ⚠ Nothing goes stale by leaving it alone either: `Space` does
 * nothing at all through a take, and {@link play} re-takes the mark from the
 * engine's own playhead at the start of the next pass.
 */
export async function record(): Promise<void> {
  const writing = useTransport.getState().record?.writing === true;
  useTransport.setState({ error: null, pending: writing ? 'stopped' : 'recording' });

  const { value, error } = await callBackendResult<TransportState>('transport_toggle_record');
  if (error !== undefined) {
    useTransport.setState({ error, pending: null });
    return;
  }
  if (value === undefined) {
    // ⚠ No backend at all — a browser or Playwright. Not an error.
    useTransport.setState({ error: null, pending: null });
    return;
  }
  absorb(value);
}

/**
 * ⛔ **How long the count-in is** — owner's requirement, TASK-045H.
 *
 * `mode` is `off`, `seconds` or `bars`. ⚠ **The choice crosses, not a
 * distance**: the engine holds the mode and the amount and resolves them when
 * Record is pressed, which is the only moment the tempo and the position are
 * both known. See `wavelyne_audio::transport::CountIn`.
 *
 * ⛔ **Off is the default**, because Record means record on the press. A
 * count-in happens only when a producer has asked for one in Settings.
 */
export async function setCountIn(mode: string, amount: number): Promise<void> {
  await callBackend('transport_set_count_in', { mode, amount });
}

/**
 * Arms a track, or disarms it.
 *
 * ⚠ **One track at a time in Phase 2**, because the engine takes one tap.
 * Arming a second disarms the first, in one operation — so one undo press puts
 * the whole rack back, including the track that got disarmed on the way.
 */
export async function setArmed(track: string, armed: boolean): Promise<void> {
  // ⚠ Arming is the answer to "nothing is armed", so the refusal goes with it.
  useTransport.setState({ error: null });
  const { value, error } = await callBackendResult<SeamState>('record_arm', { track, armed });
  if (error !== undefined) {
    useTransport.setState({ error });
    return;
  }
  // ⛔ **The strip flips on the first hop.** `record_arm` answers with the whole
  // seam and this used to throw that answer away and ask again — the two-hop
  // shape `SeamState` exists to delete, on the one button whose latency the
  // owner called out by name. ⚠ The second read stays: the take's name and
  // whether it is writing are the recorder's state, not the project's, and the
  // seam does not carry them.
  absorbSeam(value);
  await refreshRecord();
}

/**
 * Opens the folder takes are written into.
 *
 * ⚠ Still useful with an arrangement view: a take that has been recorded but
 * not yet placed on a track is a file, and a producer who wants it in another
 * application needs to find it.
 */
export async function openTakesFolder(): Promise<void> {
  await callBackend('takes_open_folder');
}

/** ⚠ Records why a command refused, for the strip to show. */
export function setTransportError(error: string | null): void {
  useTransport.setState({ error });
}

/** ⚠ Tests only. */
export function resetTransportForTest(): void {
  // ⚠ The pass mark and both of `togglePlayback`'s guards are module state, not
  // store state. A reset that forgot them would leak a return — or a swallowed
  // press — from one test into the next, and `stopSentAt` in particular would
  // make a case fail only when the file ran fast enough to be inside
  // `STOP_SETTLE_MS`.
  startedFrom = null;
  placedByHand = false;
  toggling = false;
  stopSentAt = null;
  useTransport.setState({ error: null, record: null, pending: null });
}

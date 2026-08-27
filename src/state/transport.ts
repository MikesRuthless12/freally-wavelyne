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
import type { TransportCode } from '../lib/meterBridge';

import { refreshArrangement } from './arrangement';
import { collectTakeEnvelope } from './meters';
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
 * Rolls.
 *
 * ⚠ **It also clears a previous refusal.** "Nothing is armed" is about the
 * press that produced it; leaving it on screen through the next action makes it
 * look like a permanent fault.
 */
export async function play(): Promise<void> {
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
 * both known. See `ronin_audio::transport::CountIn`.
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
  useTransport.setState({ error: null, record: null, pending: null });
}

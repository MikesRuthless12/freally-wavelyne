/**
 * The meters, polled at frame rate.
 *
 * ⛔ **One poller for the whole application, not one per strip.** A mixer with
 * forty channels would otherwise open forty reads a frame — and each read
 * *drains* the engine's accumulators, so the forty strips would each get a
 * fraction of the peaks and every meter would under-read. The bank is drained
 * once and the strips select out of the result.
 *
 * ⚠ **It runs only while something is watching.** `subscribe` starts the loop on
 * the first listener and stops it on the last, so a session with the mixer panel
 * hidden is not doing 60 fetches a second for nobody.
 */

import { create } from 'zustand';

import {
  readMeters,
  type ChannelReading,
  type MeterSnapshot,
  type TransportReading,
} from '../lib/meterBridge';
import { pushTakePeak } from './takeScope';

interface MeterState {
  /** The most recent snapshot, or `null` before the first read succeeds. */
  readonly snapshot: MeterSnapshot | null;
}

export const useMeterState = create<MeterState>(() => ({ snapshot: null }));

/**
 * Which channel's peak the take's envelope is being fed from.
 *
 * ⚠ **Set by the recorder, not worked out here.** Whether a take is open and
 * which channel is armed are the transport's answers; this module only knows how
 * to read a snapshot. A meters module that sniffed the mixer for an armed strip
 * would be a second opinion about what is being recorded.
 */
let recordingSlot: { slot: number } | null = null;

/**
 * Tells the poller to collect an envelope for a take. ⚠ `null` stops it.
 *
 * ⛔ Called when a take opens and when it closes — see `state/transport.ts`.
 */
export function collectTakeEnvelope(into: { slot: number } | null): void {
  recordingSlot = into;
}

/** Appends this snapshot's reading to the open take's envelope, if there is one. */
function feedTakeEnvelope(snapshot: MeterSnapshot): void {
  if (recordingSlot === null) return;
  const reading = snapshot.channels[recordingSlot.slot];
  if (reading === undefined) return;
  pushTakePeak(reading.peak);
}

/** How many components currently want meters. */
let watchers = 0;
/** The `requestAnimationFrame` handle, when the loop is running. */
let frame: number | undefined;
/** ⚠ Guards against two reads overlapping on a slow frame — see `tick`. */
let reading = false;

function tick(): void {
  frame = requestAnimationFrame(tick);
  // ⛔ **One read in flight at a time.** `readMeters` is async; on a frame
  // slower than the fetch, a second read would start before the first returned
  // and both would drain the bank — halving every peak, intermittently, only
  // under load. Skipping a frame is the correct answer: the accumulator means
  // the next read still reports the loudest thing that happened.
  if (reading) return;
  reading = true;
  void readMeters()
    .then((snapshot) => {
      if (snapshot !== null) {
        useMeterState.setState({ snapshot });
        // ⛔ **The take's envelope is fed HERE**, from the snapshot the engine
        // just published, and nowhere else. It is the same accumulator-drained
        // peak the meters draw, so the waveform a producer watches while they
        // sing and the level they see on the strip cannot disagree. See
        // `state/takeScope.ts`.
        feedTakeEnvelope(snapshot);
      }
    })
    .finally(() => {
      reading = false;
    });
}

/**
 * Starts the poller for as long as the returned function is not called.
 *
 * ⚠ Reference-counted rather than a boolean: two panels showing meters must not
 * have the first one to unmount stop the loop for the other.
 */
export function watchMeters(): () => void {
  watchers += 1;
  if (frame === undefined) frame = requestAnimationFrame(tick);
  return () => {
    watchers -= 1;
    if (watchers <= 0 && frame !== undefined) {
      cancelAnimationFrame(frame);
      frame = undefined;
      watchers = 0;
    }
  };
}

/**
 * ⛔ **Where the playhead actually reached**, at frame rate.
 *
 * ⚠ **Never interpolated.** TASK-045A is explicit: the playhead is drawn from
 * the position the audio thread published, and a playhead that predicts is
 * wrong every time a buffer is late — which looks like the audio is stuttering
 * when it is not.
 *
 * ⚠ `null` before the first read answers, and outside Tauri for ever. The
 * arrangement draws no playhead rather than one parked at bar 1, because a
 * playhead at bar 1 is a claim and "no engine" is the truth.
 */
export function usePlayhead(): TransportReading | null {
  return useMeterState((state) => state.snapshot?.transport ?? null);
}

/**
 * Where the playhead is **right now**, read without subscribing to it.
 *
 * ⛔ **For code that needs the position inside a handler, not on every frame.**
 * `decodeSnapshot` builds a fresh `transport` object on each read, so
 * `Object.is` never matches and every `usePlayhead` subscriber re-renders sixty
 * times a second — with the transport stopped and every field byte-identical.
 *
 * ⚠ In `Arrangement` that was the whole subtree: `rowsOf` rebuilding two
 * hundred `Row` objects twelve thousand times a second, a two-hundred-element
 * `find`, twenty `t()` calls, every visible `TrackHeader` re-rendered with fresh
 * closures, and both canvases re-registering their `requestAnimationFrame`
 * loops — all to hand two click handlers a number they only read when clicked.
 * ⛔ That is the FR-013 budget spent on a value nothing was drawing.
 */
export function usePlayheadPosition(): number | null {
  // ⚠ **A number, not the reading.** zustand compares with `Object.is`, and
  // `decodeSnapshot` builds a fresh `transport` object on every read — so
  // selecting the object re-renders the subscriber sixty times a second even
  // with the transport stopped and every field identical. A primitive compares
  // equal, so a stopped transport costs nothing and a rolling one costs exactly
  // what a moving readout is worth.
  return useMeterState((state) => state.snapshot?.transport.position ?? null);
}

/**
 * What the transport is doing, as one value.
 *
 * ⚠ Same reason as [`usePlayheadPosition`] — and this one changes only when the
 * transport genuinely changes state, so a subscriber re-renders on a press and
 * never in between.
 */
export function useTransportPhase(): TransportReading['state'] | null {
  return useMeterState((state) => state.snapshot?.transport.state ?? null);
}

export function playheadNow(): TransportReading | null {
  return useMeterState.getState().snapshot?.transport ?? null;
}

/**
 * One channel's reading, or `null` if the engine is not reporting it.
 *
 * ⚠ `null` and "silence" are different answers and both are rendered. A strip
 * whose meter slot does not exist yet must not draw a confident −∞.
 */
export function useMeter(slot: number | null): ChannelReading | null {
  return useMeterState((state) => {
    if (slot === null) return null;
    return state.snapshot?.channels[slot] ?? null;
  });
}

/** ⚠ Tests only — lets a case start from "nothing has been read". */
export function resetMetersForTest(): void {
  useMeterState.setState({ snapshot: null });
  watchers = 0;
  if (frame !== undefined) cancelAnimationFrame(frame);
  frame = undefined;
  reading = false;
}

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
 *
 * ⛔⛔ **AND A QUIET SESSION IS READ TEN TIMES A SECOND, NOT SIXTY** — TASK-679D
 * (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the ram and
 * cpu usage"*). ▶ Every window read the snapshot on every frame for its whole
 * life, the transport stopped and everything silent — sixty requests a second
 * through WebView2 into the application and back, per window, for numbers that
 * had not moved. Once [[QUIET_FRAMES]] snapshots in a row say nothing new
 * ([[quietSince]]), the poller reads every [[IDLE_POLL_MS]] on a timer and asks
 * for no frames; the first snapshot that says anything, and the first key or
 * press in the window, bring it back to frame rate at once. ⚠ The bank drains on
 * read, so a peak that lands while it is slow is reported by the next read —
 * late by at most [[IDLE_POLL_MS]], never lost.
 */

import { useEffect, useRef, type RefObject } from 'react';
import { create } from 'zustand';

import {
  CONVERT_NONE,
  DROP_NONE,
  EXPORT_NONE,
  readMeters,
  type MeterSnapshot,
  type Signals,
  type TransportReading,
} from '../lib/meterBridge';
import { wakeFrameLoops } from '../lib/paintGate';
import { readClock } from '../lib/readClock';
import { isPanelAwake } from './panels';
import { pushTakePeak } from './takeScope';
import { cancelFrame, requestFrame } from '../lib/frameClock';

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

/** ⛔ TASK-679D: snapshots in a row that said nothing new before the poller slows. */
export const QUIET_FRAMES = 30;
/** ⛔ TASK-679D: how often a quiet poller reads (ms) — ten a second, not sixty. */
export const IDLE_POLL_MS = 100;

/** How many components currently want meters. */
let watchers = 0;
/**
 * ⛔ **Everything that follows the playhead, on ONE loop.**
 *
 * This module's own header says *"one poller for the whole application, not one
 * per strip"*, and the readout and the count-in each opened a
 * `requestAnimationFrame` loop beside it. Three loops is the smaller problem.
 * The real ones: `tick` **skips a frame** when a read is still in flight, so a
 * private loop runs its body on frames where the data has not changed; and
 * neither of them took a `watchMeters` subscription, so with the arrangement and
 * the mixer both closed the poller was **not running at all** and a count-in
 * would have counted down to nothing.
 */
const listeners = new Set<(snapshot: MeterSnapshot) => void>();
/** The `requestAnimationFrame` handle, when the loop is running at frame rate. */
let frame: number | undefined;
/** ⛔ TASK-679D: the slow timer, when the loop is reading a quiet session. */
let slow: ReturnType<typeof setTimeout> | undefined;
/** ⛔ TASK-679D: how many snapshots in a row have said nothing new. */
let quiet = 0;
/** The snapshot before the last, to tell what moved. */
let previous: MeterSnapshot | null = null;
/** ⚠ Guards against two reads overlapping on a slow frame — see `tick`. */
let reading = false;
/** ⛔ TASK-679D (L8): the snapshot last published, to tell news from a quiet one. */
let published: MeterSnapshot | null = null;
/**
 * ⛔ TASK-679D: **at most sixty reads a second** whatever the display's frame rate — a 240 Hz
 * screen asked two hundred a second. See `lib/readClock.ts`.
 */
const turns = readClock();

/** A peak under this is silence to every meter in the product: −60 dBFS, the floor. */
const SILENT_PEAK = 0.001;

/** ⚠ Whether two sets of counters say the same — every field, compared. */
function sameSignals(a: Signals, b: Signals): boolean {
  return (Object.keys(a) as (keyof Signals)[]).every((key) => a[key] === b[key]);
}

/**
 * ⛔⛔ **WHETHER A SNAPSHOT SAID NOTHING NEW** — TASK-679D. The transport
 * stopped where it was, no count-in, no take open, no channel above the floor
 * or reducing or with a new clip, no drag, conversion or export under way, and
 * every cross-window counter where it was. ⚠ Anything else is news, and news
 * reads at frame rate.
 */
export function quietSince(now: MeterSnapshot, before: MeterSnapshot | null): boolean {
  if (before === null || recordingSlot !== null) return false;
  const { transport, signals, channels } = now;
  if (
    transport.state !== 'stopped' ||
    transport.countIn > 0 ||
    transport.position !== before.transport.position ||
    transport.xruns !== before.transport.xruns
  ) {
    return false;
  }
  if (
    signals.dropState !== DROP_NONE ||
    signals.convertState !== CONVERT_NONE ||
    signals.exportFile !== 0 ||
    signals.exportState !== EXPORT_NONE ||
    !sameSignals(signals, before.signals)
  ) {
    return false;
  }
  if (channels.length !== before.channels.length) return false;
  return channels.every(
    (channel, at) =>
      channel.peak < SILENT_PEAK &&
      (channel.reduction ?? 0) === 0 &&
      channel.clipped === before.channels[at]?.clipped,
  );
}

/** ⚠ The next read: on a frame, or — a quiet session — on the slow timer. */
function schedule(): void {
  if (quiet >= QUIET_FRAMES) slow = setTimeout(tick, IDLE_POLL_MS);
  else frame = requestFrame(tick);
}

/**
 * ⛔ **Back to frame rate, now** — a snapshot said something, or the producer
 * pressed something. ⚠ Nothing while nobody watches.
 */
function wake(): void {
  quiet = 0;
  if (watchers <= 0 || slow === undefined) return;
  clearTimeout(slow);
  slow = undefined;
  if (frame === undefined) frame = requestFrame(tick);
}

/** ⛔ Quiet long enough: the frame already asked for becomes the slow timer. */
function slowDown(): void {
  if (watchers <= 0 || frame === undefined) return;
  cancelFrame(frame);
  frame = undefined;
  slow = setTimeout(tick, IDLE_POLL_MS);
}

/** ⚠ A key or a press is a producer about to want the meters live. */
const INPUTS = ['keydown', 'pointerdown'] as const;

function tick(): void {
  frame = undefined;
  slow = undefined;
  schedule();
  // ⛔ **A HIDDEN WINDOW DOES NO FRAME-RATE WORK** — TASK-063A, FR-008.
  //
  // ⛔ **A hidden webview is not an idle one, and this is the trap.** A
  // detached mixer that a producer closed goes on running: without this it would
  // drain the meter bank sixty times a second for a window nobody can see, on
  // the machine whose audio thread must not be starved. ⚠ The failure is
  // INVISIBLE — everything still looks right — and shows up only as xruns
  // somebody blames on their interface.
  //
  // ⚠ The loop is left running rather than cancelled, so showing the window
  // again is instant. One comparison per frame is what that costs.
  if (!isPanelAwake()) return;
  // ⛔ **One read in flight at a time.** `readMeters` is async; on a frame
  // slower than the fetch, a second read would start before the first returned
  // and both would drain the bank — halving every peak, intermittently, only
  // under load. Skipping a frame is the correct answer: the accumulator means
  // the next read still reports the loudest thing that happened.
  if (reading) return;
  // ⛔ TASK-679D: a frame faster than sixty a second draws the last snapshot.
  if (!turns.due()) return;
  reading = true;
  void readMeters()
    .then((snapshot) => {
      if (snapshot === null) return;
      // ⛔ TASK-679D: counted before it is published, so news wakes the loop
      // before any listener runs.
      if (!quietSince(snapshot, previous)) wake();
      else if ((quiet += 1) === QUIET_FRAMES) slowDown();
      previous = snapshot;
      publishSnapshot(snapshot);
    })
    .finally(() => {
      reading = false;
    });
}

/**
 * ⛔ **Everything one snapshot causes, in the order it causes it.**
 *
 * ⚠ Its own function rather than the body of `tick`'s `then`, so a test can
 * drive the exact path the poller drives. A test that wrote `useMeterState`
 * directly would assert on a component that never heard anything, and would go
 * green the day its subscription broke — which is the whole class of bug this
 * project keeps finding.
 */
export function publishSnapshot(snapshot: MeterSnapshot): void {
  // ⛔ TASK-679D (L8): news — the playhead, a level, a drag — wakes the canvas
  // loops asleep over a still picture (`lib/paintGate.ts`); a quiet one does not.
  if (!quietSince(snapshot, published)) wakeFrameLoops();
  published = snapshot;
  useMeterState.setState({ snapshot });
  // ⛔ **The take's envelope is fed HERE**, from the snapshot the engine just
  // published, and nowhere else. It is the same accumulator-drained peak the
  // meters draw, so the waveform a producer watches while they sing and the
  // level they see on the strip cannot disagree. See `state/takeScope.ts`.
  feedTakeEnvelope(snapshot);
  // ⚠ After the state, so a listener that reads the store sees this snapshot
  // rather than the one before it.
  for (const listener of listeners) listener(snapshot);
}

/**
 * Starts the poller for as long as the returned function is not called.
 *
 * ⚠ Reference-counted rather than a boolean: two panels showing meters must not
 * have the first one to unmount stop the loop for the other.
 */
export function watchMeters(): () => void {
  watchers += 1;
  if (watchers === 1) {
    quiet = 0;
    previous = null;
    for (const type of INPUTS)
      window.addEventListener(type, wake, { capture: true, passive: true });
  }
  if (frame === undefined && slow === undefined) frame = requestFrame(tick);
  return () => {
    watchers -= 1;
    if (watchers <= 0) {
      stopPolling();
      watchers = 0;
    }
  };
}

/** ⚠ Every read and every listener let go — the last watcher left. */
function stopPolling(): void {
  if (frame !== undefined) cancelFrame(frame);
  if (slow !== undefined) clearTimeout(slow);
  frame = undefined;
  slow = undefined;
  if (typeof window !== 'undefined') {
    for (const type of INPUTS) window.removeEventListener(type, wake, { capture: true });
  }
}

/**
 * ⛔ **Writes a text node from every snapshot the engine publishes.**
 *
 * ⛔ **For the readouts that must not re-render React.** Phase Gate 4 found the
 * arrangement, the ruler, the timeline and the transport bar all re-rendering
 * sixty times a second for a value nothing drew, tearing down and re-registering
 * their frame loops as they went. A number that changes every frame is exactly
 * that shape, so it is written straight into the DOM and React never hears.
 *
 * ⚠ **It rides the meter poller rather than opening a loop.** One loop for the
 * application — see `listeners` — which also means the caller gets a
 * `watchMeters` subscription without having to remember one, and the callback
 * fires once per **actual** snapshot rather than once per frame.
 *
 * ⚠ **The DOM is touched only when the text changes.** Most snapshots produce
 * the same string, and a text-node write invalidates layout. `data-showing` says
 * whether there is anything to read, so a caller can keep the space and drop the
 * ink rather than unmounting and reflowing whatever is beside it.
 */
export function useSnapshotText(
  node: RefObject<HTMLElement | null>,
  render: (snapshot: MeterSnapshot) => string,
): void {
  useSnapshotWrite(node, render, (element, next) => {
    element.textContent = next;
    element.dataset.showing = next === '' ? 'false' : 'true';
  });
}

/**
 * ⛔ **Writes a `data-` attribute from every snapshot**, on the same terms.
 *
 * ⚠ **For the ones that are drawn by CSS rather than read as text.** The
 * metronome's beat dots are two circles either side of an `M`; which one is
 * filled is a *state*, not a string, and writing the glyphs into a text node
 * would put the `M` inside the thing that changes — so it would vanish the
 * moment the transport stopped.
 */
export function useSnapshotData(
  node: RefObject<HTMLElement | null>,
  key: string,
  render: (snapshot: MeterSnapshot) => string,
): void {
  useSnapshotWrite(node, render, (element, next) => {
    element.dataset[key] = next;
  });
}

/**
 * ⛔ **Writes any attribute from every snapshot**, on the same terms.
 *
 * ⚠ **For an `aria-` value that follows the playhead.** The ruler is a
 * `slider` whose `aria-valuenow` is where the playhead is; subscribing the
 * component to the position re-rendered the whole ruler sixty times a second
 * while rolling, for one attribute. ⚠ The caller still renders the attribute's
 * value before the first snapshot — React sets it once and, the prop never
 * changing, never writes it again.
 */
export function useSnapshotAttr(
  node: RefObject<HTMLElement | null>,
  attribute: string,
  render: (snapshot: MeterSnapshot) => string,
): void {
  useSnapshotWrite(node, render, (element, next) => {
    element.setAttribute(attribute, next);
  });
}

/** What all three of the above are. */
function useSnapshotWrite(
  node: RefObject<HTMLElement | null>,
  render: (snapshot: MeterSnapshot) => string,
  apply: (element: HTMLElement, next: string) => void,
): void {
  // ⚠ Held in refs so a `render` that closes over changing props does not
  // re-subscribe — the subscription is to the poller, not to the callback.
  const latest = useRef(render);
  latest.current = render;
  const write = useRef(apply);
  write.current = apply;

  useEffect(() => {
    let shown: string | null = null;
    return onSnapshot((snapshot) => {
      const element = node.current;
      if (element === null) return;
      const next = latest.current(snapshot);
      if (next === shown) return;
      shown = next;
      write.current(element, next);
    });
  }, [node]);
}

/**
 * Calls `listener` with every snapshot, and keeps the poller running meanwhile.
 *
 * ⚠ Returns the unsubscribe, which also releases the poller — see
 * `watchMeters`, which is reference-counted for exactly this.
 */
export function onSnapshot(listener: (snapshot: MeterSnapshot) => void): () => void {
  listeners.add(listener);
  const release = watchMeters();
  return () => {
    listeners.delete(listener);
    release();
  };
}

/**
 * ⛔ **Where the playhead actually reached**, in subticks, at frame rate.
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

/**
 * Where the playhead is **right now**, read without subscribing to it.
 *
 * ⛔ **For code that needs the position inside a handler, not on every frame.**
 * `decodeSnapshot` builds a fresh `transport` object on each read, so
 * `Object.is` never matches and a component subscribed to the reading
 * re-renders sixty times a second — with the transport stopped and every field
 * byte-identical.
 *
 * ⚠ In `Arrangement` that was the whole subtree: `rowsOf` rebuilding two
 * hundred `Row` objects twelve thousand times a second, a two-hundred-element
 * `find`, twenty `t()` calls, every visible `TrackHeader` re-rendered with fresh
 * closures, and both canvases re-registering their `requestAnimationFrame`
 * loops — all to hand two click handlers a number they only read when clicked.
 * ⛔ That is the FR-013 budget spent on a value nothing was drawing.
 */
export function playheadNow(): TransportReading | null {
  return useMeterState.getState().snapshot?.transport ?? null;
}

/**
 * One channel's peak, linear, or `null` if the engine is not reporting it.
 *
 * ⚠ `null` and "silence" are different answers and both are rendered. A strip
 * whose meter slot does not exist yet must not draw a confident −∞.
 *
 * ⚠ **A number, not the reading**, for [`usePlayheadPosition`]'s reason:
 * `decodeSnapshot` builds a fresh `ChannelReading` on every read, so selecting
 * the object re-rendered every strip's meter sixty times a second in silence.
 */
export function useMeterPeak(slot: number | null): number | null {
  return useMeterState((state) =>
    slot === null ? null : (state.snapshot?.channels[slot]?.peak ?? null),
  );
}

/**
 * ⛔ **The most the strip's compressor took off since the last frame**, in
 * decibels (zero or more) — TASK-423, the strip's gain-reduction light. `0` with
 * no reading. ⚠ A number, not the reading, for the reason [[useMeterPeak]] gives.
 */
export function useMeterReduction(slot: number | null): number {
  return useMeterState((state) =>
    slot === null ? 0 : (state.snapshot?.channels[slot]?.reduction ?? 0),
  );
}

/** ⛔ Whether the engine has latched a clip on that channel. `false` with no reading. */
export function useMeterClipped(slot: number | null): boolean {
  return useMeterState((state) =>
    slot === null ? false : (state.snapshot?.channels[slot]?.clipped ?? false),
  );
}

/** ⚠ Tests only — lets a case start from "nothing has been read". */
export function resetMetersForTest(): void {
  useMeterState.setState({ snapshot: null });
  watchers = 0;
  stopPolling();
  reading = false;
  quiet = 0;
  previous = null;
  published = null;
  turns.reset();
}

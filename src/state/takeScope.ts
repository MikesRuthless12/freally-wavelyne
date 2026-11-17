/**
 * ⛔⛔ **THE TAKE BEING RECORDED, DRAWN AS IT IS WRITTEN** — TASK-900 (the owner,
 * 2026-11-16: *"ensure that when you record a vocal take, that it shows the
 * waveform as it is recording it, not waiting until after the vocal take is done
 * recording to show you the waveform that is being drawn"*; and, 2026-08-26, four
 * times: *"draw my waveform as I am singing not after I am done recording"*).
 *
 * ▶ **What it was, and why he asked again.** The growing clip drew a level
 * borrowed from the armed track's meter, one column a frame. A track's meter is
 * what the track SOUNDS, and an armed track that does not monitor its input
 * sounds nothing: the take grew as a flat line and its waveform appeared when
 * Stop was pressed (measured on the release build, 2026-11-16). And where it did
 * show, it was a 60 Hz level bar, not the take.
 *
 * ⛔ **It is the take's own samples now.** The recorder's writer thread folds
 * every frame it writes into peaks by the rule a finished file is scanned by
 * (`wavelyne_explorer::peaks::Fold`: the same buckets, the same bytes), and
 * `record_shape` says where they stand on the timeline by the sum the finished
 * clip is placed by (`Project::ticks_covered`). So what is drawn while singing is
 * the waveform the clip will have, where the clip will be — monitoring or not,
 * whatever the tempo, from the count-in's handover frame.
 *
 * ⚠ **Asked for in pieces, a dozen times a second** ([[TAKE_SHAPE_POLL_MS]]):
 * the page keeps the pairs that are finished and asks from there, so a read is a
 * few bytes however long the take. Only while a take is open and something draws
 * it ([[watchLiveTake]]).
 *
 * ⚠ **Read, never subscribed to** — the rule the playhead follows
 * (`state/meters.ts`). The one thing that draws it is the arrangement's own frame
 * loop, which compares [[liveTakeSerial]] in its paint gate: a subscription
 * would re-render the arrangement's subtree for a picture React does not render.
 *
 * ⛔ **Nothing is kept once the take is on the track** ([[forgetTake]]): the
 * finished clip draws from its own scan.
 */

import type { TakeShape } from '../bindings/TakeShape';
import { callBackend } from '../lib/backend';
import { wakeFrameLoops } from '../lib/paintGate';

/** ⛔ How often an open take's shape is asked for (ms): a dozen times a second. */
export const TAKE_SHAPE_POLL_MS = 80;

/** ⚠ How long after Stop the tail the writer was still draining is asked for (ms). */
const LAST_LOOK_MS = 250;

/** ⛔ The take so far: its peaks, and where they stand. */
export interface LiveTake {
  /** How many frames each pair covers. */
  readonly framesPerPeak: number;
  /** The rate it is written at. */
  readonly sampleRate: number;
  /** How many frames the peaks cover. */
  readonly frames: number;
  /** Where the take begins, in ticks. */
  readonly startTick: number;
  /** How many ticks the peaks cover from there. */
  readonly lengthTicks: number;
  /** The quietest sample of each bucket, 0…255 over −1…1. ⚠ The last may still be filling. */
  readonly low: readonly number[];
  /** The loudest. */
  readonly high: readonly number[];
  /** ⛔ TASK-679I: each bucket's loudness (its RMS), 0…255 over 0…1, lit inside the band. */
  readonly rms?: readonly number[];
}

let low: number[] = [];
let high: number[] = [];
let rms: number[] = [];
let take: LiveTake | null = null;
/** How many pairs are finished: where the next read asks from. */
let closed = 0;
/** ⚠ Moves whenever the shape does: what a canvas's paint gate compares. */
let serial = 0;
/** Which take the answers belong to: one that arrives for a take since forgotten is dropped. */
let generation = 0;
let following = false;
let watchers = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let lastLook: ReturnType<typeof setTimeout> | undefined;
let asking = false;

/** ⛔ The take being written, as far as it has been heard of; `null` with none. */
export function liveTake(): LiveTake | null {
  return take;
}

/** ⚠ A number that moves whenever [[liveTake]] does. */
export function liveTakeSerial(): number {
  return serial;
}

/**
 * ⛔ **Takes one answer in**: the pairs it holds replace everything from its
 * `from` on (the last pair kept from the read before was still filling), and its
 * `closed` is where the next read asks from. ⚠ An answer that starts past what is
 * held is a hole, and is left out: the next read asks from what is held.
 */
export function takeIn(answer: TakeShape): void {
  if (answer.from > low.length) return;
  low.length = answer.from;
  high.length = answer.from;
  rms.length = Math.min(rms.length, answer.from);
  for (const value of answer.low) low.push(value);
  for (const value of answer.high) high.push(value);
  // ⚠ An older engine answers no loudness: then none is drawn, never one guessed.
  for (const value of answer.rms ?? []) rms.push(value);
  closed = Math.min(answer.closed, low.length);
  take = {
    framesPerPeak: answer.framesPerPeak,
    sampleRate: answer.sampleRate,
    frames: answer.frames,
    startTick: answer.startTick,
    lengthTicks: answer.lengthTicks,
    low,
    high,
    rms,
  };
  serial += 1;
  // ⚠ A canvas whose loop went to sleep paints the new shape on its next frame.
  wakeFrameLoops();
}

/** One read: what is new since the pairs held. ⚠ One at a time. */
async function look(): Promise<void> {
  if (asking) return;
  asking = true;
  const mine = generation;
  try {
    const answer = await callBackend<TakeShape>('record_shape', { from: closed });
    if (answer !== undefined && mine === generation) takeIn(answer);
  } finally {
    asking = false;
  }
}

/** Starts or stops the reads: only while a take is open and something draws it. */
function pace(): void {
  const wanted = following && watchers > 0;
  if (wanted && timer === undefined) {
    timer = setInterval(() => {
      void look();
    }, TAKE_SHAPE_POLL_MS);
    void look();
  } else if (!wanted && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  }
}

/**
 * ⛔ **A take opened**: whatever the last one left is forgotten, and its shape is
 * read from now on. ⚠ Called on the edge, by whoever learns a take began
 * (`state/transport.ts`).
 */
export function followTake(): void {
  forgetTake();
  following = true;
  pace();
}

/**
 * ⛔ **The take closed**: no more reads — but what was read stays, because the
 * growing clip is still on screen while the file is closed and placed. ⚠ One
 * last look a moment later, for the tail the writer was still draining.
 */
export function leaveTake(): void {
  if (!following) return;
  following = false;
  pace();
  if (watchers === 0) return;
  void look();
  if (lastLook !== undefined) clearTimeout(lastLook);
  const mine = generation;
  lastLook = setTimeout(() => {
    lastLook = undefined;
    if (mine === generation) void look();
  }, LAST_LOOK_MS);
}

/** ⛔ Forgets the take: the clip has landed, or another take is beginning. */
export function forgetTake(): void {
  generation += 1;
  following = false;
  pace();
  if (lastLook !== undefined) clearTimeout(lastLook);
  lastLook = undefined;
  low = [];
  high = [];
  rms = [];
  closed = 0;
  if (take !== null) {
    take = null;
    serial += 1;
  }
}

/**
 * ⛔ **Something draws the live take** — the arrangement, for as long as it is
 * mounted. Answers its release. ⚠ A window that draws no arrangement asks for
 * nothing, however long the take.
 */
export function watchLiveTake(): () => void {
  watchers += 1;
  pace();
  let released = false;
  return () => {
    if (released) return;
    released = true;
    watchers -= 1;
    pace();
  };
}

/** ⚠ Tests only: nothing held, nobody watching. */
export function resetLiveTakeForTest(): void {
  forgetTake();
  watchers = 0;
  pace();
  asking = false;
  serial = 0;
}

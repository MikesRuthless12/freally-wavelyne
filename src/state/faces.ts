/**
 * ⛔⛔ **The live device faces, polled at frame rate while one is on screen** —
 * TASK-414 (FR-122).
 *
 * ▶ A face that mounts calls `showFace` (through `useLiveFace`) and the poll
 * starts; the last to unmount stops it and tells the engine at once (an empty
 * watch). In between, every frame reads the shown faces' bytes over the meter's
 * own scheme (`lib/faceBridge.ts`) and folds them in here: each face's history
 * (the blocks since the cursor this window last read), its spectrum, its stereo
 * field and its latest reading.
 *
 * ⚠ **The engine copies only what a window asks for**, and the request is the
 * watch, so a face that is folded, closed or in a hidden window costs the audio
 * thread one load a block. A hidden window (`isPanelAwake`) does not poll at all,
 * and the cursors start again when it wakes.
 *
 * ⛔⛔ **A WINDOW GOING HIDDEN LETS ITS FACES GO AT ONCE** — 425.2 (F1R6). ▶ It
 * only stopped polling, and so told the engine nothing: up to sixteen faces stayed
 * shown, the audio thread copying each one every block, for a window nobody could
 * see. ⚠ Now it sends the empty watch as it goes hidden, as the last face to
 * unmount does, and the next poll after it wakes asks again. ⚠ Either release
 * waits for a poll still on its way, so the engine hears the release last.
 *
 * ⛔⛔ **A SILENT FACE IS READ TEN TIMES A SECOND, NOT SIXTY** — TASK-679D (L2;
 * the owner, 2026-11-14: *"fast and nimble, not slow and hogging the ram and cpu
 * usage"*). ▶ Every shown face was read on every frame, the transport stopped and
 * its device silent. Once [[QUIET_POLLS]] polls in a row have said nothing new
 * ([[quietPoll]]: the transport stopped, every block at the floor with no
 * reduction, every spectrum settled, every rider still), the poller reads every
 * [[IDLE_FACES_MS]] on a timer and asks for no frames; a poll with news, a key or
 * a press in the window, and a face newly shown bring it back to frame rate at
 * once.
 *
 * ⛔⛔ **AND A FACE'S HISTORY IS APPENDED, NOT COPIED** — TASK-679D (L2). ▶ Each
 * poll built every shown face a new array of its whole history (up to
 * [[HISTORY_KEPT]] blocks), sixty times a second, whether or not anything drew
 * it. ⚠ Now the blocks are appended in place to one store per face, and a face's
 * `history` is an array made the first time it is read (and kept for that face),
 * holding exactly the blocks that face was folded with.
 *
 * ## ⛔ What is a reading and what is drawing
 *
 * The bytes are what the engine measured. The spectrum's FALL — a band dropping
 * over 300 ms rather than at once (Handscore's design, `analysis::FALL_MS`) — is
 * a drawing decision applied here, and with reduced motion it is not applied:
 * the readings still update, because they carry information, but nothing moves
 * for show (FR-122).
 */

import { useEffect, useRef, useState } from 'react';
import { create } from 'zustand';

import {
  readFaces,
  type FaceEntry,
  type FaceReading,
  type FacesSnapshot,
  type FaceWant,
} from '../lib/faceBridge';
import { readClock } from '../lib/readClock';
import { quietSince, useMeterState } from './meters';
import { reducedMotion } from './motion';
import { isPanelAwake, usePanels } from './panels';
import { cancelFrame, requestFrame } from '../lib/frameClock';

/** ⚠ How many blocks of history the page keeps a face: about 8 s at 128 frames. */
export const HISTORY_KEPT = 3_000;
/** ⛔ How long a spectrum band takes to fall 63 % of the way, in milliseconds. */
export const SPECTRUM_FALL_MS = 300;
/** ⛔ TASK-679D: polls in a row that said nothing new before the poller slows. */
export const QUIET_POLLS = 30;
/** ⛔ TASK-679D: how often a quiet poller reads (ms) — ten a second, not sixty. */
export const IDLE_FACES_MS = 100;
/** ⛔ TASK-679D: how often a rider ([[useFaceRider]]) reads while the poller is quiet (ms). */
export const RIDE_IDLE_MS = 1_000;

/** A level under this is silence, as every meter in the product draws it: −60 dBFS. */
const SILENT_LEVEL = 0.001;
/** ⚠ A reduction under this is none (dB). */
const NO_REDUCTION_DB = 0.01;
/** ⚠ A band this close to its reading has finished falling (dB). */
const SETTLED_DB = 0.5;

/** ⛔ One face, as the page draws it. */
export interface LiveFace {
  readonly device: string;
  /** Every block the page has read, oldest first, at most [[HISTORY_KEPT]]. */
  readonly history: readonly FaceEntry[];
  /** The newest block, or `null` before the first. */
  readonly latest: FaceEntry | null;
  /** dBFS by band, in and out, with the fall applied — or `null`. */
  readonly bandsIn: readonly number[] | null;
  readonly bandsOut: readonly number[] | null;
  /** The scope's newest points, `[mid, side]`. */
  readonly scope: readonly (readonly [number, number])[];
  readonly correlation: number | null;
  readonly sampleRate: number;
  readonly tempo: number;
  readonly beatsPerBar: number;
  readonly beatUnit: number;
  /** ⛔ Blocks the engine overwrote before this window read them, in all. */
  readonly lost: number;
  /** When the page last folded a poll in, `performance.now()`. */
  readonly at: number;
}

interface FacesState {
  readonly faces: Readonly<Record<string, LiveFace>>;
  /** ⛔ A face this window asked for found no room in the engine's bank. */
  readonly full: boolean;
}

export const useFaces = create<FacesState>(() => ({ faces: {}, full: false }));

/** Who wants each face, by what they need — one entry per mounted face. */
const wanted = new Map<string, number[]>();
/** The history cursor this window last read, by face. */
const cursors = new Map<string, number>();
/**
 * ⛔ TASK-679D: **each face's blocks, appended in place.** `base` is the number
 * of blocks let go from the front, so a face's `end` (blocks folded, in all)
 * still finds its own after the store is trimmed.
 */
interface Kept {
  readonly entries: FaceEntry[];
  base: number;
}
const kept = new Map<string, Kept>();
/** ⚠ How many history arrays have been made — a test reads it. */
let copies = 0;
/** The `requestAnimationFrame` handle, when the loop reads at frame rate. */
let frame: number | undefined;
/** ⛔ TASK-679D: the slow timer, when the loop reads a quiet face. */
let slow: ReturnType<typeof setTimeout> | undefined;
/** ⛔ TASK-679D: how many polls in a row have said nothing new. */
let quiet = 0;
let reading = false;
let wasAwake = true;
/**
 * ⚠ The poll on its way, settled either way, or `null`: a release waits for it
 * ([[releaseAll]]).
 */
let inFlight: Promise<void> | null = null;

/**
 * ⛔ TASK-679D: **a reading a face takes beyond the snapshot**, run on this
 * loop ([[useFaceRider]]). `moving` is whether its last reading said anything
 * is sounding.
 */
interface Rider {
  readonly read: () => void;
  readonly everyMs: number;
  last: number;
  moving: boolean;
}
const riders = new Set<Rider>();
/**
 * ⛔ TASK-679D: **at most sixty polls a second** whatever the display's frame rate — a 240 Hz
 * screen asked a hundred and sixty. See `lib/readClock.ts`.
 */
const turns = readClock();

/** ⛔ This window's watch, as the next poll sends it. */
export function facesWanted(): FaceWant[] {
  return [...wanted.entries()].map(([device, needs]) => ({
    device,
    since: cursors.get(device) ?? 0,
    needs: needs.reduce((all, need) => all | need, 0),
  }));
}

/** Whether anything keeps the loop going: a face shown or a rider riding. */
function busy(): boolean {
  return wanted.size > 0 || riders.size > 0;
}

/** ⚠ The next tick: on a frame, or — a quiet face — on the slow timer. */
function schedule(): void {
  if (quiet >= QUIET_POLLS) slow = setTimeout(tick, IDLE_FACES_MS);
  else frame = requestFrame(tick);
}

/** ⛔ The loop, if it is not already running. */
function start(): void {
  if (frame !== undefined || slow !== undefined) return;
  if (typeof requestAnimationFrame !== 'function') return;
  frame = requestFrame(tick);
}

/** ⚠ Every tick let go. */
function stop(): void {
  if (frame !== undefined && typeof cancelAnimationFrame === 'function') {
    cancelFrame(frame);
  }
  if (slow !== undefined) clearTimeout(slow);
  frame = undefined;
  slow = undefined;
}

/**
 * ⛔ **Back to frame rate, now** — a poll said something, a face was shown, or
 * the producer pressed something. ⚠ Nothing while nothing is shown.
 */
function wake(): void {
  quiet = 0;
  if (!busy() || slow === undefined) return;
  clearTimeout(slow);
  slow = undefined;
  start();
}

/** ⚠ A key or a press is a producer about to want the faces live. */
const INPUTS = ['keydown', 'pointerdown'] as const;
let listening = false;

function listen(on: boolean): void {
  if (on === listening || typeof window === 'undefined') return;
  listening = on;
  for (const type of INPUTS) {
    if (on) window.addEventListener(type, wake, { capture: true, passive: true });
    else window.removeEventListener(type, wake, { capture: true });
  }
}

/** ⚠ Whether two bands say the same, near enough, or both say nothing. */
function settled(shown: readonly number[] | null, read: readonly number[] | null): boolean {
  if (shown === null || read === null) return shown === read;
  if (shown.length !== read.length) return false;
  return read.every((level, band) => {
    const at = shown[band] ?? level;
    return !Number.isFinite(at) || !Number.isFinite(level) || Math.abs(at - level) < SETTLED_DB;
  });
}

/**
 * ⛔⛔ **WHETHER A POLL SAID NOTHING NEW** — TASK-679D. The transport stopped
 * (the meters' own reading), every block since the cursor at the floor with its
 * reduction where it was, every face's spectrum done falling, and every rider
 * still. ⚠ Anything else is news, and news reads at frame rate.
 */
function quietPoll(snapshot: FacesSnapshot | null): boolean {
  const transport = useMeterState.getState().snapshot?.transport;
  if (transport !== undefined && (transport.state !== 'stopped' || transport.countIn > 0)) {
    return false;
  }
  for (const rider of riders) if (rider.moving) return false;
  if (snapshot === null) return true;
  const shown = useFaces.getState().faces;
  return snapshot.faces.every((face) => {
    const drawn = shown[face.device];
    // ⛔ A reduction is news when it MOVES. A gate held shut over silence reduces by its whole
    // range for as long as it is shut, and that is one picture, drawn once: measured on the
    // release build (2026-11-16), calling any reduction news kept Wavelyne Gate's face read
    // sixty times a second and drawn at the display's rate, stopped and silent.
    let reduction = drawn?.latest?.reductionDb ?? 0;
    const loud = face.entries.some((entry) => {
      if (entry.levelIn >= SILENT_LEVEL || entry.levelOut >= SILENT_LEVEL) return true;
      const moved = Math.abs(entry.reductionDb - reduction) > NO_REDUCTION_DB;
      reduction = entry.reductionDb;
      return moved;
    });
    if (loud) return false;
    return (
      drawn === undefined ||
      (settled(drawn.bandsIn, face.bandsIn) && settled(drawn.bandsOut, face.bandsOut))
    );
  });
}

/** ⛔ TASK-679D: every rider whose reading is due, at its quiet rate while quiet. */
function ride(now: number): void {
  for (const rider of riders) {
    const every = quiet >= QUIET_POLLS ? Math.max(rider.everyMs, RIDE_IDLE_MS) : rider.everyMs;
    if (now - rider.last < every) continue;
    rider.last = now;
    rider.read();
  }
}

/** ⚠ What a poll's answer causes, news counted before it is published. */
function landed(snapshot: FacesSnapshot | null): void {
  if (snapshot !== null) {
    const news = !quietPoll(snapshot);
    publishFaces(snapshot, performance.now(), reducedMotion());
    count(news);
  } else {
    count(!quietPoll(null));
  }
}

/** ⚠ One poll's verdict: news wakes the loop; enough quiet ones slow it. */
function count(news: boolean): void {
  if (news) wake();
  else if (quiet < QUIET_POLLS && (quiet += 1) === QUIET_POLLS) slowDown();
}

/** ⛔ Quiet long enough: the frame already asked for becomes the slow timer. */
function slowDown(): void {
  if (!busy() || frame === undefined) return;
  if (typeof cancelAnimationFrame === 'function') cancelFrame(frame);
  frame = undefined;
  slow = setTimeout(tick, IDLE_FACES_MS);
}

function tick(): void {
  frame = undefined;
  slow = undefined;
  const awake = isPanelAwake();
  // ⛔ A hidden window polls nothing and asks for no tick; woken, its cursors
  // start again, because the engine let its faces go meanwhile and gave them
  // slots afresh (the panels' subscription below starts the loop again).
  if (!awake) {
    wasAwake = false;
    return;
  }
  schedule();
  if (!wasAwake) {
    cursors.clear();
    wasAwake = true;
    // ⚠ Woken, the beat starts again from now (`readClock`): the first frame reads, never one
    // that came within a period of the last read before the window hid.
    turns.reset();
  }
  ride(Date.now());
  if (reading) return;
  // ⛔ TASK-679D: a frame faster than sixty a second draws the last reading.
  if (!turns.due()) return;
  if (wanted.size === 0) {
    // ⚠ Riders alone: their own readings decide whether anything moves.
    count(!quietPoll(null));
    return;
  }
  reading = true;
  const poll = readFaces(facesWanted())
    .then(landed)
    .finally(() => {
      reading = false;
    });
  const settledPoll = poll.then(
    () => undefined,
    () => undefined,
  );
  inFlight = settledPoll;
  void settledPoll.then(() => {
    if (inFlight === settledPoll) inFlight = null;
  });
}

/**
 * ⛔ **Tells the engine this window shows no face** — the empty watch — after a
 * poll still on its way, so the engine hears the release last; ⚠ unless, by
 * then, the window shows one again (awake, with a face mounted), which the next
 * poll asks for itself.
 */
function releaseAll(): void {
  const send = (): void => {
    if (wanted.size === 0 || !isPanelAwake()) void readFaces([]);
  };
  if (inFlight === null) send();
  else void inFlight.then(send);
}

// ⛔ 425.2 (F1R6): the window going hidden lets its faces go at once; woken, the
// next poll starts their cursors again (`tick`), whether or not frames ran while
// it was hidden. ⛔ TASK-679D: and the loop, which asks for no tick while
// hidden, starts again at frame rate.
usePanels.subscribe((state, before) => {
  if (before.awake === state.awake) return;
  if (state.awake) {
    if (busy()) {
      quiet = 0;
      start();
    }
    return;
  }
  wasAwake = false;
  stop();
  if (wanted.size > 0) releaseAll();
});

// ⛔ TASK-679D: **news on the meters wakes a quiet loop at once.** A still session reads each
// rider once a second; a level that rises or a playhead that moves (the meters' own verdict,
// `quietSince`) is the session no longer still, and a face must not wait out the rest of that
// second to show it. ⚠ Only while the loop is on its slow timer: at frame rate there is nothing
// to wake.
useMeterState.subscribe((state, before) => {
  if (slow === undefined || state.snapshot === null) return;
  if (!quietSince(state.snapshot, before.snapshot)) wake();
});

/**
 * A band falls toward `level` from `shown` over `elapsed` ms, or rises at once.
 * ⛔ 425.2: **a band that is not a number is not fallen from**, nor toward — the
 * engine measures the device's raw output, a NaN sample makes a NaN band, and a
 * fall from NaN is NaN for every frame after: one bad block blanked the band
 * until the face was shown again. The reading is taken as it is; drawing it is
 * `liveReadings`' business.
 */
function fall(shown: number, level: number, elapsed: number): number {
  if (!Number.isFinite(shown) || !Number.isFinite(level) || level >= shown) return level;
  return level + (shown - level) * Math.exp(-elapsed / SPECTRUM_FALL_MS);
}

function bandsAfter(
  before: readonly number[] | null | undefined,
  now: readonly number[] | null,
  elapsed: number,
  reduced: boolean,
): readonly number[] | null {
  if (now === null) return before ?? null;
  if (reduced || before === null || before === undefined || before.length !== now.length) {
    return now;
  }
  return now.map((level, band) => fall(before[band] ?? level, level, elapsed));
}

/**
 * ⛔ TASK-679D: **`store`'s blocks up to `end`, the newest [[HISTORY_KEPT]]** —
 * made when a face first reads its history, never on a poll.
 */
function historyOf(store: Kept, end: number): readonly FaceEntry[] {
  copies += 1;
  const from = Math.max(end - HISTORY_KEPT, store.base);
  return store.entries.slice(from - store.base, end - store.base);
}

/** ⛔ One face's reading folded into what the page already drew. */
function fold(
  before: LiveFace | undefined,
  reading: FaceReading,
  now: number,
  reduced: boolean,
): LiveFace {
  let store = kept.get(reading.device);
  if (store === undefined) {
    store = { entries: [], base: 0 };
    kept.set(reading.device, store);
  }
  for (const entry of reading.entries) store.entries.push(entry);
  // ⚠ Trimmed to half again what is kept, never to the bone: a face folded a
  // few polls ago still finds its own blocks.
  if (store.entries.length > 2 * HISTORY_KEPT) {
    const gone = store.entries.length - Math.ceil(1.5 * HISTORY_KEPT);
    store.entries.splice(0, gone);
    store.base += gone;
  }
  const held = store;
  const end = held.base + held.entries.length;
  const latest = held.entries[held.entries.length - 1] ?? null;
  const elapsed = before === undefined ? 0 : Math.max(0, now - before.at);
  let history: readonly FaceEntry[] | undefined;
  return {
    device: reading.device,
    get history() {
      history ??= historyOf(held, end);
      return history;
    },
    latest,
    bandsIn: bandsAfter(before?.bandsIn, reading.bandsIn, elapsed, reduced),
    bandsOut: bandsAfter(before?.bandsOut, reading.bandsOut, elapsed, reduced),
    scope: reading.scope.length > 0 ? reading.scope : (before?.scope ?? []),
    correlation: reading.correlation ?? before?.correlation ?? null,
    sampleRate: reading.sampleRate,
    tempo: reading.tempo,
    beatsPerBar: reading.beatsPerBar,
    beatUnit: reading.beatUnit,
    lost: (before?.lost ?? 0) + reading.lost,
    at: now,
  };
}

/**
 * ⛔ **Everything one poll causes.** Its own function, so a test drives the
 * exact path the poller drives (the meters' `publishSnapshot` rule).
 */
export function publishFaces(snapshot: FacesSnapshot, now: number, reduced: boolean): void {
  const faces: Record<string, LiveFace> = { ...useFaces.getState().faces };
  for (const reading of snapshot.faces) {
    // ⚠ A face released while its poll was in flight is not brought back.
    if (!wanted.has(reading.device)) continue;
    cursors.set(reading.device, reading.cursor);
    faces[reading.device] = fold(faces[reading.device], reading, now, reduced);
  }
  // ⛔ A face the engine had no room for starts its cursor again when it gets one.
  if (snapshot.full) {
    for (const device of wanted.keys()) {
      if (!snapshot.faces.some((face) => face.device === device)) cursors.delete(device);
    }
  }
  useFaces.setState({ faces, full: snapshot.full });
}

/** ⚠ The loop let go with nothing left to keep it: no face, no rider. */
function idle(): void {
  if (busy()) return;
  stop();
  listen(false);
}

/**
 * ⛔ **Shows a face for as long as the returned function is not called.**
 * Reference-counted: two panels drawing one device keep it shown until both go.
 */
export function showFace(device: string, needs: number): () => void {
  const held = wanted.get(device) ?? [];
  held.push(needs);
  wanted.set(device, held);
  listen(true);
  // ⛔ TASK-679D: a face newly shown reads at frame rate at once.
  wake();
  start();
  let released = false;
  return () => {
    if (released) return;
    released = true;
    const still = wanted.get(device) ?? [];
    const at = still.indexOf(needs);
    if (at >= 0) still.splice(at, 1);
    if (still.length > 0) return;
    wanted.delete(device);
    cursors.delete(device);
    kept.delete(device);
    const rest = Object.fromEntries(
      Object.entries(useFaces.getState().faces).filter(([shown]) => shown !== device),
    );
    useFaces.setState({ faces: rest });
    if (wanted.size === 0) {
      idle();
      // ⛔ Tell the engine now: nothing is shown.
      releaseAll();
    }
  };
}

/**
 * ⛔ **A mounted face's live reading** — `undefined` until the engine has
 * answered, and always with no backend (a browser, a test): the face then draws
 * its resting values. `device` undefined shows nothing.
 */
export function useLiveFace(device: string | undefined, needs: number): LiveFace | undefined {
  useEffect(() => {
    if (device === undefined) return undefined;
    return showFace(device, needs);
  }, [device, needs]);
  return useFaces((state) => (device === undefined ? undefined : state.faces[device]));
}

/**
 * ⛔⛔ **A READING A FACE TAKES BEYOND THE SNAPSHOT, ON THE FACES' ONE LOOP** —
 * TASK-679D (L2). ▶ A face that asks the engine something of its own (Wavelyne
 * Sub's analyser, `sub_view`) opened its own `setInterval` beside the faces'
 * loop: ten reads a second for as long as it was mounted, hidden window or not,
 * silent or not.
 *
 * ⚠ Here `read` answers what it read (`undefined`: nothing, no backend), and runs
 * on this loop: at most every `everyMs` while anything moves, at most every
 * [[RIDE_IDLE_MS]] once the loop is quiet, never in a hidden window. `moving`
 * says whether a reading is sounding; one that is wakes the loop. Answers the
 * last reading, or `undefined` before the first. `key` changes start it afresh
 * (a new device, a new resolution).
 */
export function useFaceRider<T>(
  read: () => Promise<T | undefined>,
  moving: (value: T) => boolean,
  everyMs: number,
  key: string,
): T | undefined {
  const [value, setValue] = useState<T | undefined>(undefined);
  const latest = useRef({ read, moving });
  latest.current = { read, moving };
  useEffect(() => {
    let current = true;
    const release = rideFaces((landed) => {
      void latest.current.read().then((next) => {
        if (!current || next === undefined) return;
        landed(latest.current.moving(next));
        setValue(next);
      });
    }, everyMs);
    return () => {
      current = false;
      release();
    };
  }, [everyMs, key]);
  return value;
}

/**
 * ⛔⛔ **A READING PUT ON THE FACES' ONE LOOP, FROM ANYWHERE** — TASK-679D. What
 * [[useFaceRider]] is made of, for a reader that is not one component's own
 * (`state/faceAsk.ts`: one ask per question, shared by every face that asks it).
 *
 * `read` runs when the reading is due (at most every `everyMs` while anything
 * moves, at most every [[RIDE_IDLE_MS]] once the loop is quiet, never in a hidden
 * window), the first time at once. It calls `landed(moving)` when its answer
 * arrives: `moving` is whether the answer says something is sounding, and one
 * that is wakes the loop. Answers the function that takes it off the loop.
 */
export function rideFaces(
  read: (landed: (moving: boolean) => void) => void,
  everyMs: number,
): () => void {
  const rider: Rider = {
    everyMs,
    last: Number.NEGATIVE_INFINITY,
    moving: false,
    read: () => {
      read((moving) => {
        // ⚠ An answer that lands after the rider left moves nothing.
        if (!riders.has(rider)) return;
        rider.moving = moving;
        if (moving) wake();
      });
    },
  };
  riders.add(rider);
  listen(true);
  wake();
  // ⚠ The first reading at once, not a frame later. ⛔ Never in a hidden window: there it is
  // left due, and the first tick after the window shows takes it.
  if (isPanelAwake()) {
    rider.last = Date.now();
    rider.read();
    start();
  }
  return () => {
    riders.delete(rider);
    idle();
  };
}

/** ⚠ For tests: how many history arrays have been made. */
export function historyCopiesForTest(): number {
  return copies;
}

/**
 * ⚠ For tests: what the faces' plumbing still holds — the faces shown, their cursors, their
 * stores of blocks, the riders, the faces drawn and whether the window's keys are listened to.
 */
export function facesRetainedForTest(): Record<string, number> {
  return {
    wanted: wanted.size,
    cursors: cursors.size,
    kept: kept.size,
    riders: riders.size,
    faces: Object.keys(useFaces.getState().faces).length,
    listening: listening ? 1 : 0,
    looping: frame !== undefined || slow !== undefined ? 1 : 0,
  };
}

/** ⚠ For tests: forget every face, cursor and poll. */
export function resetFaces(): void {
  wanted.clear();
  cursors.clear();
  kept.clear();
  riders.clear();
  stop();
  listen(false);
  reading = false;
  wasAwake = true;
  inFlight = null;
  quiet = 0;
  turns.reset();
  useFaces.setState({ faces: {}, full: false });
}

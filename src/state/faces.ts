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
 * ## ⛔ What is a reading and what is drawing
 *
 * The bytes are what the engine measured. The spectrum's FALL — a band dropping
 * over 300 ms rather than at once (Handscore's design, `analysis::FALL_MS`) — is
 * a drawing decision applied here, and with reduced motion it is not applied:
 * the readings still update, because they carry information, but nothing moves
 * for show (FR-122).
 */

import { useEffect } from 'react';
import { create } from 'zustand';

import {
  readFaces,
  type FaceEntry,
  type FaceReading,
  type FacesSnapshot,
  type FaceWant,
} from '../lib/faceBridge';
import { reducedMotion } from './motion';
import { isPanelAwake, usePanels } from './panels';

/** ⚠ How many blocks of history the page keeps a face: about 8 s at 128 frames. */
export const HISTORY_KEPT = 3_000;
/** ⛔ How long a spectrum band takes to fall 63 % of the way, in milliseconds. */
export const SPECTRUM_FALL_MS = 300;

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
let frame: number | undefined;
let reading = false;
let wasAwake = true;
/**
 * ⚠ The poll on its way, settled either way, or `null`: a release waits for it
 * ([[releaseAll]]).
 */
let inFlight: Promise<void> | null = null;

/** ⛔ This window's watch, as the next poll sends it. */
export function facesWanted(): FaceWant[] {
  return [...wanted.entries()].map(([device, needs]) => ({
    device,
    since: cursors.get(device) ?? 0,
    needs: needs.reduce((all, need) => all | need, 0),
  }));
}

function tick(): void {
  frame = requestAnimationFrame(tick);
  const awake = isPanelAwake();
  // ⛔ A hidden window polls nothing; woken, its cursors start again, because
  // the engine let its faces go meanwhile and gave them slots afresh.
  if (!awake) {
    wasAwake = false;
    return;
  }
  if (!wasAwake) {
    cursors.clear();
    wasAwake = true;
  }
  if (reading || wanted.size === 0) return;
  reading = true;
  const poll = readFaces(facesWanted())
    .then((snapshot) => {
      if (snapshot !== null) publishFaces(snapshot, performance.now(), reducedMotion());
    })
    .finally(() => {
      reading = false;
    });
  const settled = poll.then(
    () => undefined,
    () => undefined,
  );
  inFlight = settled;
  void settled.then(() => {
    if (inFlight === settled) inFlight = null;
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
// it was hidden.
usePanels.subscribe((state, before) => {
  if (!before.awake || state.awake) return;
  wasAwake = false;
  if (wanted.size > 0) releaseAll();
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

/** ⛔ One face's reading folded into what the page already drew. */
function fold(
  before: LiveFace | undefined,
  reading: FaceReading,
  now: number,
  reduced: boolean,
): LiveFace {
  const history = [...(before?.history ?? []), ...reading.entries];
  const kept = history.length > HISTORY_KEPT ? history.slice(-HISTORY_KEPT) : history;
  const elapsed = before === undefined ? 0 : Math.max(0, now - before.at);
  return {
    device: reading.device,
    history: kept,
    latest: kept[kept.length - 1] ?? null,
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

/**
 * ⛔ **Shows a face for as long as the returned function is not called.**
 * Reference-counted: two panels drawing one device keep it shown until both go.
 */
export function showFace(device: string, needs: number): () => void {
  const held = wanted.get(device) ?? [];
  held.push(needs);
  wanted.set(device, held);
  if (frame === undefined && typeof requestAnimationFrame === 'function') {
    frame = requestAnimationFrame(tick);
  }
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
    const rest = Object.fromEntries(
      Object.entries(useFaces.getState().faces).filter(([held]) => held !== device),
    );
    useFaces.setState({ faces: rest });
    if (wanted.size === 0) {
      if (frame !== undefined) cancelAnimationFrame(frame);
      frame = undefined;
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

/** ⚠ For tests: forget every face, cursor and poll. */
export function resetFaces(): void {
  wanted.clear();
  cursors.clear();
  if (frame !== undefined && typeof cancelAnimationFrame === 'function') {
    cancelAnimationFrame(frame);
  }
  frame = undefined;
  reading = false;
  wasAwake = true;
  inFlight = null;
  useFaces.setState({ faces: {}, full: false });
}

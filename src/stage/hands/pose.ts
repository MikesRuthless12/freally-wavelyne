/**
 * The pose solver (PRD FR-018; roadmap TASK-039, TASK-040): where both hands
 * are at a moment of the song, from the hand plan — a pure function of the
 * moment.
 *
 * - **The hands** sit where their anchors say: each placed so its fingers'
 *   natural places fit the keys of the position (FR-017's anchors), following
 *   them on critically damped springs (ω 18 rad/s) that **arrive 120 ms before
 *   a new position's first note**, square to the keys, turned a little onto
 *   the thumb for spans over an octave (≤ 12°).
 * - **A hand that crosses the other goes up and over it** (owner instruction
 *   49), and stays above it while crossed.
 * - **Each finger** is on its key from the note's start to its end, following
 *   the key down (FR-018 (5): the pad meets the key's top at the note-on); it
 *   lifts after (higher for a louder note, lower at a quicker tempo) — ⛔ and,
 *   off its key, is carried along by its hand (TASK-386, `fingerTarget`'s
 *   `drift`) — travels to its next key in an arc — higher for a finger passing over the thumb,
 *   tucked low for the thumb passing under — and comes down onto it; with no
 *   note for more than a beat it relaxes above its place.
 * - **A hand with nothing to play for more than two bars** (a section sat out)
 *   lifts off the keys and rests, drawn back toward the player, and is over its
 *   keys again as its next position arrives; **in a drop-out both hands lift**
 *   (PRD FR-117).
 * - **The IK** (`ik.ts`) bends each finger to its target.
 *
 * ⛔ **Time drives the stage**: no state is kept between frames; the hands at a
 * moment are the same however the moment was reached.
 * ⛔ **The pose and the keys agree**: a held finger follows its key by the very
 * function the key moves by (`pressAt`).
 */

import * as THREE from 'three';

import type { FingerEvent, HandAnchor, HandPlan } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import {
  BLACK_FRONT_Z,
  BLACK_LENGTH,
  BLACK_RISE,
  BLACK_WIDTH,
  HIGHEST,
  KEYBOARD_WIDTH,
  KEYTOP_HEIGHT,
  KEY_DIP,
  LOWEST,
  PIVOT_DEPTH,
  WHITE_LENGTH,
  WHITE_PITCH,
  WHITE_PITCHES,
  isBlack,
  place,
  pressAt,
} from '../pianos/keys';
import { lastAtOrBefore, songIndex, type NoteIndex } from '../noteIndex';
import {
  FINGER_LIMITS,
  LITTLE_LIMITS,
  THUMB_LIMITS,
  bendOf,
  padAt,
  rotationsFor,
  solveChain,
  type Angles,
  type Chain,
  type Limits,
} from './ik';
import { FINGERS, fingerOf, type Finger, type HandRig, type Side } from './rig';
import { springAt, type Step } from './springs';

const DEG = Math.PI / 180;

/** Where a finger meets a key: this far from a white key's front edge, and from a black key's. */
const WHITE_CONTACT = 0.045;
const BLACK_CONTACT = 0.03;
/** The thumb, shorter, plays nearer each key's front, on the side of its tip. */
const THUMB_WHITE_CONTACT = 0.03;
const THUMB_BLACK_CONTACT = 0.02;
/** The wrist: this far above the white keytops (PRD § 9), and toward the player from the keys' front. */
const WRIST_LIFT = 0.025;
const WRIST_Z = 0.062;
/** The hand's pitch: the knuckles above the wrist. */
const HAND_PITCH = 10 * DEG;
/** The wrist's spring (FR-018 (4)); a finger moves by its own phases (`phases`). */
const WRIST_OMEGA = 18;
/** A new position is reached this long before its first note (FR-018 (2)). */
const ANTICIPATION_MS = 120;
/** A hand rests after more than this many beats with nothing to play (two bars of 4/4). */
const REST_BEATS = 8;
/** How far a resting hand lifts and draws back toward the player (m), and how long it takes. */
const REST_LIFT = 0.07;
const REST_BACK = 0.05;
const REST_RAMP_MS = 350;
/**
 * A wide chord flattens the hand (a pianist's spread): from a span this wide
 * (m, the outer keys' centres — a five-finger position's) to an octave's, the
 * wrist comes down to `FLAT_LIFT`, the hand levels to `FLAT_PITCH` and moves
 * `FLAT_IN` in, so the fingers reach out straighter and spread from the
 * knuckles.
 */
const SPREAD_FROM = 0.095;
const SPREAD_TO = 0.165;
const FLAT_LIFT = 0.018;
const FLAT_PITCH = 1 * DEG;
const FLAT_IN = 0.014;
/** The most a hand turns onto its thumb for a wide span. */
const MAX_PRONATION = 12 * DEG;
/** Two hands closer than this (wrist to wrist, m) are crossing: one goes over. */
const CROSS_GAP = 0.08;
/** ⛔ TASK-437K: how far beside the other a resting hand sits — clear of crossing (m). */
const REST_BESIDE = CROSS_GAP + 0.04;
/** How high and how far in a crossing hand passes over the other. */
const CROSS_LIFT = 0.055;
const CROSS_IN = 0.03;

/**
 * Each finger's place across the right hand when it plays (m, the hand's own
 * x; the left hand's is its mirror): a curved finger's pad is nearly under its
 * knuckle, so its knuckle's place, a little fanned; the thumb's, a key's width
 * beyond the index finger's.
 */
export const PLAYING_LANES: Lanes = {
  thumb: -0.05,
  index: -0.0275,
  middle: -0.009,
  ring: 0.0105,
  little: 0.0295,
};

/**
 * ⛔ C3 (488.2): the farthest a resting hand is drawn beside the other — where it would play the
 * keyboard's last key with its little finger (C8 for the right hand, A0 for the left), so it is
 * never drawn past the keys.
 */
const REST_HIGHEST = place(HIGHEST).x - PLAYING_LANES.little;
const REST_LOWEST = place(LOWEST).x + PLAYING_LANES.little;

/**
 * Where a finger (the thumb, if `thumb`) meets key `pitch` (stage
 * coordinates), the key `press` (0–1) down, into `out`.
 */
export function contactPoint(
  pitch: number,
  press: number,
  out: THREE.Vector3,
  thumb = false,
): THREE.Vector3 {
  const key = place(pitch);
  const z = key.black
    ? BLACK_FRONT_Z - (thumb ? THUMB_BLACK_CONTACT : BLACK_CONTACT)
    : -(thumb ? THUMB_WHITE_CONTACT : WHITE_CONTACT);
  const top = KEYTOP_HEIGHT + (key.black ? BLACK_RISE : 0);
  // The key turns on its rail: a point `z` from the front drops in proportion.
  const lever = (PIVOT_DEPTH + z) / PIVOT_DEPTH;
  return out.set(key.x, top - press * KEY_DIP * lever, z);
}

/** One note under one finger, on the song's clock (ms) — at the pads, `pitch` is the pad. */
export interface Strike {
  on: number;
  off: number;
  pitch: number;
  vel: number;
  /** The finger passes over or under another finger to get here. */
  passing: boolean;
}

/** One hand's part of the plan, timed. */
interface HandTimeline {
  side: Side;
  strikes: Record<Finger, Strike[]>;
  /** The hand's place across the keys, its depth into them, its turn onto the thumb. */
  x: Step[];
  z: Step[];
  roll: Step[];
  /** How flat the hand is: 0 a curved five-finger position, 1 spread for a wide chord. */
  flat: Step[];
  /** When the hand last started moving to a new place (for who crosses over whom). */
  moves: number[];
  /** When it lifts off the keys to rest (ms): nothing to play for long, or a drop-out. */
  rests: { from: number; to: number }[];
}

/** A song for the hands: both timelines, the tempo and the loop. */
export interface HandSong {
  right: HandTimeline;
  left: HandTimeline;
  bpm: number;
  loopMs: number;
}

/** Each finger's natural place across the keys in a hand's own frame (m): measured from the model. */
type Lanes = Record<Finger, number>;

/**
 * How much each finger's key weighs in placing the hand: the thumb swings far
 * to either side from its base, the little finger hardly at all, so the hand
 * sits nearer the fingers and the thumb reaches.
 */
const FIT_WEIGHT: Record<Finger, number> = {
  thumb: 0.5,
  index: 1,
  middle: 1,
  ring: 1,
  little: 1.15,
};

/** How much wider a fully flattened hand's fingers fan than its curved ones'. */
const FLAT_FAN = 0.45;

/**
 * The hand x that puts its fingers' natural places nearest their keys — fanned
 * wider as the hand flattens (`flatness`, 0–1).
 */
function fitX(
  notes: { finger: Finger; pitch: number }[],
  lanes: Lanes,
  fallback: number,
  flatness = 0,
): number {
  if (!notes.length) return fallback;
  let sum = 0;
  let weight = 0;
  for (const n of notes) {
    const lane = lanes[n.finger] * (1 + FLAT_FAN * flatness);
    sum += (place(n.pitch).x - lane) * FIT_WEIGHT[n.finger];
    weight += FIT_WEIGHT[n.finger];
  }
  return sum / weight;
}

/**
 * The hand's place for one position, refined by the fingers themselves: from
 * the fit, the hand is set down, each finger reaches for its key (the IK),
 * and the hand moves by what they could not reach — a few times. Once per
 * position, when a song is loaded; never per frame.
 */
function refine(
  drive: HandDriver,
  notes: { finger: Finger; pitch: number }[],
  place3: number[],
): void {
  const seen = new Set<string>();
  const keys = notes.filter((n) => {
    const key = `${n.finger}:${n.pitch}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  if (!keys.length) return;
  for (let iter = 0; iter < 6; iter++) {
    placeRoot(drive, place3, 0, 0);
    let dx = 0;
    let dz = 0;
    let weight = 0;
    let worst = 0;
    for (const { finger, pitch } of keys) {
      contactPoint(pitch, 0, target, finger === 'thumb');
      reach(drive, finger, target, padWorld);
      const w = FIT_WEIGHT[finger];
      dx += (target.x - padWorld.x) * w;
      dz += (target.z - padWorld.z) * w;
      weight += w;
      worst = Math.max(worst, target.distanceTo(padWorld));
    }
    if (worst < 0.0005) return;
    place3[0]! += dx / weight;
    place3[1]! += (dz / weight) * 0.7;
  }
}

/**
 * ⛔ **A finger holding a key is bent sideways no further than this share of its limit while its
 * hand sets off** (Wavelyne's TASK-373A, Handscore's TASK-386) — a pianist's hand moves on as far
 * as the held finger lets it, never wrenching the finger to its limit. ⚠ Measured: any share from
 * 0.3 to 0.45 gives the same frames through the four passages; 0.5 and above let the crossing's
 * little finger bend far enough to meet the ring again, and land the arpeggio's C4 0.55 mm off.
 */
const HELD_COMFORT = 0.4;

/** How finely the hand's place is searched between where it was and where it goes. */
const WAYPOINT_STEPS = 24;

/** How near a finger's pad must reach a key's contact point to be on it (m): the planner's own. */
const ON_KEY = 0.0005;

/** A note by the finger that plays it. */
type Fingered = { finger: Finger; pitch: number };

/** Whether every one of `notes` is reached from the hand as placed — and, `comfort`, unstrained. */
function reaches(drive: HandDriver, notes: readonly Fingered[], comfort: number): boolean {
  for (const { finger, pitch } of notes) {
    contactPoint(pitch, 0, target, finger === 'thumb');
    if (solveFor(drive, finger, target, padWorld) > ON_KEY) return false;
    const solve = drive.fingers[finger];
    if (Math.abs(solve.angles.abduction) > comfort * solve.chain.limits.abduction) return false;
  }
  return true;
}

/**
 * ⛔⛔ **WHERE THE HAND STOPS FIRST WHEN IT SETS OFF WHILE A KEY IS STILL HELD** — Wavelyne's
 * TASK-373A (Handscore's TASK-386, carried by TASK-373).
 *
 * ▶ The hand sets off for its next place when the last note of the old one is STRUCK (it must, to
 * arrive on time), and a finger still holding that note was pulled sideways to its limit as the
 * hand went — through its neighbour: the crossing's little finger on G5 while the hand went 3 cm
 * right for the thumb to pass under onto E5. So the hand goes first to the place nearest its new
 * one from which ([[waypoint]]):
 *
 * - every `held` key is still held **unstrained** (within [[HELD_COMFORT]] of its finger's limit);
 * - every one of the new place's first notes (`first`) is reached **exactly** — the hand stopping
 *   there, and on the way: `onTime` asks from the hand as it will be at their note-on;
 *
 * and goes on to its new place as the held keys are let go. ⚠ **Only where such a place exists**:
 * where none does — the arpeggio's middle finger on G5 as the index strikes E5, which no place of
 * the hand reaches together within the fingers' sideways limits — it goes straight there as before,
 * so no note lands a hair from where it landed. (A two-step move tried in TASK-373 went to a place
 * from which both were merely in reach, and landed the scale's A3 3.4 mm off its key.)
 */
function waypoint(
  drive: HandDriver,
  from: number,
  to: readonly number[],
  held: readonly Fingered[],
  first: readonly Fingered[],
  onTime: (x: number) => boolean,
): number | null {
  // ⚠ A finger that strikes a new first note has let its key go: it holds nothing.
  const striking = new Set(first.map((note) => note.finger));
  const holding = held.filter((note) => !striking.has(note.finger));
  if (holding.length === 0) return null;
  placeRoot(drive, to, 0, 0);
  if (reaches(drive, holding, HELD_COMFORT)) return null;
  for (let k = 1; k <= WAYPOINT_STEPS; k++) {
    const x = to[0]! + ((from - to[0]!) * k) / WAYPOINT_STEPS;
    placeRoot(drive, [x, to[1]!, to[2]!, to[3]!], 0, 0);
    if (reaches(drive, holding, HELD_COMFORT) && reaches(drive, first, 1) && onTime(x)) return x;
  }
  return null;
}

/**
 * One hand's timeline from the plan: its notes by finger, and its place at
 * each anchor — the springs' steps, each starting early enough to arrive
 * `ANTICIPATION_MS` before the anchor's first note, but never before the
 * last note of the place it leaves has been struck. ⛔ A key of the old place
 * still held as it sets off: first to where that key is held unstrained, then
 * on as it is let go ([[waypoint]], TASK-373A).
 */
function timeline(
  plan: HandPlan,
  side: Side,
  bpm: number,
  loopMs: number,
  drive: HandDriver,
  keys: NoteIndex,
): HandTimeline {
  const { lanes } = drive;
  const hand = side;
  const ms = msPerTick(bpm);
  const events = plan.events.filter((e) => e.hand === hand);
  const strikes = Object.fromEntries(FINGERS.map((f) => [f, [] as Strike[]])) as Record<
    Finger,
    Strike[]
  >;
  // A finger lets go when its key does: the keys' own index, which lets a key struck again
  // soon rise first — the finger rides it up and strikes again, never holding it down.
  // ⛔ S1-3: asked ONCE a note, here — the strikes, the passing check and the held keys all read
  // `offs` — never once a pair of notes, nor once an anchor for every note before it: on 512 bars
  // of eighth notes that was 3 million asks and most of two seconds on the page's one thread
  // (`long.test.ts`).
  const offs = events.map(
    (e) => keys.noteAt(e.pitch, e.startTick * ms)?.end ?? (e.startTick + e.lenTicks) * ms,
  );
  events.forEach((e, k) => {
    strikes[fingerOf(e.finger)].push({
      on: e.startTick * ms,
      off: offs[k]!,
      pitch: e.pitch,
      vel: e.vel,
      passing: false,
    });
  });
  // A finger passes another (the thumb under, a finger over the thumb) when,
  // on its way, another finger of the hand is down between where it was and
  // where it goes. ⚠ Each note's finger and place read once, as its release is.
  const fingers = events.map((e) => fingerOf(e.finger));
  const xs = events.map((e) => place(e.pitch).x);
  for (const f of FINGERS) {
    const list = strikes[f];
    for (let i = 1; i < list.length; i++) {
      const from = place(list[i - 1]!.pitch).x;
      const to = place(list[i]!.pitch).x;
      const lo = Math.min(from, to);
      const hi = Math.max(from, to);
      list[i]!.passing = events.some(
        (e, k) =>
          fingers[k] !== f &&
          xs[k]! > lo &&
          xs[k]! < hi &&
          e.startTick * ms < list[i]!.on &&
          offs[k]! > list[i - 1]!.off,
      );
    }
  }
  const holding = new Holding(events, offs);
  const anchors = plan.anchors.filter((a) => a.hand === hand);
  const x: Step[] = [];
  const z: Step[] = [];
  const roll: Step[] = [];
  const flat: Step[] = [];
  const moves: number[] = [];
  const sign = side === 'right' ? 1 : -1;
  anchors.forEach((anchor: HandAnchor, i) => {
    const startMs = anchor.tick * ms;
    const endTick = i + 1 < anchors.length ? anchors[i + 1]!.tick : Infinity;
    const mine = events.filter((e) => e.startTick >= anchor.tick && e.startTick < endTick);
    const notes = mine.map((e: FingerEvent) => ({
      finger: fingerOf(e.finger),
      pitch: e.pitch,
    }));
    // A span past a five-finger position flattens the hand so it can spread.
    const reach = place(anchor.spanHigh).x - place(anchor.spanLow).x;
    const flatness = Math.min(1, Math.max(0, (reach - SPREAD_FROM) / (SPREAD_TO - SPREAD_FROM)));
    const thumbFallback = place(anchor.thumbPitch).x - lanes.thumb;
    const hx = fitX(notes, lanes, thumbFallback, flatness);
    // Black keys lie further in: the hand comes in with them.
    const depth = mine.length
      ? mine.reduce((s, e) => s + (place(e.pitch).black ? 1 : 0), 0) / mine.length
      : 0;
    const span = anchor.spanHigh - anchor.spanLow;
    const pronation = Math.min(MAX_PRONATION, Math.max(0, (span - 12) * 4 * DEG)) * sign;
    const placed = [hx, WRIST_Z - depth * 0.025, pronation, flatness];
    refine(drive, notes, placed);
    // Arrive ANTICIPATION_MS early, setting off a wrist's settling before;
    // never before the last note of the place before has been struck.
    // The place before the first, in a loop, is the last one, a loop earlier.
    const before = i > 0 ? anchors[i - 1] : loopMs > 0 ? anchors[anchors.length - 1] : null;
    const shift = i > 0 ? 0 : loopMs;
    const lastBefore = before
      ? Math.max(
          ...events
            .filter((e) => e.startTick >= before.tick && (i > 0 ? e.startTick < anchor.tick : true))
            .map((e) => e.startTick * ms - shift),
          before.tick * ms - shift,
        )
      : -Infinity;
    const at =
      before && anchors.length > 1
        ? Math.max(lastBefore, startMs - ANTICIPATION_MS - 260)
        : startMs;
    // ⛔ TASK-373A: the old place's keys still held as the hand sets off (in a loop's first place,
    // the seam's, nothing: its place before is not placed yet), and the new place's first notes.
    const held = i > 0 ? holding.at(anchor.tick, at) : [];
    const firstOn = Math.min(...mine.map((e) => e.startTick * ms));
    const first = mine
      .filter((e) => e.startTick * ms === firstOn)
      .map((e) => ({ finger: fingerOf(e.finger), pitch: e.pitch }));
    // ⚠ Each timeline asked with the set-off step on its end, then put back: never a copy of a
    // whole timeline for every place the search tries.
    const onTime = (w: number) => {
      const pose = [x, z, roll, flat].map((steps, k) => {
        steps.push({ at, value: k === 0 ? w : placed[k]! });
        const value = springAt(steps, firstOn, WRIST_OMEGA);
        steps.pop();
        return value;
      });
      placeRoot(drive, pose, 0, 0);
      return reaches(drive, first, 1);
    };
    const way =
      held.length > 0 && x.length > 0
        ? waypoint(drive, x[x.length - 1]!.value, placed, held, first, onTime)
        : null;
    // ⚠ The springs read their steps in order: never one before the step it follows (a stop's
    // second step, at a held key's release, may be later than the next place's set-off).
    const after = (time: number) => Math.max(time, x[x.length - 1]?.at ?? -Infinity);
    x.push({ at: after(at), value: way ?? placed[0]! });
    // …and on to its place as the last of them is let go.
    if (way !== null) x.push({ at: after(Math.max(...held.map((h) => h.off))), value: placed[0]! });
    z.push({ at, value: placed[1]! });
    roll.push({ at, value: pronation });
    flat.push({ at, value: flatness });
    moves.push(at);
  });
  // The loop: before its first step a hand is coming from where the loop left
  // it, and toward its end it sets off for where the loop starts again.
  if (x.length > 1 && loopMs > 0) {
    for (const steps of [x, z, roll, flat]) {
      const first = steps[0]!;
      const last = steps[steps.length - 1]!;
      steps.unshift({ at: last.at - loopMs, value: last.value });
      steps.push({ at: first.at + loopMs, value: first.value });
    }
    const [firstMove, lastMove] = [moves[0], moves[moves.length - 1]];
    moves.unshift(lastMove! - loopMs);
    moves.push(firstMove! + loopMs);
  }
  // Nothing to play for more than two bars: the hand rests (in a loop, over its end too).
  const rests: { from: number; to: number }[] = [];
  const all = FINGERS.flatMap((f) => strikes[f]).sort((p, q) => p.on - q.on);
  const longest = REST_BEATS * (60_000 / bpm);
  let held = -Infinity;
  for (const strike of all) {
    if (held > -Infinity && strike.on - held > longest) rests.push({ from: held, to: strike.on });
    held = Math.max(held, strike.off);
  }
  if (loopMs > 0 && all.length && all[0]!.on + loopMs - held > longest) {
    rests.push({ from: held, to: all[0]!.on + loopMs }, { from: held - loopMs, to: all[0]!.on });
  }
  return { side, strikes, x, z, roll, flat, moves, rests };
}

/**
 * ⛔⛔ **THE KEYS THE HAND STILL HOLDS AS IT SETS OFF, ASKED AT EACH ANCHOR IN TURN** — the keys of
 * the place it is leaving (TASK-373A), and S1-3 (the M3 review).
 *
 * `at(tick, time)` is the hand's notes struck before `tick` and still held at `time` (ms), by
 * finger, and when each is let go (`offs`, its release as `timeline` read it).
 *
 * ▶ It scanned every note struck before each anchor: O(anchors × notes), a second of a 1,024-bar
 * song. `timeline` asks in order — its anchors sorted by tick, and each set-off never before the
 * place before it was reached (it waits for that place's last note to be struck) — so a note let go
 * by one set-off is let go by every later one, and is dropped for good. ⚠ An ask that goes back
 * (never, from `timeline`) starts again from the first note: the answer is the full scan's either
 * way, the same keys in the same order (the plan's events are sorted by tick, and ties keep it).
 */
class Holding {
  /** The notes by when they are struck — ties in the plan's order — and the next not yet struck. */
  private readonly order: number[];
  private next = 0;
  /** The notes struck so far and not yet let go, in the order struck. */
  private held: number[] = [];
  private asked = { tick: -Infinity, time: -Infinity };

  constructor(
    private readonly events: readonly FingerEvent[],
    private readonly offs: readonly number[],
  ) {
    this.order = events
      .map((_, k) => k)
      .sort((a, b) => events[a]!.startTick - events[b]!.startTick);
  }

  at(tick: number, time: number): (Fingered & { off: number })[] {
    if (tick < this.asked.tick || time < this.asked.time) {
      this.next = 0;
      this.held = [];
    }
    this.asked = { tick, time };
    while (this.next < this.order.length && this.events[this.order[this.next]!]!.startTick < tick)
      this.held.push(this.order[this.next++]!);
    this.held = this.held.filter((k) => this.offs[k]! > time);
    return this.held.map((k) => ({
      finger: fingerOf(this.events[k]!.finger),
      pitch: this.events[k]!.pitch,
      off: this.offs[k]!,
    }));
  }
}

/** How far `line`'s hand is lifted off to rest at `t`: 0 playing, 1 resting, eased between. */
function restAt(line: HandTimeline, t: number): number {
  let rest = 0;
  for (const { from, to } of line.rests) {
    // Back over its keys as its next position arrives.
    const land = to - ANTICIPATION_MS;
    if (t <= from || t >= land) continue;
    const ramp = Math.min(REST_RAMP_MS, (land - from) / 2);
    rest = Math.max(rest, Math.min(smoother((t - from) / ramp), smoother((land - t) / ramp)));
  }
  return rest;
}

/** The song for both hands — both lifting in its drop-outs (`[from, to]` in ticks). */
export function handSong(
  plan: HandPlan,
  bpm: number,
  loopTicks: number,
  drivers: { right: HandDriver; left: HandDriver },
  keys: NoteIndex = songIndex(plan, bpm),
  dropOuts: [number, number][] = [],
): HandSong {
  const ms = msPerTick(bpm);
  const loopMs = loopTicks * ms;
  const song = {
    right: timeline(plan, 'right', bpm, loopMs, drivers.right, keys),
    left: timeline(plan, 'left', bpm, loopMs, drivers.left, keys),
    bpm,
    loopMs,
  };
  for (const [from, to] of dropOuts) {
    for (const line of [song.right, song.left]) line.rests.push({ from: from * ms, to: to * ms });
  }
  return song;
}

/** The hands' places when nothing plays: each in a five-finger position on C. */
export function restSong(drivers: { right: HandDriver; left: HandDriver }): HandSong {
  const rest = (side: Side): HandTimeline => {
    const keys = side === 'right' ? [60, 62, 64, 65, 67] : [55, 53, 52, 50, 48];
    const notes = FINGERS.map((finger, i) => ({ finger, pitch: keys[i]! }));
    const placed = [fitX(notes, drivers[side].lanes, 0), WRIST_Z, 0, 0];
    refine(drivers[side], notes, placed);
    const strikes = Object.fromEntries(FINGERS.map((f) => [f, [] as Strike[]]));
    return {
      side,
      strikes: strikes as Record<Finger, Strike[]>,
      x: [{ at: 0, value: placed[0]! }],
      z: [{ at: 0, value: placed[1]! }],
      roll: [{ at: 0, value: 0 }],
      flat: [{ at: 0, value: 0 }],
      moves: [0],
      rests: [],
    };
  };
  return { right: rest('right'), left: rest('left'), bpm: 100, loopMs: 0 };
}

// --- The per-frame pose --------------------------------------------------------

const smoother = (s: number) => {
  const t = Math.min(1, Math.max(0, s));
  return t * t * t * (t * (t * 6 - 15) + 10);
};

/** How high a finger lifts off its key: louder higher, quicker lower (FR-018 (4)). */
function liftHeight(vel: number, bpm: number): number {
  const tempo = Math.min(1.3, Math.max(0.55, 110 / bpm));
  return (0.004 + 0.008 * (vel / 127)) * tempo;
}

/** How long a finger takes to come down onto a key, and to lift off one (ms). */
function phases(vel: number, bpm: number): { down: number; up: number } {
  const beat = 60_000 / bpm;
  const quick = 1.15 - 0.3 * (vel / 127);
  return {
    down: Math.min(85, Math.max(35, 0.28 * beat)) * quick,
    up: Math.min(90, Math.max(30, 0.25 * beat)),
  };
}

// Scratch for the targets.
const a = new THREE.Vector3();
const b = new THREE.Vector3();

/** Where a finger meets what it strikes, `press` of the way down, into `out` (stage coordinates): a key's `pitch`, or a pad's. */
type Contact = (pitch: number, press: number, out: THREE.Vector3) => THREE.Vector3;

/**
 * Where finger `f`'s pad should be at `t` (ms on the song's clock), into
 * `out` (stage coordinates); and whether it is on its key. `relaxed` is
 * where it rests when it has nothing to play (stage coordinates).
 *
 * ⛔ **A finger that has left its key travels with the hand** (Handscore's
 * TASK-386, carried by Wavelyne's TASK-373: *"when you are going to the left
 * or right across piano keys … it should look more natural"*): `drift(since)`
 * is how far across the hand has moved since `since` (m), and the place above
 * the key the finger left moves by it — so a lifted finger is carried along
 * the keys by its hand, as a pianist's is, never left reaching back for a key
 * it has finished with (bent sideways to its limit, through its neighbour —
 * the right hand's ring and little in the crossing). ⚠ Zero at the moment it
 * leaves, so its path is unbroken; the key it goes to stays where it is.
 */
export function fingerTarget(
  strikes: readonly Strike[],
  t: number,
  bpm: number,
  loopMs: number,
  relaxed: THREE.Vector3,
  thumb: boolean,
  out: THREE.Vector3,
  contact: Contact,
  drift?: (since: number) => number,
): boolean {
  if (strikes.length === 0) {
    out.copy(relaxed);
    return false;
  }
  // The last strike begun by `t`, and the next — across the loop's seam.
  const lo = lastAtOrBefore(strikes, t, (strike) => strike.on);
  let prev: Strike | null = lo < 0 ? null : strikes[lo]!;
  const nextIndex = lo + 1;
  let next: Strike | null = strikes[nextIndex] ?? null;
  let prevOn = prev?.on ?? -Infinity;
  let prevOff = prev?.off ?? -Infinity;
  let nextOn = next?.on ?? Infinity;
  if (loopMs > 0) {
    if (!prev) {
      prev = strikes[strikes.length - 1]!;
      prevOn = prev.on - loopMs;
      prevOff = prev.off - loopMs;
    }
    if (!next) {
      next = strikes[0]!;
      nextOn = next.on + loopMs;
    }
  }
  // On its key: following it down by the key's own motion.
  if (prev && t >= prevOn && t < prevOff) {
    const press = pressAt({ start: prevOn, end: prevOff, velocity: prev.vel }, t);
    contact(prev.pitch, press, out);
    return true;
  }
  const beat = 60_000 / bpm;
  const upMs = prev ? phases(prev.vel, bpm).up : 0;
  const downMs = next ? phases(next.vel, bpm).down : 0;
  const gap = nextOn - prevOff;
  const scale =
    Number.isFinite(gap) && gap < upMs + downMs ? Math.max(0, gap) / (upMs + downMs) : 1;
  const up = upMs * scale;
  const down = downMs * scale;
  // Idle for more than a beat: the finger rests between its notes.
  const idle = !Number.isFinite(gap) || gap > beat + up + down;
  // Coming down onto the next key: on its top exactly at the note-on, from
  // its lift above it.
  if (next && t >= nextOn - down) {
    const s = smoother((t - (nextOn - down)) / Math.max(1e-6, down));
    contact(next.pitch, 0, out);
    out.y += liftHeight(next.vel, bpm) * (1 - s);
    return false;
  }
  // Lifting off the key just let go, to above it.
  if (prev && t < prevOff + up) {
    const s = smoother((t - prevOff) / Math.max(1e-6, up));
    const press = pressAt({ start: prevOn, end: prevOff, velocity: prev.vel }, t);
    above(contact, prev, bpm, a);
    contact(prev.pitch, press, out);
    out.lerp(a, s);
    return false;
  }
  // Above the key it left — carried with the hand since it left — and above the key it goes to:
  // ⛔ each asked for only where it is used (TASK-384) — a contact is a solve of the finger.
  const leaving = prev ? prevOff + up : -Infinity;
  const arriving = next ? nextOn - down : Infinity;
  if (idle) {
    // Rest, eased in after the lift and out before the descent — from the key it is nearer.
    const settle = Math.min(beat * 0.5, 250);
    const into = prev ? smoother((t - leaving) / settle) : 1;
    const outOf = next ? smoother((arriving - t) / settle) : 1;
    const rest = Math.min(into, outOf);
    if (prev && t - leaving < arriving - t) {
      aboveLeft(contact, prev, bpm, leaving, drift);
      out.copy(a).lerp(relaxed, rest);
    } else if (next) {
      above(contact, next, bpm, b);
      out.copy(b).lerp(relaxed, rest);
    } else out.copy(relaxed);
    return false;
  }
  // Travelling from one key to the next, in an arc. (Only ever between two: with either missing,
  // the gap is endless and the finger rests.)
  if (prev) aboveLeft(contact, prev, bpm, leaving, drift);
  if (next) above(contact, next, bpm, b);
  const s = smoother((t - leaving) / Math.max(1e-6, arriving - leaving));
  out.copy(a).lerp(b, s);
  const arch = Math.sin(Math.PI * s);
  if (next?.passing && thumb) {
    // The thumb tucks under the hand: low, and toward the player.
    out.y += 0.002 * arch;
    out.z += 0.016 * arch;
  } else {
    // Moving across more than half a key, it lifts over the black keys between.
    const across = Math.abs(b.x - a.x) > 0.012;
    const clear = across ? BLACK_RISE + 0.003 - Math.min(a.y, b.y) + KEYTOP_HEIGHT : 0;
    out.y += Math.max(next?.passing ? 0.016 : 0.004, clear) * arch;
  }
  return false;
}

/** Into `out`: above `strike`'s key, as high as the finger lifts for it. */
function above(contact: Contact, strike: Strike, bpm: number, out: THREE.Vector3): void {
  contact(strike.pitch, 0, out);
  out.y += liftHeight(strike.vel, bpm);
}

/** Into `a`: above the key `strike` left at `leaving`, carried with the hand since (`drift`). */
function aboveLeft(
  contact: Contact,
  strike: Strike,
  bpm: number,
  leaving: number,
  drift: ((since: number) => number) | undefined,
): void {
  above(contact, strike, bpm, a);
  if (drift) a.x += drift(leaving);
}

// --- Driving the rig -------------------------------------------------------------

/**
 * The rest curl a finger hangs in when it has nothing to play (PRD § 9: about
 * 30° at the knuckle — the model is bound at 12° — and 45° at the middle
 * joint), and the thumb's: a little bent.
 */
const REST_CURL: [Angles, Angles] = [
  { abduction: 0, base: 18 * DEG, middle: 45 * DEG },
  { abduction: 0, base: 0, middle: 16 * DEG },
];

/**
 * ⛔ The hand open on a wide reach (owner instruction 145, TASK-385: *"the hand has the ring
 * finger bent up and too close to the middle finger instead of having the hand spread out"*): a
 * finger with nothing to play goes from the rest curl toward this shallow one as the hand
 * flattens for the span — and across, to its place among the fingers that play (`poseHand`).
 * The thumb keeps its own rest.
 */
const OPEN_CURL: Angles = { abduction: 0, base: 8 * DEG, middle: 20 * DEG };

/** One finger's solve, made once per rig. */
interface FingerSolve {
  chain: Chain;
  parent: THREE.Object3D;
  angles: Angles;
  rotations: [THREE.Quaternion, THREE.Quaternion, THREE.Quaternion];
  /** Where the finger rests, in the hand's own frame. */
  relaxed: THREE.Vector3;
  /** Where it rests in a hand open on a wide reach (`OPEN_CURL`), in the hand's own frame. */
  open: THREE.Vector3;
  /** Where it meets a key from where the hand is now: the centre, or the nearest of the key it can reach. */
  contact: Contact;
  /**
   * ⛔ Its last solve (TASK-384): the target in its chain's frame (0–2), the angles found (3–5),
   * the miss (6) and the pad in the chain's frame (7–9) — under `solvedUnder`'s limits, `null`
   * before the first (`solveFor`).
   */
  solved: Float64Array;
  solvedUnder: Limits | null;
}

export interface HandDriver {
  rig: HandRig;
  fingers: Record<Finger, FingerSolve>;
  lanes: Lanes;
  /** The armature's rest rotation (the hand's frame as the model has it). */
  rest: THREE.Quaternion;
}

/** Each finger's chain, its parent, and its rest — once per rig. */
export function driver(rig: HandRig): HandDriver {
  rig.root.updateMatrixWorld(true);
  const inverse = new THREE.Matrix4().copy(rig.root.matrixWorld).invert();
  const fingers = {} as Record<Finger, FingerSolve>;
  // eslint-disable-next-line prefer-const -- read by the fingers' contacts, set below
  let drive: HandDriver;
  const mirror = rig.side === 'right' ? 1 : -1;
  const lanes = Object.fromEntries(FINGERS.map((f) => [f, PLAYING_LANES[f] * mirror])) as Lanes;
  for (const finger of FINGERS) {
    const f = rig.fingers[finger];
    const [b1, b2, b3] = f.bones;
    const chain: Chain = {
      positions: [b1.position.clone(), b2.position.clone(), b3.position.clone()],
      rest: [f.rest[0].clone(), f.rest[1].clone(), f.rest[2].clone()],
      pad: f.pad.clone(),
      restBend: [bendOf(f.rest[1]), bendOf(f.rest[2])],
      limits:
        finger === 'thumb' ? THUMB_LIMITS : finger === 'little' ? LITTLE_LIMITS : FINGER_LIMITS,
    };
    // Resting: the finger in the rest curl (PRD § 9), where its pad then is in
    // the hand's own frame — beside its neighbours, never stuck out straight.
    const relaxed = padAt(chain, REST_CURL[finger === 'thumb' ? 1 : 0], new THREE.Vector3())
      .applyMatrix4(b1.parent!.matrixWorld)
      .applyMatrix4(inverse);
    const open =
      finger === 'thumb'
        ? relaxed.clone()
        : padAt(chain, OPEN_CURL, new THREE.Vector3())
            .applyMatrix4(b1.parent!.matrixWorld)
            .applyMatrix4(inverse);
    fingers[finger] = {
      chain,
      parent: b1.parent!,
      angles: { abduction: 0, base: 0, middle: 0 },
      rotations: [new THREE.Quaternion(), new THREE.Quaternion(), new THREE.Quaternion()],
      relaxed,
      open,
      contact: (pitch, press, out) => reachableContact(drive, finger, pitch, press, out),
      solved: new Float64Array(10),
      solvedUnder: null,
    };
  }
  drive = { rig, fingers, lanes, rest: rig.root.quaternion.clone() };
  return drive;
}

// Scratch for placing and solving.
const pitchQ = new THREE.Quaternion();
const rollQ = new THREE.Quaternion();
const XA = new THREE.Vector3(1, 0, 0);
const ZA = new THREE.Vector3(0, 0, -1);
const target = new THREE.Vector3();
const padWorld = new THREE.Vector3();
const landed = new THREE.Vector3();
const relaxedWorld = new THREE.Vector3();
/** Each finger's goal this frame, and whether it is on its key — before any is reached. */
const targets = FINGERS.map(() => new THREE.Vector3());
const downs = FINGERS.map(() => false);
/** Whether each finger has nothing to do this frame (its goal its resting place). */
const resting = FINGERS.map(() => false);
/** Each finger's resting place this frame (world). */
const rests = FINGERS.map(() => new THREE.Vector3());
/** How far over a neighbour each finger has gone this frame: 0 beside it, 1 all the way over. */
const overs = FINGERS.map(() => 0);
/** Each finger's middle joint, end joint and pad once reached (world): where it could pass through a neighbour. */
const joints = FINGERS.map((): [THREE.Vector3, THREE.Vector3, THREE.Vector3] => [
  new THREE.Vector3(),
  new THREE.Vector3(),
  new THREE.Vector3(),
]);

/** Finger `i`'s joints, as its bones now are, into `joints[i]`. */
function jointsOf(drive: HandDriver, i: number): THREE.Vector3[] {
  const { bones, pad } = drive.rig.fingers[FINGERS[i]!];
  const [middle, end, tip] = joints[i]!;
  bones[1].getWorldPosition(middle);
  bones[2].getWorldPosition(end);
  return [middle, end, tip.copy(pad).applyMatrix4(bones[2].matrixWorld)];
}
/** Across the hand, from the thumb's side to the little finger's (world). */
const lateral = new THREE.Vector3();

/**
 * ⛔ A finger's breadth (m): the nearest two neighbours come across the hand, joint by joint.
 * Side by side at rest they are 16–20 mm apart; nearer, one passes through the other (TASK-387).
 */
const BREADTH = 0.016;
/** How much higher a finger giving way to its neighbour goes: over it, never through it. */
const GIVE_LIFT = 0.014;
/** How far short of a finger's breadth the room beside a squeezed finger falls before it goes all the way over. */
const SQUEEZED = 0.008;
/** The neighbours a finger could pass through, by place in `FINGERS` (the thumb passes under). */
const NEIGHBOURS: readonly [number, number][] = [
  [1, 2],
  [2, 3],
  [3, 4],
];
const local = new THREE.Vector3();
const inv = new THREE.Matrix4();

/**
 * Set `drive`'s hand down at `at` ([x, z, roll, flatness]), lifted `lift` and
 * moved `inward` (crossing over the other hand): square to the keys — a
 * pianist bends at the wrist so the fingers meet the keys straight on —
 * pitched up to the knuckles, flatter for a wide span.
 */
function placeRoot(drive: HandDriver, at: readonly number[], lift: number, inward: number): void {
  const { rig } = drive;
  const flatness = at[3]!;
  pitchQ.setFromAxisAngle(XA, HAND_PITCH + (FLAT_PITCH - HAND_PITCH) * flatness);
  rollQ.setFromAxisAngle(ZA, at[2]!);
  rig.root.position.set(
    at[0]!,
    KEYTOP_HEIGHT + WRIST_LIFT + (FLAT_LIFT - WRIST_LIFT) * flatness + lift,
    at[1]! - inward - FLAT_IN * flatness,
  );
  rig.root.quaternion.copy(pitchQ).multiply(rollQ).multiply(drive.rest);
  rig.root.updateMatrixWorld(true);
}

/**
 * Bend `finger` of the placed hand toward `goal` (stage coordinates) without
 * moving its bones; where its pad would be, into `pad`; how far it would miss.
 */
function solveFor(
  drive: HandDriver,
  finger: Finger,
  goal: THREE.Vector3,
  pad: THREE.Vector3,
): number {
  const solve = drive.fingers[finger];
  const { chain, angles, solved } = solve;
  inv.copy(solve.parent.matrixWorld).invert();
  local.copy(goal).applyMatrix4(inv);
  // ⛔ The target this finger was just solved for — a finger on its key is asked where the key
  // is, then sent there — answers what it answered (TASK-384): a solve is a pure function of the
  // chain, its limits and the target (`ik.ts`), so it is not worked out again.
  if (
    solve.solvedUnder === chain.limits &&
    Object.is(local.x, solved[0]) &&
    Object.is(local.y, solved[1]) &&
    Object.is(local.z, solved[2])
  ) {
    angles.abduction = solved[3]!;
    angles.base = solved[4]!;
    angles.middle = solved[5]!;
    pad.set(solved[7]!, solved[8]!, solved[9]).applyMatrix4(solve.parent.matrixWorld);
    return solved[6]!;
  }
  // The solve answers its pad too: the chain is not worked out again for it.
  const miss = solveChain(chain, local, angles, pad);
  solved[0] = local.x;
  solved[1] = local.y;
  solved[2] = local.z;
  solved[3] = angles.abduction;
  solved[4] = angles.base;
  solved[5] = angles.middle;
  solved[6] = miss;
  solved[7] = pad.x;
  solved[8] = pad.y;
  solved[9] = pad.z;
  solve.solvedUnder = chain.limits;
  pad.applyMatrix4(solve.parent.matrixWorld);
  return miss;
}

/** The part of a key a finger may land on: either side of its centre, and from front to back. */
const LANDING = {
  white: { half: 0.008, front: -0.012, back: -0.05 },
  black: { half: 0.0035, front: 0.008, back: 0.04 },
};

/**
 * Where `finger` meets key `pitch` from where the hand is now, into `out`:
 * the key's own contact point, or — when the finger cannot reach it, as on a
 * wide stretch — the nearest point of the key's top it can reach (a pianist
 * plays nearer a key's side or its front then), the key `press` down there.
 */
function reachableContact(
  drive: HandDriver,
  finger: Finger,
  pitch: number,
  press: number,
  out: THREE.Vector3,
): THREE.Vector3 {
  contactPoint(pitch, press, out, finger === 'thumb');
  if (solveFor(drive, finger, out, landed) < 0.0005) return out;
  const key = place(pitch);
  const area = key.black ? LANDING.black : LANDING.white;
  const front = key.black ? BLACK_FRONT_Z - area.front : area.front;
  const back = key.black ? BLACK_FRONT_Z - area.back : area.back;
  const x = Math.min(key.x + area.half, Math.max(key.x - area.half, landed.x));
  const z = Math.min(front, Math.max(back, landed.z));
  const top = KEYTOP_HEIGHT + (key.black ? BLACK_RISE : 0);
  return out.set(x, top - press * KEY_DIP * ((PIVOT_DEPTH + z) / PIVOT_DEPTH), z);
}

/** How far above any key a free finger's pad keeps. */
const KEY_CLEARANCE = 0.0015;

/** Where a finger with nothing to play lies when it is drawn off a black key: just in front of them. */
const REST_FRONT_Z = BLACK_FRONT_Z + 0.005;

/**
 * The top of the key under (x, z) at rest — the highest, where a black key
 * stands over the whites — or −∞ in front of or past the keyboard.
 */
export function keyTopAt(x: number, z: number): number {
  if (z > 0 || z < -WHITE_LENGTH || Math.abs(x) > KEYBOARD_WIDTH / 2) return -Infinity;
  let top = KEYTOP_HEIGHT;
  if (z <= BLACK_FRONT_Z && z >= BLACK_FRONT_Z - BLACK_LENGTH) {
    // The black keys either side of the white key under x.
    const centre = WHITE_PITCHES[Math.floor((x + KEYBOARD_WIDTH / 2) / WHITE_PITCH)]!;
    for (let pitch = centre - 1; pitch <= centre + 1; pitch++) {
      if (pitch < LOWEST || pitch > HIGHEST || !isBlack(pitch)) continue;
      if (Math.abs(x - place(pitch).x) <= BLACK_WIDTH / 2) top = KEYTOP_HEIGHT + BLACK_RISE;
    }
  }
  return top;
}

/** Bend `finger` of the placed hand toward `goal` (stage coordinates); its pad, after, into `pad`. */
export function reach(
  drive: HandDriver,
  finger: Finger,
  goal: THREE.Vector3,
  pad: THREE.Vector3,
): void {
  const solve = drive.fingers[finger];
  solveFor(drive, finger, goal, pad);
  rotationsFor(solve.chain, solve.angles, solve.rotations);
  const bones = drive.rig.fingers[finger].bones;
  for (let i = 0; i < 3; i++) bones[i]!.quaternion.copy(solve.rotations[i]!);
  bones[0].updateMatrixWorld(true);
  pad.copy(solve.chain.pad).applyMatrix4(bones[2].matrixWorld);
}

/**
 * The finger bones' turns that close `drive`'s hand, at rest, on `targets` (each finger's pad's
 * goal in the hand's own frame): a hand holding a stick or a pick.
 */
export function closeOn(
  drive: HandDriver,
  targets: Readonly<Record<Finger, THREE.Vector3>>,
): Record<Finger, THREE.Quaternion[]> {
  const { rig } = drive;
  rig.root.position.set(0, 0, 0);
  rig.root.quaternion.copy(drive.rest);
  rig.root.updateMatrixWorld(true);
  const pad = new THREE.Vector3();
  const out = {} as Record<Finger, THREE.Quaternion[]>;
  for (const finger of FINGERS) {
    const goal = targets[finger].clone().applyMatrix4(rig.root.matrixWorld);
    reach(drive, finger, goal, pad);
    out[finger] = rig.fingers[finger].bones.map((b) => b.quaternion.clone());
  }
  return out;
}

const held = new THREE.Matrix4();
const heldScale = new THREE.Vector3();

/**
 * `drive`'s hand holding a tool at `toolWorld` (a stick, a pick), the tool `hold` in the hand's
 * frame: placing one places the other, the fingers closed on it by `grip` ([`closeOn`]).
 */
export function holdTool(
  drive: HandDriver,
  toolWorld: THREE.Matrix4,
  hold: THREE.Matrix4,
  grip: Readonly<Record<Finger, THREE.Quaternion[]>>,
): void {
  const { rig } = drive;
  held.multiplyMatrices(toolWorld, hold);
  held.decompose(rig.root.position, rig.root.quaternion, heldScale);
  rig.root.quaternion.multiply(drive.rest);
  for (const finger of FINGERS) {
    const bones = rig.fingers[finger].bones;
    for (let k = 0; k < 3; k++) bones[k]!.quaternion.copy(grip[finger][k]!);
  }
  rig.root.updateMatrixWorld(true);
}

/** Where each hand's wrist is at `t`, before any crossing — into `out` ([x, z, roll, flat]). */
function placeAt(line: HandTimeline, t: number, out: number[]): void {
  out[0] = springAt(line.x, t, WRIST_OMEGA);
  out[1] = springAt(line.z, t, WRIST_OMEGA);
  out[2] = springAt(line.roll, t, WRIST_OMEGA);
  out[3] = springAt(line.flat, t, WRIST_OMEGA);
}

/** When `line`'s hand last set off for a new place, by `t`. */
function lastMove(line: HandTimeline, t: number): number {
  let latest = -Infinity;
  for (const m of line.moves) if (m <= t && m > latest) latest = m;
  return latest;
}

const right = [0, 0, 0, 0];
const left = [0, 0, 0, 0];

/** What the pose solver reports of a frame (for the tests and the learner aids). */
export interface FrameReport {
  /** Each finger's pad on its key now. */
  down: Record<Side, Record<Finger, boolean>>;
  /** How high each hand was lifted to cross the other (m). */
  lift: Record<Side, number>;
  /** How far each hand is lifted off to rest: 0 playing, 1 resting (FR-117). */
  rest: Record<Side, number>;
  /** Each fingertip's place across the keys (stage x, m): how the hand spreads (TASK-385). */
  tips: Record<Side, Record<Finger, number>>;
}

/** A report allocated once and reused. */
export function emptyReport(): FrameReport {
  const fingers = () =>
    Object.fromEntries(FINGERS.map((f) => [f, false])) as Record<Finger, boolean>;
  const across = () => Object.fromEntries(FINGERS.map((f) => [f, 0])) as Record<Finger, number>;
  return {
    down: { right: fingers(), left: fingers() },
    lift: { right: 0, left: 0 },
    rest: { right: 0, left: 0 },
    tips: { right: across(), left: across() },
  };
}

/**
 * Pose both hands for moment `t` (ms on the song's clock) of `song`. `report`
 * (optional) is filled with what the frame did.
 */
export function poseHands(
  song: HandSong,
  t: number,
  drivers: { right: HandDriver; left: HandDriver },
  report?: FrameReport,
): void {
  placeAt(song.right, t, right);
  placeAt(song.left, t, left);
  // ⛔⛔ TASK-437K (the owner, 2026-11-04: *"it should never cross the hands if at all possible"*):
  // a hand at rest sits on its own side of the other — drawn there as it lifts, eased by its rest
  // — never left across it where its last position happened to be.
  const restRight = restAt(song.right, t);
  const restLeft = restAt(song.left, t);
  // ⛔ C3 (488.2): and never past the keyboard — at most where it would play the last key.
  const besideRight = Math.min(left[0]! + REST_BESIDE, REST_HIGHEST);
  right[0] = right[0]! + Math.max(0, besideRight - right[0]!) * restRight;
  const besideLeft = Math.max(right[0] - REST_BESIDE, REST_LOWEST);
  left[0] = left[0]! - Math.max(0, left[0]! - besideLeft) * restLeft;
  // Crossing (owner instruction 49): the hand that moved last goes over.
  const gap = right[0] - left[0];
  const crossing = Math.min(1, Math.max(0, (CROSS_GAP - gap) / 0.03));
  const eased = crossing * crossing * (3 - 2 * crossing);
  const rightOver = lastMove(song.right, t) >= lastMove(song.left, t);
  for (const side of ['right', 'left'] as const) {
    const place3 = side === 'right' ? right : left;
    const over = side === 'right' ? rightOver : !rightOver;
    const lift = over ? CROSS_LIFT * eased : 0;
    const rest = side === 'right' ? restRight : restLeft;
    if (report) {
      report.lift[side] = lift;
      report.rest[side] = rest;
    }
    // Resting: up off the keys and back toward the player.
    poseHand(
      drivers[side],
      song[side],
      song,
      t,
      place3,
      lift + REST_LIFT * rest,
      (over ? CROSS_IN * eased : 0) - REST_BACK * rest,
      report,
    );
  }
}

/**
 * ⛔ A finger in the air never sinks into a key: where its pad (`padWorld`, just reached) would,
 * it lifts straight up there instead.
 *
 * ⛔ A finger at rest (`rest`, its resting place, moved with it) never stands on a black key (the
 * owner, 2026-10-31: *"the right hand just sitting there with it's index and ring finger sticking
 * up"*): its rest curl reaches past the black keys' front, and lifted straight up onto one it stood
 * straightened, 10 mm over its neighbours. It is drawn back onto the white key in front instead.
 */
function clear(drive: HandDriver, finger: Finger, rest: THREE.Vector3 | null = null): void {
  const top = keyTopAt(padWorld.x, padWorld.z) + KEY_CLEARANCE;
  if (padWorld.y >= top) return;
  if (rest && top > KEYTOP_HEIGHT + KEY_CLEARANCE) {
    target.set(padWorld.x, KEYTOP_HEIGHT + KEY_CLEARANCE + 0.0005, REST_FRONT_Z);
    rest.copy(target);
  } else target.set(padWorld.x, top + 0.0005, padWorld.z);
  reach(drive, finger, target, padWorld);
}

function poseHand(
  drive: HandDriver,
  line: HandTimeline,
  song: HandSong,
  t: number,
  at: number[],
  lift: number,
  inward: number,
  report?: FrameReport,
): void {
  const { rig } = drive;
  placeRoot(drive, at, lift, inward);
  const flatness = at[3]!;
  // ⛔ How far across the hand has come since `since` (TASK-386): a lifted finger rides with it.
  const handX = at[0]!;
  const drift = (since: number) => handX - springAt(line.x, since, WRIST_OMEGA);
  FINGERS.forEach((finger, i) => {
    const solve = drive.fingers[finger];
    // At rest curled; open as the hand flattens for a wide reach.
    relaxedWorld.copy(solve.relaxed).lerp(solve.open, flatness).applyMatrix4(rig.root.matrixWorld);
    downs[i] = fingerTarget(
      line.strikes[finger],
      t,
      song.bpm,
      song.loopMs,
      relaxedWorld,
      finger === 'thumb',
      targets[i]!,
      solve.contact,
      drift,
    );
    resting[i] = !downs[i] && targets[i]!.distanceToSquared(relaxedWorld) < 1e-8;
    rests[i]!.copy(relaxedWorld);
  });
  // The hand's own across, thumb to little finger: its frame's x, turned as the lanes run.
  const order = Math.sign(drive.lanes.little - drive.lanes.index);
  lateral.setFromMatrixColumn(rig.root.matrixWorld, 0).normalize().multiplyScalar(order);
  // ⛔ A hand open on a wide reach spreads out (TASK-385): a finger with nothing to play goes to
  // its place among the playing fingers either side of it, in their order — never left tucked
  // against a neighbour while the span opens the hand.
  if (flatness > 0)
    for (let i = 1; i < FINGERS.length - 1; i++) {
      if (downs[i]) continue;
      const below = downs.lastIndexOf(true, i - 1);
      const above = downs.indexOf(true, i + 1);
      if (below < 0 || above < 0) continue;
      // Mid-crossing the playing fingers are out of their order across the hand: no place
      // between them (TASK-387).
      if (targets[above]!.clone().sub(targets[below]!).dot(lateral) <= 0) continue;
      const x = THREE.MathUtils.lerp(
        targets[below]!.x,
        targets[above]!.x,
        (i - below) / (above - below),
      );
      targets[i]!.x += (x - targets[i]!.x) * flatness;
    }
  FINGERS.forEach((finger, i) => {
    const down = downs[i]!;
    target.copy(targets[i]!);
    if (report) report.down[line.side][finger] = down;
    reach(drive, finger, target, padWorld);
    if (!down) clear(drive, finger, resting[i] ? rests[i]! : null);
    jointsOf(drive, i);
  });
  // ⛔ Never through a neighbour (owner instruction 146, TASK-387): where two neighbours come
  // nearer than a finger's breadth across the hand, joint by joint — a lifted index left where it
  // rests as the middle finger crosses over the thumb — the one with less to do gives way: its
  // pad across to its own side of the other's nearest joint, a little higher, reached again, and
  // looked at again. Two fingers on their keys stay.
  const across = (p: THREE.Vector3) => p.dot(lateral);
  const free = (i: number) => (resting[i] ? 2 : downs[i] ? 0 : 1);
  overs.fill(0);
  for (let pass = 0; pass < 3; pass++)
    for (const [a, b] of NEIGHBOURS) {
      const [ja, jb] = [joints[a], joints[b]];
      const gap = Math.min(...ja!.map((p, k) => across(jb![k]!) - across(p)));
      if (gap >= BREADTH || (free(a) === 0 && free(b) === 0)) continue;
      const giver = free(a) > free(b) ? a : b;
      const other = joints[giver === a ? b : a]!;
      const to =
        giver === a
          ? Math.min(...other.map(across)) - BREADTH
          : Math.max(...other.map(across)) + BREADTH;
      // In its own resting curl, beside the other and over it: never a curl tangled up with its
      // neighbour's. ⛔ Over it only as far as there is no room beside it (the owner, 2026-10-31:
      // an idle index stood 14 mm up beside the middle finger playing a chord, and the ring jumped
      // up on every eighth). A finger merely near its neighbour moves aside at its own height; one
      // still too near after that is squeezed between two, and goes over by how far short the room
      // falls; one across onto the other's side goes all the way over.
      const rest = rests[giver]!;
      // Once over a neighbour this frame, it stays over while it moves aside from the other.
      const over = (overs[giver] = Math.max(
        overs[giver]!,
        gap < 0 ? 1 : pass > 0 ? Math.min(1, (BREADTH - gap) / SQUEEZED) : 0,
      ));
      target
        .copy(rest)
        .addScaledVector(lateral, to - across(rest))
        .setY(rest.y + (Math.max(rest.y, other[2].y) + GIVE_LIFT - rest.y) * over);
      reach(drive, FINGERS[giver]!, target, padWorld);
      clear(drive, FINGERS[giver]!);
      jointsOf(drive, giver);
    }
  if (report) FINGERS.forEach((finger, i) => (report.tips[line.side][finger] = joints[i]![2].x));
  rig.root.updateMatrixWorld(true);
}

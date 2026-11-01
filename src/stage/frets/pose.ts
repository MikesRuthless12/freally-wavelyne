/**
 * The fretting hand (PRD FR-060, FR-067, FR-068; roadmap TASK-079, TASK-081): where the left
 * hand and each of its fingers are at a moment of a guitar's song — a pure function of the
 * moment, as at the keyboard.
 *
 * - **Each fingertip lands just behind its wire** — a third of the way back from it, 8 mm at
 *   most — on its string, pressing the string onto the crown at the height the fret wire's
 *   profile sets (`fretContact`), 60–120 ms before its note (`song.ts`), and stays there while
 *   the note holds. A barre lays the index across its strings, its tip on the lowest.
 * - **A hammer-on drops onto its string from 12 mm**, accelerating, landing on its note's onset;
 *   **a pull-off flicks its string** 5 mm toward the treble as it lets go; **a slide keeps its
 *   fingertip down** and carries it along the string across each wire on its step's frame — and
 *   **an 808 glide** carries it on after its onset, the hand riding along with it.
 * - **A ghost note's finger lies on its string without pressing it** (a bass's dead note).
 * - **A fretless neck** (the upright) is stopped by the fingertip on the board at the note's
 *   12-TET place itself — no wire to stand behind.
 * - **The hand sits in its position**: placed once per position, when the song is set, so its
 *   fingers reach their notes (`refine`), and follows its positions on critically damped
 *   springs that arrive before the first finger lands. A bass's hand sits for 1-2-4 low on the
 *   neck, the upright's everywhere (`positionOf`).
 * - **The thumb** rests behind the neck on the steel-string, the classical, the basses and the
 *   upright, over the top on the electric and the rock guitar — with its own limits
 *   (`FRET_THUMB_LIMITS`), never the piano's.
 *
 * Frames: the neck's (`layout.ts`, mm) for the targets; the hand is placed in the stage by the
 * neck's world matrix. ⛔ The hand ends at the wrist (owner instruction 120).
 */

import * as THREE from 'three';

import { type Limits } from '../hands/ik';
import { driver, reach, type HandDriver } from '../hands/pose';
import { FINGERS, type Finger, type HandRig } from '../hands/rig';
import { arrivingOmega, pushStep, springAt, type Step } from '../hands/springs';
import { lastAtOrBefore } from '../noteIndex';
import {
  MM,
  NECKS,
  boardHeight,
  crownMm,
  fretX,
  isBass,
  stringLift,
  stringPoint,
  stringZ,
  type FretProfile,
  type Neck,
  type NeckId,
} from './layout';
import { PRESS_SINK } from './strings';
import {
  inLoop,
  oneTwoFour,
  positionOf as indexFret,
  pressX,
  tipX,
  type GuitarSong,
  type Hold,
} from './song';

const DEG = Math.PI / 180;

/**
 * The fretting thumb's limits: it wraps behind the neck or over its top, so its base turns
 * further than at the keys. ⛔ The piano's `THUMB_LIMITS` are never loosened for it.
 */
export const FRET_THUMB_LIMITS: Limits = {
  abduction: 70 * DEG,
  base: { min: -30 * DEG, max: 60 * DEG },
  middle: { min: 6 * DEG, max: 70 * DEG },
  coupling: 0.85,
};

/** A driver for a hand at a guitar: the keyboard's, the thumb with its own limits. */
export function fretDriver(rig: HandRig): HandDriver {
  const drive = driver(rig);
  drive.fingers.thumb.chain.limits = FRET_THUMB_LIMITS;
  return drive;
}

/** The fingers by the plan's numbers (1 index … 4 little; 5 the thumb over the neck). */
export const FRET_FINGERS: Record<number, Finger> = {
  1: 'index',
  2: 'middle',
  3: 'ring',
  4: 'little',
  5: 'thumb',
};

/** A hammer-on falls from this high (mm) over this long (ms); a pull-off flicks this far, this fast. */
export const HAMMER = { heightMm: 12, ms: 55 } as const;
export const PULL = { mm: 5, ms: 40 } as const;
/** A free finger hovers this high over the strings (mm), lifts and comes down this fast (ms). */
const HOVER_MM = 7;
const LIFT_MS = 45;
const DOWN_MS = 45;
/** A finger with nothing to play for this long (ms) relaxes over its place. */
const IDLE_MS = 700;
/** The wrist's spring (rad/s), and how long before a position's first landing it sets off (ms). */
export const WRIST_OMEGA = 18;
const HAND_LEAD_MS = 320;

/**
 * The hand's frame in the neck's: palm toward the board, fingers across it toward the bass
 * side, the thumb's side toward the headstock — turned about the neck so the wrist hangs below
 * and behind it. (The hand's x → the neck's −x, its y → +y, its z → −z; then `TURN` about x.)
 */
const TURN = -20 * DEG;
const HAND_IN_NECK = new THREE.Matrix4()
  .makeRotationX(TURN)
  .multiply(
    new THREE.Matrix4().makeBasis(
      new THREE.Vector3(-1, 0, 0),
      new THREE.Vector3(0, 1, 0),
      new THREE.Vector3(0, 0, -1),
    ),
  );
const HAND_Q = new THREE.Quaternion().setFromRotationMatrix(HAND_IN_NECK);
/** The knuckles' middle in the hand's own frame (between the middle and ring knuckles, m). */
const KNUCKLES = new THREE.Vector3(0, 0.002, -0.097);
/** Where the knuckles sit off the board (mm): above its face, beyond its treble edge. */
const KNUCKLE_UP = 20;
const KNUCKLE_OUT = 12;

/**
 * Where a fingertip presses string `s` at `x` (mm along it), into `out` (the neck's frame,
 * metres): on the string's top, the string pushed onto `profile`'s crown — a little below it,
 * `PRESS_SINK` of its height — at `lift` (mm) above it.
 */
export function fretContact(
  neck: Neck,
  s: number,
  x: number,
  profile: FretProfile | null,
  out: THREE.Vector3,
  lift = 0,
): THREE.Vector3 {
  const z = stringZ(neck, s, x);
  const crown = crownMm(neck, profile);
  const y = boardHeight(neck, z) + crown * (1 - PRESS_SINK) + neck.gaugesMm[s]!;
  return out.set(x * MM, (y + lift) * MM, z * MM);
}

/** The top of string `s` at rest at `x` (mm, the neck's frame; with `profile`'s wire). */
function restTop(neck: Neck, s: number, x: number, profile: FretProfile | null): number {
  const lift = stringLift(neck, profile);
  return stringPoint(neck, s, x)[1] + neck.gaugesMm[s]! / 2 + lift;
}

/** The hand's place: the knuckles' middle (mm, the neck's frame). */
type Place = [x: number, y: number, z: number];

/** The fretting hand's part of a song: its places, stepped, and each finger's holds. */
export interface FretLine {
  id: NeckId;
  neck: Neck;
  x: Step[];
  y: Step[];
  z: Step[];
  holds: Record<Finger, Hold[]>;
  /** The pulled-off holds: let go with a flick. */
  pulled: Set<Hold>;
  /** The shift slides and the glides: the hand carried along the neck with the finger, sorted. */
  slides: Hold[];
  loopMs: number;
  thumbOver: boolean;
}

/** After a slide the hand eases from where it carried the finger into its new place (ms). */
const SLIDE_BLEND_MS = 160;

// Scratch.
const goal = new THREE.Vector3();
const pad = new THREE.Vector3();
const local = new THREE.Vector3();
const knuckleOffset = new THREE.Vector3();
const neckInverse = new THREE.Matrix4();
const handMatrix = new THREE.Matrix4();
const one = new THREE.Vector3(1, 1, 1);

/**
 * Place `drive`'s hand with its knuckles' middle at `place` (mm) on the neck at `neckWorld`,
 * turned `q` in the neck (the fretting hand's own turn by default; the picking hand's its own).
 */
export function placeHand(
  drive: HandDriver,
  place: readonly number[],
  neckWorld: THREE.Matrix4,
  q: THREE.Quaternion = HAND_Q,
): void {
  const { rig } = drive;
  knuckleOffset.copy(KNUCKLES).applyQuaternion(q);
  local.set(place[0]! * MM, place[1]! * MM, place[2]! * MM).sub(knuckleOffset);
  handMatrix.compose(local, q, one).premultiply(neckWorld);
  handMatrix.decompose(rig.root.position, rig.root.quaternion, local);
  rig.root.quaternion.multiply(drive.rest);
  rig.root.updateMatrixWorld(true);
}

/**
 * Where `hold`'s fingertip presses at `t` (the neck's frame, metres), into `out` — a ghost's
 * lies on its string's top as it is, pressing nothing.
 */
function holdContact(
  line: FretLine,
  hold: Hold,
  t: number,
  profile: FretProfile | null,
  out: THREE.Vector3,
  lift = 0,
): THREE.Vector3 {
  const { neck } = line;
  const x = tipX(neck, hold, t);
  fretContact(neck, hold.tipString, x, profile, out, lift);
  if (hold.technique === 'ghost') out.y = (restTop(neck, hold.tipString, x, profile) + lift) * MM;
  return out;
}

/** The thumb's place for a hand at `place`: behind the neck, or over its top. */
function thumbGoal(line: FretLine, place: Place, out: THREE.Vector3): THREE.Vector3 {
  const neck = line.neck;
  const x = place[0] - 14;
  if (line.thumbOver) {
    const z = stringZ(neck, 0, x) + 7;
    return out.set(x * MM, (restTop(neck, 0, x, neck.wire) + 1) * MM, z * MM);
  }
  // Behind the neck, on its back (the neck's thickness, measured from the model).
  return out.set(x * MM, -(neckBack(line.id, x) + 0.5) * MM, 0);
}

/**
 * The neck's back below the board's top at `x` (mm): the models' own, about — the guitars' 21.5;
 * the basses' 26.6 at the nut deepening 4.5 a metre; the upright's 42 deepening 11.5.
 */
function neckBack(id: NeckId, x: number): number {
  if (id === 'uprightBass') return 42.2 + 0.0115 * x;
  if (id === 'pluckBass' || id === 'pluckBass5') return 26.6 + 0.0045 * x;
  return 21.5;
}

/** Each finger's place to rest at, from the hand's place (mm). */
function restGoal(line: FretLine, finger: Finger, place: Place, out: THREE.Vector3): void {
  // The thumb rests where it holds the neck, behind it or over its top.
  if (finger === 'thumb') {
    thumbGoal(line, place, out);
    return;
  }
  const neck = line.neck;
  const k = FINGERS.indexOf(finger) - 1;
  const x = place[0] + (k - 1.5) * 14;
  // Over the G string (a guitar's string 3, a bass's top one).
  const over = Math.min(3, neck.strings - 1);
  const z = stringZ(neck, over, x);
  out.set(x * MM, (restTop(neck, over, x, neck.wire) + HOVER_MM + 4) * MM, z * MM);
}

/**
 * The hand's place for holds, refined by the fingers themselves: set down where its knuckles
 * would be, each finger reaches for its note, the hand moves by what they could not reach — the
 * worst miss most — a few times (`lockX`: along the neck it stays). Once per position and per
 * grip, when the song is set; at each hold's onset, or (`arrived`) where a glide arrives.
 */
function refine(
  drive: HandDriver,
  line: FretLine,
  holds: Hold[],
  start: Place,
  profile: FretProfile | null,
  lockX = false,
  arrived = false,
): Place {
  const place: Place = [...start];
  const neckWorld = new THREE.Matrix4();
  const worstMiss = new THREE.Vector3();
  for (let iter = 0; iter < 10; iter++) {
    placeHand(drive, place, neckWorld);
    let dx = 0;
    let dy = 0;
    let dz = 0;
    let worst = 0;
    let n = 0;
    for (const hold of holds) {
      const finger = FRET_FINGERS[hold.finger];
      if (!finger || finger === 'thumb') continue;
      holdContact(line, hold, arrived ? glideEnd(hold) : hold.on, profile, goal);
      reach(drive, finger, goal, pad);
      dx += goal.x - pad.x;
      dy += goal.y - pad.y;
      dz += goal.z - pad.z;
      const miss = goal.distanceTo(pad);
      if (miss > worst) {
        worst = miss;
        worstMiss.subVectors(goal, pad);
      }
      n++;
    }
    if (n === 0 || worst < 0.0004) break;
    const k = 0.55;
    if (!lockX) place[0] += ((dx / n) * k + worstMiss.x * (1 - k)) / MM;
    place[1] += ((dy / n) * k + worstMiss.y * (1 - k)) / MM;
    place[2] += ((dz / n) * k + worstMiss.z * (1 - k)) / MM;
  }
  return place;
}

/** When a glide's finger arrives at its new fret (its path's end), or a hold's onset. */
const glideEnd = (hold: Hold) =>
  hold.glideTo !== null && hold.path.length > 1 ? hold.path[hold.path.length - 1]!.at : hold.on;

/**
 * Where the knuckles start for a hand whose index finger is over fret `fret` on neck `id`: over
 * the middle of its four frets — of its three in 1-2-4 — beyond the board's edge the fingers come
 * round (the treble's on a guitar, the E string's on the upright: the board's −z edge).
 */
function startPlace(id: NeckId, fret: number): Place {
  const neck = NECKS[id];
  const top = (n: number) => pressX(neck, Math.min(neck.frets, n));
  const x = oneTwoFour(id, fret) ? top(fret + 1) : (top(fret + 1) + top(fret + 2)) / 2;
  const edge = Math.min(stringZ(neck, 0, x), stringZ(neck, neck.strings - 1, x)) - 4;
  return [x, KNUCKLE_UP, edge - KNUCKLE_OUT];
}

/** Known lines: a song's for each driver, made once. */
const lines = new WeakMap<GuitarSong, WeakMap<HandDriver, FretLine>>();

/** What a hold presses, for solving its grip once: its finger, fret and strings, how it sounds. */
const holdKey = (h: Hold) =>
  `${h.finger}:${h.fret}:${h.tipString}:${h.strings.join('.')}:${h.technique}:${h.notes[0]?.slideFrom ?? ''}`;

/** The fretting hand's line for `song` on `drive`'s hand (made once, kept). */
export function fretLine(song: GuitarSong, drive: HandDriver): FretLine {
  let known = lines.get(song);
  if (!known) lines.set(song, (known = new WeakMap()));
  const found = known.get(drive);
  if (found) return found;
  const neck = NECKS[song.neck];
  const profile = neck.wire;
  const holds = Object.fromEntries(FINGERS.map((f) => [f, [] as Hold[]])) as Record<Finger, Hold[]>;
  for (const [n, list] of Object.entries(song.holds)) {
    const finger = FRET_FINGERS[Number(n)];
    if (finger) holds[finger] = list;
  }
  const pulled = new Set<Hold>();
  for (const hold of song.allHolds) {
    if (hold.technique !== 'pull') continue;
    for (const other of song.holdsOn[hold.tipString] ?? []) {
      if (other !== hold && other.fret > hold.fret && Math.abs(other.to - hold.on) < 5)
        pulled.add(other);
    }
  }
  const line: FretLine = {
    id: song.neck,
    neck,
    x: [],
    y: [],
    z: [],
    holds,
    pulled,
    slides: song.allHolds.filter((h) => h.path.length > 1),
    loopMs: song.loopMs,
    // The electric's thumb over the top, and the rock guitar's as the electric's.
    thumbOver: song.neck === 'electric' || song.neck === 'rock',
  };
  // Each grip solved once from where it starts: a song plays its grips again and again (and
  // the loop's every grip three times, a pass either side).
  const solved = new Map<string, Place>();
  const solve = (holds: Hold[], start: Place, lockX = false, arrived = false) => {
    const key = `${lockX}|${arrived}|${start.join()}|${holds.map(holdKey).join(';')}`;
    let place = solved.get(key);
    if (!place)
      solved.set(key, (place = refine(drive, line, holds, start, profile, lockX, arrived)));
    return place;
  };
  // A bass's line is single notes, and its shifts long: its hand leaves a note once it has
  // sounded, and makes a shift in the time it has — chased quicker than the wrist's own spring
  // where it must be there sooner, by `by` (its first note's onset).
  const bass = isBass(neck);
  let last = -Infinity;
  const step = (at: number, place: Place, by = Infinity) => {
    const omega = arrivingOmega(by - at, WRIST_OMEGA);
    const quick = bass && omega > WRIST_OMEGA ? omega : undefined;
    last = Math.max(last, at);
    pushStep(line.x, last, place[0], quick);
    pushStep(line.y, last, place[1], quick);
    pushStep(line.z, last, place[2], quick);
  };
  // Along the neck the hand sits where its position wants it; across it, where each grip does.
  const positionOf = new Map<Hold, Place>();
  for (const position of song.positions) {
    const place = solve(position.holds, startPlace(song.neck, position.fret));
    for (const hold of position.holds) positionOf.set(hold, place);
  }
  let before = -Infinity;
  for (const grip of song.grips) {
    const start = positionOf.get(grip.holds[0]!) ?? startPlace(song.neck, grip.fret);
    const place = solve(grip.holds, start, true);
    // A shift slide's new place is reached as the finger arrives (the hand rides along with it).
    const slide = grip.holds.find((h) => h.path.length > 1 && h.glideTo === null);
    const at = slide
      ? slide.path[slide.path.length - 1]!.at
      : Math.max(before, grip.at - HAND_LEAD_MS);
    step(at, place, slide ? Infinity : Math.min(...grip.holds.map((h) => h.on)));
    // A glide carries the hand on with its finger to its new place, set off for as it sets off.
    const glide = grip.holds.find((h) => h.glideTo !== null && h.path.length > 1);
    if (glide) {
      const to = startPlace(song.neck, indexFret(song.neck, glide.glideTo!, glide.finger));
      step(Math.max(at, glide.path[0]!.at), solve([glide], to, false, true));
    }
    // The hand sets off for the next once these have landed — a bass's, once they have sounded,
    // and a glide's finger has arrived.
    before = Math.max(...grip.holds.map((h) => (bass ? h.on : h.from)));
    if (glide) before = Math.max(before, glideEnd(glide));
  }
  if (line.x.length === 0) {
    const place = startPlace(song.neck, 2);
    line.x.push({ at: 0, value: place[0] });
    line.y.push({ at: 0, value: place[1] });
    line.z.push({ at: 0, value: place[2] });
  }
  known.set(drive, line);
  return line;
}

const smoother = (s: number) => THREE.MathUtils.smootherstep(s, 0, 1);

const a = new THREE.Vector3();
const b = new THREE.Vector3();

/**
 * Where `finger`'s pad should be at `t` (the neck's frame, metres), into `out`; whether it is
 * pressing a string. `place` is the hand's place now.
 */
export function fretTarget(
  line: FretLine,
  finger: Finger,
  t: number,
  place: Place,
  profile: FretProfile | null,
  out: THREE.Vector3,
): boolean {
  const holds = line.holds[finger];
  restGoal(line, finger, place, a);
  if (holds.length === 0) {
    out.copy(a);
    return false;
  }
  const i = lastAtOrBefore(holds, t, (h) => h.from);
  const prev = i >= 0 ? holds[i] : null;
  const next = holds[i + 1] ?? null;
  // Pressing — or, a ghost, lying on its string.
  if (prev && t < prev.to) {
    holdContact(line, prev, t, profile, out);
    return prev.technique !== 'ghost';
  }
  // A hammer-on falling onto its string, on its onset exactly.
  if (next && next.technique === 'hammer' && t >= next.on - HAMMER.ms) {
    const u = (t - (next.on - HAMMER.ms)) / HAMMER.ms;
    holdContact(line, next, next.on, profile, out, HAMMER.heightMm * (1 - u * u));
    return false;
  }
  const leftAt = prev ? prev.to : -Infinity;
  const landAt = next ? next.from : Infinity;
  // Let go of: a pull-off's flick toward the treble first, then up off the string.
  const flick = prev && line.pulled.has(prev) ? PULL.ms : 0;
  if (prev && t < leftAt + flick + LIFT_MS) {
    holdContact(line, prev, leftAt, profile, out);
    if (flick) {
      const f = smoother((t - leftAt) / flick);
      out.z -= PULL.mm * MM * f;
      out.y += 1.5 * MM * f;
    }
    out.y += HOVER_MM * MM * smoother((t - leftAt - flick) / LIFT_MS);
    return false;
  }
  // Coming down onto the next, from over it.
  if (next && next.technique !== 'hammer' && t >= landAt - DOWN_MS) {
    const u = smoother((t - (landAt - DOWN_MS)) / DOWN_MS);
    holdContact(line, next, next.from, profile, out, HOVER_MM * (1 - u));
    return false;
  }
  if (prev) {
    holdContact(line, prev, leftAt, profile, b, HOVER_MM + (flick ? 1.5 : 0));
    b.z -= flick ? PULL.mm * MM : 0;
  }
  const from = prev ? leftAt + flick + LIFT_MS : -Infinity;
  const to = next ? landAt - (next.technique === 'hammer' ? HAMMER.ms : DOWN_MS) : Infinity;
  if (next) {
    holdContact(
      line,
      next,
      next.from,
      profile,
      out,
      next.technique === 'hammer' ? HAMMER.heightMm : HOVER_MM,
    );
  }
  // Long with nothing to play: relaxed over its place between.
  if (to - from > IDLE_MS) {
    const into = prev ? smoother((t - from) / 250) : 1;
    const outOf = next ? smoother((to - t) / 250) : 1;
    const rest = Math.min(into, outOf);
    if (prev && t - from < to - t) out.copy(b).lerp(a, rest);
    else if (next) out.lerp(a, rest);
    else out.copy(a);
    return false;
  }
  // Over from one to the next, in a low arc.
  if (prev && next) {
    const s = smoother((t - from) / Math.max(1e-6, to - from));
    const arch = Math.sin(Math.PI * s) * 3 * MM;
    out.lerpVectors(b, out, s);
    out.y += arch;
    return false;
  }
  if (prev) out.copy(b);
  return false;
}

/** A slide carrying the hand: the hand's x, the slide, and how much it carries (1 on its path,
 * easing off after). */
interface Carry {
  x: number;
  slide: Hold;
  weight: number;
}

/**
 * During a shift slide (or a glide) the hand moves with the sliding finger, every millimetre of
 * it (a spring would leave the finger behind), and after it eases into its new place: the
 * carry then, or none outside a slide.
 */
function carried(line: FretLine, t: number): Carry | null {
  const slides = line.slides;
  const i = lastAtOrBefore(slides, t, (h) => h.path[0]!.at);
  const slide = i >= 0 ? slides[i] : null;
  if (!slide) return null;
  const start = slide.path[0]!;
  const end = slide.path[slide.path.length - 1]!;
  if (t >= end.at + SLIDE_BLEND_MS) return null;
  const set = springAt(line.x, start.at, WRIST_OMEGA);
  const along = (at: number) => set + tipX(line.neck, slide, at) - start.x;
  if (t <= end.at) return { x: along(t), slide, weight: 1 };
  const u = smoother((t - end.at) / SLIDE_BLEND_MS);
  const x = along(end.at) + (springAt(line.x, t, WRIST_OMEGA) - along(end.at)) * u;
  return { x, slide, weight: 1 - u };
}

/**
 * A bass's sliding finger is carried to the millimetre (a glide crosses each wire on its step):
 * the hand put right along the string by what the finger falls short of its place there
 * (`neckInverse` already the neck's).
 */
function carryExactly(
  line: FretLine,
  t: number,
  drive: HandDriver,
  neckWorld: THREE.Matrix4,
  profile: FretProfile | null,
  carry: Carry | null,
): void {
  const finger = carry ? FRET_FINGERS[carry.slide.finger] : undefined;
  if (!carry || !finger || finger === 'thumb' || !isBass(line.neck)) return;
  // Only while the finger is on it (not on to its next note already).
  const holds = line.holds[finger];
  if (holds[lastAtOrBefore(holds, t, (h) => h.from)] !== carry.slide) return;
  for (let k = 0; k < 2; k++) {
    if (!fretTarget(line, finger, t, place, profile, goal)) return;
    const want = goal.x;
    reach(drive, finger, goal.applyMatrix4(neckWorld), pad);
    const short = (want - padNeck.copy(pad).applyMatrix4(neckInverse).x) / MM;
    if (Math.abs(short) < 0.01) return;
    place[0] += short * carry.weight;
    placeHand(drive, place, neckWorld);
  }
}

/** What the fretting hand did at a frame (the tests' window). */
export interface FretReport {
  /** Each finger's pad (the neck's frame, mm) and whether it presses. */
  pads: Record<Finger, { at: number[]; pressing: boolean }>;
}

export const fretReport = (): FretReport => ({
  pads: Object.fromEntries(
    FINGERS.map((f) => [f, { at: [0, 0, 0], pressing: false }]),
  ) as FretReport['pads'],
});

const place: Place = [0, 0, 0];
const padNeck = new THREE.Vector3();

/**
 * Pose `drive`'s hand (the left) for `t` (ms on the song's clock) on the neck at `neckWorld`
 * (the neck's frame to the stage's, metres), the fret wire `profile`; `report` filled.
 */
export function poseFrettingHand(
  song: GuitarSong,
  t: number,
  drive: HandDriver,
  neckWorld: THREE.Matrix4,
  profile: FretProfile | null,
  report?: FretReport,
): void {
  const line = fretLine(song, drive);
  const at = inLoop(t, line.loopMs);
  const carry = carried(line, at);
  place[0] = carry?.x ?? springAt(line.x, at, WRIST_OMEGA);
  place[1] = springAt(line.y, at, WRIST_OMEGA);
  place[2] = springAt(line.z, at, WRIST_OMEGA);
  placeHand(drive, place, neckWorld);
  neckInverse.copy(neckWorld).invert();
  carryExactly(line, at, drive, neckWorld, profile, carry);
  for (const finger of FINGERS) {
    let pressing = false;
    if (finger === 'thumb' && line.holds.thumb.length === 0) thumbGoal(line, place, goal);
    else pressing = fretTarget(line, finger, at, place, profile, goal);
    goal.applyMatrix4(neckWorld);
    reach(drive, finger, goal, pad);
    if (report) {
      padNeck.copy(pad).applyMatrix4(neckInverse);
      const r = report.pads[finger];
      r.at[0] = padNeck.x / MM;
      r.at[1] = padNeck.y / MM;
      r.at[2] = padNeck.z / MM;
      r.pressing = pressing;
    }
  }
  drive.rig.root.updateMatrixWorld(true);
}

/** For the tests: fret `fret`'s wire's x on neck `id` (mm). */
export const wireX = (id: NeckId, fret: number) => fretX(NECKS[id].scaleMm, fret);

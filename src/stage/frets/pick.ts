/**
 * The picking hand and the pick (PRD FR-059, FR-060, FR-065; roadmap TASK-079, TASK-081): where
 * the right hand, its fingers and the pick are at a moment of a guitar's song — a pure function
 * of the moment.
 *
 * - **The pick is held as a player holds it**: between the thumb's pad and the curled index
 *   finger, its tip out of the palm toward the strings, the other fingers loosely curled. The
 *   hand follows the pick: placing the pick places the hand (as the sticks place the drummer's).
 * - **Its tip crosses each string at that string's own onset** (`StrokeEvent.offsets`): a strum
 *   sweeps the strings in its direction — down from the bass, up from the treble — through each
 *   at its moment, swinging a little about the forearm's line like a pendulum; a single note
 *   is picked through its string and out; **a missed strum swings through 8 mm above** the
 *   strings, keeping the pendulum; legato notes have no stroke (`core::strokes`), so the hand
 *   never picks them.
 * - **Fingerstyle** (p i m a): the hand sits over the strings, each finger planted on its string
 *   just before its note, through it on the note, and out (a free stroke) or onto the next string
 *   (a rest stroke) — the thumb downward, the fingers toward the palm.
 * - **The muted guitar's palm rests on the strings** just ahead of the saddle (the edge of the
 *   hand by the little finger, `PALM_EDGE`), the hand rolled onto it, the pick near the bridge.
 *
 * Frames: the neck's (`layout.ts`, mm) for the paths; the hand and the pick are placed in the
 * stage by the neck's world matrix. ⛔ The hand ends at the wrist (owner instruction 120).
 */

import * as THREE from 'three';

import { closeOn, holdTool, reach, type HandDriver } from '../hands/pose';
import { FINGERS, type Finger } from '../hands/rig';
import { arrivingOmega, pushStep, springAt, type Step } from '../hands/springs';
import { lastAtOrBefore } from '../noteIndex';
import {
  MM,
  NECKS,
  isBass,
  palmMuteZone,
  slapX,
  stringPoint,
  stringZ,
  thumbAnchorZone,
  thumbRestZone,
  type Neck,
} from './layout';
import { WRIST_OMEGA, placeHand } from './pose';
import { POP, inLoop, popPull, type GuitarSong, type TimedStroke } from './song';

const DEG = Math.PI / 180;

/** The pick's length from its grip's middle to its tip (`pick.glb`'s `pick_tip`, m). */
export const PICK_TIP = 0.017;
/** Its thickness (m): the thumb and the index finger meet either side of it. */
const PICK_THICKNESS = 0.00071;

/**
 * The pick in the right hand's own frame (fingers toward −z, the back up, the thumb toward −x —
 * `rig.ts`): its grip's middle where the thumb's pad and the curled index finger meet, its tip
 * out of the palm (−y), its face toward the wrist (+z). Measured on `hands.glb`: every finger
 * reaches its place in the grip to within a millimetre.
 */
export const PICK_GRIP = {
  at: new THREE.Vector3(-0.03, -0.042, -0.1045),
  /** The pick's own axes in the hand's frame: x, y (its face) and z (its tip is at −z). */
  x: new THREE.Vector3(-1, 0, 0),
  y: new THREE.Vector3(0, 0, 1),
  z: new THREE.Vector3(0, 1, 0),
};

/** Where each finger's pad holds in the grip (the hand's frame, m): the thumb and index pinch it. */
const GRIP_PADS: Record<Finger, THREE.Vector3> = {
  thumb: PICK_GRIP.at.clone().add(new THREE.Vector3(0, 0.001, PICK_THICKNESS / 2)),
  index: PICK_GRIP.at.clone().add(new THREE.Vector3(0, -0.001, -PICK_THICKNESS / 2)),
  middle: new THREE.Vector3(-0.008, -0.045, -0.115),
  ring: new THREE.Vector3(0.01, -0.042, -0.11),
  little: new THREE.Vector3(0.026, -0.036, -0.1),
};

/**
 * The edge of the palm by the little finger, near the wrist, in the right hand's frame (m):
 * what rests on the strings for a palm mute.
 */
export const PALM_EDGE = new THREE.Vector3(0.0375, -0.026, -0.042);

/** The pick's frame in the hand's, and the hand's in the pick's (placing one places the other). */
const GRIP = new THREE.Matrix4()
  .makeBasis(PICK_GRIP.x, PICK_GRIP.y, PICK_GRIP.z)
  .setPosition(PICK_GRIP.at);
const HOLD = GRIP.clone().invert();

/** Each driver's fingers in the grip: their bones' turns, solved once. */
const grips = new WeakMap<HandDriver, Record<Finger, THREE.Quaternion[]>>();

/** The fingers of `drive`'s hand closed on the pick: solved once by the hand's own IK. */
function gripOf(drive: HandDriver): Record<Finger, THREE.Quaternion[]> {
  const known = grips.get(drive);
  if (known) return known;
  const out = closeOn(drive, GRIP_PADS);
  grips.set(drive, out);
  return out;
}

// ── The pick's path ──────────────────────────────────────────────────────────

/** Where a pick meets its strings: this far before the scale length (the neck's `pluckMm`). */
const pluckX = (neck: Neck) => neck.scaleMm - neck.pluckMm;
/** The tip passes through a string this far below its centre (mm): it catches it. */
const DIG_MM = 0.2;
/** A stroke comes from this far beyond its first string and follows through this far past its last (mm). */
const PRE_MM = 9;
const POST_MM = 11;
/** …and from this high over the strings, out to this high (mm). */
const PRE_LIFT = 1.5;
const POST_LIFT = 3;
/** A single note's pick crosses its string this fast (mm/ms). */
const SINGLE_SPEED = 0.25;
/** A missed strum swings through this high over the strings (mm), this fast (mm/ms). */
export const MISSED_MM = 8;
const MISSED_SPEED = 0.6;
/** With more than this before its next stroke (ms), the pick rests over the strings. */
const IDLE_MS = 1100;
/** Resting: this high over the strings (mm). */
const REST_LIFT = 14;
/** The forearm's swing: the pendulum's pivot this far above the strings (mm). */
const PIVOT_MM = 260;
/** The muted guitar: the hand rolled onto its palm's edge, the palm on the strings by the saddle. */
const MUTE_ROLL = -25.5 * DEG;
const MUTE_PALM_LIFT = 1;

/** A point of the tip's path: its z across the strings and its y over them (mm), at `at`. */
interface PathKey {
  at: number;
  z: number;
  y: number;
}

/** A stretch of the tip's path: straight through a stroke, or an arc between strokes. */
interface Move {
  from: PathKey;
  to: PathKey;
  arc: number;
  smooth: boolean;
}

/** The pick's part of a song: its path, where it meets the strings, how the hand is rolled. */
export interface PickLine {
  neck: Neck;
  x: number;
  moves: Move[];
  rest: PathKey;
  /** Each string's z and centre's height where the pick meets it (mm). */
  zs: number[];
  ys: number[];
  /** The middle of the strings across: the pendulum's line. */
  zMid: number;
  top: number;
  roll: number;
  /** The muted guitar's: where its palm's edge rests (mm over the board), or none. */
  palmY: number | null;
  loopMs: number;
  /** The strokes it plays, sorted (the loop's, and a pass either side). */
  strokes: TimedStroke[];
}

const lines = new WeakMap<GuitarSong, PickLine>();

const fingered = new WeakMap<GuitarSong, boolean>();

/** Whether `song` is played fingerstyle (p i m a) rather than with a pick: the classical always. */
export function fingerstyle(song: GuitarSong): boolean {
  let fingers = fingered.get(song);
  if (fingers === undefined) {
    fingers =
      song.neck === 'nylon' ||
      (song.strokes.length > 0 && song.strokes.every((s) => s.by !== 'pick'));
    fingered.set(song, fingers);
  }
  return fingers;
}

/** Where the tip must be along the strings for the muted guitar's palm to rest by the saddle. */
function mutedX(neck: Neck): number {
  // The palm's edge from the tip, in the pick's frame, then rolled into the neck's.
  const edge = PALM_EDGE.clone()
    .applyMatrix4(HOLD)
    .sub(new THREE.Vector3(0, 0, -PICK_TIP));
  const inNeck = new THREE.Vector3(-edge.x, edge.z, edge.y).applyAxisAngle(
    new THREE.Vector3(0, 0, 1),
    MUTE_ROLL,
  );
  return neck.scaleMm - neck.palmMuteMm - inNeck.x / MM;
}

/** The pick's path for `song` (made once, kept). */
export function pickLine(song: GuitarSong): PickLine {
  const known = lines.get(song);
  if (known) return known;
  const neck = NECKS[song.neck];
  const x = song.muted ? mutedX(neck) : pluckX(neck);
  const n = neck.strings;
  const zs = Array.from({ length: n }, (_, s) => stringZ(neck, s, x));
  const ys = Array.from({ length: n }, (_, s) => stringPoint(neck, s, x)[1]);
  const tops = ys.map((y, s) => y + neck.gaugesMm[s]! / 2);
  const top = Math.max(...tops);
  // The middle of the strings: between the middle two (a guitar's 2 and 3), or on the middle one.
  const zMid = n % 2 ? zs[(n - 1) / 2]! : (zs[n / 2 - 1]! + zs[n / 2]!) / 2;
  const rest: PathKey = { at: 0, z: zMid, y: top + REST_LIFT };
  const strokes = song.strokes.filter((s) => s.by === 'pick');
  // Each stroke's own stretch: from its approach, through each string on its hit, out.
  const own = strokes.map((stroke) => {
    const sign = stroke.direction === 'up' ? -1 : 1;
    if (stroke.strings.length === 0) {
      // A missed strum: through above the strings, the way it was going.
      const span = zs[0]! - zs[n - 1]! + 2 * PRE_MM;
      const half = span / 2 / MISSED_SPEED;
      return [
        { at: stroke.at - half, z: zMid + (sign * span) / 2, y: top + MISSED_MM },
        { at: stroke.at + half, z: zMid - (sign * span) / 2, y: top + MISSED_MM },
      ];
    }
    const keys: PathKey[] = stroke.strings.map((s, k) => ({
      at: stroke.hits[k] ?? stroke.at,
      z: zs[s]!,
      y: ys[s]! - DIG_MM,
    }));
    const first = keys[0]!;
    const last = keys[keys.length - 1]!;
    const span = Math.abs(last.z - first.z);
    const speed =
      keys.length > 1
        ? Math.max(SINGLE_SPEED, span / Math.max(1, last.at - first.at))
        : SINGLE_SPEED;
    const s0 = stroke.strings[0]!;
    const s1 = stroke.strings[stroke.strings.length - 1]!;
    return [
      { at: first.at - PRE_MM / speed, z: first.z + sign * PRE_MM, y: tops[s0]! + PRE_LIFT },
      ...keys,
      { at: last.at + POST_MM / speed, z: last.z - sign * POST_MM, y: tops[s1]! + POST_LIFT },
    ];
  });
  // Neighbours share the time between them: an approach or a follow-through cut short where
  // the next stroke comes sooner, along its own line.
  for (let i = 0; i + 1 < own.length; i++) {
    const a = own[i]!;
    const b = own[i + 1]!;
    const end = a[a.length - 2]!;
    const start = b[1]!;
    const gap = start.at - end.at;
    const post = a[a.length - 1]!;
    const pre = b[0]!;
    const room = gap * 0.35;
    if (post.at - end.at > room) {
      const k = room / (post.at - end.at);
      post.at = end.at + room;
      post.z = end.z + (post.z - end.z) * k;
      post.y = end.y + (post.y - end.y) * k;
    }
    if (start.at - pre.at > room) {
      const k = room / (start.at - pre.at);
      pre.at = start.at - room;
      pre.z = start.z + (pre.z - start.z) * k;
      pre.y = start.y + (pre.y - start.y) * k;
    }
  }
  const moves: Move[] = [];
  const straight = (keys: PathKey[]) => {
    for (let k = 0; k + 1 < keys.length; k++)
      moves.push({ from: keys[k]!, to: keys[k + 1]!, arc: 0, smooth: false });
  };
  const arc = (from: PathKey, to: PathKey) => {
    if (to.at <= from.at) return;
    const gap = to.at - from.at;
    if (gap > IDLE_MS) {
      // A long wait: up to rest over the strings, and back down.
      const out = Math.min(300, gap / 3);
      const up = { ...rest, at: from.at + out };
      const down = { ...rest, at: to.at - out };
      moves.push({ from, to: up, arc: 0, smooth: true });
      moves.push({ from: up, to: down, arc: 0, smooth: true });
      moves.push({ from: down, to, arc: 0, smooth: true });
      return;
    }
    moves.push({ from, to, arc: Math.min(10, Math.max(2, gap * 0.03)), smooth: true });
  };
  own.forEach((keys, i) => {
    if (i > 0) arc(own[i - 1]![own[i - 1]!.length - 1]!, keys[0]!);
    straight(keys);
  });
  const line: PickLine = {
    neck,
    x,
    moves,
    rest,
    zs,
    ys,
    zMid,
    top,
    roll: song.muted ? MUTE_ROLL : 0,
    palmY: song.muted ? palmMuteZone(neck)[1] + MUTE_PALM_LIFT : null,
    loopMs: song.loopMs,
    strokes,
  };
  lines.set(song, line);
  return line;
}

const smoother = (s: number) => THREE.MathUtils.smootherstep(s, 0, 1);

/** The tip at `t` (ms within the loop) along `line`'s path: its z and y (mm), into `out`. */
function tipAt(line: PickLine, t: number, out: { z: number; y: number }): void {
  const moves = line.moves;
  if (moves.length === 0) {
    out.z = line.rest.z;
    out.y = line.rest.y;
    return;
  }
  const i = lastAtOrBefore(moves, t, (m) => m.from.at);
  if (i < 0) {
    // Before the first stroke: down from rest onto its approach.
    const first = moves[0]!.from;
    const u = smoother(1 - (first.at - t) / 400);
    out.z = line.rest.z + (first.z - line.rest.z) * u;
    out.y = line.rest.y + (first.y - line.rest.y) * u;
    return;
  }
  const m = moves[i]!;
  if (t >= m.to.at) {
    // Past the last stroke: back up to rest.
    const u = smoother((t - m.to.at) / 400);
    out.z = m.to.z + (line.rest.z - m.to.z) * u;
    out.y = m.to.y + (line.rest.y - m.to.y) * u;
    return;
  }
  const span = m.to.at - m.from.at;
  const u = span > 0 ? (t - m.from.at) / span : 1;
  const s = m.smooth ? smoother(u) : u;
  out.z = m.from.z + (m.to.z - m.from.z) * s;
  out.y = m.from.y + (m.to.y - m.from.y) * s + m.arc * Math.sin(Math.PI * u);
}

const tip = { z: 0, y: 0 };
const zp = new THREE.Vector3();
const xp = new THREE.Vector3();
const yp = new THREE.Vector3();
const at3 = new THREE.Vector3();
const ZN = new THREE.Vector3(0, 0, 1);

/**
 * The pick's frame at `t` (ms on the song's clock) in the neck's (metres), into `out`: its tip
 * on the path, tipped toward the strings from the forearm's swing; and its tip (mm) into `tipOut`.
 */
export function pickFrame(
  line: PickLine,
  t: number,
  out: THREE.Matrix4,
  tipOut?: THREE.Vector3,
): THREE.Matrix4 {
  tipAt(line, inLoop(t, line.loopMs), tip);
  // The pendulum: the pick's back toward a pivot high over the middle of the strings.
  zp.set(0, line.top + PIVOT_MM - tip.y, line.zMid - tip.z).normalize();
  xp.set(-1, 0, 0);
  yp.crossVectors(zp, xp).normalize();
  xp.crossVectors(yp, zp).normalize();
  if (line.roll !== 0) {
    xp.applyAxisAngle(ZN, line.roll);
    yp.applyAxisAngle(ZN, line.roll);
    zp.applyAxisAngle(ZN, line.roll);
  }
  out.makeBasis(xp, yp, zp);
  // Its grip's middle: back from the tip along the pick.
  at3.set(line.x * MM, tip.y * MM, tip.z * MM).addScaledVector(zp, PICK_TIP);
  out.setPosition(at3);
  if (line.palmY !== null) palmDown(line, out);
  tipOut?.set(line.x, tip.y, tip.z);
  return out;
}

const palm = new THREE.Vector3();
const tipPoint = new THREE.Vector3();
const turn = new THREE.Matrix4();
const XN = new THREE.Vector3(1, 0, 0);

/**
 * A palm mute keeps the palm's edge down on the strings: the hand turned about the pick's tip,
 * across the strings, until the edge rests at `line.palmY` — the wrist pivots, the palm stays.
 */
function palmDown(line: PickLine, frame: THREE.Matrix4): void {
  tipPoint.set(0, 0, -PICK_TIP).applyMatrix4(frame);
  palm.copy(PALM_EDGE).applyMatrix4(HOLD).applyMatrix4(frame).sub(tipPoint);
  const r = Math.hypot(palm.y, palm.z);
  if (r < 1e-6) return;
  const want = Math.min(1, Math.max(-1, (line.palmY! * MM - tipPoint.y) / r));
  // The edge's angle about the tip, from the strings' plane (its z), now and wanted.
  const now = Math.atan2(palm.y, palm.z);
  const wanted = palm.z >= 0 ? Math.asin(want) : Math.PI - Math.asin(want);
  turn
    .makeTranslation(tipPoint.x, tipPoint.y, tipPoint.z)
    .multiply(new THREE.Matrix4().makeRotationAxis(XN, now - wanted))
    .multiply(new THREE.Matrix4().makeTranslation(-tipPoint.x, -tipPoint.y, -tipPoint.z));
  frame.premultiply(turn);
}

// ── Fingerstyle ─────────────────────────────────────────────────────────────

/** One pluck of a finger: its string and when it sounds, and how it comes and leaves. */
interface Pluck {
  at: number;
  string: number;
  /** A rest stroke: the finger comes to rest on the next lower string. */
  rest: boolean;
  /** A rake: the finger plucks on from where its rest stroke left it, on this string. */
  rake: boolean;
}

/** The fingers by the strokes' letters. */
const BY: Record<string, Finger> = { p: 'thumb', i: 'index', m: 'middle', a: 'ring' };
/** A finger plants on its string this long before it plucks (ms), and leaves over this long. */
const PLANT_MS = 14;
export const FOLLOW_MS = 60;
/** It comes onto its string from this far off (ms) and this high (mm). */
const READY_MS = 70;
const READY_MM = 6;
/** A plucking finger's pad passes this far either side of its string (mm). */
const THROUGH_MM = 1.4;
/** A free stroke's finger leaves this far out from the string (mm). */
const FREE_OUT = 7;
/**
 * Where along the strings each finger plucks, from the middle finger's place (mm): the thumb
 * toward the neck, the fingers in the order the knuckles lie — all inside the plucking zone.
 */
const LANES: Record<Finger, number> = {
  thumb: -24,
  index: -12,
  middle: 0,
  ring: 12,
  little: 22,
};

/** The hand over the strings for fingerstyle: fingers toward the treble, the wrist raised. */
const FINGER_HAND_Q = new THREE.Quaternion().setFromAxisAngle(
  new THREE.Vector3(1, 0, 0),
  -24 * DEG,
);
const FINGER_UP_MM = 34;

/**
 * A bass guitar's hand: over the strings from above, its fingers coming down onto them more
 * steeply than a guitarist's — they pluck beside the anchored thumb (TASK-092).
 */
const BASS_HAND_Q = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), -40 * DEG);

/**
 * The upright's pizzicato hand (TASK-094): hanging over the board's end from above, its fingers
 * down the strings toward the bridge, its back to the audience, its thumb on the E string's side
 * (the board's −z edge) — the side of the index pulls a string across toward it. (The hand's x →
 * the neck's z, its y → y, its z → −x; then tipped onto the strings and turned a little, so the
 * thumb reaches the board's edge while the index's side reaches every string: searched over
 * `hands.glb`.)
 */
const UPRIGHT_HAND_Q = new THREE.Quaternion()
  .setFromRotationMatrix(
    new THREE.Matrix4().makeBasis(
      new THREE.Vector3(0, 0, 1),
      new THREE.Vector3(0, 1, 0),
      new THREE.Vector3(-1, 0, 0),
    ),
  )
  .multiply(new THREE.Quaternion().setFromEuler(new THREE.Euler(-10 * DEG, -20 * DEG, 10 * DEG)));

/**
 * The side of a finger it plucks a pizzicato with: beside its last joint, toward the thumb (the
 * right hand's; in its last bone's frame, m).
 */
const FINGER_SIDE = new THREE.Vector3(-0.0075, 0.009, -0.0025);

/** Where the anchored thumb rests from `at` (ms): a point on the neck (mm). */
interface Anchor {
  at: number;
  point: THREE.Vector3;
}

/** The anchored thumb moves to a new rest over this long, before the pluck that wants it (ms). */
const ANCHOR_MS = 90;

/** The fingerstyle hand's part of a song: each finger's plucks, the hand's places. */
export interface FingerLine {
  neck: Neck;
  x: number;
  plucks: Record<Finger, Pluck[]>;
  hx: Step[];
  hy: Step[];
  hz: Step[];
  loopMs: number;
  /** The hand's turn in the neck: a guitar's, a bass's, the upright's (pizzicato). */
  q: THREE.Quaternion;
  /** The upright's: each finger plucks with its side (`FINGER_SIDE`), not its pad. */
  side: boolean;
  /**
   * A bass's thumb, anchored rather than plucking (TASK-092, TASK-094): on the thumb rest (the
   * upright's: the board's E edge) while the E string is plucked, on that string while a higher
   * one is. None on a guitar.
   */
  anchors: Anchor[];
}

const fingerLines = new WeakMap<GuitarSong, WeakMap<HandDriver, FingerLine>>();

// Scratch.
const goal = new THREE.Vector3();
const pad = new THREE.Vector3();
const hand = new THREE.Matrix4();
const one = new THREE.Vector3(1, 1, 1);
const aim = new THREE.Vector3();
const touch = new THREE.Vector3();

/** Place `drive`'s hand with its knuckles at `place` (mm, the neck's frame) for fingerstyle. */
const placeFingerHand = (
  drive: HandDriver,
  place: number[],
  neckWorld: THREE.Matrix4,
  q: THREE.Quaternion = FINGER_HAND_Q,
) => placeHand(drive, place, neckWorld, q);

/**
 * Finger `finger`'s side (`FINGER_SIDE`; the thumb's striking side, `slapGripOf`'s) where it is
 * now, into `out` (stage).
 */
function sideOf(drive: HandDriver, finger: Finger, out: THREE.Vector3): THREE.Vector3 {
  const bone = drive.rig.fingers[finger].bones[2];
  const thumb = slapGrips.get(drive)?.side ?? THUMB_SIDE;
  return out.copy(finger === 'thumb' ? thumb : FINGER_SIDE).applyMatrix4(bone.matrixWorld);
}

/**
 * Bend `finger` so what it plucks with meets `target` (stage): its pad, or (`side`) its side —
 * the pad aimed off by the side's miss, twice over. Where that is after, into `out`.
 */
function reachWith(
  drive: HandDriver,
  finger: Finger,
  target: THREE.Vector3,
  side: boolean,
  out: THREE.Vector3,
): THREE.Vector3 {
  reach(drive, finger, target, out);
  if (!side) return out;
  aim.copy(target);
  for (let k = 0; k < 2; k++) {
    aim.add(target).sub(sideOf(drive, finger, touch));
    reach(drive, finger, aim, out);
  }
  return sideOf(drive, finger, out);
}

/**
 * How far apart the lanes lie on `neck`: a guitar's within its plucking zone; a bass's as wide as
 * the fingers (only the index and middle pluck, and they are as wide as they are).
 */
const laneScale = (neck: Neck) => (isBass(neck) ? 1 : Math.min(1, neck.pluckHalfMm / 30));

/** Where finger `finger` plucks string `s` (the neck's frame, mm), `across` mm off its centre. */
function pluckPoint(
  line: FingerLine,
  finger: Finger,
  s: number,
  across: number,
  lift: number,
  out: THREE.Vector3,
): THREE.Vector3 {
  const x = line.x + LANES[finger] * laneScale(line.neck);
  const z = stringZ(line.neck, s, x);
  const y = stringPoint(line.neck, s, x)[1];
  return out.set(x * MM, (y + lift) * MM, (z + across) * MM);
}

/**
 * Where a bass's anchored thumb rests (the neck's frame, mm), into `out`: on its own anchor while
 * the E string (string 0) is plucked — the thumb rest, or the upright's board edge by the E string
 * (`zone_thumb_anchor`) — and on the E string itself while a higher one is (a moving anchor).
 */
function anchorPoint(line: FingerLine, string: number, out: THREE.Vector3): THREE.Vector3 {
  const neck = line.neck;
  const edge = thumbAnchorZone(neck);
  const rest = thumbRestZone(neck);
  if (string === 0 && edge) return out.set(...edge);
  if (string === 0 && rest) return out.set(rest[0], rest[1] + 0.5, rest[2]);
  const x = edge ? edge[0] : line.x + LANES.thumb * laneScale(neck);
  const at = stringPoint(neck, 0, x);
  return out.set(x, at[1] + neck.gaugesMm[0]! / 2 + 0.5, at[2]);
}

/** The anchored thumb at `t` (ms within the loop), into `out` (the neck's frame, metres). */
function anchorAt(line: FingerLine, t: number, out: THREE.Vector3): THREE.Vector3 {
  const anchors = line.anchors;
  const i = Math.max(
    0,
    lastAtOrBefore(anchors, t, (a) => a.at),
  );
  const now = anchors[i]!;
  const next = anchors[i + 1];
  out.copy(now.point);
  if (next && t > next.at - ANCHOR_MS) {
    const u = smoother((t - (next.at - ANCHOR_MS)) / ANCHOR_MS);
    out.lerp(next.point, u);
    // Lifted over the strings on the way.
    out.y += Math.sin(Math.PI * u) * 4;
  }
  return out.multiplyScalar(MM);
}

/**
 * A bass's free finger rests on its strings, never sunk below them into the body or the board:
 * `point` (the neck's frame, metres) lifted to the strings' top there, a little over.
 */
function onTheStrings(neck: Neck, point: THREE.Vector3): void {
  const x = point.x / MM;
  let top = -Infinity;
  for (let s = 0; s < neck.strings; s++)
    top = Math.max(top, stringPoint(neck, s, x)[1] + neck.gaugesMm[s]! / 2);
  point.y = Math.max(point.y, (top + 1.5) * MM);
}

/**
 * A plucking finger comes down onto its string: its last joint never more than this far below
 * its pad (mm) — a little curled under, as a finger beside the anchored thumb is, never hooked
 * up from under the strings.
 */
const CURL_ABOVE = -8;
const dipAt = new THREE.Vector3();

/** How far `finger`'s last joint is above its pad now (m, the stage's y: the neck's at identity). */
function curlOf(drive: HandDriver, finger: Finger): number {
  const chain = drive.rig.fingers[finger];
  dipAt.setFromMatrixPosition(chain.bones[2].matrixWorld);
  return dipAt.y - touch.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld).y;
}

/** How much of an anchored thumb's miss moves the hand while the fingers find their strings. */
const THUMB_PULL = 0.2;

/** The fingerstyle hand's line for `song` on `drive`'s hand (made once, kept). */
export function fingerLine(song: GuitarSong, drive: HandDriver): FingerLine {
  let known = fingerLines.get(song);
  if (!known) fingerLines.set(song, (known = new WeakMap()));
  const found = known.get(drive);
  if (found) return found;
  const neck = NECKS[song.neck];
  const x = pluckX(neck);
  const upright = neck.thumbAnchorMm !== undefined;
  const plucks = Object.fromEntries(FINGERS.map((f) => [f, [] as Pluck[]])) as Record<
    Finger,
    Pluck[]
  >;
  for (const stroke of song.strokes) {
    const finger = BY[stroke.by];
    if (!finger || stroke.strings.length === 0) continue;
    plucks[finger].push({
      at: stroke.hits[0] ?? stroke.at,
      string: stroke.strings[0]!,
      rest: stroke.direction === 'rest',
      rake: stroke.direction === 'rake',
    });
  }
  for (const f of FINGERS) plucks[f].sort((a, b) => a.at - b.at);
  const line: FingerLine = {
    neck,
    x,
    plucks,
    hx: [],
    hy: [],
    hz: [],
    loopMs: song.loopMs,
    q: upright ? UPRIGHT_HAND_Q : isBass(neck) ? BASS_HAND_Q : FINGER_HAND_Q,
    side: upright,
    anchors: [],
  };
  // The hand's place for each moment's plucks, refined by the fingers themselves.
  const moments = FINGERS.flatMap((f) => plucks[f].map((p) => ({ finger: f, ...p }))).sort(
    (a, b) => a.at - b.at,
  );
  // A bass's thumb anchors for each moment, moving only when the string it wants changes.
  if (isBass(neck)) {
    for (const m of moments) {
      const point = anchorPoint(line, m.string, new THREE.Vector3());
      const last = line.anchors[line.anchors.length - 1];
      if (!last || !last.point.equals(point)) line.anchors.push({ at: m.at - PLANT_MS, point });
    }
    if (line.anchors.length === 0)
      line.anchors.push({ at: 0, point: anchorPoint(line, 0, new THREE.Vector3()) });
  }
  const groups: (typeof moments)[] = [];
  for (const m of moments) {
    const g = groups[groups.length - 1];
    if (g && m.at - g[0]!.at < 40) g.push(m);
    else groups.push([m]);
  }
  const identity = new THREE.Matrix4();
  const middle = Math.min(2, neck.strings - 2);
  const start = (): number[] => {
    const z = (stringZ(neck, middle, x) + stringZ(neck, middle + 1, x)) / 2;
    return [x + 6, stringPoint(neck, middle, x)[1] + FINGER_UP_MM, z + 14 * neck.side];
  };
  let before = -Infinity;
  let last: number[] | null = null;
  // Each group of plucks solved once from where the hand comes: a loop's patterns repeat.
  const solved = new Map<string, number[]>();
  const thumbGoal = new THREE.Vector3();
  for (const group of groups) {
    const from: number[] = last ? [...last] : start();
    const thumbAt = line.anchors.length
      ? anchorPoint(line, group[0]!.string, thumbGoal).multiplyScalar(MM)
      : null;
    const key = `${from.join()}|${group.map((m) => `${m.finger}:${m.string}`).join(';')}`;
    const known = solved.get(key);
    const place: number[] = known ? [...known] : from;
    const worstMiss = new THREE.Vector3();
    /** How far the group's fingers fall short of their strings, the worst into `worstMiss`. */
    const misses = (): number[] => {
      placeFingerHand(drive, place, identity, line.q);
      let dx = 0;
      let dy = 0;
      let dz = 0;
      let worst = 0;
      for (const m of group) {
        pluckPoint(line, m.finger, m.string, 0, 0, goal);
        reachWith(drive, m.finger, goal, line.side, pad);
        dx += goal.x - pad.x;
        dy += goal.y - pad.y;
        dz += goal.z - pad.z;
        const miss = goal.distanceTo(pad);
        if (miss > worst) {
          worst = miss;
          worstMiss.subVectors(goal, pad);
        }
      }
      return [dx, dy, dz, worst];
    };
    const thumbShort = new THREE.Vector3();
    for (let iter = 0; !known && iter < (thumbAt ? 14 : 10); iter++) {
      const [dx, dy, dz, worst] = misses();
      // The upright's anchored thumb draws the hand a little toward where it rests, as the
      // fingers go (a bass guitar's eases it there after: its fingers come down first).
      if (thumbAt && line.side) {
        reach(drive, 'thumb', thumbAt, pad);
        thumbShort.subVectors(thumbAt, pad);
      }
      if (worst! < 0.0004 && thumbShort.length() < 0.0005) break;
      // The mean miss, and the worst one most: no finger is left short of its string.
      const k = 0.5;
      place[0]! +=
        ((dx! / group.length) * k + worstMiss.x * (1 - k) + thumbShort.x * THUMB_PULL) / MM;
      place[1]! +=
        ((dy! / group.length) * k + worstMiss.y * (1 - k) + thumbShort.y * THUMB_PULL) / MM;
      place[2]! +=
        ((dz! / group.length) * k + worstMiss.z * (1 - k) + thumbShort.z * THUMB_PULL) / MM;
    }
    // A bass's plucking fingers come down onto the strings, never hooked up from under them:
    // the hand drawn back along a finger's own line while its last joint is too far under.
    const curl = () => Math.min(...group.map((m) => curlOf(drive, m.finger)));
    for (let iter = 0; !known && thumbAt && !line.side && iter < 10; iter++) {
      misses();
      if (curl() >= CURL_ABOVE * MM) break;
      const worst = group.reduce((a, b) =>
        curlOf(drive, a.finger) <= curlOf(drive, b.finger) ? a : b,
      );
      const chain = drive.rig.fingers[worst.finger];
      const back = new THREE.Vector3()
        .setFromMatrixPosition(chain.bones[0].matrixWorld)
        .sub(touch.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld))
        .normalize();
      const was = [...place];
      place[0]! += back.x * 5;
      place[1]! += back.y * 5;
      place[2]! += back.z * 5;
      if (misses()[3]! >= 0.0005) {
        place.splice(0, 3, ...was);
        break;
      }
    }
    // The anchored thumb: the hand eased toward where it rests, as far as the plucking fingers
    // still reach their strings and still come down onto them.
    // (As near as they reached before: a side's contact settles within a millimetre.)
    const reached = thumbAt ? Math.max(0.0005, misses()[3]! + 0.0002) : 0;
    const fine = () =>
      misses()[3]! < reached && (line.side || curl() >= Math.min(CURL_ABOVE * MM, settled));
    let settled = thumbAt ? curl() : 0;
    for (let iter = 0; !known && thumbAt && iter < 6; iter++) {
      placeFingerHand(drive, place, identity, line.q);
      reach(drive, 'thumb', thumbAt, pad);
      const short = new THREE.Vector3().subVectors(thumbAt, pad).divideScalar(MM);
      if (short.length() < 0.5) break;
      const was = [...place];
      let moved = false;
      for (const k of [0.6, 0.3, 0.15]) {
        place[0] = was[0]! + short.x * k;
        place[1] = was[1]! + short.y * k;
        place[2] = was[2]! + short.z * k;
        if (fine()) {
          moved = true;
          break;
        }
      }
      if (!moved) {
        place.splice(0, 3, ...was);
        break;
      }
      settled = Math.min(settled, curl());
    }
    if (!known) solved.set(key, [...place]);
    const at = Math.max(before, group[0]!.at - 160);
    // A bass's hand crosses its strings more than a guitarist's fingers reach: it is there by
    // its pluck, chased quicker than the wrist's own spring where it must be.
    const omega = isBass(neck) ? arrivingOmega(group[0]!.at - at, WRIST_OMEGA) : undefined;
    pushStep(line.hx, at, place[0]!, omega);
    pushStep(line.hy, at, place[1]!, omega);
    pushStep(line.hz, at, place[2]!, omega);
    before = group[group.length - 1]!.at;
    last = place;
  }
  if (line.hx.length === 0) {
    const place = start();
    line.hx.push({ at: 0, value: place[0]! });
    line.hy.push({ at: 0, value: place[1]! });
    line.hz.push({ at: 0, value: place[2]! });
  }
  known.set(drive, line);
  return line;
}

/** Where a finger leaves from (its own scratch: the caller's `out` is never borrowed). */
const leaving = new THREE.Vector3();

/**
 * Which way finger `finger` plucks across the strings, in strings: toward the lower (+1, a
 * finger: the palm's way) or the higher (−1, the thumb).
 */
const pullOf = (finger: Finger) => (finger === 'thumb' ? -1 : 1);

/** The string a rest stroke on string `s` by a finger plucking `dir` comes to rest on. */
const restOnto = (line: FingerLine, s: number, dir: number) =>
  Math.min(line.neck.strings - 1, Math.max(0, s - dir));

/**
 * Finger `finger`'s pad at `t` (the neck's frame, metres), into `out`; `idle` where it rests.
 * Between two plucks the time is shared: the follow-through of one takes at most 40 % of it,
 * the coming onto the next the rest — so on each pluck's moment its pad is on its string. A
 * rake's finger stays where its rest stroke left it, on the string it plucks next.
 */
function fingerTarget(
  line: FingerLine,
  finger: Finger,
  t: number,
  idle: THREE.Vector3,
  out: THREE.Vector3,
): void {
  const list = line.plucks[finger];
  if (list.length === 0) {
    out.copy(idle);
    return;
  }
  const dir = pullOf(finger);
  // Across the board in z: toward string 0 on the guitars' side, away on the upright's.
  const zdir = dir * line.neck.side;
  const half = (s: number) => line.neck.gaugesMm[s]! / 2 + THROUGH_MM;
  const j = lastAtOrBefore(list, t, (p) => p.at);
  const prev = j >= 0 ? list[j] : null;
  const next = list[j + 1] ?? null;
  const gap = prev && next ? next.at - prev.at : Infinity;
  const follow = Math.min(FOLLOW_MS, 0.4 * gap);
  const coming = Math.min(PLANT_MS + READY_MS, 0.6 * gap);
  const plant = Math.min(PLANT_MS, coming / 2);
  // A rake: resting on its string from the rest stroke before, it plucks on from there.
  const raking =
    !!next && next.rake && !!prev && prev.rest && restOnto(line, prev.string, dir) === next.string;
  // Coming onto the next string, planted on it, then through it on its note.
  if (next && (t >= next.at - coming || (raking && t >= prev.at + follow))) {
    const side = -zdir * half(next.string);
    if (t >= next.at - plant) {
      const u = (t - (next.at - plant)) / Math.max(1e-6, plant);
      pluckPoint(line, finger, next.string, side * (1 - u), 0, out);
      return;
    }
    if (raking) {
      // Resting against it as the rest stroke left it.
      pluckPoint(line, finger, next.string, side, 0.3, out);
      return;
    }
    const ready = coming - plant;
    const u = smoother((t - (next.at - coming)) / Math.max(1e-6, ready));
    pluckPoint(line, finger, next.string, side, READY_MM * (1 - u), out);
    return;
  }
  if (prev && t < prev.at + follow) {
    const u = smoother((t - prev.at) / Math.max(1e-6, follow));
    if (prev.rest) {
      // A rest stroke comes to rest on the next string over.
      const onto = restOnto(line, prev.string, dir);
      if (onto !== prev.string) {
        pluckPoint(line, finger, prev.string, 0, 0, leaving);
        pluckPoint(line, finger, onto, -zdir * half(onto), 0.3, out);
        out.lerpVectors(leaving, out, u);
        return;
      }
    }
    pluckPoint(line, finger, prev.string, zdir * FREE_OUT * u, FREE_OUT * u, out);
    return;
  }
  // Between: back over its string, ready; long with nothing to do, relaxed.
  const after = prev ? prev.at + follow : -Infinity;
  const until = next ? next.at - coming : Infinity;
  if (until - after > IDLE_MS) {
    const into = prev ? smoother((t - after) / 250) : 1;
    const outOf = next ? smoother((until - t) / 250) : 1;
    const s =
      next && until - t < t - after
        ? next.string
        : (prev?.string ?? Math.min(3, line.neck.strings - 1));
    pluckPoint(line, finger, s, -zdir * half(s), READY_MM, out);
    // A bass's finger rests on its string meanwhile; a guitarist's relaxes over them.
    const rest = line.anchors.length
      ? pluckPoint(line, finger, s, -zdir * half(s), 0.3, leaving)
      : idle;
    out.lerp(rest, Math.min(into, outOf));
    return;
  }
  const from = prev ?? next!;
  const to = next ?? prev!;
  pluckPoint(line, finger, from.string, zdir * FREE_OUT, FREE_OUT, leaving);
  pluckPoint(line, finger, to.string, -zdir * half(to.string), READY_MM, out);
  const u = smoother((t - after) / Math.max(1, until - after));
  out.lerpVectors(leaving, out, u);
}

// ── Slap ─────────────────────────────────────────────────────────────────────

/**
 * How the picking hand plays a song: with a pick; with its fingers (p i m a, or a bass's i and
 * m with the thumb anchored); slapping (a bass's thumb and pops); or pizzicato (the upright's).
 */
export type PickMode = 'pick' | 'fingers' | 'slap' | 'pizzicato';

const modes = new WeakMap<GuitarSong, PickMode>();

/** How `song`'s picking hand plays. */
export function pickMode(song: GuitarSong): PickMode {
  let mode = modes.get(song);
  if (!mode) {
    mode =
      NECKS[song.neck].thumbAnchorMm !== undefined
        ? 'pizzicato'
        : song.strokes.some((s) => s.direction === 'slap')
          ? 'slap'
          : fingerstyle(song)
            ? 'fingers'
            : 'pick';
    modes.set(song, mode);
  }
  return mode;
}

/**
 * The slapping hand's grip, in the hand's own frame (m): the thumb straight out from the side of
 * the hand (a thumbs-up), the fingers loosely curled — the index and middle ready to hook under a
 * string.
 */
const SLAP_PADS: Record<Finger, THREE.Vector3> = {
  thumb: new THREE.Vector3(-0.1, 0.01, -0.01),
  index: new THREE.Vector3(-0.025, -0.048, -0.1),
  middle: new THREE.Vector3(-0.008, -0.052, -0.104),
  ring: new THREE.Vector3(0.01, -0.048, -0.1),
  little: new THREE.Vector3(0.026, -0.04, -0.09),
};

/**
 * The slapping hand's turn in the neck (TASK-092): its back out from the board, the thumb along
 * the strings toward the nut, the forearm coming over the body's upper edge — rolled 15° onto
 * the thumb's side (the forearm's turn that strikes) and tipped 15° up at the fingers, so the
 * curled fingers hang over the treble strings and only the thumb meets a string. Searched over
 * `hands.glb`: every pad and knuckle clears the strings and the body.
 */
const SLAP_HAND_Q = new THREE.Quaternion().setFromEuler(
  new THREE.Euler(15 * DEG, 0, 15 * DEG, 'YXZ'),
);

/**
 * The side of the thumb that strikes in a slap (TASK-092): the bony edge just past its last
 * joint, the side that faces the strings in the slapping hand (the right thumb's; in its last
 * bone's frame, m). `slapGripOf` finds it on the hand itself; this, before.
 */
const THUMB_SIDE = new THREE.Vector3(-0.0065, 0.006, -0.0065);
/** How far the thumb's striking side lies from the middle of the bone (m): its half-thickness. */
const THUMB_HALF = 0.009;

/** A slap falls from this high over its string (mm) over this long (ms), and rebounds this high. */
const SLAP = { liftMm: 10, ms: 45, reboundMm: 9, reboundMs: 55 } as const;
/** A popping finger comes under its string over this long (ms), and is away this high (mm) after. */
const HOOK_MS = 80;
const POP_AWAY = { mm: 12, ms: 60, back: 140 } as const;
/** Between strokes the thumb hovers this high over the strings (mm). */
const HOVER_LIFT = 12;

/** A grip and the hand's place from its thumb's side, solved once per hand. */
interface SlapGrip {
  bones: Record<Finger, THREE.Quaternion[]>;
  /** The hand's frame in the thumb-side frame (square to the neck): placing one places the other. */
  hold: THREE.Matrix4;
  /** Each finger's pad as the grip holds it, in the thumb-side frame (m). */
  pads: Record<Finger, THREE.Vector3>;
  /** The thumb's striking side, in its last bone's frame (m). */
  side: THREE.Vector3;
}

const slapGrips = new WeakMap<HandDriver, SlapGrip>();

/**
 * The slap grip on `drive`'s hand: the fingers closed by its own IK (`SLAP_PADS`), the hand
 * turned `SLAP_HAND_Q`, and the thumb's side that then faces the strings — found on the bone.
 */
function slapGripOf(drive: HandDriver): SlapGrip {
  const known = slapGrips.get(drive);
  if (known) return known;
  const bones = closeOn(drive, SLAP_PADS);
  // The root at the origin in its rest turn: the stage is the hand's own frame.
  const bone = drive.rig.fingers.thumb.bones[2];
  bone.updateMatrixWorld(true);
  const along = new THREE.Vector3(0, 1, 0).transformDirection(bone.matrixWorld);
  // Down onto the strings, in the hand's frame, square to the thumb.
  const down = new THREE.Vector3(0, -1, 0).applyQuaternion(SLAP_HAND_Q.clone().invert());
  down.addScaledVector(along, -down.dot(along)).normalize();
  const sideAt = bone
    .getWorldPosition(new THREE.Vector3())
    .addScaledVector(along, THUMB_SIDE.y)
    .addScaledVector(down, THUMB_HALF);
  const side = sideAt.clone().applyMatrix4(bone.matrixWorld.clone().invert());
  const hold = new THREE.Matrix4()
    .makeRotationFromQuaternion(SLAP_HAND_Q)
    .multiply(new THREE.Matrix4().makeTranslation(-sideAt.x, -sideAt.y, -sideAt.z));
  const pads = Object.fromEntries(
    FINGERS.map((f) => {
      const chain = drive.rig.fingers[f];
      return [f, chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld).applyMatrix4(hold)];
    }),
  ) as Record<Finger, THREE.Vector3>;
  const grip = { bones, hold, pads, side };
  slapGrips.set(drive, grip);
  return grip;
}

/** A point of the thumb side's path (the neck's frame, mm) at `at`, and how it comes there. */
interface SlapKey {
  at: number;
  x: number;
  y: number;
  z: number;
  /** "fall" accelerates into it, "rise" decelerates into it, "move" eases (with an arc), "hold" stays. */
  ease: 'fall' | 'rise' | 'move' | 'hold';
}

/** A pop (or a ghost hooked as one): its finger, string, onset, and whether it pulls the string. */
interface Pop {
  at: number;
  string: number;
  finger: Finger;
  pulls: boolean;
}

/** The slapping hand's part of a song: the thumb side's path, the pops. */
export interface SlapLine {
  neck: Neck;
  keys: SlapKey[];
  /** Each finger's pops, sorted. */
  popsBy: Record<Finger, Pop[]>;
  loopMs: number;
}

const slapLines = new WeakMap<GuitarSong, WeakMap<HandDriver, SlapLine>>();

/** Where finger `finger`'s pad hooks under string `s` for a pop, pulled `pull` mm up (mm). */
function hookPoint(neck: Neck, s: number, pull: number, out: THREE.Vector3): THREE.Vector3 {
  const x = slapX(neck);
  const at = stringPoint(neck, s, x);
  return out.set(x, at[1] - neck.gaugesMm[s]! / 2 + pull, at[2]);
}

/** The slapping hand's line for `song` on `drive`'s hand (made once, kept). */
export function slapLine(song: GuitarSong, drive: HandDriver): SlapLine {
  let known = slapLines.get(song);
  if (!known) slapLines.set(song, (known = new WeakMap()));
  const found = known.get(drive);
  if (found) return found;
  const neck = NECKS[song.neck];
  const grip = slapGripOf(drive);
  const x = slapX(neck);
  const top = (s: number) => stringPoint(neck, s, x)[1] + neck.gaugesMm[s]! / 2;
  const keys: SlapKey[] = [];
  const pops: Pop[] = [];
  // The hand for a pop: where its thumb's side must be for its finger to hook the string —
  // solved once per finger and string, by the finger itself.
  const hooked = new Map<string, THREE.Vector3>();
  const hookPlace = (finger: Finger, s: number): THREE.Vector3 => {
    const known = hooked.get(`${finger}:${s}`);
    if (known) return known;
    const want = hookPoint(neck, s, POP.mm, new THREE.Vector3()).multiplyScalar(MM);
    const place = new THREE.Vector3(x, top(0) + HOVER_LIFT, stringZ(neck, 0, x)).multiplyScalar(MM);
    const at = new THREE.Matrix4();
    const tip = new THREE.Vector3();
    for (let iter = 0; iter < 12; iter++) {
      holdTool(drive, at.makeTranslation(place.x, place.y, place.z), grip.hold, grip.bones);
      reach(drive, finger, want, tip);
      const short = want.clone().sub(tip);
      if (short.length() < 0.0002) break;
      // The hand goes where the finger cannot: never down into the strings.
      place.add(short.multiplyScalar(0.8));
      place.y = Math.max(place.y, (top(0) + 2) * MM);
    }
    const out = place.divideScalar(MM);
    hooked.set(`${finger}:${s}`, out);
    return out;
  };
  // Each stroke's own stretch — coming in, on its onset, going out — the time between
  // neighbours shared out when they come closer than their stretches.
  const events = song.strokes
    .filter((stroke) => stroke.strings.length > 0)
    .map((stroke) => {
      const finger = BY[stroke.by] ?? 'index';
      const thumb = finger === 'thumb';
      return {
        at: stroke.hits[0] ?? stroke.at,
        s: stroke.strings[0],
        finger,
        thumb,
        pulls: stroke.direction === 'pop',
        pre: thumb ? SLAP.ms : POP.ms + HOOK_MS,
        post: thumb ? SLAP.reboundMs : POP_AWAY.ms,
      };
    })
    .sort((a, b) => a.at - b.at);
  for (let i = 0; i + 1 < events.length; i++) {
    const a = events[i]!;
    const b = events[i + 1]!;
    const room = 0.9 * (b.at - a.at);
    if (a.post + b.pre > room) {
      const k = room / (a.post + b.pre);
      a.post *= k;
      b.pre *= k;
    }
  }
  for (const e of events) {
    if (e.thumb) {
      // A slap (or a ghost the thumb strikes): down onto the string on its onset, and up off it.
      const z = stringZ(neck, e.s!, x);
      keys.push(
        { at: e.at - e.pre, x, y: top(e.s!) + SLAP.liftMm, z, ease: 'move' },
        { at: e.at, x, y: top(e.s!), z, ease: 'fall' },
        { at: e.at + e.post, x, y: top(e.s!) + SLAP.reboundMm, z, ease: 'rise' },
      );
      continue;
    }
    // A pop (or a ghost the finger hooks): the hand where its finger reaches under the string,
    // held there through the pull, and up and away after.
    pops.push({ at: e.at, string: e.s!, finger: e.finger, pulls: e.pulls });
    const p = hookPlace(e.finger, e.s!);
    keys.push(
      { at: e.at - e.pre, x: p.x, y: p.y, z: p.z, ease: 'move' },
      { at: e.at, x: p.x, y: p.y, z: p.z, ease: 'hold' },
      { at: e.at + e.post, x: p.x, y: p.y + POP_AWAY.mm, z: p.z, ease: 'rise' },
    );
  }
  // (Keys at one moment: the later stroke's.)
  const kept: SlapKey[] = [];
  for (const key of keys) {
    if (kept.length && key.at <= kept[kept.length - 1]!.at) kept.pop();
    kept.push(key);
  }
  const popsBy = Object.fromEntries(FINGERS.map((f) => [f, [] as Pop[]])) as Record<Finger, Pop[]>;
  for (const pop of pops) popsBy[pop.finger].push(pop);
  for (const f of FINGERS) popsBy[f].sort((a, b) => a.at - b.at);
  const line: SlapLine = { neck, keys: kept, popsBy, loopMs: song.loopMs };
  known.set(drive, line);
  return line;
}

/** The thumb side's place at `t` (ms within the loop) on `line`'s path (mm), into `out`. */
function slapAt(line: SlapLine, t: number, out: THREE.Vector3): THREE.Vector3 {
  const keys = line.keys;
  const neck = line.neck;
  if (keys.length === 0) {
    const x = slapX(neck);
    const at = stringPoint(neck, 0, x);
    return out.set(x, at[1] + HOVER_LIFT, at[2]);
  }
  const i = lastAtOrBefore(keys, t, (k) => k.at);
  if (i < 0) return out.set(keys[0]!.x, keys[0]!.y, keys[0]!.z);
  const a = keys[i]!;
  const b = keys[i + 1];
  if (!b) return out.set(a.x, a.y, a.z);
  const u = (t - a.at) / Math.max(1e-6, b.at - a.at);
  const s = b.ease === 'fall' ? u * u : b.ease === 'rise' ? 1 - (1 - u) * (1 - u) : smoother(u);
  out.set(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
  if (b.ease === 'move') {
    // Over from one to the next, in a low arc — higher the longer it has.
    out.y += Math.sin(Math.PI * u) * Math.min(HOVER_LIFT, Math.max(0, (b.at - a.at) * 0.03));
  }
  return out;
}

/**
 * A popping finger's pad at `t` (the neck's frame, mm), into `out` — or `false` while it rests
 * in the grip: under its string as the pop comes, pulling it up and away from the board to its
 * onset (`POP`), letting it go there, up and away after.
 */
function popTarget(
  line: SlapLine,
  finger: Finger,
  t: number,
  grip: THREE.Vector3,
  out: THREE.Vector3,
): boolean {
  const list = line.popsBy[finger];
  if (list.length === 0) return false;
  const i = lastAtOrBefore(list, t + POP.ms + HOOK_MS, (p) => p.at);
  const pop = i >= 0 ? list[i] : null;
  if (!pop) return false;
  const neck = line.neck;
  const hookAt = pop.at - POP.ms;
  if (t < hookAt - HOOK_MS || t > pop.at + POP_AWAY.ms + POP_AWAY.back) return false;
  if (t < hookAt) {
    // Coming under the string from the grip.
    const u = smoother((t - (hookAt - HOOK_MS)) / HOOK_MS);
    hookPoint(neck, pop.string, 0, out);
    out.lerpVectors(grip, out, u);
    return true;
  }
  if (t <= pop.at) {
    // Pulling it up: the string follows (`strings.ts`, the same `POP`).
    const pull = pop.pulls ? popPull(pop.at, t) : 0;
    hookPoint(neck, pop.string, pull, out);
    return true;
  }
  // Let go: on up and away, then back into the grip.
  hookPoint(neck, pop.string, pop.pulls ? POP.mm : 0, out);
  if (t <= pop.at + POP_AWAY.ms) {
    const u = smoother((t - pop.at) / POP_AWAY.ms);
    out.y += POP_AWAY.mm * u;
    out.z -= 4 * neck.side * u;
    return true;
  }
  out.y += POP_AWAY.mm;
  out.z -= 4 * neck.side;
  out.lerp(grip, smoother((t - pop.at - POP_AWAY.ms) / POP_AWAY.back));
  return true;
}

// ── Posing ───────────────────────────────────────────────────────────────────

/** What the picking hand did at a frame (the tests' window). */
export interface PickReport {
  /** How it plays (`pickMode`); none with nothing to play. */
  mode: PickMode | null;
  /** The pick's tip (the neck's frame, mm). */
  tip: number[];
  /** Each finger's pad (the neck's frame, mm). */
  pads: Record<Finger, number[]>;
  /**
   * Each finger's side (the neck's frame, mm): what a pizzicato plucks with (`FINGER_SIDE`) —
   * the thumb's, what a slap strikes with (`THUMB_SIDE`).
   */
  sides: Record<Finger, number[]>;
  /** The palm's edge (the neck's frame, mm): on the strings by the saddle for a palm mute. */
  palm: number[];
}

/** `into` set to (x, y, z), in place: a report is written every frame, never made anew. */
function put(into: number[], x: number, y: number, z: number): void {
  into[0] = x;
  into[1] = y;
  into[2] = z;
}
const handTurn = new THREE.Quaternion();
const unrest = new THREE.Quaternion();

export const pickReport = (): PickReport => ({
  mode: null,
  tip: [0, 0, 0],
  pads: Object.fromEntries(FINGERS.map((f) => [f, [0, 0, 0]])) as Record<Finger, number[]>,
  sides: Object.fromEntries(FINGERS.map((f) => [f, [0, 0, 0]])) as Record<Finger, number[]>,
  palm: [0, 0, 0],
});

const frame = new THREE.Matrix4();
const neckInverse = new THREE.Matrix4();
const tipNeck = new THREE.Vector3();
const idle = new THREE.Vector3();
const place = [0, 0, 0];
const thumbSide = new THREE.Vector3();
const gripPad = new THREE.Vector3();

/**
 * Pose `drive`'s hand (the right) for `t` (ms on the song's clock) of `song`, on the neck at
 * `neckWorld`: on the pick — whose stage matrix goes into `pickOut` — plucking, slapping or
 * playing pizzicato. `report` filled. Returns whether the pick is in hand.
 */
export function posePickingHand(
  song: GuitarSong,
  t: number,
  drive: HandDriver,
  neckWorld: THREE.Matrix4,
  pickOut: THREE.Matrix4,
  report?: PickReport,
): boolean {
  const { rig } = drive;
  neckInverse.copy(neckWorld).invert();
  const mode = pickMode(song);
  if (mode === 'slap') {
    const line = slapLine(song, drive);
    const grip = slapGripOf(drive);
    const at = inLoop(t, line.loopMs);
    // The hand from its thumb's side: placing one places the other.
    slapAt(line, at, thumbSide).multiplyScalar(MM);
    frame.makeTranslation(thumbSide.x, thumbSide.y, thumbSide.z).premultiply(neckWorld);
    holdTool(drive, frame, grip.hold, grip.bones);
    for (const finger of FINGERS) {
      if (finger === 'thumb') continue;
      gripPad.copy(grip.pads[finger]).add(thumbSide).divideScalar(MM);
      if (!popTarget(line, finger, at, gripPad, goal)) continue;
      reach(drive, finger, goal.multiplyScalar(MM).applyMatrix4(neckWorld), pad);
    }
    rig.root.updateMatrixWorld(true);
    if (report) {
      report.mode = song.strokes.length ? 'slap' : null;
      reportFingers(drive, report);
    }
    reportPalm(drive, report);
    return false;
  }
  if (mode !== 'pick') {
    const line = fingerLine(song, drive);
    const at = inLoop(t, line.loopMs);
    place[0] = springAt(line.hx, at, WRIST_OMEGA);
    place[1] = springAt(line.hy, at, WRIST_OMEGA);
    place[2] = springAt(line.hz, at, WRIST_OMEGA);
    placeFingerHand(drive, place, neckWorld, line.q);
    for (const finger of FINGERS) {
      const solve = drive.fingers[finger];
      if (finger === 'thumb' && line.anchors.length) {
        // A bass's thumb rests where it anchors.
        reach(drive, finger, anchorAt(line, at, goal).applyMatrix4(neckWorld), pad);
        continue;
      }
      idle.copy(solve.relaxed).applyMatrix4(rig.root.matrixWorld).applyMatrix4(neckInverse);
      if (line.anchors.length) onTheStrings(line.neck, idle);
      fingerTarget(line, finger, at, idle, goal);
      goal.applyMatrix4(neckWorld);
      // A pizzicato's fingers pluck with their sides; the idle ones simply curl.
      reachWith(drive, finger, goal, line.side && line.plucks[finger].length > 0, pad);
    }
    rig.root.updateMatrixWorld(true);
    if (report) {
      report.mode = mode;
      reportFingers(drive, report);
    }
    reportPalm(drive, report);
    return false;
  }
  const line = pickLine(song);
  pickFrame(line, t, frame, tipNeck);
  pickOut.multiplyMatrices(neckWorld, frame);
  // The hand from the pick: placing one places the other.
  holdTool(drive, pickOut, HOLD, gripOf(drive));
  if (report) {
    report.mode = song.strokes.length ? 'pick' : null;
    put(report.tip, tipNeck.x, tipNeck.y, tipNeck.z);
    reportFingers(drive, report);
  }
  reportPalm(drive, report);
  return true;
}

/** Each finger's pad and side where the hand is now, into the report (the neck's frame, mm). */
function reportFingers(drive: HandDriver, report: PickReport): void {
  for (const finger of FINGERS) {
    const chain = drive.rig.fingers[finger];
    pad.copy(chain.pad).applyMatrix4(chain.bones[2].matrixWorld).applyMatrix4(neckInverse);
    put(report.pads[finger], pad.x / MM, pad.y / MM, pad.z / MM);
    sideOf(drive, finger, pad).applyMatrix4(neckInverse);
    put(report.sides[finger], pad.x / MM, pad.y / MM, pad.z / MM);
  }
}

/** The palm's edge where the hand is now, into the report (the neck's frame, mm). */
function reportPalm(drive: HandDriver, report?: PickReport): void {
  if (!report) return;
  // The armature's root carries the model's rest turn: the hand's own frame is the root's
  // without it.
  const { rig } = drive;
  hand.compose(
    rig.root.position,
    handTurn.copy(rig.root.quaternion).multiply(unrest.copy(drive.rest).invert()),
    one,
  );
  pad.copy(PALM_EDGE).applyMatrix4(hand);
  if (rig.root.parent) pad.applyMatrix4(rig.root.parent.matrixWorld);
  pad.applyMatrix4(neckInverse);
  put(report.palm, pad.x / MM, pad.y / MM, pad.z / MM);
}

/** For the tests: the muted guitar's palm rests this far over its strings (mm). */
export const PALM_LIFT_MM = MUTE_PALM_LIFT;

/**
 * ⛔ **A held instrument and its hands** (Phase M14.2: the brass first, TASK-959): each hand where
 * the model says its wrist sits (`hand_L`, `hand_R`, turned from the keyboard hand's frame), each
 * finger on what it presses now — a valve's button, riding down with it — else where it rests
 * (`f_<L|R>_<finger>`), else over the part it presses next; a pressed part goes down its travel
 * and comes back; a trombone's slide glides to each note's position as the note before it ends.
 * A pure function of the song's moment, as the keys are.
 */
import * as THREE from 'three';

import type { TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { reach, type HandDriver } from '../hands/pose';
import { FINGERS, type Finger, type Side } from '../hands/rig';

/** How far a pressed valve goes down (m), how long it takes, and how long it takes to come back (ms). */
export const PRESS = { travel: 0.012, attackMs: 22, releaseMs: 40 } as const;
/** A trombone's slide, first position to seventh (m: `art/blender/brass/trombone.py`). */
export const SLIDE_TRAVEL = 0.53;
/** How long the slide takes to reach the next position, at most (ms). */
const GLIDE_MS = 90;
/** How high a finger hovers over the part it presses next (m). */
const HOVER = 0.007;
/** How far over its valves a valve hand's relaxed fingertips sit (m): a little curl to press. */
const OVER_VALVES = 0.012;

/** The finger on each valve: the index on the first, the middle on the second, the ring on the third. */
const VALVE_FINGERS: readonly Finger[] = ['index', 'middle', 'ring'];

const SIDES: Record<Side, 'L' | 'R'> = { left: 'L', right: 'R' };

/** The parts of a held model the stage reads. */
export interface HeldModel {
  frames: Partial<Record<Side, THREE.Object3D>>;
  /** Where each finger rests, by `<side>_<finger>` (`right_thumb`). */
  rests: Map<string, THREE.Object3D>;
  /** Each part a finger presses (`valve_1` …): its node, where it rests, its contact. */
  presses: Map<string, { node: THREE.Object3D; base: THREE.Vector3; contact: THREE.Object3D }>;
  /** A trombone's slide, where it rests (first position). */
  slide: { node: THREE.Object3D; base: THREE.Vector3 } | null;
  /** ⛔ The hand on the valves: the one whose wrist the model sets nearest them. */
  valveSide: Side | null;
}

/** The held parts under `root`, or none (an instrument not held). */
export function heldOf(root: THREE.Object3D): HeldModel | null {
  const frames: HeldModel['frames'] = {};
  for (const side of ['left', 'right'] as const) {
    const frame = root.getObjectByName(`hand_${SIDES[side]}`);
    if (frame) frames[side] = frame;
  }
  if (!frames.left && !frames.right) return null;
  const rests = new Map<string, THREE.Object3D>();
  const presses: HeldModel['presses'] = new Map();
  root.traverse((node) => {
    const rest = /^f_([LR])_(thumb|index|middle|ring|little)$/.exec(node.name);
    if (rest) rests.set(`${rest[1] === 'L' ? 'left' : 'right'}_${rest[2]}`, node);
    if (/^valve_\d$/.test(node.name)) {
      const contact = root.getObjectByName(`c_${node.name}`);
      if (contact) presses.set(node.name, { node, base: node.position.clone(), contact });
    }
  });
  const slideNode = root.getObjectByName('slide');
  const slide = slideNode ? { node: slideNode, base: slideNode.position.clone() } : null;
  // The valve hand: the frame nearest the valves' middle.
  let valveSide: Side | null = null;
  if (presses.size) {
    root.updateMatrixWorld(true);
    const middle = new THREE.Vector3();
    for (const { contact } of presses.values()) middle.add(contact.getWorldPosition(scratch));
    middle.divideScalar(presses.size);
    let best = Infinity;
    for (const side of ['left', 'right'] as const) {
      const frame = frames[side];
      if (!frame) continue;
      const d = frame.getWorldPosition(scratch).distanceTo(middle);
      if (d < best) {
        best = d;
        valveSide = side;
      }
    }
  }
  return { frames, rests, presses, slide, valveSide };
}

/** Each valve hand's wrist, worked out once per hand (its size is the rig's). */
const wrists = new WeakMap<HandDriver, Map<HeldModel, THREE.Vector3>>();

/**
 * ⛔ Where the valve hand's wrist sits (TASK-959): turned as the model turns it, and placed so each
 * finger's relaxed tip lies just over its own valve — the index over the first, the middle the
 * second, the ring the third — as the pads place a hand over the pads it plays (`pads/pose.ts`).
 */
function valveWrist(model: HeldModel, drive: HandDriver, turn: THREE.Quaternion): THREE.Vector3 {
  let known = wrists.get(drive);
  if (!known) {
    known = new Map();
    wrists.set(drive, known);
  }
  const cached = known.get(model);
  if (cached) return cached;
  const sum = new THREE.Vector3();
  let count = 0;
  VALVE_FINGERS.forEach((finger, i) => {
    const press = model.presses.get(`valve_${i + 1}`);
    if (!press) return;
    // The button where it rests, up: the press's own travel taken back out.
    const button = press.contact.getWorldPosition(new THREE.Vector3());
    button.y += press.base.y - press.node.position.y;
    const tip = drive.fingers[finger].relaxed.clone().applyQuaternion(turn);
    sum.add(button.sub(tip).add(new THREE.Vector3(0, OVER_VALVES, 0)));
    count += 1;
  });
  const wrist = count ? sum.divideScalar(count) : new THREE.Vector3();
  known.set(model, wrist);
  return wrist;
}

/** One press: a part, the finger on it, from when to when (ms on the song's clock). */
export interface HeldPress {
  part: string;
  side: Side;
  finger: Finger;
  on: number;
  off: number;
}

/** A slide's note: its position (0 first … 1 seventh), from when to when. */
export interface HeldSlide {
  at: number;
  on: number;
  off: number;
}

export interface HeldSong {
  presses: HeldPress[];
  slides: HeldSlide[];
}

const fingerOf = (n: number): Finger => FINGERS[Math.min(5, Math.max(1, n)) - 1]!;

/** The plan's touches at `bpm` as the held instrument's song. */
export function heldSong(touches: readonly TouchEvent[], bpm: number): HeldSong {
  const ms = msPerTick(bpm);
  const presses: HeldPress[] = [];
  const slides: HeldSlide[] = [];
  for (const t of touches) {
    const on = t.startTick * ms;
    const off = (t.startTick + Math.max(1, t.lenTicks)) * ms;
    if (t.action === 'slide') slides.push({ at: t.at, on, off });
    else presses.push({ part: t.part, side: t.hand, finger: fingerOf(t.finger), on, off });
  }
  presses.sort((a, b) => a.on - b.on);
  slides.sort((a, b) => a.on - b.on);
  return { presses, slides };
}

const smooth = (x: number) => x * x * (3 - 2 * x);

/** How far down `part` is at `t` (0 up – 1 down): down by each note that presses it, then up. */
export function pressAt(song: HeldSong, part: string, t: number): number {
  let most = 0;
  for (const p of song.presses) {
    if (p.part !== part || p.on - PRESS.attackMs > t) continue;
    const down = smooth(Math.min(1, (t - (p.on - PRESS.attackMs)) / PRESS.attackMs));
    const up = t < p.off ? 1 : 1 - smooth(Math.min(1, (t - p.off) / PRESS.releaseMs));
    most = Math.max(most, Math.min(down, up));
  }
  return most;
}

/** Where the slide is at `t` (0 first – 1 seventh): each note's, glided to as the one before ends. */
export function slideAt(song: HeldSong, t: number): number {
  const s = song.slides;
  if (s.length === 0) return 0;
  let i = -1;
  for (let k = 0; k < s.length; k++) if (s[k]!.on <= t) i = k;
  const next = s[i + 1];
  const here = i >= 0 ? s[i]!.at : (next?.at ?? 0);
  if (!next) return here;
  const glide = Math.min(GLIDE_MS, Math.max(1, next.on - (i >= 0 ? s[i]!.on : -Infinity)));
  const u = (t - (next.on - glide)) / glide;
  if (u <= 0) return here;
  return here + (next.at - here) * smooth(Math.min(1, u));
}

/** The finger on `side` pressing something at `t`, and what: the press, or none. */
function pressing(song: HeldSong, side: Side, finger: Finger, t: number): HeldPress | null {
  for (const p of song.presses) {
    if (p.side === side && p.finger === finger && p.on - PRESS.attackMs <= t && t < p.off) return p;
  }
  return null;
}

/** The part `side`'s `finger` presses next after `t`, else the one it pressed last. */
function nextPart(song: HeldSong, side: Side, finger: Finger, t: number): string | null {
  let last: string | null = null;
  for (const p of song.presses) {
    if (p.side !== side || p.finger !== finger) continue;
    if (p.on >= t) return p.part;
    last = p.part;
  }
  return last;
}

const DOWN = new THREE.Vector3(0, -1, 0);
const scratch = new THREE.Vector3();
const out = new THREE.Vector3();
const frameQ = new THREE.Quaternion();

/** Every pressed part and the slide at `t` (`song` none: at rest). */
export function placeHeld(model: HeldModel, song: HeldSong | null, t: number | null): void {
  for (const [part, { node, base }] of model.presses) {
    const down = song && t !== null ? pressAt(song, part, t) : 0;
    node.position.copy(base).addScaledVector(DOWN, PRESS.travel * down);
  }
  if (model.slide) {
    const at = song && t !== null ? slideAt(song, t) : 0;
    // Out along the instrument: Blender's +y is glTF's −z.
    model.slide.node.position.copy(model.slide.base);
    model.slide.node.position.z -= SLIDE_TRAVEL * at;
  }
}

/** Both hands at `t`: each wrist on its frame, each finger on its press, its rest or its next part. */
export function poseHeld(
  model: HeldModel,
  song: HeldSong | null,
  t: number | null,
  drivers: { right: HandDriver; left: HandDriver },
): void {
  for (const side of ['left', 'right'] as const) {
    const frame = model.frames[side];
    if (!frame) continue;
    const drive = drivers[side];
    const { rig } = drive;
    frame.updateWorldMatrix(true, false);
    frame.getWorldQuaternion(frameQ);
    rig.root.quaternion.copy(frameQ).multiply(drive.rest);
    if (side === model.valveSide)
      rig.root.position.copy(valveWrist(model, drive, rig.root.quaternion));
    else frame.getWorldPosition(rig.root.position);
    rig.root.updateMatrixWorld(true);
    for (const finger of FINGERS) {
      const now = song && t !== null ? pressing(song, side, finger, t) : null;
      const target = targetFor(model, song, t, side, finger, now);
      if (!target) {
        // Nothing of its own: relaxed in the hand.
        out.copy(drive.fingers[finger].relaxed).applyMatrix4(rig.root.matrixWorld);
        reach(drive, finger, out, scratch);
        continue;
      }
      reach(drive, finger, target, scratch);
    }
    rig.root.updateMatrixWorld(true);
  }
}

function targetFor(
  model: HeldModel,
  song: HeldSong | null,
  t: number | null,
  side: Side,
  finger: Finger,
  now: HeldPress | null,
): THREE.Vector3 | null {
  if (now) {
    const press = model.presses.get(now.part);
    if (press) return press.contact.getWorldPosition(new THREE.Vector3());
  }
  const rest = model.rests.get(`${side}_${finger}`);
  if (rest) return rest.getWorldPosition(new THREE.Vector3());
  const part = song && t !== null ? nextPart(song, side, finger, t) : null;
  const press = part ? model.presses.get(part) : null;
  if (press)
    return press.contact.getWorldPosition(new THREE.Vector3()).add(new THREE.Vector3(0, HOVER, 0));
  return null;
}

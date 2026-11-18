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
/** How far a woodwind's key closes onto its tone hole (m): a pad's travel, an open hole none. */
export const KEY_TRAVEL = 0.0025;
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
  /**
   * Each part a finger presses (`valve_1`, a woodwind's `wkey_l1` …): its node, where it rests,
   * its contact, and how far it goes (along its own −y, out of the body: a key closes inward).
   */
  presses: Map<
    string,
    { node: THREE.Object3D; base: THREE.Vector3; contact: THREE.Object3D; travel: number }
  >;
  /**
   * A slide, where it rests (`at` 0) and the way it goes to `at` 1: a trombone's out to seventh
   * position, a pan flute's pipes carried past the mouth (TASK-958) — the model's `slide_end`
   * marks the far end; without one, the trombone's travel.
   */
  slide: { node: THREE.Object3D; base: THREE.Vector3; travel: THREE.Vector3 } | null;
  /**
   * What goes part of the slide's way (`stretch_<k>_<n>`: k nths of it) — a bellows' folds,
   * spread evenly as it opens.
   */
  stretches: { node: THREE.Object3D; base: THREE.Vector3; share: number }[];
  /** ⛔ The hand on the valves: the one whose wrist the model sets nearest them. */
  valveSide: Side | null;
  /**
   * ⛔ The hands that go to what they press (the model's `moves_L`, `moves_R`): an accordion's
   * right hand along its keys, a harpist's along the strings (TASK-953, TASK-955) — each chord's
   * fingers' relaxed tips on its parts, glided to as it comes.
   */
  moving: Partial<Record<Side, true>>;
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
    if (/^(valve_\d|wkey_\w+)$/.test(node.name)) {
      const contact = root.getObjectByName(`c_${node.name}`);
      const travel = node.name.startsWith('valve_') ? PRESS.travel : KEY_TRAVEL;
      if (contact) presses.set(node.name, { node, base: node.position.clone(), contact, travel });
    }
  });
  const slideNode = root.getObjectByName('slide');
  const slideEnd = root.getObjectByName('slide_end');
  const slide = slideNode
    ? {
        node: slideNode,
        base: slideNode.position.clone(),
        // Out along the instrument: Blender's +y is glTF's −z.
        travel: slideEnd
          ? slideEnd.position.clone().sub(slideNode.position)
          : new THREE.Vector3(0, 0, -SLIDE_TRAVEL),
      }
    : null;
  // The valve hand: the frame nearest the valves' middle (a brass instrument's; none on a woodwind).
  let valveSide: Side | null = null;
  const valves = [...presses].filter(([name]) => name.startsWith('valve_'));
  if (valves.length) {
    root.updateMatrixWorld(true);
    const middle = new THREE.Vector3();
    for (const [, { contact }] of valves) middle.add(contact.getWorldPosition(scratch));
    middle.divideScalar(valves.length);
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
  const stretches: HeldModel['stretches'] = [];
  root.traverse((node) => {
    const fold = /^stretch_(\d+)_(\d+)$/.exec(node.name);
    if (fold)
      stretches.push({
        node,
        base: node.position.clone(),
        share: Number(fold[1]) / Number(fold[2]),
      });
  });
  const moving: HeldModel['moving'] = {};
  for (const side of ['left', 'right'] as const)
    if (root.getObjectByName(`moves_${SIDES[side]}`)) moving[side] = true;
  return { frames, rests, presses, slide, stretches, valveSide, moving };
}

/** Each valve hand's wrist, worked out once per hand (its size is the rig's). */
const wrists = new WeakMap<HandDriver, Map<HeldModel, THREE.Vector3>>();

/** Each resting hand's wrist, worked out once per hand and side. */
const restWrists = new WeakMap<HandDriver, Map<HeldModel, THREE.Vector3 | null>>();

/**
 * ⛔ Where a hand with its fingers' rests sits (a woodwind's both, TASK-958): turned as the model
 * turns it, placed so each finger's relaxed tip lies on its rest — none with fewer than three.
 */
function restWrist(
  frame: THREE.Object3D,
  model: HeldModel,
  side: Side,
  drive: HandDriver,
  turn: THREE.Quaternion,
): THREE.Vector3 | null {
  let known = restWrists.get(drive);
  if (!known) {
    known = new Map();
    restWrists.set(drive, known);
  }
  if (known.has(model)) return known.get(model)!;
  const sum = new THREE.Vector3();
  let count = 0;
  for (const finger of FINGERS) {
    const rest = model.rests.get(`${side}_${finger}`);
    if (!rest) continue;
    const tip = drive.fingers[finger].relaxed.clone().applyQuaternion(turn);
    sum.add(rest.getWorldPosition(new THREE.Vector3()).sub(tip));
    count += 1;
  }
  // ⛔ Kept in the frame's own space: a frame that moves (the trombone's slide) takes it along.
  const wrist = count >= 3 ? frame.worldToLocal(sum.divideScalar(count)) : null;
  known.set(model, wrist);
  return wrist;
}

/**
 * ⛔ Where the valve hand's wrist sits (TASK-959): turned as the model turns it, and placed so each
 * finger's relaxed tip lies just over its own valve — the index over the first, the middle the
 * second, the ring the third — as the pads place a hand over the pads it plays (`pads/pose.ts`).
 */
function valveWrist(
  frame: THREE.Object3D,
  model: HeldModel,
  drive: HandDriver,
  turn: THREE.Quaternion,
): THREE.Vector3 {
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
  const wrist = frame.worldToLocal(count ? sum.divideScalar(count) : new THREE.Vector3());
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

/**
 * A slide's note: its position (0 first … 1 seventh), from when to when — or a bellows' place
 * (`even`: moved to at an even pace from the one before, as bellows breathe).
 */
export interface HeldSlide {
  at: number;
  on: number;
  off: number;
  even?: true;
}

export interface HeldSong {
  presses: HeldPress[];
  slides: HeldSlide[];
}

const fingerOf = (n: number): Finger => FINGERS[Math.min(5, Math.max(1, n)) - 1]!;

/** How long a moving hand takes to reach its next chord, at most (ms). */
export const REACH_MS = 140;

/** Each side's presses grouped by their moment: a moving hand's chords. */
const chordCache = new WeakMap<HeldSong, Partial<Record<Side, HeldPress[][]>>>();

function chordsOf(song: HeldSong, side: Side): HeldPress[][] {
  let known = chordCache.get(song);
  if (!known) {
    known = {};
    chordCache.set(song, known);
  }
  const have = known[side];
  if (have) return have;
  const chords: HeldPress[][] = [];
  for (const p of song.presses) {
    if (p.side !== side) continue;
    const last = chords[chords.length - 1];
    if (last && Math.abs(last[0]!.on - p.on) < 1) last.push(p);
    else chords.push([p]);
  }
  known[side] = chords;
  return chords;
}

/** Where a moving hand's wrist sits for `chord`: each finger's relaxed tip on its part. */
function chordWrist(
  model: HeldModel,
  chord: readonly HeldPress[],
  drive: HandDriver,
  turn: THREE.Quaternion,
  out: THREE.Vector3,
): THREE.Vector3 {
  out.set(0, 0, 0);
  // ⛔ The thumb weighs most: it reaches least of the five, the long fingers stretch or curl.
  let count = 0;
  for (const p of chord) {
    const press = model.presses.get(p.part);
    if (!press) continue;
    const tip = drive.fingers[p.finger].relaxed.clone().applyQuaternion(turn);
    const weight = p.finger === 'thumb' ? 3 : 1;
    out.addScaledVector(press.contact.getWorldPosition(new THREE.Vector3()).sub(tip), weight);
    count += weight;
  }
  return count ? out.divideScalar(count) : out;
}

const fromWrist = new THREE.Vector3();
const toWrist = new THREE.Vector3();

/**
 * A moving hand's wrist at `t`: on the chord it plays, gliding to the next over its last
 * `REACH_MS` before it is pressed — none before the hand's first or without a song.
 */
function movingWrist(
  model: HeldModel,
  song: HeldSong,
  t: number,
  side: Side,
  drive: HandDriver,
  turn: THREE.Quaternion,
): THREE.Vector3 | null {
  const chords = chordsOf(song, side);
  if (chords.length === 0) return null;
  let i = -1;
  for (let k = 0; k < chords.length; k++) if (chords[k]![0]!.on - PRESS.attackMs <= t) i = k;
  const here = chords[Math.max(0, i)]!;
  chordWrist(model, here, drive, turn, fromWrist);
  const next = chords[i + 1];
  if (!next || i < 0) return fromWrist.clone();
  const arrive = next[0]!.on - PRESS.attackMs;
  const glide = Math.min(REACH_MS, Math.max(1, arrive - here[0]!.on));
  const u = (t - (arrive - glide)) / glide;
  if (u <= 0) return fromWrist.clone();
  chordWrist(model, next, drive, turn, toWrist);
  return fromWrist.clone().lerp(toWrist, smooth(Math.min(1, u)));
}

/** The plan's touches at `bpm` as the held instrument's song. */
export function heldSong(touches: readonly TouchEvent[], bpm: number): HeldSong {
  const ms = msPerTick(bpm);
  const presses: HeldPress[] = [];
  const slides: HeldSlide[] = [];
  for (const t of touches) {
    const on = t.startTick * ms;
    const off = (t.startTick + Math.max(1, t.lenTicks)) * ms;
    if (t.action === 'slide') slides.push({ at: t.at, on, off });
    // Bellows breathing, a bow drawn (TASK-957): evenly from one place to the next.
    else if (t.action === 'bellows' || t.action === 'bow')
      slides.push({ at: t.at, on, off, even: true });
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
  // Bellows: evenly from this place to the next.
  if (next.even && i >= 0) return here + ((next.at - here) * (t - s[i]!.on)) / (next.on - s[i]!.on);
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
const inward = new THREE.Vector3();
const scratch = new THREE.Vector3();
const out = new THREE.Vector3();
const frameQ = new THREE.Quaternion();

/** Every pressed part and the slide at `t` (`song` none: at rest). */
export function placeHeld(model: HeldModel, song: HeldSong | null, t: number | null): void {
  for (const [part, { node, base, travel }] of model.presses) {
    const down = song && t !== null ? pressAt(song, part, t) : 0;
    // In along the part's own −y: a valve straight down, a woodwind's key into the body.
    inward.copy(DOWN).applyQuaternion(node.quaternion);
    node.position.copy(base).addScaledVector(inward, travel * down);
  }
  if (model.slide) {
    const at = song && t !== null ? slideAt(song, t) : 0;
    model.slide.node.position.copy(model.slide.base).addScaledVector(model.slide.travel, at);
    for (const { node, base, share } of model.stretches)
      node.position.copy(base).addScaledVector(model.slide.travel, at * share);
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
    const moved =
      model.moving[side] && song && t !== null
        ? movingWrist(model, song, t, side, drive, rig.root.quaternion)
        : null;
    const placed = moved
      ? null
      : side === model.valveSide
        ? valveWrist(frame, model, drive, rig.root.quaternion)
        : restWrist(frame, model, side, drive, rig.root.quaternion);
    if (moved) rig.root.position.copy(moved);
    else if (placed) rig.root.position.copy(frame.localToWorld(placed.clone()));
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
  if (!press) return null;
  // Over it along its own outward normal.
  const normal = new THREE.Vector3(0, 1, 0).applyQuaternion(
    press.contact.getWorldQuaternion(new THREE.Quaternion()),
  );
  return press.contact.getWorldPosition(new THREE.Vector3()).addScaledVector(normal, HOVER);
}

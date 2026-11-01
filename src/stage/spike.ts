/**
 * The GPU spike's playing (roadmap TASK-012): two placeholder hands in a
 * five-finger position, pressing real keys, so the measured load is the shape
 * of the real thing — and so it looks like playing, not a wave.
 *
 * ⛔ **Hands only, cut off at the wrist** (owner, 2026-10-12: *"it needs to look
 * like just the hand and it's cut off at the wrist, you do not need to see the
 * actual arm and where it goes … you just need to know the hand placements"*).
 * No forearm, no sleeve.
 *
 * ⛔ **One table drives the keys and the fingers.** A key goes down only
 * because the finger on it is pressing ([`keyPress`] is derived from
 * [`fingerPress`]), so the two can never disagree — the charter's "a readout
 * that can lie will", applied to a test scene.
 *
 * ⚠ **A placeholder, not the product's hands.** Phase 2 builds the realistic
 * hands in Blender, posed by the fingering planner; these are capsules on a
 * 16-bone rig, sized like an adult hand, at roughly the hands' triangle budget.
 */

import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

import { KEYTOP_HEIGHT, KEY_DIP, place } from './pianos/keys';

export type Side = 'left' | 'right';

/**
 * The five-finger positions: each hand's keys, thumb (finger 1) first. The
 * right hand on C4–G4 (thumb on C4), the left on C3–G3 (thumb on G3, little
 * finger on C3) — the first position every piano method teaches.
 */
export const HAND_KEYS: Record<Side, readonly number[]> = {
  right: [60, 62, 64, 65, 67],
  left: [55, 53, 52, 50, 48],
};

/** One beat of the pattern: which fingers of each hand are down. */
interface Step {
  right: number[];
  left: number[];
}

/** Half a second a step, four seconds a loop: a chord, then a five-finger run up and back. */
export const STEP_SECONDS = 0.5;
const STEPS: Step[] = [
  { right: [1, 3, 5], left: [1, 3, 5] },
  { right: [2], left: [] },
  { right: [3], left: [3] },
  { right: [4], left: [] },
  { right: [5], left: [5] },
  { right: [4], left: [] },
  { right: [3], left: [3] },
  { right: [2], left: [] },
];
/** How long a key takes to go down, is held, and comes up. */
const ATTACK = 0.035;
const HOLD = 0.42;
const RELEASE = 0.06;

/** How far finger `finger` (1–5) of `side` is pressing at `seconds`: 0 up, 1 at the key's bottom. */
export function fingerPress(side: Side, finger: number, seconds: number): number {
  const loop = STEPS.length * STEP_SECONDS;
  const at = ((seconds % loop) + loop) % loop;
  const step = STEPS[Math.floor(at / STEP_SECONDS)]!;
  if (!step[side].includes(finger)) return 0;
  const t = at % STEP_SECONDS;
  if (t < ATTACK) return t / ATTACK;
  if (t < HOLD) return 1;
  return Math.max(0, 1 - (t - HOLD) / RELEASE);
}

/** How far key `pitch` is down at `seconds` — only ever because a finger is on it. */
export function keyPress(pitch: number, seconds: number): number {
  let depth = 0;
  for (const side of ['left', 'right'] as const) {
    HAND_KEYS[side].forEach((key, i) => {
      if (key === pitch) depth = Math.max(depth, fingerPress(side, i + 1, seconds));
    });
  }
  return depth;
}

/** A digit: its three segment lengths and radius, in metres (an adult hand). */
interface Digit {
  lengths: [number, number, number];
  radius: number;
  /** How much more each joint is bent than the one before it (PIP, DIP), radians. */
  curl: [number, number];
}

const DEG = Math.PI / 180;
/**
 * Thumb, index, middle, ring, little. Rest curl per PRD § 9: MCP ~30°, PIP 45°,
 * DIP 30°. ⛔ **The thumb starts at the heel of the palm** (owner, 2026-10-13:
 * *"get the thumb right where it's connected to the actual hand … instead of a
 * finger attached by the side of the hand"*): its first segment is the
 * metacarpal, from the carpometacarpal joint near the wrist — the ball of the
 * thumb — then its two phalanges, angled in to its key.
 */
const DIGITS: Digit[] = [
  { lengths: [0.042, 0.03, 0.025], radius: 0.0128, curl: [12 * DEG, 18 * DEG] },
  { lengths: [0.045, 0.027, 0.021], radius: 0.0088, curl: [45 * DEG, 30 * DEG] },
  { lengths: [0.048, 0.03, 0.022], radius: 0.009, curl: [45 * DEG, 30 * DEG] },
  { lengths: [0.045, 0.028, 0.021], radius: 0.0085, curl: [45 * DEG, 30 * DEG] },
  // The little finger is the shortest, so it curls less to reach the same key.
  { lengths: [0.036, 0.022, 0.019], radius: 0.0075, curl: [35 * DEG, 25 * DEG] },
];

/** The knuckles' height above the white keytops, and the thumb's root below them. */
const KNUCKLE_HEIGHT = 0.062;
const THUMB_DROP = 0.012;
/** From the wrist (where the hand is cut off) to the knuckles. */
const PALM_LENGTH = 0.075;
/** The knuckle line's z: the middle finger's tip lands about 3 cm onto its key. */
const KNUCKLE_Z = 0.012;
/**
 * The thumb's root (its carpometacarpal joint): this far ahead of the wrist cut,
 * and this far in from the palm's thumb-side edge — inside the heel of the hand.
 */
const THUMB_ROOT = { ahead: 0.02, inset: 0.01 };
/** The palm's width at the wrist cut, and its thickness at the wrist and at the knuckles. */
const PALM = { wristWidth: 0.056, wristThick: 0.026, knuckleThick: 0.019 };

/** Drop and reach of a digit's tip below and ahead of its root, bent `mcp` at the knuckle. */
function tip(digit: Digit, mcp: number): { drop: number; reach: number } {
  const angles = [mcp, mcp + digit.curl[0], mcp + digit.curl[0] + digit.curl[1]];
  let drop = 0;
  let reach = 0;
  digit.lengths.forEach((length, i) => {
    drop += length * Math.sin(angles[i]!);
    reach += length * Math.cos(angles[i]!);
  });
  return { drop, reach };
}

/**
 * The knuckle bend at which the digit's tip is `drop` below its root (bisection).
 * ⚠ Only over the bends where bending further still lowers the tip: past that,
 * a curled finger's tip comes back up, and a bisection there finds nonsense.
 */
export function knuckleFor(digit: Digit, drop: number): number {
  let low = -30 * DEG;
  let high = low;
  for (let a = low; a <= 85 * DEG; a += 0.5 * DEG) {
    if (tip(digit, a).drop > tip(digit, high).drop) high = a;
  }
  if (tip(digit, high).drop < drop) {
    throw new RangeError(`a digit ${digit.lengths.join('+')} m long cannot reach ${drop} m down`);
  }
  for (let i = 0; i < 40; i++) {
    const mid = (low + high) / 2;
    if (tip(digit, mid).drop < drop) low = mid;
    else high = mid;
  }
  return (low + high) / 2;
}

/** How far a digit's root sits above the keytop it plays. */
const rootHeight = (finger: number) => KNUCKLE_HEIGHT - (finger === 1 ? THUMB_DROP : 0);

/** Each digit's knuckle bend at rest (tip on the keytop) and pressed (tip at the key's bottom). */
export const POSES = DIGITS.map((digit, i) => {
  const height = rootHeight(i + 1) - digit.radius;
  return {
    rest: knuckleFor(digit, height),
    pressed: knuckleFor(digit, height + KEY_DIP * 0.85),
  };
});

/** A placeholder hand on its five keys, and how to pose it at a moment. */
export interface Hand {
  mesh: THREE.SkinnedMesh;
  /** Per digit (thumb first): its knuckle, middle and end joints. */
  joints: THREE.Bone[][];
  side: Side;
}

/** Capsule detail: enough to stand in for the hands' triangle budget. */
const RADIAL = 26;
const CAP = 8;
const LENGTH_SEGMENTS = 8;

/** Mark every vertex of `geometry` as moved by bone `bone` alone. */
function rigid(geometry: THREE.BufferGeometry, bone: number): THREE.BufferGeometry {
  const count = geometry.attributes.position!.count;
  geometry.setAttribute(
    'skinIndex',
    new THREE.Uint16BufferAttribute(
      new Array(count * 4).fill(0).map((_, i) => (i % 4 === 0 ? bone : 0)),
      4,
    ),
  );
  geometry.setAttribute(
    'skinWeight',
    new THREE.Float32BufferAttribute(
      new Array(count * 4).fill(0).map((_, i) => (i % 4 === 0 ? 1 : 0)),
      4,
    ),
  );
  return geometry;
}

/** Where the hand on `side` sits: its wrist, over the middle of its five keys. */
export function wristOf(side: Side): THREE.Vector3 {
  const xs = HAND_KEYS[side].map((pitch) => place(pitch).x);
  return new THREE.Vector3(
    (Math.min(...xs) + Math.max(...xs)) / 2,
    KEYTOP_HEIGHT + KNUCKLE_HEIGHT,
    KNUCKLE_Z + PALM_LENGTH,
  );
}

/** The palm's width at `s` (0 the wrist cut, 1 the knuckles), before its ends round off. */
const palmWidth = (s: number, knuckleWidth: number) =>
  THREE.MathUtils.lerp(PALM.wristWidth, knuckleWidth, THREE.MathUtils.smoothstep(s, 0, 0.7));

/**
 * The palm as one closed surface: cross-sections lofted from the wrist cut to
 * the knuckles — narrow at the wrist, widest across the knuckles, the back
 * arched and the underside flatter — and both ends rounded off (PRD § 9: the
 * hand ends at the wrist, *the cut finished and rounded*).
 */
function palmGeometry(knuckleWidth: number, centre: number): THREE.BufferGeometry {
  const rings = 24;
  const around = 40;
  // ⛔ The rounded cut closes exactly at the wrist: nothing of the arm is drawn.
  const from = 0;
  const to = -(PALM_LENGTH + 0.006);
  const positions: number[] = [];
  const uvs: number[] = [];
  const index: number[] = [];
  for (let i = 0; i <= rings; i++) {
    const s = i / rings;
    const z = from + (to - from) * s;
    // Full size along the middle, closing over the last stretch at each end.
    const u = Math.abs(2 * s - 1);
    const end = Math.pow(Math.max(0, 1 - Math.pow(u, 6)), 1 / 6);
    const along = THREE.MathUtils.clamp((from - z) / PALM_LENGTH, 0, 1);
    const width = palmWidth(along, knuckleWidth) * end;
    const thick = (PALM.wristThick + (PALM.knuckleThick - PALM.wristThick) * along) * end;
    // The back slopes down from the wrist to the knuckles, so the fingers rise above it.
    const y0 = -0.001 - 0.005 * along;
    for (let j = 0; j < around; j++) {
      const a = (j / around) * Math.PI * 2;
      const [c, sn] = [Math.cos(a), Math.sin(a)];
      // A gently arched back over a flatter palm: a hand, not a pillow.
      const n = sn >= 0 ? 2.9 : 3.4;
      const x = (width / 2) * Math.sign(c) * Math.pow(Math.abs(c), 2 / n);
      const y = (thick / 2) * Math.sign(sn) * Math.pow(Math.abs(sn), 2 / n) * (sn >= 0 ? 1 : 0.8);
      positions.push(centre + x, y0 + y, z);
      uvs.push(j / around, s);
    }
  }
  for (let i = 0; i < rings; i++) {
    for (let j = 0; j < around; j++) {
      const a = i * around + j;
      const b = i * around + ((j + 1) % around);
      const c = (i + 1) * around + j;
      const d = (i + 1) * around + ((j + 1) % around);
      index.push(a, c, b, b, c, d);
    }
  }
  const palm = new THREE.BufferGeometry();
  palm.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  palm.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  palm.setIndex(index);
  palm.computeVertexNormals();
  return palm;
}

/** A capsule `length` long and `radius` round, from `from` along `direction`. */
function segment(
  from: THREE.Vector3,
  direction: THREE.Vector3,
  length: number,
  radius: number,
): THREE.BufferGeometry {
  const capsule = new THREE.CapsuleGeometry(radius, length, CAP, RADIAL, LENGTH_SEGMENTS);
  capsule.applyQuaternion(
    new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction),
  );
  capsule.translate(
    ...from
      .clone()
      .addScaledVector(direction, length / 2)
      .toArray(),
  );
  return capsule;
}

/**
 * The thumb's root, in the hand's own frame (the wrist at the origin): the
 * thumb's key at `thumbX`, the knuckles `knuckleWidth` across about `centre`.
 */
function thumbRoot(thumbX: number, knuckleWidth: number, centre: number): THREE.Vector3 {
  const toward = Math.sign(thumbX - centre);
  const half = palmWidth(THUMB_ROOT.ahead / PALM_LENGTH, knuckleWidth) / 2;
  return new THREE.Vector3(
    centre + toward * (half - THUMB_ROOT.inset),
    -THUMB_DROP,
    -THUMB_ROOT.ahead,
  );
}

/**
 * The thumb's heading: turned in from straight ahead so that, at rest, its tip
 * lands on its own key (a rotation about y, radians).
 */
function thumbYaw(root: THREE.Vector3, keyX: number): number {
  const { reach } = tip(DIGITS[0]!, POSES[0]!.rest);
  return -Math.asin(THREE.MathUtils.clamp((keyX - root.x) / reach, -1, 1));
}

/**
 * One placeholder hand, cut off at the wrist: a palm with its knuckles, four
 * fingers from the knuckle line, and a thumb from the heel of the palm — each
 * digit over its key.
 */
export function buildHand(side: Side, material: THREE.Material): Hand {
  const wrist = wristOf(side);
  const fingerX = HAND_KEYS[side].map((pitch) => place(pitch).x - wrist.x);
  const fingers = fingerX.slice(1);
  const knuckleWidth = Math.max(...fingers) - Math.min(...fingers) + 0.026;
  const centre = (Math.max(...fingers) + Math.min(...fingers)) / 2;
  const parts: THREE.BufferGeometry[] = [rigid(palmGeometry(knuckleWidth, centre), 0)];

  // The knuckles: the metacarpal heads standing a little proud of the back.
  DIGITS.slice(1).forEach((digit, i) => {
    const knuckle = new THREE.SphereGeometry(digit.radius * 1.05, 16, 8);
    knuckle.scale(1, 0.75, 1);
    knuckle.translate(fingerX[i + 1]!, -0.001, -PALM_LENGTH + 0.003);
    parts.push(rigid(knuckle, 0));
  });

  // The ball of the thumb: the heel of the palm swelling into the thumb's root.
  const root = thumbRoot(fingerX[0]!, knuckleWidth, centre);
  const thenar = new THREE.SphereGeometry(0.018, 20, 12);
  thenar.scale(1, 0.72, 1.35);
  thenar.translate(
    (root.x + centre) / 2 + (root.x - centre) * 0.15,
    root.y + 0.002,
    root.z - 0.006,
  );
  parts.push(rigid(thenar, 0));

  const rootBone = new THREE.Bone();
  const bones: THREE.Bone[] = [rootBone];
  const joints: THREE.Bone[][] = [];
  DIGITS.forEach((digit, i) => {
    const thumb = i === 0;
    const start = thumb ? root : new THREE.Vector3(fingerX[i], 0, -PALM_LENGTH);
    // A finger points straight ahead; the thumb is turned in to its key.
    const yaw = thumb ? thumbYaw(root, fingerX[0]!) : 0;
    const direction = new THREE.Vector3(-Math.sin(yaw), 0, -Math.cos(yaw));
    let parent = rootBone;
    let at = start.clone();
    const chain: THREE.Bone[] = [];
    digit.lengths.forEach((length, k) => {
      const bone = new THREE.Bone();
      if (k === 0) {
        bone.position.copy(start);
        // Turned first, then curled: the curl is about the digit's own sideways axis.
        bone.rotation.order = 'YXZ';
        bone.rotation.y = yaw;
      } else {
        bone.position.set(0, 0, -digit.lengths[k - 1]!);
      }
      parent.add(bone);
      bones.push(bone);
      chain.push(bone);
      // The segment, laid straight along the digit's heading in the bind pose.
      const taper = thumb ? 0.12 : 0.08;
      parts.push(
        rigid(segment(at, direction, length, digit.radius * (1 - k * taper)), bones.length - 1),
      );
      parent = bone;
      at = at.clone().addScaledVector(direction, length);
    });
    joints.push(chain);
  });

  const merged = mergeGeometries(parts);
  if (!merged) throw new Error('the hand parts do not share their attributes');
  const mesh = new THREE.SkinnedMesh(merged, material);
  mesh.add(rootBone);
  mesh.bind(new THREE.Skeleton(bones));
  mesh.position.copy(wrist);
  mesh.frustumCulled = false;
  const hand = { mesh, joints, side };
  pose(hand, 0);
  return hand;
}

/** Pose `hand` at `seconds`: every digit curled onto its key, pressing ones bent to the key's bottom. */
export function pose(hand: Hand, seconds: number): void {
  hand.joints.forEach((chain, i) => {
    const digit = DIGITS[i]!;
    const press = fingerPress(hand.side, i + 1, seconds);
    const { rest, pressed } = POSES[i]!;
    // Negative x rotation curls a digit laid along −z downward.
    chain[0]!.rotation.x = -(rest + (pressed - rest) * press);
    chain[1]!.rotation.x = -digit.curl[0];
    chain[2]!.rotation.x = -digit.curl[1];
  });
}

/** Where a digit's tip is, below and ahead of its root, at a knuckle bend — for the tests. */
export function tipAt(finger: number, mcp: number) {
  return tip(DIGITS[finger - 1]!, mcp);
}

/** Where digit `finger` (1–5) of `hand` ends — its tip, in the world — for the tests. */
export function tipOf(hand: Hand, finger: number): THREE.Vector3 {
  const chain = hand.joints[finger - 1]!;
  const digit = DIGITS[finger - 1]!;
  hand.mesh.updateMatrixWorld(true);
  return chain[2]!.localToWorld(new THREE.Vector3(0, 0, -digit.lengths[2]));
}

/** A digit's root height above the keytop and its radius — for the tests. */
export const digitRoot = (finger: number) => ({
  height: rootHeight(finger),
  radius: DIGITS[finger - 1]!.radius,
});

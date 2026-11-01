/**
 * The hands' inverse kinematics (PRD FR-018 (3); roadmap TASK-039): each
 * finger's three joints — the knuckle (MCP) turning sideways (abduction) and
 * bending, the middle joint (PIP), and the end joint (DIP) bent in step with
 * it, DIP = 0.67 × PIP — solved so the finger's pad lands on its target, every
 * joint within its anatomical limits. The thumb is the same chain from its
 * carpometacarpal joint (two ways of turning) with its own limits — never
 * bent back, always a little bent (owner instruction 48).
 *
 * The chain is solved in its parent bone's frame (the palm, a metacarpal or
 * the wrist), from each bone's rest pose: a joint angle is how far the bone
 * is turned from where the model was bound. Damped least squares
 * (Levenberg–Marquardt) on the three free angles, worked out in plain numbers
 * as three would work them out (below); every array is allocated once, so a
 * frame's solves allocate nothing.
 */

import * as THREE from 'three';

const DEG = Math.PI / 180;

/** A joint's range, absolute (degrees of bend; + toward the palm). */
export interface Range {
  min: number;
  max: number;
}

/** The limits of one chain (radians, + flexion). */
export interface Limits {
  /** Turning sideways at the base joint, either way. */
  abduction: number;
  /** The base joint's bend, from where the model was bound. */
  base: Range;
  /** The middle joint's bend, absolute. */
  middle: Range;
  /** The end joint's bend, as a share of the middle's (DIP = 0.67 × PIP). */
  coupling: number;
}

/**
 * The fingers' limits: the knuckle from a little past straight to 85° (the
 * model is bound with it bent 12°), PIP 0–105°.
 */
export const FINGER_LIMITS: Limits = {
  abduction: 28 * DEG,
  base: { min: -27 * DEG, max: 73 * DEG },
  middle: { min: 0, max: 105 * DEG },
  coupling: 0.67,
};

/** The little finger's: as the others', but it spreads further from its knuckle. */
export const LITTLE_LIMITS: Limits = { ...FINGER_LIMITS, abduction: 35 * DEG };

/**
 * The thumb's: its base joint turns widely; its two joints are never
 * straightened past a slight bend, and never bent back (instruction 48).
 */
export const THUMB_LIMITS: Limits = {
  abduction: 60 * DEG,
  base: { min: -25 * DEG, max: 35 * DEG },
  middle: { min: 8 * DEG, max: 55 * DEG },
  coupling: 0.85,
};

/** A chain as the solver needs it: each bone's rest place, and where the pad is on the last. */
export interface Chain {
  /** Each bone's position in its parent's frame (the first in the chain's parent's). */
  positions: [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  /** Each bone's rest rotation in its parent's frame. */
  rest: [THREE.Quaternion, THREE.Quaternion, THREE.Quaternion];
  /** The pad, in the last bone's frame. */
  pad: THREE.Vector3;
  /** The middle and end joints' bend at rest (radians), about their x. */
  restBend: [number, number];
  limits: Limits;
}

/** The three angles a solve finds: sideways at the base, the base's bend (from rest), the middle's bend (absolute). */
export interface Angles {
  abduction: number;
  base: number;
  middle: number;
}

/** How far a rest rotation about x bends its bone toward the palm (radians). */
export function bendOf(q: THREE.Quaternion): number {
  return -2 * Math.atan2(q.x, q.w);
}

// Scratch, allocated once.
const X = new THREE.Vector3(1, 0, 0);
const Z = new THREE.Vector3(0, 0, 1);
const qa = new THREE.Quaternion();
const qb = new THREE.Quaternion();
const out = new THREE.Vector3();

/** Each bone's rotation (in its parent's frame) for `angles` — into `rotations`. */
export function rotationsFor(
  chain: Chain,
  angles: Angles,
  rotations: [THREE.Quaternion, THREE.Quaternion, THREE.Quaternion],
): void {
  const { limits, restBend } = chain;
  const middle = angles.middle;
  const end = limits.coupling * middle;
  // The base: sideways about its back (z), then bent about its x — both from rest.
  rotations[0]
    .copy(chain.rest[0])
    .multiply(qa.setFromAxisAngle(Z, angles.abduction))
    .multiply(qb.setFromAxisAngle(X, -angles.base));
  rotations[1].copy(chain.rest[1]).multiply(qa.setFromAxisAngle(X, -(middle - restBend[0])));
  rotations[2].copy(chain.rest[2]).multiply(qa.setFromAxisAngle(X, -(end - restBend[1])));
}

// --- The chain in plain numbers --------------------------------------------------
//
// ⛔⛔ **THE CHAIN IS WORKED OUT IN PLAIN NUMBERS, AS THREE WORKS IT OUT** (PRD § 7's frame budget,
// TASK-384). A solve runs the chain some fifty times, a frame of the busiest song solves about 26
// fingers, and in the 0.9.0 release window three's matrices boxed every number written into them:
// the IK alone allocated about 2 MB a frame there (`ik.alloc.test.ts`). So the chain is worked out
// in `Float64Array`s, each step three's own — `setFromAxisAngle` then `multiplyQuaternions`,
// `compose` at unit scale, `multiplyMatrices` from the identity, `applyMatrix4` — the same
// products, summed in the same order, so every answer is three's to the bit (`ik.exact.test.ts`).
//
// ▶ A bone is three rows of its matrix, [rotation | translation]; the fourth row is always
// (0, 0, 0, 1), and is spelt out where three's sums read it. ⚠ Inside a solve a number crosses
// from one function to the next in an array, never as an argument or an answer: a number handed
// to a function the engine has not folded into its caller is boxed too.

/** A pose's three angles: abduction, the base joint's bend, the middle joint's bend. */
const ABDUCTION = 0;
const BEND = 1;
const MIDDLE = 2;

/** `turn`'s quaternion (x, y, z, w) and, after it, the angle it is turned by. */
const TURN = new Float64Array(5);
const ANGLE = 4;

/**
 * `TURN` turned by its angle about x (`axis` 0) or z (2), in place: three's
 * `q.multiply(turn.setFromAxisAngle(axis, angle))`.
 */
function turn(axis: 0 | 2): void {
  const half = TURN[ANGLE]! / 2;
  const s = Math.sin(half);
  // The axis (1, 0, 0) or (0, 0, 1), each part times `s` as three's `setFromAxisAngle` has it.
  const qbx = (axis === 0 ? 1 : 0) * s;
  const qby = 0 * s;
  const qbz = (axis === 2 ? 1 : 0) * s;
  const qbw = Math.cos(half);
  const qax = TURN[0]!;
  const qay = TURN[1]!;
  const qaz = TURN[2]!;
  const qaw = TURN[3]!;
  TURN[0] = qax * qbw + qaw * qbx + qay * qbz - qaz * qby;
  TURN[1] = qay * qbw + qaw * qby + qaz * qbx - qax * qbz;
  TURN[2] = qaz * qbw + qaw * qbz + qax * qby - qay * qbx;
  TURN[3] = qaw * qbw - qax * qbx - qay * qby - qaz * qbz;
}

/** `TURN` set to the bone's rest rotation, to be turned from. */
function fromRest(q: THREE.Quaternion): void {
  TURN[0] = q.x;
  TURN[1] = q.y;
  TURN[2] = q.z;
  TURN[3] = q.w;
}

/** A bone at `p` turned by `TURN`: three's `Matrix4.compose` at unit scale, as rows, into `rows`. */
function compose(p: THREE.Vector3, rows: Float64Array): void {
  const x = TURN[0]!;
  const y = TURN[1]!;
  const z = TURN[2]!;
  const w = TURN[3]!;
  const x2 = x + x;
  const y2 = y + y;
  const z2 = z + z;
  const xx = x * x2;
  const xy = x * y2;
  const xz = x * z2;
  const yy = y * y2;
  const yz = y * z2;
  const zz = z * z2;
  const wx = w * x2;
  const wy = w * y2;
  const wz = w * z2;
  rows[0] = 1 - (yy + zz);
  rows[1] = xy - wz;
  rows[2] = xz + wy;
  rows[3] = p.x;
  rows[4] = xy + wz;
  rows[5] = 1 - (xx + zz);
  rows[6] = yz - wx;
  rows[7] = p.y;
  rows[8] = xz - wy;
  rows[9] = yz + wx;
  rows[10] = 1 - (xx + yy);
  rows[11] = p.z;
}

/**
 * The base bone for `angles`' abduction and bend, as three's `identity().multiply(m)` leaves it:
 * each of its sums ends in a `0 × …` of +0, which is `+ 0` — every number the same, a −0 made +0.
 */
function baseBone(chain: Chain, angles: Float64Array, rows: Float64Array): void {
  fromRest(chain.rest[0]);
  TURN[ANGLE] = angles[ABDUCTION]!;
  turn(2);
  TURN[ANGLE] = -angles[BEND]!;
  turn(0);
  compose(chain.positions[0], rows);
  for (let i = 0; i < 12; i++) rows[i] = rows[i]! + 0;
}

/** The middle and end bones for `angles`' middle bend (the end joint's in step with it). */
function outerBones(
  chain: Chain,
  angles: Float64Array,
  one: Float64Array,
  two: Float64Array,
): void {
  const { limits, restBend, rest } = chain;
  const middle = angles[MIDDLE]!;
  const end = limits.coupling * middle;
  fromRest(rest[1]);
  TURN[ANGLE] = -(middle - restBend[0]);
  turn(0);
  compose(chain.positions[1], one);
  fromRest(rest[2]);
  TURN[ANGLE] = -(end - restBend[1]);
  turn(0);
  compose(chain.positions[2], two);
}

/**
 * The pad through the three bones — three's `acc.multiply(one)`, `acc.multiply(two)`, then
 * `pad.applyMatrix4(acc)` — into `at`. ▶ A row of the product needs only the same row before it,
 * and a coordinate of the pad only its own row, so it goes a row at a time. Each fourth row is
 * (0, 0, 0, 1): its `× 0` is kept in each sum (the sign of a zero rides on it), its `× 1` is the
 * number itself, and the pad's w is exactly 1.
 */
function padThrough(
  base: Float64Array,
  one: Float64Array,
  two: Float64Array,
  pad: THREE.Vector3,
  at: Float64Array,
): void {
  const px = pad.x;
  const py = pad.y;
  const pz = pad.z;
  for (let r = 0; r < 3; r++) {
    const o = r * 4;
    const a0 = base[o]!;
    const a1 = base[o + 1]!;
    const a2 = base[o + 2]!;
    const a3 = base[o + 3]!;
    const az = a3 * 0;
    const b0 = a0 * one[0]! + a1 * one[4]! + a2 * one[8]! + az;
    const b1 = a0 * one[1]! + a1 * one[5]! + a2 * one[9]! + az;
    const b2 = a0 * one[2]! + a1 * one[6]! + a2 * one[10]! + az;
    const b3 = a0 * one[3]! + a1 * one[7]! + a2 * one[11]! + a3;
    const bz = b3 * 0;
    const c0 = b0 * two[0]! + b1 * two[4]! + b2 * two[8]! + bz;
    const c1 = b0 * two[1]! + b1 * two[5]! + b2 * two[9]! + bz;
    const c2 = b0 * two[2]! + b1 * two[6]! + b2 * two[10]! + bz;
    const c3 = b0 * two[3]! + b1 * two[7]! + b2 * two[11]! + b3;
    at[r] = c0 * px + c1 * py + c2 * pz + c3;
  }
}

/** A pose of the chain, worked out: its angles, its three bones, and where its pad is. */
interface Worked {
  angles: Float64Array;
  base: Float64Array;
  one: Float64Array;
  two: Float64Array;
  pad: Float64Array;
}
const worked = (): Worked => ({
  angles: new Float64Array(3),
  base: new Float64Array(12),
  one: new Float64Array(12),
  two: new Float64Array(12),
  pad: new Float64Array(3),
});

/** The solver's poses — where it is, and where it tries next (swapped as a step is taken) — and a probe's. */
let current = worked();
let next = worked();
const probe = worked();

/** `pose` worked out from its angles: its bones and its pad. */
function work(chain: Chain, pose: Worked): void {
  baseBone(chain, pose.angles, pose.base);
  outerBones(chain, pose.angles, pose.one, pose.two);
  padThrough(pose.base, pose.one, pose.two, chain.pad, pose.pad);
}

/** Where the pad is (in the chain's parent's frame) for `angles` — into `target`. */
export function padAt(chain: Chain, angles: Angles, target: THREE.Vector3): THREE.Vector3 {
  probe.angles[ABDUCTION] = angles.abduction;
  probe.angles[BEND] = angles.base;
  probe.angles[MIDDLE] = angles.middle;
  work(chain, probe);
  return target.set(probe.pad[0]!, probe.pad[1]!, probe.pad[2]);
}

// The solver's scratch.
const J = new Float64Array(9);
const e = new Float64Array(3);
const A = new Float64Array(9);
const g = new Float64Array(3);
const d = new Float64Array(3);

/**
 * Solve the 3 × 3 system `A x = b` (Cramer's rule: each unknown the determinant with its column
 * replaced by `b`, over the determinant) into `x`; false if singular.
 */
function solve3(m: Float64Array, b: Float64Array, x: Float64Array): boolean {
  const m0 = m[0]!;
  const m1 = m[1]!;
  const m2 = m[2]!;
  const m3 = m[3]!;
  const m4 = m[4]!;
  const m5 = m[5]!;
  const m6 = m[6]!;
  const m7 = m[7]!;
  const m8 = m[8]!;
  const b0 = b[0]!;
  const b1 = b[1]!;
  const b2 = b[2]!;
  // Each determinant a·(e·i − f·h) − b·(d·i − f·g) + c·(d·h − e·g), its rows spelt out.
  const det = m0 * (m4 * m8 - m5 * m7) - m1 * (m3 * m8 - m5 * m6) + m2 * (m3 * m7 - m4 * m6);
  if (Math.abs(det) < 1e-18) return false;
  x[0] = (b0 * (m4 * m8 - m5 * m7) - m1 * (b1 * m8 - m5 * b2) + m2 * (b1 * m7 - m4 * b2)) / det;
  x[1] = (m0 * (b1 * m8 - m5 * b2) - b0 * (m3 * m8 - m5 * m6) + m2 * (m3 * b2 - b1 * m6)) / det;
  x[2] = (m0 * (m4 * b2 - b1 * m7) - m1 * (m3 * b2 - b1 * m6) + b0 * (m3 * m7 - m4 * m6)) / det;
  return true;
}

/**
 * The angles that put the chain's pad at `target` (in the chain's parent's
 * frame), within its limits — or as near as the limits allow. Starts from
 * the rest pose (so a pose is a pure function of its target) and writes the
 * answer into `angles`, and where its pad then is into `pad` if given (what
 * `padAt` answers for those angles); returns how far the pad ends from the
 * target (m).
 *
 * ▶ A probe of the Jacobian moves one angle: the bones it leaves alone are the
 * current pose's, already worked out — the same numbers they would be again.
 */
export function solveChain(
  chain: Chain,
  target: THREE.Vector3,
  angles: Angles,
  pad?: THREE.Vector3,
): number {
  const { limits } = chain;
  const { base: bendRange, middle: middleRange } = limits;
  const tx = target.x;
  const ty = target.y;
  const tz = target.z;
  let now = current;
  let then = next;
  const at = probe.pad;
  const sway = probe.angles;
  // From the rest pose, within the limits.
  now.angles[ABDUCTION] = Math.min(limits.abduction, Math.max(-limits.abduction, 0));
  now.angles[BEND] = Math.min(bendRange.max, Math.max(bendRange.min, 0));
  now.angles[MIDDLE] = Math.min(
    middleRange.max,
    Math.max(middleRange.min, Math.max(chain.restBend[0], middleRange.min)),
  );
  work(chain, now);
  let lambda = 1e-4;
  let dx = now.pad[0]! - tx;
  let dy = now.pad[1]! - ty;
  let dz = now.pad[2]! - tz;
  let err = Math.sqrt(dx * dx + dy * dy + dz * dz);
  const h = 1e-5;
  for (let iter = 0; iter < 40 && err > 2e-5; iter++) {
    // The error and the Jacobian by forward differences.
    const p = now.pad;
    const was = now.angles;
    e[0] = tx - p[0]!;
    e[1] = ty - p[1]!;
    e[2] = tz - p[2]!;
    sway[ABDUCTION] = was[ABDUCTION]! + h;
    sway[BEND] = was[BEND]!;
    baseBone(chain, sway, probe.base);
    padThrough(probe.base, now.one, now.two, chain.pad, at);
    J[0] = (at[0]! - p[0]!) / h;
    J[3] = (at[1]! - p[1]!) / h;
    J[6] = (at[2]! - p[2]!) / h;
    sway[ABDUCTION] = was[ABDUCTION]!;
    sway[BEND] = was[BEND]! + h;
    baseBone(chain, sway, probe.base);
    padThrough(probe.base, now.one, now.two, chain.pad, at);
    J[1] = (at[0]! - p[0]!) / h;
    J[4] = (at[1]! - p[1]!) / h;
    J[7] = (at[2]! - p[2]!) / h;
    sway[MIDDLE] = was[MIDDLE]! + h;
    outerBones(chain, sway, probe.one, probe.two);
    padThrough(now.base, probe.one, probe.two, chain.pad, at);
    J[2] = (at[0]! - p[0]!) / h;
    J[5] = (at[1]! - p[1]!) / h;
    J[8] = (at[2]! - p[2]!) / h;
    // (JᵀJ + λ diag) δ = Jᵀ e
    for (let r = 0; r < 3; r++) {
      g[r] = J[r]! * e[0] + J[3 + r]! * e[1] + J[6 + r]! * e[2];
      for (let c = 0; c < 3; c++) {
        A[r * 3 + c] = J[r]! * J[c]! + J[3 + r]! * J[3 + c]! + J[6 + r]! * J[6 + c]!;
      }
      A[r * 3 + r]! += lambda * (1 + A[r * 3 + r]!);
    }
    if (!solve3(A, g, d)) break;
    then.angles[ABDUCTION] = Math.min(
      limits.abduction,
      Math.max(-limits.abduction, was[ABDUCTION]! + d[0]!),
    );
    then.angles[BEND] = Math.min(bendRange.max, Math.max(bendRange.min, was[BEND]! + d[1]!));
    then.angles[MIDDLE] = Math.min(
      middleRange.max,
      Math.max(middleRange.min, was[MIDDLE]! + d[2]!),
    );
    work(chain, then);
    dx = then.pad[0]! - tx;
    dy = then.pad[1]! - ty;
    dz = then.pad[2]! - tz;
    const miss = Math.sqrt(dx * dx + dy * dy + dz * dz);
    if (miss < err) {
      err = miss;
      const left = now;
      now = then;
      then = left;
      lambda = Math.max(1e-7, lambda * 0.3);
    } else {
      lambda *= 10;
      if (lambda > 1e6) break;
    }
  }
  current = now;
  next = then;
  angles.abduction = now.angles[ABDUCTION]!;
  angles.base = now.angles[BEND]!;
  angles.middle = now.angles[MIDDLE]!;
  pad?.set(now.pad[0]!, now.pad[1]!, now.pad[2]);
  return err;
}

/** The chain's pad for `angles`, for the tests (a fresh vector). */
export function padOf(chain: Chain, angles: Angles): THREE.Vector3 {
  return padAt(chain, angles, out).clone();
}

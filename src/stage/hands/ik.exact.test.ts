/**
 * ⛔⛔ **THE IK'S ANSWERS ARE THREE'S, TO THE BIT** (PRD § 7's frame budget, TASK-384).
 *
 * ▶ `ik.ts` works a finger's chain out in plain numbers rather than in three's `Matrix4` and
 * `Quaternion` (they boxed every number they were given in the release window: `ik.alloc.test.ts`),
 * operation for operation as three would — the same products, summed in the same order — so the
 * hands stand exactly where they stood. This file keeps the chain as three works it out
 * (`reference`, the solver as it was) and holds the two equal with `Object.is`: every
 * coordinate, every angle, every miss, a zero's sign too.
 */

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { parseHands } from '../../score/test/models';
import { FRET_THUMB_LIMITS } from '../frets/pose';
import {
  FINGER_LIMITS,
  LITTLE_LIMITS,
  THUMB_LIMITS,
  bendOf,
  padAt,
  solveChain,
  type Angles,
  type Chain,
  type Limits,
  type Range,
} from './ik';
import { FINGERS, type HandRig } from './rig';

/** The chain worked out with three's own objects: the solver as it was before. */
const reference = (() => {
  const X = new THREE.Vector3(1, 0, 0);
  const Z = new THREE.Vector3(0, 0, 1);
  const qa = new THREE.Quaternion();
  const qb = new THREE.Quaternion();
  const rot = [new THREE.Quaternion(), new THREE.Quaternion(), new THREE.Quaternion()];
  const m = new THREE.Matrix4();
  const acc = new THREE.Matrix4();
  const one = new THREE.Vector3(1, 1, 1);
  function padAtRef(chain: Chain, angles: Angles, target: THREE.Vector3): THREE.Vector3 {
    const { limits, restBend } = chain;
    const middle = angles.middle;
    const end = limits.coupling * middle;
    rot[0]!
      .copy(chain.rest[0])
      .multiply(qa.setFromAxisAngle(Z, angles.abduction))
      .multiply(qb.setFromAxisAngle(X, -angles.base));
    rot[1]!.copy(chain.rest[1]).multiply(qa.setFromAxisAngle(X, -(middle - restBend[0])));
    rot[2]!.copy(chain.rest[2]).multiply(qa.setFromAxisAngle(X, -(end - restBend[1])));
    acc.identity();
    for (let i = 0; i < 3; i++) {
      m.compose(chain.positions[i]!, rot[i]!, one);
      acc.multiply(m);
    }
    return target.copy(chain.pad).applyMatrix4(acc);
  }
  const clampTo = (v: number, r: Range) => Math.min(r.max, Math.max(r.min, v));
  function clampAngles(limits: Limits, a: Angles): void {
    a.abduction = Math.min(limits.abduction, Math.max(-limits.abduction, a.abduction));
    a.base = clampTo(a.base, limits.base);
    a.middle = clampTo(a.middle, limits.middle);
  }
  const trial: Angles = { abduction: 0, base: 0, middle: 0 };
  const probe: Angles = { abduction: 0, base: 0, middle: 0 };
  const p0 = new THREE.Vector3();
  const p1 = new THREE.Vector3();
  const J = new Float64Array(9);
  const e = new Float64Array(3);
  const A = new Float64Array(9);
  const g = new Float64Array(3);
  const d = new Float64Array(3);
  const det3 = (
    a: number,
    b: number,
    c: number,
    dd: number,
    ee: number,
    f: number,
    gg: number,
    h: number,
    i: number,
  ) => a * (ee * i - f * h) - b * (dd * i - f * gg) + c * (dd * h - ee * gg);
  function solve3(mm: Float64Array, b: Float64Array, x: Float64Array): boolean {
    const det = det3(mm[0]!, mm[1]!, mm[2]!, mm[3]!, mm[4]!, mm[5]!, mm[6]!, mm[7]!, mm[8]!);
    if (Math.abs(det) < 1e-18) return false;
    x[0] = det3(b[0]!, mm[1]!, mm[2]!, b[1]!, mm[4]!, mm[5]!, b[2]!, mm[7]!, mm[8]!) / det;
    x[1] = det3(mm[0]!, b[0]!, mm[2]!, mm[3]!, b[1]!, mm[5]!, mm[6]!, b[2]!, mm[8]!) / det;
    x[2] = det3(mm[0]!, mm[1]!, b[0]!, mm[3]!, mm[4]!, b[1]!, mm[6]!, mm[7]!, b[2]!) / det;
    return true;
  }
  const setAngle = (a: Angles, k: number, v: number) => {
    if (k === 0) a.abduction = v;
    else if (k === 1) a.base = v;
    else a.middle = v;
  };
  const getAngle = (a: Angles, k: number) => (k === 0 ? a.abduction : k === 1 ? a.base : a.middle);
  function solveChainRef(chain: Chain, target: THREE.Vector3, angles: Angles): number {
    angles.abduction = 0;
    angles.base = 0;
    angles.middle = Math.max(chain.restBend[0], chain.limits.middle.min);
    clampAngles(chain.limits, angles);
    let lambda = 1e-4;
    let err = padAtRef(chain, angles, p0).distanceTo(target);
    const h = 1e-5;
    for (let iter = 0; iter < 40 && err > 2e-5; iter++) {
      e[0] = target.x - p0.x;
      e[1] = target.y - p0.y;
      e[2] = target.z - p0.z;
      for (let k = 0; k < 3; k++) {
        probe.abduction = angles.abduction;
        probe.base = angles.base;
        probe.middle = angles.middle;
        setAngle(probe, k, getAngle(angles, k) + h);
        padAtRef(chain, probe, p1);
        J[0 * 3 + k] = (p1.x - p0.x) / h;
        J[1 * 3 + k] = (p1.y - p0.y) / h;
        J[2 * 3 + k] = (p1.z - p0.z) / h;
      }
      for (let r = 0; r < 3; r++) {
        g[r] = J[r]! * e[0] + J[3 + r]! * e[1] + J[6 + r]! * e[2];
        for (let c = 0; c < 3; c++) {
          A[r * 3 + c] = J[r]! * J[c]! + J[3 + r]! * J[3 + c]! + J[6 + r]! * J[6 + c]!;
        }
        A[r * 3 + r]! += lambda * (1 + A[r * 3 + r]!);
      }
      if (!solve3(A, g, d)) break;
      trial.abduction = angles.abduction + d[0]!;
      trial.base = angles.base + d[1]!;
      trial.middle = angles.middle + d[2]!;
      clampAngles(chain.limits, trial);
      const next = padAtRef(chain, trial, p1).distanceTo(target);
      if (next < err) {
        angles.abduction = trial.abduction;
        angles.base = trial.base;
        angles.middle = trial.middle;
        err = next;
        p0.copy(p1);
        lambda = Math.max(1e-7, lambda * 0.3);
      } else {
        lambda *= 10;
        if (lambda > 1e6) break;
      }
    }
    return err;
  }
  return { padAt: padAtRef, solveChain: solveChainRef };
})();

/** A seeded generator, so a failure is repeatable. */
function rng(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) % 2 ** 32;
    return s / 2 ** 32;
  };
}

/** Every chain the stage solves: both hands' fingers, the thumb at the keys and at a guitar. */
async function chains(): Promise<{ name: string; chain: Chain }[]> {
  const hands = await parseHands();
  const chainOf = (rig: HandRig, finger: (typeof FINGERS)[number], limits: Limits): Chain => {
    const f = rig.fingers[finger];
    return {
      positions: [f.bones[0].position, f.bones[1].position, f.bones[2].position],
      rest: f.rest,
      pad: f.pad,
      restBend: [bendOf(f.rest[1]), bendOf(f.rest[2])],
      limits,
    };
  };
  return [hands.right, hands.left].flatMap((rig) => [
    ...FINGERS.map((finger) => ({
      name: `${rig.side} ${finger}`,
      chain: chainOf(
        rig,
        finger,
        finger === 'thumb' ? THUMB_LIMITS : finger === 'little' ? LITTLE_LIMITS : FINGER_LIMITS,
      ),
    })),
    { name: `${rig.side} thumb at a guitar`, chain: chainOf(rig, 'thumb', FRET_THUMB_LIMITS) },
  ]);
}

const same = (a: THREE.Vector3, b: THREE.Vector3) =>
  Object.is(a.x, b.x) && Object.is(a.y, b.y) && Object.is(a.z, b.z);

describe('the IK, worked out without three (TASK-384)', () => {
  it("puts the pad where three's matrices put it, to the bit — zero angles and limits too", async () => {
    const random = rng(11);
    const ours = new THREE.Vector3();
    const theirs = new THREE.Vector3();
    for (const { name, chain } of await chains()) {
      const { limits } = chain;
      const poses: Angles[] = [
        { abduction: 0, base: 0, middle: 0 },
        { abduction: -0, base: -0, middle: -0 },
        { abduction: limits.abduction, base: limits.base.max, middle: limits.middle.max },
        { abduction: -limits.abduction, base: limits.base.min, middle: limits.middle.min },
        { abduction: 1e-5, base: -1e-5, middle: chain.restBend[0] },
      ];
      for (let i = 0; i < 200; i++) {
        poses.push({
          abduction: (random() * 2 - 1) * limits.abduction * 1.2,
          base: limits.base.min - 0.1 + random() * (limits.base.max - limits.base.min + 0.2),
          middle:
            limits.middle.min - 0.1 + random() * (limits.middle.max - limits.middle.min + 0.2),
        });
      }
      for (const [i, pose] of poses.entries()) {
        padAt(chain, pose, ours);
        reference.padAt(chain, pose, theirs);
        const said = `${name} #${i}: ${ours.toArray().join(', ')} ≠ ${theirs.toArray().join(', ')}`;
        expect(same(ours, theirs), said).toBe(true);
      }
    }
  });

  it("solves every target to three's very angles and miss — reachable or not", async () => {
    const random = rng(29);
    const ours: Angles = { abduction: 0, base: 0, middle: 0 };
    const theirs: Angles = { abduction: 0, base: 0, middle: 0 };
    const pad = new THREE.Vector3();
    for (const { name, chain } of await chains()) {
      const { limits } = chain;
      const targets: THREE.Vector3[] = [];
      for (let i = 0; i < 60; i++) {
        // Reachable: the pad at a pose within the limits; then nudged off it, some out of reach.
        const at = reference.padAt(
          chain,
          {
            abduction: (random() * 2 - 1) * limits.abduction,
            base: limits.base.min + random() * (limits.base.max - limits.base.min),
            middle: limits.middle.min + random() * (limits.middle.max - limits.middle.min),
          },
          new THREE.Vector3(),
        );
        targets.push(at.clone());
        targets.push(
          at
            .clone()
            .add(
              new THREE.Vector3(random() - 0.5, random() - 0.5, random() - 0.5).multiplyScalar(
                0.06,
              ),
            ),
        );
      }
      // Its rest pad exactly: a solve that starts where it ends.
      targets.push(
        reference.padAt(
          chain,
          { abduction: 0, base: 0, middle: Math.max(chain.restBend[0], limits.middle.min) },
          new THREE.Vector3(),
        ),
      );
      for (const [i, target] of targets.entries()) {
        const miss = solveChain(chain, target, ours, pad);
        const was = reference.solveChain(chain, target, theirs);
        const where = `${name} #${i}`;
        expect(Object.is(miss, was), `${where}: missed by ${miss}, three ${was}`).toBe(true);
        expect(Object.is(ours.abduction, theirs.abduction), where).toBe(true);
        expect(Object.is(ours.base, theirs.base), where).toBe(true);
        expect(Object.is(ours.middle, theirs.middle), where).toBe(true);
        // …and the pad it answers is where three's pad would be at those angles.
        expect(same(pad, reference.padAt(chain, theirs, new THREE.Vector3())), where).toBe(true);
      }
    }
  });
});

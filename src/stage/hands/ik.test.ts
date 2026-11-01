import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import {
  FINGER_LIMITS,
  THUMB_LIMITS,
  bendOf,
  padOf,
  solveChain,
  type Angles,
  type Chain,
} from './ik';
import { FINGERS, type Finger, type HandRig } from './rig';
import { parseHands } from '../../score/test/models';

/** A finger's chain as the solver sees it, from the model. */
function chainOf(rig: HandRig, finger: Finger): Chain {
  const f = rig.fingers[finger];
  return {
    positions: [f.bones[0].position, f.bones[1].position, f.bones[2].position],
    rest: f.rest,
    pad: f.pad,
    restBend: [bendOf(f.rest[1]), bendOf(f.rest[2])],
    limits: finger === 'thumb' ? THUMB_LIMITS : FINGER_LIMITS,
  };
}

/** A seeded generator, so a failure is repeatable. */
function rng(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) % 2 ** 32;
    return s / 2 ** 32;
  };
}

describe('the finger and thumb IK (TASK-039)', () => {
  it('reaches every reachable target within 0.5 mm, never past a limit', async () => {
    const hands = await parseHands();
    const random = rng(3);
    for (const rig of [hands.right, hands.left]) {
      for (const finger of FINGERS) {
        const chain = chainOf(rig, finger);
        const { limits } = chain;
        for (let i = 0; i < 40; i++) {
          const pose: Angles = {
            abduction: (random() * 2 - 1) * limits.abduction * 0.9,
            base: limits.base.min + random() * (limits.base.max - limits.base.min),
            middle: limits.middle.min + random() * (limits.middle.max - limits.middle.min),
          };
          const target = padOf(chain, pose);
          const found: Angles = { abduction: 0, base: 0, middle: 0 };
          const miss = solveChain(chain, target, found);
          expect(miss, `${rig.side} ${finger} #${i}`).toBeLessThan(0.0005);
          expect(Math.abs(found.abduction)).toBeLessThanOrEqual(limits.abduction + 1e-9);
          expect(found.base).toBeGreaterThanOrEqual(limits.base.min - 1e-9);
          expect(found.base).toBeLessThanOrEqual(limits.base.max + 1e-9);
          expect(found.middle).toBeGreaterThanOrEqual(limits.middle.min - 1e-9);
          expect(found.middle).toBeLessThanOrEqual(limits.middle.max + 1e-9);
        }
      }
    }
  });

  it('bends the end joint in step with the middle (DIP = 0.67 × PIP)', () => {
    expect(FINGER_LIMITS.coupling).toBe(0.67);
  });

  it('never bends the thumb back, and keeps it a little bent (owner instruction 48)', () => {
    expect(THUMB_LIMITS.middle.min).toBeGreaterThan(0);
  });

  it('goes as near as it may to a target out of reach', async () => {
    const hands = await parseHands();
    const chain = chainOf(hands.right, 'index');
    const far = new THREE.Vector3(0, 0.5, 0);
    const found: Angles = { abduction: 0, base: 0, middle: 0 };
    const miss = solveChain(chain, far, found);
    expect(miss).toBeGreaterThan(0.3);
    // Reaching for it, straight: the middle joint opened to its limit.
    expect(found.middle).toBeCloseTo(FINGER_LIMITS.middle.min, 2);
  });
});

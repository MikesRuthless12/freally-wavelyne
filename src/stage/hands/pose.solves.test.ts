/**
 * ⛔⛔ **A FRAME SOLVES ONLY WHAT IT USES** (PRD § 7's frame budget, TASK-384).
 *
 * ▶ Measured in the 0.9.0 release window on the probe's busiest song: the hands were about 60 %
 * of the stage's frame, and the fingers' IK nearly all of that — 26 solves a frame, a sixth of
 * them a target the same finger had just been solved for, and an idle finger solving the key it
 * left and the key it goes to when it rests nearer one of them. Each answer is a pure function
 * of the finger and its target (`ik.ts`), so neither is solved: the answer is the same either way.
 */

import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';

import { parseHands } from '../../score/test/models';
import { FRET_THUMB_LIMITS } from '../frets/pose';
import type * as ik from './ik';
import { solveChain } from './ik';
import { driver, fingerTarget, reach, type Strike } from './pose';
import { FINGERS } from './rig';

vi.mock('./ik', async (importOriginal) => {
  const actual = await importOriginal<typeof ik>();
  return { ...actual, solveChain: vi.fn(actual.solveChain) };
});

const solves = vi.mocked(solveChain);

const strike = (on: number, off: number, pitch: number): Strike => ({
  on,
  off,
  pitch,
  vel: 90,
  passing: false,
});

describe('an idle finger (TASK-384)', () => {
  // Two notes five seconds apart at 120 bpm: between them the finger rests.
  const strikes = [strike(0, 100, 60), strike(5000, 5100, 64)];
  const relaxed = new THREE.Vector3(0.01, 0.2, 0.03);

  it.each([
    ['nearer the key it left', 900, 60],
    ['nearer the key it goes to', 4200, 64],
  ])('asks only where the key it rests %s is', (_, t, pitch) => {
    const asked: number[] = [];
    const contact = (p: number, press: number, out: THREE.Vector3) => {
      asked.push(p);
      return out.set(p * 0.01, 0.05 + press, -0.04);
    };
    const out = new THREE.Vector3();
    const down = fingerTarget(strikes, t, 120, 0, relaxed, false, out, contact, () => 0.002);
    expect(down).toBe(false);
    expect(asked).toEqual([pitch]);
  });

  it('still asks for both keys while it travels from one to the other', () => {
    const asked: number[] = [];
    const contact = (p: number, press: number, out: THREE.Vector3) => {
      asked.push(p);
      return out.set(p * 0.01, 0.05 + press, -0.04);
    };
    // A quarter note's gap: under a beat and its lift and descent, so it travels.
    const close = [strike(0, 100, 60), strike(400, 500, 64)];
    fingerTarget(close, 250, 120, 0, relaxed, false, new THREE.Vector3(), contact);
    expect(asked).toEqual([60, 64]);
  });
});

describe("a finger's reach (TASK-384)", () => {
  it('is not solved again for the target it was just solved for, and lands the same', async () => {
    const hands = await parseHands();
    const drive = driver(hands.right);
    drive.rig.root.position.set(0.02, 0.05, 0.06);
    drive.rig.root.updateMatrixWorld(true);
    for (const finger of FINGERS) {
      const goal = new THREE.Vector3();
      drive.rig.fingers[finger].bones[2].getWorldPosition(goal);
      goal.add(new THREE.Vector3(0.004, -0.006, 0.003));
      const first = new THREE.Vector3();
      const again = new THREE.Vector3();
      solves.mockClear();
      reach(drive, finger, goal, first);
      const turned = drive.rig.fingers[finger].bones.map((bone) => bone.quaternion.toArray());
      reach(drive, finger, goal, again);
      expect(solves, finger).toHaveBeenCalledTimes(1);
      expect(again.toArray(), finger).toEqual(first.toArray());
      expect(
        drive.rig.fingers[finger].bones.map((bone) => bone.quaternion.toArray()),
        finger,
      ).toEqual(turned);
    }
  });

  it('is solved again once its hand has moved, or its limits have changed', async () => {
    const hands = await parseHands();
    const drive = driver(hands.right);
    drive.rig.root.updateMatrixWorld(true);
    const goal = new THREE.Vector3();
    drive.rig.fingers.thumb.bones[2].getWorldPosition(goal);
    goal.y -= 0.004;
    const pad = new THREE.Vector3();
    solves.mockClear();
    reach(drive, 'thumb', goal, pad);
    drive.rig.root.position.x += 0.001;
    drive.rig.root.updateMatrixWorld(true);
    reach(drive, 'thumb', goal, pad);
    expect(solves).toHaveBeenCalledTimes(2);
    // The guitar's thumb (`fretDriver`): the same target under other limits is another answer.
    drive.fingers.thumb.chain.limits = FRET_THUMB_LIMITS;
    reach(drive, 'thumb', goal, pad);
    expect(solves).toHaveBeenCalledTimes(3);
  });
});

/**
 * The hands on their sticks (PRD FR-148; owner instruction 116): each hand placed from its
 * stick's fulcrum by the matched grip — the thumb's and the index finger's pads pinching the
 * stick at the fulcrum, the other fingers closed round it loosely — whatever the stroke, and the
 * mirror for a left-handed drummer.
 */

import type * as THREE from 'three';
import { beforeAll, describe, expect, it } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import { mockKitPlan } from '../../score/test/ipc-mock-kit';
import type { Arrangement } from '../../bindings/score';
import { parseHands } from '../../score/test/models';
import { driver, type HandDriver } from '../hands/pose';
import type { Finger, Side } from '../hands/rig';
import { STICK } from './layout';
import { kitSong, poseKitHands, stickOf, stickPose, type KitSong, type StickPose } from './pose';

const arrangement = (
  GENERATIONS.records[2] as unknown as { playable: { arrangement: Arrangement } }
).playable.arrangement;

let drivers: { right: HandDriver; left: HandDriver };
beforeAll(async () => {
  const hands = await parseHands();
  drivers = { right: driver(hands.right), left: driver(hands.left) };
});

/** Where finger `finger`'s pad of `side`'s hand is now (stage). */
function pad(side: Side, finger: Finger): THREE.Vector3 {
  const chain = drivers[side].rig.fingers[finger];
  chain.bones[2].updateWorldMatrix(true, false);
  return chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
}

/** How far `p` is from the stick's surface (m; inside negative), and along it from the fulcrum. */
function fromStick(p: THREE.Vector3, stick: StickPose): { surface: number; along: number } {
  const rel = p.clone().sub(stick.fulcrum);
  const along = rel.dot(stick.dir);
  return {
    surface: rel.addScaledVector(stick.dir, -along).length() - STICK.diameter / 2,
    along,
  };
}

/** The stick `side`'s hand holds at `t`: its own, or for a left-handed drummer the mirror's. */
function held(song: KitSong, side: Side, t: number): StickPose {
  const posed: Side = song.leftHanded ? (side === 'right' ? 'left' : 'right') : side;
  const stick = stickOf(song, posed, t, stickPose());
  if (song.leftHanded) {
    for (const v of [stick.fulcrum, stick.tip, stick.contact]) v.x = -v.x;
    stick.dir.x = -stick.dir.x;
  }
  return stick;
}

describe('the hands on their sticks (PRD FR-148)', () => {
  it.each([false, true])(
    'pinch each stick at its fulcrum with the thumb and the index finger, the others round it (left-handed: %s)',
    (leftHanded) => {
      const song = kitSong(
        mockKitPlan(arrangement, { leftHanded, openHanded: false }),
        arrangement.bpm,
        arrangement.loopTicks,
        leftHanded,
      );
      for (let t = 0; t < song.motion.loopMs; t += song.motion.loopMs / 37) {
        poseKitHands(song, t, drivers);
        for (const side of ['right', 'left'] as const) {
          const stick = held(song, side, t);
          for (const finger of ['thumb', 'index'] as const) {
            const { surface, along } = fromStick(pad(side, finger), stick);
            expect(Math.abs(surface), `${side} ${finger} at ${t.toFixed(0)}`).toBeLessThan(0.003);
            expect(Math.abs(along), `${side} ${finger} at ${t.toFixed(0)}`).toBeLessThan(0.012);
          }
          // ⛔ Closed round it, every finger on the stick (the owner, 2026-10-31: *"the drumsticks
          // aren't in the drummers hands"*: the middle, ring and little fingers hung 7, 9 and 20 mm
          // off it, an open hand beside a stick).
          for (const finger of ['middle', 'ring', 'little'] as const) {
            const { surface } = fromStick(pad(side, finger), stick);
            expect(surface * 1000, `${side} ${finger} off the stick (mm)`).toBeLessThan(4);
            expect(surface * 1000, `${side} ${finger} into the stick (mm)`).toBeGreaterThan(-4);
          }
          // The wrist a hand's length behind the fulcrum, on the stick's butt side.
          const wrist = drivers[side].rig.root.position;
          const toWrist = wrist.clone().sub(stick.fulcrum);
          expect(toWrist.length()).toBeGreaterThan(0.07);
          expect(toWrist.length()).toBeLessThan(0.14);
          expect(toWrist.dot(stick.dir)).toBeLessThan(0);
        }
      }
    },
  );

  it('rest with their sticks low over the hats and the snare when nothing plays', () => {
    const song = kitSong(null, 120, 0);
    poseKitHands(song, 0, drivers);
    // The crossed grip: the right hand over the hats on the left, the left by the snare.
    const right = drivers.right.rig.root.position;
    const left = drivers.left.rig.root.position;
    expect(right.y).toBeGreaterThan(left.y);
    expect(right.y).toBeLessThan(1.05);
    expect(left.y).toBeGreaterThan(0.6);
  });
});

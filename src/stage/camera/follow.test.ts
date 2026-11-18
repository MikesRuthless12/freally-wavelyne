import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { Follower } from './follow';
import { HAND_SHOTS_OF, handFraming, handShotPose, isHandShot } from './handShots';

const FRAME = 1000 / 60;

describe('the point a hand shot follows (TASK-380)', () => {
  it('jumps to its first place, then glides to a new one without overshooting', () => {
    const f = new Follower(250);
    const there = new THREE.Vector3(0.3, 0, 0);
    f.follow(new THREE.Vector3(), FRAME);
    expect(f.value.length()).toBe(0);
    let last = 0;
    let frames = 0;
    while (f.follow(there, FRAME) && frames < 600) {
      // Always on its way, never past it.
      expect(f.value.x).toBeGreaterThanOrEqual(last - 1e-12);
      expect(f.value.x).toBeLessThanOrEqual(0.3 + 1e-9);
      last = f.value.x;
      frames++;
    }
    // Most of the way in its time, settled not long after.
    expect(frames).toBeGreaterThan(10);
    expect(frames).toBeLessThan(120);
    expect(f.value.distanceTo(there)).toBeLessThan(1e-3);
  });

  it('moves smoothly: no frame jumps more than its share of the way', () => {
    const f = new Follower(250);
    f.snap(new THREE.Vector3());
    const there = new THREE.Vector3(0.3, 0, 0);
    let biggest = 0;
    for (let i = 0; i < 120; i++) {
      const before = f.value.x;
      f.follow(there, FRAME);
      biggest = Math.max(biggest, f.value.x - before);
    }
    expect(biggest).toBeLessThan(0.3 / 5);
  });

  it('after a pause, takes no leap', () => {
    const f = new Follower(250);
    f.snap(new THREE.Vector3());
    f.follow(new THREE.Vector3(0.3, 0, 0), 60_000);
    expect(f.value.x).toBeLessThan(0.3);
  });

  it('at Reduce motion holds still, and jumps once the hand has gone a step away', () => {
    const f = new Follower(250);
    f.snap(new THREE.Vector3());
    expect(f.follow(new THREE.Vector3(0.05, 0, 0), FRAME, 0.12)).toBe(false);
    expect(f.value.x).toBe(0);
    f.follow(new THREE.Vector3(0.2, 0, 0), FRAME, 0.12);
    expect(f.value.x).toBe(0.2);
  });
});

describe('the hand shots each stand has (TASK-380)', () => {
  it('a piano its left and right hand, a guitar its fretting and picking hand, the kit its hands and feet, the pads and a touched instrument their hands', () => {
    expect(HAND_SHOTS_OF).toEqual({
      piano: ['leftHand', 'rightHand'],
      guitar: ['frettingHand', 'pickingHand'],
      pads: ['hands'],
      kit: ['hands', 'feet'],
      touch: ['hands'],
    });
    expect(handFraming('guitar', 'leftHand')).toBeNull();
    expect(isHandShot('front')).toBe(false);
    expect(isHandShot('feet')).toBe(true);
  });

  it('frames the stretch around the hand from the stand’s own way of looking, raised where asked', () => {
    const base = {
      position: new THREE.Vector3(0, 1.2, 1.5),
      target: new THREE.Vector3(0, 0.86, -0.2),
      fov: 26,
      up: new THREE.Vector3(0, 1, 0),
    };
    const framing = handFraming('piano', 'leftHand')!;
    const focus = new THREE.Vector3(-0.3, 0.8, -0.06);
    const pose = handShotPose(base, framing, focus, 16 / 10);
    expect(pose.target.distanceTo(focus)).toBe(0);
    // From in front of the keys, 40° above them.
    const back = pose.position.clone().sub(focus);
    expect(back.z).toBeGreaterThan(0);
    expect((Math.asin(back.y / back.length()) * 180) / Math.PI).toBeCloseTo(40, 6);
    // The hand's stretch fills the width: its ends at the frame's edges.
    const camera = new THREE.PerspectiveCamera(pose.fov, 16 / 10, 0.01, 10);
    camera.position.copy(pose.position);
    camera.up.copy(pose.up);
    camera.lookAt(pose.target);
    camera.updateMatrixWorld(true);
    const right = new THREE.Vector3(1, 0, 0)
      .applyQuaternion(camera.quaternion)
      .multiplyScalar(framing.width / 2);
    const edge = focus.clone().add(right).project(camera);
    expect(edge.x).toBeGreaterThan(0.9);
    expect(edge.x).toBeLessThanOrEqual(1 + 1e-9);
    // A fresh pose each time: a move keeps its end by reference.
    expect(handShotPose(base, framing, focus, 16 / 10)).not.toBe(pose);
  });
});

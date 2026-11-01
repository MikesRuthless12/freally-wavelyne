import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { DRESSING, ViewRig } from './rig';
import { RISE, VIEW_MS, ViewMove, ViewPath } from './transition';
import { sidePose, topPose, type CameraPose, type Shot } from './shots';
import { frontPose, frontViewFor } from './shots';

const anchor = new THREE.Vector3(0, 1.003, -0.95);
/** The standard three (the hand shots follow a hand: a moving end, below). */
type Standard = 'front' | 'top' | 'side';
const POSES: Record<Standard, CameraPose> = {
  front: frontPose(frontViewFor('grand'), 16 / 10),
  top: topPose(anchor, 16 / 10),
  side: sidePose(16 / 10),
};
const PAIRS: [Standard, Standard][] = [
  ['front', 'top'],
  ['top', 'side'],
  ['side', 'front'],
  ['top', 'front'],
  ['side', 'top'],
  ['front', 'side'],
];
/** A grand's case, closed. */
const CASE = new THREE.Box3(new THREE.Vector3(-0.8, 0, -2.72), new THREE.Vector3(0.79, 1.0, 0.02));

describe('the path between two shots', () => {
  it.each(PAIRS)('from %s to %s starts and ends exactly on each, its view and lens too', (a, b) => {
    const path = new ViewPath(POSES[a], POSES[b], CASE);
    const start = path.at(0);
    const end = path.at(1);
    expect(start.position.distanceTo(POSES[a].position)).toBeLessThan(1e-9);
    expect(end.position.distanceTo(POSES[b].position)).toBeLessThan(1e-9);
    expect(start.target.distanceTo(POSES[a].target)).toBeLessThan(1e-9);
    expect(end.target.distanceTo(POSES[b].target)).toBeLessThan(1e-9);
    expect(start.fov).toBeCloseTo(POSES[a].fov, 9);
    expect(end.fov).toBeCloseTo(POSES[b].fov, 9);
    expect(end.up.distanceTo(POSES[b].up)).toBeLessThan(1e-9);
  });

  it.each(PAIRS)(
    'from %s to %s rises over the straight line and never passes through the piano',
    (a, b) => {
      const path = new ViewPath(POSES[a], POSES[b], CASE);
      const straight = POSES[a].position.clone().lerp(POSES[b].position, 0.5);
      expect(path.middle.y).toBeGreaterThanOrEqual(straight.y + RISE - 1e-9);
      expect(path.enters(CASE)).toBe(false);
    },
  );

  it('climbs higher when the straight path would pass through what stands in the way', () => {
    const low = new THREE.Box3(new THREE.Vector3(-0.5, 0, -0.5), new THREE.Vector3(0.5, 1.9, 0.5));
    const from: CameraPose = { ...POSES.front, position: new THREE.Vector3(-1.5, 1, 0) };
    const to: CameraPose = { ...POSES.front, position: new THREE.Vector3(1.5, 1, 0) };
    const clear = new ViewPath(from, to, low);
    expect(clear.enters(low)).toBe(false);
    expect(clear.middle.y).toBeGreaterThan(1 + RISE);
  });
});

describe('a path from a close-up', () => {
  it('stays as straight as it can when it sets off inside what stands in the way', () => {
    const box = new THREE.Box3(new THREE.Vector3(-1, 0, -1), new THREE.Vector3(1, 1.5, 1));
    const from: CameraPose = { ...POSES.front, position: new THREE.Vector3(0, 1.1, 0.04) };
    const path = new ViewPath(from, POSES.top, box);
    const straight = from.position.clone().lerp(POSES.top.position, 0.5);
    expect(path.middle.y).toBeCloseTo(straight.y + RISE, 9);
  });
});

describe('the move', () => {
  it('lasts 1,400 ms, 700 at Quick, and is a cut at Reduce', () => {
    expect(VIEW_MS).toEqual({ normal: 1400, quick: 700, reduce: 0 });
    const path = new ViewPath(POSES.front, POSES.top, CASE);
    for (const ms of Object.values(VIEW_MS)) {
      const move = new ViewMove(path, 1000, ms);
      expect(move.done(1000 + ms)).toBe(true);
      if (ms > 0) {
        expect(move.done(1000 + ms - 1)).toBe(false);
        expect(move.pose(1000).position.distanceTo(POSES.front.position)).toBeLessThan(1e-9);
      } else expect(move.pose(1000).position.distanceTo(POSES.top.position)).toBeLessThan(1e-9);
    }
  });

  it('eases in and out: it sets off and arrives gently', () => {
    const move = new ViewMove(new ViewPath(POSES.front, POSES.top, CASE), 0, 1400);
    const step = (t: number) => move.pose(t + 14).position.distanceTo(move.pose(t).position);
    expect(step(0)).toBeLessThan(step(700) / 20);
    expect(step(1386)).toBeLessThan(step(700) / 20);
  });
});

describe('the rig', () => {
  const rig = () =>
    new ViewRig(
      (shot) => POSES[shot as Standard],
      () => CASE,
    );
  const camera = () => {
    const c = new THREE.PerspectiveCamera(34, 16 / 10, 0.05, 50);
    c.position.copy(POSES.front.position);
    c.lookAt(POSES.front.target);
    return c;
  };

  it('closes the piano for Top and turns the sheets for Side, in step with the camera', () => {
    const r = rig();
    const c = camera();
    r.go('top', c, POSES.front.target, 0, 1400);
    expect(r.dressingAt(0)).toEqual(DRESSING.front);
    expect(r.dressingAt(700).lay).toBeCloseTo(0.5, 9);
    expect(r.apply(c, 1400)).toBe(false);
    expect(r.dressingAt(1400)).toEqual(DRESSING.top);
    r.go('side', c, POSES.top.target, 2000, 1400);
    expect(r.dressingAt(2700)).toEqual({ lay: 0.5, fan: 0.5 });
  });

  it('turned back mid-move, goes back from where it is, taking as long as it had gone', () => {
    const r = rig();
    const c = camera();
    r.go('top', c, POSES.front.target, 0, 1400);
    r.apply(c, 500);
    const there = c.position.clone();
    r.go('front', c, r.target(500), 500, 1400);
    r.apply(c, 500);
    expect(c.position.distanceTo(there), 'no jump').toBeLessThan(1e-9);
    expect(r.dressingAt(500).lay).toBeCloseTo(500 / 1400, 9);
    expect(r.apply(c, 999)).toBe(true);
    expect(r.apply(c, 1000)).toBe(false);
    expect(c.position.distanceTo(POSES.front.position)).toBeLessThan(1e-9);
    expect(r.dressingAt(1000)).toEqual(DRESSING.front);
  });

  it('on to a third shot mid-move, sets off from where it is for the whole length', () => {
    const r = rig();
    const c = camera();
    r.go('top', c, POSES.front.target, 0, 1400);
    r.apply(c, 500);
    r.go('side', c, r.target(500), 500, 1400);
    expect(r.apply(c, 1899)).toBe(true);
    expect(r.apply(c, 1900)).toBe(false);
    expect(c.position.distanceTo(POSES.side.position)).toBeLessThan(1e-9);
    expect(r.dressingAt(1900)).toEqual(DRESSING.side);
  });

  it('arrives framed for the stage as it is then, though the window changed on the way', () => {
    let wide = true;
    const narrow: CameraPose = { ...POSES.top, position: POSES.top.position.clone().setY(3) };
    const r = new ViewRig(
      (shot) => (shot === 'top' && !wide ? narrow : POSES[shot as Standard]),
      () => CASE,
    );
    const c = camera();
    r.go('top', c, POSES.front.target, 0, 1400);
    r.apply(c, 700);
    wide = false;
    expect(r.apply(c, 1400)).toBe(false);
    expect(c.position.distanceTo(narrow.position)).toBeLessThan(1e-9);
  });

  it('arrives on a hand shot whose hand moved all the way there, never jumping (TASK-380)', () => {
    // The hand slides 0.3 m along the keys over the move: its shot's pose moves with it.
    let at = 0;
    const hand = (now: number): CameraPose => {
      const x = Math.min(now / 1400, 1) * 0.3;
      return {
        position: new THREE.Vector3(x, 1.1, 0.35),
        target: new THREE.Vector3(x, 0.86, -0.06),
        fov: 30,
        up: new THREE.Vector3(0, 1, 0),
      };
    };
    const r = new ViewRig(
      (shot: Shot) => (shot === 'leftHand' ? hand(at) : POSES[shot as Standard]),
      () => CASE,
    );
    const c = camera();
    r.go('leftHand', c, POSES.front.target, 0, 1400);
    let last = c.position.clone();
    let biggest = 0;
    for (at = 0; at <= 1400; at += 1000 / 60) {
      r.apply(c, at);
      biggest = Math.max(biggest, c.position.distanceTo(last));
      last = c.position.clone();
    }
    at = 1400;
    expect(r.apply(c, 1400)).toBe(false);
    expect(c.position.distanceTo(hand(1400).position)).toBeLessThan(1e-9);
    // One frame's step never more than a few centimetres: no jump on arrival.
    expect(biggest).toBeLessThan(0.08);
    // After arriving, it stays on the hand as the hand goes on.
    at = 1500;
    r.apply(c, 1500);
    expect(c.position.distanceTo(hand(1500).position)).toBeLessThan(1e-9);
  });

  it('jumps straight to a shot with nothing moving', () => {
    const r = rig();
    r.jump('top');
    expect(r.moving).toBe(false);
    expect(r.dressingAt(0)).toEqual(DRESSING.top);
    const c = camera();
    r.apply(c, 0);
    expect(c.position.distanceTo(POSES.top.position)).toBeLessThan(1e-9);
  });
});

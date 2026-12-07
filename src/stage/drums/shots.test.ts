/**
 * The drum kit's shots (PRD FR-148, FR-030's three): Front from the audience a little above the
 * kit, Top straight down with the drummer at the bottom, Side from the drummer's right seeing
 * both feet and the hands — checked against the model itself, a ray from the camera to each foot
 * meeting that foot first.
 */
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { beforeAll, describe, expect, it } from 'vitest';

import { modelBytes, withoutImages } from '../../score/test/glb';
import { applyPose, kitShotPose, type CameraPose } from '../camera/shots';
import { SHEET_H } from '../sheets/paper';
import { FEET, ZONES, toStage } from './layout';

const ASPECTS = [21 / 9, 16 / 9, 16 / 10, 4 / 3];

let kit: THREE.Object3D;
let topAnchor: THREE.Vector3;
beforeAll(async () => {
  kit = (await new GLTFLoader().parseAsync(withoutImages(modelBytes('drumkit')), '')).scene;
  kit.updateMatrixWorld(true);
  topAnchor = kit.getObjectByName('sheet_anchor_top')!.getWorldPosition(new THREE.Vector3());
});

function seen(pose: CameraPose, aspect: number, p: THREE.Vector3) {
  const camera = new THREE.PerspectiveCamera(pose.fov, aspect, 0.01, 50);
  applyPose(camera, pose);
  camera.updateMatrixWorld();
  return p.clone().project(camera);
}

const inFrame = (ndc: THREE.Vector3) =>
  Math.abs(ndc.x) <= 0.95 && Math.abs(ndc.y) <= 0.95 && ndc.z < 1;

/** The mesh a ray from `from` to `to` meets first, by name, or none before it. */
function firstHit(from: THREE.Vector3, to: THREE.Vector3): string | null {
  const ray = new THREE.Raycaster(from, to.clone().sub(from).normalize());
  ray.far = from.distanceTo(to) + 0.02;
  const hit = ray.intersectObject(kit, true).find((h) => (h.object as THREE.Mesh).isMesh);
  return hit ? hit.object.name : null;
}

/** Points on a shoe's top and outer side: over the ankle, the instep, the ball, the toes. */
function shoe(side: 'right' | 'left'): THREE.Vector3[] {
  const ankle = toStage(FEET[side].ankle);
  const ball = toStage(FEET[side].ball);
  const ahead = ball.clone().sub(ankle).normalize();
  const up = (p: THREE.Vector3, y: number) => p.clone().setY(p.y + y);
  return [
    up(ankle, 0.045),
    up(ankle.clone().lerp(ball, 0.5), 0.035),
    up(ball, 0.025),
    up(ball.clone().addScaledVector(ahead, 0.06), 0.015),
    ankle.clone().setX(ankle.x + 0.05),
    ball.clone().setX(ball.x + 0.05),
  ];
}

describe('the drum kit’s shots', () => {
  it.each(ASPECTS)(
    'frames the kit from the audience a little above it in Front at %f',
    (aspect) => {
      const pose = kitShotPose('front', aspect, topAnchor);
      // Beyond the kick's front head, looking back at the drummer, from above the kit.
      expect(pose.position.z).toBeLessThan(-1.5);
      expect(pose.position.y).toBeGreaterThan(1.1);
      expect(pose.target.z).toBeGreaterThan(pose.position.z);
      for (const zone of ['crash_left', 'china', 'kick', 'tom_4'] as const)
        expect(inFrame(seen(pose, aspect, toStage(ZONES[zone]))), zone).toBe(true);
    },
  );

  it.each(ASPECTS)(
    'looks straight down in Top, the drummer at the bottom, the sheets beyond the kick at %f',
    (aspect) => {
      const pose = kitShotPose('top', aspect, topAnchor);
      expect(pose.position.x).toBeCloseTo(pose.target.x, 9);
      expect(pose.position.z).toBeCloseTo(pose.target.z, 9);
      const throne = seen(pose, aspect, new THREE.Vector3(0, 0.56, 0));
      const kick = seen(pose, aspect, toStage(ZONES.kick));
      expect(throne.y).toBeLessThan(kick.y);
      const sheets = seen(pose, aspect, topAnchor.clone().setZ(topAnchor.z - SHEET_H / 2));
      expect(inFrame(sheets)).toBe(true);
      expect(sheets.y).toBeGreaterThan(kick.y);
    },
  );

  it.each(ASPECTS)(
    'sees both feet and the hands’ pieces from the drummer’s right in Side at %f',
    (aspect) => {
      const pose = kitShotPose('side', aspect, topAnchor);
      expect(pose.position.x).toBeGreaterThan(0.6);
      for (const side of ['right', 'left'] as const) {
        const points = shoe(side);
        for (const p of points) expect(inFrame(seen(pose, aspect, p)), side).toBe(true);
        // Most of each shoe in sight: nothing of the kit in front of it.
        const shown = points.filter((p) => {
          const hit = firstHit(pose.position, p);
          return hit === null || hit.startsWith(`foot_${side}`);
        });
        expect(shown.length, `${side} foot`).toBeGreaterThanOrEqual(4);
      }
      for (const zone of ['snare', 'hihat_bow'] as const) {
        const over = toStage(ZONES[zone]).setY(toStage(ZONES[zone]).y + 0.08);
        expect(inFrame(seen(pose, aspect, over)), zone).toBe(true);
        expect(firstHit(pose.position, over), zone).toBeNull();
      }
    },
  );

  it('mirrors with a left-handed kit: Side from the floor toms’ side, Front and Top about the middle', () => {
    const right = kitShotPose('side', 16 / 10, topAnchor);
    const left = kitShotPose('side', 16 / 10, topAnchor, false, true);
    expect(left.position.x).toBeCloseTo(-right.position.x, 9);
    // Settings → Side from the other end turns it round again.
    expect(kitShotPose('side', 16 / 10, topAnchor, true, true).position.x).toBeCloseTo(
      right.position.x,
      9,
    );
    for (const shot of ['front', 'top'] as const) {
      const r = kitShotPose(shot, 16 / 10, topAnchor);
      const l = kitShotPose(shot, 16 / 10, topAnchor, false, true);
      expect(l.target.x).toBeCloseTo(-r.target.x, 6);
    }
  });
});

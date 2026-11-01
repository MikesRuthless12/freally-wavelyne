import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { KEYBOARD_WIDTH, KEYTOP_HEIGHT } from '../pianos/keys';
import { parsePiano, type PianoId } from '../pianos/load';
import { SHEET_H, SHEET_W } from '../sheets/paper';
import { lidX } from '../sheets/poses';
import { modelBytes, withoutImages } from '../../score/test/models';
import { SHOTS, applyPose, shotPose, sidePose, topPose } from './shots';

const PIANOS: PianoId[] = ['grand', 'acoustic', 'upright', 'honkytonk'];
/** The window shapes a plugin opens at, wide to narrow, and the standalone's 16:10. */
const ASPECTS = [21 / 9, 16 / 9, 16 / 10, 4 / 3, 1];

async function topAnchor(id: PianoId) {
  const piano = await parsePiano(id, withoutImages(modelBytes(id)));
  piano.root.updateMatrixWorld(true);
  return piano.root.getObjectByName('sheet_anchor_top')!.getWorldPosition(new THREE.Vector3());
}

/** Where `point` falls in a camera at `pose` (normalised device coordinates). */
function seen(pose: ReturnType<typeof topPose>, aspect: number, point: THREE.Vector3) {
  const camera = new THREE.PerspectiveCamera(pose.fov, aspect, 0.01, 50);
  applyPose(camera, pose);
  camera.updateMatrixWorld();
  return point.clone().project(camera);
}

describe('the shots', () => {
  it('are Front, Top and Side, in the order V steps through them', () => {
    expect(SHOTS).toEqual(['front', 'top', 'side']);
  });

  describe.each(PIANOS)('of the %s', (id) => {
    it.each(ASPECTS)(
      'frame the whole keyboard and five sheets on the lid in Top at %f',
      async (aspect) => {
        const anchor = await topAnchor(id);
        const pose = topPose(anchor, aspect);
        const across = lidX(4, 5) + SHEET_W / 2;
        const corners = [
          new THREE.Vector3(-KEYBOARD_WIDTH / 2, KEYTOP_HEIGHT, 0.02),
          new THREE.Vector3(KEYBOARD_WIDTH / 2, KEYTOP_HEIGHT, 0.02),
          new THREE.Vector3(-across, anchor.y, anchor.z - SHEET_H / 2),
          new THREE.Vector3(across, anchor.y, anchor.z - SHEET_H / 2),
        ];
        for (const corner of corners) {
          const at = seen(pose, aspect, corner);
          expect(Math.abs(at.x)).toBeLessThanOrEqual(0.93);
          expect(Math.abs(at.y)).toBeLessThanOrEqual(0.93);
        }
        // Filled, not lost in the middle: one way or the other it reaches the frame's edge.
        const reach = Math.max(
          ...corners.map((c) =>
            Math.max(...seen(pose, aspect, c).toArray().slice(0, 2).map(Math.abs)),
          ),
        );
        expect(reach).toBeGreaterThan(0.85);
      },
    );

    it('looks down on the keys with the piano’s back at the top of the frame', async () => {
      const pose = topPose(await topAnchor(id), 16 / 10);
      expect(pose.position.y).toBeGreaterThan(KEYTOP_HEIGHT + 1);
      const keys = seen(pose, 16 / 10, new THREE.Vector3(0, KEYTOP_HEIGHT, 0));
      const lid = seen(pose, 16 / 10, await topAnchor(id));
      expect(keys.y, 'the keys below the sheets').toBeLessThan(lid.y);
      // Leaning a little toward the player: the keys' fronts, their names, show.
      expect(pose.position.z).toBeGreaterThan(pose.target.z);
    });
  });

  it('stands Side beyond the treble end at keyboard height, looking back along the keys — or the bass end, mirrored', () => {
    const right = sidePose(16 / 10);
    expect(right.position.x).toBeGreaterThan(KEYBOARD_WIDTH / 2);
    expect(right.position.y).toBeCloseTo(KEYTOP_HEIGHT + 0.23, 6);
    expect(right.target.x).toBeLessThan(right.position.x);
    const left = sidePose(16 / 10, true);
    expect(left.position.x).toBeCloseTo(-right.position.x, 6);
    expect(left.target.x).toBeCloseTo(-right.target.x, 6);
  });

  it('widens Side’s lens on a narrow window, keeping what 16:10 shows across', () => {
    const across = (aspect: number) => {
      const pose = sidePose(aspect);
      return Math.atan(Math.tan((pose.fov * Math.PI) / 360) * aspect);
    };
    expect(across(4 / 3)).toBeCloseTo(across(16 / 10), 6);
    expect(sidePose(4 / 3).fov).toBeGreaterThan(sidePose(16 / 10).fov);
    expect(sidePose(21 / 9).fov).toBe(sidePose(16 / 10).fov);
  });

  it('frames Front as the front view always has: the keyboard across the window', async () => {
    const anchor = await topAnchor('grand');
    for (const aspect of ASPECTS) {
      const pose = shotPose('front', 'grand', aspect, anchor);
      const edge = seen(pose, aspect, new THREE.Vector3(KEYBOARD_WIDTH / 2, KEYTOP_HEIGHT, 0));
      expect(edge.x).toBeCloseTo(0.97, 1);
    }
  });
});

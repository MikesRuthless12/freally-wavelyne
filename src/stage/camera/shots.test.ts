import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { KEYBOARD_WIDTH, KEYTOP_HEIGHT } from '../pianos/keys';
import { parsePiano, type PianoId } from '../pianos/load';
import { SHEET_H, SHEET_W } from '../sheets/paper';
import { lidX } from '../sheets/poses';
import { modelBytes, withoutImages } from '../../score/test/models';
import { SHOTS, applyPose, pianoFace, shotPose, sidePose, topPose } from './shots';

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

/**
 * ⛔⛔ **THE WHOLE PIANO IN VIEW ON A SHORT STAGE** — TASK-387E (the owner, 2026-10-31: *"it
 * changes the piano's only to show the entire piano, upright piano, etc. when you have the stage
 * size smaller"*; his stage was about 2000 × 385, every piano's desk filling it, the keys cut off).
 */
describe('the pianos’ Front on a short stage', () => {
  const SHORT = 2000 / 385;
  const cornersOf = (box: THREE.Box3) =>
    [0, 1, 2, 3, 4, 5, 6, 7].map(
      (i) =>
        new THREE.Vector3(
          i & 1 ? box.max.x : box.min.x,
          i & 2 ? box.max.y : box.min.y,
          i & 4 ? box.max.z : box.min.z,
        ),
    );
  const inside = (p: THREE.Vector3) => p.z < 1 && Math.abs(p.x) <= 1 && Math.abs(p.y) <= 1;

  for (const id of PIANOS) {
    it(`shows all of the ${id}, centred, where the keyboard alone filled the width`, async () => {
      const piano = await parsePiano(id, withoutImages(modelBytes(id)));
      const box = pianoFace(piano.root)!;
      const anchor = await topAnchor(id);
      const before = shotPose('front', id, SHORT, anchor);
      const after = shotPose('front', id, SHORT, anchor, false, box);
      // ⚠ The old framing cut it off: the red this fixes.
      expect(
        cornersOf(box).every((c) => inside(seen(before, SHORT, c))),
        `⛔⛔ the ${id} was already whole on the old Front — no red`,
      ).toBe(false);
      for (const corner of cornersOf(box))
        expect(
          inside(seen(after, SHORT, corner)),
          `⛔⛔ a corner of the ${id} is out of frame`,
        ).toBe(true);
      const centre = seen(after, SHORT, box.getCenter(new THREE.Vector3()));
      expect(Math.abs(centre.x), `⛔⛔ the ${id} is not centred across`).toBeLessThan(0.05);
      expect(Math.abs(centre.y), `⛔⛔ the ${id} is not centred up and down`).toBeLessThan(0.05);
    });
  }
});

describe('the pianos’ Front on an ordinary stage', () => {
  for (const id of PIANOS) {
    it(`keeps the ${id}'s keyboard filling the width at 16:10, as before`, async () => {
      const piano = await parsePiano(id, withoutImages(modelBytes(id)));
      const anchor = await topAnchor(id);
      const before = shotPose('front', id, 16 / 10, anchor);
      const after = shotPose('front', id, 16 / 10, anchor, false, pianoFace(piano.root));
      expect(
        after.position.distanceTo(before.position),
        `⛔⛔ the ${id}'s Front moved on an ordinary stage`,
      ).toBeLessThan(1e-6);
    });
  }
});

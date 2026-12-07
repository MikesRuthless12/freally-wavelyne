import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { FINGERS, TONES, setDetail, setTone } from './rig';
import { parseHands } from '../../score/test/models';
import { WHITE_PITCH } from '../pianos/keys';
import { PLAYING_LANES } from './pose';
import { WRAP_TARGET, wrappedLights } from './skin';

describe('the hands model (PRD FR-014)', () => {
  it('has both hands, each with its 19 bones and five fingertips, and all six tones', async () => {
    const hands = await parseHands();
    for (const rig of [hands.right, hands.left]) {
      const bones = new Set<THREE.Object3D>();
      rig.root.traverse((node) => {
        if ((node as THREE.Bone).isBone) bones.add(node);
      });
      expect(bones.size).toBe(19);
      for (const finger of FINGERS) {
        const chain = rig.fingers[finger];
        expect(chain.bones).toHaveLength(3);
        // Each bone as long as its child sits along it; the last, to its pad.
        const lengths = [
          chain.bones[1].position.length(),
          chain.bones[2].position.length(),
          chain.pad.y,
        ];
        expect(lengths.every((l) => l > 0.01 && l < 0.06)).toBe(true);
      }
    }
    expect([...hands.tones.keys()]).toEqual([...TONES]);
  });

  it('runs each bone along its +y, the fingers into the keys and the backs up', async () => {
    const hands = await parseHands();
    hands.root.updateMatrixWorld(true);
    for (const rig of [hands.right, hands.left]) {
      for (const finger of FINGERS) {
        const [a, b, c] = rig.fingers[finger].bones;
        // A child sits on its parent's +y: the bones run along it.
        for (const child of [b, c]) {
          expect(Math.abs(child.position.x)).toBeLessThan(1e-5);
          expect(Math.abs(child.position.z)).toBeLessThan(1e-5);
          expect(child.position.y).toBeGreaterThan(0.01);
        }
        const along = new THREE.Vector3(0, 1, 0).transformDirection(a.matrixWorld);
        const back = new THREE.Vector3(0, 0, 1).transformDirection(a.matrixWorld);
        if (finger !== 'thumb') {
          expect(along.z, `${rig.side} ${finger} points into the keys`).toBeLessThan(-0.8);
          expect(back.y, `${rig.side} ${finger}'s back is up`).toBeGreaterThan(0.8);
        }
      }
      // The thumb on its side (owner instruction 48): its back faces away from
      // the fingers — the right hand's to the left (−x), the left's to the right.
      const thumb = rig.fingers.thumb.bones[2];
      const back = new THREE.Vector3(0, 0, 1).transformDirection(thumb.matrixWorld);
      const outward = rig.side === 'right' ? -1 : 1;
      expect(back.x * outward).toBeGreaterThan(0.7);
      expect(back.y).toBeGreaterThan(0.2);
    }
  });

  it('puts the left hand on the mirror of the right', async () => {
    const hands = await parseHands();
    hands.root.updateMatrixWorld(true);
    for (const finger of FINGERS) {
      const r = hands.right.fingers[finger].bones[2].getWorldPosition(new THREE.Vector3());
      const l = hands.left.fingers[finger].bones[2].getWorldPosition(new THREE.Vector3());
      expect(r.x).toBeCloseTo(-l.x, 5);
      expect(r.y).toBeCloseTo(l.y, 5);
      expect(r.z).toBeCloseTo(l.z, 5);
    }
  });

  it("plays each finger in its knuckle's lane, a little fanned, and the thumb a key beyond the index", async () => {
    const hands = await parseHands();
    hands.root.updateMatrixWorld(true);
    for (const rig of [hands.right, hands.left]) {
      const mirror = rig.side === 'right' ? 1 : -1;
      for (const finger of FINGERS.filter((f) => f !== 'thumb')) {
        const knuckle = rig.root.worldToLocal(
          rig.fingers[finger].bones[0].getWorldPosition(new THREE.Vector3()),
        );
        const lane = PLAYING_LANES[finger] * mirror;
        expect(Math.abs(lane - knuckle.x), `${rig.side} ${finger}`).toBeLessThan(0.005);
      }
    }
    expect(PLAYING_LANES.index - PLAYING_LANES.thumb).toBeCloseTo(WHITE_PITCH, 2);
  });

  it('swaps the tone on both skins, both levels, and shows one level', async () => {
    const hands = await parseHands();
    setTone(hands, 6);
    for (const rig of [hands.right, hands.left]) {
      for (const level of rig.parts) {
        expect(level[0]!.material).toBe(hands.tones.get(6));
        expect(level).toHaveLength(2);
      }
    }
    setDetail(hands, false);
    expect(hands.right.skins.map((s) => s.visible)).toEqual([false, true]);
  });
});

describe('the skin', () => {
  it('wraps the diffuse light of three’s physical model', () => {
    const chunk = THREE.ShaderChunk.lights_physical_pars_fragment;
    expect(chunk).toContain(WRAP_TARGET);
    const wrapped = wrappedLights(chunk);
    expect(wrapped).not.toContain(WRAP_TARGET);
    expect(wrapped).toContain('handscoreWrap');
  });
});

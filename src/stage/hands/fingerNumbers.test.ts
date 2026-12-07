import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';

import { FingerNumbers } from './fingerNumbers';
import { FINGERS } from './rig';

describe('the finger numbers (PRD FR-019)', () => {
  it('are ten sprites made once: switching them and moving them makes nothing new', () => {
    // jsdom draws no canvas; the digits' drawing is not what is tested here.
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const numbers = new FingerNumbers();
    expect(numbers.visible, 'off by default').toBe(false);
    const sprites = [...numbers.group.children] as THREE.Sprite[];
    const materials = sprites.map((sprite) => sprite.material);
    expect(sprites).toHaveLength(10);

    const pad = new THREE.Vector3();
    for (let frame = 0; frame < 50; frame++) {
      numbers.setVisible(frame % 2 === 0);
      for (const side of ['left', 'right'] as const) {
        for (const finger of FINGERS)
          numbers.place(side, finger, pad.set(frame, 0, 0), frame % 3 === 0);
      }
    }

    expect(numbers.group.children).toHaveLength(10);
    numbers.group.children.forEach((child, i) => {
      expect(child, 'the same sprite').toBe(sprites[i]);
      expect((child as THREE.Sprite).material, 'the same material').toBe(materials[i]);
    });
    // The last frame placed each number above its pad, lit on a pressing finger.
    const thumb = numbers.group.getObjectByName('right-thumb') as THREE.Sprite;
    expect(thumb.position.x).toBe(49);
    expect(thumb.position.y).toBeGreaterThan(0);
    expect(thumb.material.opacity).toBeLessThan(1);
    vi.restoreAllMocks();
  });
});

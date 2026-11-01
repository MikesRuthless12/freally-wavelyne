import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { pitchOf } from './pick';

describe('which key a pointer is on', () => {
  it('is the nearest ancestor named key_###, from any part of the key', () => {
    const key = new THREE.Object3D();
    key.name = 'key_060';
    const front = new THREE.Mesh();
    const label = new THREE.Mesh();
    label.name = 'label_60';
    key.add(front);
    front.add(label);
    expect(pitchOf(key)).toBe(60);
    expect(pitchOf(front)).toBe(60);
    expect(pitchOf(label)).toBe(60);
  });

  it('is no key off the keyboard, or outside A0–C8', () => {
    expect(pitchOf(null)).toBeNull();
    expect(pitchOf(new THREE.Mesh())).toBeNull();
    const wrong = new THREE.Object3D();
    wrong.name = 'key_120';
    expect(pitchOf(wrong)).toBeNull();
  });
});

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';

import { setClearcoat } from './materials';

/** A tiny model: a polished lacquer box, a satin one, a felt one. */
function model() {
  const lacquer = new THREE.MeshPhysicalMaterial({
    clearcoat: 1,
    clearcoatRoughness: 0.05,
    roughness: 0.25,
  });
  const satin = new THREE.MeshPhysicalMaterial({
    clearcoat: 0.6,
    clearcoatRoughness: 0.18,
    roughness: 0.45,
  });
  const felt = new THREE.MeshStandardMaterial({ roughness: 1 });
  const root = new THREE.Group();
  for (const material of [lacquer, satin, felt]) {
    root.add(new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.5, 0.5), material));
  }
  return { root, lacquer, satin };
}

describe('the pianos’ finishes (PRD § 9)', () => {
  it('switch clearcoat off at Low and give each material its own back', () => {
    const { root, lacquer, satin } = model();
    setClearcoat(root, false);
    expect([lacquer.clearcoat, satin.clearcoat]).toEqual([0, 0]);
    setClearcoat(root, true);
    expect(lacquer.clearcoat).toBe(1);
    expect(satin.clearcoat).toBeCloseTo(0.6, 6);
  });
});

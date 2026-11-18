import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { describe, expect, it } from 'vitest';

import { KEY_DIP, KEYTOP_HEIGHT, PIVOT_DEPTH, pivotAngle, place } from './keys';
import { keyNodes, parsePiano, type PianoId } from './load';
import { modelBytes, withoutImages } from '../../score/test/models';

const bytes = (id: PianoId) => withoutImages(modelBytes(id));

// The honky-tonk's image texture is taken out with the others' (jsdom cannot
// decode one); `scripts/models.test.mjs` holds its file too.
describe.each(['grand', 'acoustic', 'upright', 'honkytonk'] as PianoId[])('the %s model', (id) => {
  it('has all 88 keys, each on its balance rail where the stage puts it', async () => {
    const piano = await parsePiano(id, bytes(id));
    expect(piano.keys.size).toBe(88);
    piano.root.updateMatrixWorld(true);
    for (const [pitch, node] of piano.keys) {
      const at = node.getWorldPosition(new THREE.Vector3());
      expect(at.x).toBeCloseTo(place(pitch).x, 4);
      expect(at.y).toBeCloseTo(KEYTOP_HEIGHT, 4);
      expect(at.z).toBeCloseTo(-PIVOT_DEPTH, 4);
    }
  });

  it('a key turned on its rail dips its front edge 10 mm', async () => {
    const piano = await parsePiano(id, bytes(id));
    const key = piano.keys.get(60)!;
    key.rotation.x = pivotAngle(KEY_DIP);
    piano.root.updateMatrixWorld(true);
    // The front edge, in the key's own frame: PIVOT_DEPTH ahead of the rail.
    const front = key.localToWorld(new THREE.Vector3(0, 0, PIVOT_DEPTH));
    expect(KEYTOP_HEIGHT - front.y).toBeCloseTo(KEY_DIP, 4);
  });

  it('draws its unmoving case one mesh a finish, where it was (PRD § 7)', async () => {
    const raw = (await new GLTFLoader().parseAsync(bytes(id), '')).scene;
    const piano = await parsePiano(id, bytes(id));
    const box = (root: THREE.Object3D) => new THREE.Box3().setFromObject(root);
    expect(box(piano.root).min.distanceTo(box(raw).min)).toBeLessThan(1e-6);
    expect(box(piano.root).max.distanceTo(box(raw).max)).toBeLessThan(1e-6);
    const meshes = (root: THREE.Object3D) => {
      const all: THREE.Mesh[] = [];
      root.traverse((o) => (o as THREE.Mesh).isMesh && all.push(o as THREE.Mesh));
      return all;
    };
    expect(meshes(piano.root).length).toBeLessThan(meshes(raw).length - 5);
    // What stays its own: the keys, and what the view folds or the sheets find by name.
    expect(piano.keys.size).toBe(88);
    for (const name of [
      'lid',
      'lid_panel',
      'music_desk',
      'sheet_anchor_front',
      'sheet_anchor_top',
    ]) {
      expect(piano.root.getObjectByName(name), name).toBeDefined();
    }
    // The rest, at most one mesh a material (a grand's prop folds: its own).
    const loose = piano.root.children.filter(
      (o) => (o as THREE.Mesh).isMesh && o.name !== 'prop',
    ) as THREE.Mesh[];
    const materials = loose.map((mesh) => mesh.material);
    expect(new Set(materials).size).toBe(materials.length);
  });
});

describe('keyNodes', () => {
  it('refuses a model that lacks a key', () => {
    const root = new THREE.Group();
    for (let p = 21; p <= 107; p++) {
      const node = new THREE.Object3D();
      node.name = `key_${String(p).padStart(3, '0')}`;
      root.add(node);
    }
    expect(() => keyNodes(root, 'grand')).toThrow(/key_108/);
  });

  it('⛔ asks a shorter keyboard for its own keys only (TASK-951): the synth’s 61', () => {
    const root = new THREE.Group();
    for (let p = 36; p <= 96; p++) {
      const node = new THREE.Object3D();
      node.name = `key_${String(p).padStart(3, '0')}`;
      root.add(node);
    }
    const keys = keyNodes(root, 'synth');
    expect([...keys.keys()]).toEqual(Array.from({ length: 61 }, (_, i) => 36 + i));
    expect(() => keyNodes(root, 'grand')).toThrow(/no key_21$/);
  });
});

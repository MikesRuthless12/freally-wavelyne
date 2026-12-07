/**
 * The piano models (PRD FR-010, roadmap TASK-025): each `public/models/<id>.glb`
 * loaded once and kept, then cloned onto the stage. A model is a scene graph
 * whose 88 key nodes, `key_021` … `key_108`, each turn about their own origin,
 * the balance rail (`art/blender/keyboard.py`).
 */

import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

import { KEYS_OF, type PianoId } from './ids';

// ⚠ The names live in `ids.ts`, which three never reaches (TASK-372); here as they always were.
export { PIANOS, isPiano, type PianoId } from './ids';

/** A grand stands differently from an upright (its lid, its front shot). */
export const isGrand = (id: PianoId) => id === 'grand' || id === 'acoustic';

export interface PianoModel {
  id: PianoId;
  root: THREE.Object3D;
  /** Each key's node by MIDI pitch: 21–108, or a shorter keyboard's own (`KEYS_OF`). */
  keys: Map<number, THREE.Object3D>;
}

/**
 * Each keyboard's key nodes by pitch, over the keys it has (`KEYS_OF`, TASK-951); throws if
 * the model lacks one (the manifest gate's promise).
 */
export function keyNodes(root: THREE.Object3D, id: PianoId): Map<number, THREE.Object3D> {
  const keys = new Map<number, THREE.Object3D>();
  const [low, high] = KEYS_OF[id];
  for (let pitch = low; pitch <= high; pitch++) {
    const node = root.getObjectByName(`key_${String(pitch).padStart(3, '0')}`);
    if (!node) throw new Error(`the model has no key_${pitch}`);
    keys.set(pitch, node);
  }
  return keys;
}

/** Parsed models, so a model is fetched and parsed once however often it is wanted. */
const cache = new Map<string, Promise<THREE.Object3D>>();

/**
 * ⛔⛔ **Every model parsed and kept — what outlives a stage** (R1-2, the M3 review). Every stage
 * draws them: its copies share their geometry, materials and textures, and three's renderer
 * listens on each for its 'dispose'. A stage going lets them go in its renderer ([`letGo`]), or
 * the cache holds every old renderer — and its WebGL2 context — alive for good.
 */
const parsed = new Set<THREE.Object3D>();

/** What the cache keeps for every stage: see [`parsed`]. */
export const sharedModels = (): Iterable<THREE.Object3D> => parsed;

/**
 * Model `id`'s scene graph (`models/<id>.glb`), as parsed: shared — a piano
 * is cloned for the stage, the hands are used as they are.
 */
export function original(id: string, loader = new GLTFLoader()): Promise<THREE.Object3D> {
  let pending = cache.get(id);
  if (!pending) {
    pending = loader.loadAsync(`models/${id}.glb`).then((gltf) => {
      parsed.add(gltf.scene);
      return gltf.scene;
    });
    // A failed load is not kept: the next asking tries again.
    pending.catch(() => cache.delete(id));
    cache.set(id, pending);
  }
  return pending;
}

/**
 * ⛔ **Everything under `root` let go in every renderer that drew it** (R1-2): each geometry,
 * material, texture of a material and skeleton's bone texture told 'dispose' — three's own word,
 * which a renderer answers by freeing what it uploaded and dropping its listener, never by
 * spoiling the object: the next renderer to draw it uploads it again.
 */
export function letGo(root: THREE.Object3D): void {
  root.traverse((object) => {
    const mesh = object as Partial<THREE.SkinnedMesh>;
    mesh.geometry?.dispose();
    for (const material of mesh.material === undefined ? [] : [mesh.material].flat()) {
      for (const value of Object.values(material))
        if ((value as Partial<THREE.Texture> | null)?.isTexture) (value as THREE.Texture).dispose();
      material.dispose();
    }
    mesh.skeleton?.dispose();
  });
}

/** Model `id` for the stage: its own copy of the scene graph (materials and geometry shared), casting and catching shadows. */
export async function stageCopy(id: string): Promise<THREE.Object3D> {
  const root = (await original(id)).clone(true);
  root.name = id;
  root.traverse((obj) => {
    if ((obj as THREE.Mesh).isMesh) {
      obj.castShadow = true;
      obj.receiveShadow = true;
    }
  });
  return root;
}

/**
 * The parts the view moves (`viewState.ts`), and the desks the sheets stand on and find by name
 * (`../sheets/poses.ts`): a grand's music desk, an upright's upper panel.
 */
const OWN_NODES = new Set(['lid', 'music_desk', 'prop', 'upper_panel_pivot']);

/**
 * ⛔ The synth's parts the stage turns or lights (TASK-951): its wheels, its knobs, its octave
 * and program buttons and their lamps — each kept whole, never merged into the case.
 */
const MOVES = /^(knob_|pitch_wheel$|mod_wheel$|octave_|program_)/;

/** Scratch for `mergeCase`. */
const BAKE = new THREE.Matrix4();

/**
 * A piano's case in as few draw calls as it has finishes (PRD § 7: ≤ 250 a frame): every part
 * that never moves merged with the others of its material into one mesh, each draw then cast
 * once more for the shadow. The keys, which turn, and the parts that fold keep their own nodes.
 */
export function mergeCase(root: THREE.Object3D, keep: RegExp = MOVES): void {
  root.updateMatrixWorld(true);
  const toRoot = root.matrixWorld.clone().invert();
  // ⛔ By finish and by the attributes each mesh carries (Phase M14.2: a turned bell has no UVs
  // where a box beside it in the same brass has them), so only like geometry is merged.
  const finishes = new Map<string, { material: THREE.Material; meshes: THREE.Mesh[] }>();
  const walk = (node: THREE.Object3D) => {
    for (const child of node.children) {
      if (OWN_NODES.has(child.name) || /^key_\d/.test(child.name) || keep.test(child.name))
        continue;
      const mesh = child as THREE.Mesh;
      if (mesh.isMesh && !child.children.length && !Array.isArray(mesh.material)) {
        const geometry = mesh.geometry;
        const key = `${mesh.material.uuid} ${Object.keys(geometry.attributes).sort().join(',')} ${geometry.index ? 'i' : ''}`;
        const finish = finishes.get(key) ?? { material: mesh.material, meshes: [] };
        finish.meshes.push(mesh);
        finishes.set(key, finish);
      }
      walk(child);
    }
  };
  walk(root);
  for (const { material, meshes } of finishes.values()) {
    if (meshes.length < 2) continue;
    const merged = mergeGeometries(
      meshes.map((mesh) =>
        mesh.geometry.clone().applyMatrix4(BAKE.multiplyMatrices(toRoot, mesh.matrixWorld)),
      ),
    );
    // A set that would not merge stays as it was drawn.
    if (!merged) continue;
    const mesh = new THREE.Mesh(merged, material);
    mesh.name = `case_${material.name}`;
    root.add(mesh);
    for (const part of meshes) part.removeFromParent();
  }
}

/** The parsed pianos whose case is merged already: once each, and every copy shares it. */
const merged = new WeakSet<THREE.Object3D>();

/** A piano for the stage: its own copy of the scene graph, its case merged (`mergeCase`). */
export async function loadPiano(id: PianoId): Promise<PianoModel> {
  const model = await original(id);
  if (!merged.has(model)) {
    mergeCase(model);
    merged.add(model);
  }
  const root = await stageCopy(id);
  return { id, root, keys: keyNodes(root, id) };
}

/** For the tests: parse a model's bytes the way `loadPiano` would. */
export async function parsePiano(id: PianoId, bytes: ArrayBuffer): Promise<PianoModel> {
  const gltf = await new GLTFLoader().parseAsync(bytes, '');
  mergeCase(gltf.scene);
  return { id, root: gltf.scene, keys: keyNodes(gltf.scene, id) };
}

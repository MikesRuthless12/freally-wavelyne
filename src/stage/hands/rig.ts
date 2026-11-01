/**
 * The hands on the stage (PRD FR-014, roadmap TASK-038): `public/models/hands.glb`
 * loaded once, each hand a skinned mesh at two levels of detail on its own
 * armature, the chosen skin tone on both, the right level for the quality
 * preset.
 *
 * The model's frame is the stage's: a hand lies palm down with its wrist at
 * its armature's origin and its fingers toward −z (into the keys), the back of
 * the hand up. Each bone's local +y runs along it and its +z is the back of
 * its segment (the nail's side), so a finger bends about its bones' x
 * (`art/blender/hands.py`).
 *
 * ⛔ **Hands end at the wrist** (owner instruction 24) — the model has no
 * forearm, and nothing here adds one.
 */

import type * as THREE from 'three';

import { original } from '../pianos/load';
import { skinMaterial } from './skin';
import { DEFAULT_TONE, TONES, type Tone } from './tones';

export type Side = 'left' | 'right';
export type Finger = 'thumb' | 'index' | 'middle' | 'ring' | 'little';
/** Pianist's numbering: 1 thumb … 5 little finger. */
export const FINGERS: readonly Finger[] = ['thumb', 'index', 'middle', 'ring', 'little'];
export const fingerOf = (n: number): Finger => FINGERS[n - 1]!;

// ⛔ The six skin tones (PRD § 8 Settings), with no three (`tones.ts`, TASK-377).
export { DEFAULT_TONE, TONES, type Tone } from './tones';

const suffix = (side: Side) => (side === 'right' ? 'R' : 'L');

/** One finger's chain: its three bones and its pad marker. */
export interface FingerChain {
  bones: [THREE.Bone, THREE.Bone, THREE.Bone];
  /** Where the pad that meets a key is, in the last bone's frame. */
  pad: THREE.Vector3;
  /** Each bone's rest rotation (its bind pose, relative to its parent). */
  rest: [THREE.Quaternion, THREE.Quaternion, THREE.Quaternion];
}

export interface HandRig {
  side: Side;
  /** The armature: placing it places the hand (its origin is the wrist). */
  root: THREE.Object3D;
  /** The skin at LOD0 and LOD1 (one shows): each its skin and its nails. */
  skins: [THREE.Object3D, THREE.Object3D];
  /** Each level's skinned meshes, the skin first (the nails after). */
  parts: [THREE.SkinnedMesh[], THREE.SkinnedMesh[]];
  fingers: Record<Finger, FingerChain>;
}

export interface HandsModel {
  root: THREE.Group;
  right: HandRig;
  left: HandRig;
  /** The six tones' skin materials (for the stage's lights: physical, with sheen and wrap). */
  tones: Map<Tone, THREE.Material>;
}

/** Read a hand's rig out of the parsed scene. */
function rigOf(scene: THREE.Object3D, side: Side): HandRig {
  const s = suffix(side);
  const root = scene.getObjectByName(`hand_${s}`);
  const skin = scene.getObjectByName(`skin_${s}`);
  const low = scene.getObjectByName(`skin_${s}_lod1`);
  // A mesh of two materials (the skin, the nails) arrives as a group of two.
  const partsOf = (node: THREE.Object3D) => {
    const found: THREE.SkinnedMesh[] = [];
    node.traverse((obj) => {
      if ((obj as THREE.SkinnedMesh).isSkinnedMesh) found.push(obj as THREE.SkinnedMesh);
    });
    return found;
  };
  if (!root || !skin || !low || !partsOf(skin).length || !partsOf(low).length)
    throw new Error(`the hands model lacks the ${side} hand`);
  const bones = new Map<string, THREE.Bone>();
  root.traverse((obj) => {
    if ((obj as THREE.Bone).isBone && obj.name.endsWith(`_${s}`)) {
      bones.set(obj.name.slice(0, -2), obj as THREE.Bone);
    }
  });
  const fingers = {} as Record<Finger, FingerChain>;
  for (const finger of FINGERS) {
    const chain = [1, 2, 3].map((k) => {
      const bone = bones.get(`${finger}_${k}`);
      if (!bone) throw new Error(`the ${side} hand lacks ${finger}_${k}`);
      return bone;
    }) as [THREE.Bone, THREE.Bone, THREE.Bone];
    const tip = scene.getObjectByName(`${finger}_tip_${s}`);
    if (!tip) throw new Error(`the ${side} hand lacks its ${finger} tip`);
    fingers[finger] = {
      bones: chain,
      pad: tip.position.clone(),
      rest: chain.map((b) => b.quaternion.clone()) as FingerChain['rest'],
    };
  }
  const parts: HandRig['parts'] = [partsOf(skin), partsOf(low)];
  for (const mesh of [...parts[0], ...parts[1]]) {
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.frustumCulled = false;
  }
  return { side, root, skins: [skin, low], parts, fingers };
}

/** The hands, read out of a parsed scene (shared by the loader and the tests). */
export function handsFrom(scene: THREE.Group): HandsModel {
  const tones = new Map<Tone, THREE.Material>();
  for (const tone of TONES) {
    const swatch = scene.getObjectByName(`tone_${tone}`) as THREE.Mesh | undefined;
    if (!swatch) throw new Error(`the hands model lacks tone ${tone}`);
    const material = Array.isArray(swatch.material) ? swatch.material[0] : swatch.material;
    tones.set(tone, skinMaterial(material as THREE.MeshStandardMaterial));
    // A swatch carries its tone; it is never drawn.
    swatch.visible = false;
  }
  const right = rigOf(scene, 'right');
  const left = rigOf(scene, 'left');
  const hands: HandsModel = { root: scene, right, left, tones };
  setTone(hands, DEFAULT_TONE);
  return hands;
}

/** Load the hands (fetched and parsed once, as every model is). */
export async function loadHands(): Promise<HandsModel> {
  return handsFrom((await original('hands')) as THREE.Group);
}

/** Settings → Skin tone: both hands, both levels of detail. */
export function setTone(hands: HandsModel, tone: Tone): void {
  const material = hands.tones.get(tone);
  if (!material) return;
  for (const rig of [hands.right, hands.left]) {
    // Each level's first part is the skin; the nails keep theirs.
    for (const level of rig.parts) level[0]!.material = material;
  }
}

/** The quality preset's level of detail (FR-013): High draws LOD0, the rest LOD1. */
export function setDetail(hands: HandsModel, high: boolean): void {
  for (const rig of [hands.right, hands.left]) {
    rig.skins[0].visible = high;
    rig.skins[1].visible = !high;
  }
}

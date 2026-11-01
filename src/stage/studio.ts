/**
 * The studio the pianos are lit by (PRD § 9 *Lighting*, roadmap TASK-025): a
 * room in the theme's own ground colour with softboxes where the lights stand —
 * the key above and in front of the keys, a rim behind, a dim fill — rendered
 * once into an environment map. Black lacquer reflects its room, so a dark room
 * with a few soft lights is what makes it read as black and polished. Our own:
 * no borrowed HDRI.
 *
 * ⛔ **The studio is a file too** (PRD FR-009, roadmap TASK-024):
 * `art/blender/studio.py` renders this same room and these same softboxes as
 * `public/env/studio_<theme>.hdr`, and the stage lights from that file once it
 * has loaded. The scene below is the first frame's light (and the fallback),
 * so the two must stay the same numbers.
 */

import * as THREE from 'three';
import { HDRLoader } from 'three/addons/loaders/HDRLoader.js';

import { KEYTOP_HEIGHT } from './pianos/keys';

/** A softbox: an emissive panel `size` metres wide and deep, at `position`, facing `target`. */
function softbox(
  size: [number, number],
  position: [number, number, number],
  target: [number, number, number],
  intensity: number,
  colour = 0xffffff,
): THREE.Mesh {
  const panel = new THREE.Mesh(
    new THREE.PlaneGeometry(...size),
    new THREE.MeshBasicMaterial({
      color: new THREE.Color(colour).multiplyScalar(intensity),
      side: THREE.DoubleSide,
    }),
  );
  panel.position.set(...position);
  panel.lookAt(...target);
  return panel;
}

/** The studio as a scene: walls in `room` (the theme's ground) and three softboxes. */
function studioScene(room: string): THREE.Scene {
  const scene = new THREE.Scene();
  const walls = new THREE.Mesh(
    new THREE.BoxGeometry(14, 7, 14),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(room), side: THREE.BackSide }),
  );
  walls.position.y = 3.5;
  scene.add(walls);
  const keys: [number, number, number] = [0, KEYTOP_HEIGHT, 0];
  // The key light: 1.2 × 0.8 m, 1.9 m above the keys and 0.4 m in front of them, 6,500 K.
  scene.add(softbox([1.2, 0.8], [0, KEYTOP_HEIGHT + 1.9, 0.4], keys, 6));
  // The rim behind and high above the piano, warmer (4,000 K) — high enough that the
  // flat lacquer before the desk does not mirror it at the front shot — and a dim fill to the player’s left.
  scene.add(softbox([1.6, 0.4], [0, 3.4, -3.2], [0, 0.9, 0], 1.6, 0xffe9d4));
  scene.add(softbox([1.6, 1.6], [-3, 1.4, 1.2], keys, 0.6));
  // ⛔ What a polished front mirrors: the room behind the camera. Left dark, an
  // upright's black upper panel read as a hole (owner, 2026-10-12: "you can only
  // see black"). A main softbox high in front, where the panel (leaning back 10°)
  // reflects it to the camera, and a dim front wall for an even sheen.
  scene.add(softbox([2.6, 1.0], [0, 2.3, 3.4], [0, 1.0, -0.2], 5));
  scene.add(softbox([9, 3.2], [0, 1.7, 5.5], [0, 1.0, 0], 0.3));
  return scene;
}

/** The studio rendered into an environment map by `pmrem`. Dispose of it when replaced. */
export function studioEnvironment(pmrem: THREE.PMREMGenerator, room: string): THREE.Texture {
  const scene = studioScene(room);
  const texture = pmrem.fromScene(scene, 0.02).texture;
  scene.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (mesh.isMesh) {
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
  });
  return texture;
}

/** The rendered studios, loaded once each. */
const studios = new Map<string, Promise<THREE.DataTexture>>();

/** `public/env/studio_<theme>.hdr`, loaded once (a failed load is tried again next time). */
export function loadStudio(theme: 'dark' | 'light'): Promise<THREE.DataTexture> {
  let pending = studios.get(theme);
  if (!pending) {
    pending = new HDRLoader().loadAsync(`env/studio_${theme}.hdr`).then((texture) => {
      texture.mapping = THREE.EquirectangularReflectionMapping;
      return texture;
    });
    pending.catch(() => studios.delete(theme));
    studios.set(theme, pending);
  }
  return pending;
}

/** A loaded studio as an environment map, by `pmrem`. Dispose of it when done. */
export function studioFromFile(pmrem: THREE.PMREMGenerator, hdr: THREE.DataTexture): THREE.Texture {
  return pmrem.fromEquirectangular(hdr).texture;
}

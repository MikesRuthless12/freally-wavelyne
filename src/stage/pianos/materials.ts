/**
 * The pianos' finishes, tuned in three (PRD § 9, roadmap TASK-025). Blender
 * exports each material's base and clearcoat (`KHR_materials_clearcoat`): the
 * grand's lacquer at clearcoat 1 / 0.05 over roughness 0.25, the parlor grand's
 * satin at 0.6 over 0.45. Here, **clearcoat by preset** (FR-013): *Low* draws
 * without it, and every other preset gives each material back its own.
 *
 * ⛔ No ripple in the coat yet. A seeded orange-peel normal map speckled the
 * polished music desk at High, where the coat's sharp reflection crossed the
 * studio's horizon (TASK-025). The lacquer is Blender's, as the owner saw it,
 * until the realism pass (TASK-114) brings PRD § 9's orange peel without specks.
 */

import type * as THREE from 'three';

/** Each material's own clearcoat, kept the first time it is set, so turning it off and on restores it. */
const ownCoat = new WeakMap<THREE.MeshPhysicalMaterial, number>();

/** Every physical material in `root`, once each. */
function physicalMaterials(root: THREE.Object3D): THREE.MeshPhysicalMaterial[] {
  const seen = new Set<THREE.MeshPhysicalMaterial>();
  root.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (!mesh.isMesh) return;
    for (const material of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
      if ((material as THREE.MeshPhysicalMaterial).isMeshPhysicalMaterial) {
        seen.add(material as THREE.MeshPhysicalMaterial);
      }
    }
  });
  return [...seen];
}

/** Clearcoat on (each material's own) or off (the Low preset). */
export function setClearcoat(root: THREE.Object3D, on: boolean): void {
  for (const material of physicalMaterials(root)) {
    if (!ownCoat.has(material)) ownCoat.set(material, material.clearcoat);
    const own = ownCoat.get(material)!;
    const next = on ? own : 0;
    if (material.clearcoat === next) continue;
    // Crossing zero changes the shader (USE_CLEARCOAT), so it is rebuilt.
    if (material.clearcoat > 0 !== next > 0) material.needsUpdate = true;
    material.clearcoat = next;
  }
}

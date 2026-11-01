/**
 * The piano's own state in each view (PRD FR-030, roadmap TASK-064): a grand
 * open for Front and Side — its lid up on its prop, its music desk standing —
 * and closed for Top, the prop folded, the desk laid flat and the lid down, so
 * the sheets can lie on it. An upright's top lid is closed in every view: the
 * sheets lie on it as they are.
 *
 * Everything here is a function of one number, **lay** — how far the stage
 * has gone from the open piano (0) to the closed one (1) — which the view's
 * move carries across in step with the camera. So a move interrupted part-way
 * simply runs the same states back, and nothing here owns time.
 *
 * The order is a pianist's: the prop comes down first, the sheets lift off
 * the desk (`../sheets/fold.ts`), the desk folds, the lid closes — and only
 * then do the sheets lie down on it. Opening runs the same in reverse.
 */

import * as THREE from 'three';

/** A lid at rest on its rim: no turn at all. */
const SHUT = new THREE.Quaternion();

/** A window of lay, from its start to its end. */
export type Window = readonly [number, number];

/** The prop stick folds down while the lid is still up. */
const PROP: Window = [0, 0.15];
/** The music desk folds flat once the last sheet is off it. */
const DESK: Window = [0.4, 0.55];
/** The lid comes down after the desk is flat. */
const LID: Window = [0.45, 0.7];

/** How far the prop turns from upright to lie along the rim, under the closed lid (degrees). */
const PROP_FOLD = 92;
/** …and how far it sinks into the rim's cup as it does, clear of the lid. */
const PROP_SINK = 0.016;
/** The desk folded: a degree off flat, resting on its base. */
const DESK_FLAT = 1;

/** 0 before `w`, 1 after it, eased in and out across it. */
export const within = (lay: number, [from, to]: Window): number =>
  THREE.MathUtils.smoothstep(lay, from, to);

/** The parts that open and close, which a camera may pass over. */
const OPENS = new Set(['lid_panel', 'prop']);

/** The box of the case under `root` without what opens: no camera path goes through it. */
export function caseBox(root: THREE.Object3D): THREE.Box3 {
  root.updateMatrixWorld(true);
  const box = new THREE.Box3();
  root.traverse((obj) => {
    if ((obj as THREE.Mesh).isMesh && !OPENS.has(obj.name) && !obj.name.startsWith('sheet_'))
      box.expandByObject(obj);
  });
  return box;
}

/** A piano model's moving case parts, at rest as modelled (lid up, desk standing). */
export class PianoDressing {
  private readonly lid: { node: THREE.Object3D; open: THREE.Quaternion } | null;
  private readonly desk: { node: THREE.Object3D; axis: THREE.Vector3; angle: number } | null;
  private readonly prop: {
    node: THREE.Object3D;
    open: THREE.Quaternion;
    at: THREE.Vector3;
    axis: THREE.Vector3;
  } | null;
  private lay = -1;

  constructor(root: THREE.Object3D) {
    const lid = root.getObjectByName('lid');
    // An upright's lid is modelled closed: nothing to move.
    this.lid =
      lid && lid.quaternion.angleTo(SHUT) > 0.03
        ? { node: lid, open: lid.quaternion.clone() }
        : null;
    const desk = root.getObjectByName('music_desk');
    const angle = desk ? desk.quaternion.angleTo(SHUT) : 0;
    // Only a desk that stands (a grand's) folds; an upright's music shelf is flat already.
    this.desk =
      desk && angle > 0.1
        ? {
            node: desk,
            axis: new THREE.Vector3(Math.sign(desk.quaternion.x) || 1, 0, 0),
            angle,
          }
        : null;
    const prop = root.getObjectByName('prop');
    this.prop = prop
      ? {
          node: prop,
          open: prop.quaternion.clone(),
          at: prop.position.clone(),
          axis: new THREE.Vector3(0, 0, 1),
        }
      : null;
  }

  /** Every part where `lay` puts it (the render brings the world matrices up to date). */
  apply(lay: number): void {
    if (lay === this.lay) return;
    this.lay = lay;
    if (this.prop) {
      const k = within(lay, PROP);
      const { node, open, at, axis } = this.prop;
      // Turned about its foot on the rim toward the hinge, from the lean it was modelled at.
      const lean = 2 * Math.atan2(open.z, open.w);
      const angle = lean + k * ((PROP_FOLD * Math.PI) / 180 - lean);
      node.quaternion.setFromAxisAngle(axis, angle);
      node.position.set(at.x, at.y - k * PROP_SINK, at.z);
    }
    if (this.desk) {
      const k = within(lay, DESK);
      const { node, axis, angle } = this.desk;
      const flat = (DESK_FLAT * Math.PI) / 180;
      node.quaternion.setFromAxisAngle(axis, angle + k * (flat - angle));
    }
    if (this.lid) {
      const k = within(lay, LID);
      this.lid.node.quaternion.copy(this.lid.open).slerp(SHUT, k);
    }
  }
}

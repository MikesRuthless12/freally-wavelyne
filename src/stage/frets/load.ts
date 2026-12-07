/**
 * A guitar on the stage (PRD FR-056, FR-060, FR-062; roadmap TASK-079, TASK-084): its model
 * (`public/models/<model>.glb`; the muted guitar is the electric's) held at its playing angle,
 * the pick (`pick.glb`) and the music stand beside the player (`musicstand.glb`) — each its own
 * copy, every node the stage moves found by name, or the load fails.
 *
 * ⛔ **Hands only, ending at the wrist** (owner instruction 120): no player, no forearms, legs,
 * thighs or footstool. The guitar is held at its real playing angle by the two hands alone — the
 * steel-string and the electric on the right thigh, the neck rising about 15°; the classical on
 * the left thigh, its neck rising about 40° — so the angle is all that shows of the thigh. The
 * bass guitars and the rock guitar sit as the electric does; the upright (TASK-094) stands on
 * its endpin's tip on the floor, leaning back toward the player, held by the hands alone.
 *
 * Stage coordinates (metres, three's): the player sits at the origin facing −z, toward the
 * audience and the front camera; +x is the player's right. The model's own frame is the neck's
 * (`layout.ts`): its root is placed by one matrix, never scaled.
 */

import * as THREE from 'three';

import { stageCopy } from '../pianos/load';
import {
  ENDPIN_TIP_NODE,
  NECKS,
  PROFILE_IDS,
  WIRE_MATERIALS,
  fretNode,
  pluckNode,
  stringNode,
  swatchNode,
  wireNode,
  PALM_MUTE_NODE,
  type FretProfile,
  type NeckId,
  type WireMaterial,
} from './layout';

const DEG = Math.PI / 180;

/**
 * How each guitar is held: the neck's rise from level, how far the headstock comes forward
 * (toward the audience), how far the top leans back so the player sees the board — and where it
 * sits: `rest` (a point of the model, m: the treble edge at its waist; the upright's endpin's
 * tip) on `seat` (the stage). `turn` turns the whole instrument about the vertical through its
 * seat (the upright's, its top toward the player's right).
 */
export interface Holding {
  rise: number;
  yaw: number;
  tilt: number;
  turn?: number;
  rest: readonly [number, number, number];
  seat: readonly [number, number, number];
}

/**
 * The upright's endpin, slid into the body as a player of average height sets it: this far
 * (m), along the body's line (10° off the board's).
 */
const ENDPIN = {
  inM: 0.15,
  axis: [Math.cos(10 * DEG), -Math.sin(10 * DEG), 0] as const,
} as const;

export const HOLDINGS: Readonly<Record<NeckId, Holding>> = {
  // The dreadnought on the right thigh, its waist on it, the neck rising 15°.
  guitar: {
    rise: 15 * DEG,
    yaw: 18 * DEG,
    tilt: 20 * DEG,
    rest: [0.57, -0.068, -0.135],
    seat: [0.11, 0.6, -0.12],
  },
  // The classical on the left thigh (the footstool's height, never drawn), rising 40°.
  nylon: {
    rise: 40 * DEG,
    yaw: 14 * DEG,
    tilt: 16 * DEG,
    rest: [0.53, -0.056, -0.12],
    seat: [-0.06, 0.66, -0.12],
  },
  // The electric as the steel-string: on the right thigh at 15°.
  electric: {
    rise: 15 * DEG,
    yaw: 18 * DEG,
    tilt: 20 * DEG,
    rest: [0.55, -0.032, -0.115],
    seat: [0.11, 0.6, -0.12],
  },
  // The bass guitars as the electric (TASK-092): on the right thigh, the neck rising 15°, the
  // treble edge's waist on it (the body's narrowest, x 0.67–0.68 m).
  pluckBass: {
    rise: 15 * DEG,
    yaw: 18 * DEG,
    tilt: 20 * DEG,
    rest: [0.68, -0.0325, -0.115],
    seat: [0.11, 0.6, -0.12],
  },
  pluckBass5: {
    rise: 15 * DEG,
    yaw: 18 * DEG,
    tilt: 20 * DEG,
    rest: [0.68, -0.0325, -0.115],
    seat: [0.11, 0.6, -0.12],
  },
  // The upright (TASK-094) standing on its endpin's tip (`endpin_tip`, slid in: `ENDPIN`) on the
  // floor in front of the player, a little to their left: the neck 70° up, leaning back toward
  // them (the yaw: the scroll comes back over the player's left shoulder, the nut at about
  // 1.66 m), its top turned 35° toward their right — the board seen from the audience, from the
  // player's right and from above.
  uprightBass: {
    rise: 70 * DEG,
    yaw: -90 * DEG,
    tilt: 10 * DEG,
    turn: -35 * DEG,
    rest: [1.7777 - ENDPIN.inM * ENDPIN.axis[0], -0.4039 - ENDPIN.inM * ENDPIN.axis[1], 0],
    seat: [-0.05, 0, -0.45],
  },
  // The rock guitar as the electric: on the right thigh at 15°, its waist (x 0.51 m) on it.
  rock: {
    rise: 15 * DEG,
    yaw: 18 * DEG,
    tilt: 20 * DEG,
    rest: [0.51, -0.031, -0.115],
    seat: [0.11, 0.6, -0.12],
  },
};

/** Each guitar's reach in its own frame (mm, the neck's): its model's box, headstock to tail. */
export const EXTENTS: Readonly<
  Record<NeckId, { min: readonly [number, number, number]; max: readonly [number, number, number] }>
> = {
  guitar: { min: [-191, -131, -197], max: [866, 6, 197] },
  nylon: { min: [-199, -106, -183], max: [810, 10, 183] },
  electric: { min: [-192, -63, -167], max: [775, 19, 165] },
  pluckBass: { min: [-208, -58, -161], max: [993, 8, 168] },
  pluckBass5: { min: [-251, -65, -161], max: [993, 8, 168] },
  // The upright's to its endpin's tip, slid in.
  uprightBass: { min: [-263, -448, -330], max: [1630, 10, 330] },
  rock: { min: [-213, -71, -165], max: [792, 18, 161] },
};

/**
 * What the shots frame of guitar `id` (its frame, mm): its box — the upright's from its scroll to
 * a little below its bridge, its lower bouts and endpin left to the floor (the hands play above).
 */
export function framedBox(id: NeckId): (typeof EXTENTS)[NeckId] {
  const box = EXTENTS[id];
  return id === 'uprightBass' ? { min: box.min, max: [1150, box.max[1], box.max[2]] } : box;
}

/**
 * Where the music stand stands (stage, m) — at the player's right, a little in front — and which
 * way its desk faces (radians about y): toward the audience, turned a little to the player's right,
 * so the Front camera and the Side camera (at the player's right) both see its sheets.
 */
export const STAND = { x: 0.62, z: -0.95, yaw: Math.atan2(0.45, -1) } as const;

/** The stand beside the upright: further out to the player's right, clear of its lower bout. */
const UPRIGHT_STAND = { ...STAND, x: 0.9 } as const;

/** Where the stand stands beside guitar `id`. */
const standFor = (id: NeckId) => (id === 'uprightBass' ? UPRIGHT_STAND : STAND);

/**
 * The sheets stand on the desk's side flanges and its ledge, and lie over them on the tray: this
 * far out from the desk's face (m) — paper wider than the desk rests across them.
 */
const PAPER_CLEAR = { desk: 0.013, tray: 0.017 } as const;

/**
 * The guitar's placing on the stage: the matrix taking its model's metres to the stage's. Its
 * neck runs from the nut down toward the saddle at `rise` below level, the headstock `yaw`
 * forward; its top faces the audience leaning `tilt` back; its bass side (+z) up.
 */
export function holdMatrix(hold: Holding, out = new THREE.Matrix4()): THREE.Matrix4 {
  const d = new THREE.Vector3(
    Math.cos(hold.rise) * Math.cos(hold.yaw),
    -Math.sin(hold.rise),
    Math.cos(hold.rise) * Math.sin(hold.yaw),
  );
  const n = new THREE.Vector3(0, Math.sin(hold.tilt), -Math.cos(hold.tilt));
  n.addScaledVector(d, -n.dot(d)).normalize();
  const b = new THREE.Vector3().crossVectors(d, n);
  out.makeBasis(d, n, b);
  if (hold.turn) out.premultiply(new THREE.Matrix4().makeRotationY(hold.turn));
  const at = new THREE.Vector3(...hold.rest).applyMatrix4(out);
  out.setPosition(new THREE.Vector3(...hold.seat).sub(at));
  return out;
}

/** The guitar, the pick and the music stand on the stage, and every node the stage moves. */
export interface GuitarModel {
  id: NeckId;
  /** What stands on the stage. */
  root: THREE.Group;
  /**
   * ⛔ **The hand it is held in** (Wavelyne's TASK-374; Handscore's FR-066): the guitar's parent,
   * mirrored across the player's middle (`scale.x` −1, the stage's x = 0) for a left-handed
   * player — the guitar, its strings, its dots and so the pick with it. ⚠ The music stand and
   * the sheets' anchors are not under it: sheets never mirror.
   */
  handed: THREE.Group;
  /** The guitar at its playing angle: its world matrix is the neck's frame, in metres. */
  guitar: THREE.Object3D;
  /** The fret-wire sets it carries (`frets_<profile>`), and the metals' materials (none fretless). */
  wires: Partial<Record<FretProfile, THREE.Mesh>>;
  metals: Partial<Record<WireMaterial, THREE.Material>>;
  /** The model's straight strings (its thumbnails'), hidden, and their materials. */
  straight: THREE.Object3D[];
  stringMaterials: THREE.Material[];
  /** Fret `n`'s empty and each string's plucking zone (checks the model has them). */
  frets: THREE.Object3D[];
  pluck: THREE.Object3D[];
  palmMute: THREE.Object3D;
  /** The pick, and the point of it that meets a string (in the pick's frame). */
  pick: THREE.Object3D;
  pickTip: THREE.Vector3;
  /** The music stand and its desk, which turns level for Top (a tray), and how it stood. */
  stand: THREE.Object3D;
  desk: THREE.Object3D;
  deskRest: { position: THREE.Vector3; quaternion: THREE.Quaternion };
  /** The sheets' anchors, square to the stand (`sheet_anchor_front`, `sheet_anchor_top`). */
  anchors: THREE.Group;
}

/** The meshes under `node` (one of two materials arrives as a group). */
function meshesOf(node: THREE.Object3D): THREE.Mesh[] {
  const found: THREE.Mesh[] = [];
  node.traverse((obj) => {
    if ((obj as THREE.Mesh).isMesh) found.push(obj as THREE.Mesh);
  });
  return found;
}

const materialOf = (mesh: THREE.Mesh) =>
  (Array.isArray(mesh.material) ? mesh.material[0] : mesh.material) as THREE.Material;

/** The guitar `id`, the pick and the stand, from their parsed scenes (the loader's and the tests'). */
export function guitarFrom(
  id: NeckId,
  model: THREE.Object3D,
  pickModel: THREE.Object3D,
  standModel: THREE.Object3D,
): GuitarModel {
  const need = (root: THREE.Object3D, name: string) => {
    const node = root.getObjectByName(name);
    if (!node) throw new Error(`the ${root.name || id} model has no ${name}`);
    return node;
  };
  const neck = NECKS[id];
  // The upright's endpin slid into the body (`ENDPIN`), its tip with it.
  if (id === 'uprightBass')
    for (const name of ['endpin', ENDPIN_TIP_NODE]) {
      const node = need(model, name);
      node.position.x -= ENDPIN.inM * ENDPIN.axis[0];
      node.position.y -= ENDPIN.inM * ENDPIN.axis[1];
      node.position.z -= ENDPIN.inM * ENDPIN.axis[2];
    }
  const root = new THREE.Group();
  root.name = `${id}_stage`;
  // The guitar at its playing angle.
  const guitar = new THREE.Group();
  guitar.name = 'guitar_held';
  holdMatrix(HOLDINGS[id]).decompose(guitar.position, guitar.quaternion, guitar.scale);
  guitar.add(model);
  // Held right-handed until the stage says otherwise (`GuitarLayer.setLeftHanded`).
  const handed = new THREE.Group();
  handed.name = 'guitar_handed';
  handed.add(guitar);
  root.add(handed);
  const wires: GuitarModel['wires'] = {};
  for (const profile of PROFILE_IDS) {
    const node = model.getObjectByName(wireNode(profile));
    if (!node) {
      if (neck.wires.includes(profile))
        throw new Error(`the ${id} model has no ${wireNode(profile)}`);
      continue;
    }
    const mesh = meshesOf(node)[0];
    if (mesh) wires[profile] = mesh;
  }
  const metals: GuitarModel['metals'] = {};
  // A fretless neck has no wire, so no metals' swatches.
  for (const metal of neck.wire === null ? [] : WIRE_MATERIALS) {
    const swatch = need(model, swatchNode(metal));
    // A swatch carries its metal; it is never drawn.
    swatch.visible = false;
    metals[metal] = materialOf(meshesOf(swatch)[0]!);
  }
  const straight: THREE.Object3D[] = [];
  const stringMaterials: THREE.Material[] = [];
  for (let s = 0; s < neck.strings; s++) {
    const node = need(model, stringNode(s));
    // The page draws its own strings, bending (`strings.ts`).
    node.visible = false;
    straight.push(node);
    stringMaterials.push(materialOf(meshesOf(node)[0]!));
  }
  const frets = Array.from({ length: neck.frets }, (_, i) => need(model, fretNode(i + 1)));
  const pluck = Array.from({ length: neck.strings }, (_, s) => need(model, pluckNode(s)));
  const palmMute = need(model, PALM_MUTE_NODE);
  // The pick, its tip found in its own frame.
  const pick = need(pickModel, 'pick');
  pickModel.updateMatrixWorld(true);
  const pickTip = need(pickModel, 'pick_tip')
    .getWorldPosition(new THREE.Vector3())
    .applyMatrix4(pick.matrixWorld.clone().invert());
  pick.removeFromParent();
  pick.position.set(0, 0, 0);
  pick.quaternion.identity();
  pick.matrixAutoUpdate = false;
  root.add(pick);
  // The stand beside the player, its desk facing the audience a little toward the guitar.
  const place = standFor(id);
  const stand = new THREE.Group();
  stand.name = 'stand_placed';
  stand.position.set(place.x, 0, place.z);
  stand.rotation.y = place.yaw;
  stand.add(standModel);
  root.add(stand);
  const desk = need(standModel, 'music_desk');
  // The sheets' anchors: square to the stand, its desk's reader toward their −z.
  const anchors = new THREE.Group();
  anchors.name = 'guitar_anchors';
  anchors.position.set(place.x, 0, place.z);
  anchors.rotation.y = place.yaw + Math.PI;
  root.add(anchors);
  root.updateMatrixWorld(true);
  const toAnchors = anchors.matrixWorld.clone().invert();
  for (const name of ['sheet_anchor_front', 'sheet_anchor_top']) {
    const anchor = new THREE.Object3D();
    anchor.name = name;
    new THREE.Matrix4()
      .multiplyMatrices(toAnchors, need(standModel, name).matrixWorld)
      .decompose(anchor.position, anchor.quaternion, anchor.scale);
    // Out of the desk's face (its +y), or up over the level tray.
    if (name === 'sheet_anchor_front') anchor.translateY(PAPER_CLEAR.desk);
    else anchor.position.y += PAPER_CLEAR.tray;
    anchors.add(anchor);
  }
  anchors.updateMatrixWorld(true);
  root.traverse((obj) => {
    if ((obj as THREE.Mesh).isMesh) obj.castShadow = obj.receiveShadow = true;
  });
  return {
    id,
    root,
    handed,
    guitar,
    wires,
    metals,
    straight,
    stringMaterials,
    frets,
    pluck,
    palmMute,
    pick,
    pickTip,
    stand,
    desk,
    deskRest: { position: desk.position.clone(), quaternion: desk.quaternion.clone() },
    anchors,
  };
}

/** Guitar `id` for the stage, with its pick and stand: each its own copy of its model. */
export async function loadGuitar(id: NeckId): Promise<GuitarModel> {
  const [model, pick, stand] = await Promise.all([
    stageCopy(id),
    stageCopy('pick'),
    stageCopy('musicstand'),
  ]);
  return guitarFrom(id, model, pick, stand);
}

/** The knuckle the stand's desk turns on, in the desk's own frame (`stand.py`'s KNUCKLE). */
export const DESK_KNUCKLE = new THREE.Vector3(0, -0.022, -0.1);

const tiltQ = new THREE.Quaternion();
const XA = new THREE.Vector3(1, 0, 0);
const knuckle = new THREE.Vector3();

/**
 * The stand's desk turned `level` (0 as built … 1 level, face up) on its knuckle — the tray
 * the sheets lie on in Top (PRD FR-062).
 */
export function tiltDesk(model: GuitarModel, level: number): void {
  const { desk, deskRest } = model;
  // As built its face is `angle` from facing straight up.
  const face = new THREE.Vector3(0, 1, 0).applyQuaternion(deskRest.quaternion);
  const angle = Math.acos(Math.min(1, Math.max(-1, face.y)));
  tiltQ.setFromAxisAngle(XA, -angle * level);
  // About the knuckle: it stays where it is.
  knuckle.copy(DESK_KNUCKLE).applyQuaternion(deskRest.quaternion).add(deskRest.position);
  desk.quaternion.copy(tiltQ).multiply(deskRest.quaternion);
  desk.position.copy(DESK_KNUCKLE).applyQuaternion(desk.quaternion).negate().add(knuckle);
}

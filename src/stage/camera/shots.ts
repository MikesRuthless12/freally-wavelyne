/**
 * The camera's shots (PRD § 9 *Cameras*, FR-030): **Front, Top and Side**,
 * every instrument's standard three (owner instruction 20).
 *
 * The front view: from the player's side, a little above the keys, looking at
 * their fronts — framed so the keyboard **fills the stage's width** at any
 * window size (owner, 2026-10-12: *"ensure that the keyboard stretches out more
 * or is a little bit bigger"*). The PRD's targets are kept (its desk stands in
 * the frame above the keys); the distance follows from the width, not the table.
 */

import * as THREE from 'three';

import { KEYBOARD_WIDTH, KEYTOP_HEIGHT, WHITE_LENGTH } from '../pianos/keys';
import { isGrand, type PianoId } from '../pianos/load';
import { SHEET_H, SHEET_W } from '../sheets/paper';
import { lidX } from '../sheets/poses';
import type { Shot } from './order';

export interface FrontView {
  /** The camera's height above the keys, as an angle down to them. */
  elevation: number;
  /** Vertical field of view: a longer lens, so both ends of the keyboard read alike. */
  fov: number;
  /** What the camera looks at. */
  target: readonly [number, number, number];
  /** The share of the stage's width the keyboard fills. */
  fill: number;
}

/**
 * The grands' front shot: PRD § 9's target, 0.14 m above the keytops and
 * 0.2 m behind their front, so the music desk (and in Phase 3 the sheets on
 * it) stands in the frame above the keys.
 */
export const FRONT_VIEW: FrontView = {
  elevation: 14,
  fov: 26,
  target: [0, 0.86, -0.2],
  fill: 0.97,
};

/** The uprights' front shot (PRD § 9): their desk stands higher and further back. */
const UPRIGHT_VIEW: FrontView = {
  ...FRONT_VIEW,
  target: [0, 0.88, -0.25],
};

/**
 * ⛔ The synth's front shot (TASK-951): lower than a piano's desk, and looking down a little
 * more, so its panel of knobs reads behind the hands.
 */
const SYNTH_VIEW: FrontView = {
  ...FRONT_VIEW,
  elevation: 20,
  target: [0.0235, 0.8, -0.2],
};

/** The front view for keyboard `id`. */
export const frontViewFor = (id: PianoId) =>
  id === 'synth' ? SYNTH_VIEW : isGrand(id) ? FRONT_VIEW : UPRIGHT_VIEW;

/**
 * How far the camera stands from its target so the keyboard's front edge — the
 * widest it looks, being nearest — fills `fill` of the width.
 */
export function frontDistance(aspect: number, view: FrontView = FRONT_VIEW): number {
  const halfVertical = (view.fov * Math.PI) / 360;
  const halfHorizontal = Math.atan(Math.tan(halfVertical) * aspect);
  const elevation = (view.elevation * Math.PI) / 180;
  // The front edge (z = 0) is this much nearer the camera than the target.
  const nearer = -view.target[2] * Math.cos(elevation);
  return KEYBOARD_WIDTH / 2 / view.fill / Math.tan(halfHorizontal) + nearer;
}

/** Place `camera` in the front view for its aspect. */
export function frameFront(camera: THREE.PerspectiveCamera, view: FrontView = FRONT_VIEW): void {
  applyPose(camera, frontPose(view, camera.aspect));
}

// ⛔ A camera shot (the core's `View`) and the standard three in V's order live with no three
// (`order.ts`, TASK-377): the header and V read them before the stage loads.
export { SHOTS, type Shot } from './order';

/** Where a camera stands, what it looks at, its vertical field of view and its up. */
export interface CameraPose {
  position: THREE.Vector3;
  target: THREE.Vector3;
  fov: number;
  up: THREE.Vector3;
}

/** Put `camera` at `pose`. */
export function applyPose(camera: THREE.PerspectiveCamera, pose: CameraPose): void {
  camera.position.copy(pose.position);
  camera.up.copy(pose.up);
  camera.fov = pose.fov;
  camera.lookAt(pose.target);
  camera.updateProjectionMatrix();
}

/** The front shot for an `aspect`: the keyboard filling the width (owner instruction 26). */
export function frontPose(view: FrontView, aspect: number): CameraPose {
  const elevation = (view.elevation * Math.PI) / 180;
  const distance = frontDistance(aspect, view);
  const [x, y, z] = view.target;
  return {
    position: new THREE.Vector3(
      x,
      y + Math.sin(elevation) * distance,
      z + Math.cos(elevation) * distance,
    ),
    target: new THREE.Vector3(x, y, z),
    fov: view.fov,
    up: new THREE.Vector3(0, 1, 0),
  };
}

/** The top shot's field of view (PRD § 9). */
const TOP_FOV = 42;
/** Its lean from straight down toward the player, so the keys' fronts — their names — still show. */
const TOP_TILT = new THREE.Vector3(0, 1, 0.24).normalize();

/**
 * The top shot (PRD § 9, *Top*): from above the player's head, the camera's
 * up toward the piano's back, so the keys sit at the bottom of the frame and
 * the sheets lying on the lid read upright beyond them. Framed to hold the
 * whole keyboard and five sheets side by side on the lid at `topAnchor`,
 * whatever the window's shape.
 */
export function topPose(topAnchor: THREE.Vector3, aspect: number): CameraPose {
  const keys = KEYBOARD_WIDTH / 2;
  const front = 0.02;
  const back = topAnchor.z - SHEET_H / 2;
  const points = [
    new THREE.Vector3(-keys, KEYTOP_HEIGHT, front),
    new THREE.Vector3(keys, KEYTOP_HEIGHT, front),
    new THREE.Vector3(-keys, KEYTOP_HEIGHT, -WHITE_LENGTH),
    new THREE.Vector3(keys, KEYTOP_HEIGHT, -WHITE_LENGTH),
    ...lyingSheets(topAnchor),
  ];
  const target = new THREE.Vector3(0, (KEYTOP_HEIGHT + topAnchor.y) / 2, (front + back) / 2);
  return fitted(points, target, TOP_TILT, TOP_FOV, aspect, new THREE.Vector3(0, 0, -1));
}

/** The outer corners of five sheets lying side by side at `topAnchor` (`poses.ts`). */
function lyingSheets(topAnchor: THREE.Vector3): THREE.Vector3[] {
  const across = lidX(4, 5) + SHEET_W / 2;
  return [topAnchor.z - SHEET_H / 2, topAnchor.z + SHEET_H / 2].flatMap((z) =>
    [-across, across].map((x) => new THREE.Vector3(x, topAnchor.y, z)),
  );
}

/** The side shot's lens (PRD § 9), and the window shape it is framed for. */
const SIDE_FOV = 38;
const SIDE_ASPECT = 16 / 10;

/**
 * The side shot (PRD § 9, *Side*): beyond the treble end at keyboard height,
 * looking back along the keys at the hands in profile — the curve of the
 * fingers, the wrist's height, a key going down. `mirror` stands it at the
 * bass end instead. On a window narrower than 16:10 its lens widens, so the
 * hands stay in frame.
 */
export function sidePose(aspect: number, mirror = false): CameraPose {
  return sideShot(
    SIDE_FOV,
    [0.95, KEYTOP_HEIGHT + 0.23, 0.3],
    [0.25, KEYTOP_HEIGHT + 0.04, -0.05],
    aspect,
    mirror,
  );
}

/**
 * A side shot from `from` toward `at` (x mirrored with `mirror`) through a `base`° lens framed
 * for 16:10, widened on a narrower window so what it looks at stays in frame.
 */
function sideShot(
  base: number,
  from: readonly [number, number, number],
  at: readonly [number, number, number],
  aspect: number,
  mirror: boolean,
): CameraPose {
  const flip = mirror ? -1 : 1;
  const half = Math.atan(Math.tan((base * Math.PI) / 360) * SIDE_ASPECT);
  const fov = aspect >= SIDE_ASPECT ? base : (360 / Math.PI) * Math.atan(Math.tan(half) / aspect);
  return {
    position: new THREE.Vector3(from[0] * flip, from[1], from[2]),
    target: new THREE.Vector3(at[0] * flip, at[1], at[2]),
    fov: Math.min(fov, 70),
    up: new THREE.Vector3(0, 1, 0),
  };
}

/** Shot `shot` of piano `id` for a window of `aspect`; `topAnchor` is where its sheets lie in Top. */
export function shotPose(
  shot: Shot,
  id: PianoId,
  aspect: number,
  topAnchor: THREE.Vector3,
  mirror = false,
  piano: THREE.Box3 | null = null,
): CameraPose {
  if (shot === 'top') return topPose(topAnchor, aspect);
  if (shot === 'side') return sidePose(aspect, mirror);
  return frontPoseWhole(frontViewFor(id), aspect, piano);
}

/**
 * ⛔⛔ **THE WHOLE PIANO IN VIEW, CENTRED** — TASK-387E (the owner, 2026-10-31:
 * *"the piano and the render should be in the middle so you can always see the
 * entire piano"*; *"it changes the piano's only to show the entire piano,
 * upright piano, etc. when you have the stage size smaller"*).
 *
 * ▶ The front shot fills the width with the keyboard ({@link frontPose}); in a
 * short, wide stage that left the music desk filling the frame and the keys
 * cut off below it. ⚠ So the camera stands at whichever is FARTHER: the
 * keyboard filling the width, or every corner of the piano's own box inside
 * the frame — and when the box decides, it looks at the box's centre, so the
 * piano stands in the middle. A tall stage keeps the width's framing.
 */
export function frontPoseWhole(
  view: FrontView,
  aspect: number,
  piano: THREE.Box3 | null,
): CameraPose {
  const filled = frontPose(view, aspect);
  if (!piano || piano.isEmpty()) return filled;
  const toward = filled.position.clone().sub(filled.target).normalize();
  const centre = piano.getCenter(new THREE.Vector3());
  // ⚠ Up and down only: across, the keyboard filling the width IS the Front (the owner,
  // 2026-10-12), so the corners are taken on the centre's line and only a short stage moves it.
  const corners = cornersOf(piano).map((corner) => corner.setX(centre.x));
  const whole = fitted(corners, centre, toward, view.fov, aspect, filled.up);
  return whole.position.distanceTo(whole.target) > filled.position.distanceTo(filled.target)
    ? whole
    : filled;
}

/** A box's eight corners. */
function cornersOf(box: THREE.Box3): THREE.Vector3[] {
  const { min, max } = box;
  const out: THREE.Vector3[] = [];
  for (const x of [min.x, max.x]) {
    for (const y of [min.y, max.y]) {
      for (const z of [min.z, max.z]) out.push(new THREE.Vector3(x, y, z));
    }
  }
  return out;
}

/** The share of the frame a fitted shot fills, each way. */
const FIT = 0.92;

/**
 * A camera looking at `target` from along `toward`, with its `fov` and `up`,
 * as near as it can stand with every one of `points` inside the frame.
 */
function fitted(
  points: THREE.Vector3[],
  target: THREE.Vector3,
  toward: THREE.Vector3,
  fov: number,
  aspect: number,
  up: THREE.Vector3,
): CameraPose {
  const camera = new THREE.PerspectiveCamera(fov, aspect, 0.01, 50);
  const at = new THREE.Vector3();
  const seen = (distance: number) => {
    camera.position.copy(target).addScaledVector(toward, distance);
    camera.up.copy(up);
    camera.lookAt(target);
    camera.updateMatrixWorld();
    return points.every((p) => {
      at.copy(p).project(camera);
      return at.z < 1 && Math.abs(at.x) <= FIT && Math.abs(at.y) <= FIT;
    });
  };
  let near = 0.2;
  let far = 8;
  for (let i = 0; i < 40; i++) {
    const mid = (near + far) / 2;
    if (seen(mid)) far = mid;
    else near = mid;
  }
  return {
    position: target.clone().addScaledVector(toward, far),
    target: target.clone(),
    fov,
    up: up.clone(),
  };
}

/**
 * The drum kit's reach on the stage (a right-handed kit; stage coordinates, the drummer toward
 * +z): its cymbals' edges either side, the floor to the top of the crashes, the throne to the
 * kick's front head.
 */
const KIT_BOX = { left: -0.62, right: 1.1, low: 0.02, high: 1.3, near: 0.25, far: -1.08 };
/** The kit's Front: from the audience, a little above the kit. */
const KIT_FRONT = { elevation: 16, fov: 30 };
/**
 * Its Side: from the drummer's right, low behind the floor toms' line — the one place both feet
 * show past the floor toms, the throne and the snare's stand (the model, ray by ray).
 */
const KIT_SIDE = { fov: 46, from: [0.8, 0.95, 0.8], at: [-0.1, 0.45, -0.25] } as const;
/** Its Top: straight down. */
const STRAIGHT_DOWN = new THREE.Vector3(0, 1, 0);

/**
 * The drum kit's shots (PRD FR-148, FR-030's three): Front from the audience, a little above
 * the kit; Top straight down, the drummer at the bottom of the frame and the sheets lying beyond
 * the kick (`topAnchor`); Side from the drummer's right — the floor toms' side — showing both
 * feet and the hands. `leftHanded` mirrors the kit, and Side with it; `mirror` turns Side round.
 */
export function kitShotPose(
  shot: Shot,
  aspect: number,
  topAnchor: THREE.Vector3,
  mirror = false,
  leftHanded = false,
): CameraPose {
  const flip = leftHanded ? -1 : 1;
  if (shot === 'side')
    return sideShot(KIT_SIDE.fov, KIT_SIDE.from, KIT_SIDE.at, aspect, mirror !== leftHanded);
  const b = KIT_BOX;
  const corners = [b.low, b.high].flatMap((y) =>
    [b.left, b.right].flatMap((x) => [
      new THREE.Vector3(x * flip, y, b.near),
      new THREE.Vector3(x * flip, y, b.far),
    ]),
  );
  const middle = ((b.left + b.right) / 2) * flip;
  if (shot === 'top') {
    const sheets = lyingSheets(topAnchor);
    const target = new THREE.Vector3(middle, b.high, (b.near + topAnchor.z - SHEET_H / 2) / 2);
    return fitted(
      [...corners, ...sheets],
      target,
      STRAIGHT_DOWN,
      TOP_FOV,
      aspect,
      new THREE.Vector3(0, 0, -1),
    );
  }
  const elevation = (KIT_FRONT.elevation * Math.PI) / 180;
  const toward = new THREE.Vector3(0, Math.sin(elevation), -Math.cos(elevation));
  const target = new THREE.Vector3(middle, 0.7, (b.near + b.far) / 2);
  return fitted(corners, target, toward, KIT_FRONT.fov, aspect, new THREE.Vector3(0, 1, 0));
}

/** The pad controller's top, its body's edges (stage coordinates: the player toward +z). */
const PADS_BOX = { half: 0.18, low: 0.7, high: 0.745, front: 0.01, back: -0.41 };
/** The pad controller's front shot: from above the player's hands, a longer lens. */
const PADS_FRONT = { elevation: 34, fov: 30 };
/** Its side shot: from beyond the right-hand column, at the pads' height. */
const PADS_SIDE = { fov: 40, from: [0.62, 0.98, 0.3], at: [0.04, 0.75, -0.2] } as const;

/**
 * The pad controller's shots (PRD FR-136, FR-030's three): Front holds the pads and the
 * sheets on the stand behind them; Top looks down on the pads and the sheets lying on the
 * table beyond them (`topAnchor`); Side looks along the rows at the hands' strikes.
 */
export function padsShotPose(
  shot: Shot,
  aspect: number,
  topAnchor: THREE.Vector3,
  mirror = false,
): CameraPose {
  const b = PADS_BOX;
  const pads = [b.low, b.high].flatMap((y) =>
    [-b.half, b.half].flatMap((x) => [
      new THREE.Vector3(x, y, b.front),
      new THREE.Vector3(x, y, b.back),
    ]),
  );
  if (shot === 'side') return sideShot(PADS_SIDE.fov, PADS_SIDE.from, PADS_SIDE.at, aspect, mirror);
  if (shot === 'top') {
    // Five sheets lying side by side beyond the pads.
    const sheets = lyingSheets(topAnchor);
    const target = new THREE.Vector3(0, b.high, (b.front + topAnchor.z - SHEET_H / 2) / 2);
    return fitted(
      [...pads, ...sheets],
      target,
      TOP_TILT,
      TOP_FOV,
      aspect,
      new THREE.Vector3(0, 0, -1),
    );
  }
  // The stand's sheets: its desk's face, about as wide as five sheets, above the pads.
  const desk = [0.74, 1.05].flatMap((y) => [-0.45, 0.45].map((x) => new THREE.Vector3(x, y, -0.5)));
  const elevation = (PADS_FRONT.elevation * Math.PI) / 180;
  const toward = new THREE.Vector3(0, Math.sin(elevation), Math.cos(elevation));
  const target = new THREE.Vector3(0, 0.84, -0.3);
  return fitted(
    [...pads, ...desk],
    target,
    toward,
    PADS_FRONT.fov,
    aspect,
    new THREE.Vector3(0, 1, 0),
  );
}

/**
 * A guitar's reach on the stage, as the shots frame it: its box's corners as it is held, and the
 * corners of the sheets standing on the music stand's desk and lying on its tray.
 */
export interface GuitarFrame {
  guitar: THREE.Vector3[];
  desk: THREE.Vector3[];
  tray: THREE.Vector3[];
}

/**
 * How a guitar's shots look at it: Front's elevation and lens; Top's and Side's direction (from
 * what they frame toward the camera) and lens.
 */
interface GuitarLooks {
  front: { elevation: number; fov: number };
  top: { toward: THREE.Vector3; fov: number };
  side: { toward: THREE.Vector3; fov: number };
}

/**
 * A guitar's (and a bass guitar's): Front from the audience at chest height, a little above the
 * guitar; Top from above the player's head, looking down the neck (the player's view); Side from
 * the player's right, a little toward the audience — the picking hand and the neck in profile.
 */
const GUITAR_LOOKS: GuitarLooks = {
  front: { elevation: 9, fov: 30 },
  top: { toward: new THREE.Vector3(0.06, 1, 0.24).normalize(), fov: 44 },
  side: { toward: new THREE.Vector3(1, 0.18, 0.12).normalize(), fov: 36 },
};

/**
 * The upright's (TASK-094), standing: Front from the audience at its board's height, a little
 * above; Top from high over its front, looking down onto its board (turned toward the player's
 * right) — the player's view, over the top; Side from the player's right, a little toward the
 * audience, onto the board's face and the plucking hand.
 */
const UPRIGHT_LOOKS: GuitarLooks = {
  front: { elevation: 6, fov: 32 },
  top: { toward: new THREE.Vector3(0.3, 1, -0.35).normalize(), fov: 44 },
  side: { toward: new THREE.Vector3(1, 0.12, -0.25).normalize(), fov: 36 },
};

/** The shots' looks at guitar `model` (its stage model, `NeckId`). */
const looksOf = (model: string): GuitarLooks =>
  model === 'uprightBass' ? UPRIGHT_LOOKS : GUITAR_LOOKS;

/** The middle of `points`' box. */
function middleOf(points: THREE.Vector3[]): THREE.Vector3 {
  return new THREE.Box3().setFromPoints(points).getCenter(new THREE.Vector3());
}

/**
 * A guitar's shots (PRD FR-062, FR-030's three): Front faces the player from the audience, the
 * guitar's body and neck and the music stand beside the player (camera-left) in the frame; Top
 * looks down the neck from above the player's head, the sheets lying on the stand's tray beyond
 * it; Side looks from the player's right at the picking hand and the neck in profile, the
 * sheets turned on the stand to face it. `mirror` stands Side at the player's left. `model`
 * (its stage model) picks its own looks: the upright stands, and is looked at as it stands.
 */
export function guitarShotPose(
  shot: Shot,
  aspect: number,
  frame: GuitarFrame,
  mirror = false,
  model = 'guitar',
): CameraPose {
  const looks = looksOf(model);
  const up = new THREE.Vector3(0, 1, 0);
  if (shot === 'top') {
    const points = [...frame.guitar, ...frame.tray];
    return fitted(
      points,
      middleOf(points),
      looks.top.toward,
      looks.top.fov,
      aspect,
      new THREE.Vector3(0, 0, -1),
    );
  }
  if (shot === 'side') {
    const toward = looks.side.toward.clone();
    if (mirror) toward.x = -toward.x;
    const points = [...frame.guitar, ...frame.desk];
    // On a narrow window the lens widens, as the other instruments' sides do.
    const half = Math.atan(Math.tan((looks.side.fov * Math.PI) / 360) * SIDE_ASPECT);
    const fov =
      aspect >= SIDE_ASPECT
        ? looks.side.fov
        : Math.min(70, (360 / Math.PI) * Math.atan(Math.tan(half) / aspect));
    return fitted(points, middleOf(points), toward, fov, aspect, up);
  }
  const elevation = (looks.front.elevation * Math.PI) / 180;
  const toward = new THREE.Vector3(0, Math.sin(elevation), -Math.cos(elevation));
  const points = [...frame.guitar, ...frame.desk];
  return fitted(points, middleOf(points), toward, looks.front.fov, aspect, up);
}

/**
 * ⛔ **What the Front shows of a piano: its face** — TASK-387E. The keyboard, the music desk and
 * an upright's upper panel, as wide as its case. ⚠ Never the whole model: a grand is 2.7 m deep
 * with its lid propped 2.2 m high, and fitting all of it stood the camera 7.7 m back on every
 * stage, however tall. The face fits a 16:10 stage as the width's framing does, and pulls the
 * camera back only on a short one, where the keys were cut off.
 */
export function pianoFace(root: THREE.Object3D): THREE.Box3 | null {
  root.updateMatrixWorld(true);
  const face = new THREE.Box3();
  for (const name of ['keyboard', 'music_desk', 'upper_panel_pivot', 'fallboard']) {
    const part = root.getObjectByName(name);
    if (part) face.expandByObject(part);
  }
  if (face.isEmpty()) return null;
  const whole = new THREE.Box3().setFromObject(root);
  face.min.x = whole.min.x;
  face.max.x = whole.max.x;
  // The keybed's front under the keys, so the hands' wrists are never cut off.
  face.min.y -= 0.06;
  return face;
}

/** The touched families' shots (Phase M14.2, TASK-950): how high Front looks down, its lens. */
const TOUCH_FRONT = { elevation: 30, fov: 34 };
const TOUCH_SIDE_FOV = 40;

/**
 * ⛔ A touched instrument's shots (Phase M14.2, TASK-950; the owner's instruction 20: Front, Top
 * and Side for every instrument), framed on its own box (`body`, the stand left out): Front from
 * behind the player, looking down over the hands to the music stand beyond; Top from above, the
 * far side up; Side from the player's right (left, mirrored), along it.
 */
export function touchShotPose(
  shot: Shot,
  aspect: number,
  body: THREE.Box3,
  mirror = false,
): CameraPose {
  const corners = [body.min.x, body.max.x].flatMap((x) =>
    [body.min.y, body.max.y].flatMap((y) =>
      [body.min.z, body.max.z].map((z) => new THREE.Vector3(x, y, z)),
    ),
  );
  const centre = body.getCenter(new THREE.Vector3());
  const target = new THREE.Vector3(centre.x, body.max.y - 0.05, centre.z);
  if (shot === 'top') {
    return fitted(corners, target, TOP_TILT, TOP_FOV, aspect, new THREE.Vector3(0, 0, -1));
  }
  if (shot === 'side') {
    const flip = mirror ? -1 : 1;
    const toward = new THREE.Vector3(flip, 0.45, 0.35).normalize();
    return fitted(corners, target, toward, TOUCH_SIDE_FOV, aspect, new THREE.Vector3(0, 1, 0));
  }
  const elevation = (TOUCH_FRONT.elevation * Math.PI) / 180;
  const toward = new THREE.Vector3(0, Math.sin(elevation), Math.cos(elevation));
  return fitted(corners, target, toward, TOUCH_FRONT.fov, aspect, new THREE.Vector3(0, 1, 0));
}

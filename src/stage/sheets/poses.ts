/**
 * Where the sheets stand in each view (PRD FR-028, roadmap TASK-063), read
 * from the piano on stage, never assumed:
 *
 * - **Front:** standing on the music desk, side by side, overlapping by 5 mm,
 *   each a hair in front of the one to its left.
 * - **Side:** still on the desk, each turned about its right edge toward the
 *   side camera — fanned like louvres, so every page faces it and no sheet
 *   passes through its neighbour (the bass-end mirror turns them the other way,
 *   about their left edges, stacked the other way).
 * - **Top:** lying flat on the closed lid, side by side with 10 mm between,
 *   reading upright from the player's side — or, on a guitar's music stand
 *   (PRD FR-062), flat on its desk turned level (its tray), overlapping as they
 *   stood, since five cannot lie 10 mm apart on a stand (`trayPose`).
 *
 * And the two places a sheet passes between the desk and the lid (`fold.ts`):
 * **over the keys**, leaning as on the desk with its top in front of the lid's
 * front edge — clear of everything the lid sweeps — where it waits while the
 * piano closes; and **over the lid's front edge**, above both the lid and the
 * desk.
 *
 * Every pose is the matrix of a sheet whose origin is its bottom edge's middle
 * and whose face looks along its +z (`paper.ts`), in the piano's own space.
 */

import * as THREE from 'three';

import { OVERLAP, SHEET_H, SHEET_W, TOP_GAP, deskFrame } from './paper';

/** Each sheet a hair in front of the one before it on the desk, so the overlaps never fight. */
const STEP_OUT = 0.0006;
/** Off a surface: paper lies on it, never in it. */
const LIFT = 0.0008;
/** How far each sheet turns toward the side camera in Side (degrees). */
const FAN = 35;
/** Over the keys: this far in front of the keys' fronts, and this far above the desk's sheets. */
const HOVER_FORWARD = 0.06;
const HOVER_ABOVE = 0.07;
/** A sheet over the keys keeps its top this far in front of the lid's front edge. */
const CLEAR = 0.02;
/** Off the desk, a sheet's foot clears the lip in front of it by this much. */
const LIP_CLEAR = 0.005;
/** The modelled lips a sheet stands against: an upright's shelf edge, a grand's desk ledge. */
const LIPS = ['music_shelf_lip', 'desk_ledge'];
/** Over the lid's front edge: this far above the higher of the lid and the standing desk. */
const OVER_ABOVE = 0.1;

/** The places a piano gives its sheets. */
export interface SheetPlaces {
  /** The desk's frame, standing: its width, its rise and its face (paper.ts's `deskFrame`). */
  desk: THREE.Matrix4;
  /** Where the sheets lie on the closed lid: its anchor, on the lid's top. */
  lid: THREE.Vector3;
  /** How far the desk leans its sheets back from upright (radians). */
  rake: number;
  /** How far a sheet first lifts off the desk to clear the lip in front of its foot (0: none). */
  rise: number;
  /** Over the keys: the height and the depth a sheet waits at, leaning as on the desk. */
  hover: { y: number; z: number };
  /** Over the lid's front edge: the height and the depth a sheet passes at. */
  over: { y: number; z: number };
  /** A music stand's: in Top the sheets lie on its desk turned level (`trayPose`). */
  tray: boolean;
}

/** The places of the piano under `root`, its player toward `towardPlayer`; `null` without a desk. */
export function sheetPlaces(
  root: THREE.Object3D,
  towardPlayer: THREE.Vector3,
  tray = false,
): SheetPlaces | null {
  root.updateMatrixWorld(true);
  const toRoot = root.matrixWorld.clone().invert();
  const front = root.getObjectByName('sheet_anchor_front');
  const top = root.getObjectByName('sheet_anchor_top');
  if (!front || !top) return null;
  const desk = toRoot
    .clone()
    .multiply(front.matrixWorld)
    .multiply(deskFrame(front, towardPlayer))
    .multiply(new THREE.Matrix4().makeTranslation(0, 0, LIFT));
  const lid = top.getWorldPosition(new THREE.Vector3()).applyMatrix4(toRoot);
  // The sheets standing on the desk reach this high.
  const standing = new THREE.Vector3(0, SHEET_H, 0).applyMatrix4(desk).y;
  const lidNode = root.getObjectByName('lid_panel');
  const lidBox = lidNode ? new THREE.Box3().setFromObject(lidNode).applyMatrix4(toRoot) : null;
  // The closed lid's front edge: the lid as modelled may be open, so its depth, not its height.
  const lidFront = lidBox ? lidBox.max.z : lid.z + SHEET_H;
  // The desk's lean: its sheets' up, tipped back from upright (the player toward +z).
  const up = new THREE.Vector3().setFromMatrixColumn(desk, 1).normalize();
  const rake = Math.atan2(-up.z, up.y);
  const hoverZ = Math.max(HOVER_FORWARD, lidFront + CLEAR + SHEET_H * Math.sin(rake));
  // The lip a sheet's foot would slide into: an upright's shelf edge stands just above it, a
  // grand's ledge just below (no rise).
  const foot = new THREE.Vector3().applyMatrix4(desk);
  const lip = Math.max(
    ...LIPS.map((name) => {
      const part = root.getObjectByName(name);
      return part ? new THREE.Box3().setFromObject(part).applyMatrix4(toRoot).max.y : -Infinity;
    }),
  );
  const rise = Math.max(0, lip + LIP_CLEAR - foot.y);
  return {
    desk,
    lid,
    rake,
    rise,
    // Its top in front of the lid's front edge, so nothing the lid sweeps — an upright's lid
    // overhanging the desk, a grand's open lid over its bass end — is ever above it.
    hover: { y: standing + HOVER_ABOVE, z: hoverZ },
    over: { y: Math.max(lid.y, standing) + OVER_ABOVE, z: lidFront },
    tray,
  };
}

/** Where sheet `i` of `count` stands along the desk, from its middle. */
export function deskX(i: number, count: number): number {
  const total = count * SHEET_W - (count - 1) * OVERLAP;
  return -total / 2 + SHEET_W / 2 + i * (SHEET_W - OVERLAP);
}

/** Where sheet `i` of `count` lies across the lid, from its middle. */
export function lidX(i: number, count: number): number {
  return (i - (count - 1) / 2) * (SHEET_W + TOP_GAP);
}

/**
 * The order the sheets leave the desk in: the frontmost first (on the right,
 * or on the left when mirrored), so a sheet in motion never passes through
 * one still standing behind it. 0 is the first to go.
 */
export function rank(i: number, count: number, mirror: boolean): number {
  return mirror ? i : count - 1 - i;
}

const Y = new THREE.Vector3(0, 1, 0);
const X = new THREE.Vector3(1, 0, 0);
const M = new THREE.Matrix4();
const R = new THREE.Matrix4();

/**
 * Sheet `i` of `count` on the desk, turned `fan` (0–1) of the way toward the
 * side camera — at the treble end, or the bass end when `mirror`ed.
 */
export function deskPose(
  places: SheetPlaces,
  i: number,
  count: number,
  fan: number,
  mirror: boolean,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  const stack = mirror ? count - 1 - i : i;
  const edge = mirror ? -SHEET_W / 2 : SHEET_W / 2;
  const angle = ((mirror ? -1 : 1) * fan * FAN * Math.PI) / 180;
  // Turned about its own edge: out to that edge, round it, and back.
  out.copy(places.desk).multiply(M.makeTranslation(deskX(i, count) + edge, 0, stack * STEP_OUT));
  out.multiply(R.makeRotationAxis(Y, angle)).multiply(M.makeTranslation(-edge, 0, 0));
  return out;
}

/** Sheet `i` of `count` lying flat on the closed lid, its top away from the player. */
export function lidPose(
  places: SheetPlaces,
  i: number,
  count: number,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  return flat(lidX(i, count), places.lid.y + LIFT, places.lid.z + SHEET_H / 2, 90, out);
}

/**
 * Sheet `i` of `count` lying flat on a music stand's tray (its desk turned level, `lid` its
 * anchor): side by side, overlapping as they stood, each a hair above the one before — its top
 * away from the player, reading upright from above their head.
 */
export function trayPose(
  places: SheetPlaces,
  i: number,
  count: number,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  return flat(
    deskX(i, count),
    places.lid.y + LIFT + i * STEP_OUT,
    places.lid.z + SHEET_H / 2,
    90,
    out,
  );
}

/** Sheet `i` of `count` waiting over the keys, side by side as on the lid, leaning as on the desk. */
export function hoverPose(
  places: SheetPlaces,
  i: number,
  count: number,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  return flat(lidX(i, count), places.hover.y, places.hover.z, (places.rake * 180) / Math.PI, out);
}

/** Sheet `i` of `count` passing over the lid's front edge, nearly flat. */
export function overPose(
  places: SheetPlaces,
  i: number,
  count: number,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  return flat(lidX(i, count), places.over.y, places.over.z, 80, out);
}

/** A sheet with its bottom edge's middle at (x, y, z), tipped back `tilt` degrees from standing. */
function flat(x: number, y: number, z: number, tilt: number, out: THREE.Matrix4): THREE.Matrix4 {
  return out.makeRotationAxis(X, (-tilt * Math.PI) / 180).setPosition(x, y, z);
}

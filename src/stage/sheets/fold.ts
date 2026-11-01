/**
 * The sheets' move between the desk and the lid (PRD FR-028, FR-030; roadmap
 * TASK-063), as a function of the view's **lay** (0: the open piano, 1: the
 * closed one — `../pianos/viewState.ts`) and **fan** (0: facing the player,
 * 1: turned toward the side camera). Nothing here owns time: the view's move
 * carries lay and fan across in step with the camera, so a sheet is wherever
 * those numbers say, a move interrupted part-way runs straight back, and the
 * playheads and highlights on the paper never notice.
 *
 * Toward Top, each sheet in turn — the frontmost first (`rank`) — lifts off
 * the desk and waits over the keys, clear of everything the lid sweeps; once
 * the lid is down, each glides back over its front edge and lies flat on it.
 * Toward Front or Side the same runs in reverse, the frontmost landing last.
 *
 * On a guitar's music stand (PRD FR-062) each sheet lifts off the desk, rises
 * in front of it, passes over it to wait high over the stand — each ranked a
 * little higher than the last, so none meets another — while the desk turns
 * level on its knuckle (`TRAY_TILT`), and once it is level comes down onto it
 * (`trayPose`).
 */

import * as THREE from 'three';

import { within, type Window } from '../pianos/viewState';
import { deskPose, hoverPose, lidPose, overPose, rank, trayPose, type SheetPlaces } from './poses';

/** Each sheet's lift off the desk to over the keys: its share of lay, a step later per rank. */
const LIFT_OFF = { from: 0, step: 0.05, span: 0.2 };
/**
 * The lift's three moves, as shares of it: up just clear of the lip in front of its foot
 * (`SheetPlaces.rise`), then forward, still standing, until its top is clear of the lid's
 * front edge, then up over the keys. Rising first would take a sheet into a lid above the
 * desk; sliding first, into an upright's shelf lip.
 */
const UP_TO = 0.15;
const FORWARD_TO = 0.6;
/** …and its glide from over the keys onto the closed lid, once the lid is down. */
const LAY_DOWN = { from: 0.7, step: 0.03, span: 0.18 };

/** Sheet ranked `r`'s window of a move. */
const windowOf = (move: typeof LIFT_OFF, r: number): Window => [
  move.from + r * move.step,
  move.from + r * move.step + move.span,
];

const A = new THREE.Matrix4();
const B = new THREE.Matrix4();
const C = new THREE.Matrix4();
const PA = new THREE.Vector3();
const PB = new THREE.Vector3();
const PC = new THREE.Vector3();
const QA = new THREE.Quaternion();
const QB = new THREE.Quaternion();
const QC = new THREE.Quaternion();
const S = new THREE.Vector3();
/** Where the curve has a sheet now (never one of its own points). */
const AT = new THREE.Vector3();
const CURVE = new THREE.CatmullRomCurve3([PA, PB, PC], false, 'centripetal');

/** A stand's desk turns level over this share of the lay, while its sheets wait above it. */
export const TRAY_TILT: Window = [0.3, 0.68];
/** Over a stand, a sheet rises this far in front of its desk, and waits this far over its tray (m). */
const TRAY_RISE = 0.36;
const TRAY_FORWARD = 0.06;
const TRAY_ABOVE = 0.3;
/** …each ranked sheet this much higher than the one before. */
const TRAY_STACK = 0.035;

/** How far a stand's desk is turned toward level at `lay` (0 standing … 1 level). */
export function trayLevel(lay: number): number {
  const s = within(lay, TRAY_TILT);
  return s * s * (3 - 2 * s);
}

const F = new THREE.Vector3();

/** Sheet `i` of `count` on a music stand at `lay` and `fan`, between its desk and its tray. */
function trayAt(
  places: SheetPlaces,
  i: number,
  count: number,
  lay: number,
  fan: number,
  mirror: boolean,
  out: THREE.Matrix4,
): THREE.Matrix4 {
  const r = rank(i, count, mirror);
  trayPose(places, i, count, C).decompose(PC, QC, S);
  // Waiting high over the tray, flat.
  PB.copy(PC);
  PB.y += TRAY_ABOVE + r * TRAY_STACK;
  const down = within(lay, windowOf(LAY_DOWN, r));
  if (down > 0) {
    const s = down * down * (3 - 2 * down);
    return out.compose(AT.lerpVectors(PB, PC, s), QC, S.set(1, 1, 1));
  }
  const off = within(lay, windowOf(LIFT_OFF, r));
  deskPose(places, i, count, fan, mirror, A);
  if (off <= 0) return out.copy(A);
  A.decompose(PA, QA, S);
  // Up in front of the desk, still standing; then back over it, turning flat.
  F.setFromMatrixColumn(places.desk, 2).normalize();
  const up = within(off, [0, 0.45]);
  const over = within(off, [0.45, 1]);
  AT.copy(PA)
    .addScaledVector(F, TRAY_FORWARD * Math.min(1, up * 3))
    .setY(PA.y + TRAY_RISE * up * up * (3 - 2 * up));
  if (over > 0) AT.lerp(PB, over * over * (3 - 2 * over));
  return out.compose(AT, QA.slerp(QC, over), S.set(1, 1, 1));
}

/** Sheet `i` of `count` at `lay` and `fan`: its matrix in the piano's space. */
export function sheetAt(
  places: SheetPlaces,
  i: number,
  count: number,
  lay: number,
  fan: number,
  mirror: boolean,
  out = new THREE.Matrix4(),
): THREE.Matrix4 {
  if (places.tray) return trayAt(places, i, count, lay, fan, mirror, out);
  const r = rank(i, count, mirror);
  const down = within(lay, windowOf(LAY_DOWN, r));
  if (down > 0) {
    // Over the keys, over the lid's front edge, onto the lid.
    hoverPose(places, i, count, A).decompose(PA, QA, S);
    overPose(places, i, count, B).decompose(PB, QB, S);
    lidPose(places, i, count, C).decompose(PC, QC, S);
    const at = CURVE.getPoint(down, AT);
    const turn = down < 0.5 ? QA.slerp(QB, down * 2) : QB.slerp(QC, down * 2 - 1);
    return out.compose(at, turn, S.set(1, 1, 1));
  }
  const off = within(lay, windowOf(LIFT_OFF, r));
  deskPose(places, i, count, fan, mirror, A);
  if (off <= 0) return out.copy(A);
  // Off the desk to over the keys: up off the ledge, forward, then up — turning from the
  // side camera to face the player only on the last, clear of everything.
  A.decompose(PA, QA, S);
  hoverPose(places, i, count, B).decompose(PB, QB, S);
  const up = within(off, [0, UP_TO]);
  const forward = within(off, [UP_TO, FORWARD_TO]);
  const rise = within(off, [FORWARD_TO, 1]);
  PC.set(
    PA.x + (PB.x - PA.x) * forward,
    PA.y + places.rise * up + (PB.y - PA.y - places.rise) * rise,
    PA.z + (PB.z - PA.z) * forward,
  );
  return out.compose(PC, QA.slerp(QB, rise), S.set(1, 1, 1));
}

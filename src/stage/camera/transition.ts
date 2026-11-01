/**
 * The camera's move between **any two shots** (PRD FR-030, roadmap TASK-062):
 * along a Catmull-Rom path through a midpoint raised 0.4 m above the straight
 * line — raised further until the path passes clear of the instrument, so the
 * camera never goes through it — eased with smootherstep, its field of view
 * and its up carried across with it, over `--duration-view` (1,400 ms; 700 at
 * Quick; a cut at Reduce).
 *
 * ⛔ Only the camera moves: nothing here reads or writes the song, the keys,
 * the hands or the highlights.
 */

import * as THREE from 'three';

import { progressAt, smootherstep } from './focus';
import type { CameraPose } from './shots';

/** `--duration-view`: the move's length at each motion setting (Settings → Motion). */
export const VIEW_MS = { normal: 1400, quick: 700, reduce: 0 } as const;
export type Motion = keyof typeof VIEW_MS;

/** How far the path's middle rises above the straight line between the shots (PRD FR-030). */
export const RISE = 0.4;
/** How far the path keeps from the instrument's box. */
const CLEARANCE = 0.05;
/** The points along the path the clearance is checked at. */
const SAMPLES = 48;

/** The path between two camera poses, clear of `obstacle` (the instrument's box), if any. */
export class ViewPath {
  private readonly curve: THREE.CatmullRomCurve3;
  /** The raised middle the path passes through. */
  readonly middle: THREE.Vector3;

  constructor(
    readonly from: CameraPose,
    readonly to: CameraPose,
    obstacle: THREE.Box3 | null = null,
  ) {
    const middle = from.position.clone().lerp(to.position, 0.5);
    middle.y += RISE;
    this.middle = middle;
    this.curve = new THREE.CatmullRomCurve3(
      [from.position, middle, to.position],
      false,
      'centripetal',
    );
    const keepOut = obstacle?.clone().expandByScalar(CLEARANCE);
    // Up until the path is clear, a few centimetres at a time; an end inside the
    // box itself (a close-up) leaves the path as straight as it can.
    const inside =
      keepOut && (keepOut.containsPoint(from.position) || keepOut.containsPoint(to.position));
    for (let i = 0; keepOut && !inside && i < 60 && this.enters(keepOut); i++) middle.y += 0.05;
  }

  /** Whether the path passes through `box` anywhere but at its ends. */
  enters(box: THREE.Box3): boolean {
    const at = new THREE.Vector3();
    for (let i = 1; i < SAMPLES; i++) {
      if (box.containsPoint(this.curve.getPoint(i / SAMPLES, at))) return true;
    }
    return false;
  }

  /** The pose `t` (0–1, eased already) of the way along. */
  at(t: number, out: CameraPose = blankPose()): CameraPose {
    this.curve.getPoint(t, out.position);
    out.target.lerpVectors(this.from.target, this.to.target, t);
    out.fov = this.from.fov + (this.to.fov - this.from.fov) * t;
    out.up.lerpVectors(this.from.up, this.to.up, t).normalize();
    return out;
  }
}

/** A pose to fill in. */
export const blankPose = (): CameraPose => ({
  position: new THREE.Vector3(),
  target: new THREE.Vector3(),
  fov: 0,
  up: new THREE.Vector3(0, 1, 0),
});

/** The pose `camera` is in now, looking at `target`. */
export function poseOf(camera: THREE.PerspectiveCamera, target: THREE.Vector3): CameraPose {
  return {
    position: camera.position.clone(),
    target: target.clone(),
    fov: camera.fov,
    up: camera.up.clone(),
  };
}

/** One move along a path: begun at `start`, `ms` long. */
export class ViewMove {
  constructor(
    readonly path: ViewPath,
    readonly start: number,
    readonly ms: number,
  ) {}

  /** How far the move has gone at `now` (0–1), in time. */
  progress(now: number): number {
    return progressAt(now, this.start, this.ms);
  }

  /** The camera's pose at `now`. */
  pose(now: number, out?: CameraPose): CameraPose {
    return this.path.at(smootherstep(this.progress(now)), out);
  }

  /** Whether it has arrived by `now`. */
  done(now: number): boolean {
    return this.progress(now) >= 1;
  }
}

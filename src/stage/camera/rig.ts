/**
 * The view on stage (PRD FR-030, roadmap TASK-062): the shot the camera is in,
 * or on its way to, and the move there — and with it the stage's **lay** and
 * **fan** (`../pianos/viewState.ts`, `../sheets/fold.ts`), carried across in
 * step, so the piano opens or closes and the sheets lift, turn or lie down
 * while the camera glides.
 *
 * A move asked for mid-move starts from wherever the camera, the piano and the
 * sheets are: back to the shot it came from, it takes as long as it had gone;
 * on to another, the whole length.
 *
 * ⛔ Only the camera and the set move: nothing here reads or writes the song.
 */

import * as THREE from 'three';

import { applyPose, type CameraPose, type Shot } from './shots';
import { smootherstep } from './focus';
import { ViewMove, ViewPath, blankPose, poseOf } from './transition';

/** The stage's state in a view: lay (the piano open 0, closed 1) and fan (the sheets facing the player 0, the side camera 1). */
export interface Dressing {
  lay: number;
  fan: number;
}

/** Each shot's dressing: Top closes the piano, Side turns the sheets; a hand shot is Front's. */
export const DRESSING: Record<Shot, Dressing> = {
  front: { lay: 0, fan: 0 },
  top: { lay: 1, fan: 0 },
  side: { lay: 0, fan: 1 },
  leftHand: { lay: 0, fan: 0 },
  rightHand: { lay: 0, fan: 0 },
  frettingHand: { lay: 0, fan: 0 },
  pickingHand: { lay: 0, fan: 0 },
  hands: { lay: 0, fan: 0 },
  feet: { lay: 0, fan: 0 },
};

interface Move {
  /** The camera's path and its timing; the move ends in the rig's `shot`. */
  motion: ViewMove;
  /** The shot it left. */
  left: Shot;
  /** The stage's lay and fan when it set off. */
  from: Dressing;
}

export class ViewRig {
  /** The shot the camera is in, or going to. */
  shot: Shot = 'front';
  private move: Move | null = null;
  private readonly pose = blankPose();
  private readonly shift = new THREE.Vector3();

  /**
   * `poseFor` frames a shot for the stage as it is now; `obstacle` is the
   * instrument's box, which no path passes through.
   */
  constructor(
    private readonly poseFor: (shot: Shot) => CameraPose,
    private readonly obstacle: () => THREE.Box3 | null,
  ) {}

  /** Whether a move is under way. */
  get moving(): boolean {
    return this.move !== null;
  }

  /**
   * Go to `shot` over `ms`, from the camera as it is now (looking at
   * `target`): straight back to the shot it is leaving takes as long as it
   * has gone.
   */
  go(shot: Shot, camera: THREE.PerspectiveCamera, target: THREE.Vector3, now: number, ms: number) {
    if (shot === this.shot && !this.move) return;
    const from = this.dressingAt(now);
    let length = ms;
    if (this.move && shot === this.move.left) length = Math.min(ms, now - this.move.motion.start);
    const path = new ViewPath(poseOf(camera, target), this.poseFor(shot), this.obstacle());
    this.move = { motion: new ViewMove(path, now, Math.max(0, length)), left: this.shot, from };
    this.shot = shot;
  }

  /** Be in `shot` at once, nothing moving (a project reopened, Reduce motion). */
  jump(shot: Shot): void {
    this.shot = shot;
    this.move = null;
  }

  /** The stage's lay and fan at `now`: across the move evenly in time, the parts easing in their own windows. */
  dressingAt(now: number): Dressing {
    const m = this.move;
    const to = DRESSING[this.shot];
    if (!m) return to;
    const t = m.motion.progress(now);
    return {
      lay: m.from.lay + (to.lay - m.from.lay) * t,
      fan: m.from.fan + (to.fan - m.from.fan) * t,
    };
  }

  /**
   * Put `camera` where the view is at `now` — on its way, or in its shot as
   * framed for the stage now — and say whether it is still moving.
   */
  apply(camera: THREE.PerspectiveCamera, now: number): boolean {
    const m = this.move;
    if (!m) {
      applyPose(camera, this.poseFor(this.shot));
      return false;
    }
    const pose = m.motion.pose(now, this.pose);
    // An end that moves (a hand shot following its hand): the path's end as it was when the move
    // set off, eased over to where it is now — so the camera arrives on it, never jumping.
    const live = this.poseFor(this.shot);
    const end = m.motion.path.to;
    if (live !== end) {
      const k = smootherstep(m.motion.progress(now));
      pose.position.addScaledVector(this.shift.subVectors(live.position, end.position), k);
      pose.target.addScaledVector(this.shift.subVectors(live.target, end.target), k);
    }
    applyPose(camera, pose);
    if (!m.motion.done(now)) return true;
    this.move = null;
    // Arrived: framed for the stage as it is now (a window resized, a piano changed, mid-move).
    applyPose(camera, this.poseFor(this.shot));
    return false;
  }

  /** What the camera looks at now. */
  target(now: number): THREE.Vector3 {
    const m = this.move;
    return (m ? m.motion.pose(now) : this.poseFor(this.shot)).target.clone();
  }
}

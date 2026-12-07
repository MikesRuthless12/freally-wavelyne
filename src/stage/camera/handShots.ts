/**
 * The hand shots (owner instructions 135, 137 — TASK-380): a close camera on one hand, or both,
 * or the feet, that follows it as it plays, *"so that you can see exactly how notes are being
 * played and the finger placements"*. Each is a close version of the stand's own Front (the
 * kit's feet of its Side, where the kick drum hides no pedal), looking the same way — raised
 * where the fingers on the keys or pads read better from higher — and framed so the hand and
 * what it plays fill the stage: a hand and the keys or strings under it, both sticks over the
 * drums, the pedals and the feet on them.
 */

import * as THREE from 'three';

import type { HandShot, HandStand } from './order';
import type { CameraPose } from './shots';

// ⛔ The shots' names and order live with no three (`order.ts`, TASK-377): the header and V read
// them before the stage loads.
export { HAND_SHOTS_OF, isHandShot, type HandShot, type HandStand } from './order';

/** A hand shot's framing on a stand. */
export interface HandFraming {
  /** The stand's shot it is a close-up of: the way it looks. */
  from: 'front' | 'side';
  /** How wide a stretch around the hand it frames (metres). */
  width: number;
  /** The camera's angle above level, where the stand's own is too low to see the fingers. */
  elevation?: number;
  /** From behind the player, over the shoulder, the other way from the stand's shot. */
  behind?: boolean;
  /**
   * How far above the frame's middle the hand stands, as a share of the stretch's width: clear
   * of the sheet tray along the stage's foot.
   */
  lift?: number;
}

/** Each stand's hand shots' framings (read every frame: made once). */
const FRAMINGS: Record<HandStand, Partial<Record<HandShot, Readonly<HandFraming>>>> = {
  // A hand's reach and a little either side; from above enough to see each finger on its key.
  piano: {
    leftHand: { from: 'front', width: 0.36, elevation: 40 },
    rightHand: { from: 'front', width: 0.36, elevation: 40 },
  },
  // The fretting hand's four frets and the strings under them, face on; the picking hand from
  // above, as its player looks down on the strings it plays.
  guitar: {
    frettingHand: { from: 'front', width: 0.34, lift: 0.08 },
    pickingHand: { from: 'front', width: 0.3, elevation: 45, lift: 0.1 },
  },
  pads: { hands: { from: 'front', width: 0.5, elevation: 50, lift: 0.1 } },
  kit: {
    feet: { from: 'side', width: 0.9, elevation: 18, lift: 0.1 },
    // Over the drummer's shoulder: each stick on the piece it strikes, nothing in front.
    hands: { from: 'front', width: 1.1, elevation: 45, behind: true, lift: 0.05 },
  },
  // ⛔ The touched families (Phase M14.2): both hands and what they play, from behind the player.
  touch: { hands: { from: 'front', width: 0.9, elevation: 40, behind: true, lift: 0.05 } },
};

/** The framing of `shot` on `stand`, or none where the stand has no such shot. */
export function handFraming(stand: HandStand, shot: HandShot): Readonly<HandFraming> | null {
  return FRAMINGS[stand][shot] ?? null;
}

/** The hand shots' lens: longer than the views', so a hand is not stretched near the frame's edge. */
const HAND_FOV = 30;

// Scratch: the way back to the camera, and the frame's own sideways and up.
const look = new THREE.Vector3();
const side = new THREE.Vector3();
const frameUp = new THREE.Vector3();

/**
 * The pose that frames `framing` around `focus`, looking as `base` (the stand's own shot) does,
 * for a camera of `aspect`. A fresh pose (a move keeps its end by reference).
 */
export function handShotPose(
  base: CameraPose,
  framing: HandFraming,
  focus: THREE.Vector3,
  aspect: number,
): CameraPose {
  // The way back from what it looks at to the camera: the base's, raised if asked.
  look.subVectors(base.position, base.target).normalize();
  if (framing.behind) look.set(-look.x, look.y, -look.z);
  if (framing.elevation !== undefined) {
    const level = Math.hypot(look.x, look.z) || 1;
    const up = Math.sin((framing.elevation * Math.PI) / 180);
    const across = Math.cos((framing.elevation * Math.PI) / 180);
    look.set((look.x / level) * across, up, (look.z / level) * across);
  }
  const halfV = (HAND_FOV * Math.PI) / 360;
  const halfH = Math.atan(Math.tan(halfV) * aspect);
  // Far enough that the stretch fits across, and two thirds of it fits up and down.
  const distance = Math.max(
    framing.width / 2 / Math.tan(halfH),
    (framing.width * 2) / 3 / 2 / Math.tan(halfV),
  );
  // Lifted: both moved down the frame's own up, so the hand stands above the middle.
  const target = focus.clone();
  if (framing.lift) {
    side.crossVectors(base.up, look).normalize();
    frameUp.crossVectors(look, side).normalize();
    target.addScaledVector(frameUp, -framing.lift * framing.width);
  }
  return {
    position: target.clone().addScaledVector(look, distance),
    target,
    fov: HAND_FOV,
    up: base.up.clone(),
  };
}

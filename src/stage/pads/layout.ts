/**
 * The pad controller's layout (PRD FR-136), number for number as
 * `art/blender/padcontroller.py` builds it — `scripts/models.test.mjs` holds every pad to it
 * within 0.1 mm. Blender's z-up frame is three's y-up: Blender (x, y, z) is three (x, z, -y),
 * the player toward +z.
 */

/** A pad's side, the gap between pads, and their pitch (m). */
export const PAD = 0.062;
export const PAD_GAP = 0.008;
export const PAD_PITCH = PAD + PAD_GAP;
/** The front row's front edge, behind the controller's front (m). */
export const GRID_FRONT = 0.045;
/** A pad's top above the floor (m). */
export const PAD_TOP = 0.728;
/** The pads, four rows of four. */
export const PAD_COUNT = 16;
/** The rows as they stand on the controller, the top row first: each row's first pad. */
export const PAD_ROWS: readonly number[] = [12, 8, 4, 0];
/** The note each pad plays in the common default (General MIDI 36–51 from the bottom-left). */
export const DEFAULT_PAD_NOTES: readonly number[] = Array.from(
  { length: PAD_COUNT },
  (_, i) => 36 + i,
);

/** Pad `index`'s top centre: 0–15 from the bottom-left, row by row away from the player. */
export function padCentre(index: number): { x: number; y: number; z: number } {
  const row = Math.floor(index / 4);
  const col = index % 4;
  return {
    x: (col - 1.5) * PAD_PITCH,
    y: PAD_TOP,
    z: -(GRID_FRONT + PAD / 2 + row * PAD_PITCH),
  };
}

/** Pad `index`'s node in the model, and its light's. */
export const padNode = (index: number) => `pad_${String(index + 1).padStart(2, '0')}`;
export const padLightNode = (index: number) => `${padNode(index)}_light`;

/** ⛔ A pad under the mouse (TASK-376): which, from the bottom-left, and the note it plays. */
export interface PadHit {
  readonly pad: number;
  readonly note: number;
}

/**
 * ⛔ **Wavelyne Echo Reverb's controls, found by id, and the kind each is drawn as** — TASK-654.
 * THE LAYOUT PASS's rule 2 (`design-system/freally-wavelyne/MASTER.md`): on and off is an
 * **icon toggle**; one of two to five short choices worth seeing at once a **segmented
 * switch**; one of more, or of long ones, a **dropdown**; a continuous control **the fleet
 * knob** (THE NEW KNOBS). ⚠ The rule and the controls by id are the faces' one copy
 * (`../faceControl`), under the names this face has always read them by.
 */

import { SEGMENT_ROOM } from '../choices';
import { kindIn, valueOf, type Found } from '../faceControl';

export {
  choiceOf,
  controlsById as byId,
  isOn,
  valueOf,
  type ControlKind,
  type Found,
} from '../faceControl';

/** ⛔ What a control is drawn as: the faces' one function, at the room this face was built to. */
export const kindOf = kindIn(SEGMENT_ROOM.m13Rooms);

/** ⛔ The main controls are drawn this large (px); the rest at the knob's own size. */
export const MAIN_KNOB = 60;

/** ⛔ The controls the network's wiring is drawn from: the mode, and how Warp and Density set it. */
export const WIRED_BY: readonly string[] = ['mode', 'warp', 'density'];

/**
 * ⚠ **What the wiring's controls read now, in one string** — the network asked of the device
 * again when one of them moves, never on a render (or a knob elsewhere) that moved none.
 */
export function wiringRevision(found: ReadonlyMap<string, Found>): string {
  return WIRED_BY.map((id) => String(valueOf(found, id, Number.NaN))).join(',');
}

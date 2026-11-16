/**
 * ⛔ **A device's controls, found by id, and the kind of control each is drawn as** — TASK-654
 * (Phase M13's faces: Wavelyne Voice Changer, Reverb, Plate and Room). THE LAYOUT PASS's rule 2
 * (`design-system/freally-wavelyne/MASTER.md`): on and off is an **icon toggle**; one of two to
 * five short choices worth seeing at once is a **segmented switch**; one of more, or of long
 * ones, a **dropdown**; a continuous control is **the fleet knob** (THE NEW KNOBS). ⚠ The rule
 * and the controls by id are the faces' one copy (`../faceControl`), under the names these faces
 * have always read them by.
 */

import type { PanelParam } from '../../../bindings/PanelParam';
import { SEGMENT_ROOM } from '../choices';
import { kindIn } from '../faceControl';

export {
  choiceOf,
  controlsById as byId,
  isOn,
  valueOf,
  type ControlKind,
  type Found,
} from '../faceControl';

/** ⛔ What a control is drawn as: the faces' one function, at the room these were built to. */
export const kindOf = kindIn(SEGMENT_ROOM.m13Rooms);

/** ⛔ A face's main controls are drawn this large (px); the rest at the knob's own size. */
export const MAIN_KNOB = 60;

/**
 * ⚠ **What every control reads now, in one string** — a picture asked of the device again when
 * it changes (the decay and tone curves), never on a render that moved nothing.
 */
export function revisionOf(params: readonly PanelParam[]): string {
  return params.map((param) => param.value).join(',');
}

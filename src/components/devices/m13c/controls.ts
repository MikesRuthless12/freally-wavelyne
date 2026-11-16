/**
 * ⛔ **What the three faces know of a control** — TASK-654: what it is drawn as (THE LAYOUT PASS's
 * rule 2), its state, its name, and the device's controls by id. ⚠ All of it the faces' one copy
 * (`../faceControl`), under the names these faces have always read it by.
 */

import { SEGMENT_ROOM } from '../choices';
import { kindIn } from '../faceControl';

export {
  choiceOf,
  isOn,
  useControlsById as useFound,
  type ControlKind as Kind,
  type Found,
} from '../faceControl';

/** ⛔ What a control is drawn as: the faces' one function, at the room these were built to. */
export const kindOf = kindIn(SEGMENT_ROOM.m13Tools);

/** A main control's knob, px (the fleet knob's own is 44). */
export const MAIN_KNOB = 60;
/** A detail control's knob, px. */
export const DETAIL_KNOB = 40;

/** ⛔ A control's name in the producer's language — the one copy, `../controlLabel`. */
export { useControlLabel } from '../controlLabel';

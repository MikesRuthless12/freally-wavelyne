/**
 * ⛔ **THE FLAGSHIP FACES' CONTROLS** — TASK-635. Every one of a device's controls drawn as what
 * it is, by THE LAYOUT PASS's rule 2 (`design-system/freally-wavelyne/MASTER.md`): a number is
 * the fleet knob (the panel's own `ParamKnob`), on and off an icon toggle with its word beside it,
 * two to five short choices a segmented switch, more a dropdown. Each moves its control through
 * the one door the panel's knobs use (`onParam`), and each carries a test id
 * (`<prefix>-<control id>`).
 *
 * ⚠ Found by the control's id, never its position: a face reads `threshold`, not index 0, so a
 * control appended to the device later cannot move what a face draws.
 */

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { SEGMENT_ROOM } from '../choices';
import { kindOf } from '../faceControl';
import { ParamCell } from '../look/Cell';

/** What a face may ask of one control. */
/** ⚠ A knob asked for at this size or larger, px, is drawn as a main control of the look. */
const MAIN_FROM_PX = 52;

export interface ControlLook {
  /** The knob's size, px (the fleet knob's own size by default). */
  readonly size?: number;
  /** The icon toggle's glyph, for an on/off control. */
  readonly glyph?: GlyphName;
  /** A dropdown even for a short list (a list whose order reads as a scale). */
  readonly dropdown?: boolean;
}

/** ⛔ **One control, drawn as what it is.** */
export function FaceControl({
  param,
  index,
  onParam,
  testId,
  look = {},
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
  readonly testId: string;
  readonly look?: ControlLook;
}) {
  // ⛔ What it is drawn as is the faces' one function, at the room these faces were built to.
  const own = kindOf(param, SEGMENT_ROOM.m12Flagship);
  const kind = own === 'segmented' && look.dropdown === true ? 'dropdown' : own;
  // ⛔ TASK-679C: a cell of the look's grid — its name above, the fleet knob with its value in
  // its window. A knob asked for large (`look.size`) is one of the face's main controls.
  return (
    <ParamCell
      param={param}
      index={index}
      onParam={onParam}
      size={look.size !== undefined && look.size >= MAIN_FROM_PX ? 'main' : 'detail'}
      testId={testId}
      kind={kind}
      glyph={look.glyph}
    />
  );
}

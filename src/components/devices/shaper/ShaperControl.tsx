/**
 * ⛔ **ONE OF WAVELYNE SHAPER'S CONTROLS, DRAWN AS WHAT IT IS** — TASK-654, by THE LAYOUT PASS's
 * rules (`design-system/freally-wavelyne/MASTER.md` § 3, rule 2): on and off is an icon toggle
 * (its name engraved beside it), two to five short choices a segmented switch, more a dropdown, and
 * every continuous control the fleet knob (`ParamKnob`). ⚠ Each turns the device through the one
 * door the panel's knobs use (`onParam`).
 */

import type { PanelParam } from '../../../bindings/PanelParam';
import { SEGMENT_ROOM } from '../choices';
import { kindOf } from '../faceControl';
import { ParamCell } from '../look/Cell';
import { ShaperIcon } from './icons';

export function ShaperControl({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  // ⛔ TASK-679C: a cell of the look's grid — its name above, the fleet knob with its value in
  // its window — as what this face's own room says it is; a switch keeps the face's own icon.
  return (
    <ParamCell
      param={param}
      index={index}
      onParam={onParam}
      size="detail"
      testId={`shaper-param-${param.id}`}
      kind={kindOf(param, SEGMENT_ROOM.shaper)}
      icon={<ShaperIcon name="power" size={16} />}
    />
  );
}

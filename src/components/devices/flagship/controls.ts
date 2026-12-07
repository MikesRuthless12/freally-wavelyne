/**
 * ⛔ **WHAT A FACE KNOWS OF ITS DEVICE'S CONTROLS** — TASK-654: each control by its id with its
 * place in the panel's order (the index the one door, `onParam`, takes), its name in the
 * producer's language, and which kind of control THE LAYOUT PASS's rule 2 draws it as. ⚠ No
 * components: `FaceControl` and `ControlFace` draw from these.
 */

import { useMemo, type ReactNode } from 'react';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { SEGMENT_ROOM, type ChoiceParam } from '../choices';
import { kindOf, useControlsById, type Found } from '../faceControl';

import type { ValueOf } from './layout';

/** ⛔ A control with its place, and whether it is a switch: the faces' one copy. */
export { isSwitch, type Found } from '../faceControl';

/** How a face wants some of its controls drawn. */
export interface ControlOptions {
  /** The glyph of an on/off control's icon toggle, by control id (`confirm` when not given). */
  readonly glyphs?: Readonly<Record<string, GlyphName>>;
  /** ⛔ Controls whose number a producer types — drawn as a number field. */
  readonly typed?: ReadonlySet<string>;
  /** Controls the face draws itself, by id. */
  readonly custom?: Readonly<Record<string, (found: Found) => ReactNode>>;
}

/** The knob's cap, px, for a face's main controls (its detail keeps the knob's own size). */
export const MAIN_KNOB = 60;

/**
 * Whether a selector's choices are a segmented switch: the faces' one function, at the room
 * these were built to.
 */
export function isSegmented(param: ChoiceParam): boolean {
  return kindOf(param, SEGMENT_ROOM.m13Flagship) === 'segmented';
}

/** ⛔ A control's name in the producer's language — the one copy, `../controlLabel`. */
export { useControlLabel } from '../controlLabel';

/** The controls by id, each with its index in the panel's order, and a value by id. */
export function useControls(params: readonly PanelParam[]) {
  const byId = useControlsById(params);
  return useMemo(() => {
    const value: ValueOf = (id) => byId.get(id)?.param.value ?? Number.NaN;
    return { byId, value };
  }, [byId]);
}

/**
 * ⛔ **WHAT A FACE KNOWS OF ITS DEVICE'S CONTROLS** — TASK-654: each control by its id with its
 * place in the panel's order (the index the one door, `onParam`, takes), its name in the
 * producer's language, and which kind of control THE LAYOUT PASS's rule 2 draws it as. ⚠ No
 * components: `FaceControl` and `ControlFace` draw from these.
 */

import { useMemo, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';

import type { ValueOf } from './layout';

/** A control with its place in the device's panel order — the index `onParam` takes. */
export interface Found {
  readonly param: PanelParam;
  readonly index: number;
}

/** How a face wants some of its controls drawn. */
export interface ControlOptions {
  /** The glyph of an on/off control's icon toggle, by control id (`confirm` when not given). */
  readonly glyphs?: Readonly<Record<string, GlyphName>>;
  /** ⛔ Controls whose number a producer types — drawn as a number field. */
  readonly typed?: ReadonlySet<string>;
  /** Controls the face draws itself, by id. */
  readonly custom?: Readonly<Record<string, (found: Found) => ReactNode>>;
}

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; more is a dropdown. */
const SEGMENTS = 5;
const SHORT = 13;
/** The knob's cap, px, for a face's main controls (its detail keeps the knob's own size). */
export const MAIN_KNOB = 60;

/** Whether a control is on and off: two choices, the first `Off` (as the panel's grid reads it). */
export function isSwitch(param: PanelParam): boolean {
  return param.choices.length === 2 && param.choices[0] === 'Off';
}

/** Whether a selector's choices fit a segmented switch. */
export function isSegmented(param: PanelParam): boolean {
  return (
    param.choices.length > 1 &&
    param.choices.length <= SEGMENTS &&
    param.choices.every((choice) => choice.length <= SHORT)
  );
}

/** A control's name in the producer's language — its English name for a key no catalogue has. */
export function useControlLabel(param: PanelParam): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** The controls by id, each with its index in the panel's order, and a value by id. */
export function useControls(params: readonly PanelParam[]) {
  return useMemo(() => {
    const byId = new Map<string, Found>(params.map((param, index) => [param.id, { param, index }]));
    const value: ValueOf = (id) => byId.get(id)?.param.value ?? Number.NaN;
    return { byId, value };
  }, [params]);
}

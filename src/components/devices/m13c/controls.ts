/**
 * ⛔ **What the three faces know of a control** — TASK-654: what it is drawn as (THE LAYOUT PASS's
 * rule 2), its state, its name, and the device's controls by id. ⚠ Apart from the components, so
 * each is tested alone.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';

/** A main control's knob, px (the fleet knob's own is 44). */
export const MAIN_KNOB = 60;
/** A detail control's knob, px. */
export const DETAIL_KNOB = 40;

/** ⚠ Two to five choices, each this short or shorter, are a segmented switch; more a dropdown. */
const SEGMENTS = 5;
const SHORT = 12;

/** A control and where it sits in the device's own order (what `onParam` takes). */
export interface Found {
  readonly param: PanelParam;
  readonly index: number;
}

/** What a control is drawn as. */
export type Kind = 'toggle' | 'segmented' | 'dropdown' | 'knob';

/** ⛔ **What `param` is drawn as** — by its choices, never by a list of ids. */
export function kindOf(param: Pick<PanelParam, 'choices'>): Kind {
  const { choices } = param;
  if (choices.length === 2 && choices[0] === 'Off') return 'toggle';
  if (choices.length === 0) return 'knob';
  return choices.length <= SEGMENTS && choices.every((choice) => choice.length <= SHORT)
    ? 'segmented'
    : 'dropdown';
}

/** A choice control's index, as a whole number. */
export function choiceOf(param: Pick<PanelParam, 'value'>): number {
  return Math.round(param.value);
}

/** ⛔ A toggle's state: on at 1. */
export function isOn(param: Pick<PanelParam, 'value'>): boolean {
  return param.value >= 0.5;
}

/** ⛔ **A device's controls by id**, each with its place in the device's order. */
export function useFound(params: readonly PanelParam[]): ReadonlyMap<string, Found> {
  return useMemo(
    () => new Map(params.map((param, index) => [param.id, { param, index }] as const)),
    [params],
  );
}

/** A control's name in the producer's language — the panel's own (`controlLabels`). */
export function useControlLabel(param: Pick<PanelParam, 'labelKey' | 'name'>): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/**
 * ⛔ **A device's controls, found by id, and the kind of control each is drawn as** — TASK-654
 * (Phase M13's faces: Wavelyne Voice Changer, Reverb, Plate and Room). THE LAYOUT PASS's rule 2
 * (`design-system/freally-wavelyne/MASTER.md`): on and off is an **icon toggle**; one of two to
 * five short choices worth seeing at once is a **segmented switch**; one of more, or of long
 * ones, a **dropdown**; a continuous control is **the fleet knob** (THE NEW KNOBS). ⚠ No React,
 * so each rule is tested alone.
 */

import type { PanelParam } from '../../../bindings/PanelParam';

/** One control, and where it sits in its device's list — the index `onParam` is sent. */
export interface Found {
  readonly param: PanelParam;
  readonly index: number;
}

/** ⛔ A face's main controls are drawn this large (px); the rest at the knob's own size. */
export const MAIN_KNOB = 60;

/** ⚠ The most letters a segmented switch's choices may hold between them before it is a list. */
const SEGMENTED_LETTERS = 36;

/** Every control by its id. */
export function byId(params: readonly PanelParam[]): ReadonlyMap<string, Found> {
  return new Map(params.map((param, index) => [param.id, { param, index }]));
}

export type ControlKind = 'toggle' | 'segmented' | 'dropdown' | 'knob';

/** ⛔ **What a control is drawn as** — rule 2, from what the control is. */
export function kindOf(param: PanelParam): ControlKind {
  const { choices } = param;
  if (choices.length === 2 && choices[0] === 'Off') return 'toggle';
  if (choices.length === 0) return 'knob';
  const letters = choices.reduce((sum, choice) => sum + choice.length, 0);
  return choices.length <= 5 && letters <= SEGMENTED_LETTERS ? 'segmented' : 'dropdown';
}

/** A control's value as its choice's index. */
export function choiceOf(param: PanelParam): number {
  return Math.round(param.value);
}

/** Whether an on/off control is on. */
export function isOn(param: PanelParam | undefined): boolean {
  return param !== undefined && param.value >= 0.5;
}

/** A control's value by its id, or `fallback` for one the device does not have. */
export function valueOf(found: ReadonlyMap<string, Found>, id: string, fallback: number): number {
  return found.get(id)?.param.value ?? fallback;
}

/**
 * ⚠ **What every control reads now, in one string** — a picture asked of the device again when
 * it changes (the decay and tone curves), never on a render that moved nothing.
 */
export function revisionOf(params: readonly PanelParam[]): string {
  return params.map((param) => param.value).join(',');
}

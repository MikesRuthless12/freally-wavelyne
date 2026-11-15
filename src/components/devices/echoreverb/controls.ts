/**
 * ⛔ **Wavelyne Echo Reverb's controls, found by id, and the kind each is drawn as** — TASK-654.
 * THE LAYOUT PASS's rule 2 (`design-system/freally-wavelyne/MASTER.md`): on and off is an
 * **icon toggle**; one of two to five short choices worth seeing at once a **segmented
 * switch**; one of more, or of long ones, a **dropdown**; a continuous control **the fleet
 * knob** (THE NEW KNOBS). ⚠ No React, so each rule is tested alone.
 */

import type { PanelParam } from '../../../bindings/PanelParam';

/** One control, and where it sits in the device's list — the index `onParam` is sent. */
export interface Found {
  readonly param: PanelParam;
  readonly index: number;
}

/** ⛔ The main controls are drawn this large (px); the rest at the knob's own size. */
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

/** ⛔ The controls the network's wiring is drawn from: the mode, and how Warp and Density set it. */
export const WIRED_BY: readonly string[] = ['mode', 'warp', 'density'];

/**
 * ⚠ **What the wiring's controls read now, in one string** — the network asked of the device
 * again when one of them moves, never on a render (or a knob elsewhere) that moved none.
 */
export function wiringRevision(found: ReadonlyMap<string, Found>): string {
  return WIRED_BY.map((id) => String(valueOf(found, id, Number.NaN))).join(',');
}

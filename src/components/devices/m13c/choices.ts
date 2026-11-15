/**
 * ⛔ **What a control's choices are called** — the three faces' one door for them (TASK-654).
 *
 * ⚠ The same signatures as `devices/choices.ts` (the choices' translations, in flight on its own
 * branch): when it lands, these two re-export its functions and every face here reads its
 * choices in the producer's language with no other change. Until then the English choice, which
 * is the fallback that file gives too.
 */

import type { TFunction } from 'i18next';

import type { PanelParam } from '../../../bindings/PanelParam';

/** What these helpers read of a control. */
export type ChoiceParam = Pick<PanelParam, 'choices'>;

/** ⛔ Choice `index` of `param`; an index past the end is the empty string. */
export function choiceLabel(_t: TFunction, param: ChoiceParam, index: number): string {
  return param.choices[index] ?? '';
}

/** ⛔ The options a selector draws: each choice's INDEX as its value, its label as its label. */
export function choiceOptions(
  t: TFunction,
  param: ChoiceParam,
): { readonly value: string; readonly label: string }[] {
  return param.choices.map((_, index) => ({
    value: String(index),
    label: choiceLabel(t, param, index),
  }));
}

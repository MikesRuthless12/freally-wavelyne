/**
 * ⛔⛔ **What a device's choices are called, in the producer's own language** — charter rule 6,
 * all 18 locales: every stock device's modes, styles, types and shapes read in English in every
 * language until this file.
 *
 * ▶ The key comes from the BACKEND (`ParamSpec::choice_key`, carried as
 * `PanelParam.choiceKeys`), never slugged here, for the reason the control labels' is: a renamed
 * choice produces a key the locale gate reports as missing rather than a panel that quietly
 * reverts to English. One key per meaning, shared across the roster — `Off` is one string for
 * every device — and a word with two meanings (`Peak`, the detector, and `Peak`, the EQ band's
 * shape) has two keys.
 *
 * ⚠ **The English choice is the fallback and it is the right one**: a choice whose translation
 * has not been written yet reads in English, which a producer can still use, where the key would
 * put `controlChoices.lowShelf` in the middle of a panel.
 *
 * ⛔ **Every control that SHOWS a choice draws it through here**: the panel's dropdowns and
 * switches (`DevicePanel`), a knob over a selector (`ParamKnob`) and every device face. The
 * value stays the choice's INDEX; only what is drawn is translated.
 */

import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';

/** What these helpers read of a control: its English choices and their keys, in order. */
export type ChoiceParam = Pick<PanelParam, 'choices' | 'choiceKeys'>;

/**
 * ⛔ **Choice `index` of `param`, in the producer's language** — `controlChoices.<key>`, falling
 * back to the English choice. ⚠ An index past the end is the empty string, never `undefined`
 * drawn as text.
 */
export function choiceLabel(t: TFunction, param: ChoiceParam, index: number): string {
  const english = param.choices[index] ?? '';
  const key = param.choiceKeys[index];
  if (key === undefined || key === '') return english;
  return t(`controlChoices.${key}`, { defaultValue: english });
}

/** Every choice of `param`, in order, in the producer's language. */
export function choiceLabels(t: TFunction, param: ChoiceParam): string[] {
  return param.choices.map((_, index) => choiceLabel(t, param, index));
}

/**
 * ⛔ **The options a selector draws** — a `Selector`, a kit `Dropdown` or a `Segmented`: each
 * choice's INDEX as its value (what `onParam` sends), its translation as its label.
 */
export function choiceOptions(
  t: TFunction,
  param: ChoiceParam,
): { readonly value: string; readonly label: string }[] {
  return param.choices.map((_, index) => ({
    value: String(index),
    label: choiceLabel(t, param, index),
  }));
}

/** {@link choiceLabels}, as a hook: every choice of `param`, translated. */
export function useChoiceLabels(param: ChoiceParam): string[] {
  const { t } = useTranslation();
  return choiceLabels(t, param);
}

/**
 * {@link choiceLabel}, as a hook: the choice `param` stands at (its value, rounded), or choice
 * `index` when one is named.
 */
export function useChoiceLabel(
  param: ChoiceParam & Pick<PanelParam, 'value'>,
  index: number = Math.round(param.value),
): string {
  const { t } = useTranslation();
  return choiceLabel(t, param, index);
}

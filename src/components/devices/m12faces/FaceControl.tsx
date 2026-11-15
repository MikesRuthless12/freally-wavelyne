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

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; more a dropdown. */
const SEGMENTS = 5;
const SHORT = 9;

/** What a face may ask of one control. */
export interface ControlLook {
  /** The knob's size, px (the fleet knob's own size by default). */
  readonly size?: number;
  /** The icon toggle's glyph, for an on/off control. */
  readonly glyph?: GlyphName;
  /** A dropdown even for a short list (a list whose order reads as a scale). */
  readonly dropdown?: boolean;
}

/** One control's word, in the producer's language. */
function useControlLabel(param: PanelParam): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** Whether a control is an on/off switch (its two choices start with `Off`). */
function isSwitch(param: PanelParam): boolean {
  return param.choices.length === 2 && param.choices[0] === 'Off';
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
  const label = useControlLabel(param);
  const { t } = useTranslation();
  if (isSwitch(param)) {
    const on = param.value >= 0.5;
    return (
      <span className="wavelyne-flag-switch" data-on={on ? 'true' : 'false'}>
        <IconToggle
          glyph={look.glyph ?? 'confirm'}
          label={label}
          testId={testId}
          on={on}
          size="sm"
          onChange={(next) => onParam(index, next ? 1 : 0)}
        />
        <span className="wavelyne-flag-switch-word" aria-hidden="true">
          {label}
        </span>
      </span>
    );
  }
  if (param.choices.length > 0) {
    const options = choiceOptions(t, param);
    const value = String(Math.round(param.value));
    if (
      look.dropdown !== true &&
      param.choices.length <= SEGMENTS &&
      options.every((option) => option.label.length <= SHORT)
    ) {
      return (
        <Segmented
          label={label}
          showLabel
          tip={label}
          testId={testId}
          value={value}
          options={options}
          onChange={(next) => onParam(index, Number(next))}
        />
      );
    }
    return (
      <Dropdown
        label={label}
        testId={testId}
        value={value}
        options={options}
        onChange={(next) => onParam(index, Number(next))}
      />
    );
  }
  return (
    <ParamKnob
      param={param}
      label={label}
      size={look.size}
      onChange={(value) => onParam(index, value)}
      testId={testId}
    />
  );
}

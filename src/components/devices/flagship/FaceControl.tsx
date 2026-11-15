/**
 * ⛔⛔ **ONE DEVICE CONTROL, DRAWN AS WHAT IT IS** — TASK-654: the kind of control THE LAYOUT
 * PASS's rule 2 names for each kind of choice (`design-system/freally-wavelyne/MASTER.md`):
 *
 * - a continuous control is **the fleet knob** (`ParamKnob`; THE NEW KNOBS), larger where it is
 *   one of the face's main controls;
 * - on and off is an **icon toggle** under its engraved name (the toggles' four looks, the kit's);
 * - one of two to five short choices is a **segmented switch**; more, or long ones, a
 *   **dropdown**;
 * - a number a producer types (a seed, a controller number) is the kit's **number field**;
 * - and anything a face draws itself (a hardware key, a picture) is the face's own (`custom`).
 *
 * ⛔ Every change goes through the one door the panel's knobs use (`onParam`, the control's own
 * units). ⚠ Generic: any face that draws its own controls can use it.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';

import {
  MAIN_KNOB,
  isSegmented,
  isSwitch,
  useControlLabel,
  type ControlOptions,
  type Found,
} from './controls';

/** The step a typed number moves by: whole for a stepped control, else its readout's decimals. */
function stepOf(param: PanelParam): number {
  return param.taper === 'stepped' || param.decimals <= 0 ? 1 : 10 ** -param.decimals;
}

export function FaceControl({
  found,
  onParam,
  main = false,
  options,
  testId,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  /** One of the face's main controls: drawn larger. */
  readonly main?: boolean;
  readonly options?: ControlOptions | undefined;
  readonly testId: string;
}) {
  const { param, index } = found;
  const label = useControlLabel(param);
  const { t } = useTranslation();
  const custom = options?.custom?.[param.id];
  if (custom !== undefined) return <>{custom(found)}</>;

  if (isSwitch(param)) {
    return (
      <span className="wavelyne-kit-field wavelyne-fp-switch">
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {label}
        </span>
        <IconToggle
          glyph={options?.glyphs?.[param.id] ?? 'confirm'}
          label={label}
          testId={testId}
          on={param.value >= 0.5}
          onChange={(on) => onParam(index, on ? 1 : 0)}
        />
      </span>
    );
  }

  if (options?.typed?.has(param.id) === true) {
    return (
      <NumberField
        label={label}
        value={param.value}
        min={param.min}
        max={param.max}
        step={stepOf(param)}
        unit={param.unit === '' ? undefined : param.unit}
        width="6em"
        testId={testId}
        onCommit={(value) => onParam(index, value)}
      />
    );
  }

  if (param.choices.length > 0) {
    const choices = choiceOptions(t, param);
    const value = String(Math.round(param.value));
    if (isSegmented(param)) {
      return (
        <Segmented
          label={label}
          showLabel
          tip={label}
          testId={testId}
          value={value}
          options={choices}
          onChange={(next) => onParam(index, Number(next))}
        />
      );
    }
    return (
      <Dropdown
        label={label}
        testId={testId}
        value={value}
        options={choices}
        onChange={(next) => onParam(index, Number(next))}
      />
    );
  }

  return (
    <ParamKnob
      param={param}
      label={label}
      testId={testId}
      onChange={(value) => onParam(index, value)}
      {...(main ? { size: MAIN_KNOB } : {})}
    />
  );
}

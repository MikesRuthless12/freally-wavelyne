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

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Segmented } from '../../kit/Segmented';
import { ParamKnob } from '../ParamKnob';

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
/** The knob's cap, px: a main control, and the face's detail (the knob's own size). */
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
    const choices = param.choices.map((choice, at) => ({ value: String(at), label: choice }));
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

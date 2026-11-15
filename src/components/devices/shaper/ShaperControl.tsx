/**
 * ⛔ **ONE OF WAVELYNE SHAPER'S CONTROLS, DRAWN AS WHAT IT IS** — TASK-654, by THE LAYOUT PASS's
 * rules (`design-system/freally-wavelyne/MASTER.md` § 3, rule 2): on and off is an icon toggle
 * (its name engraved beside it), two to five short choices a segmented switch, more a dropdown, and
 * every continuous control the fleet knob (`ParamKnob`). ⚠ Each turns the device through the one
 * door the panel's knobs use (`onParam`).
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { ParamKnob } from '../ParamKnob';
import { ShaperIcon } from './icons';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; more is a dropdown. */
const SEGMENTS = 5;
const SHORT = 10;

/** A control's name in the producer's language — its own English as the fallback. */
export function useControlLabel(): (param: PanelParam) => string {
  const { t } = useTranslation();
  return (param) => t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

export function ShaperControl({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const label = useControlLabel()(param);
  const testId = `shaper-param-${param.id}`;
  if (param.choices.length === 2 && param.choices[0] === 'Off') {
    return (
      <span className="wavelyne-kit-field wavelyne-shaper-switch">
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {label}
        </span>
        <IconToggle
          icon={<ShaperIcon name="power" size={16} />}
          size="sm"
          label={label}
          testId={testId}
          on={param.value >= 1}
          onChange={(on) => {
            onParam(index, on ? 1 : 0);
          }}
        />
      </span>
    );
  }
  if (param.choices.length > 0) {
    const options = param.choices.map((choice, at) => ({ value: String(at), label: choice }));
    const value = String(Math.round(param.value));
    if (
      param.choices.length <= SEGMENTS &&
      param.choices.every((choice) => choice.length <= SHORT)
    ) {
      return (
        <Segmented
          label={label}
          showLabel
          tip={label}
          testId={testId}
          value={value}
          options={options}
          onChange={(next) => {
            onParam(index, Number(next));
          }}
        />
      );
    }
    return (
      <Dropdown
        label={label}
        testId={testId}
        value={value}
        options={options}
        onChange={(next) => {
          onParam(index, Number(next));
        }}
      />
    );
  }
  return (
    <ParamKnob
      param={param}
      label={label}
      onChange={(value) => {
        onParam(index, value);
      }}
      testId={testId}
    />
  );
}

/** ⛔ The device's controls by id: each control's place in the panel, and its value. */
export function useControls(
  params: readonly PanelParam[],
  onParam: (index: number, value: number) => void,
) {
  return useMemo(() => {
    const byId = new Map(params.map((param, index) => [param.id, { param, index }]));
    const value = (id: string, fallback = 0) => byId.get(id)?.param.value ?? fallback;
    const indexOf = (id: string) => byId.get(id)?.index;
    const set = (id: string, next: number) => {
      const found = byId.get(id);
      if (found !== undefined) onParam(found.index, next);
    };
    const control = (id: string) => {
      const found = byId.get(id);
      return found === undefined ? null : (
        <ShaperControl key={id} param={found.param} index={found.index} onParam={onParam} />
      );
    };
    return { byId, value, indexOf, set, control };
  }, [params, onParam]);
}

/**
 * ⛔ **ONE OF WAVELYNE SHAPER'S CONTROLS, DRAWN AS WHAT IT IS** — TASK-654, by THE LAYOUT PASS's
 * rules (`design-system/freally-wavelyne/MASTER.md` § 3, rule 2): on and off is an icon toggle
 * (its name engraved beside it), two to five short choices a segmented switch, more a dropdown, and
 * every continuous control the fleet knob (`ParamKnob`). ⚠ Each turns the device through the one
 * door the panel's knobs use (`onParam`).
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';
import { ShaperIcon } from './icons';

/** ⚠ A choice of this many or fewer, each this short, is a segmented switch; more is a dropdown. */
const SEGMENTS = 5;
const SHORT = 10;

export function ShaperControl({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const label = t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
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
    // ⛔ Each choice in the producer's language (`choices.ts`), its INDEX still the value.
    const options = choiceOptions(t, param);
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
  // ⛔ Every knob named where it is seen, its value under it (the knob's own readout): the name
  // above, in the flow, so no text ever lies over the knob or over other text.
  return (
    <span className="wavelyne-shaper-knob">
      <span className="wavelyne-kit-eng wavelyne-shaper-knob-name" aria-hidden="true">
        {label}
      </span>
      <ParamKnob
        param={param}
        label={label}
        onChange={(value) => {
          onParam(index, value);
        }}
        testId={testId}
      />
    </span>
  );
}

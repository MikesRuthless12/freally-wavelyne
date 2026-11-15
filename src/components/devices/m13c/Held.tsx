/**
 * ⛔⛔ **A VALUE THE DEVICE HOLDS IN ITS OWN DATA, DRAWN AS A CONTROL** — TASK-654's seams: a
 * Stutter lane's mixer and a step's lock, a Pitch Delay corner's value and a shape's depth. Each
 * arrives as a panel control (`PanelParam`, its readout the DSP's own formatter's) and is drawn as
 * every control of the face is ([[Control]]'s rule 2: a knob under its name, a segmented switch, a
 * dropdown).
 *
 * ⛔ **A knob writes when it comes to rest — one undo step per turn, never one per move** (the
 * drum grid's rule, `useResting`), and shows its own value while it turns; a switch or a choice
 * writes at once. ⚠ Every write is a value, never "the other one".
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { useResting } from '../../editors/drumgrid/resting';
import { Dropdown } from '../../kit/Dropdown';
import { Segmented } from '../../kit/Segmented';
import { ParamKnob } from '../ParamKnob';
import { choiceLabel, choiceOptions } from '../choices';
import { travelFromValue } from '../taper';

import { DETAIL_KNOB, kindOf, useControlLabel } from './controls';

/** ⛔ How long a knob rests before its turn is written, ms — the drum grid's. */
export const REST_MS = 250;

/**
 * ⚠ **What a knob says while it turns**, until the device's own formatter answers with the written
 * value: its choice, or its figure at the control's own decimals and unit.
 */
function turningText(
  param: PanelParam,
  value: number,
  t: Parameters<typeof choiceLabel>[0],
): string {
  if (param.choices.length > 0) return choiceLabel(t, param, Math.round(value));
  const figure = value.toFixed(param.decimals).replace('-', '−');
  return param.unit === '' ? figure : `${figure} ${param.unit}`;
}

/** ⛔ **One held value, drawn as what it is.** Its test id is `testId` (a segment adds `-<n>`). */
export function HeldControl({
  param,
  testId,
  label,
  onWrite,
}: {
  readonly param: PanelParam;
  readonly testId: string;
  /** What it is called, when not the control's own name. */
  readonly label?: string | undefined;
  /** ⛔ Writes the value — resolved once the device's answer is drawn. */
  readonly onWrite: (value: number) => Promise<void>;
}) {
  const { t } = useTranslation();
  const own = useControlLabel(param);
  const name = label ?? own;
  const resting = useResting(REST_MS);
  /** The value a turning knob is at, until its write is drawn. */
  const [turning, setTurning] = useState<number | null>(null);
  const kind = kindOf(param);

  if (kind === 'knob') {
    const text = turning === null ? null : turningText(param, turning, t);
    const shown: PanelParam =
      turning === null || text === null
        ? param
        : {
            ...param,
            value: turning,
            travel: travelFromValue(param, turning),
            readout: text,
            readoutFine: text,
          };
    return (
      <span className="wavelyne-m13c-control" data-kind="knob">
        <span className="wavelyne-kit-eng wavelyne-m13c-name" aria-hidden="true">
          {name}
        </span>
        <ParamKnob
          param={shown}
          label={name}
          testId={testId}
          size={DETAIL_KNOB}
          onChange={(value) => {
            setTurning(value);
            resting.rest(testId, () => {
              void onWrite(value).finally(() => setTurning((now) => (now === value ? null : now)));
            });
          }}
        />
      </span>
    );
  }
  const options = choiceOptions(t, param);
  const value = String(Math.round(param.value));
  const choose = (next: string) => void onWrite(Number(next));
  return kind === 'dropdown' ? (
    <Dropdown label={name} testId={testId} value={value} options={options} onChange={choose} />
  ) : (
    <Segmented
      label={name}
      showLabel
      tip={name}
      testId={testId}
      value={value}
      options={options}
      onChange={choose}
    />
  );
}

/**
 * ⛔⛔ **ONE CONTROL OF WAVELYNE ECHO REVERB, DRAWN AS WHAT IT IS** — TASK-654: the fleet knob,
 * an icon toggle under its engraved name, a segmented switch or a dropdown (`kindOf`, THE LAYOUT
 * PASS's rule 2). ⛔ Every change goes through the one door the panel's knobs use (`onParam`, in
 * the control's own units). Its test id is the panel's: `param-<id>`.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { choiceOptions } from '../choices';
import { ParamKnob } from '../ParamKnob';

import { MAIN_KNOB, choiceOf, isOn, kindOf, type Found } from './controls';

/** ⚠ A switch's glyph, from the app's own family: what it does, where the family says it. */
const GLYPHS: Readonly<Record<string, GlyphName>> = {
  freeze: 'pause',
  input_mute: 'silence',
  mono_input: 'collapse',
  dotted: 'stretch',
};

/** A control's name in the producer's language — the panel's own (`controlLabels`). */
function useControlLabel(param: PanelParam): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

export function Control({
  found,
  onParam,
  main = false,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  /** One of the face's main controls: drawn larger. */
  readonly main?: boolean;
}) {
  const { t } = useTranslation();
  const { param, index } = found;
  const label = useControlLabel(param);
  const testId = `param-${param.id}`;
  const kind = kindOf(param);
  if (kind === 'toggle') {
    return (
      <span className="wavelyne-kit-field wavelyne-echoreverb-switch">
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {label}
        </span>
        <IconToggle
          glyph={GLYPHS[param.id] ?? 'confirm'}
          label={label}
          testId={testId}
          on={isOn(param)}
          onChange={(on) => onParam(index, on ? 1 : 0)}
        />
      </span>
    );
  }
  if (kind === 'knob') {
    // ⛔ Named and read at a glance (owner, 2026-11-14): its name engraved above the cap, its
    // value under it, never one over the other or over the cap.
    return (
      <span className="wavelyne-kit-field wavelyne-echoreverb-knob" data-main={main}>
        <span className="wavelyne-kit-eng wavelyne-echoreverb-knob-name" aria-hidden="true">
          {label}
        </span>
        <ParamKnob
          param={param}
          label={label}
          testId={testId}
          onChange={(value) => onParam(index, value)}
          {...(main ? { size: MAIN_KNOB } : {})}
        />
      </span>
    );
  }
  // ⛔ Each choice in the producer's language (`choices.ts`), its INDEX still the value.
  const choices = choiceOptions(t, param);
  const value = String(choiceOf(param));
  const choose = (next: string) => onParam(index, Number(next));
  return kind === 'segmented' ? (
    <Segmented
      label={label}
      showLabel
      tip={label}
      testId={testId}
      value={value}
      options={choices}
      onChange={choose}
    />
  ) : (
    <Dropdown label={label} testId={testId} value={value} options={choices} onChange={choose} />
  );
}

/** ⛔ **Each of `ids` that the device has**, drawn in order. ⚠ An id it lacks draws nothing. */
export function Controls({
  ids,
  found,
  onParam,
  main = false,
}: {
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly main?: boolean;
}) {
  return (
    <>
      {ids.map((id) => {
        const control = found.get(id);
        return control === undefined ? null : (
          <Control key={id} found={control} onParam={onParam} main={main} />
        );
      })}
    </>
  );
}

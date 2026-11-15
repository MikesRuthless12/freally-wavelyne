/**
 * ⛔⛔ **ONE CONTROL OF PITCH DELAY, LO-FI OR STUTTER, DRAWN AS WHAT IT IS** — TASK-654 (THE
 * LAYOUT PASS's rule 2): the fleet knob under its engraved name, an icon toggle under its name
 * for on and off, a segmented switch for two to five short choices, a dropdown for more.
 *
 * ⛔ Every change goes through the one door the panel's knobs use (`onParam`, in the control's
 * own units), and its readout is the backend's. Its test id is `<type>-param-<id>`.
 */

import { useTranslation } from 'react-i18next';

import type { GlyphName } from '../../glyphs/geometry';
import { Dropdown } from '../../kit/Dropdown';
import { IconToggle } from '../../kit/IconButton';
import { Segmented } from '../../kit/Segmented';
import { ParamKnob } from '../ParamKnob';

import { choiceOptions } from '../choices';
import {
  DETAIL_KNOB,
  MAIN_KNOB,
  choiceOf,
  isOn,
  kindOf,
  useControlLabel,
  type Found,
} from './controls';

export function Control({
  found,
  onParam,
  prefix,
  main = false,
  glyph,
  bare = false,
}: {
  readonly found: Found;
  readonly onParam: (index: number, value: number) => void;
  /** The device's type id, for the test id. */
  readonly prefix: string;
  /** One of the face's main controls: drawn larger. */
  readonly main?: boolean;
  /** A toggle's glyph, from the app's own family. */
  readonly glyph?: GlyphName | undefined;
  /** ⚠ A toggle whose group already says its name (a Lo-Fi module's switch): no second caption. */
  readonly bare?: boolean;
}) {
  const { t } = useTranslation();
  const { param, index } = found;
  const label = useControlLabel(param);
  const testId = `${prefix}-param-${param.id}`;
  const kind = kindOf(param);
  if (kind === 'toggle') {
    return (
      <span className="wavelyne-m13c-control" data-kind="toggle">
        {bare ? null : (
          <span className="wavelyne-kit-eng wavelyne-m13c-name" aria-hidden="true">
            {label}
          </span>
        )}
        <IconToggle
          glyph={glyph ?? 'confirm'}
          label={label}
          testId={testId}
          on={isOn(param)}
          onChange={(on) => onParam(index, on ? 1 : 0)}
        />
      </span>
    );
  }
  if (kind === 'knob') {
    return (
      <span className="wavelyne-m13c-control" data-kind="knob" data-main={main}>
        <span className="wavelyne-kit-eng wavelyne-m13c-name" aria-hidden="true">
          {label}
        </span>
        <ParamKnob
          param={param}
          label={label}
          testId={testId}
          onChange={(value) => onParam(index, value)}
          size={main ? MAIN_KNOB : DETAIL_KNOB}
        />
      </span>
    );
  }
  const options = choiceOptions(t, param);
  const value = String(choiceOf(param));
  const choose = (next: string) => onParam(index, Number(next));
  return kind === 'segmented' ? (
    <Segmented
      label={label}
      showLabel
      tip={label}
      testId={testId}
      value={value}
      options={options}
      onChange={choose}
    />
  ) : (
    <Dropdown label={label} testId={testId} value={value} options={options} onChange={choose} />
  );
}

/** ⛔ **Each of `ids` the device has**, drawn in order. ⚠ An id it lacks draws nothing. */
export function Controls({
  ids,
  found,
  onParam,
  prefix,
  main = false,
  glyphs,
  bare = false,
}: {
  readonly ids: readonly string[];
  readonly found: ReadonlyMap<string, Found>;
  readonly onParam: (index: number, value: number) => void;
  readonly prefix: string;
  readonly main?: boolean;
  /** Each toggle's glyph, by id. */
  readonly glyphs?: Readonly<Record<string, GlyphName>> | undefined;
  /** Toggles without their caption — see [[Control]]. */
  readonly bare?: boolean;
}) {
  return (
    <>
      {ids.map((id) => {
        const control = found.get(id);
        return control === undefined ? null : (
          <Control
            key={id}
            found={control}
            onParam={onParam}
            prefix={prefix}
            main={main}
            glyph={glyphs?.[id]}
            bare={bare}
          />
        );
      })}
    </>
  );
}

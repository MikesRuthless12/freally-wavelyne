/**
 * ⛔ **One device parameter, as a knob** — the panel, the card and the sound
 * rack above the keyboard all draw one, and they must draw the SAME one.
 *
 * ▶ It was the same fourteen lines three times — `DevicePanel`, `DeviceCard`,
 * `MacroRow` — each carrying its own copy of the rule that a knob's value is
 * TRAVEL. Three copies are three places for one to start formatting, stepping
 * or detenting differently from the other two, and the producer sees them side
 * by side.
 */

import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../bindings/PanelParam';
import { Knob } from '../controls/Knob';

import { choiceLabel } from './choices';
import { useIdle } from './idle';
import { travelFromValue, valueFromTravel } from './taper';

export interface ParamKnobProps {
  readonly param: PanelParam;
  /** Moves the parameter, in its OWN units — the taper has already been undone. */
  readonly onChange: (value: number) => void;
  readonly testId: string;
  /**
   * ⚠ What the knob is called when it is not the control's own name. Left out,
   * it is the control's label in the producer's language; see below. (The sound
   * rack used this for `Room` over `macro_reverb` until 2026-10-10, when its four
   * became the mixer strip's own effects.)
   */
  readonly label?: string;
  /**
   * ⚠ The cap's size in pixels — a face's main control drawn larger than its detail (TASK-635).
   * Left out, the knob's own size.
   */
  readonly size?: number | undefined;
}

export function ParamKnob({ param, onChange, testId, label, size }: ParamKnobProps) {
  const { t } = useTranslation();
  // ⛔⛔ **Drawn disabled, saying why, while its device says it does nothing** (`useIdle`) —
  // here rather than in each caller, so the panel, a rack card and a face all honour it.
  const idle = useIdle(param);
  return (
    <Knob
      // ⚠ **`param.name` is the fallback, and the right one.** A control whose
      // translation has not been written yet reads in English, which a producer
      // can still use; rendering the key would put `controlLabels.…` in the
      // middle of a panel.
      label={label ?? t(`controlLabels.${param.labelKey}`, { defaultValue: param.name })}
      // ⛔⛔ **IN TRAVEL.** A knob's value is 0..1 and the taper turns it back
      // into the parameter's own units. ⚠ Any other way would be a second
      // opinion about what a knob's position means, and the two would part
      // company the first time a logarithmic control appeared.
      value={param.travel}
      min={0}
      max={1}
      defaultValue={travelFromValue(param, param.default)}
      // ⚠ A hundredth of the travel per arrow press, so a keyboard user can
      // cross a control in a hundred presses rather than in two thousand.
      step={0.01}
      // ⛔ The readouts the BACKEND made, not ones this file could make. Both
      // come from one formatter, so the fine one cannot contradict the coarse —
      // and the panel, the card and the rack cannot format one number three ways.
      // ⚠ A knob over a selector reads its choice in the producer's language (`choices.ts`), as
      // words that keep the page's direction rather than a figure isolated left to right.
      words={param.choices.length > 0}
      format={(_value, fine) =>
        param.choices.length > 0
          ? choiceLabel(t, param, Math.round(param.value))
          : fine
            ? param.readoutFine
            : param.readout
      }
      // ⛔ § 3.3's detent, decided by the backend — see `PanelParam::detent`.
      // ⚠ In TRAVEL, because that is what this knob's value is.
      detent={param.detent === null ? undefined : travelFromValue(param, param.detent)}
      // ⛔⛔ **A TYPED NUMBER IS IN THE PARAMETER'S UNITS** — CRB6. ▶ The typed
      // editor committed what was typed straight into the travel, so `6` into a
      // −24…+12 dB gain was the top of the range. The taper that turns the knob
      // into the readout turns the typed number back into the knob.
      typed={{
        toTyped: (travel) => valueFromTravel(param, travel),
        fromTyped: (value) => travelFromValue(param, value),
      }}
      onChange={(travel) => onChange(valueFromTravel(param, travel))}
      {...(size === undefined ? {} : { size })}
      testId={testId}
      {...(size === undefined ? {} : { size })}
      disabled={idle !== undefined}
      hint={idle}
    />
  );
}

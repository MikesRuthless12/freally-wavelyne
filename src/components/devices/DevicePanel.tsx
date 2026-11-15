/**
 * ⛔ **Every stock device's panel, drawn from its own description.**
 *
 * ▶ **One panel component, fifteen devices, and seventy-five when the rest are
 * written.** A hand-drawn panel per device is seventy-five places for the
 * control feel to drift, seventy-five chances to forget the readout, and
 * seventy-five panels to re-check when § 3.3 changes. The `DeviceSpec` already
 * says what every control is, what it means and how its travel maps — so the
 * panel is a function of it.
 *
 * ⚠ **This is the GRAMMAR, not the last word.** § 3.4 gives the display
 * two-thirds of the panel where a device has an analyser, a curve or a GR
 * trace; that is AM-A3's work and it will be a *layout* a device opts into
 * rather than a second panel component. What is here is the part every device
 * has: its controls, in panel order, on one grid.
 *
 * ## ⛔ Where each number comes from, and why not from here
 *
 * `min`, `max`, `default`, the taper, the decimals and **the readout itself**
 * all arrive from the backend, computed by the same `ParamSpec` the DSP clamps
 * with. § 5 gate 8: *"the readout equals the DSP value, asserted per control
 * across the full range including both clamps."* A panel that formatted its own
 * numbers would be a second answer to a question that already has one.
 */

import { useTranslation } from 'react-i18next';

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { PanelParam } from '../../bindings/PanelParam';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

import { choiceOptions } from './choices';
import { DeviceFace } from './DeviceFace';
import { bandsOf } from './bands';
import { DeviceRecipe, type DeviceRecipeProps } from './DeviceRecipe';
import { DeviceShell } from './DeviceShell';
import { useIdle } from './idle';
import { EnvelopeEditor, type EnvelopeEditorProps } from './envelopes/EnvelopeEditor';
import { OWN_CONTROLS, OWN_PICTURE } from './ownControls';
import { ParamKnob } from './ParamKnob';
import { SuggestionKey, type SuggestionKeyProps } from './Suggestion';

export interface DevicePanelProps {
  readonly panel: DevicePanelView;
  readonly enabled: boolean;
  readonly onBypass: (enabled: boolean) => void;
  /** Moves one control. ⚠ The index is into the device's own panel order. */
  readonly onParam: (index: number, value: number) => void;
  /**
   * ⛔ **Copy recipe / Paste recipe** — TASK-084. ⚠ Optional, because a panel
   * drawn in a test or a story has nothing to paste into and a header button
   * that did nothing would be worse than no button.
   */
  readonly recipe?: DeviceRecipeProps;
  /**
   * ⛔⛔ **Draws one side of one of an instrument's envelopes by hand** —
   * TASK-378, stage 2: `device_draw_envelope`. ⚠ Optional, for the recipe's
   * reason: without it the envelope editor is not drawn, because a curve that
   * could be dragged and kept nothing would be worse than no curve.
   */
  readonly onDraw?: EnvelopeEditorProps['onDraw'];
  /**
   * ⛔⛔ **A suggestion for this card** — TASK-420: measured from what arrives
   * at it, applied as one undo step. ⚠ Optional: only an effect of Wavelyne's
   * own is measured, so an instrument's or a note device's panel has none.
   */
  readonly suggest?: Pick<SuggestionKeyProps, 'measure' | 'apply'> | undefined;
}

/**
 * ⛔ **What a control is called, in the producer's own language.**
 *
 * ▶ The key comes from the BACKEND (`ParamSpec::label_key`), not from slugging
 * `param.name` here — so a renamed control produces a key the locale gate
 * reports as missing rather than a panel that quietly reverts to English.
 *
 * ⚠ **`param.name` is the fallback and it is the right one.** A control whose
 * translation has not been written yet reads in English, which a producer can
 * still use; rendering the key would put `controlLabels.lowMidRatioUp` in the middle
 * of a panel.
 */
function useLabel(param: PanelParam): string {
  const { t } = useTranslation();
  return t(`controlLabels.${param.labelKey}`, { defaultValue: param.name });
}

/** One control, drawn as whatever kind of control it is. */
function Control({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const { t } = useTranslation();
  const label = useLabel(param);
  // ⛔ Disabled with its reason while its device says it does nothing — see `useIdle`.
  const idle = useIdle(param);
  const disabled = idle !== undefined;
  // ⚠ A two-state selector is a switch and gets a switch, not a two-item list.
  // A producer flips a bypass; they do not choose from a menu of two.
  if (param.choices.length === 2 && param.choices[0] === 'Off') {
    return (
      <Toggle
        label={label}
        checked={param.value >= 1}
        onChange={(on) => onParam(index, on ? 1 : 0)}
        disabled={disabled}
        {...(idle === undefined ? {} : { hint: idle })}
        testId={`param-${param.id}`}
      />
    );
  }

  if (param.choices.length > 0) {
    return (
      <Selector
        label={label}
        value={String(Math.round(param.value))}
        // ⛔ Each choice in the producer's language (`choices.ts`), its INDEX still the value.
        options={choiceOptions(t, param)}
        onChange={(next) => onParam(index, Number(next))}
        disabled={disabled}
        hint={idle}
        testId={`param-${param.id}`}
      />
    );
  }

  return (
    // ⚠ The knob reads its own idle state (`ParamKnob`), as it does on a rack card.
    <ParamKnob
      param={param}
      label={label}
      onChange={(value) => onParam(index, value)}
      testId={`param-${param.id}`}
    />
  );
}

/**
 * ⛔⛔ **One cell of the generic grid: no words over a control, every knob
 * named** (the owner, 2026-11-14, two screenshots: *"there is text over
 * controls and other text for this app"*).
 *
 * ▶ A dropdown's name and its box stood side by side in one 4.5 rem column,
 * wider than the cell, centred, so they spilled over the next cells and out
 * past the panel's edge. A choice now takes two columns with its name stacked
 * above its control (`devices.css`). ▶ And the knobs carried no name at all:
 * the cell showed the readout and then the unit again. A knob's cell names it
 * under its readout; the readout already carries the unit (§ 3.4: units are
 * never translated, and still shown). The name is `aria-hidden` because the
 * knob's own `aria-label` already says it to a screen reader.
 */
function GridCell({
  param,
  index,
  onParam,
}: {
  readonly param: PanelParam;
  readonly index: number;
  readonly onParam: (index: number, value: number) => void;
}) {
  const label = useLabel(param);
  const choice = param.choices.length > 0;
  return (
    <div
      className="wavelyne-device-cell"
      data-wide={choice ? 'true' : undefined}
      // ⛔ Dimmed while its device says it does nothing (`useIdle`): the why is its hint.
      data-idle={param.idleKey === undefined ? undefined : 'true'}
    >
      <Control param={param} index={index} onParam={onParam} />
      {!choice && (
        <span className="wavelyne-device-knob-name" aria-hidden="true">
          {label}
        </span>
      )}
    </div>
  );
}

export function DevicePanel({
  panel,
  enabled,
  onBypass,
  onParam,
  recipe,
  onDraw,
  suggest,
}: DevicePanelProps) {
  const { t } = useTranslation();
  return (
    <DeviceShell
      name={panel.name}
      whatItIs={panel.whatItIs}
      enabled={enabled}
      onBypass={onBypass}
      latencySamples={panel.latencySamples}
      latencyMs={panel.latencyMs}
      testId={`device-panel-${panel.typeId}`}
      /* ⛔ **The width the DEVICE declared** — TASK-101. An analyser and a
         note effect are not the same size, and the panel is the one place that
         can honour that without seventy-five components. */
      width={panel.face.width}
    >
      {/* ⛔ **The display goes ABOVE the controls**, which is § 3.4's layout:
          where a device has a curve, the picture is the thing a producer looks
          at and the knobs are what they reach for afterwards. ⚠ A device with
          no curve draws nothing at all rather than an empty box — see
          `DeviceCurve`. ⛔ TASK-635: a device whose own face draws its picture
          (`OWN_PICTURE`) is not drawn twice. */}
      {OWN_PICTURE.has(panel.typeId) ? null : (
        <DeviceFace
          face={panel.face}
          name={panel.name}
          curve={panel.curve}
          reductionDb={panel.reductionDb}
          correlation={panel.correlation}
          transfer={panel.transfer}
          bands={bandsOf(panel.params)}
          onParam={onParam}
          envelopes={panel.envelopes}
          /* ⛔⛔ TASK-414: **drawn live while this panel is open** — the engine
           copies this device's sound for as long as the face is mounted, and
           not a block longer. */
          device={panel.id}
          levels={panel.levels}
          params={panel.params}
        />
      )}
      {/* ⛔⛔ **The envelopes to draw by hand, under their traces** — TASK-378,
          stage 2. ⚠ The face above is the runtime's run of them; this is
          where they are changed. */}
      {panel.envelopes !== undefined && onDraw !== undefined && (
        <EnvelopeEditor
          name={panel.name}
          traces={panel.envelopes}
          params={panel.params}
          onParam={onParam}
          onDraw={onDraw}
        />
      )}
      {/* ⛔⛔ TASK-420: **the card's suggestion**, under its live picture — the
          picture shows the sound, the suggestion says what to do about it. Each
          move reads in the device's own words and readouts. */}
      {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): the panel's tools — *Suggest* and
          *Recipe* — are small icons on ONE row, what each opens under them
          (\`devices.css\`: each tool's parts join the row). */}
      {(suggest !== undefined || recipe !== undefined) && (
        <div className="wavelyne-device-tools">
          {suggest !== undefined && (
            <SuggestionKey
              {...suggest}
              describe={(change) => ({
                label: t(`controlLabels.${change.labelKey}`, { defaultValue: change.name }),
                from: change.fromText,
                to: change.toText,
              })}
              testId={`device-suggest-${panel.typeId}`}
            />
          )}
          {/* ⛔ **Above the controls and below the picture**, because a recipe is
              about the whole device rather than any one knob. */}
          {recipe !== undefined && <DeviceRecipe {...recipe} leavesOut={panel.recipeLeavesOut} />}
        </div>
      )}
      {panel.params.length === 0 ? (
        <p className="wavelyne-region-empty">{t('devices.noControls')}</p>
      ) : OWN_CONTROLS.has(panel.typeId) ? null : (
        <div className="wavelyne-device-grid">
          {panel.params.map((param, index) => (
            <GridCell key={param.id} param={param} index={index} onParam={onParam} />
          ))}
        </div>
      )}
    </DeviceShell>
  );
}

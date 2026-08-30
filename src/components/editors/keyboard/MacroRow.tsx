/**
 * ⛔⛔ **THE MACRO ROW** — four knobs above the virtual keyboard.
 *
 * Owner instruction, 2026-08-29: *"it needs to be above the virtual piano, so
 * that you can change the space, bite, and motion separately as well as the
 * pitch modulation"*, and — after Scorch's own words were ruled out by
 * `build-audio-midi-prompts.md` § 1's *"no name shipped by another product"* —
 * *"just call them 'Reverb / Delay / Drive'"*.
 *
 * ## ⛔ It is a VIEW over the instrument's own controls
 *
 * The four knobs are not a fifth piece of state. They are
 * `registry::MACRO_PARAMS` — the last four controls of whichever instrument the
 * armed track carries — so they persist in the `.ronin` file, travel in a chain
 * preset, and appear in a pasteable recipe string with no new machinery at all.
 *
 * ▶ **And what each one MEANS is the instrument's business.** Owner's design:
 * *"driving the mod matrix for wavetable sounds and vibrato_depth for modelled
 * ones — so a violin gets more violin vibrato and a synth gets more LFO."*
 * `Crucible` adds to the patch it loaded rather than overwriting it, which is
 * why a preset still sounds as its author left it until a knob moves.
 *
 * ## ⚠ An instrument with nothing to drive shows nothing
 *
 * ⛔ A macro with nothing behind it is the control-less feature this project
 * has found five of, so the row draws only the macros the loaded instrument
 * actually declares — and draws **nothing at all** when the track has no
 * instrument, rather than four knobs that go nowhere.
 */

import { useTranslation } from 'react-i18next';

import { Knob } from '../../controls/Knob';
import { travelFromValue, valueFromTravel } from '../../devices/taper';

import type { PanelParam } from '../../../bindings/PanelParam';

/** ⛔ The ids of the row, in the order the registry declares them. */
const MACRO_IDS = ['macro_reverb', 'macro_delay', 'macro_drive', 'macro_pitch'] as const;

export interface MacroRowProps {
  /**
   * The armed instrument's panel controls, or an empty list when the track has
   * no instrument.
   *
   * ⚠ **The whole panel, not a pre-filtered four.** Filtering here keeps the
   * "which of these is a macro" decision in one place; a caller that filtered
   * would be a second place that could pick differently.
   */
  readonly params: readonly PanelParam[];
  /** Moves one, by its index in the instrument's own parameter list. */
  readonly onChange: (index: number, value: number) => void;
}

export function MacroRow({ params, onChange }: MacroRowProps) {
  const { t } = useTranslation();

  // ⚠ Indexed against the FULL list, because that index is what the backend
  // takes — `device_set_param` addresses a control by its position.
  const macros = params
    .map((param, index) => ({ param, index }))
    .filter((entry) => (MACRO_IDS as readonly string[]).includes(entry.param.id));

  if (macros.length === 0) return null;

  return (
    <div data-fluid-row className="ronin-macro-row" data-testid="macro-row">
      {macros.map(({ param, index }) => (
        <Knob
          key={param.id}
          // ⛔ The translated label, from the catalogs — not the DSP's English.
          label={t(`controlLabels.${param.labelKey}`, { defaultValue: param.name })}
          // ⛔⛔ **IN TRAVEL, exactly as `DevicePanel` does it.** A knob's value
          // here is 0..1 and the taper turns it back into the parameter's own
          // units. ⚠ Doing it any other way would be a second opinion about
          // what a knob's position means, and the two would disagree the first
          // time a logarithmic control appeared in the row.
          value={param.travel}
          min={0}
          max={1}
          defaultValue={travelFromValue(param, param.default)}
          step={0.01}
          testId={`macro-${param.id}`}
          // ⛔ The readouts the BACKEND made, so the row and the device card
          // cannot format the same number differently.
          format={(_value, fine) => (fine ? param.readoutFine : param.readout)}
          detent={param.detent === null ? undefined : travelFromValue(param, param.detent)}
          onChange={(travel) => {
            onChange(index, valueFromTravel(param, travel));
          }}
        />
      ))}
    </div>
  );
}

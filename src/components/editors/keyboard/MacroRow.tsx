/**
 * ⛔⛔ **THE SOUND RACK** — six knobs above the virtual keyboard.
 *
 * ▶ Owner instruction, 2026-09-01: *"i want the same 'Drive', 'Reverb' pitch
 * modulation type of knobs above the virtual keyboard that 'Freally MIDI
 * Master' has inside of 'Freally Wavelyne's Piano roll as well"*. That rack is the
 * plugin's `partFx`, and TASK-195 § 4 is this.
 *
 * ## ⛔ The words are the plugin's, not the DSP's
 *
 * `reverb` reads **Room**, `drive` reads **Heat**, `delay` reads **Echo**,
 * beside **Gain**, **Pan** and **Pitch Mod**. ⚠ *"A DAW that calls it 'Drive'
 * while the plugin calls it 'Heat' is two names for one control."* — so the
 * vocabulary was ported with the knobs, out of the plugin's own catalogues in
 * all eighteen languages.
 *
 * ⛔ **And it is a SEPARATE key group from `controlLabels`.** Renaming
 * `controlLabels.reverb` to "Room" would rename the Reverb control on every one
 * of the twenty-eight effects too, which is not what was asked for and would be
 * wrong on a reverb device. The rack is a *view* with its own vocabulary, which
 * is exactly what `partFx.*` is in the plugin.
 *
 * ## ⛔ Visible only where the pitch can be modulated
 *
 * Owner, 2026-09-02: *"the sound-knob rack above the keyboard only needs to be
 * visible when there are instruments that are being used that can be pitch
 * modulated, and at no other time"*.
 *
 * ⚠ **This SUPERSEDES TASK-195 § 4's `noPitchMod` wording**, which asked for the
 * knob to say *"This instrument is struck — it has no sustained…"* in place of
 * sitting inert. The later instruction is that the rack is not drawn at all on a
 * struck instrument, and the roadmap entry records the change. ▶ The browser's
 * pill is where a producer now learns which instruments have it, and both read
 * the same `has_pitch_mod`, so they cannot disagree.
 *
 * ## ⛔ Nothing here is a fifth piece of state
 *
 * Four of the six are `registry::MACRO_PARAMS` — the last four controls of
 * whichever instrument the armed track carries — so they persist in the
 * `.wavelyne` file, travel in a chain preset and appear in a pasteable recipe
 * string with no new machinery.
 *
 * ⛔ **And Gain and Pan are the TRACK's**, not a second pair. The plugin's rack
 * carries them because a generator there has no mixer strip; Wavelyne has one, and
 * a second gain beside it would be two controls doing one job — which this
 * codebase's own rule says will eventually disagree. So these two move the strip
 * through `mixer_set_gain` / `mixer_set_pan`, and the mixer and the rack show
 * one value.
 */

import { useTranslation } from 'react-i18next';

import { setGain, setPan, useMixer } from '../../../state/mixer';
import { Knob } from '../../controls/Knob';
import { ParamKnob } from '../../devices/ParamKnob';
import { PAN_TYPED, formatPan } from '../../mixer/pan';

import type { ArmedPanel } from '../../../bindings/ArmedPanel';

/**
 * ⛔ The four that come from the instrument, in the order the registry declares
 * them, each with the word the plugin uses for it.
 */
const MACROS = [
  { id: 'macro_reverb', word: 'reverb' },
  { id: 'macro_delay', word: 'delay' },
  { id: 'macro_drive', word: 'drive' },
  { id: 'macro_pitch', word: 'pitchMod' },
] as const;

/**
 * ⛔ **How far the Gain knob travels**, in decibels.
 *
 * ⚠ **The mixer strip's own range, not a new one.** A rack that could push a
 * track to +12 dB while the fader stopped at +6 would be two controls with two
 * ceilings on one value — see `state/mixer.ts`, which owns this number for the
 * fader.
 */
const GAIN_MIN_DB = -60;
const GAIN_MAX_DB = 6;

export interface MacroRowProps {
  /**
   * The armed instrument, or `null` when the track has none.
   *
   * ⚠ **The whole panel, not a pre-filtered four.** Filtering here keeps the
   * "which of these is a macro" decision in one place; a caller that filtered
   * would be a second place that could pick differently.
   */
  readonly armed: ArmedPanel | null;
  /** Moves one of the instrument's own controls, by its index in its list. */
  readonly onChange: (index: number, value: number) => void;
}

export function MacroRow({ armed, onChange }: MacroRowProps) {
  const { t } = useTranslation();

  // ⛔⛔ **GAIN AND PAN, READ FROM THE STRIP ITSELF** — IB4. ▶ They drew from
  // `armed.gainDb` / `armed.pan`, a snapshot read when the track was selected
  // and never again — so the fader, or these very knobs, moved the strip and
  // the rack stayed where it was. ⚠ The header calls these a VIEW over the
  // mixer strip; this is what makes that true. Above the gate, because a hook
  // may not follow an early return.
  const strip = useMixer((store) =>
    armed === null ? undefined : store.strips.find((each) => each.trackId === armed.track),
  );

  // ⛔⛔ **THE GATE.** Not drawn at all on an instrument whose pitch cannot be
  // modulated — the owner's instruction above. `pitchMod` is answered by
  // `secretarium::has_pitch_mod`, the same function the browser's pill narrows
  // on.
  if (armed === null || !armed.pitchMod) return null;

  // ⚠ Indexed against the FULL list, because that index is what the backend
  // takes — `device_set_param` addresses a control by its position.
  const macros = MACROS.flatMap(({ id, word }) => {
    const index = armed.panel.params.findIndex((param) => param.id === id);
    if (index === -1) return [];
    const param = armed.panel.params[index];
    if (param === undefined) return [];
    return [{ param, index, word }];
  });

  return (
    <div
      data-fluid-row
      className="wavelyne-macro-row"
      data-testid="macro-row"
      role="group"
      aria-label={t('editor.sound.label')}
    >
      {macros.map(({ param, index, word }) => (
        // ⛔⛔ **The same knob `DevicePanel` and the device card draw** — in
        // travel, with the backend's readouts; see `ParamKnob`.
        <ParamKnob
          key={param.id}
          param={param}
          // ⛔ **The plugin's word, not the DSP's name.** See the header.
          label={t(`editor.sound.${word}`)}
          testId={`macro-${param.id}`}
          onChange={(value) => {
            onChange(index, value);
          }}
        />
      ))}

      {/* ⛔ **Gain and Pan, from the mixer strip.** See the header for why these
          are a view over the track rather than two more device parameters. */}
      <Knob
        label={t('editor.sound.gain')}
        // ⚠ The snapshot only until the mixer has answered — see IB4 above.
        value={strip?.gainDb ?? armed.gainDb}
        min={GAIN_MIN_DB}
        max={GAIN_MAX_DB}
        defaultValue={0}
        step={0.1}
        testId="macro-gain"
        // ⚠ Formatted here rather than by the backend, because this control is
        // not a `ParamSpec` — it is the strip's own decibel value, and the strip
        // shows it the same way.
        format={(value) => `${value >= 0 ? '+' : ''}${value.toFixed(1)} dB`}
        detent={0}
        onChange={(value) => {
          void setGain(armed.track, value);
        }}
      />
      <Knob
        label={t('editor.sound.pan')}
        value={strip?.pan ?? armed.pan}
        min={-1}
        max={1}
        defaultValue={0}
        step={0.01}
        testId="macro-pan"
        // ⚠ `C` at centre, then `L`/`R` with the percentage — the reading every
        // DAW uses, and ONE formatter with the mixer strip's, so the two cannot
        // read one pan two ways.
        format={formatPan}
        // ⛔ **CRB6: typed in the same percentage.** `50` is R50, not the far
        // right — see `PAN_TYPED`.
        typed={PAN_TYPED}
        detent={0}
        onChange={(value) => {
          void setPan(armed.track, value);
        }}
      />
    </div>
  );
}

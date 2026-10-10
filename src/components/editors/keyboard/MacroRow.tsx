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
 * ## ⛔⛔ All six are the TRACK'S STRIP — one control, two views
 *
 * ▶ Owner, 2026-10-10: *"do i really need all these knobs here on the mixer
 * panels for each different track? don't i have this below my piano rolls"*.
 * Room, Echo, Heat and Pitch Mod were the instrument's four macro parameters
 * (`registry::MACRO_PARAMS`), while the mixer strip carried a Room, an Echo, a
 * Heat and a Pitch Mod of its own (`strip.rs`) — two reverbs under one name on
 * every instrument track. ⛔ Now the rack's four ARE the strip's: the same value
 * the mixer's knob grid draws, moved through the same `setStripFx`, saved,
 * undone, heard by every peer and automatable as the strip's. ⚠ The strip's
 * Pitch Mod is `wavelyne_synth::pitch_fx::PitchFx` itself and its effects run
 * in the family's order, so a part's sound keeps its shape. The instrument's own
 * macros are still its parameters, on its device face.
 *
 * ⛔ **And Gain and Pan are the TRACK's**, not a second pair. The plugin's rack
 * carries them because a generator there has no mixer strip; Wavelyne has one, and
 * a second gain beside it would be two controls doing one job — which this
 * codebase's own rule says will eventually disagree. So these two move the strip
 * through `mixer_set_gain` / `mixer_set_pan`, and the mixer and the rack show
 * one value.
 */

import { useTranslation } from 'react-i18next';

import { setGain, setPan, setStripFx, useMixer } from '../../../state/mixer';
import { Knob } from '../../controls/Knob';
import { PAN_TYPED, formatPan } from '../../mixer/pan';
import { STRIP_FX } from '../../mixer/stripFx';

import type { ArmedPanel } from '../../../bindings/ArmedPanel';

/**
 * ⛔ The strip's four effects the rack draws, in the plugin's order (reverb,
 * delay, drive, pitch), each with the word the plugin uses for it. Ranges,
 * steps and readings are the strip's own table (`mixer/stripFx.ts`).
 */
const RACK = (
  [
    { field: 'room', word: 'reverb' },
    { field: 'echo', word: 'delay' },
    { field: 'heat', word: 'drive' },
    { field: 'pitchMod', word: 'pitchMod' },
  ] as const
).flatMap(({ field, word }) => {
  const knob = STRIP_FX.find((each) => each.field === field);
  return knob === undefined ? [] : [{ knob, word }];
});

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
}

export function MacroRow({ armed }: MacroRowProps) {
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

  return (
    <div
      data-fluid-row
      className="wavelyne-macro-row"
      data-testid="macro-row"
      role="group"
      aria-label={t('editor.sound.label')}
    >
      {RACK.map(({ knob, word }) => (
        // ⛔⛔ **The strip's own effect**, the same value the mixer's knob grid
        // draws — see the header. Zero is the stage switched out.
        <Knob
          key={knob.field}
          // ⛔ **The plugin's word, not the DSP's name.** See the header.
          label={t(`editor.sound.${word}`)}
          value={strip?.fx?.[knob.field] ?? 0}
          min={knob.min}
          max={knob.max}
          defaultValue={0}
          step={knob.step}
          format={knob.format}
          testId={`macro-${knob.field}`}
          onChange={(value) => {
            void setStripFx(armed.track, knob.field, value);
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

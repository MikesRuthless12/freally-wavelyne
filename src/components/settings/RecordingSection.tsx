/**
 * Settings → Recording — the count-in.
 *
 * ⛔ **Off is the default, and that is the point** — owner's requirement,
 * 2026-08-26: *"it shouldn't have a count in delay unless you have it on in the
 * Settings modal."* Record means record, on the press. A count-in is a thing a
 * producer asks for, not a thing that happens to them.
 *
 * ⚠ **Seconds and bars are the same mechanism.** The choice here is a mode and
 * an amount, and it reaches the engine as exactly that — see
 * `wavelyne_audio::transport::CountIn`. Two mechanisms would be two answers to
 * "how long is the count-in".
 *
 * ⛔ **And it is not resolved here, or anywhere on this side.** Until Phase 5
 * the seam turned the choice into one number of subticks the moment this panel
 * was touched, against whatever project was open and wherever the playhead was
 * — so choosing *3 seconds* and then opening a 60 BPM project gave a count-in
 * of a second and a half, and a *1 bar* count-in in a 7/8 section was still a
 * 4/4 bar. `Transport::record` resolves it, which is the only moment both the
 * tempo and the position are known.
 *
 * ⚠ **Per machine, like every other preference.** A count-in belongs to how
 * somebody works, not to the project — a session opened on somebody else's
 * machine must not silently start counting them in.
 */

import { useTranslation } from 'react-i18next';

import { formatChord, useChords } from '../../lib/shortcuts';
import { RETRO_KEY, applyRetroTriggers, refusalOf, useRetro } from '../../retro/state';
import { COUNT_IN_CHOICES, countInFor } from '../../state/countIn';
import { usePreferences } from '../../state/preferences';
import { setCountIn } from '../../state/transport';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

export function RecordingSection() {
  const { t } = useTranslation();
  const chosen = usePreferences((state) => state.countIn);
  const update = usePreferences((state) => state.update);
  // ⛔⛔ TASK-483: Retro Record's global hotkey and tray — OPT-IN, OFF BY DEFAULT (owner,
  // 2026-11-04). The key and a MIDI foot-switch always work inside the window.
  const hotkey = useRetro((state) => state.status?.settings.globalHotkey ?? false);
  const tray = useRetro((state) => state.status?.settings.tray ?? false);
  const known = useRetro((state) => state.status !== null);
  const problem = useRetro((state) => state.status?.triggerProblem ?? null);
  // ⚠ Its chord as remapped, redrawn when Settings → Shortcuts changes it.
  const chord = useChords()[RETRO_KEY];

  return (
    <div className="wavelyne-settings-group">
      {/* ⛔ SB9: the product's `Selector`. A bare `<select>` here rendered as
          the platform's unstyled default beside every other picker. */}
      <Selector
        label={t('recording.countIn')}
        description={t('recording.countInDescription')}
        value={chosen}
        options={COUNT_IN_CHOICES.map((choice) => ({
          value: choice.id,
          label: t(`countIn.${choice.id}`),
        }))}
        onChange={(id) => {
          update({ countIn: id });
          // ⛔ **Pushed to the engine on every change.** The stored choice
          // reaches it at startup from `main.tsx`; this is the other half, so
          // the engine never counts in by something the picker does not say.
          const choice = countInFor(id);
          void setCountIn(choice.mode, choice.amount);
        }}
        testId="count-in"
      />
      <Toggle
        label={t('retro.settingsHotkey')}
        description={t('retro.settingsHotkeyDescription', {
          chord: formatChord(chord),
        })}
        checked={hotkey}
        disabled={!known}
        testId="retro-global-hotkey"
        onChange={(next) => void applyRetroTriggers(next, tray)}
      />
      <Toggle
        label={t('retro.settingsTray')}
        description={t('retro.settingsTrayDescription')}
        checked={tray}
        disabled={!known}
        testId="retro-tray"
        onChange={(next) => void applyRetroTriggers(hotkey, next)}
      />
      {problem !== null && (
        <p className="wavelyne-settings-problem" role="status" data-testid="retro-trigger-problem">
          {refusalOf(problem)}
        </p>
      )}
    </div>
  );
}

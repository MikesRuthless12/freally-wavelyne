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
import { DEFAULTS, usePreferences } from '../../state/preferences';
import { stageSetting, useDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { setCountIn } from '../../state/transport';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';

/**
 * The count-in, staged: Apply writes the document and pushes it to the engine.
 * ⛔ **Both, in one write.** The stored choice reaches the engine at startup from `main.tsx`; this
 * is the other half, so the engine never counts in by something the picker does not say.
 */
function stageCountIn(id: string): void {
  stageSetting('recording', 'pref.countIn', id, {
    live: usePreferences.getState().countIn,
    commit: async () => {
      usePreferences.getState().update({ countIn: id });
      const choice = countInFor(id);
      await setCountIn(choice.mode, choice.amount);
    },
  });
}

/** Retro Record's global hotkey and tray, staged: Apply hands them to the engine together. */
function stageTriggers(next: { readonly hotkey: boolean; readonly tray: boolean }): void {
  const settings = useRetro.getState().status?.settings;
  stageSetting('recording', 'retro.triggers', next, {
    live: { hotkey: settings?.globalHotkey ?? false, tray: settings?.tray ?? false },
    commit: () => applyRetroTriggers(next.hotkey, next.tray),
  });
}

export function RecordingSection() {
  const { t } = useTranslation();
  // ⛔ Staged, written by Apply or OK (the owner, 2026-11-17): the document and the engine both.
  const chosen = useDraft(
    'pref.countIn',
    usePreferences((state) => state.countIn),
  );
  // ⛔⛔ TASK-483: Retro Record's global hotkey and tray — OPT-IN, OFF BY DEFAULT (owner,
  // 2026-11-04). The key and a MIDI foot-switch always work inside the window.
  const triggers = useDraft('retro.triggers', {
    hotkey: useRetro((state) => state.status?.settings.globalHotkey ?? false),
    tray: useRetro((state) => state.status?.settings.tray ?? false),
  });
  const { hotkey, tray } = triggers;
  // ⚠ Retro Record's two are opt-in, off by default (TASK-483).
  useRestoreDefaults('recording', [], () => {
    stageCountIn(DEFAULTS.countIn);
    stageTriggers({ hotkey: false, tray: false });
  });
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
        onChange={stageCountIn}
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
        onChange={(next) => {
          stageTriggers({ hotkey: next, tray });
        }}
      />
      <Toggle
        label={t('retro.settingsTray')}
        description={t('retro.settingsTrayDescription')}
        checked={tray}
        disabled={!known}
        testId="retro-tray"
        onChange={(next) => {
          stageTriggers({ hotkey, tray: next });
        }}
      />
      {problem !== null && (
        <p className="wavelyne-settings-problem" role="status" data-testid="retro-trigger-problem">
          {refusalOf(problem)}
        </p>
      )}
    </div>
  );
}

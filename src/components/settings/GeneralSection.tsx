/**
 * Settings → General — what a producer sets for the whole application, then
 * § F-28's notice.
 *
 * ⛔⛔ **Never just a notice** (owner, 2026-10-10: *"the 'General' tab on the
 * 'Settings' modal doesn't have anything inside of it again"*). With no crash
 * on record this tab drew two grey lines and nothing to set. It now carries the
 * application-wide switches — whether the splash plays and the interface
 * sounds — as Freally MIDI Master's General does since the same complaint on
 * 2026-10-06. Appearance keeps what the window looks like; neither switch is in
 * both places (`general.test.tsx`).
 *
 * ⛔ **It names the most recent crash and offers a button that opens the
 * folder.** The report is on disk whether or not anybody looks; this is how
 * somebody who does not know that finds out.
 *
 * ⛔ **Dismissal is recorded against that specific crash, not globally.** A
 * notice that never comes back is a notice that never tells anybody about the
 * *next* one — which is the failure that makes the whole feature pointless.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { CrashReport } from '../../bindings/CrashReport';
import { callBackend, hasBackend } from '../../lib/backend';
import { usePreferences } from '../../state/preferences';
import { usePreferenceDraft, useRestoreDefaults } from '../../state/settingsDraft';

import { Toggle } from '../controls/Toggle';
import { IconButton } from '../kit/IconButton';

export function GeneralSection() {
  const { t } = useTranslation();
  const [reports, setReports] = useState<CrashReport[] | null>(null);
  const dismissed = usePreferences((state) => state.dismissedCrash);
  const update = usePreferences((state) => state.update);
  // ⛔ Staged, written by Apply or OK (the owner, 2026-11-17: Settings saves nothing until then).
  const [skipSplash, setSkipSplash] = usePreferenceDraft('general', 'skipSplash');
  const [interfaceSounds, setInterfaceSounds] = usePreferenceDraft('general', 'interfaceSounds');
  useRestoreDefaults('general', ['skipSplash', 'interfaceSounds']);

  useEffect(() => {
    let cancelled = false;
    void callBackend<CrashReport[]>('crash_list').then((list) => {
      if (!cancelled) setReports(list ?? []);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const latest = reports?.[0];
  const showNotice = latest !== undefined && latest.name !== dismissed;

  return (
    <div className="wavelyne-settings-group">
      {/* ⚠ **Always available, and deliberately not disabled on a first run.**
          Owner decision: the splash is mandatory until it has played through
          once, and that is enforced in Rust where the record lives — turning it
          on during the very first launch simply takes effect from the next one.
          A control greyed out for reasons the user cannot see is worse than one
          whose description says when it applies. */}
      <Toggle
        label={t('settings.skipSplash')}
        description={t('settings.skipSplashDescription')}
        checked={skipSplash}
        testId="settings-skip-splash"
        onChange={setSkipSplash}
      />

      {/* ⛔⛔ **THE INTERFACE SOUNDS' ON/OFF** — owner, 2026-10-06: *"ensure that
          in the Settings modal you have a toggle for On & Off to turn the sounds
          off for the animations"*. ⚠ It switches the sounds of the moves — a
          dialog, a panel, a pop-out — and nothing else: the metronome and the
          preview are not interface sounds. The engine reads the same key out of
          the stored document (`wavelyne_app::uisfx`), so the switch is honoured
          even by a window that never asks. */}
      <Toggle
        label={t('settings.interfaceSounds')}
        description={t('settings.interfaceSoundsDescription')}
        checked={interfaceSounds}
        testId="settings-sounds-interface"
        onChange={setInterfaceSounds}
      />

      {/* ⛔ The claim the whole feature rests on, said where the reports are —
          in words that hold whether there is a report or not. (`report.privacy`
          is the report dialog's: it says "the report below", and here there
          was nothing below it.) */}
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <span className="wavelyne-field-label">{t('settings.crashReports')}</span>
          <span className="wavelyne-field-description" data-testid="general-privacy">
            {t('settings.crashPrivacy')}
          </span>
        </span>
      </div>

      {!hasBackend() && (
        // ⚠ A real state: in a browser there is no crashes folder to read.
        // Rendering nothing here would read as "no crashes have happened".
        <p className="wavelyne-field-description" data-testid="general-no-backend">
          {t('settings.noBackend')}
        </p>
      )}

      {hasBackend() && reports !== null && reports.length === 0 && (
        <p className="wavelyne-field-description" data-testid="general-no-crashes">
          {t('report.none')}
        </p>
      )}

      {showNotice && (
        <div className="wavelyne-crash-notice" role="status" data-testid="crash-notice">
          <p className="wavelyne-field-label">
            {t(latest.kind === 'panic' ? 'report.lastPanic' : 'report.lastPage')}
          </p>
          <p className="wavelyne-field-description" data-testid="crash-notice-name">
            {latest.name}
          </p>
          {/* ⛔ THE LAYOUT PASS (TASK-437I): the folder a small icon, its name its
              tooltip; *Dismiss* a worded text button. No long key. */}
          <div className="wavelyne-crash-actions">
            <IconButton
              glyph="folder"
              label={t('report.openFolder')}
              testId="crash-open-folder"
              onClick={() => {
                // ⛔ The operating system's own file manager. Wavelyne opens no
                // connection and reads nothing it was not asked to.
                void callBackend('crash_open_folder');
              }}
            />
            <button
              type="button"
              className="wavelyne-textbutton"
              data-testid="crash-dismiss"
              onClick={() => {
                // ⛔ Against **this** crash, by name. A global "do not show
                // again" is the version of this that hides the next one too.
                update({ dismissedCrash: latest.name });
              }}
            >
              {t('report.dismissNotice')}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

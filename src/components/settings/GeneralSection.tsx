/**
 * Settings → General — § F-28's notice.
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

export function GeneralSection() {
  const { t } = useTranslation();
  const [reports, setReports] = useState<CrashReport[] | null>(null);
  const dismissed = usePreferences((state) => state.dismissedCrash);
  const update = usePreferences((state) => state.update);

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
          <div className="wavelyne-crash-actions">
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="crash-open-folder"
              onClick={() => {
                // ⛔ The operating system's own file manager. Wavelyne opens no
                // connection and reads nothing it was not asked to.
                void callBackend('crash_open_folder');
              }}
            >
              {t('report.openFolder')}
            </button>
            <button
              type="button"
              className="wavelyne-shortcut-chord"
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

      {/* ⛔ The claim the whole feature rests on, said where the reports are. */}
      <p className="wavelyne-field-description" data-testid="general-privacy">
        {t('report.privacy')}
      </p>
    </div>
  );
}

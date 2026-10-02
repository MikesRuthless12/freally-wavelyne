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
 *
 * ⛔⛔ **"REPORT THIS"** (owner, 2026-10-01). ▶ A closing application is no
 * place to open a browser, so in a build with a report key the panic hook also
 * kept the crash's facts (`report::keep_crashes`), and this notice offers
 * **Report** beside the folder — once the agreement is accepted. Report asks
 * Rust to open the signed report page; reported is dismissed, and dismissed
 * forgets the kept crash too. ⚠ Only beside a **panic**: a panel that stopped
 * drawing was offered in its own dialog when it happened, and a kept crash
 * named beside it would be a different failure under its sentence.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { CrashReport } from '../../bindings/CrashReport';
import { callBackend, hasBackend } from '../../lib/backend';
import { keptCrash, reportKeptCrash } from '../../lib/report';
import { useEulaAccepted } from '../../state/eula';
import { usePreferences } from '../../state/preferences';

export function GeneralSection() {
  const { t, i18n } = useTranslation();
  const [reports, setReports] = useState<CrashReport[] | null>(null);
  const dismissed = usePreferences((state) => state.dismissedCrash);
  const update = usePreferences((state) => state.update);
  const accepted = useEulaAccepted();
  // ⛔ Whether the crash this notice names can also be REPORTED — asked once,
  // with the list, and only after the agreement.
  const [reportable, setReportable] = useState(false);
  const [unavailable, setUnavailable] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void callBackend<CrashReport[]>('crash_list').then((list) => {
      if (!cancelled) setReports(list ?? []);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!accepted) return;
    let cancelled = false;
    void keptCrash().then((kept) => {
      if (!cancelled) setReportable(kept !== null);
    });
    return () => {
      cancelled = true;
    };
  }, [accepted]);

  const latest = reports?.[0];
  const showNotice = latest !== undefined && latest.name !== dismissed;
  const offered = showNotice && reportable && latest.kind === 'panic';

  const dismiss = (name: string, reported: boolean) => {
    // ⛔ Against **this** crash, by name. A global "do not show again" is the
    // version of this that hides the next one too.
    update({ dismissedCrash: name });
    // ⚠ **Dismissing forgets the kept crash too**, or a crash the producer
    // waved away would come back as a Report button beside the next one. A
    // reported one Rust has already forgotten.
    if (offered) {
      setReportable(false);
      if (!reported) reportKeptCrash(false, '').catch(() => undefined);
    }
  };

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
            {offered && (
              <button
                type="button"
                className="wavelyne-shortcut-chord"
                data-testid="crash-report"
                onClick={() => {
                  // ⛔ Reported is dismissed: Rust forgets the kept crash once
                  // its page opened. A page that could not open keeps both, to
                  // try again.
                  reportKeptCrash(true, i18n.language).then(
                    () => {
                      setUnavailable(false);
                      dismiss(latest.name, true);
                    },
                    () => {
                      setUnavailable(true);
                    },
                  );
                }}
              >
                {t('report.button')}
              </button>
            )}
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="crash-dismiss"
              onClick={() => {
                dismiss(latest.name, false);
              }}
            >
              {t('report.dismissNotice')}
            </button>
          </div>
          {unavailable && (
            <p className="wavelyne-field-description" data-testid="report-unavailable">
              {t('report.unavailable')}
            </p>
          )}
        </div>
      )}

      {/* ⛔ The claim the whole feature rests on, said where the reports are. */}
      <p className="wavelyne-field-description" data-testid="general-privacy">
        {t('report.privacy')}
      </p>
    </div>
  );
}

/**
 * The report dialog — § F-28.
 *
 * ⛔ **The entire report is shown before anything happens to it.** Not a
 * summary, not "details ▸", not a checkbox that says *send diagnostics*. A user
 * who cannot read what they are about to hand over cannot consent to handing it
 * over, and that is the whole difference between this and telemetry.
 *
 * Three things they can do with it, and **all three are theirs**:
 * *Copy to clipboard*, *Save a copy*, and **Report** — owner, 2026-10-01.
 *
 * ⛔⛔ **REPORT REPLACED THE PRE-FILLED GITHUB ISSUE.** ▶ That button pasted the
 * whole text into a URL for a public issue tracker, at an organisation that no
 * longer exists, and cut it at a URL budget. ⚠ **Report** is the signed bug
 * report every Freally app shares: Rust kept this throw as a fault
 * (`crash_write_page`) and the page holds only its id; pressing Report asks
 * Rust to open the product's report page in the producer's browser, where the
 * facts are shown read-only and only they press Send. ⛔ **Wavelyne itself
 * never makes the request** — which is what keeps the
 * no-HTTP-client-outside-`wavelyne-link` gate honest and the charter's third
 * rule true.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { openReport } from '../../lib/report';
import { useCopyText } from '../controls/useCopyText';
import { useModalKeys } from '../motion/useModal';

/**
 * Which titlebar, if any, the scrim has to stop short of.
 *
 * ⛔ CRB17: `'app'` is the main window's bar, `'panel'` a detached panel's. A
 * scrim with `inset: 0` covers ✕ exactly as surely as unmounting it does.
 */
export type BelowTitlebar = 'app' | 'panel';

export function ReportDialog({
  report,
  reportId = null,
  onDismiss,
  belowTitlebar,
}: {
  /**
   * The composed, **redacted** report from Rust — or `null` while it is still
   * being written, and on a build with no Rust behind it at all.
   *
   * ⛔ The dialog never receives the raw error. Everything it can show, copy or
   * download is this one string, which is byte-for-byte the file on disk — so
   * "shown to you in full" is literally true and the privacy line above it is
   * checkable.
   */
  report: string | null;
  /**
   * ⛔ **The throw's report id** — Rust kept it as a fault it can sign, in a
   * build that can report, once the agreement is accepted. `null` offers no
   * Report button: a build without a key, a browser, or no answer yet.
   */
  reportId?: number | null | undefined;
  onDismiss: () => void;
  /** ⛔ Leave this window's titlebar uncovered — see `BelowTitlebar`. */
  belowTitlebar?: BelowTitlebar | undefined;
}) {
  const { t, i18n } = useTranslation();
  // ⚠ The whole contract, not just `Esc`. This dialog appears **after a render
  // has already failed**, so it is the least likely surface to have been tabbed
  // through by hand — and the most costly one to be unable to leave.
  const keys = useModalKeys<HTMLDivElement>(true, onDismiss);
  const { copied, copy: copyText } = useCopyText();
  const [unavailable, setUnavailable] = useState(false);

  const copy = () => {
    if (report === null) return;
    copyText(report);
  };

  const save = () => {
    if (report === null) return;
    // ⚠ A download rather than a native save dialog: the report is already on
    // disk in the crashes folder, and this is the convenience copy. In the app
    // the folder button is the real path.
    const blob = new Blob([report], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `freally-wavelyne-report.txt`;
    link.click();
    URL.revokeObjectURL(url);
  };

  const send = (id: number) => {
    // ⛔ Only the id crosses. Rust signs what it kept for it and asks the
    // operating system to open the page; nothing here builds an address.
    openReport(id, i18n.language).then(
      () => {
        setUnavailable(false);
      },
      () => {
        setUnavailable(true);
      },
    );
  };

  return (
    <div
      className="wavelyne-modal-scrim"
      data-testid="report-scrim"
      data-below-titlebar={belowTitlebar}
    >
      <div
        ref={keys.ref}
        role="alertdialog"
        aria-modal="true"
        aria-label={t('report.title')}
        data-testid="report"
        className="wavelyne-modal"
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('report.title')}</h2>
          <span className="wavelyne-region-fill" aria-hidden="true" />
        </header>

        <div className="wavelyne-settings-panel">
          {/* ⚠ The honest description. "Crash" is the wrong word for something
              that left the transport running. */}
          <p className="wavelyne-field-description" data-testid="report-explanation">
            {t('report.explanation')}
          </p>
          <p className="wavelyne-field-description" data-testid="report-privacy">
            {t('report.privacy')}
          </p>

          {/* ⛔ The whole thing, before anything happens to it — and the same
              bytes that are on disk, because there is only one report. */}
          <pre className="wavelyne-eula-pre" data-testid="report-text">
            {report ?? t('report.preparing')}
          </pre>

          {unavailable && (
            <p
              className="wavelyne-field-description"
              role="alert"
              data-testid="report-unavailable"
            >
              {t('report.unavailable')}
            </p>
          )}
        </div>

        <footer className="wavelyne-eula-actions" data-fluid-row>
          <span className="wavelyne-field-description" data-testid="report-copied">
            {copied ? t('report.copied') : ''}
          </span>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          {/* ⛔ **No way to copy what has not been redacted.** Without a report
              back from Rust there is no redactor, and a *Copy* button over the
              raw error is exactly the leak this dialog promises not to be. The
              dismiss button below stays, so the user is never stuck. */}
          {report !== null && (
            <>
              <button
                type="button"
                className="wavelyne-eula-decline"
                data-testid="report-copy"
                onClick={copy}
              >
                {t('report.copy')}
              </button>
              <button
                type="button"
                className="wavelyne-eula-decline"
                data-testid="report-save"
                onClick={save}
              >
                {t('report.save')}
              </button>
            </>
          )}
          {/* ⛔ Only once Rust kept this throw as a report it can sign — never in
              a build without a report key, and never before the agreement. */}
          {reportId !== null && reportId !== undefined && (
            <button
              type="button"
              className="wavelyne-eula-decline"
              data-testid="crash-report"
              onClick={() => {
                send(reportId);
              }}
            >
              {t('report.button')}
            </button>
          )}
          <button
            type="button"
            className="wavelyne-eula-agree"
            data-testid="report-dismiss"
            onClick={onDismiss}
          >
            {t('report.dismiss')}
          </button>
        </footer>
      </div>
    </div>
  );
}

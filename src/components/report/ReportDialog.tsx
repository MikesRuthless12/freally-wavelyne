/**
 * The report dialog — § F-28.
 *
 * ⛔ **The entire report is shown before anything happens to it.** Not a
 * summary, not "details ▸", not a checkbox that says *send diagnostics*. A user
 * who cannot read what they are about to hand over cannot consent to handing it
 * over, and that is the whole difference between this and telemetry.
 *
 * Three things they can do with it, and **all three are theirs**:
 * *Copy to clipboard*, *Save a copy*, and *Open a pre-filled GitHub issue in
 * your browser*.
 *
 * ⛔ **That last one hands the text to the browser through a URL. Wavelyne itself
 * never makes the request** — which is exactly what keeps the
 * no-HTTP-client-outside-`wavelyne-link` gate honest and the charter's third rule
 * true.
 */

import { useTranslation } from 'react-i18next';

import { callBackend, hasBackend } from '../../lib/backend';
import { useCopyText } from '../controls/useCopyText';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { HardButton } from '../hardware/HardButton';

/**
 * Where a pre-filled issue goes. ⚠ The repository, and nothing else.
 *
 * ⛔ **It was the WRONG OWNER until 2026-09-11**, and that is worth recording
 * rather than quietly fixing: the repository moved to the `FreallyProducts`
 * organisation and this URL did not move with it. Every producer who pressed
 * *Open a pre-filled GitHub issue* got a 404 — a bug report that was written,
 * formatted, and thrown away at the last step, by the one path the whole crash
 * reporter exists to reach. ⚠ `Cargo.toml`'s `repository` field and the clap
 * host's `HostInfo` had the same stale owner; all three are corrected together.
 */
const ISSUES_URL = 'https://github.com/FreallyProducts/freally-wavelyne/issues/new';

/**
 * How much of a report fits in a URL.
 *
 * ⚠ Browsers and servers both cut long URLs off, and a truncated report that
 * *looks* complete is worse than an obviously short one. The rest stays on the
 * clipboard path, and the body says so.
 */
const URL_BUDGET = 6000;

/**
 * Which titlebar, if any, the scrim has to stop short of.
 *
 * ⛔ CRB17: `'app'` is the main window's bar, `'panel'` a detached panel's. A
 * scrim with `inset: 0` covers ✕ exactly as surely as unmounting it does.
 */
export type BelowTitlebar = 'app' | 'panel';

export function ReportDialog({
  report,
  onDismiss,
  belowTitlebar,
}: {
  /**
   * The composed, **redacted** report from Rust — or `null` while it is still
   * being written, and on a build with no Rust behind it at all.
   *
   * ⛔ The dialog never receives the raw error. Everything it can show, copy,
   * download or paste into a public issue is this one string, which is
   * byte-for-byte the file on disk — so "shown to you in full" is literally
   * true and the privacy line above it is checkable.
   */
  report: string | null;
  onDismiss: () => void;
  /** ⛔ Leave this window's titlebar uncovered — see `BelowTitlebar`. */
  belowTitlebar?: BelowTitlebar | undefined;
}) {
  const { t } = useTranslation();
  // ⚠ The whole contract, not just `Esc`. This dialog appears **after a render
  // has already failed**, so it is the least likely surface to have been tabbed
  // through by hand — and the most costly one to be unable to leave.
  const keys = useModalKeys<HTMLDivElement>(true, onDismiss);
  // ⛔ Its interface sounds. ⚠ The boundary MOUNTS this when a render fails
  // and unmounts it when dismissed, so it opens on mount.
  useModalSound(true, true);
  const { copied, copy: copyText } = useCopyText();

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

  const openIssue = () => {
    if (report === null) return;
    const body =
      report.length > URL_BUDGET
        ? `${report.slice(0, URL_BUDGET)}
…`
        : report;
    // ⚠ A fixed title. The error's own message is the likeliest place for a
    // path or a project name to hide, and an issue title is the one part of a
    // public report nobody can edit away afterwards.
    const url = `${ISSUES_URL}?title=${encodeURIComponent(t('report.title'))}&body=${encodeURIComponent(body)}`;
    // ⛔ Handed to the operating system, which hands it to the browser. Wavelyne
    // opens no connection.
    if (hasBackend()) {
      void callBackend('open_external', { url });
      return;
    }
    window.open(url, '_blank', 'noopener,noreferrer');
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
        </div>

        <footer className="wavelyne-eula-actions" data-fluid-row>
          <span className="wavelyne-field-description" data-testid="report-copied">
            {copied ? t('report.copied') : ''}
          </span>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          {/* ⛔ **No way to send what has not been redacted.** Without a report
              back from Rust there is no redactor, and a *Copy* button over the
              raw error is exactly the leak this dialog promises not to be. The
              dismiss button below stays, so the user is never stuck. */}
          {report !== null && (
            <>
              <HardButton
                data-testid="report-copy"
                // ⚠ The key says it short, so it fits one key width in every
                // language; the whole sentence is its hint.
                title={t('report.copyHint')}
                onClick={copy}
              >
                {t('report.copy')}
              </HardButton>
              <HardButton data-testid="report-save" onClick={save}>
                {t('report.save')}
              </HardButton>
              <HardButton
                data-testid="report-issue"
                title={t('report.openIssueHint')}
                onClick={openIssue}
              >
                {t('report.openIssue')}
              </HardButton>
            </>
          )}
          <HardButton primary data-testid="report-dismiss" onClick={onDismiss}>
            {t('report.dismiss')}
          </HardButton>
        </footer>
      </div>
    </div>
  );
}

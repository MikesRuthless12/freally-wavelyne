/**
 * The report dialog — § F-28.
 *
 * ⛔ **The entire report is shown before anything happens to it.** Not a
 * summary, not "details ▸", not a checkbox that says *send diagnostics*. A user
 * who cannot read what they are about to hand over cannot consent to handing it
 * over, and that is the whole difference between this and telemetry.
 *
 * Three things they can do with it, and **all three are theirs**:
 * *Copy*, *Save a copy*, and *Email it* — a pre-filled e-mail to the Freally
 * contact, opened in their own mail program.
 *
 * ⛔ **That last one hands the text to the mail program through a `mailto:`
 * URL. Wavelyne itself never sends anything** — which is exactly what keeps
 * the no-HTTP-client-outside-`wavelyne-link` gate honest and the charter's
 * third rule true.
 */

import { useTranslation } from 'react-i18next';

import { callBackend, hasBackend } from '../../lib/backend';
import { useCopyText } from '../controls/useCopyText';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';

/**
 * ⛔⛔ **Where a report is sent: the Freally contact, by e-mail.** The owner,
 * 2026-10-06: *"put to contact freallyproducts@gmail.com for … bug reports"*.
 *
 * ⚠ **It replaced *Open an issue***, which pointed at
 * `FreallyProducts/freally-wavelyne` — a repository that never existed, so every
 * report that reached the last step ended on a 404 (the same failure this file
 * once recorded for an older owner). The source repositories are private, and
 * no installer or repository is public (owner, 2026-10-09). ⛔ Rust holds the
 * same address and refuses any other recipient (`wavelyne_app::external`).
 */
const REPORT_ADDRESS = 'freallyproducts@gmail.com';

/**
 * The longest e-mail link handed to the mail program, ENCODED.
 *
 * ⚠ A `mailto:` link is a URL, and the hand-off from the operating system to a
 * mail program truncates long ones — on Windows around two thousand characters.
 * ⛔ Counted after percent-encoding, which doubles a space or a newline and
 * triples or more a letter outside ASCII, so a Russian report is held to the
 * same limit as an English one (fix review, 2026-10-09). The whole report is on
 * the clipboard, and the e-mail says so when it is.
 */
const MAIL_URL_MAX = 1800;

/**
 * The longest start of `report` whose link, built by `link`, still fits —
 * cut on whole characters, never inside one (a split surrogate pair makes
 * `encodeURIComponent` throw, and the e-mail would never open).
 */
function fitted(report: string, link: (body: string) => string): string {
  if (link(report).length <= MAIL_URL_MAX) return report;
  const characters = Array.from(report);
  let fits = 0;
  let over = characters.length;
  while (over - fits > 1) {
    const middle = Math.floor((fits + over) / 2);
    if (link(`${characters.slice(0, middle).join('')}\n…`).length <= MAIL_URL_MAX) fits = middle;
    else over = middle;
  }
  return `${characters.slice(0, fits).join('')}\n…`;
}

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
   * download or e-mail is this one string, which is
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

  const email = () => {
    if (report === null) return;
    // ⛔ **The whole report goes to the clipboard first**, so what the e-mail
    // link cannot carry is one paste away — and the e-mail says so, but only
    // when the copy actually landed.
    copyText(report, (copied) => {
      const lead = copied ? `${t('report.emailPaste')}\n\n` : '';
      // ⚠ A fixed subject. The error's own message is the likeliest place for a
      // path or a project name to hide.
      const subject = encodeURIComponent(t('report.title'));
      const link = (body: string) =>
        `mailto:${REPORT_ADDRESS}?subject=${subject}&body=${encodeURIComponent(`${lead}${body}`)}`;
      const url = link(fitted(report, link));
      // ⛔ Handed to the operating system, which hands it to the mail program.
      // Wavelyne sends nothing itself.
      if (hasBackend()) {
        void callBackend('open_external', { url });
        return;
      }
      window.open(url, '_blank', 'noopener,noreferrer');
    });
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
          {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): the three things a producer can do
              with the report are small icons — each named, its name its tooltip,
              the whole sentence its description — and *Back to work* is the
              dialog's ONE rendered key. */}
          {report !== null && (
            <span className="wavelyne-report-actions">
              <IconButton
                glyph="copy"
                label={t('report.copy')}
                description={t('report.copyHint')}
                testId="report-copy"
                onClick={copy}
              />
              <IconButton
                glyph="importAudio"
                label={t('report.save')}
                testId="report-save"
                onClick={save}
              />
              <IconButton
                glyph="send"
                label={t('report.email')}
                description={t('report.emailHint', { address: REPORT_ADDRESS })}
                testId="report-email"
                onClick={email}
              />
            </span>
          )}
          <HardButton primary data-testid="report-dismiss" onClick={onDismiss}>
            {t('report.dismiss')}
          </HardButton>
        </footer>
      </div>
    </div>
  );
}

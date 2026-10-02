/**
 * ⛔⛔ **"REPORT THIS"** (owner, 2026-10-01): a small button beside an error
 * Wavelyne made itself — and nothing at all beside a refusal of what the
 * producer asked for.
 *
 * It goes inside an error line, given the exact words that line shows. It asks
 * Rust whether those words were Wavelyne's own failure (`report_find`); only
 * then does it draw, and pressing it asks Rust to open the signed report page
 * (`report_open`). ⛔ The page holds the id, never the facts: where Wavelyne
 * failed stays in Rust.
 *
 * ⚠ **Renders nothing until Rust says yes**, so a line whose error is a
 * refusal — the common case, and every case in a build without a report key,
 * in a browser, and before the agreement is accepted — reads exactly as it did
 * before this existed.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { findReport, openReport } from '../../lib/report';
import { useEulaAccepted } from '../../state/eula';

export function ReportButton({ message }: { message: string | null | undefined }) {
  const { t, i18n } = useTranslation();
  // ⛔ Asked again the moment the agreement is accepted, and never before it.
  const accepted = useEulaAccepted();
  // ⚠ Kept WITH the words it was found for: an id that arrives after the line
  // moved on to another error must never be drawn beside the new one.
  const [found, setFound] = useState<{ message: string; report: number } | null>(null);
  const [unavailable, setUnavailable] = useState<number | null>(null);

  useEffect(() => {
    if (!accepted || message === null || message === undefined || message === '') return;
    let live = true;
    void findReport(message).then((report) => {
      if (live && report !== null) setFound({ message, report });
    });
    return () => {
      live = false;
    };
  }, [accepted, message]);

  if (!accepted || found === null || found.message !== message) return null;
  const { report } = found;

  return (
    <>
      <button
        type="button"
        className="wavelyne-report-button"
        data-testid="report-button"
        onClick={() => {
          openReport(report, i18n.language).then(
            () => {
              setUnavailable(null);
            },
            () => {
              setUnavailable(report);
            },
          );
        }}
      >
        {t('report.button')}
      </button>
      {unavailable === report && (
        <span className="wavelyne-report-unavailable" data-testid="report-unavailable">
          {t('report.unavailable')}
        </span>
      )}
    </>
  );
}

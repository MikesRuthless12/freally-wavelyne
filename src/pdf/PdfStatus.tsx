/**
 * ⛔ **WHAT THE SHEETS' PDF AND PRINT ARE DOING, SAID** — Phase M4, TASK-396.
 *
 * The busy line while the pages are made (the PDF page by page), then what it came to: *saved*,
 * with where; or why not — ⛔ a refusal or a failure is never silent (`role="alert"`). A dialog
 * the producer cancelled says nothing. Drawn as the File menu's own notice is
 * (`wavelyne-problem`), so it sits where that one does and wears the menu's glass in both themes.
 *
 * ⚠ Mounted once, beside the File menu (`FileMenu.tsx`), in the main window — where the Sheets
 * panel and its tray live too (never a window of its own, TASK-398B), so a PDF asked for from
 * either is said here.
 */

import { useTranslation } from 'react-i18next';

import { HardButton } from '../components/hardware/HardButton';
import { dismissPdfSaid, usePdfJob } from './job';

export function PdfStatus() {
  const { t } = useTranslation();
  const { busy, done, total, said } = usePdfJob();

  if (busy !== null) {
    return (
      <div className="wavelyne-problem" role="status" aria-live="polite" data-testid="pdf-busy">
        <p className="wavelyne-problem-message">
          {busy === 'print'
            ? t('pdf.printing')
            : total > 0
              ? t('pdf.progress', { n: done, total })
              : t('pdf.making')}
        </p>
      </div>
    );
  }
  if (said === null) return null;
  return (
    <div
      className="wavelyne-problem"
      role={said.tone}
      aria-live={said.tone === 'alert' ? 'assertive' : 'polite'}
      data-testid="pdf-said"
    >
      <p className="wavelyne-problem-message">{said.message}</p>
      <div className="wavelyne-problem-actions">
        <HardButton onClick={dismissPdfSaid} data-testid="pdf-said-dismiss">
          {t('project.dismiss')}
        </HardButton>
      </div>
    </div>
  );
}

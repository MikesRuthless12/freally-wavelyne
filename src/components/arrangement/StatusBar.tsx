/**
 * ⛔⛔ **THE ARRANGEMENT'S STATUS LINES, AND THEIR ✕** — M2's `/simplify`,
 * 2026-10-30.
 *
 * ▶ The clip conversion (`ConvertBar`), an import as parts (`IntakeBar`), a
 * dropped song (`DropNotice`) and a companion export (`ExportBar`) each wrote
 * the same line under the toolbar, and six places in this folder the same ✕.
 * One of each now, so the four bars look, announce and dismiss alike.
 *
 * - **A status line** is polite and live (`role="status"`): a producer on a
 *   screen reader hears a job start and finish without moving focus.
 * - **The ✕** says *Dismiss* to a screen reader, and its glyph to everyone
 *   else; it is the strip button, so it looks like every other small key.
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

/** One long job's line under the arrangement's toolbar. */
export function StatusBar({ testId, children }: { testId: string; children: ReactNode }) {
  return (
    <p className="wavelyne-convert" role="status" data-testid={testId}>
      {children}
    </p>
  );
}

/** ✕ — the producer has read it. */
export function DismissButton({ onClick, testId }: { onClick: () => void; testId?: string }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="wavelyne-strip-button"
      aria-label={t('project.dismiss')}
      data-testid={testId}
      onClick={onClick}
    >
      ✕
    </button>
  );
}

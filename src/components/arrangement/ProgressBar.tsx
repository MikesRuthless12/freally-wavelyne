/**
 * ⛔ **A determinate progress bar, and its figure in words** — the one the
 * conversion bar and the export bar both draw.
 *
 * ⚠ **One component because it was one markup twice**: the same
 * `role="progressbar"`, the same fill, the same percent sentence beside it. A
 * second copy is where one bar gains an accessible name and the other does not.
 */

import { useTranslation } from 'react-i18next';

export interface ProgressBarProps {
  /** How far through, as a whole percent — see `percentOf`. */
  readonly percent: number;
  /** What a screen reader calls the bar. */
  readonly label: string;
  readonly testId?: string;
}

export function ProgressBar({ percent, label, testId }: ProgressBarProps) {
  const { t } = useTranslation();
  return (
    <>
      {/*
        ⛔ **A real `progressbar`, with its numbers on it.** A styled div is
        invisible to a screen reader, and this is the one control in the feature
        that says how long the wait is.
      */}
      <span
        className="wavelyne-convert-track"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={label}
        data-testid={testId}
      >
        <span className="wavelyne-convert-fill" style={{ inlineSize: `${percent}%` }} />
      </span>
      {/* ⚠ **The number in words as well as in the bar** — Part D: never colour
          or shape alone. */}
      <span className="wavelyne-convert-percent">{t('convert.percent', { percent })}</span>
    </>
  );
}

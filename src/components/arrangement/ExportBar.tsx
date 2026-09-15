/**
 * ⛔⛔ **HOW FAR THROUGH A COMPANION EXPORT IS** — TASK-097A, § F-29.
 *
 * ▶ TASK-097A asks for this in as many words: *"per-file progress **and**
 * overall progress when writing stems, because 'file 7 of 24' is the number a
 * producer actually wants."*
 *
 * # ⛔ Every piece of this existed and none of it was connected
 *
 * `Bouncing`, `overallFraction`, `fileFraction` and `absorbBouncing` were all
 * built, all unit-tested, and had **no producer and no consumer** for two
 * phases — this project's signature defect, sitting in the front end. The
 * figures now ride the meter snapshot, which is the only channel that reaches
 * this product's webview at all.
 *
 * # ⚠ Two bars, because one number cannot say both
 *
 * A single bar at 40 % during a 24-stem export is ambiguous between *"most of
 * the way through this stem"* and *"most of the way through the job"*, and those
 * are twenty minutes apart.
 *
 * ⚠ **It goes away when the export finishes**, rather than sitting full — the
 * rule `ConvertBar` already follows: a full bar that never leaves is a control
 * saying *something happened once*.
 */

import { useTranslation } from 'react-i18next';

import { fileFraction, overallFraction, useExportOptions } from '../../state/exporting';

export function ExportBar() {
  const { t } = useTranslation();
  const bouncing = useExportOptions((state) => state.bouncing);

  if (bouncing === null) return null;

  const percentOf = (fraction: number) => Math.round(Math.min(Math.max(fraction, 0), 1) * 100);
  const overall = percentOf(overallFraction(bouncing));
  const file = percentOf(fileFraction(bouncing));

  return (
    <p className="wavelyne-convert" role="status" data-testid="export-progress">
      {/* ⛔ **"File 7 of 24" — the number TASK-097A names.** */}
      <span className="wavelyne-convert-what" data-testid="export-which">
        {t('export.writing', { file: bouncing.file, files: bouncing.files })}
      </span>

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
        aria-valuenow={overall}
        aria-label={t('export.overall')}
        data-testid="export-overall"
      >
        <span className="wavelyne-convert-fill" style={{ inlineSize: `${overall}%` }} />
      </span>

      {/* ⚠ **The number in words as well as in the bar** — Part D: never colour
          or shape alone. */}
      <span className="wavelyne-convert-percent">
        {t('convert.percent', { percent: overall })}
      </span>

      {/* ⚠ **And this file's own**, quieter, because the overall figure is the
          one a producer is waiting on. */}
      <span className="wavelyne-convert-note" data-testid="export-file-percent">
        {t('export.thisFile', { percent: file })}
      </span>
    </p>
  );
}

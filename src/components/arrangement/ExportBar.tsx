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

import { percentOf } from './layout';
import { ProgressBar } from './ProgressBar';
import { StatusBar } from './StatusBar';

export function ExportBar() {
  const { t } = useTranslation();
  const bouncing = useExportOptions((state) => state.bouncing);
  const starting = useExportOptions((state) => state.starting);

  if (bouncing === null) {
    // ⛔⛔ **TASK-368B — the seconds before file 1.** An export starts every
    // hosted plugin in a sandbox of its own first — a process each, its state
    // handed over, activated — and the page showed nothing while it did, which
    // reads as an export that never began. ⚠ No bar: nothing is being written
    // yet, and an empty bar would say a file was.
    if (!starting) return null;
    return <StatusBar testId="export-starting">{t('export.startingPlugins')}</StatusBar>;
  }

  const file = percentOf(fileFraction(bouncing));

  return (
    <StatusBar testId="export-progress">
      {/* ⛔ **"File 7 of 24" — the number TASK-097A names.** */}
      <span className="wavelyne-convert-what" data-testid="export-which">
        {t('export.writing', { file: bouncing.file, files: bouncing.files })}
      </span>

      <ProgressBar
        percent={percentOf(overallFraction(bouncing))}
        label={t('export.overall')}
        testId="export-overall"
      />

      {/* ⚠ **And this file's own**, quieter, because the overall figure is the
          one a producer is waiting on. */}
      <span className="wavelyne-convert-note" data-testid="export-file-percent">
        {t('export.thisFile', { percent: file })}
      </span>
    </StatusBar>
  );
}

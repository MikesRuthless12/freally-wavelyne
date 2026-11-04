/**
 * ⛔⛔ **THE LOUDNESS STAIRCASE** — Phase M6, TASK-419 (PRD FR-127; Freally
 * Finalcheck FR-020–FR-022).
 *
 * ▶ Each section of the song — from one marker of the arrangement to the next —
 * measured on its own (its gated integrated loudness, BS.1770-5) against its
 * kind's step: a target, ± a tolerance. A chorus is compared with the verse
 * before it and flagged when it does not lift by the margin. The steps and the
 * song's short-term line are drawn; every figure is also in the table, so
 * nothing is said by the drawing alone.
 *
 * ⚠ The targets are this machine's (remembered), never the project's: measuring
 * changes nothing in the song.
 */

import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { measureStaircase, useFinalCheck } from '../../state/finalcheck';
import { NumberField } from '../controls/NumberField';
import { HardButton } from '../hardware/HardButton';
import { figure } from '../../finalcheck/report';

import type { SectionKind } from '../../bindings/SectionKind';
import type { StaircaseSettings } from '../../bindings/StaircaseSettings';
import type { StaircaseView } from '../../bindings/StaircaseView';

/** The settings' targets, in the order a song goes. */
const KINDS: readonly (SectionKind & keyof StaircaseSettings)[] = [
  'intro',
  'verse',
  'preChorus',
  'chorus',
  'bridge',
  'outro',
  'other',
];

/** The loudness the chart's floor and ceiling sit at, LUFS. */
const FLOOR = -40;
const CEILING = 0;

/**
 * ⛔ **The staircase, drawn**: each section's step (its target and tolerance
 * band) and its measured level, over the song's short-term line. ⚠ Decoration
 * of the table below: the canvas is labelled with the same words.
 */
function Chart({ view }: { view: StaircaseView }) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const element = canvas.current;
    const ctx = element?.getContext('2d');
    if (element === null || element === undefined || ctx === null || ctx === undefined) return;
    const width = element.width;
    const height = element.height;
    const seconds = Math.max(view.seconds, 1);
    const x = (at: number) => (at / seconds) * width;
    const y = (lufs: number) =>
      height - ((Math.min(Math.max(lufs, FLOOR), CEILING) - FLOOR) / (CEILING - FLOOR)) * height;
    ctx.clearRect(0, 0, width, height);
    // A colour from the theme's own tokens, read off the page: its style read once.
    const style = getComputedStyle(element);
    const token = (name: string, fallback: string) =>
      style.getPropertyValue(name).trim() || fallback;
    const band = token('--color-surface-2', 'rgba(128,128,128,0.2)');
    const step = token('--color-text-2', 'gray');
    const measured = token('--color-primary-ink', 'green');
    const over = token('--color-error', 'red');
    for (const section of view.sections) {
      const left = x(section.startSeconds);
      const right = x(section.endSeconds);
      ctx.fillStyle = band;
      ctx.fillRect(
        left,
        y(section.targetLufs + section.toleranceLu),
        right - left,
        y(section.targetLufs - section.toleranceLu) - y(section.targetLufs + section.toleranceLu),
      );
      ctx.strokeStyle = step;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(left, y(section.targetLufs));
      ctx.lineTo(right, y(section.targetLufs));
      ctx.stroke();
      if (section.measuredLufs !== null) {
        ctx.strokeStyle = section.step === 'on' ? measured : over;
        ctx.lineWidth = 4;
        ctx.beginPath();
        ctx.moveTo(left, y(section.measuredLufs));
        ctx.lineTo(right, y(section.measuredLufs));
        ctx.stroke();
      }
    }
    ctx.strokeStyle = measured;
    ctx.lineWidth = 1;
    ctx.beginPath();
    let drawing = false;
    view.line.forEach((lufs, second) => {
      if (lufs === null) {
        drawing = false;
        return;
      }
      if (drawing) ctx.lineTo(x(second + 1), y(lufs));
      else ctx.moveTo(x(second + 1), y(lufs));
      drawing = true;
    });
    ctx.stroke();
  }, [view]);
  return (
    <canvas
      ref={canvas}
      className="wavelyne-finalcheck-chart"
      width={960}
      height={220}
      role="img"
      aria-label={t('finalcheck.staircase.chart', { sections: view.sections.length })}
      data-testid="finalcheck-staircase-chart"
    />
  );
}

export function StaircaseTab() {
  const { t, i18n } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const view = useFinalCheck((state) => state.staircase);
  const job = useFinalCheck((state) => state.job);
  const [settings, setSettings] = useState<StaircaseSettings | null>(open?.state.staircase ?? null);
  if (open === null || settings === null) return null;
  const language = i18n.language;
  const set = (change: Partial<StaircaseSettings>) => {
    setSettings({ ...settings, ...change });
  };

  return (
    <div className="wavelyne-finalcheck-staircase" data-testid="finalcheck-staircase">
      <p className="wavelyne-finalcheck-note">{t('finalcheck.staircase.about')}</p>
      <div className="wavelyne-finalcheck-fields">
        {KINDS.map((kind) => (
          <NumberField
            key={kind}
            label={t(`finalcheck.staircase.kind.${kind}`)}
            value={settings[kind]}
            min={-40}
            max={-3}
            step={0.5}
            unit="LUFS"
            onChange={(value) => {
              set({ [kind]: value });
            }}
            testId={`finalcheck-target-${kind}`}
          />
        ))}
        <NumberField
          label={t('finalcheck.staircase.tolerance')}
          value={settings.tolerance}
          min={0.5}
          max={6}
          step={0.5}
          unit="LU"
          onChange={(value) => {
            set({ tolerance: value });
          }}
          testId="finalcheck-tolerance"
        />
        <NumberField
          label={t('finalcheck.staircase.margin')}
          description={t('finalcheck.staircase.marginHint')}
          value={settings.margin}
          min={0}
          max={6}
          step={0.1}
          unit="LU"
          onChange={(value) => {
            set({ margin: value });
          }}
          testId="finalcheck-margin"
        />
      </div>
      <div className="wavelyne-finalcheck-actions">
        <HardButton
          primary
          disabled={job !== null}
          onClick={() => {
            void measureStaircase(settings);
          }}
          data-testid="finalcheck-measure"
        >
          {job === 'staircase'
            ? t('finalcheck.staircase.measuring')
            : t('finalcheck.staircase.measure')}
        </HardButton>
      </div>
      {view === null ? (
        <p className="wavelyne-finalcheck-empty">{t('finalcheck.staircase.none')}</p>
      ) : (
        <>
          <Chart view={view} />
          <p className="wavelyne-finalcheck-note" data-testid="finalcheck-integrated">
            {t('finalcheck.staircase.integrated', { lufs: figure(view.integratedLufs, language) })}
          </p>
          <table className="wavelyne-finalcheck-table" data-testid="finalcheck-sections">
            <caption>{t('finalcheck.staircase.caption')}</caption>
            <thead>
              <tr>
                <th scope="col">{t('finalcheck.staircase.section')}</th>
                <th scope="col">{t('finalcheck.staircase.target')}</th>
                <th scope="col">{t('finalcheck.staircase.measured')}</th>
                <th scope="col">{t('finalcheck.staircase.step')}</th>
                <th scope="col">{t('finalcheck.staircase.lift')}</th>
              </tr>
            </thead>
            <tbody>
              {view.sections.map((section, index) => (
                <tr
                  key={`${index}-${section.startSeconds}`}
                  data-testid={`finalcheck-section-${index}`}
                >
                  <th scope="row">
                    {section.name === '' ? t('finalcheck.staircase.beforeFirst') : section.name}
                    <span className="wavelyne-finalcheck-kind">
                      {t(`finalcheck.staircase.kind.${section.kind}`)}
                    </span>
                  </th>
                  <td>
                    {t('finalcheck.limit.within', {
                      target: `${figure(section.targetLufs, language, 1)} LUFS`,
                      tolerance: figure(section.toleranceLu, language, 1),
                    })}
                  </td>
                  <td>
                    {section.measuredLufs === null
                      ? '—'
                      : `${figure(section.measuredLufs, language)} LUFS (${figure(section.deltaLu, language)} LU)`}
                  </td>
                  {/* ⛔ Never colour alone: a mark and a word. */}
                  <td data-step={section.step}>
                    {section.step === 'on' ? '✓ ' : section.step === 'unmeasured' ? '' : '✗ '}
                    {t(`finalcheck.staircase.steps.${section.step}`)}
                  </td>
                  <td data-flagged={section.lift?.flagged ?? false}>
                    {section.lift === null
                      ? ''
                      : section.lift.liftLu === null
                        ? t('finalcheck.staircase.noVerse')
                        : t(
                            section.lift.flagged
                              ? 'finalcheck.staircase.flat'
                              : 'finalcheck.staircase.lifts',
                            {
                              lift: figure(section.lift.liftLu, language, 1),
                              wanted: figure(section.lift.wantedLu, language, 1),
                            },
                          )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </div>
  );
}

/**
 * ⛔ **A song as a Nashville number chart** — Phase M5, TASK-401 (Handscore's PRD FR-126): the key
 * (a minor key as "Am (C)") and the tempo at the top, each section in its box, a number a bar —
 * `-` minor, its seventh or other mark after it, a slash for another bass note — a bar split
 * between chords underlined, and a push marked `>` above its number (an eighth early).
 * ▶ Carried from Handscore's `src/components/Lessons/NumberChart.tsx` at `7949472`.
 */

import { useTranslation } from 'react-i18next';

import type { NumberChartView } from '../../score/lib/bridge-types';

export function NumberChart({ chart }: { chart: NumberChartView | null }) {
  const { t } = useTranslation();
  if (!chart) return <p className="wavelyne-lessons-note">{t('score:lessons.chart.none')}</p>;
  return (
    <figure
      className="wavelyne-lessons-chart"
      data-testid="number-chart"
      aria-label={t('score:lessons.chart.title')}
    >
      <figcaption className="wavelyne-lessons-chart-head">
        <span data-testid="number-chart-key">
          {t('score:lessons.chart.key', { key: chart.key })}
        </span>
        <span>{t('score:lessons.chart.tempo', { bpm: chart.tempo })}</span>
        <span>
          {chart.meter[0]}/{chart.meter[1]}
        </span>
      </figcaption>
      {chart.sections.map((section, i) => (
        <div key={i} className="wavelyne-lessons-chart-section">
          <span className="wavelyne-lessons-chart-label">{section.label}</span>
          <ol className="wavelyne-lessons-chart-bars">
            {section.bars.map((bar, b) => (
              <li
                key={b}
                className="wavelyne-lessons-chart-bar"
                data-testid={i === 0 && b === 0 ? 'number-chart-first' : undefined}
                data-split={bar.chords.length > 1 || undefined}
              >
                {bar.chords.length === 0
                  ? 'X'
                  : bar.chords.map((c, k) => (
                      <span
                        key={k}
                        className="wavelyne-lessons-chart-chord"
                        title={c.push ? t('score:lessons.chart.push') : undefined}
                      >
                        {c.push && <span className="wavelyne-lessons-chart-push">{'>'}</span>}
                        {c.number}
                        {c.quality && <sup>{c.quality}</sup>}
                        {c.bass && <span>/{c.bass}</span>}
                      </span>
                    ))}
              </li>
            ))}
          </ol>
        </div>
      ))}
    </figure>
  );
}

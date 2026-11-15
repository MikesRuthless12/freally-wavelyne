/**
 * ⛔⛔ **A SPACE'S DECAY AND TONE, ACROSS FREQUENCY** — TASK-654: Wavelyne Reverb's, Plate's and
 * Room's own curves, asked of the device itself (`reverb_view`, `plate_view`, `room_view`: the
 * device built with the producer's controls, its tank and its filters asked at each frequency).
 * ⛔ Drawn only from the answer: nothing before it arrives, never a curve worked out here.
 *
 * ⚠ Asked again when a control moves — one question in flight, the newest settings asked next —
 * so a turning knob redraws as fast as the device answers and no faster.
 */

import { useTranslation } from 'react-i18next';

import type { SpaceView } from '../../../bindings/SpaceView';

import { xOfHz } from '../liveReadings';

import {
  DECAY_HEIGHT,
  PLOT_WIDTH,
  SPOKEN_HZ,
  TONE_HEIGHT,
  decayPath,
  decayTop,
  heldPath,
  nearest,
  tonePath,
  toneReach,
  yOfSeconds,
  yOfTone,
} from './curves';
import { dbText, secondsText } from './readings';

/** The frequencies the grid marks. */
const GRID_HZ = [100, 1_000, 10_000] as const;

/** Hertz as the words say it: `100 Hz`, `1 kHz`. */
function hzText(hz: number): string {
  return hz >= 1_000 ? `${String(hz / 1_000)} kHz` : `${String(hz)} Hz`;
}

/** ⛔ **The two curves.** ⚠ `null` until the device has answered. */
export function SpaceCurves({
  view,
  testId,
}: {
  readonly view: SpaceView | null;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  if (view === null || view.hz.length === 0) return null;
  const top = decayTop(view);
  const reach = toneReach(view);
  const held = view.decayS.some((seconds) => seconds === null);
  // ⛔ What the pictures say, in numbers: § 9 forbids meaning that lives only in a shape.
  const decays = SPOKEN_HZ.map((hz) =>
    t('m13bFaces.decayAt', {
      hz: hzText(hz),
      decay: secondsText(view.decayS[nearest(view, hz)] ?? Infinity) ?? '∞',
    }),
  ).join(', ');
  const tones = SPOKEN_HZ.map((hz) =>
    t('m13bFaces.toneAt', {
      hz: hzText(hz),
      level: dbText(view.toneDb[nearest(view, hz)] ?? 0, true) ?? '',
    }),
  ).join(', ');

  return (
    <div className="wavelyne-m13b-curves" data-testid={testId}>
      <div className="wavelyne-m13b-plot">
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {t('m13bFaces.decay')} ·{' '}
          {t('m13bFaces.decayAt', {
            hz: hzText(1_000),
            decay: secondsText(view.decayS[nearest(view, 1_000)] ?? Infinity) ?? '∞',
          })}
        </span>
        <svg
          viewBox={`0 0 ${String(PLOT_WIDTH)} ${String(DECAY_HEIGHT)}`}
          preserveAspectRatio="none"
          role="img"
          aria-label={`${t('m13bFaces.decayCurve')}: ${decays}`}
          data-testid={`${testId}-decay`}
        >
          {GRID_HZ.map((hz) => (
            <line
              key={hz}
              className="wavelyne-m13b-grid"
              x1={xOfHz(hz, PLOT_WIDTH)}
              x2={xOfHz(hz, PLOT_WIDTH)}
              y1={0}
              y2={DECAY_HEIGHT}
            />
          ))}
          <line
            className="wavelyne-m13b-grid"
            x1={0}
            x2={PLOT_WIDTH}
            y1={yOfSeconds(1, top)}
            y2={yOfSeconds(1, top)}
          />
          <path
            className="wavelyne-m13b-line"
            d={decayPath(view)}
            data-testid={`${testId}-decay-path`}
          />
          {held && (
            <path
              className="wavelyne-m13b-line"
              data-kind="held"
              d={heldPath(view)}
              data-testid={`${testId}-held`}
            />
          )}
        </svg>
        {held && <p className="wavelyne-m13b-note">{t('m13bFaces.held')}</p>}
      </div>
      <div className="wavelyne-m13b-plot">
        <span className="wavelyne-kit-eng" aria-hidden="true">
          {t('m13bFaces.tone')} · ±{String(reach)} dB
        </span>
        <svg
          viewBox={`0 0 ${String(PLOT_WIDTH)} ${String(TONE_HEIGHT)}`}
          preserveAspectRatio="none"
          role="img"
          aria-label={`${t('m13bFaces.toneCurve')}: ${tones}`}
          data-testid={`${testId}-tone`}
        >
          {GRID_HZ.map((hz) => (
            <line
              key={hz}
              className="wavelyne-m13b-grid"
              x1={xOfHz(hz, PLOT_WIDTH)}
              x2={xOfHz(hz, PLOT_WIDTH)}
              y1={0}
              y2={TONE_HEIGHT}
            />
          ))}
          <line
            className="wavelyne-m13b-grid"
            data-kind="unity"
            x1={0}
            x2={PLOT_WIDTH}
            y1={yOfTone(0, reach)}
            y2={yOfTone(0, reach)}
          />
          <path
            className="wavelyne-m13b-line"
            d={tonePath(view)}
            data-testid={`${testId}-tone-path`}
          />
        </svg>
      </div>
    </div>
  );
}

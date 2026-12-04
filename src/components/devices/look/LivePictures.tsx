/**
 * ⛔⛔ **WHAT A DEVICE IS DOING NOW, UNDER WHAT IT DOES** — TASK-679C. The look's display is the
 * engine's measurement of the device (its curve, its transfer, its answer to a hit); these are
 * the two live pictures no still measurement says, drawn under it with the same pen, on the
 * same glass, in the family's accent:
 *
 * - **a dynamics device's reduction over the last seconds** (`ReductionPicture`): the gain
 *   taken off hanging from 0 dB, the level that went in under it, and the reduction now as a
 *   figure;
 * - **a stereo device's field** (`FieldPicture`): a goniometer of what comes out, and its
 *   correlation on a scale from −1 to +1 with its figure.
 *
 * ⛔ Each draws only what the engine measures as the device plays (`state/faces.ts`): nothing at
 * rest (the face then shows its measurement alone), and with reduced motion the figures without
 * the scrolling trace or the moving dots. ⚠ They replace the plain panel's own (TASK-414's
 * `GainTrace` and `Vectorscope`), which the look's display had left out.
 */

import { useTranslation } from 'react-i18next';

import type { LiveFace } from '../../../state/faces';

import type { Family } from './families';
import { correlationText, correlationX, fieldDots, reductionTrace } from './liveGeometry';
import { Meter, PlotInks, Rows, Screen } from './Pictures';
import { BOX, peakDb, usePlotInks, type ScreenReadout } from './parts';
import { signedText } from './shapeGeometry';

/** The live pictures' plot: shorter than the display over them, on the same width and gutter. */
const LIVE = { w: BOX.face.w, plot: 72, gutter: BOX.face.gutter, meter: BOX.face.meter };

/** Decibels taken off, as a figure: `−5.7 dB`, and `0.0 dB` for none. */
function takenText(db: number | null): string {
  if (db === null) return '—';
  return `${signedText(-Math.max(0, db), 1)} dB`;
}

/**
 * ⛔⛔ **The gain a dynamics device takes off, over the last seconds** — newest at the right.
 * Nothing at all before the engine has a block of it.
 */
export function ReductionPicture({
  live,
  family,
  reduced,
  testId,
}: {
  /** The device as the engine measures it now, or `undefined` before it answers. */
  readonly live: LiveFace | undefined;
  readonly family: Family;
  /** Reduced motion: the figures, without the scrolling trace. */
  readonly reduced: boolean;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  if (live === undefined || live.latest === null) return null;
  const pad = 8;
  const plotW = LIVE.w - LIVE.gutter - LIVE.meter;
  const trace = reductionTrace(live.history, live.sampleRate, LIVE.gutter, plotW, pad, LIVE.plot);
  const readouts: ScreenReadout[] = [
    { key: 'now', label: t('look.reduction'), value: takenText(trace.nowDb) },
  ];
  return (
    <Screen
      family={family}
      size="face"
      title={t('devices.faces.gainReduction')}
      readouts={readouts}
      label={t('devices.faces.trace')}
      testId={testId}
    >
      <svg
        className="wavelyne-look-plot"
        data-live="true"
        viewBox={`0 0 ${String(LIVE.w)} ${String(LIVE.plot + 6)}`}
        aria-hidden="true"
        data-testid={`${testId}-plot`}
      >
        <PlotInks inks={inks} top={pad} foot={LIVE.plot} />
        <Rows rows={trace.rows} x0={LIVE.gutter} width={plotW} gutter={LIVE.gutter} />
        {!reduced && (
          <g data-testid={`${testId}-trace`}>
            {/* ⚠ The level that went in, soft, from the foot: the sound the reduction answers. */}
            {trace.level !== '' && (
              <path
                d={trace.level}
                className="wavelyne-look-band-fill"
                data-part="level"
                fill={`url(#${inks}-soft)`}
              />
            )}
            {/* ⛔ What is lit IS what the device takes off: the light between its edge and 0 dB. */}
            {trace.area !== '' && (
              <path
                d={trace.area}
                className="wavelyne-look-band-fill wavelyne-look-taken"
                data-part="taken"
              />
            )}
            {trace.line !== '' && <path d={trace.line} className="wavelyne-look-band-line" />}
            {trace.now !== null && (
              <circle className="wavelyne-look-now" cx={trace.now.x} cy={trace.now.y} r={3.5} />
            )}
          </g>
        )}
        <Meter x={LIVE.w - 8} height={LIVE.plot} db={peakDb(live.latest.levelOut)} />
      </svg>
    </Screen>
  );
}

/**
 * ⛔⛔ **A stereo device's field** — a goniometer of what comes out (mid up, side across) and
 * its correlation, −1 to +1. Nothing at all before the engine has measured either.
 */
export function FieldPicture({
  live,
  family,
  reduced,
  testId,
}: {
  readonly live: LiveFace | undefined;
  readonly family: Family;
  /** Reduced motion: the correlation, without the moving dots. */
  readonly reduced: boolean;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  if (live === undefined) return null;
  const correlation = live.correlation;
  if (correlation === null && live.scope.length === 0) return null;
  const height = LIVE.plot + 24;
  // ⚠ The goniometer is a square at the plot's start; the correlation's scale takes the rest.
  const box = height - 8;
  const cx = LIVE.gutter + box / 2;
  const cy = 4 + box / 2;
  const field = fieldDots(live.scope, cx, cy, box);
  const from = LIVE.gutter + box + 56;
  const to = LIVE.w - LIVE.meter - 28;
  const scaleY = Math.round(height * 0.5);
  const at = correlation === null ? null : correlationX(correlation, from, to);
  const zero = correlationX(0, from, to);
  const readouts: ScreenReadout[] = [
    {
      key: 'correlation',
      label: t('finalcheck.checks.reading.correlation'),
      value: correlationText(correlation),
    },
  ];
  return (
    <Screen
      family={family}
      size="face"
      title={t('devices.faces.stereoField')}
      readouts={readouts}
      label={t('devices.faces.vectorscope')}
      testId={testId}
    >
      <svg
        className="wavelyne-look-plot"
        data-live="true"
        viewBox={`0 0 ${String(LIVE.w)} ${String(height)}`}
        aria-hidden="true"
        data-testid={`${testId}-plot`}
      >
        {/* The goniometer's cross: mono is the upright, the sides the level line. */}
        <g className="wavelyne-look-grid">
          <line x1={cx} y1={4} x2={cx} y2={4 + box} data-zero="true" />
          <line x1={cx - box / 2} y1={cy} x2={cx + box / 2} y2={cy} />
        </g>
        {!reduced && field.count > 0 && (
          <path
            d={field.dots}
            className="wavelyne-look-field"
            data-count={field.count}
            data-testid={`${testId}-points`}
          />
        )}
        {/* ⛔ The correlation's scale: −1 (out of phase) to +1 (mono), 0 at its middle. */}
        <g data-testid={`${testId}-scale`}>
          <line x1={from} y1={scaleY} x2={to} y2={scaleY} className="wavelyne-look-ruler-base" />
          {[-1, -0.5, 0, 0.5, 1].map((mark) => {
            const x = correlationX(mark, from, to);
            return (
              <g key={String(mark)}>
                <line
                  x1={x}
                  y1={scaleY - (mark === 0 ? 9 : 5)}
                  x2={x}
                  y2={scaleY + (mark === 0 ? 9 : 5)}
                  className="wavelyne-look-ruler-tick"
                />
                {Number.isInteger(mark) && (
                  <text
                    x={x}
                    y={scaleY + 26}
                    textAnchor="middle"
                    className="wavelyne-look-ruler-text"
                  >
                    {mark === 0 ? '0' : signedText(mark, 0)}
                  </text>
                )}
              </g>
            );
          })}
          {at !== null && (
            <>
              {/* ⛔ Lit from 0 to where it is: how far from neither, and which way. */}
              <line
                x1={zero}
                y1={scaleY}
                x2={at}
                y2={scaleY}
                className="wavelyne-look-band-line"
                data-testid={`${testId}-reach`}
              />
              <circle
                className="wavelyne-look-now"
                cx={at}
                cy={scaleY}
                r={4.5}
                data-testid={`${testId}-now`}
              />
            </>
          )}
        </g>
        <Meter x={LIVE.w - 8} height={height - 6} db={peakDb(live.latest?.levelOut ?? null)} />
      </svg>
    </Screen>
  );
}

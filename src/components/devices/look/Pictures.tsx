/**
 * ⛔⛔ **THE PICTURE IS THE DEVICE** — TASK-679C (the owner, 2026-11-14: the faces must look and
 * feel like the best a producer has seen, the stock plugins first).
 *
 * One large display from the engine, on a recessed screen (the display window's tokens: a matte
 * black glass in the dark, a reflective LCD in the light), drawn in the device family's accent:
 *
 * - **Wavelyne Reverb**: the walls — each early reflection where the reverb designed it, its
 *   height its level, the left's heads filled and the right's hollow — magnified in the first
 *   part of the screen; then the tail decaying, its three bands one over another (the low a soft
 *   fill, the middle filled and lined, the high a dashed line), so a darker Damping is the high
 *   line falling away first and a longer Decay is the shape running further. The RT60 the tank
 *   runs now, and the level coming out, live.
 * - **Wavelyne Delay**: the echoes on a time line, the left line's up from the centre and the
 *   right's down, each as long as it is loud, each in its three bands (low at the root, high at the
 *   tip) so an echo the filter darkens loses its tip; the beats behind them; where each line is
 *   reading now, live.
 *
 * ⛔ Every mark is the engine's (`time_view`, the device's own answer to one hit; `device_readings`,
 * what it measures as it plays). Nothing is drawn before it answers — the screen says it is
 * waiting, and draws nothing. A face draws it large (`size="face"`), a card small (`"card"`).
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { TimeView } from '../../../bindings/TimeView';

import type { Family } from './families';
import {
  BANDS,
  RANGE_DB,
  bandArea,
  bandLine,
  binsWithin,
  bothSides,
  delayAxis,
  fallLine,
  levelTop,
  reverbAxis,
  stems,
  timeText,
  yOf,
  type Band,
  type TimeAxis,
} from './geometry';
import { BOX, peakDb, type PictureSize, type ScreenReadout } from './parts';

/**
 * ⛔ **The screen** — the recessed window a picture is drawn on, its title and live figures on a
 * bar across its top (a face's), and a sentence for a reader in place of the drawing.
 */
export function Screen({
  family,
  size,
  title,
  readouts = [],
  legend,
  frozen = false,
  label,
  testId,
  children,
}: {
  readonly family: Family;
  readonly size: PictureSize;
  readonly title: string;
  readonly readouts?: readonly ScreenReadout[] | undefined;
  readonly legend?: ReactNode | undefined;
  readonly frozen?: boolean;
  /** What the picture shows, in words, for a reader. */
  readonly label: string;
  readonly testId?: string;
  readonly children: ReactNode;
}) {
  const { t } = useTranslation();
  return (
    <figure
      className="wavelyne-look-screen"
      data-size={size}
      data-family={family}
      data-frozen={frozen ? 'true' : 'false'}
      data-testid={testId}
      aria-label={label}
    >
      {size === 'face' && (
        <div className="wavelyne-look-screen-bar">
          <span className="wavelyne-look-screen-title">
            <span className="wavelyne-look-screen-led" aria-hidden="true" />
            {title}
          </span>
          {legend}
          {frozen && (
            <span
              className="wavelyne-look-screen-frozen"
              data-testid={`${testId ?? 'screen'}-frozen`}
            >
              {t('look.frozen')}
            </span>
          )}
          <dl className="wavelyne-look-readouts">
            {readouts.map((readout) => (
              <div key={readout.key} className="wavelyne-look-readout">
                <dt>{readout.label}</dt>
                <dd dir="ltr" data-testid={`${testId ?? 'screen'}-${readout.key}`}>
                  {readout.value}
                </dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      {children}
    </figure>
  );
}

/** ⛔ The bands' key, on a face's bar: a swatch drawn as each band is, and its word. */
export function BandLegend() {
  const { t } = useTranslation();
  return (
    <span className="wavelyne-look-legend" aria-hidden="true">
      {BANDS.map((band) => (
        <span key={band} className="wavelyne-look-legend-item">
          <svg viewBox="0 0 16 8" className="wavelyne-look-swatch" data-band={band}>
            <line x1="1" y1="4" x2="15" y2="4" />
          </svg>
          {t(`look.band.${band}`)}
        </span>
      ))}
    </span>
  );
}

/** The ruler under a face's plot: each tick, and the words of the ones that keep them. */
export function Ruler({
  axis,
  x0,
  y,
  width,
}: {
  axis: TimeAxis;
  x0: number;
  y: number;
  width: number;
}) {
  const ticks = axis.ticks;
  return (
    <g data-testid="look-ruler">
      <line x1={x0} y1={y} x2={x0 + width} y2={y} className="wavelyne-look-ruler-base" />
      {ticks.map((tick, at) => {
        const x = x0 + tick.x;
        const anchor = at === 0 ? 'start' : x >= x0 + width - 24 ? 'end' : 'middle';
        return (
          <g key={`${String(tick.seconds)}-${String(at)}`}>
            <line x1={x} y1={y} x2={x} y2={y + 4} className="wavelyne-look-ruler-tick" />
            {tick.labelled && (
              <text x={x} y={y + 16} textAnchor={anchor} className="wavelyne-look-ruler-text">
                {timeText(tick.seconds)}
              </text>
            )}
          </g>
        );
      })}
    </g>
  );
}

/** The level lines across a face's plot and their figures in the gutter: 0 at the top. */
export function LevelGrid({
  height,
  x0,
  width,
  gutter,
  pad = 0,
  halves = false,
}: {
  height: number;
  x0: number;
  width: number;
  gutter: number;
  /** The band at the plot's top kept for its words. */
  pad?: number;
  /** ⚠ Two mirrored halves (a delay's lines), each from its own 0 dB. */
  halves?: boolean;
}) {
  const steps = [0, 20, 40, 60];
  const rows = halves
    ? steps.flatMap((db) => {
        const reach = (1 - db / RANGE_DB) * (height / 2);
        return [
          { y: height / 2 - reach, db, at: 'up' },
          { y: height / 2 + reach, db, at: 'down' },
        ];
      })
    : steps.map((db) => ({ y: pad + (db / RANGE_DB) * (height - pad), db, at: 'one' }));
  return (
    <g className="wavelyne-look-grid">
      {rows.map((row) => (
        <g key={`${row.at}-${String(row.db)}`}>
          <line x1={x0} y1={row.y} x2={x0 + width} y2={row.y} data-zero={row.db === 0} />
          {gutter > 0 && (!halves || row.db === 0) && (
            <text
              x={gutter - 6}
              y={row.y + 4}
              textAnchor="end"
              className="wavelyne-look-grid-text"
            >
              {row.db === 0 ? '0' : `−${String(row.db)}`}
            </text>
          )}
        </g>
      ))}
    </g>
  );
}

/** A level meter, live: `db` dBFS on 0 … −60, beside the plot. */
function Meter({ x, height, db }: { x: number; height: number; db: number | null }) {
  const share = db === null || !Number.isFinite(db) ? 0 : Math.min(1, Math.max(0, (db + 60) / 60));
  return (
    <g data-testid="look-meter">
      <rect x={x} y={0} width={6} height={height} rx={2} className="wavelyne-look-meter-well" />
      {share > 0 && (
        <rect
          x={x}
          y={height * (1 - share)}
          width={6}
          height={height * share}
          rx={2}
          className="wavelyne-look-meter-fill"
        />
      )}
    </g>
  );
}

/**
 * The screen's sentence in place of a drawing: that the engine has not answered yet, or `words`
 * (an instrument that sounds nothing says so, `NotePicture`).
 */
export function Waiting({ size, words }: { size: PictureSize; words?: string }) {
  const { t } = useTranslation();
  const box = BOX[size];
  return (
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
    >
      <text
        x={box.w / 2}
        y={(box.plot + box.ruler) / 2}
        textAnchor="middle"
        className="wavelyne-look-waiting"
      >
        {words ?? t('look.waiting')}
      </text>
    </svg>
  );
}

/** ⛔ The three bands of a window of bins, drawn back to front. */
function BandShapes({
  bands,
  from,
  to,
  start,
  end,
  x,
  top,
  height,
  pad,
  only,
}: {
  bands: Readonly<Record<Band, readonly number[]>>;
  from: number;
  to: number;
  start: number;
  end: number;
  x: (seconds: number) => number;
  top: number;
  height: number;
  /** The band at the plot's top kept for its words. */
  pad: number;
  /** ⚠ A card draws the middle band alone. */
  only?: Band;
}) {
  return (
    <>
      {BANDS.filter((band) => only === undefined || band === only).map((band) => {
        const window = binsWithin(bands[band], from, to, start, end);
        const area = bandArea(window.values, window.from, window.to, x, top, height, pad);
        const line = bandLine(window.values, window.from, window.to, x, top, height, pad);
        return (
          <g key={band} className="wavelyne-look-band" data-band={band}>
            {area !== '' && band !== 'high' && (
              <path d={area} className="wavelyne-look-band-fill" />
            )}
            {line !== '' && band !== 'low' && (
              <path d={line} className="wavelyne-look-band-line" />
            )}
          </g>
        );
      })}
    </>
  );
}

/** ⛔⛔ **Wavelyne Reverb's picture** — its walls and its tail, and live, its RT60 and level. */
export function ReverbPicture({
  view,
  rt60,
  outPeak,
  frozen,
  size,
  readouts,
  testId,
}: {
  readonly view: TimeView | null;
  /** The RT60 the tank runs now, seconds — a reading. */
  readonly rt60: number | null;
  /** The level coming out now, linear — a reading. */
  readonly outPeak: number | null;
  readonly frozen: boolean;
  readonly size: PictureSize;
  readonly readouts?: readonly ScreenReadout[] | undefined;
  readonly testId?: string;
}) {
  const { t } = useTranslation();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const label = t('look.reverbPicture');
  const screen = (children: ReactNode) => (
    <Screen
      family="space"
      size={size}
      title={t('look.reverbTitle')}
      readouts={readouts}
      legend={size === 'face' ? <BandLegend /> : undefined}
      frozen={frozen}
      label={label}
      {...(testId === undefined ? {} : { testId })}
    >
      {children}
    </Screen>
  );
  if (view === null) return screen(<Waiting size={size} />);
  const axis = reverbAxis(view, plotW);
  const top = levelTop(view);
  const height = box.plot;
  const x = (seconds: number) => box.gutter + axis.x(seconds);
  const fine = bothSides(view.fine);
  const coarse = bothSides(view.coarse);
  const only = size === 'card' ? 'mid' : undefined;
  // ⛔ The plot's top band holds the zones' names, so no word stands on a mark.
  const pad = size === 'face' ? 20 : 4;
  return screen(
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
      data-testid={testId === undefined ? undefined : `${testId}-plot`}
    >
      {size === 'face' && (
        <LevelGrid height={height} x0={box.gutter} width={plotW} gutter={box.gutter} pad={pad} />
      )}
      {axis.split !== null && (
        <>
          <rect
            x={box.gutter}
            y={0}
            width={axis.split}
            height={height}
            className="wavelyne-look-zone"
          />
          <line
            x1={box.gutter + axis.split}
            y1={0}
            x2={box.gutter + axis.split}
            y2={height}
            className="wavelyne-look-split"
          />
          {size === 'face' && (
            <>
              <text x={box.gutter + 6} y={13} className="wavelyne-look-zone-text">
                {t('look.walls')}
              </text>
              <text x={box.gutter + axis.split + 6} y={13} className="wavelyne-look-zone-text">
                {t('look.tail')}
              </text>
            </>
          )}
        </>
      )}
      <g data-testid={testId === undefined ? undefined : `${testId}-tail`}>
        {axis.split !== null && (
          <BandShapes
            bands={fine}
            from={0}
            to={view.fineS}
            start={0}
            end={axis.earlyS}
            x={x}
            top={top}
            height={height}
            pad={pad}
            {...(only === undefined ? {} : { only })}
          />
        )}
        <BandShapes
          bands={coarse}
          from={0}
          to={view.spanS}
          start={axis.split === null ? 0 : axis.earlyS}
          end={view.spanS}
          x={x}
          top={top}
          height={height}
          pad={pad}
          {...(only === undefined ? {} : { only })}
        />
      </g>
      <g data-testid={testId === undefined ? undefined : `${testId}-walls`}>
        {view.early.map((tap, at) => {
          const tx = x(tap.atS);
          const ty = yOf(tap.db, top, height, pad);
          return (
            <g key={`${String(tap.side)}-${String(at)}`} data-side={tap.side}>
              <line x1={tx} y1={height} x2={tx} y2={ty} className="wavelyne-look-tap" />
              <circle
                cx={tx}
                cy={ty}
                r={size === 'face' ? 2.5 : 1.75}
                className="wavelyne-look-tap-head"
                data-side={tap.side}
              />
            </g>
          );
        })}
      </g>
      {size === 'face' &&
        rt60 !== null &&
        Number.isFinite(rt60) &&
        rt60 > 0 &&
        rt60 < view.spanS && (
          <g
            className="wavelyne-look-marker"
            data-testid={testId === undefined ? undefined : `${testId}-rt60`}
          >
            <line x1={x(rt60)} y1={0} x2={x(rt60)} y2={height} />
            <text
              x={x(rt60) + (x(rt60) > box.gutter + plotW - 60 ? -4 : 4)}
              y={height - 6}
              textAnchor={x(rt60) > box.gutter + plotW - 60 ? 'end' : 'start'}
              className="wavelyne-look-marker-text"
            >
              {t('look.rt60')}
            </text>
          </g>
        )}
      {size === 'face' && <Ruler axis={axis} x0={box.gutter} y={height} width={plotW} />}
      {size === 'face' && <Meter x={box.w - 8} height={height} db={peakDb(outPeak)} />}
      {size === 'card' && (
        <text x={box.w - 4} y={height - 4} textAnchor="end" className="wavelyne-look-span-text">
          {timeText(view.spanS)}
        </text>
      )}
    </svg>,
  );
}

/** ⛔⛔ **Wavelyne Delay's picture** — its echoes on a time line, and live, where its lines read. */
export function DelayPicture({
  view,
  lines,
  outPeak,
  frozen,
  size,
  readouts,
  testId,
}: {
  readonly view: TimeView | null;
  /** Where each line reads now, seconds — readings; `null` before the engine has run a block. */
  readonly lines: readonly [number | null, number | null];
  /** The echoes' level now, linear — a reading. */
  readonly outPeak: number | null;
  readonly frozen: boolean;
  readonly size: PictureSize;
  readonly readouts?: readonly ScreenReadout[] | undefined;
  readonly testId?: string;
}) {
  const { t } = useTranslation();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const screen = (children: ReactNode) => (
    <Screen
      family="time"
      size={size}
      title={t('look.delayTitle')}
      readouts={readouts}
      legend={size === 'face' ? <BandLegend /> : undefined}
      frozen={frozen}
      label={t('look.delayPicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      {children}
    </Screen>
  );
  if (view === null) return screen(<Waiting size={size} />);
  const axis = delayAxis(view, plotW);
  const height = box.plot;
  const half = height / 2;
  const x = (seconds: number) => box.gutter + axis.x(seconds);
  const beat = 60 / Math.max(20, view.tempoBpm);
  const beatPx = (beat / view.spanS) * plotW;
  const beats =
    size === 'face' && beatPx >= 12
      ? Array.from({ length: Math.floor(view.spanS / beat) }, (_, at) => (at + 1) * beat)
      : [];
  const drawn = stems(view, (seconds) => x(seconds), half - 2);
  const stemW = size === 'face' ? 4 : 2;
  return screen(
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
      data-testid={testId === undefined ? undefined : `${testId}-plot`}
    >
      {size === 'face' && (
        <LevelGrid height={height} x0={box.gutter} width={plotW} gutter={0} halves />
      )}
      {beats.map((at, index) => (
        <line
          key={String(index)}
          x1={x(at)}
          y1={0}
          x2={x(at)}
          y2={height}
          className="wavelyne-look-beat"
          data-bar={(index + 1) % 4 === 0 ? 'true' : 'false'}
        />
      ))}
      <line
        x1={box.gutter}
        y1={half}
        x2={box.gutter + plotW}
        y2={half}
        className="wavelyne-look-centre"
      />
      {size === 'face' && (
        <>
          <text
            x={box.gutter / 2}
            y={half / 2 + 4}
            textAnchor="middle"
            className="wavelyne-look-zone-text"
          >
            {t('look.left')}
          </text>
          <text
            x={box.gutter / 2}
            y={half + half / 2 + 4}
            textAnchor="middle"
            className="wavelyne-look-zone-text"
          >
            {t('look.right')}
          </text>
        </>
      )}
      <g data-testid={testId === undefined ? undefined : `${testId}-echoes`}>
        {drawn.map((stem, at) => {
          const up = stem.side === 0;
          let from = 0;
          return (
            <g key={String(at)} className="wavelyne-look-echo" data-side={stem.side}>
              {(size === 'face' ? BANDS : (['mid'] as const)).map((band) => {
                const part = size === 'face' ? stem.parts[band] : stem.reach;
                const y = up ? half - from - part : half + from;
                from += part;
                return part < 0.25 ? null : (
                  <rect
                    key={band}
                    x={stem.x - stemW / 2}
                    y={y}
                    width={stemW}
                    height={part}
                    rx={size === 'face' ? 1 : 0}
                    className="wavelyne-look-echo-part"
                    data-band={band}
                  />
                );
              })}
            </g>
          );
        })}
      </g>
      {size === 'face' &&
        [0, 1].map((side) => {
          const fall = fallLine(drawn, side, half - 2);
          return fall === '' ? null : (
            <path key={`fall-${String(side)}`} d={fall} className="wavelyne-look-fall" />
          );
        })}
      {size === 'face' &&
        lines.map((seconds, line) =>
          seconds === null ||
          !Number.isFinite(seconds) ||
          seconds <= 0 ||
          seconds > view.spanS ? null : (
            <path
              key={String(line)}
              d={
                line === 0
                  ? `M${String(x(seconds) - 5)} ${String(half - 1)} L${String(x(seconds) + 5)} ${String(half - 1)} L${String(x(seconds))} ${String(half - 9)} Z`
                  : `M${String(x(seconds) - 5)} ${String(half + 1)} L${String(x(seconds) + 5)} ${String(half + 1)} L${String(x(seconds))} ${String(half + 9)} Z`
              }
              className="wavelyne-look-line-now"
              data-testid={testId === undefined ? undefined : `${testId}-line${String(line + 1)}`}
            />
          ),
        )}
      {size === 'face' && <Ruler axis={axis} x0={box.gutter} y={height} width={plotW} />}
      {size === 'face' && <Meter x={box.w - 8} height={height} db={peakDb(outPeak)} />}
      {size === 'card' && (
        <text x={box.w - 4} y={height - 4} textAnchor="end" className="wavelyne-look-span-text">
          {timeText(view.spanS)}
        </text>
      )}
    </svg>,
  );
}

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
import { METER_FLOOR_DB } from '../../../plot-kit/core/plot';
import { ledTileUrl, zoneOfCell } from '../../hardware/led';

import type { Family } from './families';
import {
  type Band,
  bandArea,
  bandLine,
  BANDS,
  binsWithin,
  bothSides,
  delayAxis,
  fallArea,
  fallLine,
  levelTop,
  METER_CELL,
  METER_GAP,
  meterCells,
  RANGE_DB,
  reverbAxis,
  steadied,
  stems,
  type TimeAxis,
  timeText,
  yOf,
} from './geometry';
import { BOX, peakDb, usePlotInks, type PictureSize, type ScreenReadout } from './parts';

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

/**
 * ⛔⛔ **THE PLOT'S INKS** — the owner, 2026-11-16: *"i think the spectrum could look a little
 * better though … like make it better looking"*. A shape was a flat cut-out of one tone. It is
 * filled with light now: the family's accent, strong where the level is high and gone by the
 * plot's foot, so a tail reads as glow on glass.
 *
 * ⚠ **By level, never by shape**: each gradient runs over the plot's own height (user space), so
 * two bands at one level wear one tone, and a band's tone still says how loud it is. `body` the
 * main shapes, `soft` the low band under them; `up` and `down` a delay's two halves, from the
 * centre line outwards. ⛔ Colours are the stylesheet's (`.wavelyne-look-fade`): none is
 * written here.
 */
export function PlotInks({
  inks,
  top,
  foot,
  centre,
}: {
  inks: string;
  /** The level axis's top, px. */
  top: number;
  /** The plot's foot, px. */
  foot: number;
  /** A delay's centre line, px: its two halves fade from it. */
  centre?: number;
}) {
  const runs: readonly { kind: string; from: number; to: number }[] = [
    { kind: 'body', from: top, to: foot },
    { kind: 'soft', from: top, to: foot },
    ...(centre === undefined
      ? []
      : [
          { kind: 'up', from: centre, to: top },
          { kind: 'down', from: centre, to: foot },
        ]),
  ];
  return (
    <defs>
      {runs.map((run) => (
        <linearGradient
          key={run.kind}
          id={`${inks}-${run.kind}`}
          gradientUnits="userSpaceOnUse"
          x1={0}
          y1={run.from}
          x2={0}
          y2={run.to}
        >
          <stop offset="0" className="wavelyne-look-fade" data-kind={run.kind} data-at="top" />
          <stop offset="0.55" className="wavelyne-look-fade" data-kind={run.kind} data-at="mid" />
          <stop offset="1" className="wavelyne-look-fade" data-kind={run.kind} data-at="foot" />
        </linearGradient>
      ))}
    </defs>
  );
}

/**
 * ⛔ **One band, drawn**: its shape filled from the plot's inks, its top a lit line. The low band
 * a soft fill alone, the middle filled and lined, the high a dotted line alone — told by shape,
 * so a reader who cannot tell tints still tells the bands.
 */
export function BandPaths({
  band,
  area,
  line,
  inks,
  testId,
}: {
  band: Band;
  area: string;
  line: string;
  inks: string;
  testId?: string;
}) {
  return (
    <g className="wavelyne-look-band" data-band={band} data-testid={testId}>
      {area !== '' && band !== 'high' && (
        <path
          d={area}
          className="wavelyne-look-band-fill"
          fill={`url(#${inks}-${band === 'low' ? 'soft' : 'body'})`}
        />
      )}
      {line !== '' && band !== 'low' && <path d={line} className="wavelyne-look-band-line" />}
    </g>
  );
}

/**
 * ⛔ **The uprights behind a face's plot**: a faint line up from each mark of the ruler that
 * keeps its words, so the plot reads as a graph. One drawing for every scale across (time,
 * frequency, a level in).
 */
export function Uprights({
  xs,
  x0,
  height,
  testId = 'look-uprights',
}: {
  xs: readonly number[];
  x0: number;
  height: number;
  testId?: string;
}) {
  return (
    <g className="wavelyne-look-grid" data-axis="time" data-testid={testId}>
      {xs.map((x, at) => (
        <line key={`${String(x)}-${String(at)}`} x1={x0 + x} y1={0} x2={x0 + x} y2={height} />
      ))}
    </g>
  );
}

/** The time grid behind a face's plot: a faint line up from each tick that carries its words. */
export function TimeGrid({ axis, x0, height }: { axis: TimeAxis; x0: number; height: number }) {
  return (
    <Uprights
      xs={axis.ticks.filter((tick) => tick.labelled && tick.x > 0.5).map((tick) => tick.x)}
      x0={x0}
      height={height}
      testId="look-time-grid"
    />
  );
}

/**
 * ⛔ **The rows across a face's plot and their figures in the gutter** — one line a row, the
 * line of no change (`zero`) solid. One drawing for every scale up (decibels, a level out).
 */
export function Rows({
  rows,
  x0,
  width,
  gutter,
}: {
  rows: readonly { readonly y: number; readonly text: string; readonly zero: boolean }[];
  x0: number;
  width: number;
  gutter: number;
}) {
  return (
    <g className="wavelyne-look-grid" data-testid="look-rows">
      {rows.map((row) => (
        <g key={row.text}>
          <line x1={x0} y1={row.y} x2={x0 + width} y2={row.y} data-zero={row.zero} />
          {gutter > 0 && (
            <text
              x={gutter - 6}
              y={row.y + 4}
              textAnchor="end"
              className="wavelyne-look-grid-text"
            >
              {row.text}
            </text>
          )}
        </g>
      ))}
    </g>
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

/**
 * ⛔ **A ruler under a face's plot**: each mark, and the words of the ones that keep them. One
 * drawing for every scale across — seconds, hertz, a level in.
 */
export function ScaleRuler({
  marks,
  x0,
  y,
  width,
}: {
  marks: readonly { readonly x: number; readonly text: string; readonly labelled: boolean }[];
  x0: number;
  y: number;
  width: number;
}) {
  return (
    <g data-testid="look-ruler">
      <line x1={x0} y1={y} x2={x0 + width} y2={y} className="wavelyne-look-ruler-base" />
      {marks.map((mark, at) => {
        const x = x0 + mark.x;
        const anchor = at === 0 ? 'start' : x >= x0 + width - 24 ? 'end' : 'middle';
        return (
          <g key={`${mark.text}-${String(at)}`}>
            <line x1={x} y1={y} x2={x} y2={y + 4} className="wavelyne-look-ruler-tick" />
            {mark.labelled && (
              <text x={x} y={y + 16} textAnchor={anchor} className="wavelyne-look-ruler-text">
                {mark.text}
              </text>
            )}
          </g>
        );
      })}
    </g>
  );
}

/** The time ruler under a face's plot: each tick, and the words of the ones that keep them. */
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
  return (
    <ScaleRuler
      marks={axis.ticks.map((tick) => ({
        x: tick.x,
        text: timeText(tick.seconds),
        labelled: tick.labelled,
      }))}
      x0={x0}
      y={y}
      width={width}
    />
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

/**
 * A level meter, live: `db` dBFS on 0 … −60, beside the plot — a ladder of the set's LEDs
 * (TASK-679K: `hardware/led.ts`), lit from the foot, green to yellow to red by the level each
 * lights at. Each cell is its tile: the lens and the gap above it.
 */
export function Meter({ x, height, db }: { x: number; height: number; db: number | null }) {
  const { count, lit } = meterCells(height, db);
  return (
    <g data-testid="look-meter" data-lit={lit}>
      {Array.from({ length: count }, (_, at) => {
        const zone = zoneOfCell(at, count, METER_FLOOR_DB, 0);
        const on = at < lit;
        return (
          <image
            key={String(at)}
            href={ledTileUrl(on, zone)}
            x={x - 1}
            y={height - (at + 1) * (METER_CELL + METER_GAP)}
            width={8}
            height={METER_CELL + METER_GAP}
            preserveAspectRatio="none"
            className="wavelyne-look-meter-cell"
            data-lit={on ? 'true' : 'false'}
            data-zone={zone}
          />
        );
      })}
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
  inks,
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
  /** The plot's inks ([[PlotInks]]). */
  inks: string;
}) {
  return (
    <>
      {BANDS.filter((band) => only === undefined || band === only).map((band) => {
        const window = binsWithin(bands[band], from, to, start, end);
        return (
          <BandPaths
            key={band}
            band={band}
            area={bandArea(window.values, window.from, window.to, x, top, height, pad)}
            line={bandLine(window.values, window.from, window.to, x, top, height, pad)}
            inks={inks}
          />
        );
      })}
    </>
  );
}

/** How many bins either side a tail's bin is read with ([[steadied]]). */
const TAIL_REACH = 3;

/** ⛔⛔ **Wavelyne Reverb's picture** — its walls and its tail, and live, its RT60 and level. */
export function ReverbPicture({
  view,
  rt60,
  outPeak,
  frozen,
  size,
  readouts,
  testId,
  family = 'space',
  title,
  label: words,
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
  /**
   * ⚠ The family it is drawn in, its title and its sentence, where the device is no reverb: any
   * audio effect's answer to a hit that repeats nothing is drawn this way (`HitPicture`).
   */
  readonly family?: Family;
  readonly title?: string;
  readonly label?: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const label = words ?? t('look.reverbPicture');
  const screen = (children: ReactNode) => (
    <Screen
      family={family}
      size={size}
      title={title ?? t('look.reverbTitle')}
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
  // ⚠ The tail read through a wider window after its peak (`steadied`): the same measurement,
  // a steadier line. The early window keeps its own bins, a millisecond each.
  const whole = bothSides(view.coarse);
  const coarse = {
    low: steadied(whole.low, TAIL_REACH),
    mid: steadied(whole.mid, TAIL_REACH),
    high: steadied(whole.high, TAIL_REACH),
  };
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
      <PlotInks inks={inks} top={pad} foot={height} />
      {size === 'face' && (
        <LevelGrid height={height} x0={box.gutter} width={plotW} gutter={box.gutter} pad={pad} />
      )}
      {size === 'face' && <TimeGrid axis={axis} x0={box.gutter} height={height} />}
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
            inks={inks}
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
          inks={inks}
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
  family = 'time',
  title,
  label: words,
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
  /** ⚠ As [[ReverbPicture]]'s: any audio effect whose answer to a hit repeats is drawn this way. */
  readonly family?: Family;
  readonly title?: string;
  readonly label?: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const screen = (children: ReactNode) => (
    <Screen
      family={family}
      size={size}
      title={title ?? t('look.delayTitle')}
      readouts={readouts}
      legend={size === 'face' ? <BandLegend /> : undefined}
      frozen={frozen}
      label={words ?? t('look.delayPicture')}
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
      <PlotInks inks={inks} top={0} foot={height} centre={half} />
      {size === 'face' && (
        <LevelGrid height={height} x0={box.gutter} width={plotW} gutter={0} halves />
      )}
      {/* ⛔ The fall of each side's echoes as a soft wedge of light, under the stems: the
          feedback's decay as a shape (`fallArea`: the echoes' own tips, nothing invented). */}
      {[0, 1].map((side) => {
        const wedge = fallArea(drawn, side, half);
        return wedge === '' ? null : (
          <path
            key={`wedge-${String(side)}`}
            d={wedge}
            className="wavelyne-look-fall-fill"
            fill={`url(#${inks}-${side === 0 ? 'up' : 'down'})`}
            data-side={side}
          />
        );
      })}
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
              {/* ⚠ The echo's tip, lit: where it reaches, the brightest point of the stem. */}
              {size === 'face' && stem.reach > 2 && (
                <rect
                  x={stem.x - stemW / 2 - 1}
                  y={up ? half - stem.reach - 1 : half + stem.reach - 1}
                  width={stemW + 2}
                  height={2}
                  rx={1}
                  className="wavelyne-look-echo-tip"
                />
              )}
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

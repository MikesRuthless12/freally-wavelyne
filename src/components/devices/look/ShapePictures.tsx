/**
 * ⛔⛔ **THE PICTURE A DEVICE DECLARES, ON THE LOOK'S DISPLAY** — TASK-679C (the owner,
 * 2026-11-16, on the approved samples: *"now can you have the rest of my stock plugins look that
 * good? and can you create the face and UI cards of all of them"*).
 *
 * ▶ The look's rule: the picture is the device, from the engine's own answer. A time device
 * answers a hit and an instrument a note; an effect that declares a picture of what it DOES
 * answers that, measured (`shape_view`, `wavelyne_app::shapeview` — the panel's own
 * measurements, asked alone so a rack card can draw them):
 *
 * - **a curve over frequency** (an EQ, a filter): what it does at each frequency, 20 Hz to
 *   20 kHz, the light between the curve and 0 dB — a boost glows up from the line, a cut down;
 * - **a transfer** (a saturator, a clipper): what comes out against what goes in, the line of no
 *   change dashed behind it — how far the curve leaves that line IS the distortion;
 * - **its levels** (a compressor, a gate): the settled level out against the level in, the line
 *   of no change dashed behind it — the knee and the ratio as the engine runs them.
 *
 * ⛔ One pen with the time pictures (`Pictures.tsx`): the glass screen, the inks, the lit line,
 * the grid and its figures. Nothing is drawn before the engine answers — the screen says it is
 * waiting. A face draws it large (`size="face"`), a card small (`"card"`).
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { CurvePoint } from '../../../bindings/CurvePoint';
import type { DeviceShapeView } from '../../../bindings/DeviceShapeView';
import { bandCentreHz } from '../../../lib/faceBridge';

import type { Family } from './families';
import { cornerY, type Point } from './geometry';
import { Meter, PlotInks, Rows, ScaleRuler, Screen, Uprights, Waiting } from './Pictures';
import { BOX, peakDb, usePlotInks, type PictureSize, type ScreenReadout } from './parts';
import {
  areaBetween,
  areaTo,
  curvePeak,
  curvePoints,
  curveScale,
  hzScale,
  hzText,
  QUIET_LEVEL,
  heldIn,
  levelDb,
  levelDrop,
  levelPoints,
  levelScales,
  lineAt,
  lineThrough,
  signedText,
  spectrumArea,
  transferDeparture,
  transferPoints,
  transferScales,
} from './shapeGeometry';

/** What every shape picture is given. */
/**
 * ⛔ **The sound now, as the engine measures the device while it plays** (`state/faces.ts`, read
 * while its face is shown): this block's loudest sample in and out, and its spectrum out by
 * band. ⚠ Absent on a card and with nothing playing: the picture is then the measurement alone.
 */
export interface PictureLive {
  /** Linear levels, this block. */
  readonly input: number;
  readonly output: number;
  /** dBFS by band, in and out, or `null` where the face did not ask for a spectrum. */
  readonly bandsIn: readonly number[] | null;
  readonly bandsOut: readonly number[] | null;
}

interface ShapeInput {
  /** `null` until the engine answers. */
  readonly view: DeviceShapeView | null;
  readonly family: Family;
  readonly size: PictureSize;
  readonly testId?: string;
  /** The sound now: a dot riding a level or a transfer curve, a spectrum behind a curve. */
  readonly live?: PictureLive | null | undefined;
}

/**
 * ⛔ The level coming out now, beside a face's plot: the look's one meter, as the reverb's and
 * the delay's pictures carry it. Unlit at rest. ⚠ A card has no room for one, and reads none.
 */
function OutMeter({
  size,
  live,
  height,
}: {
  size: PictureSize;
  live: PictureLive | null | undefined;
  height: number;
}) {
  if (size !== 'face') return null;
  return <Meter x={BOX.face.w - 8} height={height} db={peakDb(live?.output ?? null)} />;
}

/** ⛔ The sound now, riding a curve: where this block's level sits on it. */
function Now({ x, y, size, testId }: { x: number; y: number; size: PictureSize; testId?: string }) {
  return (
    <circle
      className="wavelyne-look-now"
      cx={x}
      cy={y}
      r={size === 'face' ? 4 : 3}
      data-testid={testId === undefined ? undefined : `${testId}-now`}
    />
  );
}

/** Decibels with their sign, one place: `+6.0 dB`, `−18.2 dB`. */
function signedDb(db: number): string {
  return `${signedText(db, 1)} dB`;
}

/**
 * ⛔ **The swing ink** — light that grows away from the line of no change, both ways: a boost
 * glows up from 0 dB and a cut down from it, each stronger the further it reaches. ⚠ By level
 * (user space, the plot's own height), as every ink is; its colours are the stylesheet's.
 */
export function SwingInk({
  inks,
  top,
  zero,
  foot,
  soft = false,
}: {
  inks: string;
  top: number;
  /** Where the line of no change lies, px. */
  zero: number;
  foot: number;
  /** ⚠ Also the soft swing (`sway`): the shape's own mass, under the light of what it changes. */
  soft?: boolean;
}) {
  const share = foot > top ? Math.min(1, Math.max(0, (zero - top) / (foot - top))) : 0.5;
  return (
    <defs>
      {(soft ? ['swing', 'sway'] : ['swing']).map((kind) => (
        <linearGradient
          key={kind}
          id={`${inks}-${kind}`}
          gradientUnits="userSpaceOnUse"
          x1={0}
          y1={top}
          x2={0}
          y2={foot}
        >
          <stop offset="0" className="wavelyne-look-fade" data-kind={kind} data-at="top" />
          <stop offset={share} className="wavelyne-look-fade" data-kind={kind} data-at="zero" />
          <stop offset="1" className="wavelyne-look-fade" data-kind={kind} data-at="top" />
        </linearGradient>
      ))}
    </defs>
  );
}

/** The plot's frame: the viewBox every shape picture shares, and its test id. */
function Plot({
  size,
  testId,
  children,
}: {
  size: PictureSize;
  testId: string | undefined;
  children: ReactNode;
}) {
  const box = BOX[size];
  return (
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
      data-testid={testId === undefined ? undefined : `${testId}-plot`}
    >
      {children}
    </svg>
  );
}

/** One filled part of a shape: its outline, and the gradient it is filled from. */
interface Fill {
  readonly d: string;
  /** `url(#…)`'s name. */
  readonly ink: string;
  /** What the part is: `mass` the shape's own, `change` what the device changes. */
  readonly part: 'mass' | 'change';
}

/**
 * ⛔ A shape, drawn: its light back to front, then its lit line over it. Nothing for fewer than
 * two points.
 */
function Shape({
  points,
  fills,
  testId,
}: {
  points: readonly Point[];
  fills: readonly Fill[];
  testId: string | undefined;
}) {
  const line = lineThrough(points);
  if (line === '') return null;
  return (
    <g className="wavelyne-look-band" data-band="mid" data-testid={testId}>
      {fills
        .filter((fill) => fill.d !== '')
        .map((fill) => (
          <path
            key={fill.part}
            d={fill.d}
            className="wavelyne-look-band-fill"
            data-part={fill.part}
            fill={`url(#${fill.ink})`}
          />
        ))}
      <path d={line} className="wavelyne-look-band-line" />
    </g>
  );
}

/** A card's corner figure, clear of the drawing's end. */
function Corner({ text, endY, size }: { text: string; endY: number; size: PictureSize }) {
  const box = BOX[size];
  return (
    <text
      x={box.w - 4}
      y={cornerY(endY, box.plot)}
      textAnchor="end"
      className="wavelyne-look-span-text"
    >
      {text}
    </text>
  );
}

/**
 * ⛔⛔ **A curve over frequency** — what a device does at each frequency: the curve it declares
 * (an EQ's, a filter's: `shape_view`), or the spectrum of its own answer to a hit where that
 * answer is over in a blink (a phaser's notches, a flanger's comb, a gain's level:
 * `time_view`'s `response`, `DevicePicture`). One drawing for both: they are one question.
 */
export function CurvePicture({
  curve,
  family,
  size,
  testId,
  live,
}: {
  /** What the device does at each frequency, dB — the engine's measurement. */
  readonly curve: readonly CurvePoint[];
  readonly family: Family;
  readonly size: PictureSize;
  readonly testId?: string;
  /** ⛔ The sound now: its spectrum drawn behind the curve, on the same frequency scale. */
  readonly live?: PictureLive | null | undefined;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const height = box.plot;
  // ⚠ Room over the top row for the line's glow and the gutter's first figure.
  const pad = size === 'face' ? 10 : 4;
  const hz = hzScale(plotW);
  const scale = curveScale(curve, height, pad);
  const points = curvePoints(curve, (at) => box.gutter + hz.at(at), scale.y);
  const zero = scale.y(0);
  const peak = curvePeak(curve);
  // ⛔ What is sounding, behind what the device does to it: one frequency scale for both.
  const soundOf = (bands: readonly number[] | null | undefined) =>
    bands == null
      ? ''
      : spectrumArea(bands, bandCentreHz, (at) => box.gutter + hz.at(at), pad, height);
  // ⚠ What goes in, fainter, under what comes out: the difference is what the device took.
  const sounding = [
    { side: 'in', d: soundOf(live?.bandsIn) },
    { side: 'out', d: soundOf(live?.bandsOut) },
  ].filter((each) => each.d !== '');
  const readouts: ScreenReadout[] = [
    { key: 'peak', label: t('look.peak'), value: peak === null ? '—' : signedDb(peak.db) },
    { key: 'at', label: t('look.at'), value: peak === null ? '—' : hzText(peak.hz) },
  ];
  return (
    <Screen
      family={family}
      size={size}
      title={t('look.curveTitle')}
      readouts={readouts}
      label={t('look.curvePicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      <Plot size={size} testId={testId}>
        <SwingInk inks={inks} top={pad} zero={zero} foot={height} />
        {size === 'face' ? (
          <>
            <Rows rows={scale.rows} x0={box.gutter} width={plotW} gutter={box.gutter} />
            <Uprights
              xs={hz.marks.filter((mark) => mark.labelled && mark.x > 0.5).map((mark) => mark.x)}
              x0={box.gutter}
              height={height}
            />
          </>
        ) : (
          <line
            x1={0}
            y1={zero}
            x2={box.w}
            y2={zero}
            className="wavelyne-look-centre"
            data-testid={testId === undefined ? undefined : `${testId}-zero`}
          />
        )}
        {sounding.map((each) => (
          <path
            key={each.side}
            d={each.d}
            className="wavelyne-look-spectrum"
            data-side={each.side}
            data-testid={testId === undefined ? undefined : `${testId}-spectrum-${each.side}`}
          />
        ))}
        {/* ⛔ The light between the curve and 0 dB IS what the device changes. ⚠ A card carries
            no corner figure: a curve fills its plot from edge to edge, and a figure stood on it. */}
        <Shape
          points={points}
          fills={[{ d: areaTo(points, zero), ink: `${inks}-swing`, part: 'change' }]}
          testId={testId === undefined ? undefined : `${testId}-curve`}
        />
        {size === 'face' && (
          <ScaleRuler marks={hz.marks} x0={box.gutter} y={height} width={plotW} />
        )}
        <OutMeter size={size} live={live} height={height} />
      </Plot>
    </Screen>
  );
}

/** The line of no change behind a transfer or a level curve, and the words of its two scales. */
function NoChange({
  from,
  to,
  size,
  x0,
  width,
  height,
  testId,
}: {
  from: Point;
  to: Point;
  size: PictureSize;
  x0: number;
  width: number;
  height: number;
  testId: string | undefined;
}) {
  const { t } = useTranslation();
  return (
    <>
      <line
        x1={from.x}
        y1={from.y}
        x2={to.x}
        y2={to.y}
        className="wavelyne-look-unity"
        data-testid={testId === undefined ? undefined : `${testId}-unity`}
      />
      {size === 'face' && (
        <>
          {/* ⚠ Under the top row and clear of its figure: a word on a grid line reads as neither. */}
          <text x={x0 + 8} y={27} className="wavelyne-look-zone-text">
            {t('look.out')}
          </text>
          <text
            x={x0 + width - 8}
            y={height - 8}
            textAnchor="end"
            className="wavelyne-look-zone-text"
          >
            {t('look.in')}
          </text>
        </>
      )}
    </>
  );
}

/** ⛔⛔ **A transfer** — what comes out against what goes in. */
function TransferPicture({
  view,
  family,
  size,
  testId,
  live,
}: ShapeInput & { view: DeviceShapeView }) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const height = box.plot;
  const pad = size === 'face' ? 10 : 4;
  const scales = transferScales(view.transfer, plotW, height, pad);
  const x = (input: number) => box.gutter + scales.x(input);
  const points = transferPoints(view.transfer, x, scales.out.y);
  const centre = scales.out.y(0);
  const unity = {
    from: { x: x(-scales.reach), y: scales.out.y(-scales.reach) },
    to: { x: x(scales.reach), y: scales.out.y(scales.reach) },
  };
  const departure = transferDeparture(view.transfer);
  const change = `${String(Math.round(departure * 100))} %`;
  return (
    <Screen
      family={family}
      size={size}
      title={t('look.transferTitle')}
      readouts={[{ key: 'change', label: t('look.change'), value: change }]}
      label={t('look.transferPicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      <Plot size={size} testId={testId}>
        <SwingInk inks={inks} top={pad} zero={centre} foot={height} soft />
        {size === 'face' && (
          <>
            <Rows rows={scales.out.rows} x0={box.gutter} width={plotW} gutter={box.gutter} />
            <Uprights
              xs={scales.marks.filter((mark) => mark.labelled).map((mark) => mark.x)}
              x0={box.gutter}
              height={height}
            />
          </>
        )}
        <NoChange
          from={unity.from}
          to={unity.to}
          size={size}
          x0={box.gutter}
          width={plotW}
          height={height}
          testId={testId}
        />
        {/* ⛔ The wave's own mass, soft, from the centre; over it the light of what the device
            bends: the part between its line and the line of no change. */}
        <Shape
          points={points}
          fills={[
            { d: areaTo(points, centre), ink: `${inks}-sway`, part: 'mass' },
            {
              d: areaBetween(points, lineAt(unity.from, unity.to)),
              ink: `${inks}-swing`,
              part: 'change',
            },
          ]}
          testId={testId === undefined ? undefined : `${testId}-transfer`}
        />
        {/* ⛔ The sound now: this block's loudest sample in against its loudest out. */}
        {live != null && live.input > QUIET_LEVEL && (
          <Now
            x={x(live.input)}
            y={heldIn(scales.out.y(live.output), pad, height)}
            size={size}
            {...(testId === undefined ? {} : { testId })}
          />
        )}
        {size === 'face' && (
          <ScaleRuler marks={scales.marks} x0={box.gutter} y={height} width={plotW} />
        )}
        <OutMeter size={size} live={live} height={height} />
        {size === 'card' && (
          // ⚠ A transfer ends at the top (its loudest sample out): the figure stands at the foot.
          <Corner text={change} endY={0} size={size} />
        )}
      </Plot>
    </Screen>
  );
}

/** ⛔⛔ **Its levels** — the settled level out against the level in. */
function LevelsPicture({
  view,
  family,
  size,
  testId,
  live,
}: ShapeInput & { view: DeviceShapeView }) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const height = box.plot;
  const pad = size === 'face' ? 10 : 4;
  const scales = levelScales(view.levels, plotW, height, pad);
  const x = (inputDb: number) => box.gutter + scales.x(inputDb);
  const points = levelPoints(view.levels, x, scales.out.y);
  const unity = {
    from: { x: x(scales.from), y: scales.out.y(scales.from) },
    to: { x: x(scales.to), y: scales.out.y(scales.to) },
  };
  const drop = levelDrop(view.levels);
  const taken = drop === null ? '—' : signedDb(-drop.db);
  const readouts: ScreenReadout[] = [
    { key: 'reduction', label: t('look.reduction'), value: taken },
    { key: 'in', label: t('look.in'), value: drop === null ? '—' : signedDb(drop.atDb) },
  ];
  return (
    <Screen
      family={family}
      size={size}
      title={t('look.levelsTitle')}
      readouts={readouts}
      label={t('look.levelsPicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      <Plot size={size} testId={testId}>
        <PlotInks inks={inks} top={pad} foot={height} />
        {size === 'face' && (
          <>
            <Rows rows={scales.out.rows} x0={box.gutter} width={plotW} gutter={box.gutter} />
            <Uprights
              xs={scales.marks
                .filter((mark) => mark.labelled && mark.x > 0.5)
                .map((mark) => mark.x)}
              x0={box.gutter}
              height={height}
            />
          </>
        )}
        <NoChange
          from={unity.from}
          to={unity.to}
          size={size}
          x0={box.gutter}
          width={plotW}
          height={height}
          testId={testId}
        />
        {/* ⛔ The level's own mass, soft, from the foot; over it the light of what the device
            takes off (or adds): the wedge between its line and the line of no change. */}
        <Shape
          points={points}
          fills={[
            { d: areaTo(points, height), ink: `${inks}-soft`, part: 'mass' },
            {
              d: areaBetween(points, lineAt(unity.from, unity.to)),
              ink: `${inks}-body`,
              part: 'change',
            },
          ]}
          testId={testId === undefined ? undefined : `${testId}-levels`}
        />
        {/* ⛔ The sound now: the level going in against the level coming out, in dBFS. */}
        {live != null && live.input > QUIET_LEVEL && (
          <Now
            x={x(levelDb(live.input))}
            y={heldIn(scales.out.y(levelDb(live.output)), pad, height)}
            size={size}
            {...(testId === undefined ? {} : { testId })}
          />
        )}
        {size === 'face' && (
          <ScaleRuler
            marks={scales.marks.map((mark) => ({ ...mark, text: `${mark.text} dB` }))}
            x0={box.gutter}
            y={height}
            width={plotW}
          />
        )}
        <OutMeter size={size} live={live} height={height} />
        {size === 'card' && drop !== null && (
          // ⚠ A level curve ends at the top (its loudest tone): the figure stands at the foot.
          <Corner text={taken} endY={0} size={size} />
        )}
      </Plot>
    </Screen>
  );
}

/**
 * ⛔⛔ **The picture `view` declares, drawn** — its curve, its transfer or its levels.
 *
 * ⚠ **Three states, each said:** not answered yet (the screen's waiting line under the title of
 * the picture `declared` names, nothing drawn); answered with nothing to draw (`view.drawn`
 * false — the caller asks for the device's hit instead, `DevicePicture`; drawn alone this is
 * nothing at all); a picture.
 */
export function ShapePicture({
  view,
  declared,
  family,
  size,
  testId,
  live,
}: ShapeInput & {
  /** The picture the device declares (`Face.visual`): what the waiting screen is titled. */
  readonly declared: string;
}) {
  const { t } = useTranslation();
  if (view === null) {
    // ⚠ The waiting screen wears the title of the picture the device declares.
    const title =
      declared === 'eqCurve'
        ? t('look.curveTitle')
        : declared === 'transferCurve'
          ? t('look.transferTitle')
          : declared === 'gainReduction'
            ? t('look.levelsTitle')
            : t('look.hitTitle');
    return (
      <Screen
        family={family}
        size={size}
        title={title}
        label={title}
        {...(testId === undefined ? {} : { testId })}
      >
        <Waiting size={size} />
      </Screen>
    );
  }
  if (!view.drawn) return null;
  const input = { view, family, size, live, ...(testId === undefined ? {} : { testId }) };
  switch (view.visual) {
    case 'eqCurve':
      return (
        <CurvePicture
          curve={view.curve}
          family={family}
          size={size}
          live={live}
          {...(testId === undefined ? {} : { testId })}
        />
      );
    case 'transferCurve':
      return <TransferPicture {...input} />;
    case 'gainReduction':
      return <LevelsPicture {...input} />;
    default:
      return null;
  }
}

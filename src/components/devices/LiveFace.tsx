/**
 * ⛔⛔ **WHAT A DEVICE DOES, AND THE SOUND MOVING THROUGH IT** — TASK-414
 * (FR-122), the live half of every face `DeviceFace` draws.
 *
 * ▶ Until now a face drew a device built off the audio thread and asked once:
 * right about its curve, and showing its RESTING reduction and correlation —
 * the ducker's needle at 0 dB, the doubler's correlation at 0 — whatever was
 * playing. These draw the engine's own instance, read while the face is on
 * screen (`state/faces.ts`): the spectrum under an EQ's curve, a compressor's
 * level curve with the sound riding it as a dot and its reduction scrolling,
 * a gate's level against its threshold, a saturator's dot on its transfer, the
 * stereo field and its correlation, and the level over the bar — echoes against
 * the beats, a tail's measured fall.
 *
 * ## ⛔ Every mark is a measurement
 *
 * § 3.5 — *"these are measurements, not decorations."* A dot is where the
 * level that went in met the level that came out; a trace is the gain the
 * device REPORTED taking off (or, for one that reports none, the gap between its
 * two levels — `faceview::level_gap_db`); a tail's fall is fitted to the blocks
 * that fell. The one line drawn from a control is a gate's threshold, and it is
 * drawn AS the control — dashed, against the measured level it is compared to.
 *
 * ## ⚠ Reduced motion
 *
 * The readings still update — a needle, a number, a dot carry information —
 * but nothing scrolls for show: the traces are not drawn and the spectrum does
 * not fall (`state/faces.ts`), exactly as Handscore's design asked.
 */

import { useTranslation } from 'react-i18next';

import type { LevelPoint } from '../../bindings/LevelPoint';
import type { LiveFace } from '../../state/faces';
import { ltr } from '../controls/figure';

import {
  COLUMNS,
  LEVEL_FLOOR_DB,
  QUIET,
  REDUCTION_REACH_DB,
  SPECTRUM_FLOOR_DB,
  TRACE_SECONDS,
  columnsOf,
  dbfs,
  loudestBand,
  pathThrough,
  spectrumPaths,
  tailOf,
  xOfHz,
  yOfDb,
  type Spectrum,
} from './liveReadings';
import { usePlotInks } from './look/parts';
import { PlotInks } from './look/Pictures';

/** The plots' own coordinate space. */
const BOX = 100;
const WIDE = 240;
const TALL = 80;

/**
 * ⛔ **A live spectrum, drawn into a box** `width` × `height` — what came out
 * filled, what went in a faint line over it. ⚠ The one drawing of it: the
 * EQ's curve (`DeviceCurve`), a de-esser's band and a `spectrum` face all draw
 * this, so the three can never disagree about which is which. `testId` names
 * the two paths `<testId>-out` and `<testId>-in`.
 */
export function SpectrumUnder({
  spectrum,
  width,
  height,
  testId,
}: {
  readonly spectrum: Spectrum;
  readonly width: number;
  readonly height: number;
  readonly testId?: string;
}) {
  // ⛔ TASK-679I: what came out filled with light (the display's soft ink, by level) under a lit
  // edge; what went in a faint line over it.
  const inks = usePlotInks();
  const out = spectrumPaths(spectrum.out, width, height);
  return (
    <>
      <PlotInks inks={inks} top={0} foot={height} />
      <path
        className="wavelyne-device-curve-spectrum-out"
        fill={`url(#${inks}-soft)`}
        d={out.area}
        data-testid={testId === undefined ? undefined : `${testId}-out`}
      />
      <path className="wavelyne-device-curve-spectrum-edge" d={out.line} />
      <path
        className="wavelyne-device-curve-spectrum-in"
        d={spectrumPaths(spectrum.in, width, height).line}
        data-testid={testId === undefined ? undefined : `${testId}-in`}
      />
    </>
  );
}

/**
 * ⛔⛔ **A compressor's level curve, and the sound riding it** — `levels` the
 * static curve measured by sending steady tones (`analysis::level`), the dot
 * where this block's level in met its level out.
 */
export function LevelCurve({
  levels,
  live,
  label,
}: {
  readonly levels: readonly LevelPoint[];
  readonly live: LiveFace | undefined;
  readonly label: string;
}) {
  const high = Math.max(0, ...levels.map((point) => point.outputDb));
  const low = LEVEL_FLOOR_DB;
  const x = (db: number) => ((Math.min(0, Math.max(low, db)) - low) / -low) * BOX;
  const y = (db: number) => BOX - ((Math.min(high, Math.max(low, db)) - low) / (high - low)) * BOX;
  const path = levels
    .map(
      (point, at) =>
        `${at === 0 ? 'M' : 'L'}${x(point.inputDb).toFixed(2)} ${y(point.outputDb).toFixed(2)}`,
    )
    .join(' ');
  const latest = live?.latest ?? null;
  const dot = latest !== null && latest.levelIn > QUIET ? latest : null;
  return (
    <svg
      className="wavelyne-face-plot"
      data-shape="square"
      viewBox={`0 0 ${BOX} ${BOX}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="face-level-curve"
    >
      <line className="wavelyne-face-transfer-unity" x1={x(low)} y1={y(low)} x2={x(0)} y2={y(0)} />
      <path className="wavelyne-face-transfer-path" d={path} data-testid="face-level-path" />
      {dot !== null && (
        <circle
          className="wavelyne-face-dot"
          cx={x(dbfs(dot.levelIn)).toFixed(2)}
          cy={y(dbfs(dot.levelOut)).toFixed(2)}
          r={3}
          data-testid="face-level-dot"
        />
      )}
    </svg>
  );
}

/**
 * ⛔ **The gain taken off, scrolling** — and the level that went in under it,
 * with a gate's or a compressor's threshold drawn against that level. ⚠ Not
 * drawn with reduced motion: it scrolls, and the needle beside it carries the
 * reading.
 */
export function GainTrace({
  live,
  threshold,
  label,
}: {
  readonly live: LiveFace;
  readonly threshold: number | null;
  readonly label: string;
}) {
  const columns = columnsOf(live.history, live.sampleRate, TRACE_SECONDS, COLUMNS);
  const level = pathThrough(
    columns.map((column) =>
      column === null ? null : yOfDb(dbfs(column.levelIn), LEVEL_FLOOR_DB, TALL),
    ),
    WIDE,
  );
  const reduction = pathThrough(
    columns.map((column) =>
      column === null
        ? null
        : (Math.min(column.reductionDb, REDUCTION_REACH_DB) / REDUCTION_REACH_DB) * TALL,
    ),
    WIDE,
  );
  const at = threshold !== null && threshold <= 0 && threshold >= LEVEL_FLOOR_DB;
  return (
    <svg
      className="wavelyne-face-plot"
      viewBox={`0 0 ${WIDE} ${TALL}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="face-gain-trace"
    >
      <path className="wavelyne-face-trace-level" d={level} data-testid="face-trace-level" />
      {at && (
        <line
          className="wavelyne-face-threshold"
          x1={0}
          x2={WIDE}
          y1={yOfDb(threshold, LEVEL_FLOOR_DB, TALL)}
          y2={yOfDb(threshold, LEVEL_FLOOR_DB, TALL)}
          data-testid="face-threshold"
        />
      )}
      <path className="wavelyne-face-trace-gain" d={reduction} data-testid="face-trace-gain" />
    </svg>
  );
}

/**
 * ⛔ **A goniometer of what came out**: mid up, side across — a mono sound is
 * one upright line, a wide one spreads, one side inverted lies flat. ⚠ Scaled
 * to its own loudest point, so a quiet sound still shows its shape; the
 * correlation beside it is the number.
 */
export function Vectorscope({ live, label }: { readonly live: LiveFace; readonly label: string }) {
  // ⛔ 425.2: **only the points that are numbers.** The scope is the device's
  // raw output, and one NaN sample made the scale NaN and every point with it —
  // a path the webview refuses whole.
  const scope = live.scope.filter(([mid, side]) => Number.isFinite(mid) && Number.isFinite(side));
  const peak = Math.max(
    0.05,
    ...scope.map(([mid, side]) => Math.max(Math.abs(mid), Math.abs(side))),
  );
  const half = BOX / 2;
  const dots = scope
    .map(
      ([mid, side]) =>
        `M${(half + (side / peak) * half * 0.95).toFixed(1)} ${(half - (mid / peak) * half * 0.95).toFixed(1)}h0`,
    )
    .join('');
  return (
    <svg
      className="wavelyne-face-plot"
      data-shape="square"
      viewBox={`0 0 ${BOX} ${BOX}`}
      role="img"
      aria-label={label}
      data-testid="face-vectorscope"
    >
      <line className="wavelyne-face-transfer-unity" x1={half} y1={0} x2={half} y2={BOX} />
      <path className="wavelyne-face-vector" d={dots} data-testid="face-vector-points" />
    </svg>
  );
}

/**
 * ⛔ **A de-esser's band, and what it takes** — the live spectrum in and out
 * with the band the device works on shaded across it: the band is the CONTROL
 * (its frequency and width), drawn as one; what it takes is the gap between the
 * two spectra inside it, measured.
 */
export function BandSpectrum({
  spectrum,
  band,
  label,
}: {
  readonly spectrum: Spectrum;
  readonly band: { readonly low: number; readonly high: number };
  readonly label: string;
}) {
  const from = xOfHz(band.low, WIDE);
  const to = xOfHz(band.high, WIDE);
  return (
    <svg
      className="wavelyne-face-plot"
      viewBox={`0 0 ${WIDE} ${TALL}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid="face-band-spectrum"
    >
      <rect
        className="wavelyne-face-band"
        x={from.toFixed(1)}
        y={0}
        width={Math.max(1, to - from).toFixed(1)}
        height={TALL}
        data-testid="face-band"
      />
      <SpectrumUnder spectrum={spectrum} width={WIDE} height={TALL} />
    </svg>
  );
}

/**
 * ⛔ **The live spectrum, on its own** — a `spectrum` face (the noise reducer,
 * the partial resynth): what went in faint, what came out filled, with the
 * loudest band named as a number.
 */
export function SpectrumFace({
  spectrum,
  label,
}: {
  readonly spectrum: Spectrum;
  readonly label: string;
}) {
  const { t } = useTranslation();
  const loudest = loudestBand(spectrum.out);
  return (
    <div className="wavelyne-face wavelyne-face-spectrum" data-testid="face-spectrum">
      <svg
        className="wavelyne-face-plot"
        viewBox={`0 0 ${WIDE} ${TALL}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
      >
        <SpectrumUnder spectrum={spectrum} width={WIDE} height={TALL} testId="face-spectrum" />
      </svg>
      <span className="wavelyne-face-readout" data-testid="face-spectrum-readout">
        {loudest === null || loudest.db <= SPECTRUM_FLOOR_DB
          ? t('devices.faces.spectrumRange', { floor: ltr(SPECTRUM_FLOOR_DB) })
          : t('devices.faces.peak', {
              hz: ltr(Math.round(loudest.hz)),
              level: ltr(loudest.db.toFixed(1)),
            })}
      </span>
    </div>
  );
}

/**
 * ⛔⛔ **The level over the bar** — a delay's echoes against the beats, a
 * reverb's tail, a stutter's cuts: what went in faint, what came out solid,
 * over one bar at the tempo the engine played (beat lines at each beat, ending
 * now). The tail's fall is a NUMBER when there is one to fit. ⚠ With reduced
 * motion the bar is not drawn scrolling; the two levels and the number are.
 */
export function LevelScope({
  live,
  reduced,
  label,
}: {
  readonly live: LiveFace;
  readonly reduced: boolean;
  readonly label: string;
}) {
  const { t } = useTranslation();
  const beat = live.tempo > 0 ? (60 / live.tempo) * (4 / Math.max(1, live.beatUnit)) : 0.5;
  const beats = Math.max(1, live.beatsPerBar || 4);
  const bar = Math.min(8, Math.max(0.5, beat * beats));
  const tail = tailOf(live.history, live.sampleRate);
  const latest = live.latest;
  const readout =
    tail !== null
      ? t('devices.faces.tail', {
          rate: ltr(tail.rate.toFixed(1)),
          seconds: ltr(tail.seconds.toFixed(1)),
        })
      : t('devices.faces.level', {
          input: ltr(latest === null ? '-∞' : dbfs(latest.levelIn).toFixed(1)),
          output: ltr(latest === null ? '-∞' : dbfs(latest.levelOut).toFixed(1)),
        });
  let drawing = null;
  if (!reduced) {
    const columns = columnsOf(live.history, live.sampleRate, bar, COLUMNS);
    const line = (pick: (column: { levelIn: number; levelOut: number }) => number) =>
      pathThrough(
        columns.map((column) =>
          column === null ? null : yOfDb(dbfs(pick(column)), LEVEL_FLOOR_DB, TALL),
        ),
        WIDE,
      );
    drawing = (
      <svg
        className="wavelyne-face-plot"
        viewBox={`0 0 ${WIDE} ${TALL}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        data-testid="face-scope-plot"
      >
        {Array.from({ length: beats }, (_, at) => {
          const x = WIDE - ((at * beat) / bar) * WIDE;
          return <line key={at} className="wavelyne-face-beat" x1={x} x2={x} y1={0} y2={TALL} />;
        })}
        <path
          className="wavelyne-face-trace-level"
          d={line((column) => column.levelIn)}
          data-testid="face-scope-in"
        />
        <path
          className="wavelyne-face-scope-out"
          d={line((column) => column.levelOut)}
          data-testid="face-scope-out"
        />
      </svg>
    );
  } else {
    const share = (level: number) =>
      `${((1 - yOfDb(dbfs(level), LEVEL_FLOOR_DB, 1)) * 100).toFixed(1)}%`;
    drawing = (
      <div
        className="wavelyne-face-levels"
        role="img"
        aria-label={label}
        data-testid="face-scope-still"
      >
        <span
          className="wavelyne-face-levels-in"
          style={{ inlineSize: share(latest?.levelIn ?? 0) }}
        />
        <span
          className="wavelyne-face-levels-out"
          style={{ inlineSize: share(latest?.levelOut ?? 0) }}
        />
      </div>
    );
  }
  return (
    <div className="wavelyne-face wavelyne-face-scope" data-testid="face-scope">
      {drawing}
      <span className="wavelyne-face-readout" data-testid="face-scope-readout">
        {readout}
      </span>
    </div>
  );
}

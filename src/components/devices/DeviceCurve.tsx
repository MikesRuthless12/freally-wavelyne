/**
 * ⛔ **The curve a device applies, drawn on a calibrated axis** — AM-A3 and
 * TASK-083.
 *
 * ▶ **§ 3.5: "these are measurements, not decorations, and the difference is
 * the whole section."** A grid that is drawn but not calibrated is a lie with
 * gridlines on it — so the gridlines here are at real frequencies and real
 * decibels, both labelled, and the curve is plotted against them rather than
 * scaled to fit whatever it happens to contain.
 *
 * ## ⛔ Not one line of DSP lives here
 *
 * The points arrive from the backend as `(hz, db)` pairs, sampled from the
 * device's own `curve_db_at` on `wavelyne_dsp::fft`'s drawn axis. This component
 * turns them into a path and nothing else. A front end that computed a filter's
 * response from its controls would be a second answer to a question the DSP
 * already answers — and the two would part company the first time a Q was read
 * differently, which is exactly the class of defect § 5's gate 8 exists for.
 *
 * ⚠ **The axis is shared on purpose.** § 3.5: *"an EQ curve floating above its
 * own analyser is two pictures of one thing."* The live spectrum (TASK-414)
 * draws into this same box, on these same axes, because both come from
 * `fft::axis_hz`.
 */

import { useTranslation } from 'react-i18next';

import type { CurvePoint } from '../../bindings/CurvePoint';
import type { Band } from './bands';
import { SpectrumUnder } from './LiveFace';
// ⛔ The drawn frequency axis is `liveReadings`' — the one the live spectrum
// under this curve is drawn on (`wavelyne_dsp::fft::AXIS_LOW_HZ` … `AXIS_HIGH_HZ`).
import { AXIS_HIGH_HZ, AXIS_LOW_HZ, SPECTRUM_FLOOR_DB, xOfHz, type Spectrum } from './liveReadings';

/**
 * ⛔ **How far up and down the box reaches**, in decibels.
 *
 * ⚠ **Fixed, not fitted to the data.** A curve auto-scaled to its own contents
 * looks the same at ±1 dB as at ±18, which is a picture that cannot be read —
 * and two devices with different scales cannot be compared at a glance.
 */
const RANGE_DB = 24;

/** The gridlines, at frequencies a producer already thinks in. */
const GRID_HZ = [50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000];

/** And the decibel lines. */
const GRID_DB = [-18, -12, -6, 0, 6, 12, 18];

/** The box's own coordinate space. ⚠ Unitless; the SVG scales it. */
const WIDTH = 480;
/** How tall. */
const HEIGHT = 160;

/** ⛔ The inverse of [`xOf`] — a position across the box, back to a frequency. */
function hzAt(x: number): number {
  const travel = Math.min(1, Math.max(0, x / WIDTH));
  return AXIS_LOW_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ) ** travel;
}

/** ⛔ The inverse of [`yOf`] — a position down the box, back to a level. */
function dbAt(y: number): number {
  const travel = Math.min(1, Math.max(0, y / HEIGHT));
  return RANGE_DB - travel * RANGE_DB * 2;
}

/** Where a frequency sits across the box. */
function xOf(hz: number): number {
  return xOfHz(hz, WIDTH);
}

/** Where a level sits down it. */
function yOf(db: number): number {
  const travel = (RANGE_DB - db) / (RANGE_DB * 2);
  return Math.min(1, Math.max(0, travel)) * HEIGHT;
}

/** A frequency as a producer writes it. */
function labelHz(hz: number): string {
  return hz >= 1_000 ? `${hz / 1_000}k` : `${hz}`;
}

export interface DeviceCurveProps {
  /** The device's response, on the drawn axis. */
  readonly curve: readonly CurvePoint[];
  /** What the device is called, for the accessible name. */
  readonly name: string;
  /**
   * ⛔ **The bands a producer can grab**, or empty for a device with none.
   *
   * ⚠ Derived in one place — see `bandsOf`. A caller that worked out its own
   * bands would be the second opinion this file's header is already about.
   */
  readonly bands?: readonly Band[] | undefined;
  /**
   * ⛔ **Moves one control, in its own units**, exactly as a knob does.
   *
   * ⚠ **The same door as the knobs** — `DevicePanel`'s `onParam`. A handle that
   * wrote through a path of its own would be a second way to change a value, and
   * the two would disagree about coalescing, about undo, or about both.
   */
  readonly onParam?: ((index: number, value: number) => void) | undefined;
  /**
   * ⛔⛔ **The live spectrum the curve is drawn over** — TASK-414: what went
   * in (a faint line) and what came out (filled), by 1/6-octave band in dBFS,
   * on this box's frequency axis and a dBFS axis of its own (0 at the top,
   * `SPECTRUM_FLOOR_DB` at the bottom). ⚠ Absent until the engine answers.
   */
  readonly spectrum?: Spectrum | null;
}

/**
 * ⛔ **The curve, or nothing at all.**
 *
 * ⚠ **An empty curve draws NOTHING rather than a flat line.** "This device has
 * no response to show" and "this device is doing nothing" are different claims,
 * and a compressor drawn as a flat equaliser is the second one told about the
 * first.
 */
export function DeviceCurve({ curve, name, bands = [], onParam, spectrum }: DeviceCurveProps) {
  const { t } = useTranslation();
  if (curve.length === 0) {
    return null;
  }
  // ⛔ TASK-414: the sound under the curve — the same frequency axis, its own
  // dBFS scale, named in the caption.
  const heard = spectrum ?? null;

  const draggable = onParam !== undefined && bands.length > 0;

  /**
   * ⛔ **A pointer position, in the box's own coordinates.**
   *
   * ⚠ The SVG is drawn with `preserveAspectRatio="none"`, so it stretches — a
   * handle placed from client pixels without this scaling lands where the
   * producer did not put it, and further away the wider the panel.
   */
  const inBox = (event: React.PointerEvent<SVGElement>) => {
    const svg = event.currentTarget.ownerSVGElement ?? (event.currentTarget as SVGSVGElement);
    const box = svg.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return null;
    return {
      x: ((event.clientX - box.left) / box.width) * WIDTH,
      y: ((event.clientY - box.top) / box.height) * HEIGHT,
    };
  };

  /** ⚠ Clamped to the control's OWN range, not to the box's. */
  const within = (value: number, low: number, high: number) =>
    Math.min(Math.max(value, Math.min(low, high)), Math.max(low, high));

  const moveBand = (band: Band, event: React.PointerEvent<SVGElement>) => {
    const at = inBox(event);
    if (at === null || onParam === undefined) return;
    onParam(band.freqIndex, within(hzAt(at.x), band.freq.min, band.freq.max));
    onParam(band.gainIndex, within(dbAt(at.y), band.gain.min, band.gain.max));
  };

  const path = curve
    .map((point, index) => {
      const command = index === 0 ? 'M' : 'L';
      return `${command}${xOf(point.hz).toFixed(2)} ${yOf(point.db).toFixed(2)}`;
    })
    .join(' ');

  return (
    <figure className="wavelyne-device-curve">
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('devices.curveFor', { name })}
      >
        {/* ⛔ The grid is at real frequencies and real decibels — see the
            module note on what an uncalibrated grid is. */}
        <g className="wavelyne-device-curve-grid">
          {GRID_HZ.map((hz) => (
            <line key={`hz-${hz}`} x1={xOf(hz)} y1={0} x2={xOf(hz)} y2={HEIGHT} />
          ))}
          {GRID_DB.map((db) => (
            <line
              key={`db-${db}`}
              x1={0}
              y1={yOf(db)}
              x2={WIDTH}
              y2={yOf(db)}
              data-zero={db === 0 ? 'true' : undefined}
            />
          ))}
        </g>
        {heard !== null && (
          <g data-testid="curve-spectrum">
            <SpectrumUnder spectrum={heard} width={WIDTH} height={HEIGHT} testId="curve-spectrum" />
          </g>
        )}
        <path className="wavelyne-device-curve-line" d={path} />
        {/* ⛔⛔ **THE HANDLES** — owner, 2026-09-15, from the EQ Eight screenshot.
            ▶ One grab moves frequency AND gain, which is the gesture; reaching
            for two knobs to move one band is what the picture replaces.

            ⚠ **Not drawn at all without `onParam`.** A handle that looks
            draggable and is not is worse than no handle — `DeviceCurve` is also
            rendered where nothing can be written, and this is what keeps the
            two apart. */}
        {draggable &&
          bands.map((band) => (
            <g
              key={band.number}
              className="wavelyne-device-curve-band"
              data-testid={`curve-band-${band.number}`}
              transform={`translate(${xOf(band.hz).toFixed(2)} ${yOf(band.db).toFixed(2)})`}
            >
              <circle
                r={9}
                onPointerDown={(event) => {
                  // ⚠ **Capture**, or a drag that leaves the small circle stops
                  // following the pointer — which reads as the handle sticking.
                  event.currentTarget.setPointerCapture(event.pointerId);
                  event.stopPropagation();
                }}
                onPointerMove={(event) => {
                  if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                  moveBand(band, event);
                }}
                onPointerUp={(event) => {
                  event.currentTarget.releasePointerCapture(event.pointerId);
                }}
              />
              {/* ⚠ **The number, as EQ Eight draws it.** It is how a producer
                  tells which handle belongs to which row of knobs, and § 9
                  forbids meaning that lives only in a position. */}
              <text textAnchor="middle" dy="0.35em">
                {band.number}
              </text>
            </g>
          ))}
      </svg>
      {/* ⚠ **The labels are real text, not painted into the SVG.** A screen
          reader gets them, a producer can select them, and they scale with the
          interface's own type rather than with the drawing. */}
      <figcaption className="wavelyne-device-curve-scale">
        <span>{labelHz(GRID_HZ[0] ?? AXIS_LOW_HZ)}</span>
        <span>{t('devices.curveRange', { range: RANGE_DB })}</span>
        {heard !== null && (
          <span data-testid="curve-spectrum-range">
            {t('devices.faces.spectrumRange', { floor: SPECTRUM_FLOOR_DB })}
          </span>
        )}
        <span>{labelHz(GRID_HZ[GRID_HZ.length - 1] ?? AXIS_HIGH_HZ)}</span>
      </figcaption>
    </figure>
  );
}

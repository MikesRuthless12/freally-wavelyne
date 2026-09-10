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
 * own analyser is two pictures of one thing."* When the live spectrum arrives it
 * draws into this same box, on these same axes, because both come from
 * `fft::axis_hz`.
 */

import { useTranslation } from 'react-i18next';

import type { CurvePoint } from '../../bindings/CurvePoint';

/** The bottom of the drawn frequency axis. ⚠ `wavelyne_dsp::fft::AXIS_LOW_HZ`. */
const LOW_HZ = 20;
/** And the top. ⚠ `wavelyne_dsp::fft::AXIS_HIGH_HZ`. */
const HIGH_HZ = 20_000;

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

/** Where a frequency sits across the box. */
function xOf(hz: number): number {
  const travel = Math.log(hz / LOW_HZ) / Math.log(HIGH_HZ / LOW_HZ);
  return Math.min(1, Math.max(0, travel)) * WIDTH;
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
}

/**
 * ⛔ **The curve, or nothing at all.**
 *
 * ⚠ **An empty curve draws NOTHING rather than a flat line.** "This device has
 * no response to show" and "this device is doing nothing" are different claims,
 * and a compressor drawn as a flat equaliser is the second one told about the
 * first.
 */
export function DeviceCurve({ curve, name }: DeviceCurveProps) {
  const { t } = useTranslation();
  if (curve.length === 0) {
    return null;
  }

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
        <path className="wavelyne-device-curve-line" d={path} />
      </svg>
      {/* ⚠ **The labels are real text, not painted into the SVG.** A screen
          reader gets them, a producer can select them, and they scale with the
          interface's own type rather than with the drawing. */}
      <figcaption className="wavelyne-device-curve-scale">
        <span>{labelHz(GRID_HZ[0] ?? LOW_HZ)}</span>
        <span>{t('devices.curveRange', { range: RANGE_DB })}</span>
        <span>{labelHz(GRID_HZ[GRID_HZ.length - 1] ?? HIGH_HZ)}</span>
      </figcaption>
    </figure>
  );
}

/**
 * ⛔⛔ **ONE RENDERER, SEVENTY-FIVE FACES** — TASK-101.
 *
 * ▶ **Owner, 2026-09-04:** *"you cannot have the same type of UI card for every
 * Audio Effect/MIDI effect, like the Limiter has to have it's own, the stock EQ
 * has to have it's own, etc., like Ableton's"*.
 *
 * ⛔ **NOT 75 bespoke components.** That is Ableton's literal approach and it is
 * the wrong shape here: 75 hand-built faces drift, and this project has one pair
 * of hands. Each device **declares** what its face is — `wavelyne_dsp::face::Face`,
 * on the spec, gated by `the_roster_does_not_wear_one_face` — and this file is
 * the one place that turns a declaration into pixels.
 *
 * ## ⛔ Every picture here is a MEASUREMENT
 *
 * § 3.5: *"these are measurements, not decorations, and the difference is the
 * whole section."* The curve comes from the device's own `curve_db_at`, the
 * reduction is the gain the DSP **applied**, the correlation is what it
 * measured. ⚠ A face whose data has not arrived draws **nothing at all** rather
 * than an empty box or a resting animation — a picture of nothing is worse than
 * no picture, because it looks like it is working.
 */

import { useTranslation } from 'react-i18next';

import type { CurvePoint } from '../../bindings/CurvePoint';
import type { EnvelopeTrace } from '../../bindings/EnvelopeTrace';
import type { Face } from '../../bindings/Face';
import type { TransferPoint } from '../../bindings/TransferPoint';

import { DeviceCurve } from './DeviceCurve';
import { EnvelopeFace } from './EnvelopeFace';
import type { Band } from './bands';

interface DeviceFaceProps {
  /** What the device declared. */
  readonly face: Face;
  /** Its name, for the picture's accessible label. */
  readonly name: string;
  /** The response it applies, where it has one. */
  readonly curve: readonly CurvePoint[];
  /** ⛔ What it is taking off right now, in decibels. */
  readonly reductionDb: number | null;
  /** ⛔ What it measured the correlation to be, `-1 … 1`. */
  readonly correlation: number | null;
  /**
   * ⛔ **What it does to a signal**, measured by sending one through it.
   *
   * ⚠ Empty for a device that draws no transfer curve — and empty is drawn as
   * nothing, exactly as every other face here.
   */
  readonly transfer: readonly TransferPoint[];
  /**
   * ⛔ **The bands a producer can grab on the curve**, or empty. ⚠ Derived once
   * by `bandsOf`; see its header for why this is not worked out here.
   */
  readonly bands?: readonly Band[] | undefined;
  /** ⛔ Moves one control, in its own units — the same door the knobs use. */
  readonly onParam?: ((index: number, value: number) => void) | undefined;
  /**
   * ⛔ **Its envelopes, each as a voice runs it** — TASK-378. ⚠ Absent for
   * every device whose face is not `envelope`.
   */
  readonly envelopes?: readonly EnvelopeTrace[] | undefined;
}

/**
 * ⛔⛔ **WHAT THE DEVICE DOES TO A SIGNAL** — the owner's *"not just knobs and
 * that is it"*.
 *
 * ▶ **Measured, not drawn from the controls.** `wavelyne_dsp::analysis::transfer`
 * sends a sine through the real device and reads its rising half-cycle, so this
 * is a picture of the sound rather than of the panel — § 3.5, and the reason
 * eight of these cards drew nothing until the measurement existed.
 *
 * ⚠ **The diagonal is drawn behind it**, because a transfer curve means nothing
 * without the line it departs from: *no change* is `out = in`, and how far the
 * curve leaves that line IS the distortion. A curve alone is a shape; a curve
 * against the diagonal is a reading.
 */
function TransferCurve({
  points,
  label,
}: {
  readonly points: readonly TransferPoint[];
  readonly label: string;
}) {
  // ⛔ **The extent comes from the measurement**, so a device that adds gain is
  // not silently cropped to ±1. ⚠ At least 1, or a nearly-clean device would be
  // magnified until its own arithmetic noise filled the box.
  const reach = Math.max(
    1,
    ...points.map((point) => Math.abs(point.output)),
    ...points.map((point) => Math.abs(point.input)),
  );
  const at = (value: number) => ((value / reach + 1) / 2) * 100;
  const path = points
    .map((point, index) => {
      // ⚠ SVG's y grows downwards and a signal's does not.
      const x = at(point.input);
      const y = 100 - at(point.output);
      return `${index === 0 ? 'M' : 'L'}${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(' ');

  // ⚠ **How far it departs from unity, as a number** — § 9 forbids meaning that
  // lives only in a shape, the same rule that puts "4.2 dB" beside the reduction
  // bar. A producer comparing two saturators needs a figure.
  const departure = points.reduce(
    (worst, point) => Math.max(worst, Math.abs(point.output - point.input)),
    0,
  );

  return (
    <div className="wavelyne-face wavelyne-face-transfer" data-testid="face-transfer-curve">
      <svg
        className="wavelyne-face-transfer-plot"
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        data-testid="face-transfer-plot"
      >
        {/* ⛔ Unity — what the device would do if it did nothing. */}
        <line
          className="wavelyne-face-transfer-unity"
          x1="0"
          y1="100"
          x2="100"
          y2="0"
          data-testid="face-transfer-unity"
        />
        <path className="wavelyne-face-transfer-path" d={path} data-testid="face-transfer-path" />
      </svg>
      <span className="wavelyne-face-readout" data-testid="face-transfer-readout">
        {departure.toFixed(2)}
      </span>
    </div>
  );
}

/** How far a reduction meter reads, in decibels. ⚠ Fixed, so two look alike. */
const REDUCTION_FLOOR_DB = 24;

/**
 * ⛔ **The gain reduction, as a bar that grows downwards.**
 *
 * ⚠ **A number beside it, always.** § 9 forbids colour-only meaning and a bar
 * alone is length-only meaning, which is the same failure: a producer comparing
 * two compressors needs *"4.2 dB"*, not two rectangles.
 */
function GainReduction({ db, label }: { readonly db: number; readonly label: string }) {
  // ⚠ Reduction is reported as a negative number or as an amount taken off;
  // both are drawn as *how much*, so the sign cannot make the bar vanish.
  const amount = Math.min(Math.abs(db), REDUCTION_FLOOR_DB);
  const share = amount / REDUCTION_FLOOR_DB;
  return (
    <div className="wavelyne-face wavelyne-face-reduction" data-testid="face-gain-reduction">
      <div className="wavelyne-face-meter" role="img" aria-label={label}>
        <div
          className="wavelyne-face-meter-fill"
          data-testid="face-reduction-fill"
          style={{ height: `${(share * 100).toFixed(2)}%` }}
        />
      </div>
      <span className="wavelyne-face-readout" data-testid="face-reduction-readout">
        {amount.toFixed(1)} dB
      </span>
    </div>
  );
}

/**
 * ⛔ **Where the sound sits across the stereo field.**
 *
 * ⚠ **Correlation, not width.** It is what the DSP measures, and it answers the
 * question that matters — *"will this survive being folded to mono?"* — which a
 * width control cannot.
 */
function StereoField({ value, label }: { readonly value: number; readonly label: string }) {
  const clamped = Math.max(-1, Math.min(1, value));
  // ⚠ −1 is hard left of the scale, +1 hard right; 0 is the middle.
  const at = ((clamped + 1) / 2) * 100;
  return (
    <div className="wavelyne-face wavelyne-face-stereo" data-testid="face-stereo-field">
      <div className="wavelyne-face-scale" role="img" aria-label={label}>
        <div
          className="wavelyne-face-needle"
          data-testid="face-stereo-needle"
          style={{ left: `${at.toFixed(2)}%` }}
        />
      </div>
      <span className="wavelyne-face-readout" data-testid="face-stereo-readout">
        {clamped.toFixed(2)}
      </span>
    </div>
  );
}

/**
 * ⛔⛔ **THE PICTURE THIS DEVICE DECLARED, AND ONLY THAT ONE.**
 *
 * Answers `null` for a device that declared none, and for one whose measurement
 * has not arrived — see the module note.
 */
export function DeviceFace({
  face,
  name,
  curve,
  reductionDb,
  correlation,
  transfer,
  bands,
  onParam,
  envelopes,
}: DeviceFaceProps) {
  const { t } = useTranslation();

  switch (face.visual) {
    case 'eqCurve':
      // ⚠ `DeviceCurve` already draws nothing for an empty curve, on a
      // calibrated axis it shares with the analyser. One curve renderer.
      return <DeviceCurve curve={curve} name={name} bands={bands} onParam={onParam} />;
    case 'gainReduction':
      return reductionDb === null ? null : (
        <GainReduction db={reductionDb} label={t('devices.faces.gainReduction')} />
      );
    case 'stereoField':
      return correlation === null ? null : (
        <StereoField value={correlation} label={t('devices.faces.stereoField')} />
      );
    case 'envelope':
      // ⛔ TASK-378: run by the runtime that plays them, from the saved
      // controls. ⚠ Nothing when none is on — see `EnvelopeFace`.
      return envelopes === undefined ? null : <EnvelopeFace traces={envelopes} />;
    case 'transferCurve':
      // ⛔ **The measurement exists now** — `wavelyne_dsp::analysis::transfer`
      // sends a sine through the real device. ⚠ Still nothing when it is empty,
      // which is a device that changed nothing: a straight line along the
      // diagonal is not information.
      return transfer.length === 0 ? null : (
        <TransferCurve points={transfer} label={t('devices.faces.transferCurve')} />
      );
    // ⛔⛔ **DECLARED AND NOT YET DRAWN, AND SAYING SO IS THE POINT.**
    //
    // ▶ A spectrum and a scope each need a measurement this build does not take
    // yet: there is no live FFT tap on a device and no sample tap. ⚠ Drawing a
    // *plausible* shape from the controls would be exactly what § 3.5 forbids —
    // a picture of the panel rather than of the sound — so these draw nothing
    // until the measurement exists. The declaration is already right; only the
    // tap is missing.
    //
    // ⚠ **The transfer curve above is what that looks like once it arrives**, and
    // it took a measurement rather than a guess: `transfer::measure` runs the
    // device instead of asking it.
    case 'spectrum':
    case 'scope':
    case 'none':
    default:
      return null;
  }
}

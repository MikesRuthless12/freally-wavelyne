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
import type { LevelPoint } from '../../bindings/LevelPoint';
import type { PanelParam } from '../../bindings/PanelParam';
import type { TransferPoint } from '../../bindings/TransferPoint';
import { NEED_SPECTRUM } from '../../lib/faceBridge';
import { useFaces, useLiveFace, type LiveFace } from '../../state/faces';
import { useReducedMotion } from '../../state/motion';

import { DeviceCurve } from './DeviceCurve';
import { EnvelopeFace } from './EnvelopeFace';
import {
  BandSpectrum,
  GainTrace,
  LevelCurve,
  LevelScope,
  SpectrumFace,
  Vectorscope,
} from './LiveFace';
import { QUIET, REDUCTION_REACH_DB, bandOf, needsOf, type Spectrum } from './liveReadings';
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
  /**
   * ⛔⛔ **The device this face draws LIVE** — TASK-414: its id, shown to the
   * engine while this face is mounted (`state/faces.ts`). ⚠ Absent, the face
   * draws its resting values only, as every face did before.
   */
  readonly device?: string | undefined;
  /** ⛔ TASK-414: a dynamics device's measured level curve, or absent. */
  readonly levels?: readonly LevelPoint[] | undefined;
  /** Its controls — for the one line a face draws from a control, a threshold. */
  readonly params?: readonly PanelParam[] | undefined;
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
  dot = null,
}: {
  readonly points: readonly TransferPoint[];
  readonly label: string;
  /**
   * ⛔ TASK-414: **the sound now, riding the curve** — this block's loudest
   * sample in against its loudest out, both measured. ⚠ `null` with nothing
   * going in.
   */
  readonly dot?: { readonly input: number; readonly output: number } | null;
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
        {dot !== null && (
          <circle
            className="wavelyne-face-dot"
            cx={Math.min(100, Math.max(0, at(dot.input))).toFixed(2)}
            cy={Math.min(100, Math.max(0, 100 - at(dot.output))).toFixed(2)}
            r={3}
            data-testid="face-transfer-dot"
          />
        )}
      </svg>
      <span
        className="wavelyne-face-readout wavelyne-face-figure"
        dir="ltr"
        data-testid="face-transfer-readout"
      >
        {departure.toFixed(2)}
      </span>
    </div>
  );
}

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
  const amount = Math.abs(db);
  // ⛔ 425.2: **the BAR stops at its reach; the NUMBER does not.** A closed
  // gate read from its level gap takes 40 dB and more, and a readout held to
  // the bar's 24 would say 24 dB of it — the number is the measurement.
  const share = Math.min(amount, REDUCTION_REACH_DB) / REDUCTION_REACH_DB;
  return (
    <div className="wavelyne-face wavelyne-face-reduction" data-testid="face-gain-reduction">
      <div className="wavelyne-face-meter" role="img" aria-label={label}>
        <div
          className="wavelyne-face-meter-fill"
          data-testid="face-reduction-fill"
          style={{ height: `${(share * 100).toFixed(2)}%` }}
        />
      </div>
      <span
        className="wavelyne-face-readout wavelyne-face-figure"
        dir="ltr"
        data-testid="face-reduction-readout"
      >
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
      <span
        className="wavelyne-face-readout wavelyne-face-figure"
        dir="ltr"
        data-testid="face-stereo-readout"
      >
        {clamped.toFixed(2)}
      </span>
    </div>
  );
}

/**
 * ⛔ **A dynamics device's face** — TASK-414: its level curve with the sound
 * riding it, its reduction scrolling (not with reduced motion) against the
 * level that went in and its threshold, and the needle with its number.
 * ⚠ Nothing at all when none of the three has anything measured to show.
 */
function Dynamics({
  live,
  spectrum,
  reduction,
  levels,
  threshold,
  band,
  reduced,
}: {
  readonly live: LiveFace | undefined;
  /** The live spectrum, in and out, or `null` — see [[spectrumOf]]. */
  readonly spectrum: Spectrum | null;
  readonly reduction: number | null;
  readonly levels: readonly LevelPoint[] | undefined;
  readonly threshold: number | null;
  /** ⛔ A de-esser's band, from its controls — drawn over the live spectrum. */
  readonly band: { readonly low: number; readonly high: number } | null;
  readonly reduced: boolean;
}) {
  const { t } = useTranslation();
  const curve = levels !== undefined && levels.length > 0 ? levels : null;
  const trace = live !== undefined && !reduced && live.history.length > 0;
  const heard = band !== null && spectrum !== null;
  if (curve === null && !trace && !heard && reduction === null) return null;
  return (
    <div className="wavelyne-face wavelyne-face-dynamics" data-testid="face-dynamics">
      {curve !== null && (
        <LevelCurve levels={curve} live={live} label={t('devices.faces.levelCurve')} />
      )}
      {heard && (
        <BandSpectrum spectrum={spectrum} band={band} label={t('devices.faces.spectrum')} />
      )}
      {trace && <GainTrace live={live} threshold={threshold} label={t('devices.faces.trace')} />}
      {reduction !== null && (
        <GainReduction db={reduction} label={t('devices.faces.gainReduction')} />
      )}
    </div>
  );
}

/**
 * ⛔ **A face's live spectrum, in and out — or `null`** until the engine has
 * measured one (a face that never asked for it, or before its first answer).
 */
function spectrumOf(live: LiveFace | undefined): Spectrum | null {
  return live !== undefined && live.bandsIn !== null && live.bandsOut !== null
    ? { in: live.bandsIn, out: live.bandsOut }
    : null;
}

/**
 * ⛔⛔ **THE PICTURE THIS DEVICE DECLARED, AND ONLY THAT ONE — LIVE WHERE IT
 * CAN BE.**
 *
 * Answers `null` for a device that declared none, and for one whose measurement
 * has not arrived — see the module note. ⛔ TASK-414: with `device` given, the
 * face is shown to the engine while it is mounted and draws what the engine's
 * own instance is doing (`LiveFace.tsx`); until the engine answers — and in a
 * page with no engine — it draws the resting values, as it always did.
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
  device,
  levels,
  params,
}: DeviceFaceProps) {
  const { t } = useTranslation();
  // ⛔ A dynamics device with a band (the de-esser) asks for its spectrum too.
  const band = face.visual === 'gainReduction' ? bandOf(params) : null;
  const visualNeeds = needsOf(face.visual);
  const needs = visualNeeds === null ? null : visualNeeds | (band === null ? 0 : NEED_SPECTRUM);
  const live = useLiveFace(needs === null ? undefined : device, needs ?? 0);
  const reduced = useReducedMotion();
  const full = useFaces((state) => state.full);
  // ⛔ A face the engine had no room for says so, rather than a still picture
  // that looks live.
  const note =
    device !== undefined && needs !== null && live === undefined && full ? (
      <p className="wavelyne-face-note" data-testid="face-full">
        {t('devices.faces.full')}
      </p>
    ) : null;
  const latest = live?.latest ?? null;
  const spectrum = spectrumOf(live);

  let picture;
  switch (face.visual) {
    case 'eqCurve':
      // ⚠ `DeviceCurve` already draws nothing for an empty curve, on a
      // calibrated axis it shares with the analyser. One curve renderer — and
      // the live spectrum is drawn INTO it, on the same frequency axis.
      picture = (
        <DeviceCurve
          curve={curve}
          name={name}
          bands={bands}
          onParam={onParam}
          spectrum={spectrum}
        />
      );
      break;
    case 'gainReduction': {
      const threshold = params?.find((param) => param.id === 'threshold')?.value ?? null;
      picture = (
        <Dynamics
          live={live}
          spectrum={spectrum}
          reduction={latest !== null ? latest.reductionDb : reductionDb}
          levels={levels}
          threshold={threshold}
          band={band}
          reduced={reduced}
        />
      );
      break;
    }
    case 'stereoField': {
      const value = live?.correlation ?? correlation;
      picture =
        value === null && (live === undefined || live.scope.length === 0) ? null : (
          <div className="wavelyne-face wavelyne-face-field" data-testid="face-field">
            {live !== undefined && live.scope.length > 0 && (
              <Vectorscope live={live} label={t('devices.faces.vectorscope')} />
            )}
            {value !== null && <StereoField value={value} label={t('devices.faces.stereoField')} />}
          </div>
        );
      break;
    }
    case 'envelope':
      // ⛔ TASK-378: run by the runtime that plays them, from the saved
      // controls. ⚠ Nothing when none is on — see `EnvelopeFace`.
      picture = envelopes === undefined ? null : <EnvelopeFace traces={envelopes} />;
      break;
    case 'transferCurve':
      // ⛔ **The measurement exists** — `wavelyne_dsp::analysis::transfer`
      // sends a sine through the real device. ⚠ Still nothing when it is empty,
      // which is a device that changed nothing: a straight line along the
      // diagonal is not information. ⛔ TASK-414: the sound now rides it.
      picture =
        transfer.length === 0 ? null : (
          <TransferCurve
            points={transfer}
            label={t('devices.faces.transferCurve')}
            dot={
              latest !== null && latest.levelIn > QUIET
                ? { input: latest.levelIn, output: latest.levelOut }
                : null
            }
          />
        );
      break;
    // ⛔⛔ **A SPECTRUM AND A SCOPE ARE DRAWN ONLY FROM THE ENGINE'S OWN
    // INSTANCE** — TASK-414. Both are pictures of the SOUND, and a device built
    // off the audio thread has heard none: drawing a plausible shape from the
    // controls would be exactly what § 3.5 forbids. So, until the engine
    // answers, nothing.
    case 'spectrum':
      picture =
        spectrum === null ? null : (
          <SpectrumFace spectrum={spectrum} label={t('devices.faces.spectrum')} />
        );
      break;
    case 'scope':
      picture =
        live === undefined ? null : (
          <LevelScope live={live} reduced={reduced} label={t('devices.faces.scope')} />
        );
      break;
    case 'none':
    default:
      picture = null;
  }
  if (note === null) return picture;
  return (
    <>
      {picture}
      {note}
    </>
  );
}

/**
 * ⛔⛔ **WAVELYNE DISPERSION DELAY'S FACE: THE DISPERSION CURVE** — TASK-462.
 *
 * ▶ How long each frequency is held back, left and right, on a frequency axis from 20 Hz to 20 kHz
 * — **the device's own curve** (`dispersion_curve`), from the very stages its audio runs, never a
 * picture redrawn here from the controls (`wavelyne_dsp::devices::dispersion_delay::design`).
 * Down: the lows late, the highs first — the falling zap. Up: the other way. The stereo offset
 * parts the two lines.
 *
 * ⚠ Asked again only when a control moves (`revision`), and drawn still: nothing here animates,
 * so it stands still under WebKit's rules as it is.
 *
 * ⛔ THE LAYOUT PASS's look: the picture in a recessed window, the figures in a display strip.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { DispersionCurve } from '../../bindings/DispersionCurve';
import { callBackend } from '../../lib/backend';
import { Display } from '../kit/Panel';

import './dispersion.css';

interface Props {
  readonly track: string;
  readonly device: string;
  /** The Stages control, as the panel holds it. */
  readonly stages: number;
  /** ⚠ Changes whenever any control does — the curve is asked for again then, and only then. */
  readonly revision: string;
}

/** The picture's size, in its own units. */
const WIDTH = 320;
const HEIGHT = 96;
/** Its frequency axis, in hertz. */
const LOW_HZ = 20;
const HIGH_HZ = 20_000;

/** Where `hz` falls across the picture. */
function across(hz: number): number {
  return (Math.log(hz / LOW_HZ) / Math.log(HIGH_HZ / LOW_HZ)) * WIDTH;
}

/** A side's line through the picture, its delay up from the floor. */
function line(hz: readonly number[], ms: readonly number[], peak: number): string {
  const top = peak > 0 ? peak : 1;
  return hz
    .map((at, index) => {
      const x = across(at).toFixed(1);
      const y = (HEIGHT - ((ms[index] ?? 0) / top) * (HEIGHT - 4)).toFixed(1);
      return `${index === 0 ? 'M' : 'L'}${x} ${y}`;
    })
    .join(' ');
}

/** A delay in milliseconds, as the strip shows it. */
function readout(ms: number): string {
  return `${ms < 10 ? ms.toFixed(2) : ms < 100 ? ms.toFixed(1) : ms.toFixed(0)} ms`;
}

export function DispersionFace({ track, device, stages, revision }: Props) {
  const { t } = useTranslation();
  const [curve, setCurve] = useState<DispersionCurve | null>(null);

  useEffect(() => {
    let current = true;
    void callBackend<DispersionCurve | null>('dispersion_curve', { track, device }).then(
      (answer) => {
        if (current) setCurve(answer ?? null);
      },
    );
    return () => {
      current = false;
    };
  }, [track, device, revision]);

  return (
    <div className="wavelyne-dispersion-face" data-testid={`dispersion-face-${device}`}>
      {curve !== null && (
        <svg
          className="wavelyne-dispersion-curve"
          viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
          role="img"
          aria-label={t('dispersion.curve', { ms: readout(curve.peakMs) })}
          preserveAspectRatio="none"
        >
          {[100, 1_000, 10_000].map((hz) => (
            <line
              key={hz}
              className="wavelyne-dispersion-grid"
              x1={across(hz)}
              x2={across(hz)}
              y1={0}
              y2={HEIGHT}
            />
          ))}
          <path
            data-side="right"
            className="wavelyne-dispersion-line"
            data-second="true"
            d={line(curve.hz, curve.rightMs, curve.peakMs)}
          />
          <path
            data-side="left"
            className="wavelyne-dispersion-line"
            d={line(curve.hz, curve.leftMs, curve.peakMs)}
          />
        </svg>
      )}
      <Display
        label={t('dispersion.readouts')}
        readouts={[
          {
            label: t('dispersion.peak'),
            value: curve === null ? '—' : readout(curve.peakMs),
            testId: 'dispersion-peak',
          },
          {
            label: t('dispersion.stages'),
            value: String(Math.round(stages)),
            testId: 'dispersion-stages',
          },
        ]}
      />
      <p className="wavelyne-dispersion-note">{t('dispersion.legend')}</p>
    </div>
  );
}
